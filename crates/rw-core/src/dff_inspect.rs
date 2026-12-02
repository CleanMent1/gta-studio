use crate::error::{RwError, RwResult};
use crate::stream::{chunk_id, RwReader};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const RW_MAT_FX_PLG: u32 = 0x0120;
const RW_GTA_SPECULAR_MAT: u32 = 0x0253_F2F6;
const RW_GTA_REFLECTION_MAT: u32 = 0x0253_F2FC;

// Geometry flags (RenderWare RpGeometryFlag)
const GEOM_FLAG_TEXTURED: u32 = 0x0000_0004;
const GEOM_FLAG_PRELIT: u32 = 0x0000_0008;
const GEOM_FLAG_NORMALS: u32 = 0x0000_0010;
const GEOM_FLAG_TEXTURED2: u32 = 0x0000_0080;
const GEOM_FLAG_NATIVE: u32 = 0x0100_0000;

/// Summary of texture references and RenderWare extensions found in a `.dff` clump.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DffInspection {
    pub rw_version: String,
    pub rw_version_hex: String,
    pub frame_count: usize,
    pub geometry_count: usize,
    pub total_vertices: u32,
    pub total_triangles: u32,
    pub diffuse_textures: Vec<String>,
    pub alpha_masks: Vec<String>,
    pub env_spec_textures: Vec<String>,
    pub has_skin_plg: bool,
    pub has_hanim_plg: bool,
    pub has_night_vert_colors: bool,
    pub has_2dfx: bool,
    pub has_embedded_col: bool,
}

fn read_rw_string_chunk(reader: &mut RwReader<'_>) -> RwResult<String> {
    let hdr = reader.expect_chunk(chunk_id::STRING)?;
    let slice = reader.read_chunk_slice(hdr.chunk_size, true)?;
    let nul = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    Ok(String::from_utf8_lossy(&slice[..nul]).into_owned())
}

fn read_texture_chunk(
    slice: &[u8],
    diffuse_out: &mut Vec<String>,
    alpha_out: &mut Vec<String>,
    seen_diff: &mut HashSet<String>,
    seen_alpha: &mut HashSet<String>,
) {
    let mut r = RwReader::new(slice);
    // STRUCT (4 bytes filter/flags)
    if let Ok(sh) = r.expect_chunk(chunk_id::STRUCT) {
        let _ = r.read_chunk_slice(sh.chunk_size, true);
    }
    // Diffuse name STRING
    if let Ok(name) = read_rw_string_chunk(&mut r) {
        let trimmed = name.trim();
        if !trimmed.is_empty() && seen_diff.insert(trimmed.to_ascii_lowercase()) {
            diffuse_out.push(trimmed.to_string());
        }
    }
    // Alpha mask name STRING
    if let Ok(mask) = read_rw_string_chunk(&mut r) {
        let trimmed = mask.trim();
        if !trimmed.is_empty() && seen_alpha.insert(trimmed.to_ascii_lowercase()) {
            alpha_out.push(trimmed.to_string());
        }
    }
}

fn inspect_material(
    slice: &[u8],
    info: &mut DffInspection,
    seen_diff: &mut HashSet<String>,
    seen_alpha: &mut HashSet<String>,
    seen_spec: &mut HashSet<String>,
) {
    let mut r = RwReader::new(slice);
    let mut is_textured = false;
    if let Ok(sh) = r.expect_chunk(chunk_id::STRUCT) {
        if let Ok(sb) = r.read_chunk_slice(sh.chunk_size, true) {
            if sb.len() >= 16 {
                let textured = u32::from_le_bytes([sb[12], sb[13], sb[14], sb[15]]);
                is_textured = textured != 0;
            }
        }
    }

    while r.remaining() >= 12 {
        let Ok(hdr) = r.read_chunk_header() else {
            break;
        };
        let Ok(body) = r.read_chunk_slice(hdr.chunk_size, true) else {
            break;
        };
        match hdr.chunk_type {
            chunk_id::TEXTURE if is_textured => {
                read_texture_chunk(
                    body,
                    &mut info.diffuse_textures,
                    &mut info.alpha_masks,
                    seen_diff,
                    seen_alpha,
                );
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
                    match eh.chunk_type {
                        // Rockstar GTA SA Specular Material (0x0253F2F6): f32 level + 24-byte ASCII tex name
                        RW_GTA_SPECULAR_MAT => {
                            if eb.len() >= 28 {
                                let name_slice = &eb[4..28];
                                let nul = name_slice
                                    .iter()
                                    .position(|&b| b == 0)
                                    .unwrap_or(name_slice.len());
                                let name = String::from_utf8_lossy(&name_slice[..nul])
                                    .trim()
                                    .to_string();
                                if !name.is_empty() && seen_spec.insert(name.to_ascii_lowercase()) {
                                    info.env_spec_textures.push(name);
                                }
                            }
                        }
                        // RenderWare MatFX PLG (0x0120) can embed Environment / Dual / Bump Texture chunks
                        RW_MAT_FX_PLG => {
                            // Scan for embedded TEXTURE chunks inside MatFX payload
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
                                    let mut tmp_diff = Vec::new();
                                    let mut tmp_alpha = Vec::new();
                                    let mut dummy_d = HashSet::new();
                                    let mut dummy_a = HashSet::new();
                                    read_texture_chunk(
                                        &eb[pos + 12..pos + 12 + csz],
                                        &mut tmp_diff,
                                        &mut tmp_alpha,
                                        &mut dummy_d,
                                        &mut dummy_a,
                                    );
                                    for t in tmp_diff {
                                        if seen_spec.insert(t.to_ascii_lowercase()) {
                                            info.env_spec_textures.push(t);
                                        }
                                    }
                                    pos += 12 + csz;
                                } else {
                                    pos += 4;
                                }
                            }
                        }
                        RW_GTA_REFLECTION_MAT => {
                            // Reflection material plugin doesn't carry a texture name directly, but indicates envmap
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

/// Inspect a `.dff` RenderWare Clump for all referenced textures (diffuse, alpha mask, and specular/envmap!)
/// plus geometry & plugin metadata.
pub fn inspect_dff(bytes: &[u8]) -> RwResult<DffInspection> {
    let mut r = RwReader::new(bytes);
    let clump_hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let clump_slice = r.read_chunk_slice(clump_hdr.chunk_size, true)?;
    let mut cr = RwReader::new(clump_slice);

    let rw_ver = clump_hdr.rw_version();
    let mut info = DffInspection {
        rw_version: rw_ver.display_string(),
        rw_version_hex: format!("0x{:08X}", clump_hdr.rw_version_raw),
        ..Default::default()
    };

    let mut seen_diff = HashSet::new();
    let mut seen_alpha = HashSet::new();
    let mut seen_spec = HashSet::new();

    while cr.remaining() >= 12 {
        let Ok(hdr) = cr.read_chunk_header() else {
            break;
        };
        let Ok(body) = cr.read_chunk_slice(hdr.chunk_size, true) else {
            break;
        };

        match hdr.chunk_type {
            chunk_id::FRAME_LIST => {
                let mut fr = RwReader::new(body);
                if let Ok(sh) = fr.expect_chunk(chunk_id::STRUCT) {
                    if let Ok(sb) = fr.read_chunk_slice(sh.chunk_size, true) {
                        if sb.len() >= 4 {
                            info.frame_count =
                                u32::from_le_bytes([sb[0], sb[1], sb[2], sb[3]]) as usize;
                        }
                    }
                }
                while fr.remaining() >= 12 {
                    let Ok(eh) = fr.read_chunk_header() else {
                        break;
                    };
                    let Ok(eb) = fr.read_chunk_slice(eh.chunk_size, true) else {
                        break;
                    };
                    if eh.chunk_type == chunk_id::EXTENSION {
                        let mut er = RwReader::new(eb);
                        while er.remaining() >= 12 {
                            let Ok(sub) = er.read_chunk_header() else {
                                break;
                            };
                            let _ = er.read_chunk_slice(sub.chunk_size, true);
                            if sub.chunk_type == chunk_id::HANIM_PLG {
                                info.has_hanim_plg = true;
                            }
                        }
                    }
                }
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
                    if gh.chunk_type != chunk_id::GEOMETRY {
                        continue;
                    }
                    info.geometry_count += 1;
                    let mut gr = RwReader::new(gb);
                    while gr.remaining() >= 12 {
                        let Ok(sub) = gr.read_chunk_header() else {
                            break;
                        };
                        let Ok(sb) = gr.read_chunk_slice(sub.chunk_size, true) else {
                            break;
                        };
                        match sub.chunk_type {
                            chunk_id::STRUCT => {
                                if sb.len() >= 16 {
                                    let num_tris =
                                        u32::from_le_bytes([sb[4], sb[5], sb[6], sb[7]]);
                                    let num_verts =
                                        u32::from_le_bytes([sb[8], sb[9], sb[10], sb[11]]);
                                    info.total_triangles += num_tris;
                                    info.total_vertices += num_verts;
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
                                        inspect_material(
                                            mb,
                                            &mut info,
                                            &mut seen_diff,
                                            &mut seen_alpha,
                                            &mut seen_spec,
                                        );
                                    }
                                }
                            }
                            chunk_id::EXTENSION => {
                                let mut er = RwReader::new(sb);
                                while er.remaining() >= 12 {
                                    let Ok(eh) = er.read_chunk_header() else {
                                        break;
                                    };
                                    let _ = er.read_chunk_slice(eh.chunk_size, true);
                                    match eh.chunk_type {
                                        chunk_id::SKIN_PLG => info.has_skin_plg = true,
                                        chunk_id::GTA_EXTRA_VERT_COL => {
                                            info.has_night_vert_colors = true
                                        }
                                        chunk_id::GTA_2DFX => info.has_2dfx = true,
                                        _ => {}
                                    }
                                }
                            }
                            _ => {}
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
                    let _ = er.read_chunk_slice(eh.chunk_size, true);
                    if eh.chunk_type == chunk_id::GTA_COLLISION_MODEL {
                        info.has_embedded_col = true;
                    }
                }
            }
            _ => {}
        }
    }

    Ok(info)
}

/// Flip V texture coordinates (`v = 1.0 - v`) across every Geometry inside a `.dff` file in-place
/// (TXD Workshop's `UV Flip` utility — preserves all other chunks byte-for-byte!).
pub fn flip_dff_uvs(bytes: &[u8]) -> RwResult<(Vec<u8>, usize)> {
    let mut out = bytes.to_vec();
    let mut flipped_uvs = 0usize;

    if out.len() < 12 {
        return Err(RwError::UnexpectedEof {
            offset: 0,
            needed: 12,
            remaining: out.len(),
        });
    }

    let clump_type = u32::from_le_bytes([out[0], out[1], out[2], out[3]]);
    if clump_type != chunk_id::CLUMP {
        return Err(RwError::UnexpectedChunk {
            offset: 0,
            expected: chunk_id::CLUMP,
            actual: clump_type,
        });
    }
    let clump_size = u32::from_le_bytes([out[4], out[5], out[6], out[7]]) as usize;
    let clump_end = (12 + clump_size).min(out.len());
    let mut pos = 12usize;

    while pos + 12 <= clump_end {
        let ctype = u32::from_le_bytes([out[pos], out[pos + 1], out[pos + 2], out[pos + 3]]);
        let csize = u32::from_le_bytes([out[pos + 4], out[pos + 5], out[pos + 6], out[pos + 7]]) as usize;
        let body_start = pos + 12;
        let body_end = (body_start + csize).min(clump_end);

        if ctype == chunk_id::GEOMETRY_LIST {
            let mut gpos = body_start;
            while gpos + 12 <= body_end {
                let gtype =
                    u32::from_le_bytes([out[gpos], out[gpos + 1], out[gpos + 2], out[gpos + 3]]);
                let gsize = u32::from_le_bytes([
                    out[gpos + 4],
                    out[gpos + 5],
                    out[gpos + 6],
                    out[gpos + 7],
                ]) as usize;
                let g_start = gpos + 12;
                let g_end = (g_start + gsize).min(body_end);

                if gtype == chunk_id::GEOMETRY && g_start + 12 <= g_end {
                    let stype = u32::from_le_bytes([
                        out[g_start],
                        out[g_start + 1],
                        out[g_start + 2],
                        out[g_start + 3],
                    ]);
                    let ssize = u32::from_le_bytes([
                        out[g_start + 4],
                        out[g_start + 5],
                        out[g_start + 6],
                        out[g_start + 7],
                    ]) as usize;
                    let sver_raw = u32::from_le_bytes([
                        out[g_start + 8],
                        out[g_start + 9],
                        out[g_start + 10],
                        out[g_start + 11],
                    ]);
                    let s_start = g_start + 12;
                    let s_end = (s_start + ssize).min(g_end);

                    if stype == chunk_id::STRUCT && s_start + 16 <= s_end {
                        let flags = u32::from_le_bytes([
                            out[s_start],
                            out[s_start + 1],
                            out[s_start + 2],
                            out[s_start + 3],
                        ]);
                        let num_verts = u32::from_le_bytes([
                            out[s_start + 8],
                            out[s_start + 9],
                            out[s_start + 10],
                            out[s_start + 11],
                        ]) as usize;

                        let rw_ver = crate::version::RwVersion::from_raw(sver_raw);
                        let ver_num = ((rw_ver.major as u32) << 16)
                            | ((rw_ver.minor as u32) << 12)
                            | ((rw_ver.revision as u32) << 8)
                            | (rw_ver.binary_revision as u32);

                        let mut off = s_start + 16;
                        // Pre-3.4.0.0 geometries include 3 surface property floats (ambient, specular, diffuse)
                        if ver_num < 0x34000 {
                            off += 12;
                        }
                        if (flags & GEOM_FLAG_NATIVE) == 0 {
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
                            let uv_total = num_uv_sets * num_verts;
                            if off + uv_total * 8 <= s_end {
                                for i in 0..uv_total {
                                    let v_off = off + i * 8 + 4;
                                    let v = f32::from_le_bytes([
                                        out[v_off],
                                        out[v_off + 1],
                                        out[v_off + 2],
                                        out[v_off + 3],
                                    ]);
                                    let flipped = 1.0f32 - v;
                                    out[v_off..v_off + 4].copy_from_slice(&flipped.to_le_bytes());
                                    flipped_uvs += 1;
                                }
                            }
                            let _ = GEOM_FLAG_NORMALS;
                        }
                    }
                }
                gpos = g_end;
            }
        }
        pos = body_end;
    }

    Ok((out, flipped_uvs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::RwWriter;
    use crate::version::RwVersion;

    #[test]
    fn inspect_and_flip_synthetic_dff() {
        let ver = RwVersion::GTASA_PC.to_raw();
        let mut w = RwWriter::new();
        w.write_chunk(chunk_id::CLUMP, ver, |cw| {
            cw.write_chunk(chunk_id::GEOMETRY_LIST, ver, |glw| {
                glw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(1);
                    Ok(())
                })?;
                glw.write_chunk(chunk_id::GEOMETRY, ver, |gw| {
                    gw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                        // flags: TEXTURED | 1 UV set
                        sw.write_u32(GEOM_FLAG_TEXTURED | (1 << 16));
                        sw.write_u32(0); // tris
                        sw.write_u32(2); // verts
                        sw.write_u32(1); // morph targets
                        // 2 UV pairs: (0.25, 0.2), (0.75, 0.9)
                        for f in [0.25f32, 0.2, 0.75, 0.9] {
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
                                sw.write_u32(0); // flags
                                sw.write_u32(0xFFFF_FFFF); // color
                                sw.write_u32(0); // unused
                                sw.write_u32(1); // is_textured = true
                                sw.write_bytes(&1.0f32.to_le_bytes());
                                sw.write_bytes(&1.0f32.to_le_bytes());
                                sw.write_bytes(&1.0f32.to_le_bytes());
                                Ok(())
                            })?;
                            mw.write_chunk(chunk_id::TEXTURE, ver, |tw| {
                                tw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                                    sw.write_u32(0x1106);
                                    Ok(())
                                })?;
                                tw.write_chunk(chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(b"vehiclegrunge256\0\0\0\0");
                                    Ok(())
                                })?;
                                tw.write_chunk(chunk_id::STRING, ver, |sw| {
                                    sw.write_bytes(b"vehiclegrunge256a\0\0\0");
                                    Ok(())
                                })?;
                                Ok(())
                            })?;
                            mw.write_chunk(chunk_id::EXTENSION, ver, |ew| {
                                ew.write_chunk(RW_GTA_SPECULAR_MAT, ver, |sw| {
                                    sw.write_bytes(&0.5f32.to_le_bytes());
                                    sw.write_fixed_cstr("vehiclespecdot64", 24);
                                    Ok(())
                                })?;
                                Ok(())
                            })?;
                            Ok(())
                        })?;
                        Ok(())
                    })?;
                    Ok(())
                })?;
                Ok(())
            })?;
            Ok(())
        })
        .unwrap();

        let bytes = w.into_bytes();
        let info = inspect_dff(&bytes).unwrap();
        assert_eq!(info.geometry_count, 1);
        assert_eq!(info.total_vertices, 2);
        assert_eq!(info.diffuse_textures, vec!["vehiclegrunge256"]);
        assert_eq!(info.alpha_masks, vec!["vehiclegrunge256a"]);
        assert_eq!(info.env_spec_textures, vec!["vehiclespecdot64"]);

        let (flipped, count) = flip_dff_uvs(&bytes).unwrap();
        assert_eq!(count, 2);
        let (flipped_twice, _) = flip_dff_uvs(&flipped).unwrap();
        assert_eq!(flipped_twice.len(), bytes.len());
    }
}
