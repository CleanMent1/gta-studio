//! Tauri IPC commands for the Interactive Character Rigging, Skeleton Manipulation
//! & 3D Modeling Studio (`RiggingStudioView.tsx`).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gta_formats::{parse_col_archive, ColModel, ImgArchive};
use rw_core::{
    build_col3_bytes_from_clump, build_converted_or_overlaid_ped_dff,
    build_txd_bytes_from_textures, compile_obj_to_dff, edit_dff_skeleton, edit_dff_skin_weights,
    embed_col_in_dff, inspect_dff_rig, inspect_external_character, parse_dff,
    parse_dff_as_external_character, parse_external_character_file, sculpt_dff_mesh,
    AddDummyFrameSpec, CharacterConvertOptions, CharacterConvertReport, DffClump, DffRigInspection,
    ExternalCharacterInspection, ExtractedTextureRgba, MeshSculptOp, ObjToDffOptions,
    SkeletonBonePatch, SkinWeightOp, TexDictionary, TxdReadOptions,
};
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::State;

use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{make_file_target, record_change};

const MAX_UNDO_STEPS: usize = 30;

#[derive(Clone)]
pub struct RigCachedTexture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
    pub rgba: Vec<u8>,
}

#[derive(Default)]
pub struct RigStudioSession {
    pub model_name: Option<String>,
    pub source_label: Option<String>,
    pub target_kind: String,
    pub dff_bytes: Option<Vec<u8>>,
    pub undo_stack: Vec<Vec<u8>>,
    pub redo_stack: Vec<Vec<u8>>,
    pub dirty: bool,
    pub texture_cache: HashMap<String, RigCachedTexture>,
}

#[derive(Default)]
pub struct RigStudioState {
    pub inner: Mutex<RigStudioSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigTextureMeta {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigStudioDto {
    pub model_name: Option<String>,
    pub source_label: Option<String>,
    pub target_kind: String,
    pub clump: Option<DffClump>,
    pub inspection: Option<DffRigInspection>,
    pub col_models: Vec<ColModel>,
    pub textures: Vec<RigTextureMeta>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub dirty: bool,
    pub size_bytes: usize,
}

fn build_rig_dto(s: &RigStudioSession) -> Result<RigStudioDto, String> {
    let mut clump = None;
    let mut inspection = None;
    let mut col_models = Vec::new();
    let mut size_bytes = 0usize;

    if let Some(ref bytes) = s.dff_bytes {
        size_bytes = bytes.len();
        let parsed = parse_dff(bytes).map_err(|e| format!("Falha ao decodificar DFF: {e}"))?;
        if let Some(ref emb_col) = parsed.embedded_col_bytes {
            if let Ok(cols) = parse_col_archive(emb_col) {
                col_models = cols;
            }
        }
        let kind = if s.target_kind.is_empty() {
            "auto"
        } else {
            &s.target_kind
        };
        let insp = inspect_dff_rig(bytes, kind)
            .map_err(|e| format!("Falha ao inspecionar rigging DFF: {e}"))?;
        clump = Some(parsed);
        inspection = Some(insp);
    }

    let textures: Vec<RigTextureMeta> = s
        .texture_cache
        .values()
        .map(|t| RigTextureMeta {
            name: t.name.clone(),
            width: t.width,
            height: t.height,
            has_alpha: t.has_alpha,
        })
        .collect();

    Ok(RigStudioDto {
        model_name: s.model_name.clone(),
        source_label: s.source_label.clone(),
        target_kind: if s.target_kind.is_empty() {
            "auto".to_string()
        } else {
            s.target_kind.clone()
        },
        clump,
        inspection,
        col_models,
        textures,
        can_undo: !s.undo_stack.is_empty(),
        can_redo: !s.redo_stack.is_empty(),
        dirty: s.dirty,
        size_bytes,
    })
}

fn find_modloader_file(gta_root: &Path, file_name: &str) -> Option<PathBuf> {
    let ml = gta_root.join("modloader");
    if !ml.is_dir() {
        return None;
    }
    let want = file_name.to_ascii_lowercase();
    let mut stack = vec![ml];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Some(nm) = p.file_name().and_then(|n| n.to_str()) {
                if nm.to_ascii_lowercase() == want {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn find_entry_in_gta(
    gta_root: &Path,
    entry_name: &str,
    prefer_modloader: bool,
) -> Result<(Vec<u8>, String), String> {
    if prefer_modloader {
        if let Some(p) = find_modloader_file(gta_root, entry_name) {
            let bytes =
                fs::read(&p).map_err(|e| format!("Falha ao ler '{}': {e}", p.display()))?;
            return Ok((bytes, format!("ModLoader: {}", p.display())));
        }
    }
    // Search standard GTA SA IMG archives
    let img_candidates = [
        gta_root.join("models").join("gta3.img"),
        gta_root.join("models").join("player.img"),
        gta_root.join("models").join("gta_int.img"),
        gta_root.join("models").join("cutscene.img"),
    ];
    for img_p in img_candidates {
        if !img_p.is_file() {
            continue;
        }
        if let Ok(arc) = ImgArchive::open(&img_p) {
            if let Some(idx) = arc
                .entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(entry_name))
            {
                if let Ok(bytes) = arc.read_entry_bytes(idx) {
                    let fname = img_p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("gta3.img");
                    return Ok((bytes, format!("{fname} -> {entry_name}")));
                }
            }
        }
    }
    if !prefer_modloader {
        if let Some(p) = find_modloader_file(gta_root, entry_name) {
            let bytes =
                fs::read(&p).map_err(|e| format!("Falha ao ler '{}': {e}", p.display()))?;
            return Ok((bytes, format!("ModLoader: {}", p.display())));
        }
    }
    Err(format!(
        "Arquivo '{entry_name}' não encontrado nos arquivos IMG ou ModLoader do GTA."
    ))
}

fn populate_textures_for_model(
    cache: &mut HashMap<String, RigCachedTexture>,
    gta_root: Option<&Path>,
    txd_candidates: &[String],
    prefer_modloader: bool,
) {
    cache.clear();
    let Some(root) = gta_root else { return };
    for cand in txd_candidates {
        let txd_file = if cand.to_ascii_lowercase().ends_with(".txd") {
            cand.clone()
        } else {
            format!("{cand}.txd")
        };
        if let Ok((bytes, _)) = find_entry_in_gta(root, &txd_file, prefer_modloader) {
            if let Ok(dict) = TexDictionary::from_bytes(&bytes, TxdReadOptions::default()) {
                for tex in dict.textures {
                    let key = tex.name.to_ascii_lowercase();
                    if cache.contains_key(&key) {
                        continue;
                    }
                    if let Some(m0) = tex.mipmaps.first() {
                        let has_alpha =
                            tex.has_alpha || m0.rgba.chunks_exact(4).any(|px| px[3] < 250);
                        cache.insert(
                            key,
                            RigCachedTexture {
                                name: tex.name,
                                width: m0.width,
                                height: m0.height,
                                has_alpha,
                                rgba: m0.rgba.clone(),
                            },
                        );
                    }
                }
            }
        }
    }
}

fn push_undo(s: &mut RigStudioSession) {
    if let Some(cur) = s.dff_bytes.clone() {
        s.undo_stack.push(cur);
        if s.undo_stack.len() > MAX_UNDO_STEPS {
            s.undo_stack.remove(0);
        }
        s.redo_stack.clear();
    }
}

#[tauri::command]
pub fn rig_get_state(state: State<'_, RigStudioState>) -> Result<RigStudioDto, String> {
    let s = state.inner.lock().map_err(|e| e.to_string())?;
    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_get_texture_rgba(
    state: State<'_, RigStudioState>,
    texture_name: String,
) -> Result<Response, String> {
    let s = state.inner.lock().map_err(|e| e.to_string())?;
    let key = texture_name.trim().to_ascii_lowercase();
    let tex = s
        .texture_cache
        .get(&key)
        .ok_or_else(|| format!("Textura '{texture_name}' não está em cache."))?;
    Ok(Response::new(tex.rgba.clone()))
}

#[tauri::command]
pub fn rig_load_model(
    state: State<'_, RigStudioState>,
    catalog_state: State<'_, CatalogState>,
    source: String,
    target_kind: Option<String>,
    prefer_modloader: Option<bool>,
) -> Result<RigStudioDto, String> {
    let prefer_ml = prefer_modloader.unwrap_or(true);
    let (gta_root, txd_cands) = {
        let cat = catalog_state.inner.lock().map_err(|e| e.to_string())?;
        let root = cat.root_dir.as_deref().map(PathBuf::from);
        let stem = Path::new(&source)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&source)
            .to_ascii_lowercase();
        let mut cands = Vec::new();
        if let Some(m) = cat
            .models
            .iter()
            .find(|m| m.model_name.eq_ignore_ascii_case(&stem))
        {
            cands.push(m.txd_name.clone());
            let rel = cat.resolve_txd_relations(&m.txd_name);
            cands.extend(rel.parent_chain);
        }
        if !cands.iter().any(|c| c.eq_ignore_ascii_case(&stem)) {
            cands.push(stem);
        }
        (root, cands)
    };

    let (bytes, resolved_label, model_name) = if Path::new(&source).is_file() {
        let p = Path::new(&source);
        let b = fs::read(p).map_err(|e| format!("Falha ao abrir '{}': {e}", p.display()))?;
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("model")
            .to_string();
        (b, p.display().to_string(), stem)
    } else {
        let root = gta_root.as_deref().ok_or_else(|| {
            "Abra primeiro a pasta do GTA San Andreas no GTA Studio para carregar modelos do catálogo."
                .to_string()
        })?;
        let fname = if source.to_ascii_lowercase().ends_with(".dff") {
            source.clone()
        } else {
            format!("{source}.dff")
        };
        let (b, label) = find_entry_in_gta(root, &fname, prefer_ml)?;
        let stem = Path::new(&fname)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("model")
            .to_string();
        (b, label, stem)
    };

    // Validate readable DFF before committing to session
    let _ = parse_dff(&bytes).map_err(|e| format!("DFF inválido: {e}"))?;

    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    s.model_name = Some(model_name);
    s.source_label = Some(resolved_label);
    s.target_kind = target_kind.unwrap_or_else(|| "auto".to_string());
    s.dff_bytes = Some(bytes);
    s.undo_stack.clear();
    s.redo_stack.clear();
    s.dirty = false;
    populate_textures_for_model(&mut s.texture_cache, gta_root.as_deref(), &txd_cands, prefer_ml);

    // Also try sibling .txd on disk when loading a standalone .dff file
    if Path::new(&source).is_file() {
        let sib_txd = Path::new(&source).with_extension("txd");
        if sib_txd.is_file() {
            if let Ok(tb) = fs::read(&sib_txd) {
                if let Ok(dict) = TexDictionary::from_bytes(&tb, TxdReadOptions::default()) {
                    for tex in dict.textures {
                        if let Some(m0) = tex.mipmaps.first() {
                            let has_alpha =
                                tex.has_alpha || m0.rgba.chunks_exact(4).any(|px| px[3] < 250);
                            s.texture_cache.insert(
                                tex.name.to_ascii_lowercase(),
                                RigCachedTexture {
                                    name: tex.name,
                                    width: m0.width,
                                    height: m0.height,
                                    has_alpha,
                                    rgba: m0.rgba.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_import_obj(
    state: State<'_, RigStudioState>,
    catalog_state: State<'_, CatalogState>,
    obj_path: String,
    model_name: String,
    target_kind: String,
    input_up_axis: String,
    donor_ped_dff: Option<String>,
    default_texture: Option<String>,
    scale: Option<f32>,
    fit_to_donor_skeleton: Option<bool>,
    center_base_at_origin: Option<bool>,
    embed_col3: Option<bool>,
) -> Result<RigStudioDto, String> {
    let p = Path::new(&obj_path);
    if !p.is_file() {
        return Err(format!("Arquivo OBJ não encontrado: '{obj_path}'"));
    }
    let obj_text = fs::read_to_string(p).map_err(|e| format!("Falha ao ler OBJ: {e}"))?;
    let mtl_text = fs::read_to_string(p.with_extension("mtl")).ok();

    let gta_root = {
        let cat = catalog_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.as_deref().map(PathBuf::from)
    };

    let mut donor_bytes: Option<Vec<u8>> = None;
    if let Some(ref dsrc) = donor_ped_dff.filter(|x| !x.trim().is_empty()) {
        if Path::new(dsrc).is_file() {
            donor_bytes = Some(fs::read(dsrc).map_err(|e| format!("Falha ao ler doador: {e}"))?);
        } else if let Some(ref root) = gta_root {
            let fname = if dsrc.to_ascii_lowercase().ends_with(".dff") {
                dsrc.clone()
            } else {
                format!("{dsrc}.dff")
            };
            let (b, _) = find_entry_in_gta(root, &fname, true)?;
            donor_bytes = Some(b);
        }
    } else if target_kind.eq_ignore_ascii_case("ped") {
        if let Some(ref root) = gta_root {
            for fb in ["male01.dff", "smoke.dff", "fam1.dff"] {
                if let Ok((b, _)) = find_entry_in_gta(root, fb, true) {
                    donor_bytes = Some(b);
                    break;
                }
            }
        }
    }

    let sc = scale.unwrap_or(1.0);
    let opts = ObjToDffOptions {
        model_name: model_name.clone(),
        target_kind: target_kind.clone(),
        input_up_axis,
        scale: [sc, sc, sc],
        default_texture,
        mtl_text,
        fit_to_donor_skeleton: fit_to_donor_skeleton.unwrap_or(true),
        center_base_at_origin: center_base_at_origin.unwrap_or(!target_kind.eq_ignore_ascii_case("ped")),
        day_prelight: [215, 215, 215, 255],
        night_prelight_scale: 0.45,
        auto_rig_sharpness: 5.5,
        embed_col3: embed_col3.unwrap_or(target_kind.eq_ignore_ascii_case("vehicle")),
    };

    let (dff_bytes, _report) = compile_obj_to_dff(&obj_text, &opts, donor_bytes.as_deref())
        .map_err(|e| format!("Falha ao compilar OBJ -> DFF: {e}"))?;

    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    push_undo(&mut s);
    s.model_name = Some(model_name);
    s.source_label = Some(format!("OBJ Import: {}", p.display()));
    s.target_kind = target_kind;
    s.dff_bytes = Some(dff_bytes);
    s.dirty = true;
    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_apply_skeleton_edit(
    state: State<'_, RigStudioState>,
    patches: Vec<SkeletonBonePatch>,
    add_frames: Option<Vec<AddDummyFrameSpec>>,
    sync_skin_bind_pose: Option<bool>,
    deform_mesh: Option<bool>,
) -> Result<RigStudioDto, String> {
    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let cur = s
        .dff_bytes
        .as_ref()
        .ok_or_else(|| "Nenhum modelo DFF carregado no Estúdio de Rigging.".to_string())?;
    let (edited, _) = edit_dff_skeleton(
        cur,
        &patches,
        add_frames.as_deref().unwrap_or(&[]),
        sync_skin_bind_pose.unwrap_or(true),
        deform_mesh.unwrap_or(true),
    )
    .map_err(|e| format!("Falha ao editar esqueleto: {e}"))?;
    push_undo(&mut s);
    s.dff_bytes = Some(edited);
    s.dirty = true;
    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_apply_weight_edit(
    state: State<'_, RigStudioState>,
    geometry_index: Option<usize>,
    ops: Vec<SkinWeightOp>,
) -> Result<RigStudioDto, String> {
    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let cur = s
        .dff_bytes
        .as_ref()
        .ok_or_else(|| "Nenhum modelo DFF carregado no Estúdio de Rigging.".to_string())?;
    let (edited, _) = edit_dff_skin_weights(cur, geometry_index.unwrap_or(0), &ops)
        .map_err(|e| format!("Falha ao editar pesos SkinPLG: {e}"))?;
    push_undo(&mut s);
    s.dff_bytes = Some(edited);
    s.dirty = true;
    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_apply_mesh_sculpt(
    state: State<'_, RigStudioState>,
    geometry_index: Option<usize>,
    ops: Vec<MeshSculptOp>,
    recompute_normals: Option<bool>,
) -> Result<RigStudioDto, String> {
    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let cur = s
        .dff_bytes
        .as_ref()
        .ok_or_else(|| "Nenhum modelo DFF carregado no Estúdio de Rigging.".to_string())?;
    let (edited, _) = sculpt_dff_mesh(
        cur,
        geometry_index.unwrap_or(0),
        &ops,
        recompute_normals.unwrap_or(true),
    )
    .map_err(|e| format!("Falha ao esculpir malha 3D: {e}"))?;
    push_undo(&mut s);
    s.dff_bytes = Some(edited);
    s.dirty = true;
    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_generate_embed_col(
    state: State<'_, RigStudioState>,
    surface_material: Option<u8>,
) -> Result<RigStudioDto, String> {
    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let cur = s
        .dff_bytes
        .as_ref()
        .ok_or_else(|| "Nenhum modelo DFF carregado.".to_string())?;
    let clump = parse_dff(cur).map_err(|e| format!("Erro ao decodificar DFF: {e}"))?;
    let mname = s.model_name.as_deref().unwrap_or("model");
    let (col_bytes, _) = build_col3_bytes_from_clump(&clump, mname, surface_material.unwrap_or(0))
        .map_err(|e| format!("Falha ao gerar COL3: {e}"))?;
    let edited =
        embed_col_in_dff(cur, &col_bytes).map_err(|e| format!("Falha ao embutir COL3: {e}"))?;
    push_undo(&mut s);
    s.dff_bytes = Some(edited);
    s.dirty = true;
    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_undo(state: State<'_, RigStudioState>) -> Result<RigStudioDto, String> {
    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let prev = s
        .undo_stack
        .pop()
        .ok_or_else(|| "Nada para desfazer.".to_string())?;
    if let Some(cur) = s.dff_bytes.take() {
        s.redo_stack.push(cur);
    }
    s.dff_bytes = Some(prev);
    s.dirty = true;
    build_rig_dto(&s)
}

#[tauri::command]
pub fn rig_redo(state: State<'_, RigStudioState>) -> Result<RigStudioDto, String> {
    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let next = s
        .redo_stack
        .pop()
        .ok_or_else(|| "Nada para refazer.".to_string())?;
    if let Some(cur) = s.dff_bytes.take() {
        s.undo_stack.push(cur);
    }
    s.dff_bytes = Some(next);
    s.dirty = true;
    build_rig_dto(&s)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigSaveResult {
    pub dff_path: String,
    pub col_path: Option<String>,
    pub txd_path: Option<String>,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigConvertOutcome {
    pub state: RigStudioDto,
    pub report: CharacterConvertReport,
}

fn cache_to_extracted_textures(cache: &HashMap<String, RigCachedTexture>) -> Vec<ExtractedTextureRgba> {
    cache
        .values()
        .map(|t| ExtractedTextureRgba {
            name: t.name.clone(),
            width: t.width,
            height: t.height,
            has_alpha: t.has_alpha,
            rgba: t.rgba.clone(),
        })
        .collect()
}

fn merge_extracted_textures_into_cache(
    cache: &mut HashMap<String, RigCachedTexture>,
    extracted: &[ExtractedTextureRgba],
    clear_first: bool,
) {
    if clear_first {
        cache.clear();
    }
    for t in extracted {
        cache.insert(
            t.name.to_ascii_lowercase(),
            RigCachedTexture {
                name: t.name.clone(),
                width: t.width,
                height: t.height,
                has_alpha: t.has_alpha,
                rgba: t.rgba.clone(),
            },
        );
    }
}

#[tauri::command]
pub fn rig_inspect_external_character(
    catalog_state: State<'_, CatalogState>,
    source: String,
) -> Result<ExternalCharacterInspection, String> {
    let trimmed = source.trim();
    let p = Path::new(trimmed);
    let asset = if p.is_file() {
        parse_external_character_file(p)
            .map_err(|e| format!("Falha ao ler modelo 3D '{}': {e}", p.display()))?
    } else {
        let gta_root = {
            let cat = catalog_state.inner.lock().map_err(|e| e.to_string())?;
            cat.root_dir
                .as_deref()
                .map(PathBuf::from)
                .ok_or_else(|| "Abra primeiro a pasta do GTA San Andreas.".to_string())?
        };
        let fname = if trimmed.to_ascii_lowercase().ends_with(".dff") {
            trimmed.to_string()
        } else {
            format!("{trimmed}.dff")
        };
        let (bytes, _) = find_entry_in_gta(&gta_root, &fname, true)?;
        parse_dff_as_external_character(&bytes)
            .map_err(|e| format!("Falha ao decodificar DFF '{fname}': {e}"))?
    };
    Ok(inspect_external_character(&asset))
}

#[tauri::command]
pub fn rig_convert_external_character(
    state: State<'_, RigStudioState>,
    catalog_state: State<'_, CatalogState>,
    source: String,
    donor_ped_dff: Option<String>,
    options: CharacterConvertOptions,
) -> Result<RigConvertOutcome, String> {
    let gta_root = {
        let cat = catalog_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.as_deref().map(PathBuf::from)
    };

    let trimmed = source.trim();
    let p = Path::new(trimmed);
    let asset = if p.is_file() {
        parse_external_character_file(p)
            .map_err(|e| format!("Falha ao ler personagem 3D '{}': {e}", p.display()))?
    } else {
        let root = gta_root
            .as_deref()
            .ok_or_else(|| "Abra primeiro a pasta do GTA San Andreas.".to_string())?;
        let fname = if trimmed.to_ascii_lowercase().ends_with(".dff") {
            trimmed.to_string()
        } else {
            format!("{trimmed}.dff")
        };
        let (bytes, _) = find_entry_in_gta(root, &fname, true)?;
        parse_dff_as_external_character(&bytes)
            .map_err(|e| format!("Falha ao decodificar DFF '{fname}': {e}"))?
    };

    // Resolve donor GTA SA ped skeleton
    let donor_bytes = if let Some(ref dsrc) = donor_ped_dff.filter(|x| !x.trim().is_empty()) {
        if Path::new(dsrc).is_file() {
            fs::read(dsrc).map_err(|e| format!("Falha ao ler doador '{dsrc}': {e}"))?
        } else {
            let root = gta_root
                .as_deref()
                .ok_or_else(|| "Abra primeiro a pasta do GTA para usar ped doador do jogo.".to_string())?;
            let fname = if dsrc.to_ascii_lowercase().ends_with(".dff") {
                dsrc.clone()
            } else {
                format!("{dsrc}.dff")
            };
            find_entry_in_gta(root, &fname, true)?.0
        }
    } else {
        let root = gta_root
            .as_deref()
            .ok_or_else(|| "Informe um ped doador ou abra a pasta do GTA SA.".to_string())?;
        let mut found = None;
        for fb in ["male01.dff", "smoke.dff", "fam1.dff"] {
            if let Ok((b, _)) = find_entry_in_gta(root, fb, true) {
                found = Some(b);
                break;
            }
        }
        found.ok_or_else(|| "Nenhum ped padrão encontrado no GTA SA.".to_string())?
    };

    let (dff_bytes, report) = build_converted_or_overlaid_ped_dff(&donor_bytes, &asset, &options)
        .map_err(|e| format!("Falha ao converter esqueleto para padrão GTA SA: {e}"))?;

    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    push_undo(&mut s);
    s.model_name = Some(options.model_name.clone());
    s.source_label = Some(format!(
        "Convertido ({} -> GTA SA 32 bones): {}",
        report.detected_convention, trimmed
    ));
    s.target_kind = "ped".to_string();
    s.dff_bytes = Some(dff_bytes);
    s.dirty = true;
    merge_extracted_textures_into_cache(&mut s.texture_cache, &asset.textures, true);

    let dto = build_rig_dto(&s)?;
    Ok(RigConvertOutcome { state: dto, report })
}

#[tauri::command]
pub fn rig_overlay_skin_onto_current(
    state: State<'_, RigStudioState>,
    catalog_state: State<'_, CatalogState>,
    skin_source: String,
    options: CharacterConvertOptions,
    prefer_modloader: Option<bool>,
) -> Result<RigConvertOutcome, String> {
    let prefer_ml = prefer_modloader.unwrap_or(true);
    let (gta_root, skin_txd_cands) = {
        let cat = catalog_state.inner.lock().map_err(|e| e.to_string())?;
        let root = cat.root_dir.as_deref().map(PathBuf::from);
        let stem = Path::new(&skin_source)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&skin_source)
            .to_ascii_lowercase();
        let mut cands = Vec::new();
        if let Some(m) = cat
            .models
            .iter()
            .find(|m| m.model_name.eq_ignore_ascii_case(&stem))
        {
            cands.push(m.txd_name.clone());
            cands.extend(cat.resolve_txd_relations(&m.txd_name).parent_chain);
        }
        if !cands.iter().any(|c| c.eq_ignore_ascii_case(&stem)) {
            cands.push(stem);
        }
        (root, cands)
    };

    let trimmed = skin_source.trim();
    let p = Path::new(trimmed);
    let is_disk_file = p.is_file();
    let asset = if is_disk_file {
        parse_external_character_file(p)
            .map_err(|e| format!("Falha ao ler skin '{}': {e}", p.display()))?
    } else {
        let root = gta_root
            .as_deref()
            .ok_or_else(|| "Abra primeiro a pasta do GTA San Andreas.".to_string())?;
        let fname = if trimmed.to_ascii_lowercase().ends_with(".dff") {
            trimmed.to_string()
        } else {
            format!("{trimmed}.dff")
        };
        let (bytes, _) = find_entry_in_gta(root, &fname, prefer_ml)?;
        parse_dff_as_external_character(&bytes)
            .map_err(|e| format!("Falha ao decodificar DFF '{fname}': {e}"))?
    };

    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let base_bytes = s
        .dff_bytes
        .clone()
        .ok_or_else(|| {
            "Carregue primeiro o personagem original do GTA (base) no Estúdio antes de sobrepor uma skin."
                .to_string()
        })?;

    let (dff_bytes, report) = build_converted_or_overlaid_ped_dff(&base_bytes, &asset, &options)
        .map_err(|e| format!("Falha ao sobrepor skin sobre o esqueleto atual: {e}"))?;

    push_undo(&mut s);
    s.dff_bytes = Some(dff_bytes);
    s.dirty = true;
    s.target_kind = "ped".to_string();

    // Load textures from the overlaid skin (either embedded in GLB/MTL, sibling TXD, or GTA catalog TXD!)
    if options.replace_mesh {
        s.texture_cache.clear();
    }
    merge_extracted_textures_into_cache(&mut s.texture_cache, &asset.textures, false);

    if is_disk_file {
        let sib_txd = p.with_extension("txd");
        if sib_txd.is_file() {
            if let Ok(tb) = fs::read(&sib_txd) {
                if let Ok(dict) = TexDictionary::from_bytes(&tb, TxdReadOptions::default()) {
                    for tex in dict.textures {
                        if let Some(m0) = tex.mipmaps.first() {
                            let has_alpha =
                                tex.has_alpha || m0.rgba.chunks_exact(4).any(|px| px[3] < 250);
                            s.texture_cache.insert(
                                tex.name.to_ascii_lowercase(),
                                RigCachedTexture {
                                    name: tex.name,
                                    width: m0.width,
                                    height: m0.height,
                                    has_alpha,
                                    rgba: m0.rgba.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }
    } else if let Some(ref root) = gta_root {
        for cand in &skin_txd_cands {
            let txd_file = if cand.to_ascii_lowercase().ends_with(".txd") {
                cand.clone()
            } else {
                format!("{cand}.txd")
            };
            if let Ok((tb, _)) = find_entry_in_gta(root, &txd_file, prefer_ml) {
                if let Ok(dict) = TexDictionary::from_bytes(&tb, TxdReadOptions::default()) {
                    for tex in dict.textures {
                        if let Some(m0) = tex.mipmaps.first() {
                            let has_alpha =
                                tex.has_alpha || m0.rgba.chunks_exact(4).any(|px| px[3] < 250);
                            s.texture_cache.insert(
                                tex.name.to_ascii_lowercase(),
                                RigCachedTexture {
                                    name: tex.name,
                                    width: m0.width,
                                    height: m0.height,
                                    has_alpha,
                                    rgba: m0.rgba.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    let dto = build_rig_dto(&s)?;
    Ok(RigConvertOutcome { state: dto, report })
}

#[tauri::command]
pub fn rig_save_to_modloader(
    state: State<'_, RigStudioState>,
    catalog_state: State<'_, CatalogState>,
    mod_folder: Option<String>,
    file_stem_override: Option<String>,
    also_save_standalone_col: Option<bool>,
    also_save_txd: Option<bool>,
) -> Result<RigSaveResult, String> {
    let gta_root = {
        let cat = catalog_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir
            .as_deref()
            .map(PathBuf::from)
            .ok_or_else(|| "Abra primeiro a pasta do GTA San Andreas.".to_string())?
    };

    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let bytes = s
        .dff_bytes
        .clone()
        .ok_or_else(|| "Nenhum modelo DFF carregado.".to_string())?;
    let stem = file_stem_override
        .filter(|x| !x.trim().is_empty())
        .or_else(|| s.model_name.clone())
        .unwrap_or_else(|| "custom_model".to_string());

    let folder_clean = mod_folder
        .as_deref()
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .unwrap_or("gta-studio");
    let ml_root = gta_root.join("modloader").join(folder_clean);
    fs::create_dir_all(&ml_root)
        .map_err(|e| format!("Falha ao criar pasta ModLoader '{}': {e}", ml_root.display()))?;

    let dff_dest = ml_root.join(format!("{stem}.dff"));
    fs::write(&dff_dest, &bytes)
        .map_err(|e| format!("Falha ao gravar '{}': {e}", dff_dest.display()))?;
    let dff_rel = dff_dest
        .strip_prefix(&gta_root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| dff_dest.display().to_string());

    let mut col_path = None;
    let mut txd_path = None;
    let mut targets = vec![make_file_target(&dff_dest)];
    if also_save_standalone_col.unwrap_or(false) {
        let clump = parse_dff(&bytes).map_err(|e| format!("Falha ao ler DFF: {e}"))?;
        let (col_bytes, _) = build_col3_bytes_from_clump(&clump, &stem, 0)
            .map_err(|e| format!("Falha ao gerar COL3: {e}"))?;
        let col_dest = ml_root.join(format!("{stem}.col"));
        fs::write(&col_dest, &col_bytes)
            .map_err(|e| format!("Falha ao gravar '{}': {e}", col_dest.display()))?;
        let col_rel = col_dest
            .strip_prefix(&gta_root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| col_dest.display().to_string());
        targets.push(make_file_target(&col_dest));
        col_path = Some(col_rel);
    }

    if also_save_txd.unwrap_or(false) && !s.texture_cache.is_empty() {
        let extracted = cache_to_extracted_textures(&s.texture_cache);
        let txd_bytes = build_txd_bytes_from_textures(&extracted, 512)
            .map_err(|e| format!("Falha ao gerar TXD: {e}"))?;
        let txd_dest = ml_root.join(format!("{stem}.txd"));
        fs::write(&txd_dest, &txd_bytes)
            .map_err(|e| format!("Falha ao gravar '{}': {e}", txd_dest.display()))?;
        let txd_rel = txd_dest
            .strip_prefix(&gta_root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| txd_dest.display().to_string());
        targets.push(make_file_target(&txd_dest));
        txd_path = Some(txd_rel);
    }

    record_change(
        gta_root.to_str(),
        "rig",
        "Salvar Modelo Rigged/3D no ModLoader",
        format!(
            "Salvo {stem}.dff ({} bytes){}{}",
            bytes.len(),
            if col_path.is_some() { " + .col" } else { "" },
            if txd_path.is_some() { " + .txd" } else { "" }
        ),
        None,
        true,
        targets,
    );
    s.dirty = false;

    Ok(RigSaveResult {
        dff_path: dff_rel,
        col_path,
        txd_path,
        size_bytes: bytes.len(),
    })
}

#[tauri::command]
pub fn rig_save_to_disk(
    state: State<'_, RigStudioState>,
    output_path: String,
    also_save_standalone_col: Option<bool>,
    also_save_txd: Option<bool>,
) -> Result<RigSaveResult, String> {
    let mut s = state.inner.lock().map_err(|e| e.to_string())?;
    let bytes = s
        .dff_bytes
        .clone()
        .ok_or_else(|| "Nenhum modelo DFF carregado.".to_string())?;
    let dest = PathBuf::from(&output_path);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta: {e}"))?;
    }
    fs::write(&dest, &bytes).map_err(|e| format!("Falha ao gravar DFF: {e}"))?;

    let mut col_path = None;
    let mut txd_path = None;
    if also_save_standalone_col.unwrap_or(false) {
        let clump = parse_dff(&bytes).map_err(|e| format!("Falha ao ler DFF: {e}"))?;
        let stem = dest
            .file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or("model");
        let (col_bytes, _) = build_col3_bytes_from_clump(&clump, stem, 0)
            .map_err(|e| format!("Falha ao gerar COL3: {e}"))?;
        let col_dest = dest.with_extension("col");
        fs::write(&col_dest, &col_bytes).map_err(|e| format!("Falha ao gravar COL3: {e}"))?;
        col_path = Some(col_dest.display().to_string());
    }

    if also_save_txd.unwrap_or(false) && !s.texture_cache.is_empty() {
        let extracted = cache_to_extracted_textures(&s.texture_cache);
        let txd_bytes = build_txd_bytes_from_textures(&extracted, 512)
            .map_err(|e| format!("Falha ao gerar TXD: {e}"))?;
        let txd_dest = dest.with_extension("txd");
        fs::write(&txd_dest, &txd_bytes).map_err(|e| format!("Falha ao gravar TXD: {e}"))?;
        txd_path = Some(txd_dest.display().to_string());
    }

    s.dirty = false;
    Ok(RigSaveResult {
        dff_path: dest.display().to_string(),
        col_path,
        txd_path,
        size_bytes: bytes.len(),
    })
}

#[tauri::command]
pub fn rig_export_obj(
    state: State<'_, RigStudioState>,
    output_obj_path: String,
) -> Result<String, String> {
    let s = state.inner.lock().map_err(|e| e.to_string())?;
    let bytes = s
        .dff_bytes
        .as_ref()
        .ok_or_else(|| "Nenhum modelo DFF carregado.".to_string())?;
    let clump = parse_dff(bytes).map_err(|e| format!("Falha ao decodificar DFF: {e}"))?;
    let out_p = Path::new(&output_obj_path);
    if let Some(parent) = out_p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta: {e}"))?;
    }

    let mut obj = format!(
        "# Exported by GTA Studio Rigging & 3D Studio ({})\n",
        s.model_name.as_deref().unwrap_or("model")
    );
    let mut v_base = 1usize;
    let mut vt_base = 1usize;
    let mut vn_base = 1usize;
    for (gi, g) in clump.geometries.iter().enumerate() {
        obj.push_str(&format!("\ng geom_{gi}\n"));
        let nv = g.positions.len() / 3;
        for i in 0..nv {
            obj.push_str(&format!(
                "v {:.5} {:.5} {:.5}\n",
                g.positions[i * 3],
                g.positions[i * 3 + 1],
                g.positions[i * 3 + 2]
            ));
        }
        let has_uv = g.uvs.len() >= nv * 2;
        if has_uv {
            for i in 0..nv {
                obj.push_str(&format!("vt {:.5} {:.5}\n", g.uvs[i * 2], 1.0 - g.uvs[i * 2 + 1]));
            }
        }
        let has_n = g.normals.len() >= nv * 3;
        if has_n {
            for i in 0..nv {
                obj.push_str(&format!(
                    "vn {:.5} {:.5} {:.5}\n",
                    g.normals[i * 3],
                    g.normals[i * 3 + 1],
                    g.normals[i * 3 + 2]
                ));
            }
        }
        for sp in &g.splits {
            let mname = g
                .materials
                .get(sp.material_index)
                .and_then(|m| m.diffuse_texture.as_deref())
                .unwrap_or("default");
            obj.push_str(&format!("usemtl {mname}\n"));
            for tri in sp.indices.chunks_exact(3) {
                let fmt = |idx: u32| {
                    let v = v_base + idx as usize;
                    match (has_uv, has_n) {
                        (true, true) => format!("{v}/{}/{}", vt_base + idx as usize, vn_base + idx as usize),
                        (true, false) => format!("{v}/{}", vt_base + idx as usize),
                        (false, true) => format!("{v}//{}", vn_base + idx as usize),
                        (false, false) => format!("{v}"),
                    }
                };
                obj.push_str(&format!("f {} {} {}\n", fmt(tri[0]), fmt(tri[1]), fmt(tri[2])));
            }
        }
        v_base += nv;
        if has_uv {
            vt_base += nv;
        }
        if has_n {
            vn_base += nv;
        }
    }
    fs::write(out_p, obj.as_bytes()).map_err(|e| format!("Falha ao gravar OBJ: {e}"))?;
    Ok(out_p.display().to_string())
}
