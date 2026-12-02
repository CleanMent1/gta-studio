//! Shared GTA San Andreas Character Rigging, Skeleton Manipulation, 3D Modeling & COL3 Service.
//!
//! Used by both `gta-studio-mcp` (AI agents) and `src-tauri` (interactive 3D Rigging & Modeling Studio UI)
//! to produce 100% game-ready RenderWare 3.6 (`0x1803FFFF`) `.dff` and `COL3` `.col` files.

use std::fs;
use std::path::Path;

use rw_core::{
    build_col3_bytes_from_clump, build_converted_or_overlaid_ped_dff,
    build_txd_bytes_from_textures, compile_obj_to_dff, edit_dff_skeleton, edit_dff_skin_weights,
    embed_col_in_dff, inspect_dff_rig, inspect_external_character, parse_dff,
    parse_dff_as_external_character, parse_external_character_file, sculpt_dff_mesh,
    validate_dff_game_ready, AddDummyFrameSpec, CharacterConvertOptions, ExternalCharacterAsset,
    MeshSculptOp, ObjToDffOptions, SkeletonBonePatch, SkinWeightOp, GTA_SA_CANONICAL_BONES,
};
use serde_json::{json, Value};

use crate::history::{make_file_target, record_change};
use crate::modloader::{
    display_rel, ensure_backup, modloader_mod_root, write_modloader_file, SaveTarget,
};
use crate::workspace::EngineSession;

fn load_dff_bytes(
    session: &EngineSession,
    dff_source: &str,
) -> Result<(Vec<u8>, String, String), String> {
    let trimmed = dff_source.trim();
    if Path::new(trimmed).is_file() {
        let bytes = fs::read(trimmed)
            .map_err(|e| format!("Falha ao ler arquivo DFF '{trimmed}': {e}"))?;
        let fname = Path::new(trimmed)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("model.dff")
            .to_string();
        return Ok((bytes, trimmed.to_string(), fname));
    }
    let name = if trimmed.to_ascii_lowercase().ends_with(".dff") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.dff")
    };
    let (bytes, resolved) = session.find_entry_bytes(&name)?;
    let file_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("model.dff")
        .to_string();
    Ok((bytes, resolved, file_name))
}

fn save_binary_asset(
    session: &EngineSession,
    bytes: &[u8],
    source_hint: &str,
    file_name: &str,
    output_path: Option<&Path>,
    target: &SaveTarget,
    category: &str,
    action_label: &str,
    summary: String,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err(
            "Escrita direta está desabilitada nesta sessão. Use save_mode='modloader'.".to_string(),
        );
    }
    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let root = session.require_gta_root()?;
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = ml_root.join(file_name);
            let rel = write_modloader_file(root, &dest, bytes)?;
            record_change(
                Some(root),
                category,
                action_label,
                summary,
                None,
                true,
                Some("rig-studio"),
                vec![make_file_target(&dest, None)],
            );
            Ok(rel)
        }
        SaveTarget::Direct => {
            let direct_p = output_path.map(|p| p.to_path_buf()).or_else(|| {
                let p = Path::new(source_hint);
                if p.is_file() {
                    Some(p.to_path_buf())
                } else {
                    None
                }
            });
            let dest = direct_p.ok_or_else(|| {
                format!(
                    "Para save_mode='direct' em '{file_name}', informe `output_path` ou um arquivo em disco."
                )
            })?;
            if dest.is_file() {
                let _ = ensure_backup(&dest)?;
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Falha ao criar pasta {}: {e}", parent.display()))?;
            }
            fs::write(&dest, bytes)
                .map_err(|e| format!("Falha ao gravar {}: {e}", dest.display()))?;
            let shown = session
                .gta_root
                .as_deref()
                .map(|r| display_rel(r, &dest))
                .unwrap_or_else(|| dest.display().to_string());
            record_change(
                session.gta_root.as_deref(),
                category,
                action_label,
                summary,
                None,
                false,
                Some("rig-studio"),
                vec![make_file_target(&dest, None)],
            );
            Ok(shown)
        }
    }
}

// =========================================================================
// 1. INSPECT RIG & SKELETON
// =========================================================================

pub fn rig_inspect_skeleton(
    session: &EngineSession,
    dff_source: &str,
    target_kind: &str,
) -> Result<Value, String> {
    let (bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let insp = inspect_dff_rig(&bytes, target_kind)
        .map_err(|e| format!("Falha ao inspecionar rigging de '{resolved}': {e}"))?;
    Ok(json!({
        "source": resolved,
        "file_name": file_name,
        "size_bytes": bytes.len(),
        "inspection": insp,
    }))
}

// =========================================================================
// 2. VALIDATE GAME-READY (GTA SAN ANDREAS INSTALLATION CHECKLIST)
// =========================================================================

pub fn rig_validate_game_ready(
    session: &EngineSession,
    dff_source: &str,
    target_kind: &str,
) -> Result<Value, String> {
    let (bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let report = validate_dff_game_ready(&bytes, target_kind)
        .map_err(|e| format!("Falha ao validar DFF '{resolved}': {e}"))?;
    let stem = Path::new(&file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model");

    let install_notes = match report.target_kind.as_str() {
        "ped" => vec![
            format!("Coloque `{stem}.dff` e `{stem}.txd` dentro de `modloader/<sua_pasta>/` para substituir um ped existente."),
            "Peds skined usam cápsula física interna do motor GTA SA — não exigem .col externo, mas exigem HAnimPLG + SkinPLG com pesos normalizados (=1.0).".to_string(),
        ],
        "vehicle" => vec![
            format!("Coloque `{stem}.dff` (com COL3 embutida no chunk 0x0253F2FA) e `{stem}.txd` em `modloader/<sua_pasta>/`."),
            "Verifique dummies obrigatórios: `chassis`, `wheel_rf_dummy`, `headlights`, `taillights`, `exhaust`.".to_string(),
        ],
        _ => vec![
            format!("Coloque `{stem}.dff`, `{stem}.txd` e `{stem}.col` dentro de `modloader/<sua_pasta>/`."),
            "Objetos de mapa precisam de colisão `.col` (COL3) com o mesmo nome de modelo e Prelight Day/Night para não ficarem escuros.".to_string(),
        ],
    };

    Ok(json!({
        "source": resolved,
        "file_name": file_name,
        "size_bytes": bytes.len(),
        "validation": report,
        "install_checklist": install_notes,
    }))
}

// =========================================================================
// 3. EDIT SKELETON & BONES (FRAME_LIST + HANIM + SKIN_PLG SYNC)
// =========================================================================

pub fn rig_edit_skeleton(
    session: &EngineSession,
    dff_source: &str,
    patches: &[SkeletonBonePatch],
    add_frames: &[AddDummyFrameSpec],
    sync_skin_bind_pose: bool,
    deform_mesh: bool,
    regenerate_embedded_col: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let (mut edited, summary) = edit_dff_skeleton(
        &bytes,
        patches,
        add_frames,
        sync_skin_bind_pose,
        deform_mesh,
    )
    .map_err(|e| format!("Falha ao editar esqueleto de '{resolved}': {e}"))?;

    let mut col_rebuilt = false;
    if regenerate_embedded_col {
        let clump = parse_dff(&edited).map_err(|e| format!("Erro ao reler DFF: {e}"))?;
        let stem = Path::new(&file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("model");
        if let Ok((col_bytes, _)) = build_col3_bytes_from_clump(&clump, stem, 0) {
            edited = embed_col_in_dff(&edited, &col_bytes)
                .map_err(|e| format!("Falha ao embutir COL3: {e}"))?;
            col_rebuilt = true;
        }
    }

    let validation = validate_dff_game_ready(&edited, "auto")
        .map_err(|e| format!("Falha na validação pós-edição: {e}"))?;

    let saved = save_binary_asset(
        session,
        &edited,
        dff_source,
        &file_name,
        output_path,
        target,
        "rig",
        "Editar Esqueleto/Bones DFF",
        format!(
            "Esqueleto de {file_name}: {} frame(s) editados, {} adicionados, SkinPLG sync={}, deform={} verts",
            summary.frames_modified,
            summary.frames_added,
            summary.skin_matrices_synced,
            summary.mesh_vertices_deformed
        ),
    )?;

    Ok(json!({
        "saved_path": saved,
        "summary": summary,
        "embedded_col_rebuilt": col_rebuilt,
        "validation": validation,
    }))
}

// =========================================================================
// 4. EDIT VERTEX SKINNING WEIGHTS (SKIN_PLG 0x0116)
// =========================================================================

pub fn rig_edit_skin_weights(
    session: &EngineSession,
    dff_source: &str,
    geometry_index: usize,
    ops: &[SkinWeightOp],
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let (edited, summary) = edit_dff_skin_weights(&bytes, geometry_index, ops)
        .map_err(|e| format!("Falha ao editar pesos SkinPLG em '{resolved}': {e}"))?;

    let validation = validate_dff_game_ready(&edited, "ped")
        .map_err(|e| format!("Falha na validação pós-rigging: {e}"))?;

    let saved = save_binary_asset(
        session,
        &edited,
        dff_source,
        &file_name,
        output_path,
        target,
        "rig",
        "Editar Pesos de Skinning (SkinPLG)",
        format!(
            "SkinPLG de {file_name} (geom {geometry_index}): {} ops, {} vértices atualizados",
            summary.operations_applied, summary.vertices_updated
        ),
    )?;

    Ok(json!({
        "saved_path": saved,
        "summary": summary,
        "validation": validation,
    }))
}

// =========================================================================
// 5. 3D MESH SCULPTING & BONE-PROPORTION MODELING
// =========================================================================

pub fn rig_sculpt_mesh(
    session: &EngineSession,
    dff_source: &str,
    geometry_index: usize,
    ops: &[MeshSculptOp],
    recompute_normals: bool,
    regenerate_embedded_col: bool,
    also_save_standalone_col: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let (mut edited, summary) = sculpt_dff_mesh(&bytes, geometry_index, ops, recompute_normals)
        .map_err(|e| format!("Falha ao esculpir malha 3D em '{resolved}': {e}"))?;

    let stem = Path::new(&file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model");

    let mut embedded_col_rebuilt = false;
    let mut standalone_col_path: Option<String> = None;

    if regenerate_embedded_col || also_save_standalone_col {
        let clump = parse_dff(&edited).map_err(|e| format!("Erro ao reler DFF: {e}"))?;
        let (col_bytes, _) = build_col3_bytes_from_clump(&clump, stem, 0)
            .map_err(|e| format!("Falha ao gerar COL3: {e}"))?;
        if regenerate_embedded_col {
            edited = embed_col_in_dff(&edited, &col_bytes)
                .map_err(|e| format!("Falha ao embutir COL3 no DFF: {e}"))?;
            embedded_col_rebuilt = true;
        }
        if also_save_standalone_col {
            let col_out_path = output_path.map(|p| p.with_extension("col"));
            let saved_col = save_binary_asset(
                session,
                &col_bytes,
                dff_source,
                &format!("{stem}.col"),
                col_out_path.as_deref(),
                target,
                "col",
                "Gerar COL3 após Modelagem 3D",
                format!("COL3 gerado automaticamente para {stem}.dff"),
            )?;
            standalone_col_path = Some(saved_col);
        }
    }

    let validation = validate_dff_game_ready(&edited, "auto")
        .map_err(|e| format!("Falha na validação pós-modelagem: {e}"))?;

    let saved = save_binary_asset(
        session,
        &edited,
        dff_source,
        &file_name,
        output_path,
        target,
        "dff",
        "Modelagem / Sculpt 3D de DFF",
        format!(
            "Sculpt 3D em {file_name}: {} ops, {} vértices alterados",
            summary.operations_applied, summary.vertices_modified
        ),
    )?;

    Ok(json!({
        "saved_path": saved,
        "summary": summary,
        "embedded_col_rebuilt": embedded_col_rebuilt,
        "standalone_col_path": standalone_col_path,
        "validation": validation,
    }))
}

// =========================================================================
// 6. IMPORT .OBJ (+ .MTL) -> GAME-READY GTA SA .DFF (+ AUTO-RIG + COL3)
// =========================================================================

pub fn rig_import_obj_to_dff(
    session: &EngineSession,
    obj_path: &Path,
    mut options: ObjToDffOptions,
    donor_ped_dff: Option<&str>,
    generate_standalone_col: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    if !obj_path.is_file() {
        return Err(format!(
            "Arquivo OBJ não encontrado: '{}'",
            obj_path.display()
        ));
    }
    let obj_text = fs::read_to_string(obj_path)
        .map_err(|e| format!("Falha ao ler OBJ '{}': {e}", obj_path.display()))?;

    // Auto-read sibling .mtl file if mtl_text was not explicitly supplied
    if options.mtl_text.is_none() {
        let mtl_candidate = obj_path.with_extension("mtl");
        if mtl_candidate.is_file() {
            if let Ok(t) = fs::read_to_string(&mtl_candidate) {
                options.mtl_text = Some(t);
            }
        }
    }

    // Load donor skeleton DFF when building a skinned pedestrian (or explicitly specified)
    let mut donor_bytes: Option<Vec<u8>> = None;
    let mut donor_used: Option<String> = None;

    if let Some(donor_src) = donor_ped_dff.filter(|s| !s.trim().is_empty()) {
        let (bytes, resolved, _) = load_dff_bytes(session, donor_src)?;
        donor_bytes = Some(bytes);
        donor_used = Some(resolved);
    } else if options.target_kind.eq_ignore_ascii_case("ped") {
        // Automatic fallback to vanilla GTA SA ped skeleton from the open workspace!
        for fallback in ["male01.dff", "smoke.dff", "fam1.dff", "bmycr.dff"] {
            if let Ok((bytes, resolved)) = session.find_entry_bytes(fallback) {
                donor_bytes = Some(bytes);
                donor_used = Some(resolved);
                break;
            }
        }
        if donor_bytes.is_none() {
            return Err(
                "Para `target_kind='ped'` informe `donor_ped_dff` (ex.: 'smoke.dff' ou caminho de um DFF de ped) ou abra a pasta do GTA SA para transplante automático de esqueleto."
                    .to_string(),
            );
        }
    }

    // Vehicles always benefit from embedded COL3
    if options.target_kind.eq_ignore_ascii_case("vehicle") {
        options.embed_col3 = true;
    }

    let (dff_bytes, report) = compile_obj_to_dff(&obj_text, &options, donor_bytes.as_deref())
        .map_err(|e| format!("Falha ao compilar OBJ para DFF RenderWare 3.6: {e}"))?;

    let dff_file_name = format!("{}.dff", options.model_name);
    let saved_dff = save_binary_asset(
        session,
        &dff_bytes,
        &obj_path.display().to_string(),
        &dff_file_name,
        output_path,
        target,
        "dff",
        "Compilar OBJ -> DFF GTA SA (RW 3.6)",
        format!(
            "Compilado {} ({}, {} verts, {} tris, skinned={}, bones={})",
            dff_file_name,
            report.target_kind,
            report.vertices,
            report.triangles,
            report.skinned,
            report.bone_count
        ),
    )?;

    let mut standalone_col_path: Option<String> = None;
    if generate_standalone_col {
        let parsed = parse_dff(&dff_bytes).map_err(|e| format!("Falha ao ler DFF compilado: {e}"))?;
        let (col_bytes, _) = build_col3_bytes_from_clump(&parsed, &options.model_name, 0)
            .map_err(|e| format!("Falha ao gerar COL3 standalone: {e}"))?;
        let col_out = output_path.map(|p| p.with_extension("col"));
        let saved_col = save_binary_asset(
            session,
            &col_bytes,
            &obj_path.display().to_string(),
            &format!("{}.col", options.model_name),
            col_out.as_deref(),
            target,
            "col",
            "Gerar COL3 de Modelo Compilado",
            format!("COL3 standalone para {}", options.model_name),
        )?;
        standalone_col_path = Some(saved_col);
    }

    Ok(json!({
        "saved_dff_path": saved_dff,
        "saved_col_path": standalone_col_path,
        "donor_skeleton_used": donor_used,
        "report": report,
    }))
}

// =========================================================================
// 7. EMBED / GENERATE COL3 COLLISION IN DFF (CHUNK 0x0253F2FA)
// =========================================================================

pub fn rig_embed_collision(
    session: &EngineSession,
    dff_source: &str,
    col_file_override: Option<&Path>,
    model_name_override: Option<&str>,
    surface_material: u8,
    also_save_standalone_col: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (dff_bytes, resolved, file_name) = load_dff_bytes(session, dff_source)?;
    let stem = Path::new(&file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model");
    let col_model_name = model_name_override.unwrap_or(stem);

    let (col_bytes, col_stats) = if let Some(col_p) = col_file_override {
        let raw = fs::read(col_p)
            .map_err(|e| format!("Falha ao ler arquivo COL '{}': {e}", col_p.display()))?;
        (
            raw.clone(),
            json!({
                "source": col_p.display().to_string(),
                "size_bytes": raw.len(),
            }),
        )
    } else {
        let clump = parse_dff(&dff_bytes)
            .map_err(|e| format!("Falha ao decodificar DFF '{resolved}': {e}"))?;
        let (cb, st) = build_col3_bytes_from_clump(&clump, col_model_name, surface_material)
            .map_err(|e| format!("Falha ao gerar COL3: {e}"))?;
        (cb, json!(st))
    };

    let patched_dff = embed_col_in_dff(&dff_bytes, &col_bytes)
        .map_err(|e| format!("Falha ao embutir COL3 no DFF: {e}"))?;
    let validation = validate_dff_game_ready(&patched_dff, "auto")
        .map_err(|e| format!("Falha ao validar DFF com COL3: {e}"))?;

    let saved_dff = save_binary_asset(
        session,
        &patched_dff,
        dff_source,
        &file_name,
        output_path,
        target,
        "dff",
        "Embutir Colisão COL3 no DFF",
        format!(
            "Colisão COL3 ({} bytes) embutida no chunk 0x0253F2FA de {file_name}",
            col_bytes.len()
        ),
    )?;

    let mut standalone_col_path = None;
    if also_save_standalone_col {
        let col_out = output_path.map(|p| p.with_extension("col"));
        let sc = save_binary_asset(
            session,
            &col_bytes,
            dff_source,
            &format!("{col_model_name}.col"),
            col_out.as_deref(),
            target,
            "col",
            "Salvar COL3 Standalone",
            format!("COL3 standalone salvo para {col_model_name}"),
        )?;
        standalone_col_path = Some(sc);
    }

    Ok(json!({
        "saved_dff_path": saved_dff,
        "saved_col_path": standalone_col_path,
        "collision_stats": col_stats,
        "validation": validation,
    }))
}

// =========================================================================
// 7B. IMPORT EXTERNAL 3D CHARACTER (.GLB/.GLTF/.OBJ/.DFF) -> CONVERT SKELETON TO GTA SA
//     AND OVERLAY SKIN ONTO ORIGINAL GTA SA PED SKELETON
// =========================================================================

fn load_external_character_asset(
    session: &EngineSession,
    source: &str,
) -> Result<(ExternalCharacterAsset, String), String> {
    let trimmed = source.trim();
    let p = Path::new(trimmed);
    if p.is_file() {
        let asset = parse_external_character_file(p)
            .map_err(|e| format!("Falha ao ler personagem 3D '{}': {e}", p.display()))?;
        return Ok((asset, p.display().to_string()));
    }
    // Otherwise resolve as a GTA SA DFF ped from catalog / ModLoader / IMG!
    let (bytes, resolved, _) = load_dff_bytes(session, trimmed)?;
    let asset = parse_dff_as_external_character(&bytes)
        .map_err(|e| format!("Falha ao decodificar DFF '{resolved}': {e}"))?;
    Ok((asset, resolved))
}

fn resolve_donor_base_ped(
    session: &EngineSession,
    donor_ped_dff: Option<&str>,
) -> Result<(Vec<u8>, String), String> {
    if let Some(src) = donor_ped_dff.filter(|s| !s.trim().is_empty()) {
        let (b, r, _) = load_dff_bytes(session, src)?;
        return Ok((b, r));
    }
    for fb in ["male01.dff", "smoke.dff", "fam1.dff", "bmycr.dff"] {
        if let Ok((b, r)) = session.find_entry_bytes(fb) {
            return Ok((b, r));
        }
    }
    Err("Informe `donor_ped_dff` / `base_ped_dff` (ex.: 'smoke.dff', 'male01.dff' ou caminho .dff) ou abra a pasta do GTA SA.".to_string())
}

/// Inspect any external 3D character file (`.glb`, `.gltf`, `.obj`, `.dff`) or GTA ped,
/// detecting its skeleton convention (Mixamo, Rigify, Unreal, Unity, VRM, Biped, GTA SA),
/// automatic mapping to the 32 canonical GTA SA HAnim bones, and embedded textures!
pub fn rig_inspect_external_character(
    session: &EngineSession,
    source: &str,
) -> Result<Value, String> {
    let (asset, resolved) = load_external_character_asset(session, source)?;
    let inspection = inspect_external_character(&asset);
    Ok(json!({
        "source": resolved,
        "inspection": inspection,
    }))
}

/// Convert an external 3D character (`.glb`, `.gltf`, `.obj`, `.dff`) and its skeleton
/// directly to the official GTA San Andreas 32-bone RenderWare 3.6 (`0x1803FFFF`) standard,
/// optionally auto-packaging embedded `.glb` textures into `<model_name>.txd`!
pub fn rig_convert_character_skeleton(
    session: &EngineSession,
    source: &str,
    donor_ped_dff: Option<&str>,
    options: &CharacterConvertOptions,
    generate_txd: bool,
    max_txd_resolution: u32,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (asset, resolved_src) = load_external_character_asset(session, source)?;
    let (donor_bytes, donor_resolved) = resolve_donor_base_ped(session, donor_ped_dff)?;

    let (dff_bytes, report) =
        build_converted_or_overlaid_ped_dff(&donor_bytes, &asset, options).map_err(|e| {
            format!("Falha ao converter esqueleto de '{resolved_src}' para padrão GTA SA: {e}")
        })?;

    let dff_file_name = format!("{}.dff", options.model_name);
    let saved_dff = save_binary_asset(
        session,
        &dff_bytes,
        source,
        &dff_file_name,
        output_path,
        target,
        "rig",
        "Converter Personagem 3D & Esqueleto -> GTA SA",
        format!(
            "Convertido {dff_file_name} ({} -> GTA SA 32 bones, modo={}, {} verts, {} ossos mapeados)",
            report.detected_convention,
            report.transfer_mode_used,
            report.vertices,
            report.mapped_joints
        ),
    )?;

    let mut saved_txd: Option<String> = None;
    if generate_txd && !asset.textures.is_empty() {
        let txd_bytes = build_txd_bytes_from_textures(&asset.textures, max_txd_resolution)
            .map_err(|e| format!("Falha ao empacotar texturas em TXD GTA SA: {e}"))?;
        let txd_out = output_path.map(|p| p.with_extension("txd"));
        let stxd = save_binary_asset(
            session,
            &txd_bytes,
            source,
            &format!("{}.txd", options.model_name),
            txd_out.as_deref(),
            target,
            "txd",
            "Empacotar TXD Automático do Personagem 3D",
            format!(
                "TXD gerado automaticamente com {} textura(s) extraída(s) para {}",
                asset.textures.len(),
                options.model_name
            ),
        )?;
        saved_txd = Some(stxd);
    }

    Ok(json!({
        "source": resolved_src,
        "donor_skeleton_used": donor_resolved,
        "saved_dff_path": saved_dff,
        "saved_txd_path": saved_txd,
        "report": report,
    }))
}

/// Overlay another character's skin/mesh (`.dff` from GTA or disk, `.glb`, `.gltf`, or `.obj`)
/// directly on top of an original GTA San Andreas ped's bones (`base_ped_dff`), preserving 100%
/// of the original game skeleton (`FrameList` + `HAnimPLG` + `inverse_bind_matrices`)!
pub fn rig_overlay_skin_on_base(
    session: &EngineSession,
    base_ped_dff: &str,
    skin_source: &str,
    options: &CharacterConvertOptions,
    generate_txd: bool,
    max_txd_resolution: u32,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (base_bytes, base_resolved, _) = load_dff_bytes(session, base_ped_dff)?;
    let (skin_asset, skin_resolved) = load_external_character_asset(session, skin_source)?;

    let (dff_bytes, report) =
        build_converted_or_overlaid_ped_dff(&base_bytes, &skin_asset, options).map_err(|e| {
            format!(
                "Falha ao sobrepor skin '{skin_resolved}' sobre os ossos de '{base_resolved}': {e}"
            )
        })?;

    let dff_file_name = format!("{}.dff", options.model_name);
    let saved_dff = save_binary_asset(
        session,
        &dff_bytes,
        base_ped_dff,
        &dff_file_name,
        output_path,
        target,
        "rig",
        "Sobrepor Skin sobre Esqueleto Original GTA SA",
        format!(
            "Skin '{skin_source}' sobreposta nos ossos de '{base_ped_dff}' -> {dff_file_name} (replace={}, transfer={}, {} verts)",
            options.replace_mesh, report.transfer_mode_used, report.vertices
        ),
    )?;

    let mut saved_txd: Option<String> = None;
    if generate_txd && !skin_asset.textures.is_empty() {
        let txd_bytes = build_txd_bytes_from_textures(&skin_asset.textures, max_txd_resolution)
            .map_err(|e| format!("Falha ao gerar TXD da skin sobreposta: {e}"))?;
        let txd_out = output_path.map(|p| p.with_extension("txd"));
        let stxd = save_binary_asset(
            session,
            &txd_bytes,
            base_ped_dff,
            &format!("{}.txd", options.model_name),
            txd_out.as_deref(),
            target,
            "txd",
            "Gerar TXD da Skin Sobreposta",
            format!("TXD gerado com {} textura(s) para {}", skin_asset.textures.len(), options.model_name),
        )?;
        saved_txd = Some(stxd);
    }

    Ok(json!({
        "base_ped_skeleton": base_resolved,
        "skin_source": skin_resolved,
        "saved_dff_path": saved_dff,
        "saved_txd_path": saved_txd,
        "report": report,
    }))
}

// =========================================================================
// 8. COMPLETE GTA SA RIGGING, SKELETON & 3D MODELING KNOWLEDGE RESOURCE
// =========================================================================

pub fn rig_modeling_knowledge_doc() -> Value {
    let bones_table: Vec<Value> = GTA_SA_CANONICAL_BONES
        .iter()
        .map(|&(id, name)| {
            let group = match id {
                0..=3 | 201 | 301 | 302 => "tronco_core",
                4..=8 => "cabeca_rosto",
                21..=26 => "braco_direito",
                31..=36 => "braco_esquerdo",
                41..=44 => "perna_esquerda",
                51..=54 => "perna_direita",
                _ => "outro",
            };
            json!({ "bone_id": id, "canonical_name": name, "group": group })
        })
        .collect();

    json!({
        "title": "Guia Oficial GTA San Andreas — Rigging de Personagens, Esqueletos HAnimPLG, SkinPLG, Modelagem 3D e Colisões COL3",
        "renderware_version": {
            "gtasa_pc_hex": "0x1803FFFF",
            "gtasa_pc_label": "RenderWare 3.6.0.3",
            "coordinate_system": "Z-Up, Right-Handed, 1 unidade = 1 metro. Peds ficam com Root/Pelvis em Z≈0.0, pés em Z≈-1.0 e topo da cabeça em Z≈+0.85 (~1.85m).",
            "blender_conversion": "Ao importar .obj do Blender/Maya/Mixamo (Y-Up), use `input_up_axis: 'y'` em `gta_rig_import_obj_to_dff` para converter (x, y, z) -> (x, -z, y) automaticamente."
        },
        "canonical_gta_sa_bones": bones_table,
        "binary_chunks_reference": {
            "FRAME_LIST (0x000E)": "Árvore de frames (matriz rotação 3x3 row-major + posição + parent_index). Cada frame possui EXTENSION com GTA_FRAME_NAME (0x0253F2FE) e, em peds, HANIM_PLG (0x011E).",
            "HANIM_PLG (0x011E)": "Frame raiz do esqueleto (node_id=0) guarda a tabela completa de bones (bone_id, bone_index, flags PUSH=0x02 / POP=0x01). Sem isso, animações .ifp não movem o personagem.",
            "SKIN_PLG (0x0116)": "Dentro de GEOMETRY->EXTENSION. Armazena num_bones, used_bones, max_weights (1..4), 4 bone_indices (u8) e 4 bone_weights (f32) por vértice, + num_bones matrizes inverse_bind 4x4 row-major.",
            "BIN_MESH_PLG (0x050E)": "Separa os triângulos por índice de material para renderização direta no pipeline D3D9 do GTA SA.",
            "GTA_COLLISION_MODEL (0x0253F2FA)": "Bloco COL3 embutido dentro de CLUMP->EXTENSION — obrigatório em veículos e útil em props autocontidos.",
            "ATOMIC (0x0014)": "Liga um Frame a uma Geometry. Deve ter flags = 0x05 (rpATOMICCOLLISIONTEST | rpATOMICRENDER)."
        },
        "anti_crash_rules": [
            "1. Limite estrito de 65.535 vértices por geometria (índices u16 no RenderWare).",
            "2. Em peds (SkinPLG), a soma dos 4 pesos de CADA vértice DEVE ser 1.0 (use `normalize_all` se houver dúvida).",
            "3. Nenhum `bone_index` pode ser >= `num_bones` e nenhum float pode ser NaN/Infinito.",
            "4. Ao mover/escalar ossos no FrameList de um ped skined, SEMPRE mantenha `sync_skin_bind_pose: true` para recalcular as `inverse_bind_matrices` do SkinPLG.",
            "5. Sempre valide antes de finalizar com `gta_rig_validate(dff_source=..., target_kind='ped'|'vehicle'|'object')` e confirme `game_ready: true`."
        ],
        "vehicle_dummies_reference": [
            "chassis", "chassis_vlo", "wheel_rf_dummy", "wheel_lf_dummy", "wheel_rb_dummy", "wheel_lb_dummy",
            "headlights", "headlights2", "taillights", "taillights2", "exhaust",
            "ped_frontseat", "ped_backseat", "bonnet_dummy", "boot_dummy", "door_lf_dummy", "door_rf_dummy"
        ],
        "workflows": {
            "convert_external_3d_character_glb_mixamo_blender": [
                "1. Inspecione o arquivo `.glb`/`.gltf`/`.obj` com `gta_rig_inspect_external_character(source=...)` para ver os ossos originais detectados (Mixamo, Rigify, Unreal, Unity, VRM) e o mapeamento automático para os 32 bones do GTA SA.",
                "2. Converta o personagem e o esqueleto para RenderWare 3.6 + gere `.txd` automático com `gta_rig_convert_character_skeleton(source=..., model_name='smoke', donor_ped_dff='smoke.dff', transfer_mode='auto', arm_pose_correction_deg=42.0 (se T-Pose), generate_txd=true, save_mode='modloader')`.",
                "3. Se algum osso customizado não tiver sido mapeado automaticamente, passe `bone_mapping_overrides: { 'NomeOsso': 5 }`.",
                "4. Confirme `game_ready: true` com `gta_rig_validate` e teste ao vivo com animações `.ifp`!"
            ],
            "overlay_skin_onto_original_gta_ped_bones": [
                "1. Escolha o personagem base original do jogo cujos ossos serão preservados 100% (ex.: `base_ped_dff='smoke.dff'` ou `'male01.dff'`).",
                "2. Chame `gta_rig_overlay_skin(base_ped_dff='smoke.dff', skin_source='ryder.dff' (ou caminho .glb/.obj/.dff), model_name='smoke', replace_mesh=true (substituir pele) ou false (vestir armadura/roupa por cima!), transfer_mode='auto'|'nearest_vertex_transfer'|'skeleton_convert', fit_to_base_skeleton=true, save_mode='modloader')`.",
                "3. O modo `nearest_vertex_transfer` copia os pesos oficiais da Rockstar da malha original para a nova skin — garantindo dobras naturais nos ombros, cotovelos e joelhos!",
                "4. Valide com `gta_rig_validate` — pronto para instalar no ModLoader!"
            ],
            "import_custom_character_obj": [
                "1. Chame `gta_rig_import_obj_to_dff(obj_path=..., model_name='smoke', target_kind='ped', input_up_axis='y', donor_ped_dff='smoke.dff', fit_to_donor_skeleton=true, save_mode='modloader')`.",
                "2. Opcionalmente suavize articulações com `gta_rig_edit_weights(ops=[{ op: 'smooth_weights', iterations: 2, factor: 0.4 }])`.",
                "3. Crie ou importe a textura `.txd` correspondente com o mesmo nome do material/modelo.",
                "4. Confirme `game_ready: true` com `gta_rig_validate` e teste ao vivo no Modo Diretor ou Rigging Studio!"
            ],
            "customize_existing_ped_proportions_and_skeleton": [
                "1. Inspecione os ossos com `gta_rig_inspect(dff_source='fam1.dff')`.",
                "2. Ajuste proporções corporais com `gta_rig_sculpt_mesh(ops=[{ op: 'scale_bone_region', bone_id: 5, scale: [1.2, 1.2, 1.2] }])` OU edite ossos diretamente com `gta_rig_edit_skeleton(patches=[...], sync_skin_bind_pose=true, deform_mesh=true)`.",
                "3. Valide com `gta_rig_validate` — pronto para jogar no ModLoader!"
            ],
            "import_custom_prop_or_vehicle_with_collision": [
                "1. Compile o OBJ com `gta_rig_import_obj_to_dff(obj_path=..., model_name='meu_prop', target_kind='object', generate_standalone_col=true, embed_col3=true, save_mode='modloader')`.",
                "2. Para veículos, adicione dummies faltantes (rodas, faróis, escapamento) com `gta_rig_edit_skeleton(add_frames=[...])` e embuta a colisão com `gta_rig_embed_col`."
            ]
        }
    })
}
