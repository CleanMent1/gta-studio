use crate::error::{RwError, RwResult};
use crate::stream::{chunk_id, RwReader};
use serde::{Deserialize, Serialize};

const RW_MAT_FX_PLG: u32 = 0x0120;
const RW_GTA_SPECULAR_MAT: u32 = 0x0253_F2F6;

// RenderWare RpGeometryFlag bits
const GEOM_FLAG_TRISTRIP: u32 = 0x0000_0001;
const GEOM_FLAG_POSITIONS: u32 = 0x0000_0002;
const GEOM_FLAG_TEXTURED: u32 = 0x0000_0004;
const GEOM_FLAG_PRELIT: u32 = 0x0000_0008;
const GEOM_FLAG_NORMALS: u32 = 0x0000_0010;
const GEOM_FLAG_MODULATE_MAT_COLOR: u32 = 0x0000_0040;
const GEOM_FLAG_TEXTURED2: u32 = 0x0000_0080;
const GEOM_FLAG_NATIVE: u32 = 0x0100_0000;

/// Single frame in the RenderWare FrameList hierarchy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffFrame {
    pub index: usize,
    pub name: String,
    pub parent_index: i32,
    /// 3x3 rotation matrix rows: [right(3), up(3), at(3)]
    pub rotation: [f32; 9],
    pub position: [f32; 3],
    pub flags: u32,
    /// Optional HAnimPLG (0x011E) bone node ID (used in Phase 5 skinning)
    pub bone_id: Option<i32>,
}

/// RenderWare Material extracted from a Geometry's MaterialList.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffMaterial {
    pub color: [u8; 4],
    pub ambient: f32,
    pub specular: f32,
    pub diffuse: f32,
    pub diffuse_texture: Option<String>,
    pub alpha_mask: Option<String>,
    pub env_spec_texture: Option<String>,
    pub filter_mode: u8,
    pub u_addressing: u8,
    pub v_addressing: u8,
}

/// Triangle index list for a single material split inside a Geometry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffMaterialSplit {
    pub material_index: usize,
    pub indices: Vec<u32>,
}

/// Rockstar GTA 2DFX effect entry (chunk `0x0253F2F8`), with full Light (type 0) properties.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dff2dfxEffect {
    pub position: [f32; 3],
    pub effect_type: u32,
    pub type_name: String,
    pub color: Option<[u8; 4]>,
    pub corona_far_clip: Option<f32>,
    pub pointlight_range: Option<f32>,
    pub corona_size: Option<f32>,
    pub shadow_size: Option<f32>,
    pub corona_tex: Option<String>,
    pub shadow_tex: Option<String>,
}

/// Entry in the HAnimPLG (`0x011E`) skeleton bone table mapping `bone_index -> bone_id` and its Frame index.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffBoneEntry {
    pub bone_id: i32,
    pub bone_index: usize,
    pub flags: u32,
    pub frame_index: Option<usize>,
    pub frame_name: Option<String>,
}

/// SkinPLG (`0x0116`) vertex skinning data (bone indices, weights, and 4x4 inverse bind matrices).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffSkinData {
    pub num_bones: usize,
    pub max_weights_per_vertex: u8,
    /// `num_vertices * 4` bone indices into `bone_hierarchy`.
    pub bone_indices: Vec<u8>,
    /// `num_vertices * 4` bone weights.
    pub bone_weights: Vec<f32>,
    /// `num_bones * 16` floats (RenderWare row-major 4x4 inverse bind matrices, 4th column normalized to 0,0,0,1).
    pub inverse_bind_matrices: Vec<f32>,
}

/// RenderWare Geometry with positions, normals, UVs, day/night vertex colors, materials, splits, and optional SkinPLG.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffGeometry {
    pub index: usize,
    pub flags: u32,
    pub modulate_material_color: bool,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    /// Day prelight RGBA normalized 0..=255 (`num_vertices * 4`), empty if not prelit.
    pub day_colors: Vec<u8>,
    /// Night vertex colors from `0x0253F2F9` (`num_vertices * 4`), empty if absent.
    pub night_colors: Vec<u8>,
    pub bounding_sphere: [f32; 4],
    pub materials: Vec<DffMaterial>,
    pub splits: Vec<DffMaterialSplit>,
    pub effects_2dfx: Vec<Dff2dfxEffect>,
    pub has_skin_plg: bool,
    pub skin: Option<DffSkinData>,
    pub vertex_count: usize,
    pub triangle_count: usize,
}

/// RenderWare Atomic binding a Geometry to a Frame node.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffAtomic {
    pub index: usize,
    pub frame_index: usize,
    pub geometry_index: usize,
    pub flags: u32,
}

/// Full parsed RenderWare Clump (`.dff`) ready for 3D rendering, collision extraction, and skeletal skinning.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffClump {
    pub rw_version: String,
    pub rw_version_hex: String,
    pub frames: Vec<DffFrame>,
    pub geometries: Vec<DffGeometry>,
    pub atomics: Vec<DffAtomic>,
    /// HAnimPLG (`0x011E`) skeleton bone hierarchy (present on skinned pedestrians).
    pub bone_hierarchy: Vec<DffBoneEntry>,
    /// Raw embedded collision payload (`0x0253F2FA`) if present (standard in GTA SA vehicles).
    #[serde(skip)]
    pub embedded_col_bytes: Option<Vec<u8>>,
    /// CJ body parts and clothes (`player.img`) store the same mesh three times, in clumps whose
    /// frame is named `Normal`, `Fat` and `Ripped`; the game blends them by the fat and muscle
    /// stats (`CClothesBuilder::BlendGeometry`). When present, `geometries` carry the Normal build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_builds: Option<DffBodyBuilds>,
}

/// Vertex positions and normals of one geometry in one body build.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffBuildMesh {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
}

/// The three body builds of a CJ clothing model, indexed like `DffClump::geometries`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffBodyBuilds {
    pub normal: Vec<DffBuildMesh>,
    pub fat: Vec<DffBuildMesh>,
    pub ripped: Vec<DffBuildMesh>,
}

impl DffClump {
    /// Collect all unique texture names referenced across all materials (diffuse + alpha mask).
    pub fn referenced_textures(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for g in &self.geometries {
            for m in &g.materials {
                if let Some(ref d) = m.diffuse_texture {
                    if seen.insert(d.to_ascii_lowercase()) {
                        out.push(d.clone());
                    }
                }
                if let Some(ref a) = m.alpha_mask {
                    if seen.insert(a.to_ascii_lowercase()) {
                        out.push(a.clone());
                    }
                }
            }
        }
        out
    }

    pub fn total_vertices(&self) -> usize {
        self.geometries.iter().map(|g| g.vertex_count).sum()
    }

    pub fn total_triangles(&self) -> usize {
        self.geometries.iter().map(|g| g.triangle_count).sum()
    }
}

fn read_rw_string_chunk(reader: &mut RwReader<'_>) -> RwResult<String> {
    let hdr = reader.expect_chunk(chunk_id::STRING)?;
    let slice = reader.read_chunk_slice(hdr.chunk_size, true)?;
    let nul = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    Ok(String::from_utf8_lossy(&slice[..nul]).trim().to_string())
}

fn parse_frame_list(body: &[u8]) -> RwResult<(Vec<DffFrame>, Vec<DffBoneEntry>)> {
    let mut r = RwReader::new(body);
    let mut frames = Vec::new();
    let mut raw_bones: Vec<(i32, usize, u32)> = Vec::new();

    if let Ok(sh) = r.expect_chunk(chunk_id::STRUCT) {
        let sb = r.read_chunk_slice(sh.chunk_size, true)?;
        let mut sr = RwReader::new(sb);
        if sr.remaining() >= 4 {
            let count = sr.read_u32()? as usize;
            frames.reserve(count);
            for i in 0..count {
                if sr.remaining() < 56 {
                    break;
                }
                let mut rotation = [0.0f32; 9];
                for v in &mut rotation {
                    *v = sr.read_f32()?;
                }
                let position = [sr.read_f32()?, sr.read_f32()?, sr.read_f32()?];
                let parent_index = sr.read_i32()?;
                let flags = sr.read_u32()?;
                frames.push(DffFrame {
                    index: i,
                    name: format!("frame_{i}"),
                    parent_index,
                    rotation,
                    position,
                    flags,
                    bone_id: None,
                });
            }
        }
    }

    // One EXTENSION chunk per frame, in matching order
    let mut frame_idx = 0usize;
    while r.remaining() >= 12 && frame_idx < frames.len() {
        let Ok(eh) = r.read_chunk_header() else {
            break;
        };
        let Ok(eb) = r.read_chunk_slice(eh.chunk_size, true) else {
            break;
        };
        if eh.chunk_type == chunk_id::EXTENSION {
            let mut er = RwReader::new(eb);
            while er.remaining() >= 12 {
                let Ok(sub) = er.read_chunk_header() else {
                    break;
                };
                let Ok(sub_body) = er.read_chunk_slice(sub.chunk_size, true) else {
                    break;
                };
                match sub.chunk_type {
                    chunk_id::GTA_FRAME_NAME => {
                        let nul = sub_body
                            .iter()
                            .position(|&b| b == 0)
                            .unwrap_or(sub_body.len());
                        let name = String::from_utf8_lossy(&sub_body[..nul]).trim().to_string();
                        if !name.is_empty() {
                            frames[frame_idx].name = name;
                        }
                    }
                    chunk_id::HANIM_PLG => {
                        // HAnimHeader: version (u32), node_id (i32), num_nodes (u32)
                        let mut hr = RwReader::new(sub_body);
                        if hr.remaining() >= 12 {
                            let _ver = hr.read_u32().unwrap_or(0);
                            let node_id = hr.read_i32().unwrap_or(0);
                            let num_nodes = hr.read_u32().unwrap_or(0) as usize;
                            frames[frame_idx].bone_id = Some(node_id);
                            if num_nodes > 0 && hr.remaining() >= 8 + num_nodes * 12 {
                                let _hflags = hr.read_u32().unwrap_or(0);
                                let _keyframe_size = hr.read_u32().unwrap_or(0);
                                raw_bones.clear();
                                for _ in 0..num_nodes {
                                    let b_id = hr.read_i32().unwrap_or(0);
                                    let b_idx = hr.read_i32().unwrap_or(0).max(0) as usize;
                                    let b_flags = hr.read_u32().unwrap_or(0);
                                    raw_bones.push((b_id, b_idx, b_flags));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            frame_idx += 1;
        }
    }

    // Resolve each HAnimPLG bone entry to its matching Frame index & name
    raw_bones.sort_by_key(|(_, b_idx, _)| *b_idx);
    let bone_hierarchy = raw_bones
        .into_iter()
        .map(|(bone_id, bone_index, flags)| {
            let matching_frame = frames.iter().find(|f| f.bone_id == Some(bone_id));
            DffBoneEntry {
                bone_id,
                bone_index,
                flags,
                frame_index: matching_frame.map(|f| f.index),
                frame_name: matching_frame.map(|f| f.name.clone()),
            }
        })
        .collect();

    Ok((frames, bone_hierarchy))
}

fn parse_material(body: &[u8]) -> DffMaterial {
    let mut mat = DffMaterial {
        color: [255, 255, 255, 255],
        ambient: 1.0,
        specular: 0.0,
        diffuse: 1.0,
        diffuse_texture: None,
        alpha_mask: None,
        env_spec_texture: None,
        filter_mode: 2,
        u_addressing: 1,
        v_addressing: 1,
    };

    let mut r = RwReader::new(body);
    let mut is_textured = false;

    if let Ok(sh) = r.expect_chunk(chunk_id::STRUCT) {
        if let Ok(sb) = r.read_chunk_slice(sh.chunk_size, true) {
            let mut sr = RwReader::new(sb);
            if sr.remaining() >= 16 {
                let _flags = sr.read_u32().unwrap_or(0);
                if let Ok(c) = sr.read_bytes(4) {
                    mat.color = [c[0], c[1], c[2], c[3]];
                }
                let _unused = sr.read_u32().unwrap_or(0);
                is_textured = sr.read_u32().unwrap_or(0) != 0;
                if sr.remaining() >= 12 {
                    mat.ambient = sr.read_f32().unwrap_or(1.0);
                    mat.specular = sr.read_f32().unwrap_or(0.0);
                    mat.diffuse = sr.read_f32().unwrap_or(1.0);
                }
            }
        }
    }

    while r.remaining() >= 12 {
        let Ok(hdr) = r.read_chunk_header() else {
            break;
        };
        let Ok(chunk) = r.read_chunk_slice(hdr.chunk_size, true) else {
            break;
        };
        match hdr.chunk_type {
            chunk_id::TEXTURE if is_textured => {
                let mut tr = RwReader::new(chunk);
                if let Ok(tsh) = tr.expect_chunk(chunk_id::STRUCT) {
                    if let Ok(tsb) = tr.read_chunk_slice(tsh.chunk_size, true) {
                        if tsb.len() >= 2 {
                            mat.filter_mode = tsb[0];
                            mat.u_addressing = tsb[1] & 0x0F;
                            mat.v_addressing = (tsb[1] >> 4) & 0x0F;
                        }
                    }
                }
                if let Ok(name) = read_rw_string_chunk(&mut tr) {
                    if !name.is_empty() {
                        mat.diffuse_texture = Some(name);
                    }
                }
                if let Ok(mask) = read_rw_string_chunk(&mut tr) {
                    if !mask.is_empty() {
                        mat.alpha_mask = Some(mask);
                    }
                }
            }
            chunk_id::EXTENSION => {
                let mut er = RwReader::new(chunk);
                while er.remaining() >= 12 {
                    let Ok(eh) = er.read_chunk_header() else {
                        break;
                    };
                    let Ok(eb) = er.read_chunk_slice(eh.chunk_size, true) else {
                        break;
                    };
                    match eh.chunk_type {
                        RW_GTA_SPECULAR_MAT if eb.len() >= 28 => {
                            let name_slice = &eb[4..28];
                            let nul = name_slice
                                .iter()
                                .position(|&b| b == 0)
                                .unwrap_or(name_slice.len());
                            let name = String::from_utf8_lossy(&name_slice[..nul])
                                .trim()
                                .to_string();
                            if !name.is_empty() {
                                mat.env_spec_texture = Some(name);
                            }
                        }
                        RW_MAT_FX_PLG => {
                            // Scan for an embedded TEXTURE chunk inside MatFX
                            let mut pos = 0usize;
                            while pos + 12 <= eb.len() {
                                let cid = u32::from_le_bytes([
                                    eb[pos],
                                    eb[pos + 1],
                                    eb[pos + 2],
                                    eb[pos + 3],
                                ]);
                                let csz = u32::from_le_bytes([
                                    eb[pos + 4],
                                    eb[pos + 5],
                                    eb[pos + 6],
                                    eb[pos + 7],
                                ]) as usize;
                                if cid == chunk_id::TEXTURE && pos + 12 + csz <= eb.len() {
                                    let mut tr = RwReader::new(&eb[pos + 12..pos + 12 + csz]);
                                    if let Ok(tsh) = tr.expect_chunk(chunk_id::STRUCT) {
                                        let _ = tr.read_chunk_slice(tsh.chunk_size, true);
                                    }
                                    if let Ok(name) = read_rw_string_chunk(&mut tr) {
                                        if !name.is_empty() && mat.env_spec_texture.is_none() {
                                            mat.env_spec_texture = Some(name);
                                        }
                                    }
                                    pos += 12 + csz;
                                } else {
                                    pos += 4;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    mat
}

fn parse_bin_mesh(body: &[u8], num_vertices: usize) -> Vec<DffMaterialSplit> {
    let mut r = RwReader::new(body);
    let mut splits = Vec::new();
    if r.remaining() < 12 {
        return splits;
    }
    let flags = r.read_u32().unwrap_or(0);
    let num_splits = r.read_u32().unwrap_or(0) as usize;
    let _total_indices = r.read_u32().unwrap_or(0);
    let is_strip = (flags & 1) != 0;

    for _ in 0..num_splits {
        if r.remaining() < 8 {
            break;
        }
        let num_indices = r.read_u32().unwrap_or(0) as usize;
        let material_index = r.read_u32().unwrap_or(0) as usize;
        if r.remaining() < num_indices * 4 {
            break;
        }
        let mut raw = Vec::with_capacity(num_indices);
        for _ in 0..num_indices {
            if let Ok(idx) = r.read_u32() {
                raw.push(idx);
            }
        }

        let mut tris = Vec::new();
        if is_strip {
            if raw.len() >= 3 {
                tris.reserve((raw.len() - 2) * 3);
                for i in 0..raw.len() - 2 {
                    let (a, b, c) = if i % 2 == 0 {
                        (raw[i], raw[i + 1], raw[i + 2])
                    } else {
                        (raw[i], raw[i + 2], raw[i + 1])
                    };
                    // Discard degenerate triangles (strip restarts) and out-of-range indices
                    if a != b
                        && b != c
                        && a != c
                        && (a as usize) < num_vertices
                        && (b as usize) < num_vertices
                        && (c as usize) < num_vertices
                    {
                        tris.push(a);
                        tris.push(b);
                        tris.push(c);
                    }
                }
            }
        } else {
            tris.reserve(raw.len());
            for chunk in raw.chunks_exact(3) {
                let (a, b, c) = (chunk[0], chunk[1], chunk[2]);
                if (a as usize) < num_vertices
                    && (b as usize) < num_vertices
                    && (c as usize) < num_vertices
                {
                    tris.push(a);
                    tris.push(b);
                    tris.push(c);
                }
            }
        }

        if !tris.is_empty() {
            splits.push(DffMaterialSplit {
                material_index,
                indices: tris,
            });
        }
    }

    splits
}

fn effect_2dfx_type_name(t: u32) -> &'static str {
    match t {
        0 => "Light",
        1 => "Particle",
        3 => "PedAttractor",
        4 => "SunGlare",
        6 => "EnterExit",
        7 => "StreetSign",
        8 => "SlotMachineWheel",
        9 => "CoverPoint",
        10 => "Escalator",
        _ => "Unknown",
    }
}

fn parse_2dfx(body: &[u8]) -> Vec<Dff2dfxEffect> {
    let mut r = RwReader::new(body);
    let mut out = Vec::new();
    if r.remaining() < 4 {
        return out;
    }
    let count = r.read_u32().unwrap_or(0) as usize;
    for _ in 0..count {
        if r.remaining() < 20 {
            break;
        }
        let x = r.read_f32().unwrap_or(0.0);
        let y = r.read_f32().unwrap_or(0.0);
        let z = r.read_f32().unwrap_or(0.0);
        let effect_type = r.read_u32().unwrap_or(0);
        let size = r.read_u32().unwrap_or(0) as usize;
        if r.remaining() < size {
            break;
        }
        let Ok(payload) = r.read_bytes(size) else {
            break;
        };

        let mut eff = Dff2dfxEffect {
            position: [x, y, z],
            effect_type,
            type_name: effect_2dfx_type_name(effect_type).to_string(),
            color: None,
            corona_far_clip: None,
            pointlight_range: None,
            corona_size: None,
            shadow_size: None,
            corona_tex: None,
            shadow_tex: None,
        };

        // Type 0: Light (GTA SA 76 or 80 bytes)
        if effect_type == 0 && payload.len() >= 24 {
            let mut pr = RwReader::new(payload);
            if let Ok(c) = pr.read_bytes(4) {
                eff.color = Some([c[0], c[1], c[2], c[3]]);
            }
            eff.corona_far_clip = pr.read_f32().ok();
            eff.pointlight_range = pr.read_f32().ok();
            eff.corona_size = pr.read_f32().ok();
            eff.shadow_size = pr.read_f32().ok();
            // Skip 5 single-byte flags (show_mode, enable_refl, flare_type, shadow_mult, flags1)
            if pr.remaining() >= 5 + 24 {
                let _ = pr.skip(5);
                if let Ok(tex) = pr.read_fixed_cstr(24) {
                    if !tex.trim().is_empty() {
                        eff.corona_tex = Some(tex.trim().to_string());
                    }
                }
                if pr.remaining() >= 24 {
                    if let Ok(sh_tex) = pr.read_fixed_cstr(24) {
                        if !sh_tex.trim().is_empty() {
                            eff.shadow_tex = Some(sh_tex.trim().to_string());
                        }
                    }
                }
            }
        }

        out.push(eff);
    }
    out
}

fn parse_skin_plg(body: &[u8], num_verts: usize) -> Option<DffSkinData> {
    let mut r = RwReader::new(body);
    if r.remaining() < 4 || num_verts == 0 {
        return None;
    }
    let num_bones = r.read_u8().ok()? as usize;
    let num_used_bones = r.read_u8().ok()? as usize;
    let max_weights_per_vertex = r.read_u8().ok()?;
    let _unused = r.read_u8().ok()?;
    if num_bones == 0 {
        return None;
    }
    // Skip used bone indices list
    if r.remaining() < num_used_bones {
        return None;
    }
    let _ = r.skip(num_used_bones);

    // Per-vertex 4 bone indices (u8) + 4 weights (f32)
    let indices_len = num_verts * 4;
    let weights_bytes = num_verts * 16;
    if r.remaining() < indices_len + weights_bytes {
        return None;
    }
    let bone_indices = r.read_bytes(indices_len).ok()?.to_vec();
    let mut bone_weights = Vec::with_capacity(num_verts * 4);
    for _ in 0..(num_verts * 4) {
        bone_weights.push(r.read_f32().ok()?);
    }

    // Inverse bind matrices: num_bones * 16 floats (64 bytes each).
    // Note: in GTA III / VC (when num_used_bones == 0 and older RW), sometimes there's an extra 4-byte 0xdeaddead marker before each matrix.
    // Detect whether the remaining bytes match `num_bones * 68` vs `num_bones * 64`.
    let rem = r.remaining();
    let has_dead_prefix = num_used_bones == 0
        && rem >= num_bones * 68
        && rem < num_bones * 68 + 16
        && body
            .get(r.pos()..r.pos() + 4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) == 0xDEAD_DEAD)
            .unwrap_or(false);

    let mut inverse_bind_matrices = Vec::with_capacity(num_bones * 16);
    for _ in 0..num_bones {
        if has_dead_prefix {
            let _ = r.skip(4);
        }
        if r.remaining() < 64 {
            // Pad identity if truncated
            inverse_bind_matrices.extend_from_slice(&[
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]);
            continue;
        }
        let mut m = [0.0f32; 16];
        for v in &mut m {
            *v = r.read_f32().unwrap_or(0.0);
        }
        // RenderWare PC stores garbage/flags in column 3 ([3],[7],[11],[15]) — force clean affine [0,0,0,1]
        m[3] = 0.0;
        m[7] = 0.0;
        m[11] = 0.0;
        m[15] = 1.0;
        inverse_bind_matrices.extend_from_slice(&m);
    }

    Some(DffSkinData {
        num_bones,
        max_weights_per_vertex,
        bone_indices,
        bone_weights,
        inverse_bind_matrices,
    })
}

fn parse_geometry(index: usize, body: &[u8]) -> RwResult<DffGeometry> {
    let mut r = RwReader::new(body);
    let mut flags = 0u32;
    let mut num_verts = 0usize;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut day_colors = Vec::new();
    let mut night_colors = Vec::new();
    let mut bounding_sphere = [0.0f32; 4];
    let mut struct_tris: Vec<(u16, u16, u16, u16)> = Vec::new();
    let mut materials = Vec::new();
    let mut bin_mesh_splits = Vec::new();
    let mut effects_2dfx = Vec::new();
    let mut has_skin_plg = false;
    let mut skin: Option<DffSkinData> = None;

    while r.remaining() >= 12 {
        let Ok(sub) = r.read_chunk_header() else {
            break;
        };
        let Ok(sb) = r.read_chunk_slice(sub.chunk_size, true) else {
            break;
        };

        match sub.chunk_type {
            chunk_id::STRUCT => {
                let mut sr = RwReader::new(sb);
                if sr.remaining() < 16 {
                    continue;
                }
                flags = sr.read_u32()?;
                let num_tris = sr.read_u32()? as usize;
                num_verts = sr.read_u32()? as usize;
                let _num_morph_targets = sr.read_u32()? as usize;

                let rw_ver = sub.rw_version();
                let ver_num = ((rw_ver.major as u32) << 16)
                    | ((rw_ver.minor as u32) << 12)
                    | ((rw_ver.revision as u32) << 8)
                    | (rw_ver.binary_revision as u32);
                if ver_num < 0x34000 && sr.remaining() >= 12 {
                    let _ = sr.skip(12); // pre-3.4 surface props
                }

                if (flags & GEOM_FLAG_NATIVE) == 0 {
                    // Day vertex prelight colors
                    if (flags & GEOM_FLAG_PRELIT) != 0 && sr.remaining() >= num_verts * 4 {
                        day_colors = sr.read_bytes(num_verts * 4)?.to_vec();
                    }

                    // UV coordinate sets (keep UV set 0 for primary rendering)
                    let mut num_uv_sets = ((flags >> 16) & 0xFF) as usize;
                    if num_uv_sets == 0 {
                        if (flags & GEOM_FLAG_TEXTURED2) != 0 {
                            num_uv_sets = 2;
                        } else if (flags & GEOM_FLAG_TEXTURED) != 0 {
                            num_uv_sets = 1;
                        }
                    }
                    for set_idx in 0..num_uv_sets {
                        if sr.remaining() < num_verts * 8 {
                            break;
                        }
                        if set_idx == 0 {
                            uvs.reserve(num_verts * 2);
                            for _ in 0..num_verts {
                                uvs.push(sr.read_f32()?);
                                uvs.push(sr.read_f32()?);
                            }
                        } else {
                            let _ = sr.skip(num_verts * 8);
                        }
                    }

                    // Triangle array: RenderWare layout is (v2, v1, material_id, v3)
                    if sr.remaining() >= num_tris * 8 {
                        struct_tris.reserve(num_tris);
                        for _ in 0..num_tris {
                            let v2 = sr.read_u16()?;
                            let v1 = sr.read_u16()?;
                            let mat_id = sr.read_u16()?;
                            let v3 = sr.read_u16()?;
                            struct_tris.push((v1, v2, v3, mat_id));
                        }
                    }
                }

                // Morph Target 0
                if sr.remaining() >= 24 {
                    bounding_sphere = [
                        sr.read_f32()?,
                        sr.read_f32()?,
                        sr.read_f32()?,
                        sr.read_f32()?,
                    ];
                    let has_vertices = sr.read_u32()? != 0;
                    let has_normals = sr.read_u32()? != 0;

                    if (has_vertices || (flags & GEOM_FLAG_POSITIONS) != 0)
                        && sr.remaining() >= num_verts * 12
                    {
                        positions.reserve(num_verts * 3);
                        for _ in 0..num_verts {
                            positions.push(sr.read_f32()?);
                            positions.push(sr.read_f32()?);
                            positions.push(sr.read_f32()?);
                        }
                    }
                    if (has_normals || (flags & GEOM_FLAG_NORMALS) != 0)
                        && sr.remaining() >= num_verts * 12
                    {
                        normals.reserve(num_verts * 3);
                        for _ in 0..num_verts {
                            normals.push(sr.read_f32()?);
                            normals.push(sr.read_f32()?);
                            normals.push(sr.read_f32()?);
                        }
                    }
                }
            }
            chunk_id::MATERIAL_LIST => {
                let mut mlr = RwReader::new(sb);
                if let Ok(msh) = mlr.expect_chunk(chunk_id::STRUCT) {
                    let _ = mlr.read_chunk_slice(msh.chunk_size, true);
                }
                while mlr.remaining() >= 12 {
                    let Ok(mh) = mlr.read_chunk_header() else {
                        break;
                    };
                    let Ok(mb) = mlr.read_chunk_slice(mh.chunk_size, true) else {
                        break;
                    };
                    if mh.chunk_type == chunk_id::MATERIAL {
                        materials.push(parse_material(mb));
                    }
                }
            }
            chunk_id::EXTENSION => {
                let mut er = RwReader::new(sb);
                while er.remaining() >= 12 {
                    let Ok(eh) = er.read_chunk_header() else {
                        break;
                    };
                    let Ok(eb) = er.read_chunk_slice(eh.chunk_size, true) else {
                        break;
                    };
                    match eh.chunk_type {
                        chunk_id::BIN_MESH_PLG => {
                            bin_mesh_splits = parse_bin_mesh(eb, num_verts);
                        }
                        chunk_id::GTA_EXTRA_VERT_COL => {
                            // 4-byte magic/flag (!= 0) followed by num_verts * 4 RGBA bytes
                            if eb.len() >= 4 + num_verts * 4 {
                                let flag = u32::from_le_bytes([eb[0], eb[1], eb[2], eb[3]]);
                                if flag != 0 {
                                    night_colors = eb[4..4 + num_verts * 4].to_vec();
                                }
                            }
                        }
                        chunk_id::GTA_2DFX => {
                            effects_2dfx.extend(parse_2dfx(eb));
                        }
                        chunk_id::SKIN_PLG => {
                            has_skin_plg = true;
                            skin = parse_skin_plg(eb, num_verts);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    // Prefer BinMeshPLG splits if present and non-empty; otherwise build splits from Geometry Struct triangles.
    let splits = if !bin_mesh_splits.is_empty() {
        bin_mesh_splits
    } else if !struct_tris.is_empty() {
        let mut by_mat: std::collections::BTreeMap<usize, Vec<u32>> =
            std::collections::BTreeMap::new();
        for (v1, v2, v3, mat_id) in struct_tris {
            if (v1 as usize) < num_verts && (v2 as usize) < num_verts && (v3 as usize) < num_verts
            {
                let entry = by_mat.entry(mat_id as usize).or_default();
                entry.push(v1 as u32);
                entry.push(v2 as u32);
                entry.push(v3 as u32);
            }
        }
        by_mat
            .into_iter()
            .map(|(material_index, indices)| DffMaterialSplit {
                material_index,
                indices,
            })
            .collect()
    } else {
        Vec::new()
    };

    let triangle_count: usize = splits.iter().map(|s| s.indices.len() / 3).sum();
    let _ = GEOM_FLAG_TRISTRIP;

    Ok(DffGeometry {
        index,
        flags,
        modulate_material_color: (flags & GEOM_FLAG_MODULATE_MAT_COLOR) != 0,
        positions,
        normals,
        uvs,
        day_colors,
        night_colors,
        bounding_sphere,
        materials,
        splits,
        effects_2dfx,
        has_skin_plg,
        skin,
        vertex_count: num_verts,
        triangle_count,
    })
}

/// Parse a full RenderWare `.dff` Clump into 3D frames, geometries, materials, 2DFX lights,
/// day/night vertex colors, atomics, HAnimPLG/SkinPLG skeleton, and optional embedded collision (`0x0253F2FA`).
/// Byte offset of the first top-level Clump chunk, walking over preceding top-level chunks.
fn find_first_clump_offset(bytes: &[u8]) -> Option<usize> {
    let mut off = 0usize;
    while off + 12 <= bytes.len() {
        let ty = u32::from_le_bytes(bytes[off..off + 4].try_into().ok()?);
        if ty == chunk_id::CLUMP {
            return Some(off);
        }
        let size = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().ok()?) as usize;
        off = off.checked_add(12)?.checked_add(size)?;
    }
    None
}

pub fn parse_dff(bytes: &[u8]) -> RwResult<DffClump> {
    // Some DFFs (animated water, signs) start with other top-level chunks, e.g. a UV Animation
    // Dictionary (0x2B), before the Clump; the game reads past them, so skip to the first Clump.
    let start = find_first_clump_offset(bytes).unwrap_or(0);
    let mut clump = parse_single_clump(&bytes[start..])?;
    attach_body_builds(&mut clump, bytes, start);
    Ok(clump)
}

/// Name of the body build a clump holds (`normal`, `fat`, `ripped`), from its frame names.
fn body_build_name(c: &DffClump) -> Option<&'static str> {
    c.frames.iter().find_map(|f| match f.name.trim().to_ascii_lowercase().as_str() {
        "normal" => Some("normal"),
        "fat" => Some("fat"),
        "ripped" => Some("ripped"),
        _ => None,
    })
}

/// When the file holds the Normal/Fat/Ripped clumps of a CJ model (same vertex counts), keep the
/// three meshes and show the Normal build by default.
fn attach_body_builds(first: &mut DffClump, bytes: &[u8], start: usize) {
    let Some(first_name) = body_build_name(first) else { return };
    let mut builds: Vec<(&'static str, Vec<DffBuildMesh>)> = Vec::new();
    let mesh_of = |c: &DffClump| -> Vec<DffBuildMesh> {
        c.geometries.iter().map(|g| DffBuildMesh { positions: g.positions.clone(), normals: g.normals.clone() }).collect()
    };
    builds.push((first_name, mesh_of(first)));
    let mut off = start;
    while off + 12 <= bytes.len() {
        let ty = u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
        let size = u32::from_le_bytes([bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7]]) as usize;
        let Some(next) = off.checked_add(12).and_then(|o| o.checked_add(size)) else { break };
        if ty == chunk_id::CLUMP && off != start {
            if let Ok(c) = parse_single_clump(&bytes[off..]) {
                let same_shape = c.geometries.len() == first.geometries.len()
                    && c.geometries.iter().zip(&first.geometries).all(|(a, b)| a.positions.len() == b.positions.len());
                if let (Some(n), true) = (body_build_name(&c), same_shape) {
                    builds.push((n, mesh_of(&c)));
                }
            }
        }
        off = next;
    }
    let take = |name: &str| builds.iter().find(|(n, _)| *n == name).map(|(_, m)| m.clone());
    let (Some(normal), Some(fat), Some(ripped)) = (take("normal"), take("fat"), take("ripped")) else { return };
    for (g, m) in first.geometries.iter_mut().zip(&normal) {
        g.positions = m.positions.clone();
        if m.normals.len() == g.normals.len() {
            g.normals = m.normals.clone();
        }
    }
    first.body_builds = Some(DffBodyBuilds { normal, fat, ripped });
}

fn parse_single_clump(bytes: &[u8]) -> RwResult<DffClump> {
    let mut r = RwReader::new(bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let clump_slice = r.read_chunk_slice(clump_hdr.chunk_size, true)?;
    let mut cr = RwReader::new(clump_slice);

    let rw_ver = clump_hdr.rw_version();
    let mut frames = Vec::new();
    let mut bone_hierarchy = Vec::new();
    let mut geometries = Vec::new();
    let mut atomics = Vec::new();
    let mut embedded_col_bytes = None;

    while cr.remaining() >= 12 {
        let Ok(hdr) = cr.read_chunk_header() else {
            break;
        };
        let Ok(body) = cr.read_chunk_slice(hdr.chunk_size, true) else {
            break;
        };
        match hdr.chunk_type {
            chunk_id::FRAME_LIST => {
                let (f, b) = parse_frame_list(body)?;
                frames = f;
                bone_hierarchy = b;
            }
            chunk_id::GEOMETRY_LIST => {
                let mut glr = RwReader::new(body);
                if let Ok(sh) = glr.expect_chunk(chunk_id::STRUCT) {
                    let _ = glr.read_chunk_slice(sh.chunk_size, true);
                }
                while glr.remaining() >= 12 {
                    let Ok(gh) = glr.read_chunk_header() else {
                        break;
                    };
                    let Ok(gb) = glr.read_chunk_slice(gh.chunk_size, true) else {
                        break;
                    };
                    if gh.chunk_type == chunk_id::GEOMETRY {
                        let g_idx = geometries.len();
                        geometries.push(parse_geometry(g_idx, gb)?);
                    }
                }
            }
            chunk_id::ATOMIC => {
                let mut ar = RwReader::new(body);
                if let Ok(sh) = ar.expect_chunk(chunk_id::STRUCT) {
                    if let Ok(sb) = ar.read_chunk_slice(sh.chunk_size, true) {
                        if sb.len() >= 12 {
                            let frame_index =
                                u32::from_le_bytes([sb[0], sb[1], sb[2], sb[3]]) as usize;
                            let geometry_index =
                                u32::from_le_bytes([sb[4], sb[5], sb[6], sb[7]]) as usize;
                            let flags = u32::from_le_bytes([sb[8], sb[9], sb[10], sb[11]]);
                            atomics.push(DffAtomic {
                                index: atomics.len(),
                                frame_index,
                                geometry_index,
                                flags,
                            });
                        }
                    }
                }
            }
            chunk_id::EXTENSION => {
                let mut er = RwReader::new(body);
                while er.remaining() >= 12 {
                    let Ok(eh) = er.read_chunk_header() else {
                        break;
                    };
                    let Ok(eb) = er.read_chunk_slice(eh.chunk_size, true) else {
                        break;
                    };
                    if eh.chunk_type == chunk_id::GTA_COLLISION_MODEL && !eb.is_empty() {
                        embedded_col_bytes = Some(eb.to_vec());
                    }
                }
            }
            _ => {}
        }
    }

    if geometries.is_empty() {
        return Err(RwError::InvalidFormat(
            "O arquivo DFF não contém nenhuma geometria 3D válida.".into(),
        ));
    }

    Ok(DffClump {
        rw_version: rw_ver.display_string(),
        rw_version_hex: format!("0x{:08X}", clump_hdr.rw_version_raw),
        frames,
        geometries,
        atomics,
        bone_hierarchy,
        embedded_col_bytes,
        body_builds: None,
    })
}

/// Physical 3D dimensions and area metrics of a `.dff` model (in GTA meters / m²).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DffBoundsSummary {
    pub size_x: f32,
    pub size_y: f32,
    pub size_z: f32,
    /// Horizontal ground footprint (`size_x * size_y`) in m².
    pub footprint_area: f32,
    /// Total 3D bounding-box surface area (`2*(xy + xz + yz)`) in m² — handles both wide buildings and tall thin poles cleanly.
    pub surface_area: f32,
    /// Largest axis span (`max(x, y, z)`) in meters.
    pub max_dim: f32,
}

/// Fast zero-allocation-heavy measurement of a `.dff`'s physical 3D bounding box & surface area
/// (skips materials, UVs, triangles, normals, and plugins so hundreds of models measure in milliseconds).
pub fn measure_dff_bounds(bytes: &[u8]) -> Option<DffBoundsSummary> {
    let mut r = RwReader::new(bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP).ok()?;
    let clump_slice = r.read_chunk_slice(clump_hdr.chunk_size, true).ok()?;
    let mut cr = RwReader::new(clump_slice);

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut min_z = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    let mut any_point = false;

    while cr.remaining() >= 12 {
        let Ok(hdr) = cr.read_chunk_header() else {
            break;
        };
        let Ok(body) = cr.read_chunk_slice(hdr.chunk_size, true) else {
            break;
        };
        if hdr.chunk_type != chunk_id::GEOMETRY_LIST {
            continue;
        }

        let mut glr = RwReader::new(body);
        if let Ok(sh) = glr.expect_chunk(chunk_id::STRUCT) {
            let _ = glr.read_chunk_slice(sh.chunk_size, true);
        }
        while glr.remaining() >= 12 {
            let Ok(gh) = glr.read_chunk_header() else {
                break;
            };
            let Ok(gb) = glr.read_chunk_slice(gh.chunk_size, true) else {
                break;
            };
            if gh.chunk_type != chunk_id::GEOMETRY {
                continue;
            }
            let mut gr = RwReader::new(gb);
            let Ok(sh) = gr.expect_chunk(chunk_id::STRUCT) else {
                continue;
            };
            let Ok(sb) = gr.read_chunk_slice(sh.chunk_size, true) else {
                continue;
            };
            let mut sr = RwReader::new(sb);
            if sr.remaining() < 16 {
                continue;
            }
            let flags = sr.read_u32().ok()?;
            let num_tris = sr.read_u32().ok()? as usize;
            let num_verts = sr.read_u32().ok()? as usize;
            let _num_morphs = sr.read_u32().ok()?;

            let rw_ver = sh.rw_version();
            let ver_num = ((rw_ver.major as u32) << 16)
                | ((rw_ver.minor as u32) << 12)
                | ((rw_ver.revision as u32) << 8)
                | (rw_ver.binary_revision as u32);
            if ver_num < 0x34000 && sr.remaining() >= 12 {
                let _ = sr.skip(12);
            }

            if (flags & GEOM_FLAG_NATIVE) == 0 {
                if (flags & GEOM_FLAG_PRELIT) != 0 {
                    if sr.skip(num_verts * 4).is_err() {
                        continue;
                    }
                }
                let mut num_uv_sets = ((flags >> 16) & 0xFF) as usize;
                if num_uv_sets == 0 {
                    if (flags & GEOM_FLAG_TEXTURED2) != 0 {
                        num_uv_sets = 2;
                    } else if (flags & GEOM_FLAG_TEXTURED) != 0 {
                        num_uv_sets = 1;
                    }
                }
                if sr.skip(num_uv_sets * num_verts * 8).is_err() {
                    continue;
                }
                if sr.skip(num_tris * 8).is_err() {
                    continue;
                }
            }

            if sr.remaining() < 24 {
                continue;
            }
            let sx = sr.read_f32().unwrap_or(0.0);
            let sy = sr.read_f32().unwrap_or(0.0);
            let sz = sr.read_f32().unwrap_or(0.0);
            let sr_rad = sr.read_f32().unwrap_or(0.0);
            let has_verts = sr.read_u32().unwrap_or(0) != 0;
            let _has_normals = sr.read_u32().unwrap_or(0);

            if (has_verts || (flags & GEOM_FLAG_POSITIONS) != 0)
                && num_verts > 0
                && sr.remaining() >= num_verts * 12
            {
                for _ in 0..num_verts {
                    let x = sr.read_f32().unwrap_or(0.0);
                    let y = sr.read_f32().unwrap_or(0.0);
                    let z = sr.read_f32().unwrap_or(0.0);
                    if x.is_finite() && y.is_finite() && z.is_finite() {
                        if x < min_x {
                            min_x = x;
                        }
                        if y < min_y {
                            min_y = y;
                        }
                        if z < min_z {
                            min_z = z;
                        }
                        if x > max_x {
                            max_x = x;
                        }
                        if y > max_y {
                            max_y = y;
                        }
                        if z > max_z {
                            max_z = z;
                        }
                        any_point = true;
                    }
                }
            } else if sr_rad.is_finite() && sr_rad > 0.0 {
                // Fallback to bounding sphere when positions are native/omitted
                min_x = min_x.min(sx - sr_rad);
                min_y = min_y.min(sy - sr_rad);
                min_z = min_z.min(sz - sr_rad);
                max_x = max_x.max(sx + sr_rad);
                max_y = max_y.max(sy + sr_rad);
                max_z = max_z.max(sz + sr_rad);
                any_point = true;
            }
        }
    }

    if !any_point {
        return None;
    }

    let size_x = (max_x - min_x).max(0.0);
    let size_y = (max_y - min_y).max(0.0);
    let size_z = (max_z - min_z).max(0.0);
    let footprint_area = size_x * size_y;
    let surface_area = 2.0 * (size_x * size_y + size_x * size_z + size_y * size_z);
    let max_dim = size_x.max(size_y).max(size_z);

    Some(DffBoundsSummary {
        size_x,
        size_y,
        size_z,
        footprint_area,
        surface_area,
        max_dim,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::RwWriter;
    use crate::version::RwVersion;

    #[test]
    fn clump_after_uv_anim_dictionary_is_found() {
        let mut b = Vec::new();
        // UV Animation Dictionary (0x2B) with a 4-byte body, then a Clump header.
        b.extend_from_slice(&0x2Bu32.to_le_bytes());
        b.extend_from_slice(&4u32.to_le_bytes());
        b.extend_from_slice(&0x1803FFFFu32.to_le_bytes());
        b.extend_from_slice(&[0; 4]);
        b.extend_from_slice(&chunk_id::CLUMP.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&0x1803FFFFu32.to_le_bytes());
        assert_eq!(find_first_clump_offset(&b), Some(16));
        assert_eq!(find_first_clump_offset(&b[16..]), Some(0));
        assert_eq!(find_first_clump_offset(&b[..16]), None);
    }

    /// The real Proper Fixes pool model, when extracted locally (skipped otherwise).
    #[test]
    fn real_dff_with_uv_anim_dictionary_parses() {
        let Ok(p) = std::env::var("RW_UVANIM_DFF") else { return };
        let bytes = std::fs::read(p).unwrap();
        let clump = parse_dff(&bytes).expect("parse DFF with leading UV anim dict");
        assert!(!clump.geometries.is_empty());
    }

    #[test]
    fn parse_synthetic_dff_with_day_night_colors_2dfx_and_binmesh() {
        let ver = RwVersion::GTASA_PC.to_raw();
        let mut w = RwWriter::new();
        w.write_chunk(chunk_id::CLUMP, ver, |cw| {
            // FrameList with 1 named frame ("chassis")
            cw.write_chunk(chunk_id::FRAME_LIST, ver, |fw| {
                fw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(1);
                    // Identity 3x3 rotation
                    for f in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
                        sw.write_bytes(&f.to_le_bytes());
                    }
                    // Position (0, 0, 1.5)
                    for f in [0.0f32, 0.0, 1.5] {
                        sw.write_bytes(&f.to_le_bytes());
                    }
                    sw.write_i32(-1); // root
                    sw.write_u32(0);
                    Ok(())
                })?;
                fw.write_chunk(chunk_id::EXTENSION, ver, |ew| {
                    ew.write_chunk(chunk_id::GTA_FRAME_NAME, ver, |nw| {
                        nw.write_bytes(b"chassis");
                        Ok(())
                    })?;
                    Ok(())
                })?;
                Ok(())
            })?;

            // GeometryList with 1 triangle, prelight day+night colors, BinMesh strip, and 1 2DFX light
            cw.write_chunk(chunk_id::GEOMETRY_LIST, ver, |glw| {
                glw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(1);
                    Ok(())
                })?;
                glw.write_chunk(chunk_id::GEOMETRY, ver, |gw| {
                    gw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                        let flags = GEOM_FLAG_POSITIONS
                            | GEOM_FLAG_TEXTURED
                            | GEOM_FLAG_PRELIT
                            | GEOM_FLAG_NORMALS
                            | (1 << 16);
                        sw.write_u32(flags);
                        sw.write_u32(1); // 1 tri
                        sw.write_u32(3); // 3 verts
                        sw.write_u32(1); // 1 morph target
                        // Day vertex colors (3 * RGBA)
                        for _ in 0..3 {
                            sw.write_bytes(&[200, 200, 200, 255]);
                        }
                        // UVs
                        for f in [0.0f32, 0.0, 1.0, 0.0, 0.5, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        // Triangle (v2=1, v1=0, mat=0, v3=2)
                        sw.write_u16(1);
                        sw.write_u16(0);
                        sw.write_u16(0);
                        sw.write_u16(2);
                        // Morph target 0 bounding sphere
                        for f in [0.0f32, 0.0, 0.0, 2.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_u32(1); // has verts
                        sw.write_u32(1); // has normals
                        for f in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        for f in [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        Ok(())
                    })?;
                    gw.write_chunk(chunk_id::MATERIAL_LIST, ver, |mlw| {
                        mlw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                            sw.write_u32(1);
                            sw.write_i32(-1);
                            Ok(())
                        })?;
                        mlw.write_chunk(chunk_id::MATERIAL, ver, |mw| {
                            mw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                                sw.write_u32(0);
                                sw.write_bytes(&[255, 128, 64, 255]);
                                sw.write_u32(0);
                                sw.write_u32(1);
                                for f in [1.0f32, 0.5, 1.0] {
                                    sw.write_bytes(&f.to_le_bytes());
                                }
                                Ok(())
                            })?;
                            mw.write_chunk(chunk_id::TEXTURE, ver, |tw| {
                                tw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                                    sw.write_u32(0x1102);
                                    Ok(())
                                })?;
                                tw.write_chunk(chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(b"bodypaint\0\0\0");
                                    Ok(())
                                })?;
                                tw.write_chunk(chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(b"\0\0\0\0");
                                    Ok(())
                                })?;
                                Ok(())
                            })?;
                            Ok(())
                        })?;
                        Ok(())
                    })?;
                    gw.write_chunk(chunk_id::EXTENSION, ver, |ew| {
                        // Night vertex colors
                        ew.write_chunk(chunk_id::GTA_EXTRA_VERT_COL, ver, |nw| {
                            nw.write_u32(1);
                            for _ in 0..3 {
                                nw.write_bytes(&[40, 60, 120, 255]);
                            }
                            Ok(())
                        })?;
                        // 2DFX Light
                        ew.write_chunk(chunk_id::GTA_2DFX, ver, |fxw| {
                            fxw.write_u32(1);
                            for f in [1.0f32, 2.0, 3.0] {
                                fxw.write_bytes(&f.to_le_bytes());
                            }
                            fxw.write_u32(0); // Light
                            fxw.write_u32(76); // size
                            fxw.write_bytes(&[255, 220, 100, 255]);
                            for f in [100.0f32, 12.5, 1.2, 2.0] {
                                fxw.write_bytes(&f.to_le_bytes());
                            }
                            fxw.write_bytes(&[0, 1, 0, 128, 0]);
                            fxw.write_fixed_cstr("coronastar", 24);
                            fxw.write_fixed_cstr("shad_exp", 24);
                            fxw.write_bytes(&[0, 0, 0]);
                            Ok(())
                        })?;
                        Ok(())
                    })?;
                    Ok(())
                })?;
                Ok(())
            })?;

            // Atomic linking frame 0 -> geometry 0
            cw.write_chunk(chunk_id::ATOMIC, ver, |aw| {
                aw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(0);
                    sw.write_u32(0);
                    sw.write_u32(5);
                    Ok(())
                })?;
                Ok(())
            })?;
            Ok(())
        })
        .unwrap();

        let raw = w.into_bytes();
        let clump = parse_dff(&raw).unwrap();
        assert_eq!(clump.frames.len(), 1);
        assert_eq!(clump.frames[0].name, "chassis");
        assert_eq!(clump.atomics.len(), 1);
        assert_eq!(clump.geometries.len(), 1);
        let g = &clump.geometries[0];
        assert_eq!(g.vertex_count, 3);
        assert_eq!(g.triangle_count, 1);
        assert_eq!(g.day_colors.len(), 12);
        assert_eq!(g.night_colors.len(), 12);
        assert_eq!(g.effects_2dfx.len(), 1);
        assert_eq!(g.effects_2dfx[0].corona_tex.as_deref(), Some("coronastar"));
        assert_eq!(clump.referenced_textures(), vec!["bodypaint"]);

        let bounds = measure_dff_bounds(&raw).unwrap();
        assert!((bounds.size_x - 1.0).abs() < 1e-4);
        assert!((bounds.size_y - 1.0).abs() < 1e-4);
        assert!((bounds.footprint_area - 1.0).abs() < 1e-4);
        assert!((bounds.surface_area - 2.0).abs() < 1e-4);
    }
}
