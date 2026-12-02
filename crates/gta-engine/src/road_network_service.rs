//! Road, pedestrian and boat network of GTA San Andreas built from the game's own path nodes
//! (`nodes0.dat` … `nodes63.dat`), with lane-aware routing and Modo Diretor keyframe output.
//!
//! Sources, in the order the game resolves them: a ModLoader override, then `models/gta3.img`
//! (what the game streams), then the loose `data/Paths/NODES*.DAT` copies.
//!
//! Lane placement follows the game's lane model: lanes are `LANE_WIDTH_M` wide; on two-way links
//! the first lane of each direction starts after half of the median width; one-way links centre
//! their lanes on the path. Heights come from the `.col` raycast near the node height when it hits.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gta_formats::{parse_nodes_dat, ImgArchive, NodesFile, PATH_AREA_COUNT};
use serde::Serialize;
use serde_json::{json, Value};

use crate::workspace::EngineSession;
use crate::world_atlas_service::{resolve_place_xy, surface_heights_at};

/// Width of one traffic lane in world units.
pub const LANE_WIDTH_M: f32 = 5.0;
const GRID_CELL: f32 = 100.0;
/// Longest link searched around a query point (links are rarely longer than this).
const MAX_LINK_REACH: f32 = 160.0;
const VEHICLE_PIVOT_ABOVE_GROUND: f32 = 0.85;
const PED_PIVOT_ABOVE_GROUND: f32 = 1.0;
/// A `.col` hit farther than this from the node height is a different level (bridge, tunnel).
const MAX_GROUND_DEVIATION: f32 = 3.0;

/// Which network a node belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadKind {
    Vehicle,
    Boat,
    Ped,
}

impl RoadKind {
    fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            None | Some("") | Some("vehicle") | Some("car") | Some("veiculo") | Some("veículo") => {
                Ok(Self::Vehicle)
            }
            Some("ped") | Some("pedestrian") | Some("pedestre") | Some("walk") => Ok(Self::Ped),
            Some("boat") | Some("barco") => Ok(Self::Boat),
            Some(other) => Err(format!(
                "mode '{other}' inválido; use 'vehicle', 'ped' ou 'boat'"
            )),
        }
    }
    fn pivot_above_ground(self) -> f32 {
        match self {
            Self::Vehicle => VEHICLE_PIVOT_ABOVE_GROUND,
            Self::Ped => PED_PIVOT_ABOVE_GROUND,
            Self::Boat => 0.0,
        }
    }
}

/// Directed link between two nodes.
#[derive(Debug, Clone)]
pub struct RoadEdge {
    pub to: u32,
    pub length: f32,
    /// Lanes carrying traffic from this node towards `to` (`None` when the link has no navi data).
    pub lanes_forward: Option<u8>,
    pub lanes_backward: Option<u8>,
    pub median_width: f32,
    pub traffic_light: u8,
    pub train_crossing: bool,
    pub road_cross: bool,
    pub ped_traffic_light: bool,
}

/// One node of the network.
#[derive(Debug, Clone)]
pub struct RoadNode {
    pub pos: [f32; 3],
    pub area: u16,
    pub id: u16,
    pub kind: RoadKind,
    pub width: f32,
    pub flood_fill: u8,
    pub emergency_only: bool,
    pub highway: bool,
    pub parking: bool,
    pub roadblock: bool,
    pub traffic_level: u8,
    pub edges: Vec<RoadEdge>,
}

/// Where each area file was read from.
#[derive(Debug, Clone, Serialize)]
pub struct AreaSource {
    pub area: u16,
    pub source: String,
    pub nodes: usize,
}

/// The whole path network with a spatial index.
pub struct RoadNetwork {
    pub nodes: Vec<RoadNode>,
    grid: HashMap<(i32, i32), Vec<u32>>,
    pub sources: Vec<AreaSource>,
    pub missing_areas: Vec<u16>,
    pub unreadable_areas: Vec<(u16, String)>,
    pub dangling_links: usize,
}

fn cell_of(x: f32, y: f32) -> (i32, i32) {
    (
        (x / GRID_CELL).floor() as i32,
        (y / GRID_CELL).floor() as i32,
    )
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// GTA heading (`rotZ`) of a direction: 0 = +Y, 90 = −X, 180 = −Y, 270 = +X.
pub fn heading_deg(dx: f32, dy: f32) -> f32 {
    let h = (-dx).atan2(dy).to_degrees();
    let h = (h + 360.0) % 360.0;
    if h >= 359.995 {
        0.0
    } else {
        h
    }
}

fn r2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn p3(p: [f32; 3]) -> [f32; 3] {
    [r2(p[0]), r2(p[1]), r2(p[2])]
}

impl RoadNetwork {
    /// Build the network from parsed area files (`(area, file, source)`).
    pub fn from_files(
        files: Vec<(u16, NodesFile, String)>,
        missing: Vec<u16>,
        unreadable: Vec<(u16, String)>,
    ) -> Self {
        let mut index: HashMap<(u16, u16), u32> = HashMap::new();
        let mut nodes: Vec<RoadNode> = Vec::new();
        let mut sources = Vec::new();
        for (area, file, source) in &files {
            sources.push(AreaSource {
                area: *area,
                source: source.clone(),
                nodes: file.nodes.len(),
            });
            for n in &file.nodes {
                let kind = if !n.is_vehicle {
                    RoadKind::Ped
                } else if n.boats() {
                    RoadKind::Boat
                } else {
                    RoadKind::Vehicle
                };
                index.insert((n.area_id, n.node_id), nodes.len() as u32);
                nodes.push(RoadNode {
                    pos: n.pos,
                    area: n.area_id,
                    id: n.node_id,
                    kind,
                    width: n.width,
                    flood_fill: n.flood_fill,
                    emergency_only: n.emergency_only(),
                    highway: n.highway(),
                    parking: n.parking(),
                    roadblock: n.roadblock(),
                    traffic_level: n.traffic_level(),
                    edges: Vec::new(),
                });
            }
        }
        let navis: HashMap<u16, &NodesFile> = files.iter().map(|(a, f, _)| (*a, f)).collect();
        let mut dangling = 0usize;
        for (_, file, _) in &files {
            for n in &file.nodes {
                let Some(&from) = index.get(&(n.area_id, n.node_id)) else {
                    continue;
                };
                let from_pos = nodes[from as usize].pos;
                let mut edges = Vec::new();
                for link in file.links_of(n) {
                    let Some(&to) = index.get(&(link.area_id, link.node_id)) else {
                        dangling += 1;
                        continue;
                    };
                    let to_pos = nodes[to as usize].pos;
                    let length = dist3(from_pos, to_pos).max(0.01);
                    let mut edge = RoadEdge {
                        to,
                        length,
                        lanes_forward: None,
                        lanes_backward: None,
                        median_width: 0.0,
                        traffic_light: 0,
                        train_crossing: false,
                        road_cross: link.intersection_flags & 1 != 0,
                        ped_traffic_light: link.intersection_flags & 2 != 0,
                    };
                    if n.is_vehicle && nodes[to as usize].kind != RoadKind::Ped {
                        let navi = navis
                            .get(&link.navi_area)
                            .and_then(|f| f.navi_nodes.get(link.navi_id as usize));
                        if let Some(nv) = navi {
                            let travel = [to_pos[0] - from_pos[0], to_pos[1] - from_pos[1]];
                            let along = travel[0] * nv.dir[0] + travel[1] * nv.dir[1] >= 0.0;
                            let (fwd, back) = if along {
                                (nv.right_lanes(), nv.left_lanes())
                            } else {
                                (nv.left_lanes(), nv.right_lanes())
                            };
                            edge.lanes_forward = Some(fwd);
                            edge.lanes_backward = Some(back);
                            edge.median_width = nv.width();
                            edge.traffic_light = nv.traffic_light();
                            edge.train_crossing = nv.train_crossing();
                        }
                    }
                    edges.push(edge);
                }
                nodes[from as usize].edges = edges;
            }
        }
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, n) in nodes.iter().enumerate() {
            grid.entry(cell_of(n.pos[0], n.pos[1]))
                .or_default()
                .push(i as u32);
        }
        Self {
            nodes,
            grid,
            sources,
            missing_areas: missing,
            unreadable_areas: unreadable,
            dangling_links: dangling,
        }
    }

    /// Node indices whose grid cell intersects the square of half-size `r` around (x, y).
    fn candidates(&self, x: f32, y: f32, r: f32) -> Vec<u32> {
        let (c0, r0) = cell_of(x - r, y - r);
        let (c1, r1) = cell_of(x + r, y + r);
        let mut out = Vec::new();
        for cx in c0..=c1 {
            for cy in r0..=r1 {
                if let Some(v) = self.grid.get(&(cx, cy)) {
                    out.extend_from_slice(v);
                }
            }
        }
        out
    }

    fn edge_between(&self, a: u32, b: u32) -> Option<&RoadEdge> {
        self.nodes[a as usize].edges.iter().find(|e| e.to == b)
    }

    /// Nearest point on any link accepted by `edge_ok`, within `max_dist` metres (2D).
    fn nearest_link(
        &self,
        x: f32,
        y: f32,
        max_dist: f32,
        node_ok: &dyn Fn(&RoadNode) -> bool,
    ) -> Option<LinkHit> {
        let mut best: Option<LinkHit> = None;
        for a in self.candidates(x, y, max_dist + MAX_LINK_REACH) {
            let na = &self.nodes[a as usize];
            if !node_ok(na) {
                continue;
            }
            for e in &na.edges {
                let nb = &self.nodes[e.to as usize];
                if !node_ok(nb) {
                    continue;
                }
                let (ax, ay, bx, by) = (na.pos[0], na.pos[1], nb.pos[0], nb.pos[1]);
                let (dx, dy) = (bx - ax, by - ay);
                let len2 = dx * dx + dy * dy;
                let t = if len2 < 1e-6 {
                    0.0
                } else {
                    (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0)
                };
                let p = lerp3(na.pos, nb.pos, t);
                let d = (p[0] - x).hypot(p[1] - y);
                if d <= max_dist && best.as_ref().is_none_or(|h| d < h.dist) {
                    best = Some(LinkHit {
                        a,
                        b: e.to,
                        t,
                        point: p,
                        dist: d,
                    });
                }
            }
        }
        best
    }
}

#[derive(Debug, Clone)]
struct LinkHit {
    a: u32,
    b: u32,
    t: f32,
    point: [f32; 3],
    dist: f32,
}

/// Result of [`RoadNetwork::find_path`].
struct FoundPath {
    /// Start and goal lie on the same link and the direction is allowed.
    direct: bool,
    /// Directed link driven when `direct`.
    direct_link: (u32, u32),
    /// Nodes visited between the start and goal points.
    chain: Vec<u32>,
}

impl RoadNetwork {
    /// A* from a point on one link to a point on another, over directed links accepted by `edge_ok`.
    fn find_path(
        &self,
        start: &LinkHit,
        goal: &LinkHit,
        edge_ok: &dyn Fn(u32, &RoadEdge) -> bool,
    ) -> Option<FoundPath> {
        let allowed = |a: u32, b: u32| self.edge_between(a, b).is_some_and(|e| edge_ok(a, e));
        // Same link: drive straight along it when the direction is allowed.
        let same =
            (start.a == goal.a && start.b == goal.b) || (start.a == goal.b && start.b == goal.a);
        if same {
            let goal_t_from_a = if start.a == goal.a {
                goal.t
            } else {
                1.0 - goal.t
            };
            let link = if goal_t_from_a >= start.t {
                (start.a, start.b)
            } else {
                (start.b, start.a)
            };
            if allowed(link.0, link.1) {
                return Some(FoundPath {
                    direct: true,
                    direct_link: link,
                    chain: Vec::new(),
                });
            }
        }
        const START: u32 = u32::MAX - 1;
        let pos = |u: u32| self.nodes[u as usize].pos;
        let n = self.nodes.len();
        let goal_idx = n as u32;
        let mut g = vec![f32::INFINITY; n + 1];
        let mut prev = vec![u32::MAX; n + 1];
        let mut heap = BinaryHeap::new();
        let h = |p: [f32; 3]| (p[0] - goal.point[0]).hypot(p[1] - goal.point[1]);
        for (node, other) in [(start.b, start.a), (start.a, start.b)] {
            if allowed(other, node) {
                let c = dist3(start.point, pos(node));
                if c < g[node as usize] {
                    g[node as usize] = c;
                    prev[node as usize] = START;
                    heap.push(Item {
                        f: c + h(pos(node)),
                        u: node,
                    });
                }
            }
        }
        while let Some(Item { u, .. }) = heap.pop() {
            if u == goal_idx {
                break;
            }
            let gu = g[u as usize];
            for (end, other) in [(goal.a, goal.b), (goal.b, goal.a)] {
                if u == end && allowed(end, other) {
                    let c = gu + dist3(pos(end), goal.point);
                    if c < g[n] {
                        g[n] = c;
                        prev[n] = u;
                        heap.push(Item { f: c, u: goal_idx });
                    }
                }
            }
            for e in &self.nodes[u as usize].edges {
                if !edge_ok(u, e) {
                    continue;
                }
                let c = gu + e.length;
                if c < g[e.to as usize] {
                    g[e.to as usize] = c;
                    prev[e.to as usize] = u;
                    heap.push(Item {
                        f: c + h(pos(e.to)),
                        u: e.to,
                    });
                }
            }
        }
        if !g[n].is_finite() {
            return None;
        }
        let mut chain = Vec::new();
        let mut cur = prev[n];
        while cur != START && cur != u32::MAX {
            chain.push(cur);
            cur = prev[cur as usize];
        }
        chain.reverse();
        Some(FoundPath {
            direct: false,
            direct_link: (0, 0),
            chain,
        })
    }
}

fn find_modloader_nodes(root: &Path) -> HashMap<String, PathBuf> {
    let mut found = HashMap::new();
    let mut stack = vec![(root.join("modloader"), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if p.is_dir() {
                if depth < 5 && !name.starts_with('.') {
                    stack.push((p, depth + 1));
                }
            } else if name.starts_with("nodes") && name.ends_with(".dat") {
                found.entry(name).or_insert(p);
            }
        }
    }
    found
}

/// Load (or reuse) the session's road network.
pub fn get_road_network(session: &EngineSession) -> Result<Arc<RoadNetwork>, String> {
    if let Some(n) = session.road_network.get() {
        return Ok(Arc::clone(n));
    }
    let root = session.require_gta_root()?;
    let modloader = find_modloader_nodes(root);
    let img = ImgArchive::open(&root.join("models").join("gta3.img")).ok();
    let img_index: HashMap<String, usize> = img
        .as_ref()
        .map(|a| {
            a.entries
                .iter()
                .map(|e| (e.name.to_ascii_lowercase(), e.index))
                .collect()
        })
        .unwrap_or_default();
    let mut files = Vec::new();
    let mut missing = Vec::new();
    let mut unreadable = Vec::new();
    for area in 0..PATH_AREA_COUNT as u16 {
        let name = format!("nodes{area}.dat");
        let mut attempt: Vec<(Result<Vec<u8>, String>, String)> = Vec::new();
        if let Some(p) = modloader.get(&name) {
            attempt.push((
                std::fs::read(p).map_err(|e| e.to_string()),
                format!("modloader:{}", p.strip_prefix(root).unwrap_or(p).display()),
            ));
        }
        if let (Some(arch), Some(&idx)) = (img.as_ref(), img_index.get(&name)) {
            attempt.push((
                arch.read_entry_bytes(idx).map_err(|e| e.to_string()),
                format!("models/gta3.img:{name}"),
            ));
        }
        let loose = root
            .join("data")
            .join("Paths")
            .join(format!("NODES{area}.DAT"));
        if loose.is_file() {
            attempt.push((
                std::fs::read(&loose).map_err(|e| e.to_string()),
                format!("data/Paths/NODES{area}.DAT"),
            ));
        }
        let mut loaded = false;
        for (bytes, source) in attempt {
            match bytes.and_then(|b| parse_nodes_dat(&b)) {
                Ok(f) => {
                    files.push((area, f, source));
                    loaded = true;
                    break;
                }
                Err(e) => unreadable.push((area, format!("{source}: {e}"))),
            }
        }
        if !loaded {
            missing.push(area);
        }
    }
    if files.is_empty() {
        return Err("Nenhum arquivo de rotas (nodes*.dat) foi encontrado em modloader/, models/gta3.img ou data/Paths/.".into());
    }
    let net = Arc::new(RoadNetwork::from_files(files, missing, unreadable));
    let _ = session.road_network.set(Arc::clone(&net));
    Ok(session.road_network.get().map(Arc::clone).unwrap_or(net))
}

fn network_summary(net: &RoadNetwork) -> Value {
    let mut by_source: HashMap<String, usize> = HashMap::new();
    for s in &net.sources {
        let key = s.source.split(':').next().unwrap_or("").to_string();
        *by_source.entry(key).or_default() += 1;
    }
    json!({
        "areas_loaded": net.sources.len(),
        "areas_by_source": by_source,
        "missing_areas": net.missing_areas,
        "unreadable": net.unreadable_areas.iter().map(|(a, e)| json!({ "area": a, "error": e })).collect::<Vec<_>>(),
        "dangling_links": net.dangling_links,
        "modloader_overrides": net.sources.iter().filter(|s| s.source.starts_with("modloader")).map(|s| s.source.clone()).collect::<Vec<_>>(),
    })
}

/// Ground height near a network point: the `.col` surface closest to the node height, else the node height.
fn ground_near(session: &EngineSession, x: f32, y: f32, ref_z: f32) -> (f32, bool) {
    surface_heights_at(session, x, y)
        .into_iter()
        .filter(|z| (z - ref_z).abs() <= MAX_GROUND_DEVIATION)
        .min_by(|a, b| (a - ref_z).abs().total_cmp(&(b - ref_z).abs()))
        .map_or((ref_z, false), |z| (z, true))
}

/// Offset from the centre line to the lane a vehicle should drive in, for `fwd`/`back` lane counts.
fn lane_offset(fwd: Option<u8>, back: Option<u8>, median: f32) -> Option<f32> {
    let (f, b) = (fwd?, back?);
    if f == 0 {
        return None;
    }
    Some(if b == 0 {
        // One-way: lanes are centred on the path; use the rightmost one.
        (0.5 * f as f32 - 0.5) * LANE_WIDTH_M
    } else {
        median * 0.5 + 0.5 * LANE_WIDTH_M
    })
}

fn edge_json(net: &RoadNetwork, a: u32, e: &RoadEdge) -> Value {
    let (na, nb) = (&net.nodes[a as usize], &net.nodes[e.to as usize]);
    let back = net.edge_between(e.to, a);
    json!({
        "from": p3(na.pos),
        "to": p3(nb.pos),
        "length_m": r2(e.length),
        "heading_rotZ": r2(heading_deg(nb.pos[0] - na.pos[0], nb.pos[1] - na.pos[1])),
        "lanes_from_to": e.lanes_forward,
        "lanes_to_from": e.lanes_backward,
        "one_way": matches!((e.lanes_forward, e.lanes_backward), (Some(f), Some(b)) if f == 0 || b == 0),
        "median_width_m": r2(e.median_width),
        "kind": na.kind,
        "emergency_only": na.emergency_only || nb.emergency_only,
        "highway": na.highway || nb.highway,
        "parking": na.parking || nb.parking,
        "traffic_light": e.traffic_light > 0 || back.is_some_and(|x| x.traffic_light > 0),
        "train_crossing": e.train_crossing,
        "nodes": [format!("{}:{}", na.area, na.id), format!("{}:{}", nb.area, nb.id)],
    })
}

/// Roads (or ped/boat paths) around a point: nearest link, lane placement, links, dead ends and junctions.
pub fn world_roads_near(
    session: &EngineSession,
    x: f32,
    y: f32,
    radius: f32,
    mode: Option<&str>,
) -> Result<Value, String> {
    let net = get_road_network(session)?;
    let radius = radius.clamp(5.0, 400.0);
    let kind_filter: Option<RoadKind> = match mode.map(|s| s.trim().to_ascii_lowercase()).as_deref()
    {
        Some("all") => None,
        other => Some(RoadKind::parse(other)?),
    };
    let node_ok = |n: &RoadNode| kind_filter.is_none_or(|k| n.kind == k);

    let nearest = net.nearest_link(x, y, radius.max(250.0), &node_ok).map(|h| {
        let na = &net.nodes[h.a as usize];
        let nb = &net.nodes[h.b as usize];
        let ab = net.edge_between(h.a, h.b);
        let (dx, dy) = (nb.pos[0] - na.pos[0], nb.pos[1] - na.pos[1]);
        let len = dx.hypot(dy).max(1e-3);
        let (ux, uy) = (dx / len, dy / len);
        let (ground, measured) = ground_near(session, h.point[0], h.point[1], h.point[2]);
        // Vehicle spawn on the right-hand lane of an allowed direction.
        let spawn = if na.kind == RoadKind::Vehicle {
            ab.and_then(|e| {
                let (dir, off) = if let Some(o) = lane_offset(e.lanes_forward, e.lanes_backward, e.median_width) {
                    ((ux, uy), o)
                } else {
                    let o = lane_offset(e.lanes_backward, e.lanes_forward, e.median_width)?;
                    ((-ux, -uy), o)
                };
                let (rx, ry) = (dir.1, -dir.0);
                let (px, py) = (h.point[0] + rx * off, h.point[1] + ry * off);
                let (gz, _) = ground_near(session, px, py, h.point[2]);
                Some(json!({
                    "pos": [r2(px), r2(py), r2(gz + VEHICLE_PIVOT_ABOVE_GROUND)],
                    "rotZ": r2(heading_deg(dir.0, dir.1)),
                    "lane_offset_m": r2(off),
                    "note": "Faixa da direita no sentido permitido; pos já é o pivô do veículo (chão + 0.85)."
                }))
            })
        } else {
            None
        };
        json!({
            "point": p3(h.point),
            "ground_z": r2(ground),
            "ground_source": if measured { "col_raycast" } else { "path_node" },
            "distance_m": r2(h.dist),
            "link": ab.map(|e| edge_json(&net, h.a, e)),
            "vehicle_spawn": spawn,
            "ped_pos": [r2(h.point[0]), r2(h.point[1]), r2(ground + PED_PIVOT_ABOVE_GROUND)],
        })
    });

    let mut links = Vec::new();
    let mut dead_ends = Vec::new();
    let mut junctions = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for a in net.candidates(x, y, radius + MAX_LINK_REACH) {
        let na = &net.nodes[a as usize];
        if !node_ok(na) {
            continue;
        }
        let near_a = dist2(na.pos, [x, y, 0.0]) <= radius;
        if near_a {
            let degree = na.edges.len();
            if degree == 1 {
                dead_ends.push(json!({ "pos": p3(na.pos), "node": format!("{}:{}", na.area, na.id), "kind": na.kind }));
            } else if degree >= 3 {
                junctions.push(json!({ "pos": p3(na.pos), "node": format!("{}:{}", na.area, na.id), "links": degree, "kind": na.kind }));
            }
        }
        for e in &na.edges {
            let key = (a.min(e.to), a.max(e.to));
            if !seen.insert(key) || !node_ok(&net.nodes[e.to as usize]) {
                continue;
            }
            let nb = &net.nodes[e.to as usize];
            let (dx, dy) = (nb.pos[0] - na.pos[0], nb.pos[1] - na.pos[1]);
            let len2 = (dx * dx + dy * dy).max(1e-6);
            let t = (((x - na.pos[0]) * dx + (y - na.pos[1]) * dy) / len2).clamp(0.0, 1.0);
            let p = lerp3(na.pos, nb.pos, t);
            if (p[0] - x).hypot(p[1] - y) <= radius {
                links.push(edge_json(&net, a, e));
            }
        }
    }
    Ok(json!({
        "query_xy": [r2(x), r2(y)],
        "radius_m": radius,
        "mode": mode.unwrap_or("vehicle"),
        "nearest": nearest,
        "links_count": links.len(),
        "links": links,
        "dead_ends": dead_ends,
        "junctions": junctions,
        "network": network_summary(&net),
        "notes": "Posições de `from`/`to`/`point` são dos nós de rota do jogo (z ≈ superfície da via). Faixas (`lanes_*`) vêm dos navi nodes; `one_way` = só um sentido tem faixas. `dead_ends` = fim da via na rede do jogo (o asfalto pode continuar além dele). `emergency_only` = via sem trânsito comum no jogo (só emergência/missões: bases militares, becos, trilhas)."
    }))
}

/// Where a route endpoint was requested.
pub enum RoutePoint {
    Xy(f32, f32),
    Place(String),
}

/// Caller options for [`world_route`].
pub struct RouteOptions<'a> {
    pub mode: Option<&'a str>,
    pub lane: Option<&'a str>,
    pub allow_emergency_only: bool,
    pub avoid_highways: bool,
    pub allow_wrong_way: bool,
    pub include_offroad_legs: bool,
    pub max_step_m: f32,
    pub max_snap_m: f32,
    pub keyframes: Option<KeyframeOptions>,
}

/// Options for emitting Modo Diretor actor keyframes along the route.
pub struct KeyframeOptions {
    pub speed_mps: Option<f32>,
    pub start_time: f32,
    pub id_prefix: String,
}

#[derive(Clone, Copy)]
struct Item {
    f: f32,
    u: u32,
}
impl PartialEq for Item {
    fn eq(&self, o: &Self) -> bool {
        self.f == o.f && self.u == o.u
    }
}
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f).then_with(|| o.u.cmp(&self.u))
    }
}

/// One stretch of the computed path.
#[derive(Clone)]
struct Seg {
    a: [f32; 3],
    b: [f32; 3],
    offroad: bool,
    lanes_forward: Option<u8>,
    lanes_backward: Option<u8>,
    median: f32,
    emergency_only: bool,
    highway: bool,
    traffic_light: bool,
    train_crossing: bool,
}

/// A turn of the route: signed angle (positive = left / counter-clockwise).
#[derive(Debug, Clone)]
struct Turn {
    at: [f32; 3],
    distance: f32,
    angle: f32,
    heading_after: f32,
}

fn signed_delta(h_in: f32, h_out: f32) -> f32 {
    let mut d = h_out - h_in;
    while d > 180.0 {
        d -= 360.0;
    }
    while d <= -180.0 {
        d += 360.0;
    }
    d
}

/// Turns of a polyline. Consecutive same-direction bends less than `GAP` metres apart are merged,
/// so a curve drawn with several shallow nodes counts as one turn.
fn detect_turns(segs: &[([f32; 3], [f32; 3])]) -> Vec<Turn> {
    const MIN_BEND: f32 = 4.0;
    const GAP: f32 = 30.0;
    const MIN_TURN: f32 = 30.0;
    let mut out = Vec::new();
    let mut along = 0.0f32;
    // (signed sum, first vertex, distance at first vertex, distance at last bend, heading after)
    let mut acc: Option<(f32, [f32; 3], f32, f32, f32)> = None;
    let flush = |acc: &mut Option<(f32, [f32; 3], f32, f32, f32)>, out: &mut Vec<Turn>| {
        if let Some((sum, at, d0, _, h)) = acc.take() {
            if sum.abs() >= MIN_TURN {
                out.push(Turn {
                    at,
                    distance: d0,
                    angle: sum,
                    heading_after: h,
                });
            }
        }
    };
    for w in segs.windows(2) {
        along += dist2(w[0].0, w[0].1);
        let h_in = heading_deg(w[0].1[0] - w[0].0[0], w[0].1[1] - w[0].0[1]);
        let h_out = heading_deg(w[1].1[0] - w[1].0[0], w[1].1[1] - w[1].0[1]);
        let d = signed_delta(h_in, h_out);
        if d.abs() < MIN_BEND {
            if acc.is_some_and(|a| along - a.3 > GAP) {
                flush(&mut acc, &mut out);
            }
            continue;
        }
        match acc.as_mut() {
            Some(a) if a.0.signum() == d.signum() && along - a.3 <= GAP => {
                a.0 += d;
                a.3 = along;
                a.4 = h_out;
            }
            _ => {
                flush(&mut acc, &mut out);
                acc = Some((d, w[0].1, along, along, h_out));
            }
        }
    }
    flush(&mut acc, &mut out);
    out
}

/// Parse a caller route endpoint: `[x, y]` / `[x, y, z]` in GTA coordinates, `{x, y}` or a place name.
pub fn parse_route_point(v: &serde_json::Value) -> Result<RoutePoint, String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Ok(RoutePoint::Place(s.trim().to_string())),
        Value::Array(a) if a.len() >= 2 => match (a[0].as_f64(), a[1].as_f64()) {
            (Some(x), Some(y)) => Ok(RoutePoint::Xy(x as f32, y as f32)),
            _ => Err(format!("{v} deve ter números [x, y]")),
        },
        Value::Object(o) => match (
            o.get("x").and_then(Value::as_f64),
            o.get("y").and_then(Value::as_f64),
        ) {
            (Some(x), Some(y)) => Ok(RoutePoint::Xy(x as f32, y as f32)),
            _ => Err(format!("{v} deve ter campos numéricos x e y")),
        },
        _ => Err(format!(
            "informe [x, y] em coordenadas do GTA ou o nome de um lugar; recebido {v}"
        )),
    }
}

/// Resolve a route endpoint to GTA `(x, y)` plus the place label when it was a name.
pub fn resolve_route_point(
    session: &EngineSession,
    p: &RoutePoint,
) -> Result<(f32, f32, Option<String>), String> {
    resolve_point(session, p)
}

fn resolve_point(
    session: &EngineSession,
    p: &RoutePoint,
) -> Result<(f32, f32, Option<String>), String> {
    match p {
        RoutePoint::Xy(x, y) => Ok((*x, *y, None)),
        RoutePoint::Place(q) => resolve_place_xy(session, q).map(|(x, y, l)| (x, y, Some(l))),
    }
}

/// Shortest route on the game's path network between two points, with lane offsets, terrain
/// heights, turn list and optional Modo Diretor keyframes.
pub fn world_route(
    session: &EngineSession,
    from: &RoutePoint,
    to: &RoutePoint,
    opts: &RouteOptions<'_>,
) -> Result<Value, String> {
    let net = get_road_network(session)?;
    let mode = RoadKind::parse(opts.mode)?;
    let use_lane = match opts.lane.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("right") => mode == RoadKind::Vehicle,
        Some("center") | Some("centre") => false,
        Some(o) => return Err(format!("lane '{o}' inválido; use 'right' ou 'center'")),
    };
    let (fx, fy, from_label) = resolve_point(session, from)?;
    let (tx, ty, to_label) = resolve_point(session, to)?;

    let node_ok = |n: &RoadNode| {
        n.kind == mode
            && (opts.allow_emergency_only || !n.emergency_only)
            && (!opts.avoid_highways || !n.highway)
    };
    let edge_ok = |a: u32, e: &RoadEdge| {
        node_ok(&net.nodes[a as usize])
            && node_ok(&net.nodes[e.to as usize])
            && (mode != RoadKind::Vehicle || opts.allow_wrong_way || e.lanes_forward != Some(0))
    };
    let snap = opts.max_snap_m.clamp(10.0, 3000.0);
    let start = net.nearest_link(fx, fy, snap, &node_ok).ok_or_else(|| {
        format!("Nenhuma via do tipo '{mode:?}' a menos de {snap} m da origem ({fx:.1}, {fy:.1}). Aumente `max_snap_m` ou confira o modo (vehicle/ped/boat) e as restrições (allow_emergency_only, avoid_highways).")
    })?;
    let goal = net.nearest_link(tx, ty, snap, &node_ok).ok_or_else(|| {
        format!("Nenhuma via do tipo '{mode:?}' a menos de {snap} m do destino ({tx:.1}, {ty:.1}). Aumente `max_snap_m` ou confira o modo e as restrições.")
    })?;

    let pos = |u: u32| net.nodes[u as usize].pos;
    let Some(found) = net.find_path(&start, &goal, &edge_ok) else {
        let fa = net.nodes[start.a as usize].flood_fill;
        let fb = net.nodes[goal.a as usize].flood_fill;
        return Err(format!(
            "Sem caminho na rede '{mode:?}' entre ({fx:.1}, {fy:.1}) e ({tx:.1}, {ty:.1}) com as restrições atuais. Origem na rede {fa}, destino na rede {fb} (flood fill; números diferentes = redes desconectadas). Tente allow_emergency_only=true, avoid_highways=false ou allow_wrong_way=true."
        ));
    };
    let direct = found.direct;
    let chain = found.chain;

    let seg_info = |a: u32, b: u32| -> (Option<u8>, Option<u8>, f32, bool, bool, bool, bool) {
        let (na, nb) = (&net.nodes[a as usize], &net.nodes[b as usize]);
        let e = net.edge_between(a, b);
        let back = net.edge_between(b, a);
        (
            e.and_then(|e| e.lanes_forward),
            e.and_then(|e| e.lanes_backward),
            e.map_or(0.0, |e| e.median_width),
            na.emergency_only || nb.emergency_only,
            na.highway || nb.highway,
            e.is_some_and(|e| e.traffic_light > 0) || back.is_some_and(|e| e.traffic_light > 0),
            e.is_some_and(|e| e.train_crossing),
        )
    };
    let mut segs: Vec<Seg> = Vec::new();
    let mut push = |a: [f32; 3],
                    b: [f32; 3],
                    info: (Option<u8>, Option<u8>, f32, bool, bool, bool, bool),
                    offroad: bool| {
        if dist3(a, b) > 0.05 {
            segs.push(Seg {
                a,
                b,
                offroad,
                lanes_forward: info.0,
                lanes_backward: info.1,
                median: info.2,
                emergency_only: info.3,
                highway: info.4,
                traffic_light: info.5,
                train_crossing: info.6,
            });
        }
    };
    let no_info = (None, None, 0.0, false, false, false, false);
    let from_ground = [fx, fy, start.point[2]];
    let to_ground = [tx, ty, goal.point[2]];
    // A point within a lane and a half of the centre line is already on the road.
    let on_road = 1.5 * LANE_WIDTH_M;
    if opts.include_offroad_legs && start.dist > on_road {
        push(from_ground, start.point, no_info, true);
    }
    if direct {
        let (a, b) = found.direct_link;
        push(start.point, goal.point, seg_info(a, b), false);
    } else {
        let first = chain[0];
        let other = if first == start.a { start.b } else { start.a };
        push(start.point, pos(first), seg_info(other, first), false);
        for w in chain.windows(2) {
            push(pos(w[0]), pos(w[1]), seg_info(w[0], w[1]), false);
        }
        let last = *chain.last().unwrap_or(&first);
        let other = if last == goal.a { goal.b } else { goal.a };
        push(pos(last), goal.point, seg_info(last, other), false);
    }
    if opts.include_offroad_legs && goal.dist > on_road {
        push(goal.point, to_ground, no_info, true);
    }
    if segs.is_empty() {
        return Err(
            "Origem e destino caem no mesmo ponto da rede; não há rota a percorrer.".into(),
        );
    }

    // Resample long stretches so heights follow the terrain.
    let step = opts.max_step_m.clamp(2.0, 200.0);
    let mut fine: Vec<Seg> = Vec::new();
    for s in &segs {
        let pieces = (dist2(s.a, s.b) / step).ceil().max(1.0) as usize;
        for k in 0..pieces {
            let mut piece = s.clone();
            piece.a = lerp3(s.a, s.b, k as f32 / pieces as f32);
            piece.b = lerp3(s.a, s.b, (k + 1) as f32 / pieces as f32);
            fine.push(piece);
        }
    }

    // Directions, lane offsets and per-point placement.
    let dirs: Vec<(f32, f32)> = fine
        .iter()
        .map(|s| {
            let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
            let l = dx.hypot(dy).max(1e-4);
            (dx / l, dy / l)
        })
        .collect();
    let offs: Vec<f32> = fine
        .iter()
        .map(|s| {
            if use_lane && !s.offroad {
                lane_offset(s.lanes_forward, s.lanes_backward, s.median).unwrap_or(0.0)
            } else {
                0.0
            }
        })
        .collect();
    let mut points: Vec<([f32; 3], f32, f32, bool)> = Vec::new(); // (pos on centre line + offset, heading, offset, offroad)
    for i in 0..=fine.len() {
        let (centre, din, dout, oin, oout, offroad) = if i == 0 {
            (
                fine[0].a,
                dirs[0],
                dirs[0],
                offs[0],
                offs[0],
                fine[0].offroad,
            )
        } else if i == fine.len() {
            let k = fine.len() - 1;
            (
                fine[k].b,
                dirs[k],
                dirs[k],
                offs[k],
                offs[k],
                fine[k].offroad,
            )
        } else {
            (
                fine[i].a,
                dirs[i - 1],
                dirs[i],
                offs[i - 1],
                offs[i],
                fine[i - 1].offroad && fine[i].offroad,
            )
        };
        let rin = (din.1, -din.0);
        let rout = (dout.1, -dout.0);
        let dot = rin.0 * rout.0 + rin.1 * rout.1;
        let (ox, oy) = if (oin - oout).abs() < 0.01 && 1.0 + dot > 0.3 {
            let m = oin / (1.0 + dot);
            ((rin.0 + rout.0) * m, (rin.1 + rout.1) * m)
        } else {
            (
                (rin.0 * oin + rout.0 * oout) * 0.5,
                (rin.1 * oin + rout.1 * oout) * 0.5,
            )
        };
        let hd = (din.0 + dout.0, din.1 + dout.1);
        let heading = if hd.0.hypot(hd.1) < 1e-3 {
            heading_deg(dout.0, dout.1)
        } else {
            heading_deg(hd.0, hd.1)
        };
        points.push((
            [centre[0] + ox, centre[1] + oy, centre[2]],
            heading,
            (oin + oout) * 0.5,
            offroad,
        ));
    }

    let pivot = mode.pivot_above_ground();
    let mut col_hits = 0usize;
    let mut cumulative = 0.0f32;
    let mut waypoints = Vec::with_capacity(points.len());
    let mut placed: Vec<[f32; 3]> = Vec::with_capacity(points.len());
    for (i, (p, heading, off, offroad)) in points.iter().enumerate() {
        let (gz, measured) = ground_near(session, p[0], p[1], p[2]);
        if measured {
            col_hits += 1;
        }
        let world = [p[0], p[1], gz + pivot];
        if i > 0 {
            cumulative += dist3(placed[i - 1], world);
        }
        placed.push(world);
        waypoints.push(json!({
            "pos": p3(world),
            "ground_z": r2(gz),
            "rotZ": r2(*heading),
            "distance_m": r2(cumulative),
            "lane_offset_m": r2(*off),
            "offroad": offroad,
        }));
    }

    let turns: Vec<Value> = detect_turns(&segs.iter().map(|s| (s.a, s.b)).collect::<Vec<_>>())
        .into_iter()
        .map(|t| {
            json!({
                "at": p3(t.at),
                "distance_m": r2(t.distance),
                "direction": if t.angle > 0.0 { "esquerda" } else { "direita" },
                "angle_deg": r2(t.angle.abs()),
                "heading_after_rotZ": r2(t.heading_after),
            })
        })
        .collect();

    let road_len: f32 = segs
        .iter()
        .filter(|s| !s.offroad)
        .map(|s| dist2(s.a, s.b))
        .sum();
    let off_len: f32 = segs
        .iter()
        .filter(|s| s.offroad)
        .map(|s| dist2(s.a, s.b))
        .sum();
    let emergency_m: f32 = segs
        .iter()
        .filter(|s| s.emergency_only)
        .map(|s| dist2(s.a, s.b))
        .sum();
    let highway_m: f32 = segs
        .iter()
        .filter(|s| s.highway)
        .map(|s| dist2(s.a, s.b))
        .sum();
    let wrong_way = segs.iter().filter(|s| s.lanes_forward == Some(0)).count();
    let unknown_lanes = segs
        .iter()
        .filter(|s| !s.offroad && mode == RoadKind::Vehicle && s.lanes_forward.is_none())
        .count();

    let mut warnings: Vec<String> = Vec::new();
    if start.dist > 15.0 {
        warnings.push(format!("A origem está a {:.0} m da via mais próxima; o trecho até a via é uma linha reta fora da rede (pode atravessar obstáculos).", start.dist));
    }
    if goal.dist > 15.0 {
        warnings.push(format!("O destino está a {:.0} m do fim da via na rede do jogo; o último trecho é uma linha reta fora da rede (confira com gta_director_capture_frame).", goal.dist));
    }
    if emergency_m > 0.0 {
        warnings.push(format!(
            "{emergency_m:.0} m da rota usam vias marcadas no jogo como 'só emergência' (o trânsito comum não circula nelas: bases, becos, trilhas). Use allow_emergency_only=false para evitá-las."
        ));
    }
    for (query, label) in [(from, &from_label), (to, &to_label)] {
        if let (RoutePoint::Place(q), Some(l)) = (query, label) {
            let l = l.to_lowercase();
            let words: Vec<String> = q
                .to_lowercase()
                .split_whitespace()
                .filter(|w| w.chars().count() >= 4)
                .map(str::to_string)
                .collect();
            if !words.is_empty() && !words.iter().any(|w| l.contains(w.as_str())) {
                warnings.push(format!("O lugar '{q}' foi interpretado como '{l}'; confira se é o lugar certo ou passe coordenadas [x, y]."));
            }
        }
    }
    if wrong_way > 0 {
        warnings.push(format!(
            "{wrong_way} trecho(s) na contramão de via de mão única (allow_wrong_way=true)."
        ));
    }
    if unknown_lanes > 0 {
        warnings.push(format!(
            "{unknown_lanes} trecho(s) sem dados de faixa; nesses o veículo fica no centro da via."
        ));
    }

    let keyframes = opts.keyframes.as_ref().map(|k| {
        let speed = k.speed_mps.unwrap_or(match mode {
            RoadKind::Vehicle => 14.0,
            RoadKind::Ped => 4.0,
            RoadKind::Boat => 10.0,
        }).max(0.1);
        let mut kfs = Vec::new();
        let mut t = k.start_time;
        for (i, w) in placed.iter().enumerate() {
            if i > 0 {
                t += dist3(placed[i - 1], *w) / speed;
            }
            kfs.push(json!({
                "id": format!("{}_r{i}", k.id_prefix),
                "time": (t * 1000.0).round() / 1000.0,
                "pos": p3(*w),
                "rotX": 0.0,
                "rotY": 0.0,
                "rotZ": r2(points[i].1),
                "scale": 1.0,
                "easing": "linear",
            }));
        }
        json!({
            "speed_mps": speed,
            "start_time": k.start_time,
            "end_time": (t * 1000.0).round() / 1000.0,
            "duration_s": ((t - k.start_time) * 1000.0).round() / 1000.0,
            "keyframes": kfs,
            "wheelSpinSpeed_suggestion": if mode == RoadKind::Vehicle { Some(r2(speed / 1.05)) } else { None },
            "usage": "Cole em `actors[i].keyframes` (pos já é o pivô: veículo chão + 0.85, ped chão + 1.0; rotZ já aponta no sentido da via). Velocidade constante; para frear no fim, troque o easing do penúltimo keyframe por 'ease_out'."
        })
    });

    Ok(json!({
        "mode": mode,
        "from": {
            "requested": [r2(fx), r2(fy)],
            "place": from_label,
            "snapped": p3(start.point),
            "snap_distance_m": r2(start.dist),
        },
        "to": {
            "requested": [r2(tx), r2(ty)],
            "place": to_label,
            "snapped": p3(goal.point),
            "snap_distance_m": r2(goal.dist),
        },
        "distance_m": r2(road_len + if opts.include_offroad_legs { off_len } else { 0.0 }),
        "road_distance_m": r2(road_len),
        "offroad_distance_m": r2(if opts.include_offroad_legs { off_len } else { 0.0 }),
        "lane": if use_lane { "right" } else { "center" },
        "path_nodes": chain.len(),
        "waypoint_count": waypoints.len(),
        "waypoints": waypoints,
        "turns": turns,
        "route_features": {
            "emergency_only_m": r2(emergency_m),
            "highway_m": r2(highway_m),
            "traffic_light_segments": segs.iter().filter(|s| s.traffic_light).count(),
            "train_crossings": segs.iter().filter(|s| s.train_crossing).count(),
            "wrong_way_segments": wrong_way,
        },
        "heights": {
            "col_raycast_points": col_hits,
            "path_node_points": placed.len() - col_hits,
            "note": "z de cada waypoint = superfície .col mais próxima da altura do nó (±3 m); sem acerto, usa a altura do nó."
        },
        "warnings": warnings,
        "director_keyframes": keyframes,
        "network": network_summary(&net),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gta_formats::{NaviNode, PathLink, PathNode};

    fn node(
        id: u16,
        pos: [f32; 3],
        link_start: u16,
        links: u32,
        flags: u32,
        vehicle: bool,
    ) -> PathNode {
        PathNode {
            area_id: 0,
            node_id: id,
            pos,
            link_start,
            width: 0.0,
            flood_fill: 1,
            flags: links | flags,
            is_vehicle: vehicle,
            raw_unknown: [0; 10],
        }
    }
    fn link(to: u16, navi: u16) -> PathLink {
        PathLink {
            area_id: 0,
            node_id: to,
            navi_area: 0,
            navi_id: navi,
            length: 0,
            intersection_flags: 0,
        }
    }
    fn navi(target: u16, dir: [f32; 2], left: u32, right: u32) -> NaviNode {
        NaviNode {
            pos: [0.0, 0.0],
            target_area: 0,
            target_node: target,
            dir,
            flags: (left << 8) | (right << 11),
        }
    }

    /// Square block: 0(0,0) - 1(0,100) - 2(100,100) - 3(100,0) - 0, plus a one-way shortcut 0 -> 2
    /// (navi points to node 0, all lanes run towards 0, so 0 -> 2 is the wrong way).
    fn network() -> RoadNetwork {
        let nodes = vec![
            node(0, [0.0, 0.0, 10.0], 0, 3, 0, true),
            node(1, [0.0, 100.0, 10.0], 3, 2, 0, true),
            node(2, [100.0, 100.0, 10.0], 5, 3, 0, true),
            node(3, [100.0, 0.0, 10.0], 8, 2, 1 << 8, true),
        ];
        let links = vec![
            link(1, 0),
            link(3, 3),
            link(2, 4), // node 0
            link(0, 0),
            link(2, 1), // node 1
            link(1, 1),
            link(3, 2),
            link(0, 4), // node 2
            link(2, 2),
            link(0, 3), // node 3
        ];
        let navi_nodes = vec![
            navi(0, [0.0, -1.0], 1, 1),
            navi(1, [-1.0, 0.0], 1, 1),
            navi(2, [0.0, 1.0], 1, 1),
            navi(0, [-1.0, 0.0], 1, 1),
            navi(0, [-0.71, -0.71], 0, 2),
        ];
        let f = NodesFile {
            vehicle_node_count: 4,
            ped_node_count: 0,
            nodes,
            navi_nodes,
            links,
            trailing_bytes: 0,
            filler: Vec::new(),
            trailing: Vec::new(),
        };
        RoadNetwork::from_files(vec![(0, f, "test".into())], vec![], vec![])
    }

    #[test]
    fn heading_convention_matches_director() {
        assert_eq!(heading_deg(0.0, 1.0), 0.0);
        assert_eq!(heading_deg(-1.0, 0.0), 90.0);
        assert_eq!(heading_deg(0.0, -1.0), 180.0);
        assert_eq!(heading_deg(1.0, 0.0), 270.0);
    }

    #[test]
    fn lanes_follow_navi_direction() {
        let net = network();
        let shortcut_back = net.edge_between(2, 0).unwrap();
        assert_eq!(
            (shortcut_back.lanes_forward, shortcut_back.lanes_backward),
            (Some(2), Some(0))
        );
        let shortcut = net.edge_between(0, 2).unwrap();
        assert_eq!(
            (shortcut.lanes_forward, shortcut.lanes_backward),
            (Some(0), Some(2))
        );
        assert_eq!(lane_offset(Some(1), Some(1), 0.0), Some(2.5));
        assert_eq!(lane_offset(Some(2), Some(0), 0.0), Some(2.5));
        assert_eq!(lane_offset(Some(1), Some(0), 0.0), Some(0.0));
        assert_eq!(lane_offset(Some(0), Some(2), 0.0), None);
    }

    #[test]
    fn gradual_curves_count_as_one_turn() {
        // East along y=0, then a right-hand curve to the south in four 22.5° steps, 10 m apart.
        let mut pts = vec![[0.0f32, 0.0, 0.0], [100.0, 0.0, 0.0]];
        let mut h = 270.0f32; // east
        for _ in 0..4 {
            h -= 22.5; // clockwise = right
            let r = h.to_radians();
            let last = *pts.last().unwrap();
            pts.push([last[0] - 10.0 * r.sin(), last[1] + 10.0 * r.cos(), 0.0]);
        }
        let last = *pts.last().unwrap();
        pts.push([last[0], last[1] - 100.0, 0.0]);
        let segs: Vec<_> = pts.windows(2).map(|w| (w[0], w[1])).collect();
        let turns = detect_turns(&segs);
        assert_eq!(turns.len(), 1, "{turns:?}");
        assert!(
            (turns[0].angle + 90.0).abs() < 0.5,
            "right turn of 90°: {}",
            turns[0].angle
        );
        assert!((turns[0].heading_after - 180.0).abs() < 0.5);
        // A single sharp left turn.
        let left = detect_turns(&[
            ([0.0, 0.0, 0.0], [0.0, 50.0, 0.0]),
            ([0.0, 50.0, 0.0], [-50.0, 50.0, 0.0]),
        ]);
        assert_eq!(left.len(), 1);
        assert!((left[0].angle - 90.0).abs() < 0.5);
    }

    #[test]
    fn nearest_link_projects_onto_segment() {
        let net = network();
        let hit = net.nearest_link(3.0, 40.0, 50.0, &|_| true).unwrap();
        assert!((hit.dist - 3.0).abs() < 1e-3, "{}", hit.dist);
        assert!((hit.point[1] - 40.0).abs() < 1e-3);
    }

    fn hit(net: &RoadNetwork, x: f32, y: f32) -> LinkHit {
        net.nearest_link(x, y, 10.0, &|_| true).unwrap()
    }

    #[test]
    fn route_avoids_wrong_way_shortcut() {
        let net = network();
        // Near node 0 on link 0-1, to near node 2 on link 1-2.
        let (s, g) = (hit(&net, 0.0, 1.0), hit(&net, 99.0, 100.0));
        let lawful = |_: u32, e: &RoadEdge| e.lanes_forward != Some(0);
        let p = net.find_path(&s, &g, &lawful).unwrap();
        assert_eq!(p.chain, vec![1], "goes 0 -> 1 -> 2 along the block");
        // Going 2 -> 0 the shortcut is the legal direction and the shortest.
        let (s2, g2) = (hit(&net, 70.0, 70.0), hit(&net, 30.0, 30.0));
        let p2 = net.find_path(&s2, &g2, &lawful).unwrap();
        assert!(
            p2.direct,
            "both points on the shortcut, driven in its legal direction"
        );
        assert_eq!(p2.direct_link, (2, 0));
        // 0 -> 2 on the shortcut is illegal, so the route leaves it.
        let p3 = net.find_path(&g2, &s2, &lawful).unwrap();
        assert!(!p3.direct);
    }

    #[test]
    fn route_respects_node_restrictions() {
        let net = network();
        let (s, g) = (hit(&net, 50.0, 1.0), hit(&net, 99.0, 50.0));
        // Forbid the emergency-only node 3: the link 0-3 and 3-2 vanish, path goes around via 0, 1, 2.
        let no_emergency = |a: u32, e: &RoadEdge| {
            !net.nodes[a as usize].emergency_only
                && !net.nodes[e.to as usize].emergency_only
                && e.lanes_forward != Some(0)
        };
        let s_ok = net.nearest_link(50.0, 1.0, 10.0, &|n: &RoadNode| !n.emergency_only);
        assert!(
            s_ok.is_none(),
            "the only link near (50, 1) touches the emergency node"
        );
        let p = net
            .find_path(&s, &g, &|_, e| e.lanes_forward != Some(0))
            .unwrap();
        assert_eq!(p.chain, vec![3]);
        assert!(net.find_path(&s, &g, &no_emergency).is_none());
    }
}
