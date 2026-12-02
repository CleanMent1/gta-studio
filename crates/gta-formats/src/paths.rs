//! GTA San Andreas path-node files (`nodes0.dat` … `nodes63.dat`).
//!
//! The game streams these 64 files from `models/gta3.img` (the loose copies in `data/Paths/` are
//! ignored by the game). Each file covers one 750×750 area of an 8×8 grid starting at (-3000, -3000):
//! `area = floor((y + 3000) / 750) * 8 + floor((x + 3000) / 750)`.
//!
//! Layout (little-endian), per <https://gtamods.com/wiki/Paths_(GTA_SA)> and checked against the
//! retail files:
//! - header: 5 × u32 = node count, vehicle node count, ped node count, navi node count, link count;
//! - path nodes, 28 bytes each (vehicle nodes first, then ped nodes);
//! - navi nodes, 14 bytes each (vehicle lanes between two nodes);
//! - links, 4 bytes each (area id, node id);
//! - 768 bytes of filler;
//! - navi links, 2 bytes per link (low 10 bits navi id, high 6 bits area id);
//! - link lengths, 1 byte per link;
//! - intersection flags, 1 byte per link;
//! - trailing bytes (192 in the wiki, 384 in every retail file), kept as `trailing_bytes`.

use serde::Serialize;

/// Side of one area of the path grid, in world units.
pub const PATH_AREA_SIZE: f32 = 750.0;
/// Number of areas per grid row/column.
pub const PATH_AREA_GRID: i32 = 8;
/// Total number of path areas (`nodes0.dat` … `nodes63.dat`).
pub const PATH_AREA_COUNT: usize = 64;

const HEADER_SIZE: usize = 20;
const NODE_SIZE: usize = 28;
const NAVI_SIZE: usize = 14;
const LINK_SIZE: usize = 4;
const FILLER_SIZE: usize = 768;

/// Area index (0..63) covering world point (x, y), or `None` outside the ±3000 map square.
pub fn path_area_for_point(x: f32, y: f32) -> Option<u16> {
    let col = ((x + 3000.0) / PATH_AREA_SIZE).floor() as i32;
    let row = ((y + 3000.0) / PATH_AREA_SIZE).floor() as i32;
    if !(0..PATH_AREA_GRID).contains(&col) || !(0..PATH_AREA_GRID).contains(&row) {
        return None;
    }
    Some((row * PATH_AREA_GRID + col) as u16)
}

/// One path node (vehicle, boat or pedestrian).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PathNode {
    pub area_id: u16,
    pub node_id: u16,
    /// World position in GTA coordinates (stored ×8 as i16).
    pub pos: [f32; 3],
    /// Index of the first entry of this node in the link section.
    pub link_start: u16,
    /// Path width in world units (stored ×8).
    pub width: f32,
    /// Route flood-fill id: 1 = normal traffic network, 2 = boats, higher = disconnected networks.
    pub flood_fill: u8,
    pub flags: u32,
    /// `true` for vehicle/boat nodes (first section), `false` for pedestrian nodes.
    pub is_vehicle: bool,
    /// Bytes 0-7 (runtime pointer + unused) and 14-15 (runtime route cost), kept verbatim so a
    /// rewritten file matches the original byte for byte.
    #[serde(skip)]
    pub raw_unknown: [u8; 10],
}

/// Unknown bytes of a node created from scratch: zero pointer, route cost 0x7FFE (as in retail).
pub const NEW_NODE_RAW_UNKNOWN: [u8; 10] = [0, 0, 0, 0, 0, 0, 0, 0, 0xFE, 0x7F];

impl PathNode {
    /// Number of links of this node (flags bits 0-3).
    pub fn link_count(&self) -> usize {
        (self.flags & 0x0F) as usize
    }
    /// Traffic density: 0 = full, 1 = high, 2 = medium, 3 = low (bits 4-5).
    pub fn traffic_level(&self) -> u8 {
        ((self.flags >> 4) & 0x03) as u8
    }
    /// Road-block node (bit 6).
    pub fn roadblock(&self) -> bool {
        self.flags & (1 << 6) != 0
    }
    /// Boat path (bit 7).
    pub fn boats(&self) -> bool {
        self.flags & (1 << 7) != 0
    }
    /// Only emergency vehicles use this node (bit 8).
    pub fn emergency_only(&self) -> bool {
        self.flags & (1 << 8) != 0
    }
    /// Highway node (bit 13).
    pub fn highway(&self) -> bool {
        self.flags & (1 << 13) != 0
    }
    /// Spawn probability 0..15 (bits 16-19).
    pub fn spawn_probability(&self) -> u8 {
        ((self.flags >> 16) & 0x0F) as u8
    }
    /// Parking node (bit 21).
    pub fn parking(&self) -> bool {
        self.flags & (1 << 21) != 0
    }
}

/// Navigation node: lane information for the vehicle link it belongs to.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NaviNode {
    /// World XY position (stored ×8).
    pub pos: [f32; 2],
    /// Target node (always the lower area/node id of the link).
    pub target_area: u16,
    pub target_node: u16,
    /// Unit direction towards the target node (stored ×100).
    pub dir: [f32; 2],
    pub flags: u32,
}

impl NaviNode {
    /// Path width copy (bits 0-7), in world units (stored ×8).
    pub fn width(&self) -> f32 {
        (self.flags & 0xFF) as f32 / 8.0
    }
    /// Lanes running against `dir` (bits 8-10).
    pub fn left_lanes(&self) -> u8 {
        ((self.flags >> 8) & 0x07) as u8
    }
    /// Lanes running along `dir` (bits 11-13).
    pub fn right_lanes(&self) -> u8 {
        ((self.flags >> 11) & 0x07) as u8
    }
    /// Traffic light behaviour (bits 16-17): 0 none, 1/2 = the two synchronised cycles.
    pub fn traffic_light(&self) -> u8 {
        ((self.flags >> 16) & 0x03) as u8
    }
    /// Railway crossing (bit 18).
    pub fn train_crossing(&self) -> bool {
        self.flags & (1 << 18) != 0
    }
}

/// One directed adjacency entry of a node.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PathLink {
    pub area_id: u16,
    pub node_id: u16,
    /// Navi node of this link (vehicle links only).
    pub navi_area: u16,
    pub navi_id: u16,
    /// Stored link length in whole units.
    pub length: u8,
    /// Bit 0 road cross, bit 1 pedestrian traffic light.
    pub intersection_flags: u8,
}

/// Parsed `nodesN.dat`.
#[derive(Debug, Clone, Serialize)]
pub struct NodesFile {
    pub vehicle_node_count: usize,
    pub ped_node_count: usize,
    pub nodes: Vec<PathNode>,
    pub navi_nodes: Vec<NaviNode>,
    pub links: Vec<PathLink>,
    /// Bytes after the last documented section (384 in retail files).
    pub trailing_bytes: usize,
    /// The 768-byte section between the links and the navi links, kept verbatim.
    #[serde(skip)]
    pub filler: Vec<u8>,
    /// The bytes after the intersection flags, kept verbatim.
    #[serde(skip)]
    pub trailing: Vec<u8>,
}

impl NodesFile {
    /// Links of `node` as a slice of `links`.
    pub fn links_of(&self, node: &PathNode) -> &[PathLink] {
        let start = node.link_start as usize;
        let end = (start + node.link_count()).min(self.links.len());
        if start >= end {
            return &[];
        }
        &self.links[start..end]
    }
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn i16_at(b: &[u8], o: usize) -> i16 {
    i16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// Parse one `nodesN.dat` file.
pub fn parse_nodes_dat(bytes: &[u8]) -> Result<NodesFile, String> {
    if bytes.len() < HEADER_SIZE {
        return Err(format!(
            "arquivo de nodes com {} bytes; o cabeçalho tem 20",
            bytes.len()
        ));
    }
    let node_count = u32_at(bytes, 0) as usize;
    let vehicle_count = u32_at(bytes, 4) as usize;
    let ped_count = u32_at(bytes, 8) as usize;
    let navi_count = u32_at(bytes, 12) as usize;
    let link_count = u32_at(bytes, 16) as usize;
    if vehicle_count + ped_count != node_count {
        return Err(format!(
            "cabeçalho inconsistente: {vehicle_count} nós de veículo + {ped_count} de pedestre ≠ {node_count}"
        ));
    }
    let nodes_off = HEADER_SIZE;
    let navi_off = nodes_off + node_count * NODE_SIZE;
    let links_off = navi_off + navi_count * NAVI_SIZE;
    let navi_links_off = links_off + link_count * LINK_SIZE + FILLER_SIZE;
    let lengths_off = navi_links_off + link_count * 2;
    let inter_off = lengths_off + link_count;
    let end = inter_off + link_count;
    if bytes.len() < end {
        return Err(format!(
            "arquivo de nodes truncado: {} bytes, as seções declaradas precisam de {end}",
            bytes.len()
        ));
    }

    let nodes = (0..node_count)
        .map(|i| {
            let o = nodes_off + i * NODE_SIZE;
            PathNode {
                pos: [
                    f32::from(i16_at(bytes, o + 8)) / 8.0,
                    f32::from(i16_at(bytes, o + 10)) / 8.0,
                    f32::from(i16_at(bytes, o + 12)) / 8.0,
                ],
                link_start: u16_at(bytes, o + 16),
                area_id: u16_at(bytes, o + 18),
                node_id: u16_at(bytes, o + 20),
                width: f32::from(bytes[o + 22]) / 8.0,
                flood_fill: bytes[o + 23],
                flags: u32_at(bytes, o + 24),
                is_vehicle: i < vehicle_count,
                raw_unknown: {
                    let mut r = [0u8; 10];
                    r[..8].copy_from_slice(&bytes[o..o + 8]);
                    r[8..].copy_from_slice(&bytes[o + 14..o + 16]);
                    r
                },
            }
        })
        .collect();
    let navi_nodes = (0..navi_count)
        .map(|i| {
            let o = navi_off + i * NAVI_SIZE;
            NaviNode {
                pos: [
                    f32::from(i16_at(bytes, o)) / 8.0,
                    f32::from(i16_at(bytes, o + 2)) / 8.0,
                ],
                target_area: u16_at(bytes, o + 4),
                target_node: u16_at(bytes, o + 6),
                dir: [
                    f32::from(bytes[o + 8] as i8) / 100.0,
                    f32::from(bytes[o + 9] as i8) / 100.0,
                ],
                flags: u32_at(bytes, o + 10),
            }
        })
        .collect();
    let links = (0..link_count)
        .map(|i| {
            let o = links_off + i * LINK_SIZE;
            let navi = u16_at(bytes, navi_links_off + i * 2);
            PathLink {
                area_id: u16_at(bytes, o),
                node_id: u16_at(bytes, o + 2),
                navi_id: navi & 0x03FF,
                navi_area: navi >> 10,
                length: bytes[lengths_off + i],
                intersection_flags: bytes[inter_off + i],
            }
        })
        .collect();
    Ok(NodesFile {
        vehicle_node_count: vehicle_count,
        ped_node_count: ped_count,
        nodes,
        navi_nodes,
        links,
        trailing_bytes: bytes.len() - end,
        filler: bytes[links_off + link_count * LINK_SIZE..navi_links_off].to_vec(),
        trailing: bytes[end..].to_vec(),
    })
}

fn to_fixed_i16(v: f32, scale: f32) -> Result<i16, String> {
    let s = (v * scale).round();
    if !(f32::from(i16::MIN)..=f32::from(i16::MAX)).contains(&s) {
        return Err(format!("valor {v} fora do alcance do formato (×{scale} em 16 bits)"));
    }
    Ok(s as i16)
}

/// Serialize a nodes file. Section counts come from the vectors; nodes must list every vehicle
/// node before the pedestrian nodes, and `vehicle_node_count`/`ped_node_count` must match them.
/// A file parsed with [`parse_nodes_dat`] and written back unchanged is byte-identical.
pub fn write_nodes_dat(f: &NodesFile) -> Result<Vec<u8>, String> {
    if f.vehicle_node_count + f.ped_node_count != f.nodes.len() {
        return Err(format!(
            "contagem inconsistente: {} + {} nós declarados, {} na lista",
            f.vehicle_node_count,
            f.ped_node_count,
            f.nodes.len()
        ));
    }
    if let Some(i) = f.nodes.iter().position(|n| !n.is_vehicle) {
        if i != f.vehicle_node_count || f.nodes[i..].iter().any(|n| n.is_vehicle) {
            return Err("os nós de veículo precisam vir antes dos nós de pedestre".into());
        }
    }
    let link_count = f.links.len();
    let mut b = Vec::with_capacity(
        HEADER_SIZE
            + f.nodes.len() * NODE_SIZE
            + f.navi_nodes.len() * NAVI_SIZE
            + link_count * (LINK_SIZE + 4)
            + FILLER_SIZE
            + f.trailing.len(),
    );
    for v in [
        f.nodes.len(),
        f.vehicle_node_count,
        f.ped_node_count,
        f.navi_nodes.len(),
        link_count,
    ] {
        b.extend_from_slice(&(v as u32).to_le_bytes());
    }
    for n in &f.nodes {
        b.extend_from_slice(&n.raw_unknown[..8]);
        for p in n.pos {
            b.extend_from_slice(&to_fixed_i16(p, 8.0)?.to_le_bytes());
        }
        b.extend_from_slice(&n.raw_unknown[8..]);
        b.extend_from_slice(&n.link_start.to_le_bytes());
        b.extend_from_slice(&n.area_id.to_le_bytes());
        b.extend_from_slice(&n.node_id.to_le_bytes());
        b.push((n.width * 8.0).round().clamp(0.0, 255.0) as u8);
        b.push(n.flood_fill);
        b.extend_from_slice(&n.flags.to_le_bytes());
    }
    for nv in &f.navi_nodes {
        for p in nv.pos {
            b.extend_from_slice(&to_fixed_i16(p, 8.0)?.to_le_bytes());
        }
        b.extend_from_slice(&nv.target_area.to_le_bytes());
        b.extend_from_slice(&nv.target_node.to_le_bytes());
        for d in nv.dir {
            b.push((d * 100.0).round().clamp(-128.0, 127.0) as i8 as u8);
        }
        b.extend_from_slice(&nv.flags.to_le_bytes());
    }
    for l in &f.links {
        b.extend_from_slice(&l.area_id.to_le_bytes());
        b.extend_from_slice(&l.node_id.to_le_bytes());
    }
    if f.filler.len() == FILLER_SIZE {
        b.extend_from_slice(&f.filler);
    } else {
        b.extend_from_slice(&[0u8; FILLER_SIZE]);
    }
    for l in &f.links {
        if l.navi_id > 0x03FF || l.navi_area > 0x3F {
            return Err(format!(
                "navi {}:{} não cabe no formato (área até 63, id até 1023)",
                l.navi_area, l.navi_id
            ));
        }
        b.extend_from_slice(&((l.navi_area << 10) | l.navi_id).to_le_bytes());
    }
    b.extend(f.links.iter().map(|l| l.length));
    b.extend(f.links.iter().map(|l| l.intersection_flags));
    b.extend_from_slice(&f.trailing);
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two vehicle nodes linked both ways with one navi node, plus one isolated ped node.
    fn sample() -> Vec<u8> {
        let mut b = Vec::new();
        for v in [3u32, 2, 1, 1, 2] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        let node = |b: &mut Vec<u8>, pos: [i16; 3], link: u16, id: u16, flags: u32| {
            b.extend_from_slice(&[0; 8]);
            for p in pos {
                b.extend_from_slice(&p.to_le_bytes());
            }
            b.extend_from_slice(&0x7FFEi16.to_le_bytes());
            b.extend_from_slice(&link.to_le_bytes());
            b.extend_from_slice(&52u16.to_le_bytes());
            b.extend_from_slice(&id.to_le_bytes());
            b.push(16); // width 2.0
            b.push(1);
            b.extend_from_slice(&flags.to_le_bytes());
        };
        // 1 link, emergency only, highway
        node(&mut b, [1082, 16105, 142], 0, 0, 1 | (1 << 8) | (1 << 13));
        node(&mut b, [1082, 16330, 131], 1, 1, 1 | (1 << 21));
        node(&mut b, [0, 0, 0], 2, 2, 0);
        // navi: pos, target area/node, dir, flags (width 16, 1 left lane, 2 right lanes, light 1)
        for v in [1082i16, 16200] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&52u16.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.push(0);
        b.push((-100i8) as u8);
        b.extend_from_slice(&(16u32 | (1 << 8) | (2 << 11) | (1 << 16)).to_le_bytes());
        // links: node0 -> node1, node1 -> node0
        for (a, n) in [(52u16, 1u16), (52, 0)] {
            b.extend_from_slice(&a.to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
        }
        b.extend_from_slice(&[0; FILLER_SIZE]);
        for _ in 0..2 {
            b.extend_from_slice(&((52u16 << 10) | 0).to_le_bytes());
        }
        b.extend_from_slice(&[28, 28]);
        b.extend_from_slice(&[1, 0]);
        b.extend_from_slice(&[0; 384]);
        b
    }

    #[test]
    fn parses_every_section() {
        let f = parse_nodes_dat(&sample()).unwrap();
        assert_eq!(f.nodes.len(), 3);
        assert_eq!((f.vehicle_node_count, f.ped_node_count), (2, 1));
        let n0 = &f.nodes[0];
        assert_eq!(n0.pos, [135.25, 2013.125, 17.75]);
        assert!(n0.is_vehicle && n0.emergency_only() && n0.highway() && !n0.parking());
        assert_eq!(n0.width, 2.0);
        assert_eq!(n0.link_count(), 1);
        assert!(f.nodes[1].parking());
        assert!(!f.nodes[2].is_vehicle);
        assert_eq!(f.links_of(n0)[0].node_id, 1);
        assert_eq!(f.links_of(&f.nodes[1])[0].node_id, 0);
        assert!(f.links_of(&f.nodes[2]).is_empty());
        let nv = &f.navi_nodes[0];
        assert_eq!(nv.pos, [135.25, 2025.0]);
        assert_eq!(nv.dir, [0.0, -1.0]);
        assert_eq!(
            (
                nv.left_lanes(),
                nv.right_lanes(),
                nv.traffic_light(),
                nv.width()
            ),
            (1, 2, 1, 2.0)
        );
        assert_eq!(
            (f.links[0].navi_area, f.links[0].navi_id, f.links[0].length),
            (52, 0, 28)
        );
        assert_eq!(f.links[0].intersection_flags, 1);
        assert_eq!(f.trailing_bytes, 384);
    }

    #[test]
    fn writes_back_byte_identical() {
        let bytes = sample();
        let f = parse_nodes_dat(&bytes).unwrap();
        assert_eq!(write_nodes_dat(&f).unwrap(), bytes);
    }

    #[test]
    fn written_edits_parse_back() {
        let mut f = parse_nodes_dat(&sample()).unwrap();
        f.nodes[0].pos = [140.5, 2000.0, 18.25];
        f.nodes[1].width = 3.5;
        f.links[0].length = 40;
        let back = parse_nodes_dat(&write_nodes_dat(&f).unwrap()).unwrap();
        assert_eq!(back.nodes[0].pos, [140.5, 2000.0, 18.25]);
        assert_eq!(back.nodes[1].width, 3.5);
        assert_eq!(back.links[0].length, 40);
        assert_eq!(back.nodes[0].raw_unknown, f.nodes[0].raw_unknown);
    }

    #[test]
    fn write_rejects_ped_before_vehicle_and_out_of_range() {
        let mut f = parse_nodes_dat(&sample()).unwrap();
        f.nodes.swap(1, 2);
        assert!(write_nodes_dat(&f).is_err());
        let mut g = parse_nodes_dat(&sample()).unwrap();
        g.nodes[0].pos[0] = 5000.0;
        assert!(write_nodes_dat(&g).unwrap_err().contains("fora do alcance"));
    }

    /// Every retail nodes file round-trips byte for byte (set GTA_STUDIO_ROOT to run).
    #[test]
    fn real_nodes_files_round_trip() {
        let Ok(root) = std::env::var("GTA_STUDIO_ROOT") else {
            return;
        };
        let img = crate::ImgArchive::open(&std::path::Path::new(&root).join("models").join("gta3.img"))
            .expect("gta3.img");
        let mut checked = 0;
        for area in 0..PATH_AREA_COUNT {
            let name = format!("nodes{area}.dat");
            let Some(idx) = img.find_by_name(&name) else { continue };
            let bytes = img.read_entry_bytes(idx).unwrap();
            let f = parse_nodes_dat(&bytes).unwrap();
            assert_eq!(write_nodes_dat(&f).unwrap(), bytes, "{name}");
            checked += 1;
        }
        assert_eq!(checked, PATH_AREA_COUNT);
    }

    #[test]
    fn rejects_truncated_and_inconsistent_files() {
        let mut b = sample();
        b.truncate(200);
        assert!(parse_nodes_dat(&b).unwrap_err().contains("truncado"));
        let mut c = sample();
        c[0] = 9;
        assert!(parse_nodes_dat(&c).unwrap_err().contains("inconsistente"));
        assert!(parse_nodes_dat(&[0; 4]).is_err());
    }

    #[test]
    fn area_grid_is_row_major_from_south_west() {
        assert_eq!(path_area_for_point(-2999.0, -2999.0), Some(0));
        assert_eq!(path_area_for_point(134.0, 2013.0), Some(52));
        assert_eq!(path_area_for_point(2999.0, 2999.0), Some(63));
        assert_eq!(path_area_for_point(3100.0, 0.0), None);
    }
}
