use crate::commands::catalog_commands::CatalogState;
use crate::commands::img_commands::ImgState;
use crate::commands::modloader_browse_commands::{find_active_modloader_file, modloader_files_named, read_asset_bytes};
use crate::commands::txd_commands::{AppState, ImgOriginDto, TxdStateDto};
use crate::commands::viewport_commands::{
    build_scene_dto, rebuild_texture_cache, ViewportSceneDto, ViewportState,
};
use gta_formats::{parse_col_archive, GameCatalog, ImgArchive};
use rw_core::{measure_dff_bounds, parse_dff, DffBoundsSummary, DffClump, TexDictionary, TxdReadOptions};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::ipc::Response;
use tauri::State;

const MAX_CACHED_TXDS: usize = 32;
const THUMB_MAX_TEX_DIM: u32 = 128;

#[derive(Default)]
pub struct RegionPreviewCache {
    pub indexed_img_paths: Vec<String>,
    pub archives: Vec<ImgArchive>,
    /// `lowercase_filename -> (archive_idx, entry_idx)`
    pub entry_index: HashMap<String, (usize, usize)>,
    /// Small LRU cache of parsed TXDs so dozens of objects sharing one region TXD render instantaneously
    pub txd_lru_order: VecDeque<String>,
    pub txd_cache: HashMap<String, TexDictionary>,
    /// Cache of measured 3D physical bounding-box areas (`lowercase_model_name -> Option<DffBoundsSummary>`)
    pub bounds_cache: HashMap<String, Option<DffBoundsSummary>>,
}

#[derive(Default)]
pub struct RegionState {
    pub inner: Mutex<RegionPreviewCache>,
}

impl RegionPreviewCache {
    fn ensure_indexed(&mut self, img_paths: &[String]) {
        if self.indexed_img_paths == img_paths {
            return;
        }
        self.indexed_img_paths = img_paths.to_vec();
        self.archives.clear();
        self.entry_index.clear();
        self.txd_lru_order.clear();
        self.txd_cache.clear();
        self.bounds_cache.clear();

        for p_str in img_paths {
            let Ok(arc) = ImgArchive::open(Path::new(p_str)) else {
                continue;
            };
            let arc_idx = self.archives.len();
            for (e_idx, e) in arc.entries.iter().enumerate() {
                self.entry_index
                    .entry(e.name.to_ascii_lowercase())
                    .or_insert((arc_idx, e_idx));
            }
            self.archives.push(arc);
        }
    }

    fn read_file_from_catalog_imgs(&self, file_name_lower: &str) -> Option<(Vec<u8>, String, String)> {
        let &(arc_idx, e_idx) = self.entry_index.get(file_name_lower)?;
        let arc = self.archives.get(arc_idx)?;
        let bytes = arc.read_entry_bytes(e_idx).ok()?;
        let img_path = arc.img_path.display().to_string();
        let entry_name = arc.entries[e_idx].name.clone();
        Some((bytes, img_path, entry_name))
    }

    /// Read `file_name_lower` from the catalog archive whose file name is `img_file`
    /// (case-insensitive), ignoring same-named entries in other archives.
    fn read_from_named_archive(&self, img_file: &str, file_name_lower: &str) -> Option<Vec<u8>> {
        let arc = self.archives.iter().find(|a| {
            a.img_path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(img_file))
        })?;
        let idx = arc
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(file_name_lower))?;
        arc.read_entry_bytes(idx).ok()
    }

    /// Like [`Self::get_or_load_txd`], but first looks in the `source_img` archive when given.
    /// Player clothes share names with world assets (`coach.dff`/`coach.txd` is also the bus),
    /// so they must come from `player.img`.
    fn load_txd_preferring(
        &mut self,
        source_img: Option<&str>,
        txd_stem: &str,
        open_img: Option<&ImgArchive>,
        gta_root: Option<&str>,
    ) -> Option<TexDictionary> {
        if let Some(src) = source_img {
            let target = format!("{}.txd", txd_stem.trim().to_ascii_lowercase());
            if let Some(doc) = self
                .read_from_named_archive(src, &target)
                .and_then(|b| TexDictionary::from_bytes(&b, TxdReadOptions::default()).ok())
            {
                return Some(doc);
            }
        }
        self.get_or_load_txd(txd_stem, open_img, gta_root)
            .map(|(doc, _)| doc)
    }

    fn get_or_load_txd(
        &mut self,
        txd_stem: &str,
        open_img: Option<&ImgArchive>,
        gta_root: Option<&str>,
    ) -> Option<(TexDictionary, String)> {
        let key = txd_stem.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        if let Some(cached) = self.txd_cache.get(&key) {
            return Some((cached.clone(), format!("Cache:{key}.txd")));
        }

        let target = format!("{key}.txd");
        let loaded: Option<(Vec<u8>, String)> = open_img
            .and_then(|img| {
                let idx = img
                    .entries
                    .iter()
                    .position(|e| e.name.to_ascii_lowercase() == target)?;
                let b = img.read_entry_bytes(idx).ok()?;
                Some((b, format!("IMG:{}", img.entries[idx].name)))
            })
            .or_else(|| {
                self.read_file_from_catalog_imgs(&target)
                    .map(|(b, _, en)| (b, format!("GTA-IMG:{en}")))
            })
            .or_else(|| {
                let root = gta_root?;
                let p = PathBuf::from(root)
                    .join("models")
                    .join("generic")
                    .join(&target);
                if p.exists() {
                    let b = std::fs::read(&p).ok()?;
                    Some((b, format!("GTA:{target}")))
                } else {
                    None
                }
            });

        let (bytes, label) = loaded?;
        let doc = TexDictionary::from_bytes(&bytes, TxdReadOptions::default()).ok()?;

        if self.txd_cache.len() >= MAX_CACHED_TXDS {
            if let Some(oldest) = self.txd_lru_order.pop_front() {
                self.txd_cache.remove(&oldest);
            }
        }
        self.txd_lru_order.push_back(key.clone());
        self.txd_cache.insert(key, doc.clone());
        Some((doc, label))
    }
}

/// Fast 2x box downscaler until `w <= max_dim && h <= max_dim` for crisp, instantaneous thumbnails.
fn downscale_rgba_for_thumb(
    rgba: &[u8],
    mut w: u32,
    mut h: u32,
    max_dim: u32,
) -> (Vec<u8>, u32, u32) {
    let mut cur = rgba.to_vec();
    while (w > max_dim || h > max_dim) && w >= 2 && h >= 2 {
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            let sy0 = (y * 2).min(h - 1);
            let sy1 = (y * 2 + 1).min(h - 1);
            for x in 0..nw {
                let sx0 = (x * 2).min(w - 1);
                let sx1 = (x * 2 + 1).min(w - 1);
                let p00 = ((sy0 * w + sx0) * 4) as usize;
                let p10 = ((sy0 * w + sx1) * 4) as usize;
                let p01 = ((sy1 * w + sx0) * 4) as usize;
                let p11 = ((sy1 * w + sx1) * 4) as usize;
                let dst = ((y * nw + x) * 4) as usize;
                for c in 0..4 {
                    let sum = cur[p00 + c] as u32
                        + cur[p10 + c] as u32
                        + cur[p01 + c] as u32
                        + cur[p11 + c] as u32;
                    next[dst + c] = (sum / 4) as u8;
                }
            }
        }
        cur = next;
        w = nw;
        h = nh;
    }
    (cur, w, h)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PreviewTexMeta {
    name: String,
    width: u32,
    height: u32,
    has_alpha: bool,
    byte_len: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PreviewHeaderJson {
    clump: DffClump,
    textures: Vec<PreviewTexMeta>,
}

fn collect_candidate_txds(txd_name: &str, model_name: &str, cat: &GameCatalog) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |s: &str| {
        let l = s.trim().to_ascii_lowercase();
        if !l.is_empty() && seen.insert(l.clone()) {
            out.push(l);
        }
    };
    // Exact GTA SA lookup order: own TXD first, then parent chain (txdp), then fallbacks.
    push(txd_name);
    let rel = cat.resolve_txd_relations(txd_name);
    for p in rel.parent_chain {
        push(&p);
    }
    push(model_name);
    push("generic");
    push("vehicle");
    out
}

fn locate_dff_bytes(
    model_name: &str,
    open_img: Option<&ImgArchive>,
    cache: &RegionPreviewCache,
) -> Option<(Vec<u8>, String, String)> {
    let target = format!("{}.dff", model_name.trim().to_ascii_lowercase());
    if let Some(img) = open_img {
        if let Some(idx) = img
            .entries
            .iter()
            .position(|e| e.name.to_ascii_lowercase() == target)
        {
            if let Ok(bytes) = img.read_entry_bytes(idx) {
                return Some((
                    bytes,
                    img.img_path.display().to_string(),
                    img.entries[idx].name.clone(),
                ));
            }
        }
    }
    cache.read_file_from_catalog_imgs(&target)
}

/// Fast single-IPC binary payload for rendering an isometric 3D thumbnail:
/// Layout: `[json_len: u32 LE][PreviewHeaderJson UTF-8][tex0_rgba][tex1_rgba]...`
/// `source_img` (e.g. `player.img`) makes that archive win over same-named files elsewhere.
#[tauri::command]
pub fn region_get_model_preview(
    model_name: String,
    txd_name: String,
    source_img: Option<String>,
    region_state: State<'_, RegionState>,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<Response, String> {
    let (img_paths, gta_root, candidates) = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        (
            cat.img_paths.clone(),
            cat.root_dir.clone(),
            collect_candidate_txds(&txd_name, &model_name, &cat),
        )
    };

    let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
    let open_img = img_guard.as_ref();

    let mut cache = region_state.inner.lock().map_err(|e| e.to_string())?;
    cache.ensure_indexed(&img_paths);

    let source_img = source_img.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let dff_bytes = source_img
        .and_then(|src| {
            let target = format!("{}.dff", model_name.trim().to_ascii_lowercase());
            cache.read_from_named_archive(src, &target)
        })
        .or_else(|| locate_dff_bytes(&model_name, open_img, &cache).map(|(b, _, _)| b))
        .ok_or_else(|| {
            format!(
                "Arquivo '{model_name}.dff' não encontrado no IMG aberto nem nos IMGs da pasta do GTA."
            )
        })?;

    let clump = parse_dff(&dff_bytes).map_err(|e| e.to_string())?;
    let needed: HashSet<String> = clump
        .referenced_textures()
        .into_iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();

    let mut tex_metas = Vec::new();
    let mut tex_pixels = Vec::new();
    let mut resolved_names = HashSet::new();

    if !needed.is_empty() {
        for cand in &candidates {
            if resolved_names.len() >= needed.len() {
                break;
            }
            if let Some(doc) =
                cache.load_txd_preferring(source_img, cand, open_img, gta_root.as_deref())
            {
                for tex in &doc.textures {
                    let key = tex.name.to_ascii_lowercase();
                    if !needed.contains(&key) || !resolved_names.insert(key) {
                        continue;
                    }
                    if let Some(m0) = tex.mipmaps.first() {
                        // Prefer a mipmap already <= 128px if available (instant!)
                        let chosen = tex
                            .mipmaps
                            .iter()
                            .find(|m| m.width <= THUMB_MAX_TEX_DIM && m.height <= THUMB_MAX_TEX_DIM)
                            .unwrap_or(m0);
                        let (rgba, w, h) = if chosen.width > THUMB_MAX_TEX_DIM
                            || chosen.height > THUMB_MAX_TEX_DIM
                        {
                            downscale_rgba_for_thumb(
                                &chosen.rgba,
                                chosen.width,
                                chosen.height,
                                THUMB_MAX_TEX_DIM,
                            )
                        } else {
                            (chosen.rgba.clone(), chosen.width, chosen.height)
                        };
                        let has_alpha =
                            tex.has_alpha || rgba.chunks_exact(4).any(|px| px[3] < 250);
                        tex_metas.push(PreviewTexMeta {
                            name: tex.name.clone(),
                            width: w,
                            height: h,
                            has_alpha,
                            byte_len: rgba.len(),
                        });
                        tex_pixels.extend_from_slice(&rgba);
                    }
                }
            }
        }
    }

    // Fallback: If DFF clump has no referenced texture names (e.g. player clothing models in player.img,
    // haircuts, or custom parts), or if none of the needed textures were found in candidate TXDs,
    // load textures from the candidate TXD (e.g. vestblack.txd, tshirtwhite.txd).
    if tex_metas.is_empty() {
        for cand in &candidates {
            if let Some(doc) =
                cache.load_txd_preferring(source_img, cand, open_img, gta_root.as_deref())
            {
                for tex in &doc.textures {
                    let key = tex.name.to_ascii_lowercase();
                    if !resolved_names.insert(key) {
                        continue;
                    }
                    if let Some(m0) = tex.mipmaps.first() {
                        let chosen = tex
                            .mipmaps
                            .iter()
                            .find(|m| m.width <= THUMB_MAX_TEX_DIM && m.height <= THUMB_MAX_TEX_DIM)
                            .unwrap_or(m0);
                        let (rgba, w, h) = if chosen.width > THUMB_MAX_TEX_DIM
                            || chosen.height > THUMB_MAX_TEX_DIM
                        {
                            downscale_rgba_for_thumb(
                                &chosen.rgba,
                                chosen.width,
                                chosen.height,
                                THUMB_MAX_TEX_DIM,
                            )
                        } else {
                            (chosen.rgba.clone(), chosen.width, chosen.height)
                        };
                        let has_alpha =
                            tex.has_alpha || rgba.chunks_exact(4).any(|px| px[3] < 250);
                        tex_metas.push(PreviewTexMeta {
                            name: tex.name.clone(),
                            width: w,
                            height: h,
                            has_alpha,
                            byte_len: rgba.len(),
                        });
                        tex_pixels.extend_from_slice(&rgba);
                    }
                }
                if !tex_metas.is_empty() {
                    break;
                }
            }
        }
    }

    let header = PreviewHeaderJson {
        clump,
        textures: tex_metas,
    };
    let json_bytes = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(4 + json_bytes.len() + tex_pixels.len());
    buf.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(&json_bytes);
    buf.extend_from_slice(&tex_pixels);
    Ok(Response::new(buf))
}

#[derive(Debug, Clone, Serialize)]
struct PaintjobTexMeta {
    /// Paintjob number (1-based, `<txd>N.txd`).
    paintjob: u32,
    txd_name: String,
    name: String,
    width: u32,
    height: u32,
    has_alpha: bool,
    byte_len: usize,
    /// Where the texture came from: `editor`, `modloader` or `game`.
    source: &'static str,
    /// Disk path of the ModLoader copy (only for `modloader`), so it can be edited in place.
    path: Option<String>,
}

/// Load the paintjob TXDs of a vehicle (`<txd>1.txd`, `<txd>2.txd`, ...), the way the game
/// looks them up. Each paintjob's first texture replaces the car's `remap*` body texture.
/// Response: u32 JSON length, JSON `[PaintjobTexMeta]`, then the RGBA pixels in order.
#[tauri::command]
pub fn garage_get_paintjobs(
    txd_name: String,
    prefer_modloader: Option<bool>,
    region_state: State<'_, RegionState>,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
    txd_state: State<'_, AppState>,
) -> Result<Response, String> {
    let (img_paths, gta_root) = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        (cat.img_paths.clone(), cat.root_dir.clone())
    };
    let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
    let open_img = img_guard.as_ref();
    let mut cache = region_state.inner.lock().map_err(|e| e.to_string())?;
    cache.ensure_indexed(&img_paths);

    // The TXD currently open in the editor (includes applied, unsaved edits).
    let editor_doc: Option<(String, TexDictionary)> = txd_state.inner.lock().ok().and_then(|s| {
        let name = s.summary()?.file_name.to_ascii_lowercase();
        Some((name, s.document.clone()?))
    });

    let base = txd_name.trim().to_ascii_lowercase();
    let mut metas = Vec::new();
    let mut pixels = Vec::new();
    for n in 1..=4u32 {
        let pj_name = format!("{base}{n}");
        let file = format!("{pj_name}.txd");
        // Order: TXD editor → active ModLoader copy (what the game loads) → game IMGs.
        let ml_file = gta_root
            .as_deref()
            .filter(|_| prefer_modloader.unwrap_or(true))
            .and_then(|r| find_active_modloader_file(std::path::Path::new(r), &file));
        let (doc, source, path) = if let Some((_, d)) = editor_doc.as_ref().filter(|(nm, _)| *nm == file) {
            (d.clone(), "editor", ml_file.map(|f| f.path.display().to_string()))
        } else if let Some((d, pth)) = ml_file.and_then(|f| {
            let b = std::fs::read(&f.path).ok()?;
            let d = TexDictionary::from_bytes(&b, TxdReadOptions::default()).ok()?;
            Some((d, f.path.display().to_string()))
        }) {
            (d, "modloader", Some(pth))
        } else {
            // Drop any cached copy so a TXD saved back to the IMG is re-read.
            cache.txd_cache.remove(&pj_name);
            let Some((d, _)) = cache.get_or_load_txd(&pj_name, open_img, gta_root.as_deref()) else {
                continue;
            };
            (d, "game", None)
        };
        let Some(tex) = doc.textures.first() else { continue };
        let Some(m0) = tex.mipmaps.first() else { continue };
        let max = 512;
        let (rgba, w, h) = if m0.width > max || m0.height > max {
            downscale_rgba_for_thumb(&m0.rgba, m0.width, m0.height, max)
        } else {
            (m0.rgba.clone(), m0.width, m0.height)
        };
        metas.push(PaintjobTexMeta {
            paintjob: n,
            txd_name: pj_name,
            name: tex.name.clone(),
            width: w,
            height: h,
            has_alpha: tex.has_alpha,
            byte_len: rgba.len(),
            source,
            path,
        });
        pixels.extend_from_slice(&rgba);
    }

    let json = serde_json::to_vec(&metas).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(4 + json.len() + pixels.len());
    buf.extend_from_slice(&(json.len() as u32).to_le_bytes());
    buf.extend_from_slice(&json);
    buf.extend_from_slice(&pixels);
    Ok(Response::new(buf))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderModelOverride {
    pub mod_folder: String,
    pub dff_path: Option<String>,
    pub txd_path: Option<String>,
}

fn scan_modloader_overrides(
    gta_root: &str,
    model_name: &str,
    txd_name: &str,
) -> Vec<ModLoaderModelOverride> {
    let ml_dir = PathBuf::from(gta_root).join("modloader");
    if !ml_dir.is_dir() {
        return Vec::new();
    }
    let clean_m = model_name
        .trim()
        .trim_end_matches(".dff")
        .trim_end_matches(".DFF")
        .to_ascii_lowercase();
    let clean_t = txd_name
        .trim()
        .trim_end_matches(".txd")
        .trim_end_matches(".TXD")
        .to_ascii_lowercase();
    let want_dff = format!("{clean_m}.dff");
    let want_txd = if clean_t.is_empty() {
        format!("{clean_m}.txd")
    } else {
        format!("{clean_t}.txd")
    };

    // Cached file-name index: one directory walk per GTA folder instead of one per model, so a
    // whole map region can resolve its ModLoader overrides quickly.
    // Already filtered by modloader.ini (ignored mods) and sorted winner-first by priority; paths
    // may point inside a ModLoader `.img` ("<archive.img>::<entry>").
    let dffs = modloader_files_named(gta_root, &want_dff);
    let txds = modloader_files_named(gta_root, &want_txd);
    let mut folders: Vec<String> = Vec::new();
    for a in dffs.iter().chain(txds.iter()) {
        if !folders.iter().any(|f| f.eq_ignore_ascii_case(&a.mod_folder)) {
            folders.push(a.mod_folder.clone());
        }
    }
    folders
        .into_iter()
        .map(|folder| ModLoaderModelOverride {
            dff_path: dffs.iter().find(|a| a.mod_folder == folder).map(|a| a.location.clone()),
            txd_path: txds.iter().find(|a| a.mod_folder == folder).map(|a| a.location.clone()),
            mod_folder: folder,
        })
        .collect()
}

/// List all ModLoader folders that contain a `.dff` and/or `.txd` override for a given model.
#[tauri::command]
pub fn region_list_modloader_overrides(
    model_name: String,
    txd_name: String,
    cat_state: State<'_, CatalogState>,
) -> Result<Vec<ModLoaderModelOverride>, String> {
    let gta_root = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.clone()
    };
    let Some(root) = gta_root else {
        return Ok(Vec::new());
    };
    Ok(scan_modloader_overrides(&root, &model_name, &txd_name))
}

/// High-res (up to 512px) DFF + TXD preview loader supporting direct disk / ModLoader overrides for Modo Diretor & MCP.
#[tauri::command]
pub fn region_get_model_preview_hd(
    model_name: String,
    txd_name: String,
    dff_file_path: Option<String>,
    txd_file_path: Option<String>,
    asset_source: Option<String>,
    mod_folder: Option<String>,
    region_state: State<'_, RegionState>,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<Response, String> {
    const HD_MAX_TEX_DIM: u32 = 512;
    let (img_paths, gta_root, candidates) = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        (
            cat.img_paths.clone(),
            cat.root_dir.clone(),
            collect_candidate_txds(&txd_name, &model_name, &cat),
        )
    };

    // Resolve ModLoader override paths automatically when asset_source == "modloader"
    let mut effective_dff_path = dff_file_path;
    let mut effective_txd_path = txd_file_path;
    if asset_source
        .as_deref()
        .map(|s| s.eq_ignore_ascii_case("modloader"))
        .unwrap_or(false)
    {
        if let Some(ref root) = gta_root {
            let overrides = scan_modloader_overrides(root, &model_name, &txd_name);
            let chosen = if let Some(ref want_f) = mod_folder.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                overrides
                    .into_iter()
                    .find(|o| o.mod_folder.eq_ignore_ascii_case(want_f))
            } else {
                // No folder asked: like the game, the winning .dff and the winning .txd are
                // resolved independently (they may come from different mods).
                let clean = |s: &str, ext: &str| {
                    let s = s.trim().to_ascii_lowercase();
                    let s = s.trim_end_matches(&format!(".{ext}")).to_string();
                    format!("{s}.{ext}")
                };
                let txd_stem = if txd_name.trim().is_empty() { &model_name } else { &txd_name };
                let dff = modloader_files_named(root, &clean(&model_name, "dff")).into_iter().next();
                let txd = modloader_files_named(root, &clean(txd_stem, "txd")).into_iter().next();
                (dff.is_some() || txd.is_some()).then(|| ModLoaderModelOverride {
                    mod_folder: String::new(),
                    dff_path: dff.map(|a| a.location),
                    txd_path: txd.map(|a| a.location),
                })
            };
            if let Some(ov) = chosen {
                if effective_dff_path.is_none() {
                    effective_dff_path = ov.dff_path;
                }
                if effective_txd_path.is_none() {
                    effective_txd_path = ov.txd_path;
                }
            }
        }
    }

    let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
    let open_img = img_guard.as_ref();

    let mut cache = region_state.inner.lock().map_err(|e| e.to_string())?;
    cache.ensure_indexed(&img_paths);

    let dff_bytes = if let Some(ref dp) = effective_dff_path {
        if let Ok(b) = read_asset_bytes(dp) {
            b
        } else {
            locate_dff_bytes(&model_name, open_img, &cache)
                .ok_or_else(|| format!("Arquivo '{model_name}.dff' não encontrado."))?
                .0
        }
    } else {
        locate_dff_bytes(&model_name, open_img, &cache)
            .ok_or_else(|| format!("Arquivo '{model_name}.dff' não encontrado."))?
            .0
    };

    let clump = parse_dff(&dff_bytes).map_err(|e| e.to_string())?;
    let needed: HashSet<String> = clump
        .referenced_textures()
        .into_iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();

    let mut tex_metas = Vec::new();
    let mut tex_pixels = Vec::new();
    let mut resolved_names = HashSet::new();

    let mut push_doc_textures = |doc: &TexDictionary, only_needed: bool| -> usize {
        for tex in &doc.textures {
            let key = tex.name.to_ascii_lowercase();
            if only_needed && !needed.is_empty() && !needed.contains(&key) {
                continue;
            }
            if !resolved_names.insert(key) {
                continue;
            }
            if let Some(m0) = tex.mipmaps.first() {
                let (rgba, w, h) = if m0.width > HD_MAX_TEX_DIM || m0.height > HD_MAX_TEX_DIM {
                    downscale_rgba_for_thumb(&m0.rgba, m0.width, m0.height, HD_MAX_TEX_DIM)
                } else {
                    (m0.rgba.clone(), m0.width, m0.height)
                };
                let has_alpha = tex.has_alpha || rgba.chunks_exact(4).any(|px| px[3] < 250);
                tex_metas.push(PreviewTexMeta {
                    name: tex.name.clone(),
                    width: w,
                    height: h,
                    has_alpha,
                    byte_len: rgba.len(),
                });
                tex_pixels.extend_from_slice(&rgba);
            }
        }
        // How many textures the DFF needs that are still unresolved.
        needed.iter().filter(|n| !resolved_names.contains(*n)).count()
    };

    // 1. Direct disk / ModLoader TXD override first!
    let mut missing = needed.len();
    if let Some(ref tp) = effective_txd_path {
        if let Ok(b) = read_asset_bytes(tp) {
            if let Ok(doc) = TexDictionary::from_bytes(&b, TxdReadOptions { tolerant_block_lengths: true }) {
                missing = push_doc_textures(&doc, false);
            }
        }
    }

    // 2. Fill remaining needed textures from game catalog & txdp parent chain. Count only the
    //    textures the DFF needs: an override TXD can hold many unrelated textures and still miss
    //    the ones that live in a parent TXD (e.g. desert ground blends), which left them white.
    for cand in &candidates {
        if !needed.is_empty() && missing == 0 {
            break;
        }
        if let Some((doc, _)) = cache.get_or_load_txd(cand, open_img, gta_root.as_deref()) {
            missing = push_doc_textures(&doc, true);
        }
    }

    let header = PreviewHeaderJson {
        clump,
        textures: tex_metas,
    };
    let json_bytes = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(4 + json_bytes.len() + tex_pixels.len());
    buf.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(&json_bytes);
    buf.extend_from_slice(&tex_pixels);
    Ok(Response::new(buf))
}

/// Open a region catalog model directly in the full 3D Viewport (full-res textures + embedded COL).
#[tauri::command]
pub fn region_open_model_in_viewport(
    model_name: String,
    txd_name: String,
    prefer_modloader: Option<bool>,
    region_state: State<'_, RegionState>,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
    txd_state: State<'_, AppState>,
    vp_state: State<'_, ViewportState>,
) -> Result<ViewportSceneDto, String> {
    let (img_paths, gta_root, candidates) = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        (
            cat.img_paths.clone(),
            cat.root_dir.clone(),
            collect_candidate_txds(&txd_name, &model_name, &cat),
        )
    };

    // Same model the game would load: a ModLoader .dff/.txd (loose or inside a mod .img) first.
    let ml_override = if prefer_modloader.unwrap_or(false) {
        gta_root
            .as_deref()
            .map(|r| scan_modloader_overrides(r, &model_name, &txd_name))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let ml_dff = ml_override.iter().find_map(|o| {
        let p = o.dff_path.as_ref()?;
        read_asset_bytes(p).ok().map(|b| (b, format!("ModLoader · {} · {model_name}.dff", o.mod_folder)))
    });
    let ml_txd = ml_override.iter().find_map(|o| {
        let p = o.txd_path.as_ref()?;
        let b = read_asset_bytes(p).ok()?;
        let doc = TexDictionary::from_bytes(&b, TxdReadOptions { tolerant_block_lengths: true }).ok()?;
        Some((format!("ModLoader · {} · {txd_name}.txd", o.mod_folder), doc, p.clone()))
    });
    let mut ml_txd_location: Option<(String, String)> = None;

    let (dff_bytes, entry_name, attached_txds) = {
        let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let open_img = img_guard.as_ref();
        let mut cache = region_state.inner.lock().map_err(|e| e.to_string())?;
        cache.ensure_indexed(&img_paths);

        let (bytes, ename) = match ml_dff {
            Some(found) => found,
            None => {
                let (b, _, e) = locate_dff_bytes(&model_name, open_img, &cache).ok_or_else(|| {
                    format!("Modelo '{model_name}.dff' não encontrado. Carregue a pasta do GTA ou abra o gta3.img.")
                })?;
                (b, e)
            }
        };

        let mut txds = Vec::new();
        if let Some((label, doc, location)) = ml_txd {
            ml_txd_location = Some((label.clone(), location));
            txds.push((label, doc));
        }
        for cand in &candidates {
            if let Some((doc, label)) = cache.get_or_load_txd(cand, open_img, gta_root.as_deref()) {
                txds.push((label, doc));
            }
        }
        (bytes, ename, txds)
    };

    let clump = parse_dff(&dff_bytes).map_err(|e| e.to_string())?;
    let embedded_cols = clump
        .embedded_col_bytes
        .as_deref()
        .and_then(|b| parse_col_archive(b).ok());

    let editor_txd = txd_state.inner.lock().ok().and_then(|g| {
        let doc = g.document.as_ref()?.clone();
        Some((doc, "Editor:TXD aberto".to_string()))
    });

    let mut vp = vp_state.inner.lock().map_err(|e| e.to_string())?;
    vp.dff_name = Some(entry_name.clone());
    vp.dff_source_path = Some(format!("CATALOG://{entry_name}"));
    vp.clump = Some(clump);
    vp.attached_txds = attached_txds;
    if let Some((label, location)) = ml_txd_location {
        vp.txd_locations.insert(label, location);
    }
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

/// Open a TXD from the Region Catalog directly in the TXD Editor (linked to its source IMG for Ctrl+S).
#[tauri::command]
pub fn region_open_txd_in_editor(
    txd_name: String,
    tolerant: bool,
    region_state: State<'_, RegionState>,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
    txd_state: State<'_, AppState>,
) -> Result<TxdStateDto, String> {
    let target = format!(
        "{}.txd",
        txd_name
            .trim()
            .trim_end_matches(".txd")
            .trim_end_matches(".TXD")
            .to_ascii_lowercase()
    );
    let img_paths = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.img_paths.clone()
    };

    let (bytes, img_path, entry_name) = {
        let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        if let Some(img) = img_guard.as_ref() {
            if let Some(idx) = img
                .entries
                .iter()
                .position(|e| e.name.to_ascii_lowercase() == target)
            {
                let b = img.read_entry_bytes(idx).map_err(|e| e.to_string())?;
                (
                    b,
                    img.img_path.display().to_string(),
                    img.entries[idx].name.clone(),
                )
            } else {
                let mut cache = region_state.inner.lock().map_err(|e| e.to_string())?;
                cache.ensure_indexed(&img_paths);
                cache.read_file_from_catalog_imgs(&target).ok_or_else(|| {
                    format!("Arquivo '{target}' não encontrado no IMG aberto nem na pasta do GTA.")
                })?
            }
        } else {
            let mut cache = region_state.inner.lock().map_err(|e| e.to_string())?;
            cache.ensure_indexed(&img_paths);
            cache.read_file_from_catalog_imgs(&target).ok_or_else(|| {
                format!("Arquivo '{target}' não encontrado. Carregue a pasta do GTA ou abra o gta3.img.")
            })?
        }
    };

    let doc = TexDictionary::from_bytes(
        &bytes,
        TxdReadOptions {
            tolerant_block_lengths: tolerant,
        },
    )
    .map_err(|e| e.to_string())?;

    let img_name = Path::new(&img_path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| img_path.clone());

    let mut sess = txd_state.inner.lock().map_err(|e| e.to_string())?;
    sess.document = Some(doc);
    sess.file_path = None;
    sess.img_origin = Some(ImgOriginDto {
        img_path,
        img_name,
        entry_name,
    });
    sess.dirty = false;
    sess.undo_stack.clear();
    sess.redo_stack.clear();

    sess.summary()
        .ok_or_else(|| "Falha ao abrir TXD no editor.".into())
}

/// Batch-measure physical 3D dimensions & surface area (m²) for a list of model names in a region.
/// Uses an in-memory cache so repeated sorts are instantaneous.
#[tauri::command]
pub fn region_measure_models(
    model_names: Vec<String>,
    region_state: State<'_, RegionState>,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<HashMap<String, DffBoundsSummary>, String> {
    let img_paths = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.img_paths.clone()
    };

    let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
    let open_img = img_guard.as_ref();

    let mut cache = region_state.inner.lock().map_err(|e| e.to_string())?;
    cache.ensure_indexed(&img_paths);

    // Build fast lookup map for the currently open IMG if any
    let open_img_lookup: HashMap<String, usize> = open_img
        .map(|img| {
            img.entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.ext == "dff")
                .map(|(i, e)| (e.name.to_ascii_lowercase(), i))
                .collect()
        })
        .unwrap_or_default();

    let mut out = HashMap::with_capacity(model_names.len());
    for raw_name in model_names {
        let key = raw_name.trim().to_ascii_lowercase();
        if key.is_empty() {
            continue;
        }
        if let Some(cached_opt) = cache.bounds_cache.get(&key) {
            if let Some(b) = cached_opt {
                out.insert(key, *b);
            }
            continue;
        }

        let target = format!("{key}.dff");
        let bytes = open_img
            .and_then(|img| {
                let &idx = open_img_lookup.get(&target)?;
                img.read_entry_bytes(idx).ok()
            })
            .or_else(|| cache.read_file_from_catalog_imgs(&target).map(|(b, _, _)| b));

        let measured = bytes.as_deref().and_then(measure_dff_bounds);
        cache.bounds_cache.insert(key.clone(), measured);
        if let Some(b) = measured {
            out.insert(key, b);
        }
    }

    Ok(out)
}
