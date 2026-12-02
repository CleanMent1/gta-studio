//! AI-First 3D `.DFF` & `.COL` Surgical Editor, UV Visualizer & 3D Preview Service (Phases 3 & 4).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use image::{imageops::FilterType, Rgba, RgbaImage};
use rw_core::{
    parse_dff, patch_dff_2dfx, patch_dff_materials, patch_dff_vertex_colors,
    transform_dff_geometry, Dff2dfxLightSpec, DffGeometryTransformSpec, DffMaterialPatch,
    DffVertexColorSpec,
};
use serde_json::{json, Value};

use crate::director_service::director_bridge_call;
use crate::history::{make_file_target, record_change};
use crate::img_txd_service::{encode_rgba_png, load_txd_from_source};
use crate::modloader::{display_rel, ensure_backup, modloader_mod_root, write_modloader_file, SaveTarget};
use crate::workspace::EngineSession;

fn load_dff_bytes(session: &EngineSession, dff_source: &str) -> Result<(Vec<u8>, String, String), String> {
    let name = if dff_source.to_ascii_lowercase().ends_with(".dff") || Path::new(dff_source).is_file() {
        dff_source.to_string()
    } else {
        format!("{dff_source}.dff")
    };
    let (bytes, resolved) = session.find_entry_bytes(&name)?;
    let file_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("model.dff")
        .to_string();
    Ok((bytes, resolved, file_name))
}

fn save_dff_bytes(
    session: &EngineSession,
    bytes: &[u8],
    dff_source: &str,
    file_name: &str,
    output_path: Option<&Path>,
    target: &SaveTarget,
    summary: String,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta está desabilitada nesta sessão. Use save_mode='modloader'.".to_string());
    }
    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let root = session.require_gta_root()?;
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = ml_root.join(file_name);
            let rel = write_modloader_file(root, &dest, bytes)?;
            record_change(
                Some(root),
                "dff",
                "Editar DFF no ModLoader (MCP)",
                summary,
                None,
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(rel)
        }
        SaveTarget::Direct => {
            let direct_p = output_path.map(|p| p.to_path_buf()).or_else(|| {
                let p = Path::new(dff_source);
                if p.is_file() { Some(p.to_path_buf()) } else { None }
            });
            let dest = direct_p.ok_or_else(|| {
                "Para save_mode='direct' em DFF, informe `output_path` ou abra um arquivo .dff em disco.".to_string()
            })?;
            let _ = ensure_backup(&dest)?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Falha ao criar pasta {}: {e}", parent.display()))?;
            }
            fs::write(&dest, bytes)
                .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
            let shown = session
                .gta_root
                .as_deref()
                .map(|r| display_rel(r, &dest))
                .unwrap_or_else(|| dest.display().to_string());
            record_change(
                session.gta_root.as_deref(),
                "dff",
                "Editar DFF Direto (MCP)",
                summary,
                None,
                false,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(shown)
        }
    }
}

// =========================================================================
// 1. UV MAP WIREFRAME + TEXTURE OVERLAY RENDERER (MULTIMODAL)
// =========================================================================

fn draw_line_rgba(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, col: [u8; 4]) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut cx = x0;
    let mut cy = y0;
    for _ in 0..4096 {
        if cx >= 0 && cx < w && cy >= 0 && cy < h {
            let p = img.get_pixel_mut(cx as u32, cy as u32);
            let a = col[3] as f32 / 255.0;
            for c in 0..3 {
                p.0[c] = ((p.0[c] as f32) * (1.0 - a) + (col[c] as f32) * a).round() as u8;
            }
            p.0[3] = 255;
        }
        if cx == x1 && cy == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            cx += sx;
        }
        if e2 <= dx {
            err += dx;
            cy += sy;
        }
    }
}

pub fn dff_render_uv_map(
    session: &EngineSession,
    dff_source: &str,
    geometry_index: Option<usize>,
    material_index: Option<usize>,
    texture_filter: Option<&str>,
    size: u32,
    overlay_txd: bool,
    txd_source_override: Option<&str>,
    output_png_path: Option<&Path>,
) -> Result<(Vec<u8>, Value), String> {
    let (bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let clump = parse_dff(&bytes).map_err(|e| format!("Falha ao decodificar DFF '{resolved}': {e}"))?;
    let sz = size.clamp(256, 1024);

    let mut canvas = RgbaImage::from_pixel(sz, sz, Rgba([16, 18, 24, 255]));
    // Subtle 8x8 UV reference grid
    for i in 1..8 {
        let pos = ((i as u32) * sz / 8) as i32;
        draw_line_rgba(&mut canvas, pos, 0, pos, sz as i32 - 1, [45, 52, 66, 200]);
        draw_line_rgba(&mut canvas, 0, pos, sz as i32 - 1, pos, [45, 52, 66, 200]);
    }

    // Identify target diffuse texture for background overlay
    let target_tex_name: Option<String> = texture_filter.map(|s| s.to_string()).or_else(|| {
        let g = clump.geometries.get(geometry_index.unwrap_or(0))?;
        let m = g.materials.get(material_index.unwrap_or(0))?;
        m.diffuse_texture.clone()
    });

    let mut bg_texture_loaded: Option<String> = None;
    if overlay_txd {
        if let Some(ref want_tex) = target_tex_name {
            let stem = Path::new(&file_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let txd_base = txd_source_override
                .map(|s| s.to_string())
                .or_else(|| {
                    session
                        .catalog
                        .models
                        .iter()
                        .find(|m| m.model_name.eq_ignore_ascii_case(&stem))
                        .map(|m| m.txd_name.clone())
                })
                .unwrap_or(stem);

            let rel = session.resolve_txd_relations(&txd_base);
            let mut candidates = vec![txd_base];
            for p in rel.parent_chain {
                if !candidates.iter().any(|c| c.eq_ignore_ascii_case(&p)) {
                    candidates.push(p);
                }
            }
            'outer: for txd_cand in candidates {
                if let Ok((dict, _, _)) = load_txd_from_source(session, &txd_cand) {
                    if let Some(tex) = dict.textures.iter().find(|t| t.name.eq_ignore_ascii_case(want_tex)) {
                        if let Some(m0) = tex.mipmaps.first() {
                            if let Some(img) = RgbaImage::from_raw(m0.width, m0.height, m0.rgba.clone()) {
                                let resized = image::imageops::resize(&img, sz, sz, FilterType::Triangle);
                                canvas = resized;
                                bg_texture_loaded = Some(format!("{txd_cand}/{}", tex.name));
                                break 'outer;
                            }
                        }
                    }
                }
            }
        }
    }

    let palette: [[u8; 4]; 6] = [
        [34, 211, 238, 220],  // cyan
        [250, 204, 21, 220],  // yellow
        [244, 114, 182, 220], // pink
        [74, 222, 128, 220],  // green
        [251, 146, 60, 220],  // orange
        [167, 139, 250, 220], // purple
    ];

    let mut drawn_tris = 0usize;
    let mut materials_report = Vec::new();
    let tex_q = texture_filter.map(|s| s.trim().to_ascii_lowercase());

    for (gi, g) in clump.geometries.iter().enumerate() {
        if let Some(want_g) = geometry_index {
            if gi != want_g {
                continue;
            }
        }
        if g.uvs.len() < 2 {
            continue;
        }
        for split in &g.splits {
            if let Some(want_m) = material_index {
                if split.material_index != want_m {
                    continue;
                }
            }
            let mat = g.materials.get(split.material_index);
            let mat_tex = mat
                .and_then(|m| m.diffuse_texture.as_deref())
                .unwrap_or("");
            if let Some(ref q) = tex_q {
                if !q.is_empty() && !mat_tex.to_ascii_lowercase().contains(q) {
                    continue;
                }
            }

            let col = palette[(split.material_index + gi) % palette.len()];
            let mut u_min = f32::INFINITY;
            let mut u_max = f32::NEG_INFINITY;
            let mut v_min = f32::INFINITY;
            let mut v_max = f32::NEG_INFINITY;
            let mut tris_here = 0usize;

            for tri in split.indices.chunks_exact(3) {
                let mut pts = [(0i32, 0i32); 3];
                let mut ok = true;
                for (k, &vi) in tri.iter().enumerate() {
                    let ui = (vi as usize) * 2;
                    if ui + 1 >= g.uvs.len() {
                        ok = false;
                        break;
                    }
                    let u = g.uvs[ui];
                    let v = g.uvs[ui + 1];
                    u_min = u_min.min(u);
                    u_max = u_max.max(u);
                    v_min = v_min.min(v);
                    v_max = v_max.max(v);
                    let wu = u.rem_euclid(1.0);
                    let wv = v.rem_euclid(1.0);
                    pts[k] = (
                        (wu * (sz - 1) as f32).round() as i32,
                        (wv * (sz - 1) as f32).round() as i32,
                    );
                }
                if ok {
                    draw_line_rgba(&mut canvas, pts[0].0, pts[0].1, pts[1].0, pts[1].1, col);
                    draw_line_rgba(&mut canvas, pts[1].0, pts[1].1, pts[2].0, pts[2].1, col);
                    draw_line_rgba(&mut canvas, pts[2].0, pts[2].1, pts[0].0, pts[0].1, col);
                    tris_here += 1;
                    drawn_tris += 1;
                }
            }

            if tris_here > 0 {
                materials_report.push(json!({
                    "geometry_index": gi,
                    "material_index": split.material_index,
                    "diffuse_texture": mat_tex,
                    "triangles": tris_here,
                    "uv_bounds": { "u_min": u_min, "u_max": u_max, "v_min": v_min, "v_max": v_max }
                }));
            }
        }
    }

    let png = encode_rgba_png(canvas.as_raw(), sz, sz)?;
    let saved = if let Some(out) = output_png_path {
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(out, &png)
            .map_err(|e| format!("Falha ao gravar UV Map PNG '{}': {e}", out.display()))?;
        Some(out.display().to_string())
    } else {
        None
    };

    let meta = json!({
        "source": resolved,
        "size": [sz, sz],
        "background_texture": bg_texture_loaded,
        "triangles_drawn": drawn_tris,
        "materials": materials_report,
        "saved_png": saved,
    });
    Ok((png, meta))
}

// =========================================================================
// 2-5. SURGICAL DFF EDIT WRAPPERS (MATERIALS, PRELIGHT, GEOMETRY, 2DFX)
// =========================================================================

pub fn dff_edit_materials(
    session: &EngineSession,
    dff_source: &str,
    patches: &[DffMaterialPatch],
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, _, file_name) = load_dff_bytes(session, dff_source)?;
    let (patched, count) =
        patch_dff_materials(&bytes, patches).map_err(|e| format!("Falha ao editar materiais DFF: {e}"))?;
    if count == 0 {
        return Err(format!("Nenhum material correspondeu aos filtros em '{file_name}'."));
    }
    let saved = save_dff_bytes(
        session,
        &patched,
        dff_source,
        &file_name,
        output_path,
        target,
        format!("Editados {count} material(is) em {file_name}"),
    )?;
    Ok(json!({ "saved_path": saved, "materials_edited": count }))
}

pub fn dff_edit_vertex_colors(
    session: &EngineSession,
    dff_source: &str,
    spec: &DffVertexColorSpec,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, _, file_name) = load_dff_bytes(session, dff_source)?;
    let (patched, geoms) = patch_dff_vertex_colors(&bytes, spec)
        .map_err(|e| format!("Falha ao editar prelight/vertex colors DFF: {e}"))?;
    let saved = save_dff_bytes(
        session,
        &patched,
        dff_source,
        &file_name,
        output_path,
        target,
        format!("Prelight ({}) atualizado em {geoms} geometria(s) de {file_name}", spec.channel),
    )?;
    Ok(json!({ "saved_path": saved, "geometries_edited": geoms, "channel": spec.channel }))
}

pub fn dff_transform_geometry(
    session: &EngineSession,
    dff_source: &str,
    spec: &DffGeometryTransformSpec,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, _, file_name) = load_dff_bytes(session, dff_source)?;
    let (patched, verts, uvs) = transform_dff_geometry(&bytes, spec)
        .map_err(|e| format!("Falha ao transformar geometria DFF: {e}"))?;
    let saved = save_dff_bytes(
        session,
        &patched,
        dff_source,
        &file_name,
        output_path,
        target,
        format!("Transformação 3D/UV em {file_name} ({verts} verts, {uvs} UVs)"),
    )?;
    Ok(json!({ "saved_path": saved, "vertices_transformed": verts, "uvs_transformed": uvs }))
}

pub fn dff_edit_2dfx(
    session: &EngineSession,
    dff_source: &str,
    geometry_index: usize,
    clear_existing: bool,
    add_lights: &[Dff2dfxLightSpec],
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, _, file_name) = load_dff_bytes(session, dff_source)?;
    let (patched, total_lights) = patch_dff_2dfx(&bytes, geometry_index, clear_existing, add_lights)
        .map_err(|e| format!("Falha ao editar 2DFX no DFF: {e}"))?;
    let saved = save_dff_bytes(
        session,
        &patched,
        dff_source,
        &file_name,
        output_path,
        target,
        format!("2DFX atualizado em {file_name} (geom {geometry_index}, total={total_lights})"),
    )?;
    Ok(json!({ "saved_path": saved, "geometry_index": geometry_index, "total_2dfx_entries": total_lights }))
}

// =========================================================================
// 6. EXPORT DFF TO OBJ + MTL (+ OPTIONAL TEXTURE PNGS)
// =========================================================================

pub fn dff_export_obj(
    session: &EngineSession,
    dff_source: &str,
    output_obj_path: &Path,
    export_textures: bool,
) -> Result<Value, String> {
    let (bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let clump = parse_dff(&bytes).map_err(|e| format!("Falha ao decodificar DFF: {e}"))?;
    if let Some(parent) = output_obj_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta '{}': {e}", parent.display()))?;
    }
    let mtl_path = output_obj_path.with_extension("mtl");
    let mtl_name = mtl_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("model.mtl");

    let mut obj = format!("# Exported by GTA Studio MCP from {resolved}\nmtllib {mtl_name}\n");
    let mut mtl = format!("# Material library for {file_name}\n");
    let mut exported_tex_names = HashSet::new();

    let mut v_base = 1usize;
    let mut vt_base = 1usize;
    let mut vn_base = 1usize;

    for (gi, g) in clump.geometries.iter().enumerate() {
        obj.push_str(&format!("\ng geom_{gi}\n"));
        let n_verts = g.positions.len() / 3;
        for i in 0..n_verts {
            obj.push_str(&format!(
                "v {:.5} {:.5} {:.5}\n",
                g.positions[i * 3],
                g.positions[i * 3 + 1],
                g.positions[i * 3 + 2]
            ));
        }
        let has_uv = g.uvs.len() >= n_verts * 2;
        if has_uv {
            for i in 0..n_verts {
                obj.push_str(&format!("vt {:.5} {:.5}\n", g.uvs[i * 2], 1.0 - g.uvs[i * 2 + 1]));
            }
        }
        let has_n = g.normals.len() >= n_verts * 3;
        if has_n {
            for i in 0..n_verts {
                obj.push_str(&format!(
                    "vn {:.5} {:.5} {:.5}\n",
                    g.normals[i * 3],
                    g.normals[i * 3 + 1],
                    g.normals[i * 3 + 2]
                ));
            }
        }

        for (mi, m) in g.materials.iter().enumerate() {
            let mname = format!("g{gi}_m{mi}");
            mtl.push_str(&format!(
                "\nnewmtl {mname}\nKd {:.4} {:.4} {:.4}\nd {:.4}\n",
                m.color[0] as f32 / 255.0,
                m.color[1] as f32 / 255.0,
                m.color[2] as f32 / 255.0,
                m.color[3] as f32 / 255.0
            ));
            if let Some(ref tex) = m.diffuse_texture {
                mtl.push_str(&format!("map_Kd {tex}.png\n"));
                exported_tex_names.insert(tex.clone());
            }
        }

        for split in &g.splits {
            obj.push_str(&format!("usemtl g{gi}_m{}\n", split.material_index));
            for tri in split.indices.chunks_exact(3) {
                let a = tri[0] as usize;
                let b = tri[1] as usize;
                let c = tri[2] as usize;
                let fmt_v = |idx: usize| -> String {
                    let vp = v_base + idx;
                    match (has_uv, has_n) {
                        (true, true) => format!("{vp}/{}/{}", vt_base + idx, vn_base + idx),
                        (true, false) => format!("{vp}/{}", vt_base + idx),
                        (false, true) => format!("{vp}//{}", vn_base + idx),
                        (false, false) => format!("{vp}"),
                    }
                };
                obj.push_str(&format!("f {} {} {}\n", fmt_v(a), fmt_v(b), fmt_v(c)));
            }
        }

        v_base += n_verts;
        if has_uv {
            vt_base += n_verts;
        }
        if has_n {
            vn_base += n_verts;
        }
    }

    fs::write(output_obj_path, obj.as_bytes())
        .map_err(|e| format!("Falha ao gravar OBJ '{}': {e}", output_obj_path.display()))?;
    fs::write(&mtl_path, mtl.as_bytes())
        .map_err(|e| format!("Falha ao gravar MTL '{}': {e}", mtl_path.display()))?;

    let mut exported_pngs = Vec::new();
    if export_textures && !exported_tex_names.is_empty() {
        let stem = Path::new(&file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let txd_base = session
            .catalog
            .models
            .iter()
            .find(|m| m.model_name.eq_ignore_ascii_case(&stem))
            .map(|m| m.txd_name.clone())
            .unwrap_or(stem);
        let rel = session.resolve_txd_relations(&txd_base);
        let mut txd_cands = vec![txd_base];
        for p in rel.parent_chain {
            if !txd_cands.iter().any(|c| c.eq_ignore_ascii_case(&p)) {
                txd_cands.push(p);
            }
        }
        let parent_dir = output_obj_path.parent().unwrap_or_else(|| Path::new("."));
        for txd_c in txd_cands {
            if let Ok((dict, _, _)) = load_txd_from_source(session, &txd_c) {
                for tex in dict.textures {
                    if exported_tex_names.iter().any(|n| n.eq_ignore_ascii_case(&tex.name)) {
                        if let Some(m0) = tex.mipmaps.first() {
                            if let Ok(png) = encode_rgba_png(&m0.rgba, m0.width, m0.height) {
                                let dest = parent_dir.join(format!("{}.png", tex.name));
                                if fs::write(&dest, png).is_ok() {
                                    exported_pngs.push(dest.display().to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(json!({
        "obj_path": output_obj_path.display().to_string(),
        "mtl_path": mtl_path.display().to_string(),
        "geometries": clump.geometries.len(),
        "vertices": clump.total_vertices(),
        "triangles": clump.total_triangles(),
        "exported_textures": exported_pngs,
    }))
}

// =========================================================================
// 7. GENERATE GTA SA COL3 COLLISION FILE FROM DFF GEOMETRY
// =========================================================================

pub fn col_generate_from_dff(
    session: &EngineSession,
    dff_source: &str,
    model_name_override: Option<&str>,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, _, file_name) = load_dff_bytes(session, dff_source)?;
    let clump = parse_dff(&bytes).map_err(|e| format!("Falha ao decodificar DFF: {e}"))?;

    let stem = Path::new(&file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model");
    let col_model_name = model_name_override.unwrap_or(stem);

    // Flatten vertices & triangles across geometries (clamped to COL3 i16 range: +-255.0m)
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
            let p = [g.positions[i * 3], g.positions[i * 3 + 1], g.positions[i * 3 + 2]];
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
        return Err("DFF não possui vértices/triângulos suficientes para gerar COL3.".to_string());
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

    // Build COL3 binary (GTA San Andreas standard)
    // Header after FourCC(4)+Size(4): name(22), modelId(2), bounds(40: min,max,center,radius) = 64 bytes
    // COL2/3 counts & offsets block = 48 bytes (from byte 72..120 in file, offset base = 4)
    let mut body = Vec::new();
    let mut name_buf = [0u8; 22];
    let nb = col_model_name.as_bytes();
    name_buf[..nb.len().min(21)].copy_from_slice(&nb[..nb.len().min(21)]);
    body.extend_from_slice(&name_buf); // 22
    body.extend_from_slice(&0u16.to_le_bytes()); // modelId (24)
    // TBounds: min(12), max(12), center(12), radius(4) = 40 -> total 64
    for f in [min_p[0], min_p[1], min_p[2], max_p[0], max_p[1], max_p[2], cx, cy, cz, rad] {
        body.extend_from_slice(&f.to_le_bytes());
    }

    // COL2/3 header fields (48 bytes: body offsets 64..112; file offsets 72..120; offset_base = 4 so data starts at 116)
    let data_start_rel: u32 = 4 + 64 + 48; // 116
    let verts_offset = data_start_rel;
    let verts_byte_len = (verts.len() * 6) as u32;
    // Align faces offset to 4 bytes
    let verts_pad = (4 - (verts_byte_len % 4)) % 4;
    let faces_offset = verts_offset + verts_byte_len + verts_pad;

    body.extend_from_slice(&0u16.to_le_bytes()); // numSpheres
    body.extend_from_slice(&0u16.to_le_bytes()); // numBoxes
    body.extend_from_slice(&(faces.len() as u16).to_le_bytes()); // numFaces
    body.push(0); // numLines
    body.push(0); // pad
    body.extend_from_slice(&2u32.to_le_bytes()); // flags: bit 1 = has mesh (0x02)
    body.extend_from_slice(&0u32.to_le_bytes()); // offSpheres
    body.extend_from_slice(&0u32.to_le_bytes()); // offBoxes
    body.extend_from_slice(&0u32.to_le_bytes()); // offLines
    body.extend_from_slice(&verts_offset.to_le_bytes()); // offVertices
    body.extend_from_slice(&faces_offset.to_le_bytes()); // offFaces
    body.extend_from_slice(&0u32.to_le_bytes()); // offTrianglePlanes
    // COL3 extra 12 bytes (shadow mesh: 0)
    body.extend_from_slice(&0u32.to_le_bytes()); // numShadowFaces
    body.extend_from_slice(&0u32.to_le_bytes()); // offShadowVerts
    body.extend_from_slice(&0u32.to_le_bytes()); // offShadowFaces

    // Compressed vertices (i16 * 128)
    for p in &verts {
        for c in p {
            let q = (c * 128.0).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            body.extend_from_slice(&q.to_le_bytes());
        }
    }
    for _ in 0..verts_pad {
        body.push(0);
    }

    // Faces (8 bytes each: a u16, b u16, c u16, material u8, light u8)
    for f in &faces {
        body.extend_from_slice(&f[0].to_le_bytes());
        body.extend_from_slice(&f[1].to_le_bytes());
        body.extend_from_slice(&f[2].to_le_bytes());
        body.push(0); // default surface material
        body.push(0); // light
    }

    let mut col_bytes = Vec::with_capacity(8 + body.len());
    col_bytes.extend_from_slice(b"COL3");
    col_bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    col_bytes.extend_from_slice(&body);

    let out_file_name = format!("{col_model_name}.col");
    let saved = match target {
        SaveTarget::ModLoader { mod_folder } => {
            let root = session.require_gta_root()?;
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = ml_root.join(&out_file_name);
            write_modloader_file(root, &dest, &col_bytes)?
        }
        SaveTarget::Direct => {
            if !session.allow_direct_write {
                return Err("Escrita direta desabilitada. Use save_mode='modloader'.".to_string());
            }
            let dest = output_path.ok_or_else(|| "Informe `output_path` para save_mode='direct'.".to_string())?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta: {e}"))?;
            }
            fs::write(dest, &col_bytes).map_err(|e| format!("Falha ao gravar COL3: {e}"))?;
            dest.display().to_string()
        }
    };

    Ok(json!({
        "saved_path": saved,
        "format": "COL3",
        "model_name": col_model_name,
        "vertices": verts.len(),
        "faces": faces.len(),
        "bounds_min": min_p,
        "bounds_max": max_p,
        "size_bytes": col_bytes.len(),
    }))
}

// =========================================================================
// 8. PHASE 4 — MULTI-ANGLE 3D PREVIEW VIA LIVE BRIDGE (MULTIMODAL)
// =========================================================================

pub fn dff_render_preview_3d(
    session: &EngineSession,
    dff_source: &str,
    txd_source: Option<&str>,
    lighting_mode: &str,
    night_blend: f32,
    size: u32,
) -> Result<(Vec<u8>, Value), String> {
    let stem = Path::new(dff_source)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(dff_source);

    let dff_file_path = if Path::new(dff_source).is_file() {
        Some(dff_source.to_string())
    } else {
        None
    };
    let txd_file_path = txd_source.and_then(|s| if Path::new(s).is_file() { Some(s.to_string()) } else { None });
    let txd_name = txd_source
        .map(|s| {
            Path::new(s)
                .file_stem()
                .and_then(|x| x.to_str())
                .unwrap_or(s)
                .to_string()
        })
        .or_else(|| {
            session
                .catalog
                .models
                .iter()
                .find(|m| m.model_name.eq_ignore_ascii_case(stem))
                .map(|m| m.txd_name.clone())
        })
        .unwrap_or_else(|| stem.to_string());

    let data = director_bridge_call(
        "render_dff_preview",
        json!({
            "model_name": stem,
            "txd_name": txd_name,
            "dff_file_path": dff_file_path,
            "txd_file_path": txd_file_path,
            "lighting_mode": lighting_mode,
            "night_blend": night_blend.clamp(0.0, 1.0),
            "size": size.clamp(384, 1024),
        }),
        30,
    )?;

    let b64 = data
        .get("png_base64")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "GTA Studio não retornou `png_base64` para o preview 3D.".to_string())?;
    let bytes = decode_base64_simple(b64)?;

    let meta = json!({
        "model_name": stem,
        "txd_name": txd_name,
        "lighting_mode": lighting_mode,
        "night_blend": night_blend,
        "width": data.get("width"),
        "height": data.get("height"),
        "angles": ["3/4 Frente", "Frente", "Lateral", "Costas"],
    });
    Ok((bytes, meta))
}

fn decode_base64_simple(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("Base64 inválido.".into());
    }
    let val = |c: u8| -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("Caractere Base64 inválido.".into()),
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

// =========================================================================
// 9. GTA SA DFF MATERIALS KNOWLEDGE RESOURCE
// =========================================================================

pub fn dff_materials_doc() -> Value {
    json!({
        "title": "Guia Oficial de Materiais RenderWare 3.6 (.DFF), Prelight e 2DFX para GTA San Andreas",
        "vehicle_paint_colors_rgba": {
            "primary_color": [60, 255, 0, 255],
            "secondary_color": [255, 0, 175, 255],
            "tertiary_color": [0, 255, 255, 255],
            "left_headlight": [255, 175, 0, 255],
            "right_headlight": [0, 255, 200, 255],
            "left_taillight": [185, 255, 0, 255],
            "right_taillight": [255, 60, 0, 255]
        },
        "plugins": {
            "specular_material": "Chunk 0x0253F2F6 (level 0.0..1.0 + textura ex.: 'vehiclespecdot64') — adiciona brilho especular metálico.",
            "reflection_material": "Chunk 0x0253F2FC (intensity 0.0..1.0) — adiciona reflexo ambiental (envmap) em latarias e vidros.",
            "day_night_prelight": "Day Vertex Colors (GEOM_FLAG_PRELIT) + Night ExtraVertColor (0x0253F2F9). Sempre gere o canal noturno em prédios retexturizados para iluminação realista à noite!",
            "effects_2dfx": "Chunk 0x0253F2F8 — luzes pontuais, coronas ('coronastar') e sombras de luz ('shad_exp') embutidas no .dff."
        },
        "recommended_livery_workflow": [
            "1. Chame `gta_dff_render_uv_map(dff_source=..., overlay_txd=true)` para ver exatamente onde fica capô, teto e portas no mapa UV.",
            "2. Pinte a livery com `gta_txd_compose_layers` + `gta_txd_draw_text_sign` salvando no ModLoader.",
            "3. Se necessário, renomeie a textura ou ative reflexo/especular no `.dff` com `gta_dff_edit_materials`.",
            "4. Verifique o resultado em 4 ângulos 3D reais com `gta_dff_render_preview_3d` (requer GTA Studio aberto).",
            "5. Valide tudo com `gta_mod_audit_assets(mod_folder=..., auto_fix=true)`."
        ]
    })
}
