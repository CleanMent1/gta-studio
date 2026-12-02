//! Editable, file-independent view of the whole San Andreas path network (all 64 `nodesN.dat`).
//!
//! Nodes and navi nodes are addressed by stable keys instead of `(area, id)`, because editing
//! renumbers them: a node's area follows its position, vehicle nodes precede pedestrian nodes in
//! each file, and ids are dense. [`PathGraph::to_files`] assigns the final ids and rewrites every
//! reference across files. Retail facts it relies on (checked against all 64 retail files):
//! - a navi node lives in the area containing its position and is shared by both directions of
//!   its link;
//! - its target is the endpoint with the lower `(area, id)` and `dir` points at that target;
//! - pedestrian links store navi `(0, 0)`;
//! - flood-fill ids are uniform within a connected network and distinct between networks.

use crate::paths::{
    path_area_for_point, NaviNode, NodesFile, PathLink, PathNode, NEW_NODE_RAW_UNKNOWN,
    PATH_AREA_COUNT,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Keys of nodes/navis loaded from files: `area << 16 | id`. Keys at or above this are new.
pub const FIRST_NEW_KEY: u32 = (PATH_AREA_COUNT as u32) << 16;

/// Stable key of an existing node or navi node.
pub fn path_key(area: u16, id: u16) -> u32 {
    (u32::from(area) << 16) | u32::from(id)
}

/// One directed link of an editable node.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EditLink {
    /// Key of the linked node.
    pub to: u32,
    /// Key of the navi node (vehicle links); `None` for pedestrian links.
    pub navi: Option<u32>,
    pub length: u8,
    pub intersection_flags: u8,
}

/// An editable path node.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EditNode {
    pub key: u32,
    pub is_vehicle: bool,
    pub pos: [f32; 3],
    pub width: f32,
    pub flood_fill: u8,
    /// Node flags; bits 0-3 (link count) are recomputed from `links` on save.
    pub flags: u32,
    pub links: Vec<EditLink>,
}

/// An editable navi (lane) node.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EditNavi {
    pub key: u32,
    pub pos: [f32; 2],
    /// Unit direction pointing at `target`.
    pub dir: [f32; 2],
    pub flags: u32,
    /// Key of the endpoint `dir` points at.
    pub target: u32,
}

/// The whole path network as edited by the user.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PathGraph {
    pub nodes: Vec<EditNode>,
    pub navis: Vec<EditNavi>,
}

impl PathGraph {
    /// Build the editable graph from the 64 area files (index = area id; missing areas allowed).
    pub fn from_files(files: &[Option<NodesFile>]) -> Self {
        let mut g = PathGraph::default();
        for (area, f) in files.iter().enumerate() {
            let Some(f) = f else { continue };
            let area = area as u16;
            for (i, n) in f.nodes.iter().enumerate() {
                g.nodes.push(EditNode {
                    key: path_key(area, i as u16),
                    is_vehicle: n.is_vehicle,
                    pos: n.pos,
                    width: n.width,
                    flood_fill: n.flood_fill,
                    flags: n.flags,
                    links: f
                        .links_of(n)
                        .iter()
                        .map(|l| EditLink {
                            to: path_key(l.area_id, l.node_id),
                            navi: n.is_vehicle.then(|| path_key(l.navi_area, l.navi_id)),
                            length: l.length,
                            intersection_flags: l.intersection_flags,
                        })
                        .collect(),
                });
            }
            for (i, nv) in f.navi_nodes.iter().enumerate() {
                g.navis.push(EditNavi {
                    key: path_key(area, i as u16),
                    pos: nv.pos,
                    dir: nv.dir,
                    flags: nv.flags,
                    target: path_key(nv.target_area, nv.target_node),
                });
            }
        }
        g
    }

    /// Give connected networks consistent flood-fill ids after links were added or removed.
    /// Each network keeps the id most of its nodes already have; when two networks claim the
    /// same id the larger keeps it and the other gets an unused id. An unedited retail graph is
    /// left unchanged.
    pub fn normalize_flood_fill(&mut self) {
        let index: HashMap<u32, usize> =
            self.nodes.iter().enumerate().map(|(i, n)| (n.key, i)).collect();
        // Undirected adjacency within the same node kind.
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            for l in &n.links {
                if let Some(&j) = index.get(&l.to) {
                    if self.nodes[j].is_vehicle == n.is_vehicle {
                        adj[i].push(j);
                        adj[j].push(i);
                    }
                }
            }
        }
        let mut comp = vec![usize::MAX; self.nodes.len()];
        let mut comps: Vec<Vec<usize>> = Vec::new();
        for s in 0..self.nodes.len() {
            if comp[s] != usize::MAX {
                continue;
            }
            let c = comps.len();
            let mut members = vec![s];
            comp[s] = c;
            let mut k = 0;
            while k < members.len() {
                let u = members[k];
                k += 1;
                for &v in &adj[u] {
                    if comp[v] == usize::MAX {
                        comp[v] = c;
                        members.push(v);
                    }
                }
            }
            comps.push(members);
        }
        for is_vehicle in [true, false] {
            let mut list: Vec<(usize, u8)> = Vec::new();
            for (c, members) in comps.iter().enumerate() {
                if self.nodes[members[0]].is_vehicle != is_vehicle {
                    continue;
                }
                let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
                for &m in members {
                    *counts.entry(self.nodes[m].flood_fill).or_insert(0) += 1;
                }
                let majority = counts
                    .iter()
                    .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
                    .map(|(id, _)| *id)
                    .unwrap_or(1);
                list.push((c, majority));
            }
            // Bigger networks claim their id first.
            list.sort_by(|a, b| comps[b.0].len().cmp(&comps[a.0].len()).then(a.0.cmp(&b.0)));
            let mut used: HashSet<u8> = HashSet::new();
            let mut assigned: Vec<(usize, u8)> = Vec::new();
            let mut pending: Vec<usize> = Vec::new();
            for (c, id) in list {
                if id != 0 && used.insert(id) {
                    assigned.push((c, id));
                } else {
                    pending.push(c);
                }
            }
            let mut next = 1u8;
            for c in pending {
                while used.contains(&next) && next < u8::MAX {
                    next += 1;
                }
                used.insert(next);
                assigned.push((c, next));
            }
            for (c, id) in assigned {
                for &m in &comps[c] {
                    self.nodes[m].flood_fill = id;
                }
            }
        }
    }

    /// Lay the graph out into the 64 area files, renumbering nodes and navis and rewriting every
    /// reference. `originals` (index = area) supply the verbatim filler/trailing sections and the
    /// unknown node bytes of nodes that keep their key; `raw_unknown` maps a key to its bytes.
    pub fn to_files(
        &self,
        originals: &[Option<NodesFile>],
        raw_unknown: &HashMap<u32, [u8; 10]>,
    ) -> Result<Vec<NodesFile>, String> {
        let node_by_key: HashMap<u32, &EditNode> = self.nodes.iter().map(|n| (n.key, n)).collect();
        if node_by_key.len() != self.nodes.len() {
            return Err("há nós com a mesma chave".into());
        }
        // Retail files hold some nodes just outside their area's square, so an item stays in its
        // home file unless the user moved it; only moved or new items follow their position.
        let orig_node_pos = |key: u32| -> Option<[f32; 3]> {
            if key >= FIRST_NEW_KEY {
                return None;
            }
            let f = originals.get((key >> 16) as usize)?.as_ref()?;
            f.nodes.get((key & 0xFFFF) as usize).map(|n| n.pos)
        };
        let orig_navi_pos = |key: u32| -> Option<[f32; 2]> {
            if key >= FIRST_NEW_KEY {
                return None;
            }
            let f = originals.get((key >> 16) as usize)?.as_ref()?;
            f.navi_nodes.get((key & 0xFFFF) as usize).map(|n| n.pos)
        };
        let area_of = |pos: [f32; 3], key: u32| -> Result<u16, String> {
            if orig_node_pos(key) == Some(pos) {
                return Ok((key >> 16) as u16);
            }
            path_area_for_point(pos[0], pos[1]).ok_or_else(|| {
                format!(
                    "o nó {} está fora do mapa ({:.1}, {:.1}); os paths cobrem de -3000 a 3000",
                    key_label(key),
                    pos[0],
                    pos[1]
                )
            })
        };

        // 1. Node ids: per area, vehicle nodes first, nodes that stayed in their area before
        //    nodes that arrived (moved in or new), each group in key order.
        let mut per_area: Vec<Vec<&EditNode>> = vec![Vec::new(); PATH_AREA_COUNT];
        for n in &self.nodes {
            per_area[area_of(n.pos, n.key)? as usize].push(n);
        }
        let mut new_id: HashMap<u32, (u16, u16)> = HashMap::new();
        for (area, list) in per_area.iter_mut().enumerate() {
            let home = |k: u32| k < FIRST_NEW_KEY && (k >> 16) as usize == area;
            list.sort_by_key(|n| (!n.is_vehicle, !home(n.key), n.key));
            if list.len() > usize::from(u16::MAX) {
                return Err(format!("a área {area} passou do limite de nós"));
            }
            for (i, n) in list.iter().enumerate() {
                new_id.insert(n.key, (area as u16, i as u16));
            }
        }

        // 2. Navi ids: per area of the navi position, same ordering rule.
        let mut navi_per_area: Vec<Vec<&EditNavi>> = vec![Vec::new(); PATH_AREA_COUNT];
        for nv in &self.navis {
            let area = if orig_navi_pos(nv.key) == Some(nv.pos) {
                (nv.key >> 16) as u16
            } else {
                path_area_for_point(nv.pos[0], nv.pos[1]).ok_or_else(|| {
                    format!("a faixa {} está fora do mapa", key_label(nv.key))
                })?
            };
            navi_per_area[area as usize].push(nv);
        }
        let mut navi_id: HashMap<u32, (u16, u16)> = HashMap::new();
        for (area, list) in navi_per_area.iter_mut().enumerate() {
            let home = |k: u32| k < FIRST_NEW_KEY && (k >> 16) as usize == area;
            list.sort_by_key(|n| (!home(n.key), n.key));
            if list.len() > 1024 {
                return Err(format!(
                    "a área {area} ficou com {} faixas (navi nodes); o formato aceita até 1024",
                    list.len()
                ));
            }
            for (i, nv) in list.iter().enumerate() {
                navi_id.insert(nv.key, (area as u16, i as u16));
            }
        }

        // 3. Build each file.
        let mut out = Vec::with_capacity(PATH_AREA_COUNT);
        for area in 0..PATH_AREA_COUNT {
            let orig = originals.get(area).and_then(|o| o.as_ref());
            let template_raw = orig
                .and_then(|f| f.nodes.first())
                .map(|n| n.raw_unknown)
                .unwrap_or(NEW_NODE_RAW_UNKNOWN);
            let mut nodes = Vec::with_capacity(per_area[area].len());
            let mut links = Vec::new();
            for n in &per_area[area] {
                if n.links.len() > 15 {
                    return Err(format!(
                        "o nó {} tem {} ligações; o formato aceita até 15",
                        key_label(n.key),
                        n.links.len()
                    ));
                }
                let (a, id) = new_id[&n.key];
                let link_start = u16::try_from(links.len())
                    .map_err(|_| format!("a área {area} passou do limite de ligações"))?;
                for l in &n.links {
                    let &(ta, tid) = new_id.get(&l.to).ok_or_else(|| {
                        format!("o nó {} liga a um nó que não existe ({})", key_label(n.key), key_label(l.to))
                    })?;
                    let (navi_area, navi_idx) = match (n.is_vehicle, l.navi) {
                        (true, Some(k)) => *navi_id.get(&k).ok_or_else(|| {
                            format!("a ligação de {} usa uma faixa que não existe", key_label(n.key))
                        })?,
                        (true, None) => {
                            return Err(format!(
                                "a ligação de veículo {} → {} não tem faixa (navi node)",
                                key_label(n.key),
                                key_label(l.to)
                            ))
                        }
                        (false, _) => (0, 0),
                    };
                    links.push(PathLink {
                        area_id: ta,
                        node_id: tid,
                        navi_area,
                        navi_id: navi_idx,
                        length: l.length,
                        intersection_flags: l.intersection_flags,
                    });
                }
                nodes.push(PathNode {
                    area_id: a,
                    node_id: id,
                    pos: n.pos,
                    link_start,
                    width: n.width,
                    flood_fill: n.flood_fill,
                    flags: (n.flags & !0x0F) | n.links.len() as u32,
                    is_vehicle: n.is_vehicle,
                    raw_unknown: raw_unknown.get(&n.key).copied().unwrap_or(template_raw),
                });
            }
            let mut navi_nodes = Vec::with_capacity(navi_per_area[area].len());
            for nv in &navi_per_area[area] {
                let &(ta, tn) = new_id.get(&nv.target).ok_or_else(|| {
                    format!("a faixa {} aponta para um nó que não existe", key_label(nv.key))
                })?;
                navi_nodes.push(NaviNode {
                    pos: nv.pos,
                    target_area: ta,
                    target_node: tn,
                    dir: nv.dir,
                    flags: nv.flags,
                });
            }
            let vehicle_node_count = nodes.iter().filter(|n| n.is_vehicle).count();
            out.push(NodesFile {
                vehicle_node_count,
                ped_node_count: nodes.len() - vehicle_node_count,
                nodes,
                navi_nodes,
                links,
                trailing_bytes: orig.map_or(384, |f| f.trailing_bytes),
                filler: orig.map(|f| f.filler.clone()).unwrap_or_default(),
                trailing: orig.map(|f| f.trailing.clone()).unwrap_or_else(|| vec![0; 384]),
            });
        }

        // 4. A navi's target must be the endpoint with the lower (area, id); when renumbering
        //    swapped the order, point it at the other endpoint and mirror dir and lanes.
        let endpoints = navi_endpoints(self);
        for (key, &(area, idx)) in &navi_id {
            let Some(&(a, b)) = endpoints.get(key) else { continue };
            let (ia, ib) = (new_id[&a], new_id[&b]);
            let lower = if ia < ib { ia } else { ib };
            let nv = &mut out[area as usize].navi_nodes[idx as usize];
            if (nv.target_area, nv.target_node) != lower {
                nv.target_area = lower.0;
                nv.target_node = lower.1;
                nv.dir = [-nv.dir[0], -nv.dir[1]];
                let left = (nv.flags >> 8) & 0x07;
                let right = (nv.flags >> 11) & 0x07;
                nv.flags = (nv.flags & !(0x3F << 8)) | (right << 8) | (left << 11);
            }
        }
        Ok(out)
    }
}

/// The two node keys joined by each navi node (from the links that use it).
fn navi_endpoints(g: &PathGraph) -> HashMap<u32, (u32, u32)> {
    let mut out = HashMap::new();
    for n in &g.nodes {
        for l in &n.links {
            if let Some(k) = l.navi {
                out.entry(k).or_insert((n.key, l.to));
            }
        }
    }
    out
}

/// Human label of a key: `area:id` for loaded items, `novo #n` for new ones.
pub fn key_label(key: u32) -> String {
    if key >= FIRST_NEW_KEY {
        format!("novo #{}", key - FIRST_NEW_KEY)
    } else {
        format!("{}:{}", key >> 16, key & 0xFFFF)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::{parse_nodes_dat, write_nodes_dat};

    fn real_files() -> Option<Vec<(Vec<u8>, NodesFile)>> {
        let root = std::env::var("GTA_STUDIO_ROOT").ok()?;
        let img = crate::ImgArchive::open(&std::path::Path::new(&root).join("models").join("gta3.img")).ok()?;
        Some(
            (0..PATH_AREA_COUNT)
                .map(|a| {
                    let i = img.find_by_name(&format!("nodes{a}.dat")).unwrap();
                    let b = img.read_entry_bytes(i).unwrap();
                    let f = parse_nodes_dat(&b).unwrap();
                    (b, f)
                })
                .collect(),
        )
    }

    fn raw_map(files: &[Option<NodesFile>]) -> HashMap<u32, [u8; 10]> {
        let mut m = HashMap::new();
        for (a, f) in files.iter().enumerate() {
            if let Some(f) = f {
                for (i, n) in f.nodes.iter().enumerate() {
                    m.insert(path_key(a as u16, i as u16), n.raw_unknown);
                }
            }
        }
        m
    }

    /// Two-node vehicle road in area 0 plus a lone ped node, all keys loaded.
    fn tiny() -> (PathGraph, Vec<Option<NodesFile>>) {
        let p = |x: f32, y: f32| [x, y, 10.0];
        let g = PathGraph {
            nodes: vec![
                EditNode {
                    key: path_key(0, 0),
                    is_vehicle: true,
                    pos: p(-2990.0, -2990.0),
                    width: 0.0,
                    flood_fill: 1,
                    flags: 1,
                    links: vec![EditLink { to: path_key(0, 1), navi: Some(path_key(0, 0)), length: 10, intersection_flags: 0 }],
                },
                EditNode {
                    key: path_key(0, 1),
                    is_vehicle: true,
                    pos: p(-2980.0, -2990.0),
                    width: 0.0,
                    flood_fill: 1,
                    flags: 1,
                    links: vec![EditLink { to: path_key(0, 0), navi: Some(path_key(0, 0)), length: 10, intersection_flags: 0 }],
                },
                EditNode {
                    key: path_key(0, 2),
                    is_vehicle: false,
                    pos: p(-2985.0, -2985.0),
                    width: 1.0,
                    flood_fill: 5,
                    flags: 0,
                    links: vec![],
                },
            ],
            navis: vec![EditNavi {
                key: path_key(0, 0),
                pos: [-2985.0, -2990.0],
                dir: [-1.0, 0.0],
                flags: 16 | (1 << 8) | (2 << 11),
                target: path_key(0, 0),
            }],
        };
        (g, vec![None; PATH_AREA_COUNT])
    }

    #[test]
    fn new_vehicle_node_goes_before_ped_nodes_and_links_follow() {
        let (mut g, originals) = tiny();
        let new_key = FIRST_NEW_KEY;
        g.nodes.push(EditNode {
            key: new_key,
            is_vehicle: true,
            pos: [-2970.0, -2990.0, 10.0],
            width: 0.0,
            flood_fill: 1,
            flags: 0,
            links: vec![EditLink { to: path_key(0, 1), navi: Some(FIRST_NEW_KEY), length: 10, intersection_flags: 0 }],
        });
        g.nodes[1].links.push(EditLink { to: new_key, navi: Some(FIRST_NEW_KEY), length: 10, intersection_flags: 0 });
        g.navis.push(EditNavi { key: FIRST_NEW_KEY, pos: [-2975.0, -2990.0], dir: [-1.0, 0.0], flags: 16, target: path_key(0, 1) });
        let files = g.to_files(&originals, &HashMap::new()).unwrap();
        let f = &files[0];
        assert_eq!((f.vehicle_node_count, f.ped_node_count), (3, 1));
        assert!(!f.nodes[3].is_vehicle, "ped node moved after the new vehicle node");
        assert_eq!(f.nodes[2].link_count(), 1);
        assert_eq!(f.links_of(&f.nodes[2])[0].node_id, 1);
        assert_eq!(f.links_of(&f.nodes[1]).len(), 2);
        assert_eq!(f.navi_nodes.len(), 2);
        // Bytes parse back to the same structure.
        let back = parse_nodes_dat(&write_nodes_dat(f).unwrap()).unwrap();
        assert_eq!(back.nodes.len(), 4);
    }

    #[test]
    fn moving_a_node_across_areas_rewrites_references_and_navi_target() {
        let (mut g, originals) = tiny();
        // Node 0 (the navi target) moves into area 1: node 1 becomes the lower id of the pair.
        g.nodes[0].pos = [-2240.0, -2990.0, 10.0];
        let files = g.to_files(&originals, &HashMap::new()).unwrap();
        assert_eq!(files[1].nodes.len(), 1);
        assert_eq!(files[0].nodes.len(), 2);
        let link = &files[0].links_of(&files[0].nodes[0])[0];
        assert_eq!((link.area_id, link.node_id), (1, 0));
        let nv = &files[0].navi_nodes[0];
        assert_eq!((nv.target_area, nv.target_node), (0, 0));
        assert_eq!(nv.dir, [1.0, 0.0]);
        assert_eq!((nv.flags >> 8) & 7, 2, "lanes swapped with the direction");
        assert_eq!((nv.flags >> 11) & 7, 1);
    }

    #[test]
    fn rejects_dangling_links_and_too_many_links() {
        let (mut g, originals) = tiny();
        g.nodes[0].links[0].to = 12345;
        assert!(g.to_files(&originals, &HashMap::new()).unwrap_err().contains("não existe"));
        let (mut g, originals) = tiny();
        g.nodes[2].links = (0..16)
            .map(|_| EditLink { to: path_key(0, 2), navi: None, length: 0, intersection_flags: 0 })
            .collect();
        assert!(g.to_files(&originals, &HashMap::new()).unwrap_err().contains("até 15"));
    }

    #[test]
    fn flood_fill_merges_joined_networks_and_splits_cut_ones() {
        let (mut g, _) = tiny();
        g.nodes[1].flood_fill = 7;
        g.nodes.push(EditNode {
            key: FIRST_NEW_KEY,
            is_vehicle: true,
            pos: [-2000.0, -2000.0, 0.0],
            width: 0.0,
            flood_fill: 1,
            flags: 0,
            links: vec![],
        });
        g.normalize_flood_fill();
        assert_eq!(g.nodes[0].flood_fill, g.nodes[1].flood_fill);
        assert_ne!(g.nodes[3].flood_fill, g.nodes[0].flood_fill, "isolated node gets its own network");
    }

    /// The unedited retail network survives the edit model byte for byte (set GTA_STUDIO_ROOT).
    #[test]
    fn real_graph_round_trips_through_edit_model() {
        let Some(real) = real_files() else { return };
        let originals: Vec<Option<NodesFile>> = real.iter().map(|(_, f)| Some(f.clone())).collect();
        let mut g = PathGraph::from_files(&originals);
        g.normalize_flood_fill();
        let files = g.to_files(&originals, &raw_map(&originals)).unwrap();
        for (area, ((bytes, _), f)) in real.iter().zip(&files).enumerate() {
            assert_eq!(&write_nodes_dat(f).unwrap(), bytes, "nodes{area}.dat");
        }
    }
}
