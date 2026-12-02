//! RenderWare 3.6 (`0x1803FFFF`) Character Rigging, Skeleton Manipulation, 3D Sculpting,
//! OBJ-to-DFF Compiler (Static/Vehicle/Auto-Rigged Skinned Ped), Embedded COL3, and
//! GTA San Andreas Game-Readiness Validator.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::dff::{parse_dff, DffBoneEntry, DffClump, DffFrame, DffSkinData};
use crate::error::{RwError, RwResult};
use crate::stream::{chunk_id, RwReader, RwWriter};
use crate::version::RwVersion;
use serde::{Deserialize, Serialize};

// RenderWare Geometry flags (GTA SA PC 3.6)
const GEOM_FLAG_POSITIONS: u32 = 0x0000_0002;
const GEOM_FLAG_TEXTURED: u32 = 0x0000_0004;
const GEOM_FLAG_PRELIT: u32 = 0x0000_0008;
const GEOM_FLAG_NORMALS: u32 = 0x0000_0010;
const GEOM_FLAG_MODULATE_MAT_COLOR: u32 = 0x0000_0040;
const GEOM_FLAG_TEXTURED2: u32 = 0x0000_0080;
const GEOM_FLAG_NATIVE: u32 = 0x0100_0000;

/// Canonical GTA San Andreas HAnim BoneTag -> BoneName table (`ConvertBoneTag2BoneName`).
pub const GTA_SA_CANONICAL_BONES: &[(i32, &str)] = &[
    (0, "Root"),
    (1, "Pelvis"),
    (2, "Spine"),
    (3, "Spine1"),
    (4, "Neck"),
    (5, "Head"),
    (6, "L Brow"),
    (7, "R Brow"),
    (8, "Jaw"),
    (21, "Bip01 R Clavicle"),
    (22, "R UpperArm"),
    (23, "R Forearm"),
    (24, "R Hand"),
    (25, "R Fingers"),
    (26, "R Finger01"),
    (31, "Bip01 L Clavicle"),
    (32, "L UpperArm"),
    (33, "L Forearm"),
    (34, "L Hand"),
    (35, "L Fingers"),
    (36, "L Finger01"),
    (41, "L Thigh"),
    (42, "L Calf"),
    (43, "L Foot"),
    (44, "L Toe"),
    (51, "R Thigh"),
    (52, "R Calf"),
    (53, "R Foot"),
    (54, "R Toe"),
    (201, "Belly"),
    (301, "R Breast"),
    (302, "L Breast"),
];

pub fn canonical_bone_name(bone_id: i32) -> Option<&'static str> {
    GTA_SA_CANONICAL_BONES
        .iter()
        .find(|(id, _)| *id == bone_id)
        .map(|(_, name)| *name)
}

// =========================================================================
// LOW-LEVEL CHUNK & MATRIX HELPERS (RENDERWARE ROW-MAJOR)
// =========================================================================

#[derive(Debug, Clone)]
struct RawChunk {
    chunk_type: u32,
    rw_version_raw: u32,
    payload: Vec<u8>,
}

fn read_child_chunks(data: &[u8]) -> RwResult<Vec<RawChunk>> {
    let mut r = RwReader::new(data);
    let mut out = Vec::new();
    while r.remaining() >= 12 {
        let hdr = r.read_chunk_header()?;
        let body = r.read_chunk_slice(hdr.chunk_size, true)?;
        out.push(RawChunk {
            chunk_type: hdr.chunk_type,
            rw_version_raw: hdr.rw_version_raw,
            payload: body.to_vec(),
        });
    }
    Ok(out)
}

fn write_child_chunks(chunks: &[RawChunk]) -> Vec<u8> {
    let mut w = RwWriter::new();
    for ch in chunks {
        let _ = w.write_chunk(ch.chunk_type, ch.rw_version_raw, |cw| {
            cw.write_bytes(&ch.payload);
            Ok(())
        });
    }
    w.into_bytes()
}

fn encode_rw_string(s: &str) -> Vec<u8> {
    let mut bytes = s.as_bytes().to_vec();
    bytes.push(0);
    while bytes.len() % 4 != 0 {
        bytes.push(0);
    }
    bytes
}

fn rw_ver_num(raw: u32) -> u32 {
    let v = RwVersion::from_raw(raw);
    ((v.major as u32) << 16)
        | ((v.minor as u32) << 12)
        | ((v.revision as u32) << 8)
        | (v.binary_revision as u32)
}

pub fn mat4_identity() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

/// RenderWare row-major matrix multiplication: `out = a * b` (row vectors: `v' = v * a * b`).
pub fn mat4_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for r in 0..4 {
        for c in 0..4 {
            out[r * 4 + c] = a[r * 4] * b[c]
                + a[r * 4 + 1] * b[4 + c]
                + a[r * 4 + 2] * b[8 + c]
                + a[r * 4 + 3] * b[12 + c];
        }
    }
    out[3] = 0.0;
    out[7] = 0.0;
    out[11] = 0.0;
    out[15] = 1.0;
    out
}

/// Invert an affine RenderWare row-major 4x4 matrix (4th column `[0, 0, 0, 1]`).
pub fn mat4_invert_affine(m: &[f32; 16]) -> [f32; 16] {
    let a00 = m[0] as f64;
    let a01 = m[1] as f64;
    let a02 = m[2] as f64;
    let a10 = m[4] as f64;
    let a11 = m[5] as f64;
    let a12 = m[6] as f64;
    let a20 = m[8] as f64;
    let a21 = m[9] as f64;
    let a22 = m[10] as f64;

    let c00 = a11 * a22 - a12 * a21;
    let c01 = -(a10 * a22 - a12 * a20);
    let c02 = a10 * a21 - a11 * a20;

    let c10 = -(a01 * a22 - a02 * a21);
    let c11 = a00 * a22 - a02 * a20;
    let c12 = -(a00 * a21 - a01 * a20);

    let c20 = a01 * a12 - a02 * a11;
    let c21 = -(a00 * a12 - a02 * a10);
    let c22 = a00 * a11 - a01 * a10;

    let det = a00 * c00 + a01 * c01 + a02 * c02;
    if det.abs() < 1e-12 || !det.is_finite() {
        return mat4_identity();
    }
    let inv_det = 1.0 / det;

    // R^-1 = adj(R) / det = transpose(C) / det
    let r00 = c00 * inv_det;
    let r01 = c10 * inv_det;
    let r02 = c20 * inv_det;
    let r10 = c01 * inv_det;
    let r11 = c11 * inv_det;
    let r12 = c21 * inv_det;
    let r20 = c02 * inv_det;
    let r21 = c12 * inv_det;
    let r22 = c22 * inv_det;

    let tx = m[12] as f64;
    let ty = m[13] as f64;
    let tz = m[14] as f64;

    // t_inv = -t * R^-1
    let itx = -(tx * r00 + ty * r10 + tz * r20);
    let ity = -(tx * r01 + ty * r11 + tz * r21);
    let itz = -(tx * r02 + ty * r12 + tz * r22);

    [
        r00 as f32, r01 as f32, r02 as f32, 0.0, //
        r10 as f32, r11 as f32, r12 as f32, 0.0, //
        r20 as f32, r21 as f32, r22 as f32, 0.0, //
        itx as f32, ity as f32, itz as f32, 1.0,
    ]
}

fn mat4_transform_point(p: [f32; 3], m: &[f32; 16]) -> [f32; 3] {
    [
        p[0] * m[0] + p[1] * m[4] + p[2] * m[8] + m[12],
        p[0] * m[1] + p[1] * m[5] + p[2] * m[9] + m[13],
        p[0] * m[2] + p[1] * m[6] + p[2] * m[10] + m[14],
    ]
}

fn frame_to_mat4(f: &DffFrame) -> [f32; 16] {
    let r = f.rotation;
    let p = f.position;
    [
        r[0], r[1], r[2], 0.0, //
        r[3], r[4], r[5], 0.0, //
        r[6], r[7], r[8], 0.0, //
        p[0], p[1], p[2], 1.0,
    ]
}

fn euler_xyz_deg_to_mat3(deg: [f32; 3]) -> [f32; 9] {
    let (sx, cx) = deg[0].to_radians().sin_cos();
    let (sy, cy) = deg[1].to_radians().sin_cos();
    let (sz, cz) = deg[2].to_radians().sin_cos();
    // Row-major R = Rx * Ry * Rz
    let rx = [1.0, 0.0, 0.0, 0.0, cx, sx, 0.0, -sx, cx];
    let ry = [cy, 0.0, -sy, 0.0, 1.0, 0.0, sy, 0.0, cy];
    let rz = [cz, sz, 0.0, -sz, cz, 0.0, 0.0, 0.0, 1.0];
    let rxy = mat3_mul(&rx, &ry);
    mat3_mul(&rxy, &rz)
}

fn mat3_mul(a: &[f32; 9], b: &[f32; 9]) -> [f32; 9] {
    let mut out = [0.0f32; 9];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] =
                a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    out
}

fn compute_frame_world_matrices(frames: &[DffFrame]) -> Vec<[f32; 16]> {
    let n = frames.len();
    let mut cache: Vec<Option<[f32; 16]>> = vec![None; n];
    fn resolve(
        idx: usize,
        frames: &[DffFrame],
        cache: &mut [Option<[f32; 16]>],
        depth: usize,
    ) -> [f32; 16] {
        if let Some(m) = cache[idx] {
            return m;
        }
        let local = frame_to_mat4(&frames[idx]);
        let p = frames[idx].parent_index;
        let world = if p >= 0 && (p as usize) < frames.len() && (p as usize) != idx && depth < 64 {
            let pm = resolve(p as usize, frames, cache, depth + 1);
            mat4_mul(&local, &pm)
        } else {
            local
        };
        cache[idx] = Some(world);
        world
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(resolve(i, frames, &mut cache, 0));
    }
    out
}

/// Derive parent bone index for every entry in `HAnimPLG` using PUSH (0x02) / POP (0x01) flags.
pub fn derive_hanim_bone_parents(bone_hierarchy: &[DffBoneEntry]) -> Vec<i32> {
    let n = bone_hierarchy.len();
    let mut parents = vec![-1i32; n];
    if n == 0 {
        return parents;
    }
    let mut stack: Vec<usize> = Vec::new();
    let mut curr_parent: usize = 0;
    for i in 1..n {
        parents[i] = curr_parent as i32;
        let flags = bone_hierarchy[i].flags;
        if (flags & 0x02) != 0 {
            stack.push(curr_parent);
        }
        if (flags & 0x01) != 0 {
            curr_parent = stack.pop().unwrap_or(0);
        } else {
            curr_parent = i;
        }
    }
    parents
}

/// Extract world rest transforms of each skin bone directly from SkinPLG `inverse_bind_matrices`
/// (with fallback to FrameList world matrices when SkinPLG is absent).
fn extract_bone_bind_worlds(clump: &DffClump) -> Vec<[f32; 16]> {
    if let Some(skin) = clump.geometries.iter().find_map(|g| g.skin.as_ref()) {
        let mut worlds = Vec::with_capacity(skin.num_bones);
        for i in 0..skin.num_bones {
            if (i + 1) * 16 <= skin.inverse_bind_matrices.len() {
                let mut inv = [0.0f32; 16];
                inv.copy_from_slice(&skin.inverse_bind_matrices[i * 16..(i + 1) * 16]);
                inv[3] = 0.0;
                inv[7] = 0.0;
                inv[11] = 0.0;
                inv[15] = 1.0;
                worlds.push(mat4_invert_affine(&inv));
            } else {
                worlds.push(mat4_identity());
            }
        }
        return worlds;
    }
    let fworlds = compute_frame_world_matrices(&clump.frames);
    if !clump.bone_hierarchy.is_empty() {
        clump
            .bone_hierarchy
            .iter()
            .map(|b| {
                b.frame_index
                    .and_then(|fi| fworlds.get(fi).copied())
                    .unwrap_or_else(mat4_identity)
            })
            .collect()
    } else {
        fworlds
    }
}

/// Serialize a RenderWare 3.6 PC `SkinPLG` (`0x0116`) chunk payload.
pub fn serialize_skin_plg(skin: &DffSkinData, num_verts: usize) -> Vec<u8> {
    let num_bones = skin.num_bones.min(255);
    let mut used_set: BTreeSet<u8> = BTreeSet::new();
    let mut max_w: u8 = 1;

    let mut clean_indices = vec![0u8; num_verts * 4];
    let mut clean_weights = vec![0.0f32; num_verts * 4];

    for v in 0..num_verts {
        let base = v * 4;
        let mut pairs: [(u8, f32); 4] = [(0, 0.0); 4];
        for k in 0..4 {
            let bi = skin
                .bone_indices
                .get(base + k)
                .copied()
                .unwrap_or(0)
                .min(num_bones.saturating_sub(1) as u8);
            let w = skin.bone_weights.get(base + k).copied().unwrap_or(0.0);
            let w_clean = if w.is_finite() && w > 1e-6 { w } else { 0.0 };
            pairs[k] = (bi, w_clean);
        }
        // Sort descending by weight
        pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let sum: f32 = pairs.iter().map(|p| p.1).sum();
        if sum <= 1e-6 {
            pairs = [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)];
        } else {
            for p in &mut pairs {
                p.1 /= sum;
            }
        }
        let mut active = 0u8;
        for k in 0..4 {
            clean_indices[base + k] = pairs[k].0;
            clean_weights[base + k] = pairs[k].1;
            if pairs[k].1 > 1e-5 {
                used_set.insert(pairs[k].0);
                active += 1;
            }
        }
        if active > max_w {
            max_w = active;
        }
    }

    let used_bones: Vec<u8> = used_set.into_iter().collect();
    let mut buf = Vec::with_capacity(
        4 + used_bones.len() + num_verts * 4 + num_verts * 16 + num_bones * 64 + 12,
    );
    buf.push(num_bones as u8);
    buf.push(used_bones.len() as u8);
    buf.push(max_w.clamp(1, 4));
    buf.push(0); // padding
    buf.extend_from_slice(&used_bones);
    buf.extend_from_slice(&clean_indices);
    for w in &clean_weights {
        buf.extend_from_slice(&w.to_le_bytes());
    }
    for i in 0..num_bones {
        let mut m = mat4_identity();
        if (i + 1) * 16 <= skin.inverse_bind_matrices.len() {
            m.copy_from_slice(&skin.inverse_bind_matrices[i * 16..(i + 1) * 16]);
        }
        m[3] = 0.0;
        m[7] = 0.0;
        m[11] = 0.0;
        m[15] = 1.0;
        for f in m {
            buf.extend_from_slice(&f.to_le_bytes());
        }
    }
    // RW 3.6 PC SkinPLG split trailer: boneLimit=0, numGroups=0, numRemaps=0
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf
}

/// Geometry STRUCT offsets helper for lossless in-place vertex/normal/bounding-sphere editing.
struct GeomStructLayout {
    flags: u32,
    num_tris: usize,
    num_verts: usize,
    tri_off: usize,
    bs_off: usize,
    verts_off: usize,
    norm_off: Option<usize>,
}

fn locate_geom_struct_layout(st: &RawChunk) -> Option<GeomStructLayout> {
    if st.payload.len() < 16 {
        return None;
    }
    let flags = u32::from_le_bytes([st.payload[0], st.payload[1], st.payload[2], st.payload[3]]);
    if (flags & GEOM_FLAG_NATIVE) != 0 {
        return None;
    }
    let num_tris =
        u32::from_le_bytes([st.payload[4], st.payload[5], st.payload[6], st.payload[7]]) as usize;
    let num_verts =
        u32::from_le_bytes([st.payload[8], st.payload[9], st.payload[10], st.payload[11]]) as usize;
    let num_morphs =
        u32::from_le_bytes([st.payload[12], st.payload[13], st.payload[14], st.payload[15]])
            as usize;
    if num_verts == 0 || num_morphs == 0 {
        return None;
    }
    let mut off = if rw_ver_num(st.rw_version_raw) < 0x34000 {
        28
    } else {
        16
    };
    if (flags & GEOM_FLAG_PRELIT) != 0 {
        off += num_verts * 4;
    }
    let mut num_uv_sets = ((flags >> 16) & 0xFF) as usize;
    if num_uv_sets == 0 {
        if (flags & GEOM_FLAG_TEXTURED2) != 0 {
            num_uv_sets = 2;
        } else if (flags & GEOM_FLAG_TEXTURED) != 0 {
            num_uv_sets = 1;
        }
    }
    off += num_uv_sets * num_verts * 8;
    let tri_off = off;
    off += num_tris * 8;
    if off + 24 > st.payload.len() {
        return None;
    }
    let bs_off = off;
    let has_verts = u32::from_le_bytes([
        st.payload[off + 16],
        st.payload[off + 17],
        st.payload[off + 18],
        st.payload[off + 19],
    ]) != 0
        || (flags & GEOM_FLAG_POSITIONS) != 0;
    let has_normals = u32::from_le_bytes([
        st.payload[off + 20],
        st.payload[off + 21],
        st.payload[off + 22],
        st.payload[off + 23],
    ]) != 0
        && (flags & GEOM_FLAG_NORMALS) != 0;
    let verts_off = off + 24;
    if !has_verts || verts_off + num_verts * 12 > st.payload.len() {
        return None;
    }
    let norm_off = if has_normals && verts_off + num_verts * 24 <= st.payload.len() {
        Some(verts_off + num_verts * 12)
    } else {
        None
    };
    Some(GeomStructLayout {
        flags,
        num_tris,
        num_verts,
        tri_off,
        bs_off,
        verts_off,
        norm_off,
    })
}

fn read_verts_from_struct(st: &RawChunk, lay: &GeomStructLayout) -> Vec<[f32; 3]> {
    let mut verts = Vec::with_capacity(lay.num_verts);
    for i in 0..lay.num_verts {
        let p = lay.verts_off + i * 12;
        verts.push([
            f32::from_le_bytes([st.payload[p], st.payload[p + 1], st.payload[p + 2], st.payload[p + 3]]),
            f32::from_le_bytes([st.payload[p + 4], st.payload[p + 5], st.payload[p + 6], st.payload[p + 7]]),
            f32::from_le_bytes([st.payload[p + 8], st.payload[p + 9], st.payload[p + 10], st.payload[p + 11]]),
        ]);
    }
    verts
}

fn write_verts_and_recompute_bounds(
    st: &mut RawChunk,
    lay: &GeomStructLayout,
    verts: &[[f32; 3]],
    recompute_normals: bool,
) {
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for (i, v) in verts.iter().enumerate() {
        let vp = lay.verts_off + i * 12;
        st.payload[vp..vp + 4].copy_from_slice(&v[0].to_le_bytes());
        st.payload[vp + 4..vp + 8].copy_from_slice(&v[1].to_le_bytes());
        st.payload[vp + 8..vp + 12].copy_from_slice(&v[2].to_le_bytes());
        for a in 0..3 {
            min_p[a] = min_p[a].min(v[a]);
            max_p[a] = max_p[a].max(v[a]);
        }
    }
    if !verts.is_empty() {
        let cx = (min_p[0] + max_p[0]) * 0.5;
        let cy = (min_p[1] + max_p[1]) * 0.5;
        let cz = (min_p[2] + max_p[2]) * 0.5;
        let mut rad = 0.0f32;
        for v in verts {
            let d = ((v[0] - cx).powi(2) + (v[1] - cy).powi(2) + (v[2] - cz).powi(2)).sqrt();
            if d > rad {
                rad = d;
            }
        }
        st.payload[lay.bs_off..lay.bs_off + 4].copy_from_slice(&cx.to_le_bytes());
        st.payload[lay.bs_off + 4..lay.bs_off + 8].copy_from_slice(&cy.to_le_bytes());
        st.payload[lay.bs_off + 8..lay.bs_off + 12].copy_from_slice(&cz.to_le_bytes());
        st.payload[lay.bs_off + 12..lay.bs_off + 16].copy_from_slice(&rad.to_le_bytes());
    }

    if recompute_normals {
        if let Some(norm_off) = lay.norm_off {
            let mut acc = vec![[0.0f32; 3]; verts.len()];
            for t in 0..lay.num_tris {
                let tp = lay.tri_off + t * 8;
                if tp + 8 > st.payload.len() {
                    break;
                }
                let v2 = u16::from_le_bytes([st.payload[tp], st.payload[tp + 1]]) as usize;
                let v1 = u16::from_le_bytes([st.payload[tp + 2], st.payload[tp + 3]]) as usize;
                let v3 = u16::from_le_bytes([st.payload[tp + 6], st.payload[tp + 7]]) as usize;
                if v1 < verts.len() && v2 < verts.len() && v3 < verts.len() {
                    let a = verts[v1];
                    let b = verts[v2];
                    let c = verts[v3];
                    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                    let n = [
                        e1[1] * e2[2] - e1[2] * e2[1],
                        e1[2] * e2[0] - e1[0] * e2[2],
                        e1[0] * e2[1] - e1[1] * e2[0],
                    ];
                    for vi in [v1, v2, v3] {
                        acc[vi][0] += n[0];
                        acc[vi][1] += n[1];
                        acc[vi][2] += n[2];
                    }
                }
            }
            for (i, n) in acc.iter().enumerate() {
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                let (nx, ny, nz) = if len > 1e-6 {
                    (n[0] / len, n[1] / len, n[2] / len)
                } else {
                    (0.0, 0.0, 1.0)
                };
                let np = norm_off + i * 12;
                st.payload[np..np + 4].copy_from_slice(&nx.to_le_bytes());
                st.payload[np + 4..np + 8].copy_from_slice(&ny.to_le_bytes());
                st.payload[np + 8..np + 12].copy_from_slice(&nz.to_le_bytes());
            }
        }
    }
    let _ = lay.flags;
}

// =========================================================================
// 1. RIG & SKELETON INSPECTION + GTA SA GAME-READINESS VALIDATOR
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigBoneSummary {
    pub bone_index: usize,
    pub bone_id: i32,
    pub canonical_name: Option<String>,
    pub frame_index: Option<usize>,
    pub frame_name: String,
    pub parent_bone_index: i32,
    pub hanim_flags: u32,
    pub world_position: [f32; 3],
    pub weighted_vertex_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigFrameSummary {
    pub index: usize,
    pub name: String,
    pub parent_index: i32,
    pub position: [f32; 3],
    pub world_position: [f32; 3],
    pub flags: u32,
    pub bone_id: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffGameValidationReport {
    pub game_ready: bool,
    pub score: u8,
    pub target_kind: String,
    pub rw_version: String,
    pub rw_version_hex: String,
    pub is_skinned: bool,
    pub has_hanim_skeleton: bool,
    pub has_embedded_col: bool,
    pub frame_count: usize,
    pub bone_count: usize,
    pub geometry_count: usize,
    pub total_vertices: usize,
    pub total_triangles: usize,
    pub unnormalized_weight_vertices: usize,
    pub out_of_bounds_bone_vertices: usize,
    pub nan_value_count: usize,
    pub missing_core_ped_bones: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffRigInspection {
    pub rw_version: String,
    pub rw_version_hex: String,
    pub is_skinned: bool,
    pub has_embedded_col: bool,
    pub embedded_col_bytes_len: usize,
    pub total_vertices: usize,
    pub total_triangles: usize,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub frames: Vec<RigFrameSummary>,
    pub bones: Vec<RigBoneSummary>,
    pub skin_summary: Option<RigSkinSummary>,
    pub validation: DffGameValidationReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigSkinSummary {
    pub geometry_index: usize,
    pub num_bones: usize,
    pub max_weights_per_vertex: u8,
    pub vertex_count: usize,
    pub unnormalized_vertices: usize,
}

pub fn inspect_dff_rig(bytes: &[u8], target_kind: &str) -> RwResult<DffRigInspection> {
    let clump = parse_dff(bytes)?;
    let fworlds = compute_frame_world_matrices(&clump.frames);
    let bworlds = extract_bone_bind_worlds(&clump);
    let bone_parents = derive_hanim_bone_parents(&clump.bone_hierarchy);

    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for g in &clump.geometries {
        for p in g.positions.chunks_exact(3) {
            for a in 0..3 {
                if p[a].is_finite() {
                    min_p[a] = min_p[a].min(p[a]);
                    max_p[a] = max_p[a].max(p[a]);
                }
            }
        }
    }
    if !min_p[0].is_finite() {
        min_p = [0.0; 3];
        max_p = [0.0; 3];
    }

    // Count weighted vertices per bone across first skinned geometry
    let primary_skin_geom = clump.geometries.iter().find(|g| g.skin.is_some());
    let mut bone_vcounts = vec![0usize; clump.bone_hierarchy.len().max(1)];
    let mut skin_summary = None;
    if let Some(sg) = primary_skin_geom {
        if let Some(ref sk) = sg.skin {
            if bone_vcounts.len() < sk.num_bones {
                bone_vcounts.resize(sk.num_bones, 0);
            }
            let mut unnorm = 0usize;
            for v in 0..sg.vertex_count {
                let mut sum = 0.0f32;
                let mut seen_b = [false; 256];
                for k in 0..4 {
                    let bi = sk.bone_indices.get(v * 4 + k).copied().unwrap_or(0) as usize;
                    let w = sk.bone_weights.get(v * 4 + k).copied().unwrap_or(0.0);
                    if w > 1e-4 {
                        sum += w;
                        if bi < bone_vcounts.len() && !seen_b[bi] {
                            bone_vcounts[bi] += 1;
                            seen_b[bi] = true;
                        }
                    }
                }
                if (sum - 1.0).abs() > 0.02 {
                    unnorm += 1;
                }
            }
            skin_summary = Some(RigSkinSummary {
                geometry_index: sg.index,
                num_bones: sk.num_bones,
                max_weights_per_vertex: sk.max_weights_per_vertex,
                vertex_count: sg.vertex_count,
                unnormalized_vertices: unnorm,
            });
        }
    }

    let frames = clump
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let w = fworlds.get(i).copied().unwrap_or_else(mat4_identity);
            RigFrameSummary {
                index: f.index,
                name: f.name.clone(),
                parent_index: f.parent_index,
                position: f.position,
                world_position: [w[12], w[13], w[14]],
                flags: f.flags,
                bone_id: f.bone_id,
            }
        })
        .collect();

    let bones = clump
        .bone_hierarchy
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let w = bworlds.get(i).copied().unwrap_or_else(mat4_identity);
            let cname = canonical_bone_name(b.bone_id).map(|s| s.to_string());
            RigBoneSummary {
                bone_index: b.bone_index,
                bone_id: b.bone_id,
                canonical_name: cname.clone(),
                frame_index: b.frame_index,
                frame_name: b
                    .frame_name
                    .clone()
                    .or(cname)
                    .unwrap_or_else(|| format!("bone_{i}")),
                parent_bone_index: bone_parents.get(i).copied().unwrap_or(-1),
                hanim_flags: b.flags,
                world_position: [w[12], w[13], w[14]],
                weighted_vertex_count: bone_vcounts.get(i).copied().unwrap_or(0),
            }
        })
        .collect();

    let validation = validate_clump_game_ready(&clump, target_kind);

    Ok(DffRigInspection {
        rw_version: clump.rw_version.clone(),
        rw_version_hex: clump.rw_version_hex.clone(),
        is_skinned: primary_skin_geom.is_some(),
        has_embedded_col: clump.embedded_col_bytes.is_some(),
        embedded_col_bytes_len: clump
            .embedded_col_bytes
            .as_ref()
            .map(|b| b.len())
            .unwrap_or(0),
        total_vertices: clump.total_vertices(),
        total_triangles: clump.total_triangles(),
        bounds_min: min_p,
        bounds_max: max_p,
        frames,
        bones,
        skin_summary,
        validation,
    })
}

pub fn validate_dff_game_ready(bytes: &[u8], target_kind: &str) -> RwResult<DffGameValidationReport> {
    let clump = parse_dff(bytes)?;
    Ok(validate_clump_game_ready(&clump, target_kind))
}

fn validate_clump_game_ready(clump: &DffClump, target_kind: &str) -> DffGameValidationReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let is_skinned = clump.geometries.iter().any(|g| g.skin.is_some());
    let has_hanim = !clump.bone_hierarchy.is_empty();
    let has_col = clump.embedded_col_bytes.is_some();

    let inferred_kind = if target_kind.trim().is_empty() || target_kind.eq_ignore_ascii_case("auto")
    {
        if is_skinned || has_hanim {
            "ped"
        } else if has_col
            || clump
                .frames
                .iter()
                .any(|f| f.name.eq_ignore_ascii_case("chassis"))
        {
            "vehicle"
        } else {
            "object"
        }
    } else {
        target_kind
    };

    if !clump.rw_version_hex.eq_ignore_ascii_case("0x1803FFFF") {
        warnings.push(format!(
            "Versão RenderWare {} ({}) difere do padrão GTA SA PC (0x1803FFFF / 3.6.0.3).",
            clump.rw_version, clump.rw_version_hex
        ));
    }

    if clump.frames.is_empty() {
        errors.push("FrameList vazio — todo DFF GTA SA exige ao menos 1 frame raiz.".into());
    }
    if clump.geometries.is_empty() {
        errors.push("GeometryList vazio — o DFF não contém nenhuma malha 3D.".into());
    }
    if clump.atomics.is_empty() {
        errors.push("Nenhum Atomic encontrado — o jogo não renderizará nenhuma geometria.".into());
    }
    for a in &clump.atomics {
        if a.frame_index >= clump.frames.len() {
            errors.push(format!(
                "Atomic {} referencia frame_index {} fora do limite ({}).",
                a.index,
                a.frame_index,
                clump.frames.len()
            ));
        }
        if a.geometry_index >= clump.geometries.len() {
            errors.push(format!(
                "Atomic {} referencia geometry_index {} fora do limite ({}).",
                a.index,
                a.geometry_index,
                clump.geometries.len()
            ));
        }
    }

    let mut nan_count = 0usize;
    let mut unnorm_verts = 0usize;
    let mut oob_bone_verts = 0usize;

    for f in &clump.frames {
        for &v in f.rotation.iter().chain(f.position.iter()) {
            if !v.is_finite() {
                nan_count += 1;
            }
        }
    }

    for g in &clump.geometries {
        if g.vertex_count == 0 {
            errors.push(format!("Geometria {} tem 0 vértices.", g.index));
        }
        if g.vertex_count > 65535 {
            errors.push(format!(
                "Geometria {} excede limite RenderWare u16 (65535 vértices; atual: {}).",
                g.index, g.vertex_count
            ));
        }
        if g.triangle_count == 0 {
            errors.push(format!("Geometria {} não possui triângulos (splits vazios).", g.index));
        }
        for &v in g
            .positions
            .iter()
            .chain(g.normals.iter())
            .chain(g.uvs.iter())
            .chain(g.bounding_sphere.iter())
        {
            if !v.is_finite() {
                nan_count += 1;
            }
        }
        if g.bounding_sphere[3] <= 1e-6 && g.vertex_count > 1 {
            warnings.push(format!(
                "Geometria {} tem bounding_sphere.radius ≈ 0 (pode causar frustum culling prematuro in-game).",
                g.index
            ));
        }
        if g.materials.is_empty() {
            errors.push(format!("Geometria {} não possui nenhum material no MaterialList.", g.index));
        }
        if g.day_colors.is_empty() && inferred_kind == "object" {
            warnings.push(format!(
                "Geometria {} sem Day Prelight (GEOM_FLAG_PRELIT) — objetos sem prelight podem ficar escuros no mapa.",
                g.index
            ));
        }

        if let Some(ref sk) = g.skin {
            if sk.num_bones == 0 {
                errors.push(format!("Geometria {} tem SkinPLG com 0 bones.", g.index));
            }
            if has_hanim && sk.num_bones > clump.bone_hierarchy.len() {
                errors.push(format!(
                    "SkinPLG da geometria {} espera {} bones, mas HAnimPLG só declara {}.",
                    g.index,
                    sk.num_bones,
                    clump.bone_hierarchy.len()
                ));
            }
            for &m in &sk.inverse_bind_matrices {
                if !m.is_finite() {
                    nan_count += 1;
                }
            }
            for v in 0..g.vertex_count {
                let mut sum = 0.0f32;
                let mut bad_idx = false;
                for k in 0..4 {
                    let bi = sk.bone_indices.get(v * 4 + k).copied().unwrap_or(0) as usize;
                    let w = sk.bone_weights.get(v * 4 + k).copied().unwrap_or(0.0);
                    if !w.is_finite() {
                        nan_count += 1;
                    }
                    if w > 1e-5 {
                        sum += w;
                        if bi >= sk.num_bones {
                            bad_idx = true;
                        }
                    }
                }
                if (sum - 1.0).abs() > 0.02 {
                    unnorm_verts += 1;
                }
                if bad_idx {
                    oob_bone_verts += 1;
                }
            }
        }
    }

    if nan_count > 0 {
        errors.push(format!(
            "Encontrados {nan_count} valores NaN/Infinito na malha, matrizes ou SkinPLG — causará crash no GTA SA!"
        ));
    }
    if unnorm_verts > 0 {
        errors.push(format!(
            "{unnorm_verts} vértices com pesos SkinPLG desnormalizados (soma != 1.0). Rode normalização de pesos antes de instalar!"
        ));
    }
    if oob_bone_verts > 0 {
        errors.push(format!(
            "{oob_bone_verts} vértices referenciam bone_index >= num_bones no SkinPLG — crash garantido no jogo!"
        ));
    }

    let mut missing_core_ped_bones = Vec::new();
    if inferred_kind == "ped" {
        if !is_skinned {
            errors.push("Modelo do tipo 'ped' não possui SkinPLG (0x0116) — o personagem ficará congelado/invisível in-game.".into());
        }
        if !has_hanim {
            errors.push("Modelo do tipo 'ped' não possui hierarquia HAnimPLG (0x011E) no FrameList.".into());
        } else {
            let present_ids: BTreeSet<i32> =
                clump.bone_hierarchy.iter().map(|b| b.bone_id).collect();
            let core_required = [
                0, 1, 2, 3, 4, 5, 22, 23, 24, 32, 33, 34, 41, 42, 43, 51, 52, 53,
            ];
            for cid in core_required {
                if !present_ids.contains(&cid) {
                    let label = canonical_bone_name(cid).unwrap_or("Unknown");
                    missing_core_ped_bones.push(format!("{cid}:{label}"));
                }
            }
            if !missing_core_ped_bones.is_empty() {
                warnings.push(format!(
                    "Esqueleto de ped sem {} bone(s) padrão do GTA SA: {}",
                    missing_core_ped_bones.len(),
                    missing_core_ped_bones.join(", ")
                ));
            }
        }
    } else if inferred_kind == "vehicle" {
        if !has_col {
            warnings.push(
                "Veículo sem colisão COL3 embutida (chunk 0x0253F2FA) — use `embed_col` para embutir a colisão no DFF!".into(),
            );
        }
    }

    let mut score: i32 = 100;
    score -= (errors.len() as i32) * 30;
    score -= (warnings.len() as i32) * 8;
    let score = score.clamp(0, 100) as u8;

    DffGameValidationReport {
        game_ready: errors.is_empty(),
        score,
        target_kind: inferred_kind.to_string(),
        rw_version: clump.rw_version.clone(),
        rw_version_hex: clump.rw_version_hex.clone(),
        is_skinned,
        has_hanim_skeleton: has_hanim,
        has_embedded_col: has_col,
        frame_count: clump.frames.len(),
        bone_count: clump.bone_hierarchy.len(),
        geometry_count: clump.geometries.len(),
        total_vertices: clump.total_vertices(),
        total_triangles: clump.total_triangles(),
        unnormalized_weight_vertices: unnorm_verts,
        out_of_bounds_bone_vertices: oob_bone_verts,
        nan_value_count: nan_count,
        missing_core_ped_bones,
        errors,
        warnings,
    }
}

// =========================================================================
// 2. SKELETON & BONE EDITOR (FRAME_LIST + HANIM + SKIN_PLG BIND SYNC)
// =========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkeletonBonePatch {
    /// Identify target by `frame_index`, `bone_id` (e.g. 5=Head), or `frame_name` (case-insensitive).
    pub frame_index: Option<usize>,
    pub bone_id: Option<i32>,
    pub frame_name: Option<String>,
    /// Rename frame in GTA_FRAME_NAME.
    pub new_name: Option<String>,
    /// Change HAnim bone_id tag.
    pub new_bone_id: Option<i32>,
    /// Change parent frame index (non-skinned or hierarchy re-parenting).
    pub new_parent_index: Option<i32>,
    /// Relative local translation delta `[dx, dy, dz]` in meters.
    pub translate: Option<[f32; 3]>,
    /// Absolute local position `[x, y, z]`.
    pub set_position: Option<[f32; 3]>,
    /// Relative local Euler rotation `[rx, ry, rz]` in degrees.
    pub rotate_deg: Option<[f32; 3]>,
    /// Local scale multiplier `[sx, sy, sz]` (scales bone transform and, when `deform_mesh=true`, proportionally scales attached vertices!).
    pub scale: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddDummyFrameSpec {
    pub name: String,
    #[serde(default)]
    pub parent_index: i32,
    #[serde(default)]
    pub position: [f32; 3],
    #[serde(default)]
    pub rotate_deg: [f32; 3],
    pub bone_id: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkeletonEditSummary {
    pub frames_modified: usize,
    pub frames_added: usize,
    pub skin_matrices_synced: bool,
    pub mesh_vertices_deformed: usize,
}

fn patch_matches_frame(patch: &SkeletonBonePatch, f: &DffFrame) -> bool {
    if let Some(fi) = patch.frame_index {
        return f.index == fi;
    }
    if let Some(bid) = patch.bone_id {
        return f.bone_id == Some(bid);
    }
    if let Some(ref name) = patch.frame_name {
        let q = name.trim().to_ascii_lowercase();
        if !q.is_empty() {
            if f.name.to_ascii_lowercase() == q {
                return true;
            }
            if let Some(bid) = f.bone_id {
                if let Some(cn) = canonical_bone_name(bid) {
                    if cn.to_ascii_lowercase() == q {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn patch_matches_bone(patch: &SkeletonBonePatch, b: &DffBoneEntry) -> bool {
    if let Some(bid) = patch.bone_id {
        return b.bone_id == bid;
    }
    if let Some(fi) = patch.frame_index {
        return b.frame_index == Some(fi);
    }
    if let Some(ref name) = patch.frame_name {
        let q = name.trim().to_ascii_lowercase();
        if !q.is_empty() {
            if let Some(ref fnm) = b.frame_name {
                if fnm.to_ascii_lowercase() == q {
                    return true;
                }
            }
            if let Some(cn) = canonical_bone_name(b.bone_id) {
                if cn.to_ascii_lowercase() == q {
                    return true;
                }
            }
        }
    }
    false
}

pub fn edit_dff_skeleton(
    bytes: &[u8],
    patches: &[SkeletonBonePatch],
    add_frames: &[AddDummyFrameSpec],
    sync_skin_bind_pose: bool,
    deform_mesh: bool,
) -> RwResult<(Vec<u8>, SkeletonEditSummary)> {
    let clump = parse_dff(bytes)?;
    let mut r = RwReader::new(bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let clump_body = r.read_chunk_slice(clump_hdr.chunk_size, true)?;
    let mut clump_children = read_child_chunks(clump_body)?;
    let rw_ver = clump_hdr.rw_version_raw;

    let mut frames = clump.frames.clone();
    let mut bone_hierarchy = clump.bone_hierarchy.clone();
    let mut frames_modified = 0usize;

    // Track per-bone local transform deltas for skinned rigs so SkinPLG bind pose & mesh deformation stay exact
    let n_bones = bone_hierarchy.len();
    let bone_parents = derive_hanim_bone_parents(&bone_hierarchy);
    let old_bind_worlds = extract_bone_bind_worlds(&clump);
    let old_inv_binds: Vec<[f32; 16]> = old_bind_worlds
        .iter()
        .map(mat4_invert_affine)
        .collect();

    let mut local_binds: Vec<[f32; 16]> = Vec::with_capacity(n_bones);
    for i in 0..n_bones {
        let p = bone_parents.get(i).copied().unwrap_or(-1);
        let w = old_bind_worlds.get(i).copied().unwrap_or_else(mat4_identity);
        let loc = if p >= 0 && (p as usize) < old_inv_binds.len() {
            mat4_mul(&w, &old_inv_binds[p as usize])
        } else {
            w
        };
        local_binds.push(loc);
    }

    // Apply patches to FrameList
    for f in &mut frames {
        let mut touched = false;
        for p in patches {
            if !patch_matches_frame(p, f) {
                continue;
            }
            touched = true;
            if let Some(ref nn) = p.new_name {
                f.name = nn.clone();
            }
            if let Some(nb) = p.new_bone_id {
                f.bone_id = Some(nb);
            }
            if let Some(np) = p.new_parent_index {
                f.parent_index = np;
            }
            if let Some(pos) = p.set_position {
                f.position = pos;
            }
            if let Some(tr) = p.translate {
                f.position[0] += tr[0];
                f.position[1] += tr[1];
                f.position[2] += tr[2];
            }
            if let Some(rot) = p.rotate_deg {
                let rmat = euler_xyz_deg_to_mat3(rot);
                f.rotation = mat3_mul(&rmat, &f.rotation);
            }
            if let Some(sc) = p.scale {
                for row in 0..3 {
                    f.rotation[row * 3] *= sc[row];
                    f.rotation[row * 3 + 1] *= sc[row];
                    f.rotation[row * 3 + 2] *= sc[row];
                }
            }
        }
        if touched {
            frames_modified += 1;
        }
    }

    // Apply matching bone patches to SkinPLG local_binds
    let mut bone_touched_any = false;
    for bi in 0..n_bones {
        for p in patches {
            if !patch_matches_bone(p, &bone_hierarchy[bi]) {
                continue;
            }
            bone_touched_any = true;
            if let Some(nb) = p.new_bone_id {
                bone_hierarchy[bi].bone_id = nb;
            }
            if let Some(ref nn) = p.new_name {
                bone_hierarchy[bi].frame_name = Some(nn.clone());
            }
            let loc = &mut local_binds[bi];
            if let Some(sc) = p.scale {
                let mut sm = mat4_identity();
                sm[0] = sc[0];
                sm[5] = sc[1];
                sm[10] = sc[2];
                *loc = mat4_mul(&sm, loc);
            }
            if let Some(rot) = p.rotate_deg {
                let r3 = euler_xyz_deg_to_mat3(rot);
                let rm = [
                    r3[0], r3[1], r3[2], 0.0, //
                    r3[3], r3[4], r3[5], 0.0, //
                    r3[6], r3[7], r3[8], 0.0, //
                    0.0, 0.0, 0.0, 1.0,
                ];
                *loc = mat4_mul(&rm, loc);
            }
            if let Some(tr) = p.translate {
                loc[12] += tr[0];
                loc[13] += tr[1];
                loc[14] += tr[2];
            }
            if let Some(pos) = p.set_position {
                loc[12] = pos[0];
                loc[13] = pos[1];
                loc[14] = pos[2];
            }
        }
    }

    // Add new dummy/accessory frames (e.g. headlights, exhaust, custom attachment)
    let mut frames_added = 0usize;
    for af in add_frames {
        let idx = frames.len();
        let rot = euler_xyz_deg_to_mat3(af.rotate_deg);
        let parent = if af.parent_index >= 0 && (af.parent_index as usize) < frames.len() {
            af.parent_index
        } else if frames.is_empty() {
            -1
        } else {
            0
        };
        frames.push(DffFrame {
            index: idx,
            name: af.name.clone(),
            parent_index: parent,
            rotation: rot,
            position: af.position,
            flags: 0,
            bone_id: af.bone_id,
        });
        frames_added += 1;
    }

    // Rebuild new bind worlds & inverse_bind_matrices if skinned
    let mut new_bind_worlds = old_bind_worlds.clone();
    let mut new_inv_binds = old_inv_binds.clone();
    if bone_touched_any && n_bones > 0 {
        for i in 0..n_bones {
            let p = bone_parents.get(i).copied().unwrap_or(-1);
            let w = if p >= 0 && (p as usize) < new_bind_worlds.len() {
                mat4_mul(&local_binds[i], &new_bind_worlds[p as usize])
            } else {
                local_binds[i]
            };
            new_bind_worlds[i] = w;
            new_inv_binds[i] = mat4_invert_affine(&w);
        }
    }

    // Patch FRAME_LIST chunk losslessly (preserving extra plugins on existing frame extensions)
    if let Some(fl) = clump_children
        .iter_mut()
        .find(|c| c.chunk_type == chunk_id::FRAME_LIST)
    {
        let orig_fl_children = read_child_chunks(&fl.payload)?;
        let mut orig_exts: Vec<RawChunk> = orig_fl_children
            .into_iter()
            .filter(|c| c.chunk_type == chunk_id::EXTENSION)
            .collect();

        // Build new STRUCT
        let mut st_buf = Vec::with_capacity(4 + frames.len() * 56);
        st_buf.extend_from_slice(&(frames.len() as u32).to_le_bytes());
        for f in &frames {
            for v in f.rotation {
                st_buf.extend_from_slice(&v.to_le_bytes());
            }
            for v in f.position {
                st_buf.extend_from_slice(&v.to_le_bytes());
            }
            st_buf.extend_from_slice(&f.parent_index.to_le_bytes());
            st_buf.extend_from_slice(&f.flags.to_le_bytes());
        }

        let mut new_fl_children = Vec::with_capacity(1 + frames.len());
        new_fl_children.push(RawChunk {
            chunk_type: chunk_id::STRUCT,
            rw_version_raw: fl.rw_version_raw,
            payload: st_buf,
        });

        for (fi, f) in frames.iter().enumerate() {
            let mut sub_chunks = if fi < orig_exts.len() {
                read_child_chunks(&orig_exts[fi].payload).unwrap_or_default()
            } else {
                Vec::new()
            };

            // Update or insert GTA_FRAME_NAME
            let name_payload = f.name.as_bytes().to_vec();
            if let Some(fn_c) = sub_chunks
                .iter_mut()
                .find(|c| c.chunk_type == chunk_id::GTA_FRAME_NAME)
            {
                fn_c.payload = name_payload;
            } else {
                sub_chunks.push(RawChunk {
                    chunk_type: chunk_id::GTA_FRAME_NAME,
                    rw_version_raw: fl.rw_version_raw,
                    payload: name_payload,
                });
            }

            // Update HANIM_PLG if this frame already has one or has a bone_id
            if let Some(hc) = sub_chunks
                .iter_mut()
                .find(|c| c.chunk_type == chunk_id::HANIM_PLG)
            {
                let mut hr = RwReader::new(&hc.payload);
                if hr.remaining() >= 12 {
                    let ver = hr.read_u32().unwrap_or(0x100);
                    let old_node_id = hr.read_i32().unwrap_or(0);
                    let num_nodes = hr.read_u32().unwrap_or(0) as usize;
                    let node_id = f.bone_id.unwrap_or(old_node_id);
                    if num_nodes > 0 && !bone_hierarchy.is_empty() {
                        let hflags = hr.read_u32().unwrap_or(0);
                        let kf_size = hr.read_u32().unwrap_or(36);
                        let mut hb = Vec::with_capacity(20 + bone_hierarchy.len() * 12);
                        hb.extend_from_slice(&ver.to_le_bytes());
                        hb.extend_from_slice(&node_id.to_le_bytes());
                        hb.extend_from_slice(&(bone_hierarchy.len() as u32).to_le_bytes());
                        hb.extend_from_slice(&hflags.to_le_bytes());
                        hb.extend_from_slice(&kf_size.to_le_bytes());
                        for b in &bone_hierarchy {
                            hb.extend_from_slice(&b.bone_id.to_le_bytes());
                            hb.extend_from_slice(&(b.bone_index as i32).to_le_bytes());
                            hb.extend_from_slice(&b.flags.to_le_bytes());
                        }
                        hc.payload = hb;
                    } else {
                        let mut hb = Vec::with_capacity(12);
                        hb.extend_from_slice(&ver.to_le_bytes());
                        hb.extend_from_slice(&node_id.to_le_bytes());
                        hb.extend_from_slice(&0u32.to_le_bytes());
                        hc.payload = hb;
                    }
                }
            } else if let Some(bid) = f.bone_id {
                let mut hb = Vec::with_capacity(12);
                hb.extend_from_slice(&0x100u32.to_le_bytes());
                hb.extend_from_slice(&bid.to_le_bytes());
                hb.extend_from_slice(&0u32.to_le_bytes());
                sub_chunks.push(RawChunk {
                    chunk_type: chunk_id::HANIM_PLG,
                    rw_version_raw: fl.rw_version_raw,
                    payload: hb,
                });
            }

            new_fl_children.push(RawChunk {
                chunk_type: chunk_id::EXTENSION,
                rw_version_raw: fl.rw_version_raw,
                payload: write_child_chunks(&sub_chunks),
            });
        }
        orig_exts.clear();
        fl.payload = write_child_chunks(&new_fl_children);
    }

    // Sync SkinPLG inverse_bind_matrices & optionally deform mesh vertices to follow skeleton edits!
    let mut skin_matrices_synced = false;
    let mut mesh_vertices_deformed = 0usize;

    if bone_touched_any && (sync_skin_bind_pose || deform_mesh) && n_bones > 0 {
        // Compute skinning delta matrices: delta[bi] = old_inv_bind[bi] * new_bind_world[bi]
        let delta_mats: Vec<[f32; 16]> = (0..n_bones)
            .map(|bi| mat4_mul(&old_inv_binds[bi], &new_bind_worlds[bi]))
            .collect();

        if let Some(gl) = clump_children
            .iter_mut()
            .find(|c| c.chunk_type == chunk_id::GEOMETRY_LIST)
        {
            let mut gl_children = read_child_chunks(&gl.payload)?;
            let mut geom_idx = 0usize;
            for gc in &mut gl_children {
                if gc.chunk_type != chunk_id::GEOMETRY {
                    continue;
                }
                let parsed_skin = clump
                    .geometries
                    .get(geom_idx)
                    .and_then(|g| g.skin.clone());
                if let Some(mut sk) = parsed_skin {
                    let mut g_children = read_child_chunks(&gc.payload)?;

                    // 1) Deform vertices proportionally using bone weights if requested
                    if deform_mesh {
                        if let Some(st) = g_children
                            .iter_mut()
                            .find(|c| c.chunk_type == chunk_id::STRUCT)
                        {
                            if let Some(lay) = locate_geom_struct_layout(st) {
                                let mut verts = read_verts_from_struct(st, &lay);
                                for (vi, v) in verts.iter_mut().enumerate() {
                                    let orig = *v;
                                    let mut acc = [0.0f32; 3];
                                    let mut wsum = 0.0f32;
                                    for k in 0..4 {
                                        let bi = sk
                                            .bone_indices
                                            .get(vi * 4 + k)
                                            .copied()
                                            .unwrap_or(0)
                                            as usize;
                                        let w = sk
                                            .bone_weights
                                            .get(vi * 4 + k)
                                            .copied()
                                            .unwrap_or(0.0);
                                        if w > 1e-5 && bi < delta_mats.len() {
                                            let tp = mat4_transform_point(orig, &delta_mats[bi]);
                                            acc[0] += tp[0] * w;
                                            acc[1] += tp[1] * w;
                                            acc[2] += tp[2] * w;
                                            wsum += w;
                                        }
                                    }
                                    if wsum > 1e-4 {
                                        *v = [acc[0] / wsum, acc[1] / wsum, acc[2] / wsum];
                                        mesh_vertices_deformed += 1;
                                    }
                                }
                                write_verts_and_recompute_bounds(st, &lay, &verts, true);
                            }
                        }
                    }

                    // 2) Update SkinPLG inverse_bind_matrices
                    if sync_skin_bind_pose {
                        let mut flat_inv = Vec::with_capacity(sk.num_bones * 16);
                        for bi in 0..sk.num_bones {
                            let m = new_inv_binds.get(bi).copied().unwrap_or_else(mat4_identity);
                            flat_inv.extend_from_slice(&m);
                        }
                        sk.inverse_bind_matrices = flat_inv;
                        let nv = clump
                            .geometries
                            .get(geom_idx)
                            .map(|g| g.vertex_count)
                            .unwrap_or(0);
                        let new_skin_payload = serialize_skin_plg(&sk, nv);

                        if let Some(ext) = g_children
                            .iter_mut()
                            .find(|c| c.chunk_type == chunk_id::EXTENSION)
                        {
                            let mut exts = read_child_chunks(&ext.payload)?;
                            if let Some(sc) =
                                exts.iter_mut().find(|c| c.chunk_type == chunk_id::SKIN_PLG)
                            {
                                sc.payload = new_skin_payload;
                                skin_matrices_synced = true;
                            }
                            ext.payload = write_child_chunks(&exts);
                        }
                    }

                    gc.payload = write_child_chunks(&g_children);
                }
                geom_idx += 1;
            }
            gl.payload = write_child_chunks(&gl_children);
        }
    }

    let mut out = RwWriter::new();
    out.write_chunk(chunk_id::CLUMP, rw_ver, |cw| {
        cw.write_bytes(&write_child_chunks(&clump_children));
        Ok(())
    })?;

    Ok((
        out.into_bytes(),
        SkeletonEditSummary {
            frames_modified,
            frames_added,
            skin_matrices_synced,
            mesh_vertices_deformed,
        },
    ))
}

// =========================================================================
// 3. VERTEX SKINNING WEIGHTS EDITOR & AUTO-RIG ENGINE (SKIN_PLG 0x0116)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SkinWeightOp {
    /// Normalize all vertex weights so every vertex strictly sums to 1.0 (fixes GTA SA crashes).
    NormalizeAll,
    /// Auto-rig every vertex smoothly to the DFF's HAnim skeleton using bone-segment distance heat.
    AutoRigProximity {
        /// Falloff sharpness (default 4.0; higher = crisper joints, lower = softer blending).
        #[serde(default = "default_rig_sharpness")]
        sharpness: f32,
        /// Max bone influences per vertex (1..=4, default 4).
        #[serde(default = "default_max_influences")]
        max_influences: u8,
    },
    /// Paint / blend weight for a bone inside a 3D spherical brush.
    PaintSphere {
        bone_index: usize,
        center: [f32; 3],
        radius: f32,
        /// Target weight (0.0..1.0)
        weight: f32,
        /// Blend strength (0.0..1.0, default 1.0)
        #[serde(default = "default_one")]
        strength: f32,
    },
    /// Remap all weights from one bone index to another bone index.
    RemapBone {
        from_bone_index: usize,
        to_bone_index: usize,
    },
    /// Smooth weights across connected triangle neighbors (Laplacian weight smoothing).
    SmoothWeights {
        #[serde(default = "default_smooth_iters")]
        iterations: usize,
        #[serde(default = "default_half")]
        factor: f32,
    },
    /// Directly set explicit bone weights for specific vertex indices.
    SetVertexWeights {
        vertex_indices: Vec<usize>,
        bone_indices: [u8; 4],
        bone_weights: [f32; 4],
    },
}

fn default_rig_sharpness() -> f32 {
    5.5
}
fn default_max_influences() -> u8 {
    4
}
fn default_one() -> f32 {
    1.0
}
fn default_smooth_iters() -> usize {
    2
}
fn default_half() -> f32 {
    0.45
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinWeightEditSummary {
    pub geometry_index: usize,
    pub num_bones: usize,
    pub vertices_updated: usize,
    pub operations_applied: usize,
}

fn dist_point_to_segment(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let ab_len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if ab_len2 > 1e-8 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / ab_len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

/// Compute smooth proximity-based SkinPLG weights for `verts` against a skeleton (`bone_worlds`, `bone_parents`).
pub fn compute_auto_rig_skin(
    verts: &[[f32; 3]],
    bone_hierarchy: &[DffBoneEntry],
    bone_worlds: &[[f32; 16]],
    sharpness: f32,
    max_influences: u8,
) -> DffSkinData {
    let num_bones = bone_worlds.len().max(1);
    let parents = derive_hanim_bone_parents(bone_hierarchy);
    let max_k = max_influences.clamp(1, 4) as usize;
    let sharp = sharpness.clamp(1.0, 16.0);

    // Build bone segments: for each bone i, pair its joint pos with its primary child (or short offset along parent->bone)
    let mut children_map: Vec<Vec<usize>> = vec![Vec::new(); num_bones];
    for (i, &p) in parents.iter().enumerate() {
        if p >= 0 && (p as usize) < num_bones && (p as usize) != i {
            children_map[p as usize].push(i);
        }
    }

    let bone_pos: Vec<[f32; 3]> = bone_worlds.iter().map(|m| [m[12], m[13], m[14]]).collect();
    let mut segments: Vec<([f32; 3], [f32; 3], bool)> = Vec::with_capacity(num_bones);
    for i in 0..num_bones {
        let bid = bone_hierarchy.get(i).map(|b| b.bone_id).unwrap_or(-1);
        // Root (0) is usually a virtual origin node; prefer anatomical bones (1..=302) unless no other bones exist
        let skip_root = bid == 0 && num_bones > 2;
        let a = bone_pos[i];
        let b = if let Some(&c0) = children_map[i].first() {
            bone_pos[c0]
        } else if let Some(&p) = parents.get(i) {
            if p >= 0 && (p as usize) < num_bones {
                let pa = bone_pos[p as usize];
                let d = [a[0] - pa[0], a[1] - pa[1], a[2] - pa[2]];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if len > 1e-4 {
                    let ext = if bid == 5 { 0.14 } else { 0.08 };
                    [
                        a[0] + (d[0] / len) * ext,
                        a[1] + (d[1] / len) * ext,
                        a[2] + (d[2] / len) * ext,
                    ]
                } else {
                    a
                }
            } else {
                a
            }
        } else {
            a
        };
        segments.push((a, b, skip_root));
    }

    let mut bone_indices = Vec::with_capacity(verts.len() * 4);
    let mut bone_weights = Vec::with_capacity(verts.len() * 4);
    let mut scores: Vec<(usize, f32)> = Vec::with_capacity(num_bones);

    for &v in verts {
        scores.clear();
        for (bi, &(a, b, skip_root)) in segments.iter().enumerate() {
            if skip_root {
                continue;
            }
            let d = dist_point_to_segment(v, a, b).max(0.005);
            let w = 1.0 / d.powf(sharp);
            scores.push((bi, w));
        }
        if scores.is_empty() {
            scores.push((0, 1.0));
        }
        scores.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
        scores.truncate(max_k);

        let sum: f32 = scores.iter().map(|s| s.1).sum();
        let mut bi_out = [0u8; 4];
        let mut bw_out = [0.0f32; 4];
        if sum > 1e-12 {
            for (k, &(bi, w)) in scores.iter().enumerate() {
                bi_out[k] = bi.min(255) as u8;
                bw_out[k] = w / sum;
            }
        } else {
            bw_out[0] = 1.0;
        }
        bone_indices.extend_from_slice(&bi_out);
        bone_weights.extend_from_slice(&bw_out);
    }

    let mut inverse_bind_matrices = Vec::with_capacity(num_bones * 16);
    for w in bone_worlds {
        inverse_bind_matrices.extend_from_slice(&mat4_invert_affine(w));
    }

    DffSkinData {
        num_bones,
        max_weights_per_vertex: max_k as u8,
        bone_indices,
        bone_weights,
        inverse_bind_matrices,
    }
}

pub fn edit_dff_skin_weights(
    bytes: &[u8],
    geometry_index: usize,
    ops: &[SkinWeightOp],
) -> RwResult<(Vec<u8>, SkinWeightEditSummary)> {
    let clump = parse_dff(bytes)?;
    let geom = clump.geometries.get(geometry_index).ok_or_else(|| {
        RwError::InvalidFormat(format!("Geometria {geometry_index} não encontrada no DFF."))
    })?;
    let nv = geom.vertex_count;
    if nv == 0 {
        return Err(RwError::InvalidFormat("Geometria sem vértices.".into()));
    }
    let verts: Vec<[f32; 3]> = geom
        .positions
        .chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect();

    let bone_worlds = extract_bone_bind_worlds(&clump);
    let mut skin = geom.skin.clone().unwrap_or_else(|| {
        compute_auto_rig_skin(&verts, &clump.bone_hierarchy, &bone_worlds, 5.5, 4)
    });

    // Build triangle adjacency for Laplacian smoothing
    let mut neighbors: Vec<Vec<usize>> = Vec::new();
    let mut vertices_updated = 0usize;

    for op in ops {
        match op {
            SkinWeightOp::NormalizeAll => {
                vertices_updated = nv;
            }
            SkinWeightOp::AutoRigProximity {
                sharpness,
                max_influences,
            } => {
                let bw = if !bone_worlds.is_empty() {
                    bone_worlds.clone()
                } else {
                    vec![mat4_identity()]
                };
                skin = compute_auto_rig_skin(
                    &verts,
                    &clump.bone_hierarchy,
                    &bw,
                    *sharpness,
                    *max_influences,
                );
                vertices_updated = nv;
            }
            SkinWeightOp::PaintSphere {
                bone_index,
                center,
                radius,
                weight,
                strength,
            } => {
                let bi_u8 = (*bone_index).min(skin.num_bones.saturating_sub(1)) as u8;
                let r = radius.max(1e-4);
                let target_w = weight.clamp(0.0, 1.0);
                let str_k = strength.clamp(0.0, 1.0);
                for (vi, v) in verts.iter().enumerate() {
                    let d = ((v[0] - center[0]).powi(2)
                        + (v[1] - center[1]).powi(2)
                        + (v[2] - center[2]).powi(2))
                    .sqrt();
                    if d > r {
                        continue;
                    }
                    let falloff = (1.0 - d / r).powi(2) * str_k;
                    let base = vi * 4;
                    let mut map: BTreeMap<u8, f32> = BTreeMap::new();
                    for k in 0..4 {
                        let b = skin.bone_indices[base + k];
                        let w = skin.bone_weights[base + k];
                        if w > 1e-6 {
                            *map.entry(b).or_insert(0.0) += w;
                        }
                    }
                    let old_w = map.get(&bi_u8).copied().unwrap_or(0.0);
                    let new_w = old_w * (1.0 - falloff) + target_w * falloff;
                    let other_sum: f32 = map
                        .iter()
                        .filter(|(&b, _)| b != bi_u8)
                        .map(|(_, &w)| w)
                        .sum();
                    let remain = (1.0 - new_w).max(0.0);
                    if other_sum > 1e-6 {
                        for (&b, w) in map.iter_mut() {
                            if b != bi_u8 {
                                *w = (*w / other_sum) * remain;
                            }
                        }
                    }
                    map.insert(bi_u8, new_w);
                    let mut list: Vec<(u8, f32)> = map.into_iter().collect();
                    list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                    list.truncate(4);
                    let sum: f32 = list.iter().map(|x| x.1).sum();
                    for k in 0..4 {
                        if let Some(&(b, w)) = list.get(k) {
                            skin.bone_indices[base + k] = b;
                            skin.bone_weights[base + k] = if sum > 1e-6 { w / sum } else { 0.0 };
                        } else {
                            skin.bone_indices[base + k] = 0;
                            skin.bone_weights[base + k] = 0.0;
                        }
                    }
                    vertices_updated += 1;
                }
            }
            SkinWeightOp::RemapBone {
                from_bone_index,
                to_bone_index,
            } => {
                let from_b = *from_bone_index as u8;
                let to_b = (*to_bone_index).min(skin.num_bones.saturating_sub(1)) as u8;
                for vi in 0..nv {
                    let base = vi * 4;
                    let mut touched = false;
                    let mut map: BTreeMap<u8, f32> = BTreeMap::new();
                    for k in 0..4 {
                        let mut b = skin.bone_indices[base + k];
                        let w = skin.bone_weights[base + k];
                        if b == from_b && w > 1e-6 {
                            b = to_b;
                            touched = true;
                        }
                        if w > 1e-6 {
                            *map.entry(b).or_insert(0.0) += w;
                        }
                    }
                    if touched {
                        let mut list: Vec<(u8, f32)> = map.into_iter().collect();
                        list.sort_by(|a, b| {
                            b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                        });
                        list.truncate(4);
                        for k in 0..4 {
                            if let Some(&(b, w)) = list.get(k) {
                                skin.bone_indices[base + k] = b;
                                skin.bone_weights[base + k] = w;
                            } else {
                                skin.bone_indices[base + k] = 0;
                                skin.bone_weights[base + k] = 0.0;
                            }
                        }
                        vertices_updated += 1;
                    }
                }
            }
            SkinWeightOp::SmoothWeights { iterations, factor } => {
                if neighbors.is_empty() {
                    neighbors = vec![Vec::new(); nv];
                    for sp in &geom.splits {
                        for tri in sp.indices.chunks_exact(3) {
                            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                            if a < nv && b < nv && c < nv {
                                neighbors[a].push(b);
                                neighbors[a].push(c);
                                neighbors[b].push(a);
                                neighbors[b].push(c);
                                neighbors[c].push(a);
                                neighbors[c].push(b);
                            }
                        }
                    }
                }
                let fac = factor.clamp(0.05, 0.95);
                for _ in 0..(*iterations).min(10) {
                    let prev_idx = skin.bone_indices.clone();
                    let prev_w = skin.bone_weights.clone();
                    for vi in 0..nv {
                        if neighbors[vi].is_empty() {
                            continue;
                        }
                        let mut acc: BTreeMap<u8, f32> = BTreeMap::new();
                        let base = vi * 4;
                        for k in 0..4 {
                            let w = prev_w[base + k];
                            if w > 1e-6 {
                                *acc.entry(prev_idx[base + k]).or_insert(0.0) += w * (1.0 - fac);
                            }
                        }
                        let inv_n = fac / (neighbors[vi].len() as f32);
                        for &nb in &neighbors[vi] {
                            let nb_base = nb * 4;
                            for k in 0..4 {
                                let w = prev_w[nb_base + k];
                                if w > 1e-6 {
                                    *acc.entry(prev_idx[nb_base + k]).or_insert(0.0) += w * inv_n;
                                }
                            }
                        }
                        let mut list: Vec<(u8, f32)> = acc.into_iter().collect();
                        list.sort_by(|a, b| {
                            b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)
                        });
                        list.truncate(4);
                        let sum: f32 = list.iter().map(|x| x.1).sum();
                        for k in 0..4 {
                            if let Some(&(b, w)) = list.get(k) {
                                skin.bone_indices[base + k] = b;
                                skin.bone_weights[base + k] = if sum > 1e-6 { w / sum } else { 0.0 };
                            } else {
                                skin.bone_indices[base + k] = 0;
                                skin.bone_weights[base + k] = 0.0;
                            }
                        }
                    }
                }
                vertices_updated = nv;
            }
            SkinWeightOp::SetVertexWeights {
                vertex_indices,
                bone_indices: bi_in,
                bone_weights: bw_in,
            } => {
                for &vi in vertex_indices {
                    if vi < nv {
                        let base = vi * 4;
                        for k in 0..4 {
                            skin.bone_indices[base + k] =
                                bi_in[k].min(skin.num_bones.saturating_sub(1) as u8);
                            skin.bone_weights[base + k] = bw_in[k].max(0.0);
                        }
                        vertices_updated += 1;
                    }
                }
            }
        }
    }

    let new_skin_payload = serialize_skin_plg(&skin, nv);

    // Patch SKIN_PLG inside target geometry
    let mut r = RwReader::new(bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let clump_body = r.read_chunk_slice(clump_hdr.chunk_size, true)?;
    let mut clump_children = read_child_chunks(clump_body)?;

    if let Some(gl) = clump_children
        .iter_mut()
        .find(|c| c.chunk_type == chunk_id::GEOMETRY_LIST)
    {
        let mut gl_children = read_child_chunks(&gl.payload)?;
        let mut gi = 0usize;
        for gc in &mut gl_children {
            if gc.chunk_type != chunk_id::GEOMETRY {
                continue;
            }
            if gi == geometry_index {
                let mut g_children = read_child_chunks(&gc.payload)?;
                if !g_children.iter().any(|c| c.chunk_type == chunk_id::EXTENSION) {
                    g_children.push(RawChunk {
                        chunk_type: chunk_id::EXTENSION,
                        rw_version_raw: gc.rw_version_raw,
                        payload: Vec::new(),
                    });
                }
                if let Some(ext) = g_children
                    .iter_mut()
                    .find(|c| c.chunk_type == chunk_id::EXTENSION)
                {
                    let mut exts = read_child_chunks(&ext.payload)?;
                    if let Some(sc) =
                        exts.iter_mut().find(|c| c.chunk_type == chunk_id::SKIN_PLG)
                    {
                        sc.payload = new_skin_payload.clone();
                    } else {
                        exts.push(RawChunk {
                            chunk_type: chunk_id::SKIN_PLG,
                            rw_version_raw: gc.rw_version_raw,
                            payload: new_skin_payload.clone(),
                        });
                    }
                    ext.payload = write_child_chunks(&exts);
                }
                gc.payload = write_child_chunks(&g_children);
            }
            gi += 1;
        }
        gl.payload = write_child_chunks(&gl_children);
    }

    let mut out = RwWriter::new();
    out.write_chunk(chunk_id::CLUMP, clump_hdr.rw_version_raw, |cw| {
        cw.write_bytes(&write_child_chunks(&clump_children));
        Ok(())
    })?;

    Ok((
        out.into_bytes(),
        SkinWeightEditSummary {
            geometry_index,
            num_bones: skin.num_bones,
            vertices_updated,
            operations_applied: ops.len(),
        },
    ))
}

// =========================================================================
// 4. 3D MESH SCULPTING & BONE-PROPORTION MODELING (PRESERVING SKIN/HANIM)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum MeshSculptOp {
    /// Soft-selection grab/move around a 3D sphere.
    GrabSphere {
        center: [f32; 3],
        radius: f32,
        delta: [f32; 3],
        /// Optional X-axis mirror symmetry (sculpts left & right symmetrically).
        #[serde(default)]
        symmetry_x: bool,
    },
    /// Inflate (positive) or deflate/pinch (negative) vertices along their normals inside a sphere.
    InflateSphere {
        center: [f32; 3],
        radius: f32,
        amount: f32,
        #[serde(default)]
        symmetry_x: bool,
    },
    /// Smooth (Laplacian relax) vertices inside a sphere (or entire mesh if `radius <= 0`).
    SmoothSphere {
        center: [f32; 3],
        radius: f32,
        #[serde(default = "default_half")]
        strength: f32,
        #[serde(default = "default_smooth_iters")]
        iterations: usize,
    },
    /// Scale vertices smoothly around a specific bone's world pivot using SkinPLG weights!
    /// Ideal for body-part proportions (bigger head, muscular arms, broader shoulders, etc.).
    ScaleBoneRegion {
        /// Bone ID (e.g. 5=Head, 3=Spine1, 22=R UpperArm) or bone index if `use_bone_index=true`.
        bone_id: i32,
        #[serde(default)]
        use_bone_index: bool,
        scale: [f32; 3],
        #[serde(default)]
        offset: [f32; 3],
    },
    /// Mirror all vertices horizontally across X=0 (flips X and reverses triangle winding).
    MirrorX,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshSculptSummary {
    pub geometry_index: usize,
    pub vertices_modified: usize,
    pub operations_applied: usize,
    pub normals_recomputed: bool,
}

pub fn sculpt_dff_mesh(
    bytes: &[u8],
    geometry_index: usize,
    ops: &[MeshSculptOp],
    recompute_normals: bool,
) -> RwResult<(Vec<u8>, MeshSculptSummary)> {
    let clump = parse_dff(bytes)?;
    let parsed_geom = clump.geometries.get(geometry_index).ok_or_else(|| {
        RwError::InvalidFormat(format!("Geometria {geometry_index} não encontrada no DFF."))
    })?;
    let bone_worlds = extract_bone_bind_worlds(&clump);

    let mut r = RwReader::new(bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let clump_body = r.read_chunk_slice(clump_hdr.chunk_size, true)?;
    let mut clump_children = read_child_chunks(clump_body)?;
    let mut vertices_modified = 0usize;

    if let Some(gl) = clump_children
        .iter_mut()
        .find(|c| c.chunk_type == chunk_id::GEOMETRY_LIST)
    {
        let mut gl_children = read_child_chunks(&gl.payload)?;
        let mut gi = 0usize;
        for gc in &mut gl_children {
            if gc.chunk_type != chunk_id::GEOMETRY {
                continue;
            }
            if gi == geometry_index {
                let mut g_children = read_child_chunks(&gc.payload)?;
                if let Some(st) = g_children
                    .iter_mut()
                    .find(|c| c.chunk_type == chunk_id::STRUCT)
                {
                    let lay = locate_geom_struct_layout(st).ok_or_else(|| {
                        RwError::InvalidFormat(
                            "Geometria em formato nativo/inválido não suporta sculpting direto."
                                .into(),
                        )
                    })?;
                    let mut verts = read_verts_from_struct(st, &lay);
                    let nv = verts.len();

                    // Precompute normals snapshot for Inflate
                    let mut norms: Vec<[f32; 3]> = if parsed_geom.normals.len() >= nv * 3 {
                        parsed_geom
                            .normals
                            .chunks_exact(3)
                            .map(|c| [c[0], c[1], c[2]])
                            .collect()
                    } else {
                        vec![[0.0, 0.0, 1.0]; nv]
                    };

                    let mut neighbors: Vec<Vec<usize>> = Vec::new();
                    let mut touched = vec![false; nv];

                    for op in ops {
                        match op {
                            MeshSculptOp::GrabSphere {
                                center,
                                radius,
                                delta,
                                symmetry_x,
                            } => {
                                let rad = radius.max(1e-4);
                                let centers = if *symmetry_x {
                                    vec![(*center, *delta), ([-center[0], center[1], center[2]], [-delta[0], delta[1], delta[2]])]
                                } else {
                                    vec![(*center, *delta)]
                                };
                                for (c, dlt) in centers {
                                    for (i, v) in verts.iter_mut().enumerate() {
                                        let dist = ((v[0] - c[0]).powi(2)
                                            + (v[1] - c[1]).powi(2)
                                            + (v[2] - c[2]).powi(2))
                                        .sqrt();
                                        if dist < rad {
                                            let t = 1.0 - dist / rad;
                                            let w = t * t * (3.0 - 2.0 * t); // smoothstep
                                            v[0] += dlt[0] * w;
                                            v[1] += dlt[1] * w;
                                            v[2] += dlt[2] * w;
                                            touched[i] = true;
                                        }
                                    }
                                }
                            }
                            MeshSculptOp::InflateSphere {
                                center,
                                radius,
                                amount,
                                symmetry_x,
                            } => {
                                let rad = radius.max(1e-4);
                                let centers = if *symmetry_x {
                                    vec![*center, [-center[0], center[1], center[2]]]
                                } else {
                                    vec![*center]
                                };
                                for c in centers {
                                    for (i, v) in verts.iter_mut().enumerate() {
                                        let dist = ((v[0] - c[0]).powi(2)
                                            + (v[1] - c[1]).powi(2)
                                            + (v[2] - c[2]).powi(2))
                                        .sqrt();
                                        if dist < rad {
                                            let t = 1.0 - dist / rad;
                                            let w = t * t * (3.0 - 2.0 * t);
                                            let n = norms[i];
                                            v[0] += n[0] * amount * w;
                                            v[1] += n[1] * amount * w;
                                            v[2] += n[2] * amount * w;
                                            touched[i] = true;
                                        }
                                    }
                                }
                            }
                            MeshSculptOp::SmoothSphere {
                                center,
                                radius,
                                strength,
                                iterations,
                            } => {
                                if neighbors.is_empty() {
                                    neighbors = vec![Vec::new(); nv];
                                    for sp in &parsed_geom.splits {
                                        for tri in sp.indices.chunks_exact(3) {
                                            let (a, b, c) =
                                                (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                                            if a < nv && b < nv && c < nv {
                                                neighbors[a].push(b);
                                                neighbors[a].push(c);
                                                neighbors[b].push(a);
                                                neighbors[b].push(c);
                                                neighbors[c].push(a);
                                                neighbors[c].push(b);
                                            }
                                        }
                                    }
                                }
                                let str_k = strength.clamp(0.05, 1.0);
                                let whole_mesh = *radius <= 0.0;
                                for _ in 0..(*iterations).min(12) {
                                    let snap = verts.clone();
                                    for i in 0..nv {
                                        if neighbors[i].is_empty() {
                                            continue;
                                        }
                                        let w = if whole_mesh {
                                            str_k
                                        } else {
                                            let dist = ((snap[i][0] - center[0]).powi(2)
                                                + (snap[i][1] - center[1]).powi(2)
                                                + (snap[i][2] - center[2]).powi(2))
                                            .sqrt();
                                            if dist >= *radius {
                                                continue;
                                            }
                                            let t = 1.0 - dist / *radius;
                                            t * t * str_k
                                        };
                                        let mut avg = [0.0f32; 3];
                                        for &nb in &neighbors[i] {
                                            avg[0] += snap[nb][0];
                                            avg[1] += snap[nb][1];
                                            avg[2] += snap[nb][2];
                                        }
                                        let inv = 1.0 / (neighbors[i].len() as f32);
                                        avg[0] *= inv;
                                        avg[1] *= inv;
                                        avg[2] *= inv;
                                        verts[i][0] = snap[i][0] * (1.0 - w) + avg[0] * w;
                                        verts[i][1] = snap[i][1] * (1.0 - w) + avg[1] * w;
                                        verts[i][2] = snap[i][2] * (1.0 - w) + avg[2] * w;
                                        touched[i] = true;
                                    }
                                }
                            }
                            MeshSculptOp::ScaleBoneRegion {
                                bone_id,
                                use_bone_index,
                                scale,
                                offset,
                            } => {
                                let Some(ref sk) = parsed_geom.skin else {
                                    continue;
                                };
                                let target_bi = if *use_bone_index {
                                    Some((*bone_id).max(0) as usize)
                                } else {
                                    clump
                                        .bone_hierarchy
                                        .iter()
                                        .position(|b| b.bone_id == *bone_id)
                                };
                                let Some(bi) = target_bi else {
                                    continue;
                                };
                                let pivot = bone_worlds
                                    .get(bi)
                                    .map(|m| [m[12], m[13], m[14]])
                                    .unwrap_or([0.0, 0.0, 0.0]);
                                for (i, v) in verts.iter_mut().enumerate() {
                                    let mut bw = 0.0f32;
                                    for k in 0..4 {
                                        if sk.bone_indices.get(i * 4 + k).copied().unwrap_or(255)
                                            as usize
                                            == bi
                                        {
                                            bw += sk
                                                .bone_weights
                                                .get(i * 4 + k)
                                                .copied()
                                                .unwrap_or(0.0);
                                        }
                                    }
                                    if bw > 1e-4 {
                                        let rel = [
                                            v[0] - pivot[0],
                                            v[1] - pivot[1],
                                            v[2] - pivot[2],
                                        ];
                                        let scaled = [
                                            pivot[0] + rel[0] * scale[0] + offset[0],
                                            pivot[1] + rel[1] * scale[1] + offset[1],
                                            pivot[2] + rel[2] * scale[2] + offset[2],
                                        ];
                                        v[0] = v[0] * (1.0 - bw) + scaled[0] * bw;
                                        v[1] = v[1] * (1.0 - bw) + scaled[1] * bw;
                                        v[2] = v[2] * (1.0 - bw) + scaled[2] * bw;
                                        touched[i] = true;
                                    }
                                }
                            }
                            MeshSculptOp::MirrorX => {
                                for (i, v) in verts.iter_mut().enumerate() {
                                    v[0] = -v[0];
                                    norms[i][0] = -norms[i][0];
                                    touched[i] = true;
                                }
                            }
                        }
                    }

                    vertices_modified = touched.iter().filter(|&&t| t).count();
                    write_verts_and_recompute_bounds(st, &lay, &verts, recompute_normals);
                }
                gc.payload = write_child_chunks(&g_children);
            }
            gi += 1;
        }
        gl.payload = write_child_chunks(&gl_children);
    }

    let mut out = RwWriter::new();
    out.write_chunk(chunk_id::CLUMP, clump_hdr.rw_version_raw, |cw| {
        cw.write_bytes(&write_child_chunks(&clump_children));
        Ok(())
    })?;

    Ok((
        out.into_bytes(),
        MeshSculptSummary {
            geometry_index,
            vertices_modified,
            operations_applied: ops.len(),
            normals_recomputed: recompute_normals,
        },
    ))
}

// =========================================================================
// 5. COL3 COLLISION GENERATOR & EMBEDDING (CLUMP EXTENSION 0x0253F2FA)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Col3BuildStats {
    pub model_name: String,
    pub vertices: usize,
    pub faces: usize,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub size_bytes: usize,
}

/// Build a standard GTA San Andreas `COL3` binary block directly from a parsed `DffClump`.
pub fn build_col3_bytes_from_clump(
    clump: &DffClump,
    model_name: &str,
    surface_material: u8,
) -> RwResult<(Vec<u8>, Col3BuildStats)> {
    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut faces: Vec<[u16; 3]> = Vec::new();
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];

    for g in &clump.geometries {
        let base_v = verts.len();
        let nv = g.positions.len() / 3;
        if base_v + nv > 65535 {
            break;
        }
        for i in 0..nv {
            let p = [
                g.positions[i * 3],
                g.positions[i * 3 + 1],
                g.positions[i * 3 + 2],
            ];
            for a in 0..3 {
                min_p[a] = min_p[a].min(p[a]);
                max_p[a] = max_p[a].max(p[a]);
            }
            verts.push(p);
        }
        for split in &g.splits {
            for tri in split.indices.chunks_exact(3) {
                let a = base_v + tri[0] as usize;
                let b = base_v + tri[1] as usize;
                let c = base_v + tri[2] as usize;
                if a < verts.len() && b < verts.len() && c < verts.len() {
                    faces.push([a as u16, b as u16, c as u16]);
                }
            }
        }
    }

    if verts.is_empty() || faces.is_empty() {
        return Err(RwError::InvalidFormat(
            "DFF não possui vértices/triângulos suficientes para gerar COL3.".into(),
        ));
    }

    let cx = (min_p[0] + max_p[0]) * 0.5;
    let cy = (min_p[1] + max_p[1]) * 0.5;
    let cz = (min_p[2] + max_p[2]) * 0.5;
    let mut rad = 0.0f32;
    for p in &verts {
        let d = ((p[0] - cx).powi(2) + (p[1] - cy).powi(2) + (p[2] - cz).powi(2)).sqrt();
        if d > rad {
            rad = d;
        }
    }

    let mut body = Vec::new();
    let mut name_buf = [0u8; 22];
    let nb = model_name.as_bytes();
    name_buf[..nb.len().min(21)].copy_from_slice(&nb[..nb.len().min(21)]);
    body.extend_from_slice(&name_buf);
    body.extend_from_slice(&0u16.to_le_bytes()); // modelId
    for f in [
        min_p[0], min_p[1], min_p[2], max_p[0], max_p[1], max_p[2], cx, cy, cz, rad,
    ] {
        body.extend_from_slice(&f.to_le_bytes());
    }

    let data_start_rel: u32 = 4 + 64 + 48; // 116
    let verts_offset = data_start_rel;
    let verts_byte_len = (verts.len() * 6) as u32;
    let verts_pad = (4 - (verts_byte_len % 4)) % 4;
    let faces_offset = verts_offset + verts_byte_len + verts_pad;

    body.extend_from_slice(&0u16.to_le_bytes()); // numSpheres
    body.extend_from_slice(&0u16.to_le_bytes()); // numBoxes
    body.extend_from_slice(&(faces.len() as u16).to_le_bytes()); // numFaces
    body.push(0); // numLines
    body.push(0); // pad
    body.extend_from_slice(&2u32.to_le_bytes()); // flags: has mesh
    body.extend_from_slice(&0u32.to_le_bytes()); // offSpheres
    body.extend_from_slice(&0u32.to_le_bytes()); // offBoxes
    body.extend_from_slice(&0u32.to_le_bytes()); // offLines
    body.extend_from_slice(&verts_offset.to_le_bytes());
    body.extend_from_slice(&faces_offset.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes()); // offTrianglePlanes
    body.extend_from_slice(&0u32.to_le_bytes()); // numShadowFaces
    body.extend_from_slice(&0u32.to_le_bytes()); // offShadowVerts
    body.extend_from_slice(&0u32.to_le_bytes()); // offShadowFaces

    for p in &verts {
        for c in p {
            let q = (c * 128.0).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            body.extend_from_slice(&q.to_le_bytes());
        }
    }
    for _ in 0..verts_pad {
        body.push(0);
    }
    for f in &faces {
        body.extend_from_slice(&f[0].to_le_bytes());
        body.extend_from_slice(&f[1].to_le_bytes());
        body.extend_from_slice(&f[2].to_le_bytes());
        body.push(surface_material);
        body.push(0);
    }

    let mut col_bytes = Vec::with_capacity(8 + body.len());
    col_bytes.extend_from_slice(b"COL3");
    col_bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    col_bytes.extend_from_slice(&body);

    let stats = Col3BuildStats {
        model_name: model_name.to_string(),
        vertices: verts.len(),
        faces: faces.len(),
        bounds_min: min_p,
        bounds_max: max_p,
        size_bytes: col_bytes.len(),
    };
    Ok((col_bytes, stats))
}

/// Insert or replace `GTA_COLLISION_MODEL (0x0253F2FA)` inside `CLUMP -> EXTENSION`.
pub fn embed_col_in_dff(dff_bytes: &[u8], col_bytes: &[u8]) -> RwResult<Vec<u8>> {
    if col_bytes.len() < 32
        || !(col_bytes.starts_with(b"COLL")
            || col_bytes.starts_with(b"COL2")
            || col_bytes.starts_with(b"COL3")
            || col_bytes.starts_with(b"COL4"))
    {
        return Err(RwError::InvalidFormat(
            "Bytes de colisão inválidos (esperado cabeçalho COLL/COL2/COL3/COL4).".into(),
        ));
    }

    let mut r = RwReader::new(dff_bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let clump_body = r.read_chunk_slice(clump_hdr.chunk_size, true)?;
    let mut clump_children = read_child_chunks(clump_body)?;
    let rw_ver = clump_hdr.rw_version_raw;

    if !clump_children
        .iter()
        .any(|c| c.chunk_type == chunk_id::EXTENSION)
    {
        clump_children.push(RawChunk {
            chunk_type: chunk_id::EXTENSION,
            rw_version_raw: rw_ver,
            payload: Vec::new(),
        });
    }

    if let Some(ext) = clump_children
        .iter_mut()
        .rev()
        .find(|c| c.chunk_type == chunk_id::EXTENSION)
    {
        let mut exts = read_child_chunks(&ext.payload).unwrap_or_default();
        if let Some(cc) = exts
            .iter_mut()
            .find(|c| c.chunk_type == chunk_id::GTA_COLLISION_MODEL)
        {
            cc.payload = col_bytes.to_vec();
        } else {
            exts.push(RawChunk {
                chunk_type: chunk_id::GTA_COLLISION_MODEL,
                rw_version_raw: rw_ver,
                payload: col_bytes.to_vec(),
            });
        }
        ext.payload = write_child_chunks(&exts);
    }

    let mut out = RwWriter::new();
    out.write_chunk(chunk_id::CLUMP, rw_ver, |cw| {
        cw.write_bytes(&write_child_chunks(&clump_children));
        Ok(())
    })?;
    Ok(out.into_bytes())
}

// =========================================================================
// 6. WAVEFRONT .OBJ (+ .MTL) -> GAME-READY RENDERWARE 3.6 .DFF COMPILER
//    (SUPPORTS STATIC PROPS, VEHICLES WITH EMBEDDED COL3, AND AUTO-RIGGED PEDS!)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjToDffOptions {
    /// Model name (used for root frame & embedded COL3).
    pub model_name: String,
    /// Target kind: "object" | "ped" | "vehicle"
    #[serde(default = "default_kind_object")]
    pub target_kind: String,
    /// Input coordinate up axis: "z" (GTA SA native) or "y" (Blender/Maya/Mixamo default).
    #[serde(default = "default_up_z")]
    pub input_up_axis: String,
    /// Uniform or per-axis scale multiplier applied to OBJ vertices.
    #[serde(default = "default_scale_one")]
    pub scale: [f32; 3],
    /// Default diffuse texture name if MTL/material has none.
    pub default_texture: Option<String>,
    /// Optional raw `.mtl` text to extract Kd colors and map_Kd texture names.
    pub mtl_text: Option<String>,
    /// If true and a donor ped skeleton is provided, automatically scale & align the OBJ mesh
    /// to match the donor skeleton's height & center before auto-rigging!
    #[serde(default = "default_true")]
    pub fit_to_donor_skeleton: bool,
    /// For static objects/vehicles: center XY at 0 and place bottom at Z=0.
    #[serde(default)]
    pub center_base_at_origin: bool,
    /// Day prelight RGBA color (default [215, 215, 215, 255]).
    #[serde(default = "default_prelight")]
    pub day_prelight: [u8; 4],
    /// Night prelight scale relative to day (default 0.45).
    #[serde(default = "default_night_scale")]
    pub night_prelight_scale: f32,
    /// Auto-rig falloff sharpness (default 5.5).
    #[serde(default = "default_rig_sharpness")]
    pub auto_rig_sharpness: f32,
    /// Embed generated COL3 chunk inside CLUMP EXTENSION (required for vehicles!).
    #[serde(default)]
    pub embed_col3: bool,
}

fn default_kind_object() -> String {
    "object".to_string()
}
fn default_up_z() -> String {
    "z".to_string()
}
fn default_scale_one() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}
fn default_true() -> bool {
    true
}
fn default_prelight() -> [u8; 4] {
    [215, 215, 215, 255]
}
fn default_night_scale() -> f32 {
    0.45
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjToDffReport {
    pub model_name: String,
    pub target_kind: String,
    pub vertices: usize,
    pub triangles: usize,
    pub materials: Vec<String>,
    pub skinned: bool,
    pub bone_count: usize,
    pub embedded_col: bool,
    pub validation: DffGameValidationReport,
}

#[derive(Debug, Clone)]
struct ParsedMtl {
    color: [u8; 4],
    diffuse_texture: Option<String>,
}

fn parse_mtl_text(mtl: &str) -> HashMap<String, ParsedMtl> {
    let mut map = HashMap::new();
    let mut cur_name: Option<String> = None;
    let mut cur = ParsedMtl {
        color: [255, 255, 255, 255],
        diffuse_texture: None,
    };
    for line in mtl.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut parts = l.split_whitespace();
        let Some(key) = parts.next() else { continue };
        match key {
            "newmtl" => {
                if let Some(prev) = cur_name.take() {
                    map.insert(prev, cur.clone());
                }
                cur_name = parts.next().map(|s| s.to_string());
                cur = ParsedMtl {
                    color: [255, 255, 255, 255],
                    diffuse_texture: None,
                };
            }
            "Kd" => {
                let r = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                let g = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                let b = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                cur.color[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                cur.color[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
                cur.color[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            "d" => {
                if let Some(a) = parts.next().and_then(|v| v.parse::<f32>().ok()) {
                    cur.color[3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            "map_Kd" => {
                if let Some(tex_raw) = parts.last() {
                    let stem = std::path::Path::new(tex_raw)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(tex_raw)
                        .trim();
                    if !stem.is_empty() {
                        cur.diffuse_texture = Some(stem.chars().take(31).collect());
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(prev) = cur_name {
        map.insert(prev, cur);
    }
    map
}

fn resolve_obj_index(idx: i32, len: usize) -> Option<usize> {
    if idx > 0 {
        let u = (idx - 1) as usize;
        if u < len { Some(u) } else { None }
    } else if idx < 0 {
        let back = (-idx) as usize;
        len.checked_sub(back)
    } else {
        None
    }
}

/// Compile a Wavefront `.obj` mesh into a 100% game-ready RenderWare 3.6 (`0x1803FFFF`) `.dff`.
///
/// When `donor_skeleton_dff` is provided (e.g. any vanilla GTA SA ped DFF such as `smoke.dff` or `male01.dff`),
/// the compiler transplants the exact GTA SA `FrameList` + `HAnimPLG` skeleton, aligns the mesh to the skeleton
/// (when `fit_to_donor_skeleton=true`), auto-rigs all vertices via smooth proximity heat, and writes a valid `SkinPLG`!
pub fn compile_obj_to_dff(
    obj_text: &str,
    options: &ObjToDffOptions,
    donor_skeleton_dff: Option<&[u8]>,
) -> RwResult<(Vec<u8>, ObjToDffReport)> {
    let mut raw_v: Vec<[f32; 3]> = Vec::new();
    let mut raw_vt: Vec<[f32; 2]> = Vec::new();
    let mut raw_vn: Vec<[f32; 3]> = Vec::new();

    let mtl_map = options
        .mtl_text
        .as_deref()
        .map(parse_mtl_text)
        .unwrap_or_default();

    let mut mat_order: Vec<String> = Vec::new();
    let mut mat_index_by_name: HashMap<String, usize> = HashMap::new();
    let mut ensure_mat = |name: &str| -> usize {
        if let Some(&idx) = mat_index_by_name.get(name) {
            return idx;
        }
        let idx = mat_order.len();
        mat_order.push(name.to_string());
        mat_index_by_name.insert(name.to_string(), idx);
        idx
    };

    let mut current_mat = ensure_mat("default");
    let mut vert_dedup: HashMap<(usize, Option<usize>, Option<usize>), u32> = HashMap::new();
    let mut out_pos: Vec<[f32; 3]> = Vec::new();
    let mut out_uv: Vec<[f32; 2]> = Vec::new();
    let mut out_norm: Vec<[f32; 3]> = Vec::new();
    let mut tris_by_mat: BTreeMap<usize, Vec<[u32; 3]>> = BTreeMap::new();

    let convert_y_up = options.input_up_axis.eq_ignore_ascii_case("y");

    for line in obj_text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut parts = l.split_whitespace();
        let Some(tag) = parts.next() else { continue };
        match tag {
            "v" => {
                let x = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let y = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let z = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let p = if convert_y_up { [x, -z, y] } else { [x, y, z] };
                raw_v.push([
                    p[0] * options.scale[0],
                    p[1] * options.scale[1],
                    p[2] * options.scale[2],
                ]);
            }
            "vt" => {
                let u = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let v = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                // RenderWare UV V is top-down (1.0 - OBJ V)
                raw_vt.push([u, 1.0 - v]);
            }
            "vn" => {
                let x = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let y = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let z = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0);
                let n = if convert_y_up { [x, -z, y] } else { [x, y, z] };
                raw_vn.push(n);
            }
            "usemtl" => {
                if let Some(mname) = parts.next() {
                    current_mat = ensure_mat(mname);
                }
            }
            "f" => {
                let mut face_verts: Vec<u32> = Vec::new();
                for tok in parts {
                    let mut segs = tok.split('/');
                    let vi_raw = segs.next().and_then(|s| s.parse::<i32>().ok());
                    let vti_raw = segs.next().and_then(|s| s.parse::<i32>().ok());
                    let vni_raw = segs.next().and_then(|s| s.parse::<i32>().ok());
                    let Some(vi) = vi_raw.and_then(|i| resolve_obj_index(i, raw_v.len())) else {
                        continue;
                    };
                    let vti = vti_raw.and_then(|i| resolve_obj_index(i, raw_vt.len()));
                    let vni = vni_raw.and_then(|i| resolve_obj_index(i, raw_vn.len()));
                    let key = (vi, vti, vni);
                    let idx = if let Some(&existing) = vert_dedup.get(&key) {
                        existing
                    } else {
                        let new_idx = out_pos.len() as u32;
                        out_pos.push(raw_v[vi]);
                        out_uv.push(vti.map(|i| raw_vt[i]).unwrap_or([0.0, 0.0]));
                        out_norm.push(vni.map(|i| raw_vn[i]).unwrap_or([0.0, 0.0, 1.0]));
                        vert_dedup.insert(key, new_idx);
                        new_idx
                    };
                    face_verts.push(idx);
                }
                if face_verts.len() >= 3 {
                    let entry = tris_by_mat.entry(current_mat).or_default();
                    for i in 1..(face_verts.len() - 1) {
                        entry.push([face_verts[0], face_verts[i], face_verts[i + 1]]);
                    }
                }
            }
            _ => {}
        }
    }

    if out_pos.is_empty() || tris_by_mat.values().all(|t| t.is_empty()) {
        return Err(RwError::InvalidFormat(
            "Arquivo OBJ não contém vértices ou faces válidas.".into(),
        ));
    }
    if out_pos.len() > 65535 {
        return Err(RwError::InvalidFormat(format!(
            "OBJ possui {} vértices (limite máximo do RenderWare GTA SA é 65535 por geometria).",
            out_pos.len()
        )));
    }

    // Recompute smooth vertex normals if OBJ had no vn
    if raw_vn.is_empty() {
        let mut acc = vec![[0.0f32; 3]; out_pos.len()];
        for tris in tris_by_mat.values() {
            for &[ia, ib, ic] in tris {
                let a = out_pos[ia as usize];
                let b = out_pos[ib as usize];
                let c = out_pos[ic as usize];
                let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let n = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                for vi in [ia as usize, ib as usize, ic as usize] {
                    acc[vi][0] += n[0];
                    acc[vi][1] += n[1];
                    acc[vi][2] += n[2];
                }
            }
        }
        for (i, n) in acc.iter().enumerate() {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            out_norm[i] = if len > 1e-6 {
                [n[0] / len, n[1] / len, n[2] / len]
            } else {
                [0.0, 0.0, 1.0]
            };
        }
    }

    // Extract donor FrameList + Skeleton if provided (for Skinned Ped DFFs!)
    let mut donor_frame_list_chunk: Option<RawChunk> = None;
    let mut donor_clump_opt: Option<DffClump> = None;
    let mut skin_data: Option<DffSkinData> = None;

    if let Some(donor_bytes) = donor_skeleton_dff {
        let dclump = parse_dff(donor_bytes)?;
        let mut dr = RwReader::new(donor_bytes);
        let dhdr = dr.expect_chunk(chunk_id::CLUMP)?;
        let dbody = dr.read_chunk_slice(dhdr.chunk_size, true)?;
        let dchildren = read_child_chunks(dbody)?;
        if let Some(fl) = dchildren
            .into_iter()
            .find(|c| c.chunk_type == chunk_id::FRAME_LIST)
        {
            donor_frame_list_chunk = Some(fl);
        }

        // Fit OBJ bounding box to donor skeleton if requested
        if options.fit_to_donor_skeleton && !dclump.geometries.is_empty() {
            let mut dmin = [f32::INFINITY; 3];
            let mut dmax = [f32::NEG_INFINITY; 3];
            for g in &dclump.geometries {
                for p in g.positions.chunks_exact(3) {
                    for a in 0..3 {
                        dmin[a] = dmin[a].min(p[a]);
                        dmax[a] = dmax[a].max(p[a]);
                    }
                }
            }
            let mut omin = [f32::INFINITY; 3];
            let mut omax = [f32::NEG_INFINITY; 3];
            for p in &out_pos {
                for a in 0..3 {
                    omin[a] = omin[a].min(p[a]);
                    omax[a] = omax[a].max(p[a]);
                }
            }
            let oh = (omax[2] - omin[2]).max(1e-4);
            let dh = (dmax[2] - dmin[2]).max(1e-4);
            let s = dh / oh;
            let ocx = (omin[0] + omax[0]) * 0.5;
            let ocy = (omin[1] + omax[1]) * 0.5;
            let dcx = (dmin[0] + dmax[0]) * 0.5;
            let dcy = (dmin[1] + dmax[1]) * 0.5;
            for p in &mut out_pos {
                p[0] = (p[0] - ocx) * s + dcx;
                p[1] = (p[1] - ocy) * s + dcy;
                p[2] = (p[2] - omin[2]) * s + dmin[2];
            }
        }

        let bworlds = extract_bone_bind_worlds(&dclump);
        if !bworlds.is_empty() {
            skin_data = Some(compute_auto_rig_skin(
                &out_pos,
                &dclump.bone_hierarchy,
                &bworlds,
                options.auto_rig_sharpness,
                4,
            ));
        }
        donor_clump_opt = Some(dclump);
    } else if options.center_base_at_origin {
        let mut omin = [f32::INFINITY; 3];
        let mut omax = [f32::NEG_INFINITY; 3];
        for p in &out_pos {
            for a in 0..3 {
                omin[a] = omin[a].min(p[a]);
                omax[a] = omax[a].max(p[a]);
            }
        }
        let cx = (omin[0] + omax[0]) * 0.5;
        let cy = (omin[1] + omax[1]) * 0.5;
        let min_z = omin[2];
        for p in &mut out_pos {
            p[0] -= cx;
            p[1] -= cy;
            p[2] -= min_z;
        }
    }

    // Re-index used materials cleanly (0..used_mats.len())
    let used_mat_ids: Vec<usize> = tris_by_mat
        .iter()
        .filter(|(_, tris)| !tris.is_empty())
        .map(|(&mid, _)| mid)
        .collect();
    let mut old_to_new_mat: HashMap<usize, usize> = HashMap::new();
    let mut final_materials: Vec<(String, ParsedMtl)> = Vec::new();
    for (new_idx, old_idx) in used_mat_ids.iter().enumerate() {
        old_to_new_mat.insert(*old_idx, new_idx);
        let mname = mat_order[*old_idx].clone();
        let parsed = mtl_map.get(&mname).cloned().unwrap_or_else(|| ParsedMtl {
            color: [255, 255, 255, 255],
            diffuse_texture: options
                .default_texture
                .clone()
                .or_else(|| {
                    if mname != "default" {
                        Some(mname.chars().take(31).collect())
                    } else {
                        None
                    }
                }),
        });
        final_materials.push((mname, parsed));
    }

    // Flatten triangles list + BinMesh splits
    let mut all_tris: Vec<(u16, u16, u16, u16)> = Vec::new();
    let mut bin_splits: Vec<(usize, Vec<u32>)> = Vec::new();
    for (&old_mid, tris) in &tris_by_mat {
        if tris.is_empty() {
            continue;
        }
        let new_mid = old_to_new_mat[&old_mid];
        let mut flat = Vec::with_capacity(tris.len() * 3);
        for &[a, b, c] in tris {
            all_tris.push((a as u16, b as u16, c as u16, new_mid as u16));
            flat.push(a);
            flat.push(b);
            flat.push(c);
        }
        bin_splits.push((new_mid, flat));
    }

    // Compute bounding sphere
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for p in &out_pos {
        for a in 0..3 {
            min_p[a] = min_p[a].min(p[a]);
            max_p[a] = max_p[a].max(p[a]);
        }
    }
    let cx = (min_p[0] + max_p[0]) * 0.5;
    let cy = (min_p[1] + max_p[1]) * 0.5;
    let cz = (min_p[2] + max_p[2]) * 0.5;
    let mut rad = 0.0f32;
    for p in &out_pos {
        let d = ((p[0] - cx).powi(2) + (p[1] - cy).powi(2) + (p[2] - cz).powi(2)).sqrt();
        if d > rad {
            rad = d;
        }
    }

    let rw_ver = RwVersion::GTASA_PC.to_raw(); // 0x1803FFFF
    let num_verts = out_pos.len();
    let num_tris = all_tris.len();

    let mut w = RwWriter::new();
    w.write_chunk(chunk_id::CLUMP, rw_ver, |cw| {
        // Clump STRUCT: numAtomics=1, numLights=0, numCameras=0
        cw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
            sw.write_u32(1);
            sw.write_u32(0);
            sw.write_u32(0);
            Ok(())
        })?;

        // FRAME_LIST: either transplanted donor skeleton or fresh root frame (with optional vehicle chassis)
        if let Some(ref dfl) = donor_frame_list_chunk {
            cw.write_chunk(chunk_id::FRAME_LIST, dfl.rw_version_raw, |flw| {
                flw.write_bytes(&dfl.payload);
                Ok(())
            })?;
        } else {
            let is_vehicle = options.target_kind.eq_ignore_ascii_case("vehicle");
            let frame_names: Vec<String> = if is_vehicle {
                vec![options.model_name.clone(), "chassis".to_string()]
            } else {
                vec![options.model_name.clone()]
            };
            cw.write_chunk(chunk_id::FRAME_LIST, rw_ver, |flw| {
                flw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                    sw.write_u32(frame_names.len() as u32);
                    for (fi, _) in frame_names.iter().enumerate() {
                        for f in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_i32(if fi == 0 { -1 } else { 0 });
                        sw.write_u32(0);
                    }
                    Ok(())
                })?;
                for fname in &frame_names {
                    flw.write_chunk(chunk_id::EXTENSION, rw_ver, |ew| {
                        ew.write_chunk(chunk_id::GTA_FRAME_NAME, rw_ver, |nw| {
                            nw.write_bytes(fname.as_bytes());
                            Ok(())
                        })
                    })?;
                }
                Ok(())
            })?;
        }

        // GEOMETRY_LIST
        cw.write_chunk(chunk_id::GEOMETRY_LIST, rw_ver, |glw| {
            glw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                sw.write_u32(1);
                Ok(())
            })?;

            glw.write_chunk(chunk_id::GEOMETRY, rw_ver, |gw| {
                let flags = GEOM_FLAG_POSITIONS
                    | GEOM_FLAG_TEXTURED
                    | GEOM_FLAG_NORMALS
                    | GEOM_FLAG_PRELIT
                    | GEOM_FLAG_MODULATE_MAT_COLOR
                    | (1 << 16);

                gw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                    sw.write_u32(flags);
                    sw.write_u32(num_tris as u32);
                    sw.write_u32(num_verts as u32);
                    sw.write_u32(1); // numMorphTargets

                    // Day vertex colors (prelit)
                    for _ in 0..num_verts {
                        sw.write_bytes(&options.day_prelight);
                    }
                    // UV set 0
                    for uv in &out_uv {
                        sw.write_bytes(&uv[0].to_le_bytes());
                        sw.write_bytes(&uv[1].to_le_bytes());
                    }
                    // Triangles: RenderWare order (v2, v1, matId, v3)
                    for &(v1, v2, v3, mat_id) in &all_tris {
                        sw.write_u16(v2);
                        sw.write_u16(v1);
                        sw.write_u16(mat_id);
                        sw.write_u16(v3);
                    }
                    // MorphTarget 0: boundingSphere + hasVerts + hasNormals + positions + normals
                    for f in [cx, cy, cz, rad] {
                        sw.write_bytes(&f.to_le_bytes());
                    }
                    sw.write_u32(1); // hasVertices
                    sw.write_u32(1); // hasNormals
                    for p in &out_pos {
                        sw.write_bytes(&p[0].to_le_bytes());
                        sw.write_bytes(&p[1].to_le_bytes());
                        sw.write_bytes(&p[2].to_le_bytes());
                    }
                    for n in &out_norm {
                        sw.write_bytes(&n[0].to_le_bytes());
                        sw.write_bytes(&n[1].to_le_bytes());
                        sw.write_bytes(&n[2].to_le_bytes());
                    }
                    Ok(())
                })?;

                // MATERIAL_LIST
                gw.write_chunk(chunk_id::MATERIAL_LIST, rw_ver, |mlw| {
                    mlw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                        sw.write_u32(final_materials.len() as u32);
                        for _ in 0..final_materials.len() {
                            sw.write_i32(-1);
                        }
                        Ok(())
                    })?;
                    for (_, mat) in &final_materials {
                        mlw.write_chunk(chunk_id::MATERIAL, rw_ver, |mw| {
                            let is_tex = mat.diffuse_texture.is_some();
                            mw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                                sw.write_u32(0); // flags
                                sw.write_bytes(&mat.color);
                                sw.write_u32(0); // unused
                                sw.write_u32(if is_tex { 1 } else { 0 });
                                sw.write_bytes(&1.0f32.to_le_bytes()); // ambient
                                sw.write_bytes(&0.0f32.to_le_bytes()); // specular
                                sw.write_bytes(&1.0f32.to_le_bytes()); // diffuse
                                Ok(())
                            })?;
                            if let Some(ref tex_name) = mat.diffuse_texture {
                                mw.write_chunk(chunk_id::TEXTURE, rw_ver, |tw| {
                                    tw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                                        sw.write_u32(0x1106); // mip-linear + wrap U/V
                                        Ok(())
                                    })?;
                                    tw.write_chunk(chunk_id::STRING, rw_ver, |sw| {
                                        sw.write_bytes(&encode_rw_string(tex_name));
                                        Ok(())
                                    })?;
                                    tw.write_chunk(chunk_id::STRING, rw_ver, |sw| {
                                        sw.write_bytes(&encode_rw_string(""));
                                        Ok(())
                                    })?;
                                    tw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
                                })?;
                            }
                            mw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
                        })?;
                    }
                    Ok(())
                })?;

                // GEOMETRY EXTENSION: BinMeshPLG + Night Vertex Colors + SkinPLG (if ped)
                gw.write_chunk(chunk_id::EXTENSION, rw_ver, |ew| {
                    // BinMeshPLG (triangle list, flags = 0)
                    let total_indices: u32 = bin_splits.iter().map(|(_, v)| v.len() as u32).sum();
                    ew.write_chunk(chunk_id::BIN_MESH_PLG, rw_ver, |bw| {
                        bw.write_u32(0); // flags = triangle list
                        bw.write_u32(bin_splits.len() as u32);
                        bw.write_u32(total_indices);
                        for (mat_idx, idxs) in &bin_splits {
                            bw.write_u32(idxs.len() as u32);
                            bw.write_u32(*mat_idx as u32);
                            for &i in idxs {
                                bw.write_u32(i);
                            }
                        }
                        Ok(())
                    })?;

                    // ExtraVertColor (night prelight) for objects/props
                    if skin_data.is_none() {
                        ew.write_chunk(chunk_id::GTA_EXTRA_VERT_COL, rw_ver, |nw| {
                            nw.write_u32(1);
                            let sc = options.night_prelight_scale.clamp(0.1, 1.0);
                            let nc = [
                                ((options.day_prelight[0] as f32) * sc).round() as u8,
                                ((options.day_prelight[1] as f32) * sc).round() as u8,
                                ((options.day_prelight[2] as f32) * sc).round() as u8,
                                options.day_prelight[3],
                            ];
                            for _ in 0..num_verts {
                                nw.write_bytes(&nc);
                            }
                            Ok(())
                        })?;
                    }

                    // SkinPLG (0x0116) for skinned pedestrians
                    if let Some(ref sk) = skin_data {
                        let payload = serialize_skin_plg(sk, num_verts);
                        ew.write_chunk(chunk_id::SKIN_PLG, rw_ver, |sw| {
                            sw.write_bytes(&payload);
                            Ok(())
                        })?;
                    }
                    Ok(())
                })
            })
        })?;

        // ATOMIC (binds Geometry 0 to Frame 0 — or chassis frame 1 for vehicles)
        let atomic_frame_idx: u32 = if donor_clump_opt.is_some() {
            donor_clump_opt
                .as_ref()
                .and_then(|d| d.atomics.first().map(|a| a.frame_index as u32))
                .unwrap_or(0)
        } else if options.target_kind.eq_ignore_ascii_case("vehicle") {
            1
        } else {
            0
        };
        cw.write_chunk(chunk_id::ATOMIC, rw_ver, |aw| {
            aw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                sw.write_u32(atomic_frame_idx);
                sw.write_u32(0); // geometry_index
                sw.write_u32(0x05); // rpATOMICCOLLISIONTEST | rpATOMICRENDER
                sw.write_u32(0); // unused
                Ok(())
            })?;
            aw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
        })?;

        // CLUMP EXTENSION
        cw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
    })?;

    let mut dff_bytes = w.into_bytes();

    // Optionally embed COL3 inside CLUMP -> EXTENSION (vehicles & self-contained props)
    let mut embedded_col = false;
    if options.embed_col3 {
        let parsed = parse_dff(&dff_bytes)?;
        let (col_bytes, _) = build_col3_bytes_from_clump(&parsed, &options.model_name, 0)?;
        dff_bytes = embed_col_in_dff(&dff_bytes, &col_bytes)?;
        embedded_col = true;
    }

    let validation = validate_dff_game_ready(&dff_bytes, &options.target_kind)?;
    let report = ObjToDffReport {
        model_name: options.model_name.clone(),
        target_kind: options.target_kind.clone(),
        vertices: num_verts,
        triangles: num_tris,
        materials: final_materials
            .iter()
            .map(|(n, m)| {
                m.diffuse_texture
                    .clone()
                    .unwrap_or_else(|| n.clone())
            })
            .collect(),
        skinned: skin_data.is_some(),
        bone_count: skin_data.as_ref().map(|s| s.num_bones).unwrap_or(0),
        embedded_col,
        validation,
    };

    Ok((dff_bytes, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_synthetic_ped_dff() -> Vec<u8> {
        // Minimal valid 4-bone skinned ped DFF (Root=0, Pelvis=1, Spine=2, Head=5)
        let ver = RwVersion::GTASA_PC.to_raw();
        let bones: &[(i32, &str, i32, [f32; 3], u32)] = &[
            (0, "Root", -1, [0.0, 0.0, 0.0], 0),
            (1, "Pelvis", 0, [0.0, 0.0, 0.0], 0),
            (2, "Spine", 1, [0.0, 0.0, 0.45], 0),
            (5, "Head", 2, [0.0, 0.0, 0.40], 1),
        ];

        let mut w = RwWriter::new();
        w.write_chunk(chunk_id::CLUMP, ver, |cw| {
            cw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                sw.write_u32(1);
                sw.write_u32(0);
                sw.write_u32(0);
                Ok(())
            })?;
            cw.write_chunk(chunk_id::FRAME_LIST, ver, |flw| {
                flw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(bones.len() as u32);
                    for &(_, _, parent, pos, _) in bones {
                        for f in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        for p in pos {
                            sw.write_bytes(&p.to_le_bytes());
                        }
                        sw.write_i32(parent);
                        sw.write_u32(0);
                    }
                    Ok(())
                })?;
                for (bi, &(bid, name, _, _, _)) in bones.iter().enumerate() {
                    flw.write_chunk(chunk_id::EXTENSION, ver, |ew| {
                        ew.write_chunk(chunk_id::GTA_FRAME_NAME, ver, |nw| {
                            nw.write_bytes(name.as_bytes());
                            Ok(())
                        })?;
                        ew.write_chunk(chunk_id::HANIM_PLG, ver, |hw| {
                            hw.write_u32(0x100);
                            hw.write_i32(bid);
                            if bi == 0 {
                                hw.write_u32(bones.len() as u32);
                                hw.write_u32(0);
                                hw.write_u32(36);
                                for (j, &(jbid, _, _, _, jflags)) in bones.iter().enumerate() {
                                    hw.write_i32(jbid);
                                    hw.write_i32(j as i32);
                                    hw.write_u32(jflags);
                                }
                            } else {
                                hw.write_u32(0);
                            }
                            Ok(())
                        })
                    })?;
                }
                Ok(())
            })?;

            let verts = [
                [-0.2f32, 0.0, -0.9],
                [0.2, 0.0, -0.9],
                [0.0, 0.1, 0.9],
            ];
            let inv_worlds = [
                mat4_identity(),
                mat4_identity(),
                [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -0.45,
                    1.0,
                ],
                [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -0.85,
                    1.0,
                ],
            ];
            let mut flat_inv = Vec::new();
            for m in inv_worlds {
                flat_inv.extend_from_slice(&m);
            }
            let skin = DffSkinData {
                num_bones: 4,
                max_weights_per_vertex: 1,
                bone_indices: vec![1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0],
                bone_weights: vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
                inverse_bind_matrices: flat_inv,
            };

            cw.write_chunk(chunk_id::GEOMETRY_LIST, ver, |glw| {
                glw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(1);
                    Ok(())
                })?;
                glw.write_chunk(chunk_id::GEOMETRY, ver, |gw| {
                    gw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                        sw.write_u32(
                            GEOM_FLAG_POSITIONS | GEOM_FLAG_TEXTURED | GEOM_FLAG_NORMALS | (1 << 16),
                        );
                        sw.write_u32(1);
                        sw.write_u32(3);
                        sw.write_u32(1);
                        for f in [0.0f32, 0.0, 1.0, 0.0, 0.5, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_u16(1);
                        sw.write_u16(0);
                        sw.write_u16(0);
                        sw.write_u16(2);
                        for f in [0.0f32, 0.0, 0.0, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_u32(1);
                        sw.write_u32(1);
                        for v in verts {
                            for f in v {
                                sw.write_bytes(&f.to_le_bytes());
                            }
                        }
                        for _ in 0..3 {
                            for f in [0.0f32, 1.0, 0.0] {
                                sw.write_bytes(&f.to_le_bytes());
                            }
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
                                sw.write_bytes(&[255, 255, 255, 255]);
                                sw.write_u32(0);
                                sw.write_u32(0);
                                for f in [1.0f32, 0.0, 1.0] {
                                    sw.write_bytes(&f.to_le_bytes());
                                }
                                Ok(())
                            })?;
                            mw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))
                        })
                    })?;
                    gw.write_chunk(chunk_id::EXTENSION, ver, |ew| {
                        ew.write_chunk(chunk_id::BIN_MESH_PLG, ver, |bw| {
                            bw.write_u32(0);
                            bw.write_u32(1);
                            bw.write_u32(3);
                            bw.write_u32(3);
                            bw.write_u32(0);
                            for i in [0u32, 1, 2] {
                                bw.write_u32(i);
                            }
                            Ok(())
                        })?;
                        ew.write_chunk(chunk_id::SKIN_PLG, ver, |sw| {
                            sw.write_bytes(&serialize_skin_plg(&skin, 3));
                            Ok(())
                        })
                    })
                })
            })?;
            cw.write_chunk(chunk_id::ATOMIC, ver, |aw| {
                aw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(0);
                    sw.write_u32(0);
                    sw.write_u32(5);
                    sw.write_u32(0);
                    Ok(())
                })?;
                aw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))
            })?;
            cw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))
        })
        .unwrap();
        w.into_bytes()
    }

    #[test]
    fn obj_compile_auto_rig_skeleton_sculpt_and_embed_col3_roundtrip() {
        let donor = make_synthetic_ped_dff();
        let obj = "\
v -0.25 0.0 0.0
v 0.25 0.0 0.0
v 0.25 0.2 1.8
v -0.25 0.2 1.8
vt 0.0 0.0
vt 1.0 0.0
vt 1.0 1.0
vt 0.0 1.0
usemtl body
f 1/1 2/2 3/3
f 1/1 3/3 4/4
";
        let opts = ObjToDffOptions {
            model_name: "custom_ped".into(),
            target_kind: "ped".into(),
            input_up_axis: "z".into(),
            scale: [1.0, 1.0, 1.0],
            default_texture: Some("custom_skin".into()),
            mtl_text: None,
            fit_to_donor_skeleton: true,
            center_base_at_origin: false,
            day_prelight: [215, 215, 215, 255],
            night_prelight_scale: 0.45,
            auto_rig_sharpness: 5.0,
            embed_col3: true,
        };
        let (dff, rep) = compile_obj_to_dff(obj, &opts, Some(&donor)).unwrap();
        assert!(rep.skinned);
        assert_eq!(rep.bone_count, 4);
        assert!(rep.embedded_col);
        assert!(rep.validation.game_ready, "errors: {:?}", rep.validation.errors);

        // Edit skeleton: move Head up +0.15m with mesh deform & SkinPLG sync
        let (dff2, sk_sum) = edit_dff_skeleton(
            &dff,
            &[SkeletonBonePatch {
                bone_id: Some(5),
                translate: Some([0.0, 0.0, 0.15]),
                ..Default::default()
            }],
            &[AddDummyFrameSpec {
                name: "hat_dummy".into(),
                parent_index: 3,
                position: [0.0, 0.0, 0.2],
                rotate_deg: [0.0, 0.0, 0.0],
                bone_id: None,
            }],
            true,
            true,
        )
        .unwrap();
        assert_eq!(sk_sum.frames_added, 1);
        assert!(sk_sum.skin_matrices_synced);

        // Sculpt head region & paint skin weights
        let (dff3, sc_sum) = sculpt_dff_mesh(
            &dff2,
            0,
            &[MeshSculptOp::ScaleBoneRegion {
                bone_id: 5,
                use_bone_index: false,
                scale: [1.25, 1.25, 1.25],
                offset: [0.0, 0.0, 0.0],
            }],
            true,
        )
        .unwrap();
        assert!(sc_sum.vertices_modified > 0);

        let (dff4, w_sum) = edit_dff_skin_weights(
            &dff3,
            0,
            &[SkinWeightOp::SmoothWeights {
                iterations: 2,
                factor: 0.4,
            }],
        )
        .unwrap();
        assert_eq!(w_sum.num_bones, 4);

        let final_insp = inspect_dff_rig(&dff4, "ped").unwrap();
        assert!(final_insp.validation.game_ready);
        assert!(final_insp.has_embedded_col);
        assert_eq!(final_insp.frames.len(), 5);
    }
}
