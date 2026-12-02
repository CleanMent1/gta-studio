//! Surgical RenderWare 3.6 `.dff` binary editor (lossless chunk preservation).
//!
//! Parses only the targeted container chunks (`CLUMP -> GEOMETRY_LIST -> GEOMETRY -> MATERIAL_LIST -> MATERIAL / EXTENSION`)
//! while keeping every unknown plugin chunk (`SkinPLG`, `HAnimPLG`, `BinMeshPLG`, embedded `COL`, etc.) byte-for-byte intact
//! and automatically recomputing all parent chunk sizes.

use crate::error::{RwError, RwResult};
use crate::stream::{chunk_id, RwReader, RwWriter};
use crate::version::RwVersion;
use serde::{Deserialize, Serialize};

const RW_GTA_SPECULAR_MAT: u32 = 0x0253_F2F6;
const RW_GTA_REFLECTION_MAT: u32 = 0x0253_F2FC;

const GEOM_FLAG_POSITIONS: u32 = 0x0000_0002;
const GEOM_FLAG_TEXTURED: u32 = 0x0000_0004;
const GEOM_FLAG_PRELIT: u32 = 0x0000_0008;
const GEOM_FLAG_NORMALS: u32 = 0x0000_0010;
const GEOM_FLAG_TEXTURED2: u32 = 0x0000_0080;
const GEOM_FLAG_NATIVE: u32 = 0x0100_0000;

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

fn decode_rw_string(payload: &[u8]) -> String {
    let nul = payload.iter().position(|&b| b == 0).unwrap_or(payload.len());
    String::from_utf8_lossy(&payload[..nul]).trim().to_string()
}

fn rw_ver_num(raw: u32) -> u32 {
    let v = RwVersion::from_raw(raw);
    ((v.major as u32) << 16)
        | ((v.minor as u32) << 12)
        | ((v.revision as u32) << 8)
        | (v.binary_revision as u32)
}

fn edit_clump_geometries<F>(bytes: &[u8], mut f: F) -> RwResult<Vec<u8>>
where
    F: FnMut(usize, u32, &mut Vec<RawChunk>) -> RwResult<()>,
{
    let mut r = RwReader::new(bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let clump_body = r.read_chunk_slice(clump_hdr.chunk_size, true)?;
    let mut clump_children = read_child_chunks(clump_body)?;

    for child in &mut clump_children {
        if child.chunk_type == chunk_id::GEOMETRY_LIST {
            let mut gl_children = read_child_chunks(&child.payload)?;
            let mut geom_idx = 0usize;
            for gc in &mut gl_children {
                if gc.chunk_type == chunk_id::GEOMETRY {
                    let mut g_children = read_child_chunks(&gc.payload)?;
                    f(geom_idx, gc.rw_version_raw, &mut g_children)?;
                    gc.payload = write_child_chunks(&g_children);
                    geom_idx += 1;
                }
            }
            child.payload = write_child_chunks(&gl_children);
        }
    }

    let mut out = RwWriter::new();
    out.write_chunk(chunk_id::CLUMP, clump_hdr.rw_version_raw, |cw| {
        cw.write_bytes(&write_child_chunks(&clump_children));
        Ok(())
    })?;
    Ok(out.into_bytes())
}

// =========================================================================
// 1. MATERIAL EDITOR (TEXTURES, RGBA, SURFACE, SPECULAR, REFLECTION)
// =========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DffMaterialPatch {
    pub geometry_index: Option<usize>,
    pub material_index: Option<usize>,
    /// Match by current diffuse texture name (case-insensitive substring or exact).
    pub match_texture: Option<String>,
    pub diffuse_texture: Option<String>,
    pub alpha_mask: Option<String>,
    pub color: Option<[u8; 4]>,
    pub ambient: Option<f32>,
    pub specular: Option<f32>,
    pub diffuse: Option<f32>,
    /// GTA SA Specular Material (0x0253F2F6)
    pub specular_level: Option<f32>,
    pub specular_texture: Option<String>,
    /// GTA SA Reflection Material (0x0253F2FC) envmap intensity (0.0..1.0)
    pub reflection_intensity: Option<f32>,
}

pub fn patch_dff_materials(
    bytes: &[u8],
    patches: &[DffMaterialPatch],
) -> RwResult<(Vec<u8>, usize)> {
    let mut edited_count = 0usize;

    let out = edit_clump_geometries(bytes, |g_idx, geom_ver, g_children| {
        for gchild in g_children.iter_mut() {
            if gchild.chunk_type != chunk_id::MATERIAL_LIST {
                continue;
            }
            let mut ml_children = read_child_chunks(&gchild.payload)?;
            let mut m_idx = 0usize;
            for mc in &mut ml_children {
                if mc.chunk_type != chunk_id::MATERIAL {
                    continue;
                }
                let mut mat_children = read_child_chunks(&mc.payload)?;

                // Extract current diffuse texture name for matching
                let current_tex_name = mat_children
                    .iter()
                    .find(|c| c.chunk_type == chunk_id::TEXTURE)
                    .and_then(|tc| {
                        let tsubs = read_child_chunks(&tc.payload).ok()?;
                        tsubs
                            .iter()
                            .find(|s| s.chunk_type == chunk_id::STRING)
                            .map(|s| decode_rw_string(&s.payload))
                    })
                    .unwrap_or_default();

                let mut matched_any = false;
                for p in patches {
                    if let Some(gi) = p.geometry_index {
                        if gi != g_idx {
                            continue;
                        }
                    }
                    if let Some(mi) = p.material_index {
                        if mi != m_idx {
                            continue;
                        }
                    }
                    if let Some(ref mt) = p.match_texture {
                        let q = mt.trim().to_ascii_lowercase();
                        if !q.is_empty() && !current_tex_name.to_ascii_lowercase().contains(&q) {
                            continue;
                        }
                    }
                    matched_any = true;

                    // Patch MATERIAL STRUCT (28 bytes: flags, RGBA, unused, is_textured, amb, spec, diff)
                    if let Some(st) = mat_children.iter_mut().find(|c| c.chunk_type == chunk_id::STRUCT) {
                        if st.payload.len() >= 28 {
                            if let Some(col) = p.color {
                                st.payload[4..8].copy_from_slice(&col);
                            }
                            if p.diffuse_texture.is_some() {
                                st.payload[12..16].copy_from_slice(&1u32.to_le_bytes());
                            }
                            if let Some(a) = p.ambient {
                                st.payload[16..20].copy_from_slice(&a.to_le_bytes());
                            }
                            if let Some(s) = p.specular {
                                st.payload[20..24].copy_from_slice(&s.to_le_bytes());
                            }
                            if let Some(d) = p.diffuse {
                                st.payload[24..28].copy_from_slice(&d.to_le_bytes());
                            }
                        }
                    }

                    // Patch or insert TEXTURE chunk
                    if p.diffuse_texture.is_some() || p.alpha_mask.is_some() {
                        if let Some(tc) = mat_children.iter_mut().find(|c| c.chunk_type == chunk_id::TEXTURE) {
                            let mut tsubs = read_child_chunks(&tc.payload)?;
                            let mut str_seen = 0usize;
                            for ts in &mut tsubs {
                                if ts.chunk_type == chunk_id::STRING {
                                    if str_seen == 0 {
                                        if let Some(ref dt) = p.diffuse_texture {
                                            ts.payload = encode_rw_string(dt);
                                        }
                                    } else if str_seen == 1 {
                                        if let Some(ref am) = p.alpha_mask {
                                            ts.payload = encode_rw_string(am);
                                        }
                                    }
                                    str_seen += 1;
                                }
                            }
                            tc.payload = write_child_chunks(&tsubs);
                        } else if let Some(ref dt) = p.diffuse_texture {
                            let mask = p.alpha_mask.as_deref().unwrap_or("");
                            let tex_chunks = vec![
                                RawChunk {
                                    chunk_type: chunk_id::STRUCT,
                                    rw_version_raw: geom_ver,
                                    payload: 0x1106u32.to_le_bytes().to_vec(),
                                },
                                RawChunk {
                                    chunk_type: chunk_id::STRING,
                                    rw_version_raw: geom_ver,
                                    payload: encode_rw_string(dt),
                                },
                                RawChunk {
                                    chunk_type: chunk_id::STRING,
                                    rw_version_raw: geom_ver,
                                    payload: encode_rw_string(mask),
                                },
                                RawChunk {
                                    chunk_type: chunk_id::EXTENSION,
                                    rw_version_raw: geom_ver,
                                    payload: Vec::new(),
                                },
                            ];
                            let insert_pos = mat_children
                                .iter()
                                .position(|c| c.chunk_type == chunk_id::EXTENSION)
                                .unwrap_or(mat_children.len());
                            mat_children.insert(
                                insert_pos,
                                RawChunk {
                                    chunk_type: chunk_id::TEXTURE,
                                    rw_version_raw: geom_ver,
                                    payload: write_child_chunks(&tex_chunks),
                                },
                            );
                        }
                    }

                    // Patch EXTENSION plugins (Specular / Reflection)
                    if p.specular_level.is_some()
                        || p.specular_texture.is_some()
                        || p.reflection_intensity.is_some()
                    {
                        if !mat_children.iter().any(|c| c.chunk_type == chunk_id::EXTENSION) {
                            mat_children.push(RawChunk {
                                chunk_type: chunk_id::EXTENSION,
                                rw_version_raw: geom_ver,
                                payload: Vec::new(),
                            });
                        }
                        if let Some(ext) = mat_children.iter_mut().find(|c| c.chunk_type == chunk_id::EXTENSION) {
                            let mut exts = read_child_chunks(&ext.payload)?;
                            if p.specular_level.is_some() || p.specular_texture.is_some() {
                                let level = p.specular_level.unwrap_or(0.6);
                                let tex_name = p.specular_texture.as_deref().unwrap_or("vehiclespecdot64");
                                let mut payload = Vec::with_capacity(28);
                                payload.extend_from_slice(&level.to_le_bytes());
                                let mut fixed = [0u8; 24];
                                let tb = tex_name.as_bytes();
                                let n = tb.len().min(23);
                                fixed[..n].copy_from_slice(&tb[..n]);
                                payload.extend_from_slice(&fixed);

                                if let Some(sp) = exts.iter_mut().find(|c| c.chunk_type == RW_GTA_SPECULAR_MAT) {
                                    sp.payload = payload;
                                } else {
                                    exts.push(RawChunk {
                                        chunk_type: RW_GTA_SPECULAR_MAT,
                                        rw_version_raw: geom_ver,
                                        payload,
                                    });
                                }
                            }
                            if let Some(refl) = p.reflection_intensity {
                                // ReflectionMaterial (24 bytes): scaleX, scaleY, transX, transY, intensity, envMapPtr(0)
                                let mut payload = Vec::with_capacity(24);
                                for f in [1.0f32, 1.0, 0.0, 0.0, refl.clamp(0.0, 1.0)] {
                                    payload.extend_from_slice(&f.to_le_bytes());
                                }
                                payload.extend_from_slice(&0u32.to_le_bytes());
                                if let Some(rm) = exts.iter_mut().find(|c| c.chunk_type == RW_GTA_REFLECTION_MAT) {
                                    rm.payload = payload;
                                } else {
                                    exts.push(RawChunk {
                                        chunk_type: RW_GTA_REFLECTION_MAT,
                                        rw_version_raw: geom_ver,
                                        payload,
                                    });
                                }
                            }
                            ext.payload = write_child_chunks(&exts);
                        }
                    }
                }

                if matched_any {
                    mc.payload = write_child_chunks(&mat_children);
                    edited_count += 1;
                }
                m_idx += 1;
            }
            gchild.payload = write_child_chunks(&ml_children);
        }
        Ok(())
    })?;

    Ok((out, edited_count))
}

// =========================================================================
// 2. PRELIGHT / NIGHT VERTEX COLORS EDITOR
// =========================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct DffVertexColorSpec {
    pub geometry_index: Option<usize>,
    /// "day" | "night" | "both"
    #[serde(default = "default_both")]
    pub channel: String,
    #[serde(default = "default_one")]
    pub brightness_mult: f32,
    pub tint_color: Option<[u8; 4]>,
    #[serde(default)]
    pub tint_strength: f32,
    pub set_uniform_color: Option<[u8; 4]>,
    /// If true, generates/overwrites night prelight from day prelight * `night_scale`.
    #[serde(default)]
    pub generate_night_from_day: bool,
    #[serde(default = "default_night_scale")]
    pub night_scale: f32,
}

fn default_both() -> String {
    "both".to_string()
}
fn default_one() -> f32 {
    1.0
}
fn default_night_scale() -> f32 {
    0.42
}

fn adjust_rgba_slice(buf: &mut [u8], spec: &DffVertexColorSpec) {
    for px in buf.chunks_exact_mut(4) {
        if let Some(u) = spec.set_uniform_color {
            px.copy_from_slice(&u);
            continue;
        }
        let mut r = (px[0] as f32) * spec.brightness_mult;
        let mut g = (px[1] as f32) * spec.brightness_mult;
        let mut b = (px[2] as f32) * spec.brightness_mult;
        if let Some(tc) = spec.tint_color {
            let ts = spec.tint_strength.clamp(0.0, 1.0);
            r = r * (1.0 - ts) + (tc[0] as f32) * ts;
            g = g * (1.0 - ts) + (tc[1] as f32) * ts;
            b = b * (1.0 - ts) + (tc[2] as f32) * ts;
        }
        px[0] = r.clamp(0.0, 255.0).round() as u8;
        px[1] = g.clamp(0.0, 255.0).round() as u8;
        px[2] = b.clamp(0.0, 255.0).round() as u8;
    }
}

pub fn patch_dff_vertex_colors(
    bytes: &[u8],
    spec: &DffVertexColorSpec,
) -> RwResult<(Vec<u8>, usize)> {
    let chan = spec.channel.trim().to_ascii_lowercase();
    let edit_day = chan == "day" || chan == "both";
    let edit_night = chan == "night" || chan == "both" || spec.generate_night_from_day;
    let mut edited_geoms = 0usize;

    let out = edit_clump_geometries(bytes, |g_idx, geom_ver, g_children| {
        if let Some(want) = spec.geometry_index {
            if want != g_idx {
                return Ok(());
            }
        }

        let Some(st) = g_children.iter_mut().find(|c| c.chunk_type == chunk_id::STRUCT) else {
            return Ok(());
        };
        if st.payload.len() < 16 {
            return Ok(());
        }
        let mut flags = u32::from_le_bytes([st.payload[0], st.payload[1], st.payload[2], st.payload[3]]);
        if (flags & GEOM_FLAG_NATIVE) != 0 {
            return Ok(());
        }
        let num_verts = u32::from_le_bytes([st.payload[8], st.payload[9], st.payload[10], st.payload[11]]) as usize;
        if num_verts == 0 {
            return Ok(());
        }

        let prelit_off = if rw_ver_num(st.rw_version_raw) < 0x34000 { 28 } else { 16 };
        let prelit_len = num_verts * 4;
        let has_prelit = (flags & GEOM_FLAG_PRELIT) != 0;

        let mut day_snapshot: Vec<u8> = if has_prelit && prelit_off + prelit_len <= st.payload.len() {
            st.payload[prelit_off..prelit_off + prelit_len].to_vec()
        } else {
            vec![200u8; prelit_len]
        };

        if edit_day {
            adjust_rgba_slice(&mut day_snapshot, spec);
            if has_prelit && prelit_off + prelit_len <= st.payload.len() {
                st.payload[prelit_off..prelit_off + prelit_len].copy_from_slice(&day_snapshot);
            } else if prelit_off <= st.payload.len() {
                flags |= GEOM_FLAG_PRELIT;
                st.payload[0..4].copy_from_slice(&flags.to_le_bytes());
                let mut rebuilt = Vec::with_capacity(st.payload.len() + prelit_len);
                rebuilt.extend_from_slice(&st.payload[..prelit_off]);
                rebuilt.extend_from_slice(&day_snapshot);
                rebuilt.extend_from_slice(&st.payload[prelit_off..]);
                st.payload = rebuilt;
            }
        }

        if edit_night {
            if !g_children.iter().any(|c| c.chunk_type == chunk_id::EXTENSION) {
                g_children.push(RawChunk {
                    chunk_type: chunk_id::EXTENSION,
                    rw_version_raw: geom_ver,
                    payload: Vec::new(),
                });
            }
            if let Some(ext) = g_children.iter_mut().find(|c| c.chunk_type == chunk_id::EXTENSION) {
                let mut exts = read_child_chunks(&ext.payload)?;
                let mut night_buf = if spec.generate_night_from_day {
                    let mut nb = day_snapshot.clone();
                    for px in nb.chunks_exact_mut(4) {
                        px[0] = ((px[0] as f32) * spec.night_scale).clamp(0.0, 255.0).round() as u8;
                        px[1] = ((px[1] as f32) * spec.night_scale).clamp(0.0, 255.0).round() as u8;
                        px[2] = ((px[2] as f32) * spec.night_scale).clamp(0.0, 255.0).round() as u8;
                    }
                    nb
                } else if let Some(evc) = exts.iter().find(|c| c.chunk_type == chunk_id::GTA_EXTRA_VERT_COL) {
                    if evc.payload.len() >= 4 + prelit_len {
                        evc.payload[4..4 + prelit_len].to_vec()
                    } else {
                        vec![120u8; prelit_len]
                    }
                } else {
                    vec![120u8; prelit_len]
                };

                if !spec.generate_night_from_day || spec.tint_color.is_some() || spec.set_uniform_color.is_some() {
                    let night_spec = if spec.generate_night_from_day {
                        DffVertexColorSpec {
                            brightness_mult: 1.0,
                            ..spec.clone()
                        }
                    } else {
                        spec.clone()
                    };
                    adjust_rgba_slice(&mut night_buf, &night_spec);
                }

                let mut payload = Vec::with_capacity(4 + prelit_len);
                payload.extend_from_slice(&1u32.to_le_bytes()); // ExtraVertColor magic non-zero flag
                payload.extend_from_slice(&night_buf);

                if let Some(evc) = exts.iter_mut().find(|c| c.chunk_type == chunk_id::GTA_EXTRA_VERT_COL) {
                    evc.payload = payload;
                } else {
                    exts.push(RawChunk {
                        chunk_type: chunk_id::GTA_EXTRA_VERT_COL,
                        rw_version_raw: geom_ver,
                        payload,
                    });
                }
                ext.payload = write_child_chunks(&exts);
            }
        }

        edited_geoms += 1;
        Ok(())
    })?;

    Ok((out, edited_geoms))
}

// =========================================================================
// 3. GEOMETRY & UV TRANSFORM EDITOR (POS, NORMALS, UVS, BOUNDING SPHERE)
// =========================================================================

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DffGeometryTransformSpec {
    pub geometry_index: Option<usize>,
    pub scale: Option<[f32; 3]>,
    pub translate: Option<[f32; 3]>,
    pub rotate_deg: Option<[f32; 3]>,
    pub uv_scale: Option<[f32; 2]>,
    pub uv_offset: Option<[f32; 2]>,
    #[serde(default)]
    pub uv_flip_u: bool,
    #[serde(default)]
    pub uv_flip_v: bool,
    #[serde(default)]
    pub recompute_normals: bool,
}

fn rotate_xyz(p: [f32; 3], deg: [f32; 3]) -> [f32; 3] {
    let (sx, cx) = deg[0].to_radians().sin_cos();
    let (sy, cy) = deg[1].to_radians().sin_cos();
    let (sz, cz) = deg[2].to_radians().sin_cos();
    // Rx
    let y1 = p[1] * cx - p[2] * sx;
    let z1 = p[1] * sx + p[2] * cx;
    let x1 = p[0];
    // Ry
    let x2 = x1 * cy + z1 * sy;
    let z2 = -x1 * sy + z1 * cy;
    let y2 = y1;
    // Rz
    [x2 * cz - y2 * sz, x2 * sz + y2 * cz, z2]
}

pub fn transform_dff_geometry(
    bytes: &[u8],
    spec: &DffGeometryTransformSpec,
) -> RwResult<(Vec<u8>, usize, usize)> {
    let mut edited_verts = 0usize;
    let mut edited_uvs = 0usize;

    let scale = spec.scale.unwrap_or([1.0, 1.0, 1.0]);
    let trans = spec.translate.unwrap_or([0.0, 0.0, 0.0]);
    let rot = spec.rotate_deg.unwrap_or([0.0, 0.0, 0.0]);
    let do_pos = spec.scale.is_some() || spec.translate.is_some() || spec.rotate_deg.is_some();
    let do_uv = spec.uv_scale.is_some() || spec.uv_offset.is_some() || spec.uv_flip_u || spec.uv_flip_v;
    let uv_sc = spec.uv_scale.unwrap_or([1.0, 1.0]);
    let uv_off = spec.uv_offset.unwrap_or([0.0, 0.0]);

    let out = edit_clump_geometries(bytes, |g_idx, _geom_ver, g_children| {
        if let Some(want) = spec.geometry_index {
            if want != g_idx {
                return Ok(());
            }
        }
        let Some(st) = g_children.iter_mut().find(|c| c.chunk_type == chunk_id::STRUCT) else {
            return Ok(());
        };
        if st.payload.len() < 16 {
            return Ok(());
        }
        let flags = u32::from_le_bytes([st.payload[0], st.payload[1], st.payload[2], st.payload[3]]);
        if (flags & GEOM_FLAG_NATIVE) != 0 {
            return Ok(());
        }
        let num_tris = u32::from_le_bytes([st.payload[4], st.payload[5], st.payload[6], st.payload[7]]) as usize;
        let num_verts = u32::from_le_bytes([st.payload[8], st.payload[9], st.payload[10], st.payload[11]]) as usize;
        let num_morphs = u32::from_le_bytes([st.payload[12], st.payload[13], st.payload[14], st.payload[15]]) as usize;
        if num_verts == 0 {
            return Ok(());
        }

        let mut off = if rw_ver_num(st.rw_version_raw) < 0x34000 { 28 } else { 16 };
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

        // UVs
        let uv_total = num_uv_sets * num_verts;
        if do_uv && off + uv_total * 8 <= st.payload.len() {
            for i in 0..uv_total {
                let p = off + i * 8;
                let mut u = f32::from_le_bytes([st.payload[p], st.payload[p + 1], st.payload[p + 2], st.payload[p + 3]]);
                let mut v = f32::from_le_bytes([st.payload[p + 4], st.payload[p + 5], st.payload[p + 6], st.payload[p + 7]]);
                if spec.uv_flip_u {
                    u = 1.0 - u;
                }
                if spec.uv_flip_v {
                    v = 1.0 - v;
                }
                u = u * uv_sc[0] + uv_off[0];
                v = v * uv_sc[1] + uv_off[1];
                st.payload[p..p + 4].copy_from_slice(&u.to_le_bytes());
                st.payload[p + 4..p + 8].copy_from_slice(&v.to_le_bytes());
                edited_uvs += 1;
            }
        }
        off += uv_total * 8;

        // Triangles (each 8 bytes: v2, v1, matId, v3)
        let tri_off = off;
        off += num_tris * 8;

        // Morph target 0: boundingSphere (16 bytes) + hasVerts (4) + hasNormals (4) + verts + normals
        if num_morphs >= 1 && off + 24 <= st.payload.len() {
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

            let mut verts_cache = Vec::with_capacity(num_verts);
            if has_verts && verts_off + num_verts * 12 <= st.payload.len() {
                let mut min_p = [f32::INFINITY; 3];
                let mut max_p = [f32::NEG_INFINITY; 3];
                for i in 0..num_verts {
                    let vp = verts_off + i * 12;
                    let mut p = [
                        f32::from_le_bytes([st.payload[vp], st.payload[vp + 1], st.payload[vp + 2], st.payload[vp + 3]]),
                        f32::from_le_bytes([st.payload[vp + 4], st.payload[vp + 5], st.payload[vp + 6], st.payload[vp + 7]]),
                        f32::from_le_bytes([st.payload[vp + 8], st.payload[vp + 9], st.payload[vp + 10], st.payload[vp + 11]]),
                    ];
                    if do_pos {
                        p = [p[0] * scale[0], p[1] * scale[1], p[2] * scale[2]];
                        p = rotate_xyz(p, rot);
                        p = [p[0] + trans[0], p[1] + trans[1], p[2] + trans[2]];
                        st.payload[vp..vp + 4].copy_from_slice(&p[0].to_le_bytes());
                        st.payload[vp + 4..vp + 8].copy_from_slice(&p[1].to_le_bytes());
                        st.payload[vp + 8..vp + 12].copy_from_slice(&p[2].to_le_bytes());
                        edited_verts += 1;
                    }
                    for a in 0..3 {
                        min_p[a] = min_p[a].min(p[a]);
                        max_p[a] = max_p[a].max(p[a]);
                    }
                    verts_cache.push(p);
                }

                if do_pos && !verts_cache.is_empty() {
                    let cx = (min_p[0] + max_p[0]) * 0.5;
                    let cy = (min_p[1] + max_p[1]) * 0.5;
                    let cz = (min_p[2] + max_p[2]) * 0.5;
                    let mut rad = 0.0f32;
                    for p in &verts_cache {
                        let d = ((p[0] - cx).powi(2) + (p[1] - cy).powi(2) + (p[2] - cz).powi(2)).sqrt();
                        if d > rad {
                            rad = d;
                        }
                    }
                    st.payload[bs_off..bs_off + 4].copy_from_slice(&cx.to_le_bytes());
                    st.payload[bs_off + 4..bs_off + 8].copy_from_slice(&cy.to_le_bytes());
                    st.payload[bs_off + 8..bs_off + 12].copy_from_slice(&cz.to_le_bytes());
                    st.payload[bs_off + 12..bs_off + 16].copy_from_slice(&rad.to_le_bytes());
                }

                // Normals
                let norm_off = verts_off + num_verts * 12;
                if has_normals && norm_off + num_verts * 12 <= st.payload.len() {
                    if spec.recompute_normals && num_tris > 0 && tri_off + num_tris * 8 <= st.payload.len() {
                        let mut acc = vec![[0.0f32; 3]; num_verts];
                        for t in 0..num_tris {
                            let tp = tri_off + t * 8;
                            let v2 = u16::from_le_bytes([st.payload[tp], st.payload[tp + 1]]) as usize;
                            let v1 = u16::from_le_bytes([st.payload[tp + 2], st.payload[tp + 3]]) as usize;
                            let v3 = u16::from_le_bytes([st.payload[tp + 6], st.payload[tp + 7]]) as usize;
                            if v1 < num_verts && v2 < num_verts && v3 < num_verts {
                                let a = verts_cache[v1];
                                let b = verts_cache[v2];
                                let c = verts_cache[v3];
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
                            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                            let np = norm_off + i * 12;
                            st.payload[np..np + 4].copy_from_slice(&(n[0] / len).to_le_bytes());
                            st.payload[np + 4..np + 8].copy_from_slice(&(n[1] / len).to_le_bytes());
                            st.payload[np + 8..np + 12].copy_from_slice(&(n[2] / len).to_le_bytes());
                        }
                    } else if spec.rotate_deg.is_some() {
                        for i in 0..num_verts {
                            let np = norm_off + i * 12;
                            let n = [
                                f32::from_le_bytes([st.payload[np], st.payload[np + 1], st.payload[np + 2], st.payload[np + 3]]),
                                f32::from_le_bytes([st.payload[np + 4], st.payload[np + 5], st.payload[np + 6], st.payload[np + 7]]),
                                f32::from_le_bytes([st.payload[np + 8], st.payload[np + 9], st.payload[np + 10], st.payload[np + 11]]),
                            ];
                            let rn = rotate_xyz(n, rot);
                            st.payload[np..np + 4].copy_from_slice(&rn[0].to_le_bytes());
                            st.payload[np + 4..np + 8].copy_from_slice(&rn[1].to_le_bytes());
                            st.payload[np + 8..np + 12].copy_from_slice(&rn[2].to_le_bytes());
                        }
                    }
                }
            }
        }

        Ok(())
    })?;

    Ok((out, edited_verts, edited_uvs))
}

// =========================================================================
// 4. 2DFX LIGHTS EDITOR (CHUNKS 0x0253F2F8)
// =========================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct Dff2dfxLightSpec {
    pub position: [f32; 3],
    #[serde(default = "default_light_color")]
    pub color: [u8; 4],
    #[serde(default = "default_far_clip")]
    pub corona_far_clip: f32,
    #[serde(default = "default_pt_range")]
    pub pointlight_range: f32,
    #[serde(default = "default_corona_size")]
    pub corona_size: f32,
    #[serde(default = "default_shadow_size")]
    pub shadow_size: f32,
    #[serde(default)]
    pub corona_show_mode: u8,
    #[serde(default)]
    pub corona_enable_reflection: u8,
    #[serde(default = "default_corona_tex")]
    pub corona_tex: String,
    #[serde(default = "default_shadow_tex")]
    pub shadow_tex: String,
}

fn default_light_color() -> [u8; 4] {
    [255, 220, 140, 255]
}
fn default_far_clip() -> f32 {
    120.0
}
fn default_pt_range() -> f32 {
    14.0
}
fn default_corona_size() -> f32 {
    1.1
}
fn default_shadow_size() -> f32 {
    4.0
}
fn default_corona_tex() -> String {
    "coronastar".to_string()
}
fn default_shadow_tex() -> String {
    "shad_exp".to_string()
}

fn encode_2dfx_light_entry(l: &Dff2dfxLightSpec) -> Vec<u8> {
    // GTA SA 2DFX entry header (20 bytes): pos(12) + type(4=0) + dataSize(4=80)
    // Light payload (80 bytes — standard GTA SA PC 2DFX Light)
    let mut data = Vec::with_capacity(80);
    data.extend_from_slice(&l.color); // 4
    data.extend_from_slice(&l.corona_far_clip.to_le_bytes()); // 8
    data.extend_from_slice(&l.pointlight_range.to_le_bytes()); // 12
    data.extend_from_slice(&l.corona_size.to_le_bytes()); // 16
    data.extend_from_slice(&l.shadow_size.to_le_bytes()); // 20
    data.push(l.corona_show_mode); // 21
    data.push(l.corona_enable_reflection); // 22
    data.push(0); // corona_flare_type // 23
    data.push(128); // shadow_color_multiplier // 24
    data.push(0); // flags1 // 25
    let mut ctex = [0u8; 24];
    let cb = l.corona_tex.as_bytes();
    ctex[..cb.len().min(23)].copy_from_slice(&cb[..cb.len().min(23)]);
    data.extend_from_slice(&ctex); // 49
    let mut stex = [0u8; 24];
    let sb = l.shadow_tex.as_bytes();
    stex[..sb.len().min(23)].copy_from_slice(&sb[..sb.len().min(23)]);
    data.extend_from_slice(&stex); // 73
    data.push(0); // shadow_z_distance // 74
    data.push(0); // flags2 // 75
    data.extend_from_slice(&[0u8; 5]); // padding to 80 bytes

    let mut entry = Vec::with_capacity(20 + data.len());
    for f in l.position {
        entry.extend_from_slice(&f.to_le_bytes());
    }
    entry.extend_from_slice(&0u32.to_le_bytes()); // effectType = 0 (Light)
    entry.extend_from_slice(&(data.len() as u32).to_le_bytes());
    entry.extend_from_slice(&data);
    entry
}

pub fn patch_dff_2dfx(
    bytes: &[u8],
    geometry_index: usize,
    clear_existing: bool,
    add_lights: &[Dff2dfxLightSpec],
) -> RwResult<(Vec<u8>, usize)> {
    let mut final_count = 0usize;
    let mut found_geom = false;

    let out = edit_clump_geometries(bytes, |g_idx, geom_ver, g_children| {
        if g_idx != geometry_index {
            return Ok(());
        }
        found_geom = true;
        if !g_children.iter().any(|c| c.chunk_type == chunk_id::EXTENSION) {
            g_children.push(RawChunk {
                chunk_type: chunk_id::EXTENSION,
                rw_version_raw: geom_ver,
                payload: Vec::new(),
            });
        }
        if let Some(ext) = g_children.iter_mut().find(|c| c.chunk_type == chunk_id::EXTENSION) {
            let mut exts = read_child_chunks(&ext.payload)?;
            let mut existing_count = 0u32;
            let mut existing_raw_entries = Vec::new();
            if !clear_existing {
                if let Some(cur) = exts.iter().find(|c| c.chunk_type == chunk_id::GTA_2DFX) {
                    if cur.payload.len() >= 4 {
                        existing_count = u32::from_le_bytes([
                            cur.payload[0],
                            cur.payload[1],
                            cur.payload[2],
                            cur.payload[3],
                        ]);
                        existing_raw_entries.extend_from_slice(&cur.payload[4..]);
                    }
                }
            }

            let new_total = existing_count as usize + add_lights.len();
            final_count = new_total;

            if new_total == 0 {
                exts.retain(|c| c.chunk_type != chunk_id::GTA_2DFX);
            } else {
                let mut payload = Vec::with_capacity(4 + existing_raw_entries.len() + add_lights.len() * 100);
                payload.extend_from_slice(&(new_total as u32).to_le_bytes());
                payload.extend_from_slice(&existing_raw_entries);
                for l in add_lights {
                    payload.extend_from_slice(&encode_2dfx_light_entry(l));
                }
                if let Some(cur) = exts.iter_mut().find(|c| c.chunk_type == chunk_id::GTA_2DFX) {
                    cur.payload = payload;
                } else {
                    exts.push(RawChunk {
                        chunk_type: chunk_id::GTA_2DFX,
                        rw_version_raw: geom_ver,
                        payload,
                    });
                }
            }
            ext.payload = write_child_chunks(&exts);
        }
        Ok(())
    })?;

    if !found_geom {
        return Err(RwError::InvalidFormat(format!(
            "Geometria índice {geometry_index} não encontrada no DFF."
        )));
    }
    Ok((out, final_count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dff::parse_dff;
    use crate::dff_inspect::inspect_dff;

    fn make_test_dff() -> Vec<u8> {
        let ver = RwVersion::GTASA_PC.to_raw();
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
                    sw.write_u32(1);
                    for f in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0] {
                        sw.write_bytes(&f.to_le_bytes());
                    }
                    sw.write_i32(-1);
                    sw.write_u32(0);
                    Ok(())
                })?;
                flw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))?;
                Ok(())
            })?;
            cw.write_chunk(chunk_id::GEOMETRY_LIST, ver, |glw| {
                glw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(1);
                    Ok(())
                })?;
                glw.write_chunk(chunk_id::GEOMETRY, ver, |gw| {
                    gw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                        sw.write_u32(GEOM_FLAG_POSITIONS | GEOM_FLAG_TEXTURED | GEOM_FLAG_PRELIT | (1 << 16));
                        sw.write_u32(1); // 1 tri
                        sw.write_u32(3); // 3 verts
                        sw.write_u32(1); // 1 morph
                        // 3 prelit colors
                        for _ in 0..3 {
                            sw.write_bytes(&[200, 200, 200, 255]);
                        }
                        // 3 UVs
                        for f in [0.0f32, 0.0, 1.0, 0.0, 0.5, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        // 1 tri (v2=1, v1=0, mat=0, v3=2)
                        for u in [1u16, 0, 0, 2] {
                            sw.write_bytes(&u.to_le_bytes());
                        }
                        // Morph 0: bounding sphere (0,0,0,1), hasVerts=1, hasNormals=0
                        for f in [0.0f32, 0.0, 0.0, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_u32(1);
                        sw.write_u32(0);
                        // 3 vertices
                        for f in [0.0f32, 0.0, 0.0, 2.0, 0.0, 0.0, 1.0, 2.0, 0.0] {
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
                                sw.write_bytes(&[255, 255, 255, 255]);
                                sw.write_u32(0);
                                sw.write_u32(1);
                                for f in [1.0f32, 0.0, 1.0] {
                                    sw.write_bytes(&f.to_le_bytes());
                                }
                                Ok(())
                            })?;
                            mw.write_chunk(chunk_id::TEXTURE, ver, |tw| {
                                tw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                                    sw.write_u32(0x1106);
                                    Ok(())
                                })?;
                                tw.write_chunk(chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(&encode_rw_string("old_wall"));
                                    Ok(())
                                })?;
                                tw.write_chunk(chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(&encode_rw_string(""));
                                    Ok(())
                                })?;
                                Ok(())
                            })?;
                            mw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))?;
                            Ok(())
                        })?;
                        Ok(())
                    })?;
                    gw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))?;
                    Ok(())
                })?;
                Ok(())
            })?;
            Ok(())
        })
        .unwrap();
        w.into_bytes()
    }

    #[test]
    fn dff_surgical_edits_round_trip_cleanly() {
        let base = make_test_dff();

        // 1. Material rename + color + specular
        let (b1, cnt) = patch_dff_materials(
            &base,
            &[DffMaterialPatch {
                match_texture: Some("old_wall".into()),
                diffuse_texture: Some("cyber_neon_wall_hd".into()),
                color: Some([60, 255, 0, 255]),
                specular_level: Some(0.85),
                specular_texture: Some("vehiclespecdot64".into()),
                reflection_intensity: Some(0.4),
                ..Default::default()
            }],
        )
        .unwrap();
        assert_eq!(cnt, 1);
        let insp = inspect_dff(&b1).unwrap();
        assert_eq!(insp.diffuse_textures, vec!["cyber_neon_wall_hd"]);
        assert_eq!(insp.env_spec_textures, vec!["vehiclespecdot64"]);

        // 2. Day & Night Vertex Colors
        let (b2, g_cnt) = patch_dff_vertex_colors(
            &b1,
            &DffVertexColorSpec {
                geometry_index: None,
                channel: "both".into(),
                brightness_mult: 0.9,
                tint_color: Some([168, 85, 247, 255]),
                tint_strength: 0.5,
                set_uniform_color: None,
                generate_night_from_day: true,
                night_scale: 0.4,
            },
        )
        .unwrap();
        assert_eq!(g_cnt, 1);
        let insp2 = inspect_dff(&b2).unwrap();
        assert!(insp2.has_night_vert_colors);

        // 3. Geometry scale + UV tiling
        let (b3, v_cnt, uv_cnt) = transform_dff_geometry(
            &b2,
            &DffGeometryTransformSpec {
                scale: Some([2.0, 2.0, 2.0]),
                uv_scale: Some([2.0, 2.0]),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(v_cnt, 3);
        assert_eq!(uv_cnt, 3);
        let clump = parse_dff(&b3).unwrap();
        assert!((clump.geometries[0].positions[3] - 4.0).abs() < 1e-4);

        // 4. Add 2DFX neon light
        let (b4, l_cnt) = patch_dff_2dfx(
            &b3,
            0,
            false,
            &[Dff2dfxLightSpec {
                position: [1.0, 1.0, 2.5],
                color: [0, 255, 220, 255],
                corona_far_clip: 100.0,
                pointlight_range: 18.0,
                corona_size: 1.4,
                shadow_size: 5.0,
                corona_show_mode: 0,
                corona_enable_reflection: 1,
                corona_tex: "coronastar".into(),
                shadow_tex: "shad_exp".into(),
            }],
        )
        .unwrap();
        assert_eq!(l_cnt, 1);
        let insp4 = inspect_dff(&b4).unwrap();
        assert!(insp4.has_2dfx);
    }
}
