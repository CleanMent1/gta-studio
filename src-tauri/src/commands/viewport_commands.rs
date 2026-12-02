use crate::commands::catalog_commands::CatalogState;
use crate::commands::img_commands::ImgState;
use crate::commands::txd_commands::AppState;
use gta_formats::{parse_col_archive, ColModel, GameCatalog, ImgArchive};
use rw_core::{parse_dff, DffClump, TexDictionary, TxdReadOptions};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::ipc::Response;
use tauri::State;

#[derive(Clone)]
pub struct CachedTexture {
    pub name: String,
    pub source: String,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
    pub rgba: Vec<u8>,
}

#[derive(Default)]
pub struct ViewportSession {
    pub dff_name: Option<String>,
    pub dff_source_path: Option<String>,
    pub clump: Option<DffClump>,
    /// Auto-resolved / manually attached TXDs (lowest to highest priority before live editor TXD)
    pub attached_txds: Vec<(String, TexDictionary)>,
    /// Final resolved RGBA cache (`lowercase_name -> CachedTexture`)
    pub texture_cache: HashMap<String, CachedTexture>,
    pub resolved_txd_sources: Vec<String>,
    /// Every texture of every TXD feeding the model, per source (rebuilt with the cache).
    pub txd_sources: Vec<ViewportTxdSource>,
    /// Where a source label's TXD lives when the label alone cannot say it
    /// (`path` on disk, or `archive.img::entry` for a TXD inside an IMG).
    pub txd_locations: HashMap<String, String>,
    /// Loaded collision models (from embedded DFF 0x0253F2FA or external/IMG `.col`)
    pub col_source: Option<String>,
    pub col_models: Vec<ColModel>,
}

#[derive(Default)]
pub struct ViewportState {
    pub inner: Mutex<ViewportSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportTextureBinding {
    pub name: String,
    pub found: bool,
    pub source: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub has_alpha: bool,
}

/// One texture inside a TXD that feeds the viewport model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportTxdTexture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
    /// This copy is the one the model renders (a higher-priority TXD may shadow it).
    pub effective: bool,
    /// The model's materials reference this texture name.
    pub used_by_model: bool,
}

/// A TXD feeding the viewport model with all of its textures, in priority order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportTxdSource {
    pub label: String,
    /// The live Editor TXD document (edits here show on the model immediately).
    pub is_editor: bool,
    pub textures: Vec<ViewportTxdTexture>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewportSceneDto {
    pub dff_name: Option<String>,
    pub dff_source_path: Option<String>,
    pub clump: Option<DffClump>,
    pub total_vertices: usize,
    pub total_triangles: usize,
    pub has_day_colors: bool,
    pub has_night_colors: bool,
    pub total_2dfx_lights: usize,
    pub resolved_txd_sources: Vec<String>,
    pub textures: Vec<ViewportTextureBinding>,
    pub txd_sources: Vec<ViewportTxdSource>,
    pub col_source: Option<String>,
    pub col_models: Vec<ColModel>,
}

fn list_txd_textures(txd: &TexDictionary) -> Vec<ViewportTxdTexture> {
    txd.textures
        .iter()
        .filter_map(|tex| {
            let m0 = tex.mipmaps.first()?;
            Some(ViewportTxdTexture {
                name: tex.name.clone(),
                width: m0.width,
                height: m0.height,
                has_alpha: tex.has_alpha,
                effective: false,
                used_by_model: false,
            })
        })
        .collect()
}

fn insert_txd_into_cache(
    cache: &mut HashMap<String, CachedTexture>,
    txd: &TexDictionary,
    source_label: &str,
    overwrite: bool,
) {
    for tex in &txd.textures {
        let key = tex.name.to_ascii_lowercase();
        if !overwrite && cache.contains_key(&key) {
            continue;
        }
        if let Some(m0) = tex.mipmaps.first() {
            let has_alpha = tex.has_alpha || m0.rgba.chunks_exact(4).any(|px| px[3] < 250);
            cache.insert(
                key,
                CachedTexture {
                    name: tex.name.clone(),
                    source: source_label.to_string(),
                    width: m0.width,
                    height: m0.height,
                    has_alpha,
                    rgba: m0.rgba.clone(),
                },
            );
        }
    }
}

pub(crate) fn rebuild_texture_cache(
    session: &mut ViewportSession,
    editor_txd: Option<(&TexDictionary, String)>,
) {
    session.texture_cache.clear();
    let mut sources = Vec::new();
    let mut seen_src = HashSet::new();
    let mut txd_sources = Vec::new();

    // Priority 1: Live Editor TXD (so edits in Editor TXD reflect immediately in 3D!)
    if let Some((doc, label)) = editor_txd {
        insert_txd_into_cache(&mut session.texture_cache, doc, &label, true);
        txd_sources.push(ViewportTxdSource {
            label: label.clone(),
            is_editor: true,
            textures: list_txd_textures(doc),
        });
        if seen_src.insert(label.clone()) {
            sources.push(label);
        }
    }

    // Priority 2+: Attached / Auto-resolved TXDs in order
    for (label, doc) in &session.attached_txds {
        insert_txd_into_cache(&mut session.texture_cache, doc, label, false);
        txd_sources.push(ViewportTxdSource {
            label: label.clone(),
            is_editor: false,
            textures: list_txd_textures(doc),
        });
        if seen_src.insert(label.clone()) {
            sources.push(label.clone());
        }
    }

    // A texture copy is effective when the cache entry for its name came from this source;
    // only the first source with a given label counts (labels can repeat across lookups).
    let mut claimed = HashSet::new();
    for src in &mut txd_sources {
        for t in &mut src.textures {
            let key = t.name.to_ascii_lowercase();
            t.effective = session
                .texture_cache
                .get(&key)
                .is_some_and(|c| c.source == src.label)
                && claimed.insert(key);
        }
    }

    session.txd_sources = txd_sources;
    session.resolved_txd_sources = sources;
}

pub(crate) fn build_scene_dto(session: &ViewportSession) -> ViewportSceneDto {
    let mut textures = Vec::new();
    let mut total_vertices = 0usize;
    let mut total_triangles = 0usize;
    let mut has_day_colors = false;
    let mut has_night_colors = false;
    let mut total_2dfx_lights = 0usize;

    if let Some(ref clump) = session.clump {
        total_vertices = clump.total_vertices();
        total_triangles = clump.total_triangles();
        has_day_colors = clump.geometries.iter().any(|g| !g.day_colors.is_empty());
        has_night_colors = clump.geometries.iter().any(|g| !g.night_colors.is_empty());
        total_2dfx_lights = clump
            .geometries
            .iter()
            .map(|g| g.effects_2dfx.iter().filter(|e| e.effect_type == 0).count())
            .sum();

        for name in clump.referenced_textures() {
            let key = name.to_ascii_lowercase();
            if let Some(cached) = session.texture_cache.get(&key) {
                textures.push(ViewportTextureBinding {
                    name,
                    found: true,
                    source: Some(cached.source.clone()),
                    width: Some(cached.width),
                    height: Some(cached.height),
                    has_alpha: cached.has_alpha,
                });
            } else {
                textures.push(ViewportTextureBinding {
                    name,
                    found: false,
                    source: None,
                    width: None,
                    height: None,
                    has_alpha: false,
                });
            }
        }
    }

    ViewportSceneDto {
        dff_name: session.dff_name.clone(),
        dff_source_path: session.dff_source_path.clone(),
        clump: session.clump.clone(),
        total_vertices,
        total_triangles,
        has_day_colors,
        has_night_colors,
        total_2dfx_lights,
        resolved_txd_sources: session.resolved_txd_sources.clone(),
        textures,
        txd_sources: {
            let used: HashSet<String> = session
                .clump
                .as_ref()
                .map(|c| {
                    c.referenced_textures()
                        .into_iter()
                        .map(|n| n.to_ascii_lowercase())
                        .collect()
                })
                .unwrap_or_default();
            let mut out = session.txd_sources.clone();
            for src in &mut out {
                for t in &mut src.textures {
                    t.used_by_model = used.contains(&t.name.to_ascii_lowercase());
                }
            }
            out
        },
        col_source: session.col_source.clone(),
        col_models: session.col_models.clone(),
    }
}

/// Build the ordered list of candidate `.txd` base names (without `.txd`) for a given DFF stem.
fn candidate_txd_names(stem: &str, catalog: &GameCatalog) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |name: &str| {
        let lower = name.trim().to_ascii_lowercase();
        if !lower.is_empty() && seen.insert(lower.clone()) {
            out.push(lower);
        }
    };

    // 1. Exact catalog mapping + TXDP parent chain
    if let Some(model) = catalog
        .models
        .iter()
        .find(|m| m.model_name.eq_ignore_ascii_case(stem))
    {
        let rel = catalog.resolve_txd_relations(&model.txd_name);
        for parent in rel.parent_chain {
            push(&parent);
        }
        push(&model.txd_name);
    }

    // 2. Same stem name as the DFF
    push(stem);

    // 3. Common shared GTA dictionaries (for vehicles & generic props)
    push("vehicle");
    push("generic");
    out
}

fn try_read_txd_file(path: &Path) -> Option<TexDictionary> {
    let bytes = std::fs::read(path).ok()?;
    TexDictionary::from_bytes(&bytes, TxdReadOptions::default()).ok()
}

fn try_read_txd_from_img(img: &ImgArchive, txd_stem: &str) -> Option<(String, TexDictionary)> {
    let target = format!("{}.txd", txd_stem.to_ascii_lowercase());
    let idx = img
        .entries
        .iter()
        .position(|e| e.name.to_ascii_lowercase() == target)?;
    let bytes = img.read_entry_bytes(idx).ok()?;
    let doc = TexDictionary::from_bytes(&bytes, TxdReadOptions::default()).ok()?;
    Some((format!("IMG:{}", img.entries[idx].name), doc))
}

fn auto_resolve_txds(
    stem: &str,
    disk_dir: Option<&Path>,
    catalog: &GameCatalog,
    img_opt: Option<&ImgArchive>,
) -> Vec<(String, TexDictionary)> {
    let candidates = candidate_txd_names(stem, catalog);
    let mut resolved = Vec::new();
    let mut loaded_keys = HashSet::new();

    // Check same directory on disk first (if loaded from disk)
    if let Some(dir) = disk_dir {
        for cand in &candidates {
            let p = dir.join(format!("{cand}.txd"));
            if p.exists() && loaded_keys.insert(cand.clone()) {
                if let Some(doc) = try_read_txd_file(&p) {
                    resolved.push((format!("Disco:{cand}.txd"), doc));
                }
            }
        }
    }

    // Check open IMG archive
    if let Some(img) = img_opt {
        for cand in &candidates {
            if loaded_keys.contains(cand) {
                continue;
            }
            if let Some((label, doc)) = try_read_txd_from_img(img, cand) {
                loaded_keys.insert(cand.clone());
                resolved.push((label, doc));
            }
        }
    }

    // Check GTA installation `models/generic/{vehicle,generic}.txd` if loaded
    if let Some(ref gta_root) = catalog.root_dir {
        let generic_dir = PathBuf::from(gta_root).join("models").join("generic");
        for shared in ["vehicle", "generic"] {
            if !loaded_keys.contains(shared) {
                let p = generic_dir.join(format!("{shared}.txd"));
                if p.exists() {
                    if let Some(doc) = try_read_txd_file(&p) {
                        loaded_keys.insert(shared.to_string());
                        resolved.push((format!("GTA:{shared}.txd"), doc));
                    }
                }
            }
        }
    }

    resolved
}

fn get_editor_txd_clone(txd_state: &State<'_, AppState>) -> Option<(TexDictionary, String)> {
    let guard = txd_state.inner.lock().ok()?;
    let doc = guard.document.as_ref()?.clone();
    let label = guard
        .img_origin
        .as_ref()
        .map(|o| format!("Editor:{}", o.entry_name))
        .or_else(|| {
            guard
                .file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|s| format!("Editor:{}", s.to_string_lossy()))
        })
        .unwrap_or_else(|| "Editor:TXD aberto".to_string());
    Some((doc, label))
}

#[tauri::command]
pub fn viewport_get_scene(vp_state: State<'_, ViewportState>) -> Result<ViewportSceneDto, String> {
    let guard = vp_state.inner.lock().map_err(|e| e.to_string())?;
    Ok(build_scene_dto(&guard))
}

#[tauri::command]
pub fn viewport_load_dff_file(
    path: String,
    vp_state: State<'_, ViewportState>,
    txd_state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ViewportSceneDto, String> {
    let p = Path::new(&path);
    let bytes = std::fs::read(p).map_err(|e| format!("Falha ao ler DFF: {e}"))?;
    let clump = parse_dff(&bytes).map_err(|e| e.to_string())?;

    let dff_name = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let attached_txds = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        auto_resolve_txds(&stem, p.parent(), &cat, img_guard.as_ref())
    };

    let editor_txd = get_editor_txd_clone(&txd_state);

    let embedded_cols = clump
        .embedded_col_bytes
        .as_deref()
        .and_then(|b| parse_col_archive(b).ok());

    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    vp.dff_name = Some(dff_name);
    vp.dff_source_path = Some(path);
    vp.clump = Some(clump);
    vp.attached_txds = attached_txds;
    if let Some(cols) = embedded_cols {
        vp.col_source = Some("Colisão Embutida (DFF 0x0253F2FA)".to_string());
        vp.col_models = cols;
    } else {
        vp.col_source = None;
        vp.col_models.clear();
    }

    rebuild_texture_cache(
        &mut vp,
        editor_txd.as_ref().map(|(d, l)| (d, l.clone())),
    );
    Ok(build_scene_dto(&vp))
}

#[tauri::command]
pub fn viewport_load_dff_from_img(
    entry_index: usize,
    vp_state: State<'_, ViewportState>,
    txd_state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ViewportSceneDto, String> {
    let (dff_name, bytes, attached_txds) = {
        let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = img_guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG está aberto.".to_string())?;
        let entry = img
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?;
        let name = entry.name.clone();
        let bytes = img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?;
        let stem = Path::new(&name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        let txds = auto_resolve_txds(&stem, None, &cat, Some(img));
        (name, bytes, txds)
    };

    let clump = parse_dff(&bytes).map_err(|e| e.to_string())?;
    let editor_txd = get_editor_txd_clone(&txd_state);
    let embedded_cols = clump
        .embedded_col_bytes
        .as_deref()
        .and_then(|b| parse_col_archive(b).ok());

    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    vp.dff_name = Some(dff_name.clone());
    vp.dff_source_path = Some(format!("IMG://{dff_name}"));
    vp.clump = Some(clump);
    vp.attached_txds = attached_txds;
    if let Some(cols) = embedded_cols {
        vp.col_source = Some("Colisão Embutida (DFF 0x0253F2FA)".to_string());
        vp.col_models = cols;
    } else {
        vp.col_source = None;
        vp.col_models.clear();
    }

    rebuild_texture_cache(
        &mut vp,
        editor_txd.as_ref().map(|(d, l)| (d, l.clone())),
    );
    Ok(build_scene_dto(&vp))
}

#[tauri::command]
pub fn viewport_attach_txd_file(
    path: String,
    vp_state: State<'_, ViewportState>,
    txd_state: State<'_, AppState>,
) -> Result<ViewportSceneDto, String> {
    let p = Path::new(&path);
    let bytes = std::fs::read(p).map_err(|e| format!("Falha ao ler TXD: {e}"))?;
    let doc = TexDictionary::from_bytes(&bytes, TxdReadOptions::default())
        .map_err(|e| e.to_string())?;
    let location = p.display().to_string();
    let fname = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let label = format!("Anexo:{fname}");
    let editor_txd = get_editor_txd_clone(&txd_state);

    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    vp.txd_locations.insert(label.clone(), location);
    // Insert at front of attached_txds so manually attached TXD overrides auto-discovered ones
    vp.attached_txds.insert(0, (label, doc));
    rebuild_texture_cache(
        &mut vp,
        editor_txd.as_ref().map(|(d, l)| (d, l.clone())),
    );
    Ok(build_scene_dto(&vp))
}

/// Remove a TXD (attached or auto-resolved) from the viewport model; its textures stop applying.
#[tauri::command]
pub fn viewport_detach_txd(
    label: String,
    vp_state: State<'_, ViewportState>,
    txd_state: State<'_, AppState>,
) -> Result<ViewportSceneDto, String> {
    let editor_txd = get_editor_txd_clone(&txd_state);
    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    let before = vp.attached_txds.len();
    vp.attached_txds.retain(|(l, _)| l != &label);
    if vp.attached_txds.len() == before {
        return Err(format!("O TXD '{label}' não está anexado a este modelo."));
    }
    vp.txd_locations.remove(&label);
    rebuild_texture_cache(
        &mut vp,
        editor_txd.as_ref().map(|(d, l)| (d, l.clone())),
    );
    Ok(build_scene_dto(&vp))
}

#[tauri::command]
pub fn viewport_sync_editor_txd(
    vp_state: State<'_, ViewportState>,
    txd_state: State<'_, AppState>,
) -> Result<ViewportSceneDto, String> {
    let editor_txd = get_editor_txd_clone(&txd_state);
    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    rebuild_texture_cache(
        &mut vp,
        editor_txd.as_ref().map(|(d, l)| (d, l.clone())),
    );
    Ok(build_scene_dto(&vp))
}

#[tauri::command]
pub fn viewport_load_col_file(
    path: String,
    vp_state: State<'_, ViewportState>,
) -> Result<ViewportSceneDto, String> {
    let p = Path::new(&path);
    let bytes = std::fs::read(p).map_err(|e| format!("Falha ao ler COL: {e}"))?;
    let models = parse_col_archive(&bytes)?;
    let fname = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(path);

    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    vp.col_source = Some(fname);
    vp.col_models = models;
    Ok(build_scene_dto(&vp))
}

#[tauri::command]
pub fn viewport_load_col_from_img(
    entry_index: usize,
    vp_state: State<'_, ViewportState>,
    img_state: State<'_, ImgState>,
) -> Result<ViewportSceneDto, String> {
    let (fname, bytes) = {
        let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = img_guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG está aberto.".to_string())?;
        let entry = img
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?;
        (
            entry.name.clone(),
            img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?,
        )
    };
    let models = parse_col_archive(&bytes)?;

    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    vp.col_source = Some(format!("IMG:{fname}"));
    vp.col_models = models;
    Ok(build_scene_dto(&vp))
}

#[tauri::command]
pub fn viewport_clear_col(vp_state: State<'_, ViewportState>) -> Result<ViewportSceneDto, String> {
    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    vp.col_source = None;
    vp.col_models.clear();
    Ok(build_scene_dto(&vp))
}

/// Where a viewport TXD source lives, so it can be opened in the TXD editor and saved back.
enum TxdSourceLocation {
    File(PathBuf),
    ImgEntry { img_path: String, entry_name: String },
    /// Look the `.txd` up by name in the open IMG, then the game's IMG archives.
    GameByName(String),
}

fn strip_label_prefix(label: &str) -> &str {
    label.split_once(':').map_or(label, |(_, rest)| rest).trim()
}

fn resolve_txd_source_location(
    label: &str,
    session: &ViewportSession,
    gta_root: Option<&str>,
) -> Result<TxdSourceLocation, String> {
    if let Some(loc) = session.txd_locations.get(label) {
        return Ok(match loc.split_once("::") {
            Some((img_path, entry_name)) => TxdSourceLocation::ImgEntry {
                img_path: img_path.to_string(),
                entry_name: entry_name.to_string(),
            },
            None => TxdSourceLocation::File(PathBuf::from(loc)),
        });
    }
    let name = strip_label_prefix(label);
    if label.starts_with("Disco:") {
        let dff_path = session
            .dff_source_path
            .as_deref()
            .ok_or_else(|| "O modelo não tem caminho em disco.".to_string())?;
        let dir = Path::new(dff_path)
            .parent()
            .ok_or_else(|| format!("Pasta do modelo desconhecida: {dff_path}"))?;
        return Ok(TxdSourceLocation::File(dir.join(name)));
    }
    if label.starts_with("GTA:") {
        let root = gta_root.ok_or_else(|| "Pasta do GTA não carregada.".to_string())?;
        return Ok(TxdSourceLocation::File(
            PathBuf::from(root).join("models").join("generic").join(name),
        ));
    }
    if label.starts_with("IMG:") || label.starts_with("GTA-IMG:") || label.starts_with("Cache:") {
        return Ok(TxdSourceLocation::GameByName(name.to_string()));
    }
    Err(format!(
        "Não sei de onde veio o TXD '{label}', então ele não pode ser aberto para edição."
    ))
}

/// Open one of the viewport model's TXD sources in the TXD editor, linked to its original file or
/// IMG entry, so its textures can be replaced and saved back (or to ModLoader). The editor TXD
/// then has top priority in the viewport, so edits show on the model right away.
#[tauri::command]
pub fn viewport_open_txd_source_in_editor(
    label: String,
    vp_state: State<'_, ViewportState>,
    txd_state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
    region_state: State<'_, crate::commands::region_commands::RegionState>,
) -> Result<crate::commands::txd_commands::TxdStateDto, String> {
    let gta_root = cat_state
        .inner
        .lock()
        .map_err(|e| e.to_string())?
        .root_dir
        .clone();
    let location = {
        let vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
        resolve_txd_source_location(&label, &vp, gta_root.as_deref())?
    };

    let summary = match location {
        TxdSourceLocation::File(path) => crate::commands::txd_commands::open_txd(
            txd_state.clone(),
            path.display().to_string(),
            true,
        )?,
        TxdSourceLocation::GameByName(name) => crate::commands::region_commands::region_open_txd_in_editor(
            name,
            true,
            region_state,
            cat_state,
            img_state,
            txd_state.clone(),
        )?,
        TxdSourceLocation::ImgEntry { img_path, entry_name } => {
            let img = ImgArchive::open(Path::new(&img_path)).map_err(|e| e.to_string())?;
            let idx = img
                .entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(&entry_name))
                .ok_or_else(|| format!("'{entry_name}' não existe mais em {img_path}."))?;
            let bytes = img.read_entry_bytes(idx).map_err(|e| e.to_string())?;
            let doc = TexDictionary::from_bytes(&bytes, TxdReadOptions { tolerant_block_lengths: true })
                .map_err(|e| e.to_string())?;
            let img_name = Path::new(&img_path)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| img_path.clone());
            let mut sess = txd_state.inner.lock().map_err(|e| e.to_string())?;
            sess.document = Some(doc);
            sess.file_path = None;
            sess.img_origin = Some(crate::commands::txd_commands::ImgOriginDto {
                img_path,
                img_name,
                entry_name: img.entries[idx].name.clone(),
            });
            sess.dirty = false;
            sess.undo_stack.clear();
            sess.redo_stack.clear();
            sess.summary()
                .ok_or_else(|| "Falha ao abrir TXD no editor.".to_string())?
        }
    };
    Ok(summary)
}

/// Fast binary RGBA transfer for 3D textures:
/// Layout: `[width: u32 LE][height: u32 LE][has_alpha: u8][rgba bytes...]`.
#[tauri::command]
pub fn viewport_get_texture_rgba(
    name: String,
    vp_state: State<'_, ViewportState>,
) -> Result<Response, String> {
    let vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    let key = name.to_ascii_lowercase();
    let tex = vp
        .texture_cache
        .get(&key)
        .ok_or_else(|| format!("Textura '{name}' não encontrada no cache do Viewport 3D."))?;

    let mut buf = Vec::with_capacity(9 + tex.rgba.len());
    buf.extend_from_slice(&tex.width.to_le_bytes());
    buf.extend_from_slice(&tex.height.to_le_bytes());
    buf.push(u8::from(tex.has_alpha));
    buf.extend_from_slice(&tex.rgba);
    Ok(Response::new(buf))
}
