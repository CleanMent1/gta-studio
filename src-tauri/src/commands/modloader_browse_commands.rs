//! Read-only browsing of ModLoader assets for the Map Editor: list the `.txd`, `.dff`, `.ide`,
//! `.ipl`, `.col` and `.img` files of every mod folder, read the objects an `.ide` defines, and
//! preview the textures of a `.txd` without opening it in the TXD editor.
//!
//! Also owns the ModLoader asset index used to resolve model overrides the way the game sees them:
//! loose files and entries of `.img` archives, skipping mods that `modloader.ini` ignores and
//! preferring the mod with the highest priority.

use crate::commands::catalog_commands::CatalogState;
use gta_formats::ImgArchive;
use rw_core::{TexDictionary, TxdReadOptions};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::ipc::Response;
use tauri::State;

/// Asset kinds shown in the browser.
const KINDS: &[&str] = &["txd", "dff", "ide", "ipl", "col", "img"];
/// Entry kinds indexed inside ModLoader `.img` archives.
const IMG_ENTRY_KINDS: &[&str] = &["dff", "txd", "col"];
/// ModLoader's priority for mods not listed in `modloader.ini`.
const DEFAULT_PRIORITY: i32 = 50;
/// Separator between an `.img` path and an entry name in an asset location.
const IMG_ENTRY_SEP: &str = "::";

/// Ignore list and priorities of the active `modloader.ini` profile (names lowercased).
#[derive(Debug, Default, Clone)]
pub struct ModLoaderRules {
    ignored: HashSet<String>,
    priority: HashMap<String, i32>,
}

impl ModLoaderRules {
    /// Parse `modloader.ini`: `[Folder.Config] Profile`, then `[Profiles.<p>.Priority]` and
    /// `[Profiles.<p>.IgnoreMods]`.
    pub fn parse(ini: &str) -> Self {
        let mut profile = "default".to_string();
        let mut section = String::new();
        let mut sections: HashMap<String, Vec<String>> = HashMap::new();
        for raw in ini.lines() {
            let line = raw.split(';').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                continue;
            }
            if section == "folder.config" {
                if let Some((k, v)) = line.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("profile") {
                        profile = v.trim().to_ascii_lowercase();
                    }
                }
            }
            sections.entry(section.clone()).or_default().push(line.to_string());
        }
        let mut rules = Self::default();
        for line in sections.get(&format!("profiles.{profile}.ignoremods")).into_iter().flatten() {
            rules.ignored.insert(line.trim().to_ascii_lowercase());
        }
        for line in sections.get(&format!("profiles.{profile}.priority")).into_iter().flatten() {
            if let Some((k, v)) = line.split_once('=') {
                if let Ok(p) = v.trim().parse::<i32>() {
                    rules.priority.insert(k.trim().to_ascii_lowercase(), p);
                }
            }
        }
        rules
    }

    fn load(root: &Path) -> Self {
        std::fs::read_to_string(root.join("modloader").join("modloader.ini"))
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    /// `(ignored, priority)` for a file whose path under `modloader/` has these folder names.
    /// Any folder on the path can be a mod (packs nest mods inside folders).
    fn judge(&self, folders: &[String]) -> (bool, i32) {
        let lower: Vec<String> = folders.iter().map(|f| f.to_ascii_lowercase()).collect();
        let ignored = lower.iter().any(|f| self.ignored.contains(f));
        let priority = lower
            .iter()
            .filter_map(|f| self.priority.get(f).copied())
            .max()
            .unwrap_or(DEFAULT_PRIORITY);
        (ignored, priority)
    }
}

/// One asset found under `modloader/`.
#[derive(Debug, Clone)]
struct Walked {
    mod_folder: String,
    path: PathBuf,
    kind: String,
    ignored: bool,
    priority: i32,
}

/// Every asset file under `modloader/` (folders starting with `.` are ModLoader's own data).
fn walk_modloader(root: &Path, rules: &ModLoaderRules) -> Vec<Walked> {
    let ml = root.join("modloader");
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(&ml) else {
        return out;
    };
    let mut mods: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    mods.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()));
    for m in mods {
        let name = m.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let mut stack = vec![m.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let Some(ext) = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()) else {
                    continue;
                };
                if !KINDS.contains(&ext.as_str()) {
                    continue;
                }
                let folders: Vec<String> = p
                    .strip_prefix(&ml)
                    .unwrap_or(&p)
                    .parent()
                    .map(|d| d.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect())
                    .unwrap_or_default();
                let (ignored, priority) = rules.judge(&folders);
                out.push(Walked { mod_folder: name.clone(), path: p, kind: ext, ignored, priority });
            }
        }
    }
    out
}

/// A loose file that ModLoader gives the game in place of the stock one.
#[derive(Debug, Clone)]
pub struct ActiveModFile {
    pub path: PathBuf,
    /// Top-level folder under `modloader/` (e.g. `Prioridade 5`).
    pub mod_folder: String,
    /// Path under `modloader/`, `/`-separated (e.g. `Prioridade 5/NextGen Effects/models/effects.fxp`).
    pub rel: String,
    pub priority: i32,
}

/// The copy of `file_name` the game loads through ModLoader: the highest-priority file with that
/// name (any depth) outside ignored mods of the active profile; ties go to the first folder by
/// name. `None` when no active mod has it.
pub fn find_active_modloader_file(root: &Path, file_name: &str) -> Option<ActiveModFile> {
    let ml = root.join("modloader");
    let rules = ModLoaderRules::load(root);
    let want = file_name.to_ascii_lowercase();
    let mut mods: Vec<PathBuf> = std::fs::read_dir(&ml).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    mods.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()));
    let mut best: Option<ActiveModFile> = None;
    for m in mods {
        let name = m.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let mut stack = vec![m.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                        stack.push(p);
                    }
                    continue;
                }
                if !p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase() == want) {
                    continue;
                }
                let rel_path = p.strip_prefix(&ml).unwrap_or(&p);
                let folders: Vec<String> = rel_path
                    .parent()
                    .map(|d| d.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect())
                    .unwrap_or_default();
                let (ignored, priority) = rules.judge(&folders);
                if ignored || best.as_ref().is_some_and(|b| b.priority >= priority) {
                    continue;
                }
                let rel = rel_path.display().to_string().replace('\\', "/");
                best = Some(ActiveModFile { path: p, mod_folder: name.clone(), rel, priority });
            }
        }
    }
    best
}

/// A place an asset can be read from: a loose file, or `"<archive.img>::<entry>"`.
#[derive(Debug, Clone)]
pub struct IndexedAsset {
    pub mod_folder: String,
    pub location: String,
    pub priority: i32,
}

/// `lowercase file name -> assets`, highest priority first, ignored mods left out; cached per GTA folder.
struct ModLoaderIndex {
    root: String,
    by_name: HashMap<String, Vec<IndexedAsset>>,
}

fn index_cell() -> &'static Mutex<Option<ModLoaderIndex>> {
    static CELL: OnceLock<Mutex<Option<ModLoaderIndex>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(None))
}

fn build_index(root: &str) -> ModLoaderIndex {
    let rules = ModLoaderRules::load(Path::new(root));
    let mut by_name: HashMap<String, Vec<IndexedAsset>> = HashMap::new();
    for w in walk_modloader(Path::new(root), &rules).into_iter().filter(|w| !w.ignored) {
        if w.kind == "img" {
            // Entries inside the archive (only the directory is read, not the data).
            if let Ok(arch) = ImgArchive::open(&w.path) {
                for e in &arch.entries {
                    let lower = e.name.to_ascii_lowercase();
                    let ext = lower.rsplit('.').next().unwrap_or("");
                    if IMG_ENTRY_KINDS.contains(&ext) {
                        by_name.entry(lower).or_default().push(IndexedAsset {
                            mod_folder: w.mod_folder.clone(),
                            location: format!("{}{IMG_ENTRY_SEP}{}", w.path.display(), e.name),
                            priority: w.priority,
                        });
                    }
                }
            }
            continue;
        }
        if let Some(n) = w.path.file_name() {
            by_name.entry(n.to_string_lossy().to_ascii_lowercase()).or_default().push(IndexedAsset {
                mod_folder: w.mod_folder.clone(),
                location: w.path.display().to_string(),
                priority: w.priority,
            });
        }
    }
    for list in by_name.values_mut() {
        // Higher priority wins; a loose file beats an archive entry of the same priority.
        list.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.location.contains(IMG_ENTRY_SEP).cmp(&b.location.contains(IMG_ENTRY_SEP)))
        });
    }
    ModLoaderIndex { root: root.to_string(), by_name }
}

/// ModLoader assets with this (case-insensitive) file name, e.g. `"camper.dff"`, winner first.
pub fn modloader_files_named(root: &str, file_name: &str) -> Vec<IndexedAsset> {
    let mut guard = match index_cell().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    if guard.as_ref().map(|i| i.root.as_str()) != Some(root) {
        *guard = Some(build_index(root));
    }
    guard
        .as_ref()
        .and_then(|i| i.by_name.get(&file_name.to_ascii_lowercase()).cloned())
        .unwrap_or_default()
}

/// Drop the cached index (files were added or removed).
pub fn invalidate_modloader_index() {
    if let Ok(mut g) = index_cell().lock() {
        *g = None;
    }
}

/// Read an asset location: a file path, or `"<archive.img>::<entry>"`.
pub fn read_asset_bytes(location: &str) -> Result<Vec<u8>, String> {
    if let Some((img, entry)) = location.rsplit_once(IMG_ENTRY_SEP) {
        if img.to_ascii_lowercase().ends_with(".img") {
            let arch = ImgArchive::open(Path::new(img)).map_err(|e| format!("Falha ao abrir '{img}': {e}"))?;
            let idx = arch
                .entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(entry))
                .ok_or_else(|| format!("'{entry}' não está em '{img}'."))?;
            return arch.read_entry_bytes(idx).map_err(|e| format!("Falha ao ler '{entry}': {e}"));
        }
    }
    std::fs::read(location).map_err(|e| format!("Falha ao ler '{location}': {e}"))
}

#[derive(Debug, Clone, Serialize)]
pub struct ModAssetFile {
    pub rel_path: String,
    pub abs_path: String,
    pub file_name: String,
    pub kind: String,
    pub size_bytes: u64,
    /// `modloader.ini` ignores this file's mod: the game does not load it.
    pub ignored: bool,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModFolderAssets {
    pub name: String,
    /// Every file of this folder is ignored by `modloader.ini`.
    pub ignored: bool,
    pub files: Vec<ModAssetFile>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModLoaderBrowseDto {
    pub modloader_dir: Option<String>,
    pub profile_note: String,
    pub mods: Vec<ModFolderAssets>,
    pub totals: HashMap<String, usize>,
}

fn gta_root(cat_state: &State<'_, CatalogState>) -> Result<Option<String>, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    Ok(cat.root_dir.clone())
}

/// List the TXD / DFF / IDE / IPL / COL / IMG files of every ModLoader mod folder.
#[tauri::command]
pub fn map_list_modloader_assets(cat_state: State<'_, CatalogState>) -> Result<ModLoaderBrowseDto, String> {
    let Some(root) = gta_root(&cat_state)? else {
        return Ok(ModLoaderBrowseDto {
            modloader_dir: None,
            profile_note: String::new(),
            mods: Vec::new(),
            totals: HashMap::new(),
        });
    };
    // Browsing is the moment the user expects fresh results; rebuild the lookup index too.
    invalidate_modloader_index();
    let rules = ModLoaderRules::load(Path::new(&root));
    let ml_dir = Path::new(&root).join("modloader");
    let mut mods: Vec<ModFolderAssets> = Vec::new();
    let mut totals: HashMap<String, usize> = HashMap::new();
    for w in walk_modloader(Path::new(&root), &rules) {
        *totals.entry(w.kind.clone()).or_default() += 1;
        let file = ModAssetFile {
            rel_path: w
                .path
                .strip_prefix(&ml_dir)
                .unwrap_or(&w.path)
                .display()
                .to_string()
                .replace('\\', "/"),
            abs_path: w.path.display().to_string(),
            file_name: w.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            kind: w.kind,
            size_bytes: std::fs::metadata(&w.path).map(|m| m.len()).unwrap_or(0),
            ignored: w.ignored,
            priority: w.priority,
        };
        match mods.last_mut() {
            Some(m) if m.name == w.mod_folder => m.files.push(file),
            _ => mods.push(ModFolderAssets { name: w.mod_folder, ignored: false, files: vec![file] }),
        }
    }
    for m in &mut mods {
        m.ignored = m.files.iter().all(|f| f.ignored);
        m.files.sort_by(|a, b| {
            a.kind
                .cmp(&b.kind)
                .then_with(|| a.rel_path.to_ascii_lowercase().cmp(&b.rel_path.to_ascii_lowercase()))
        });
    }
    Ok(ModLoaderBrowseDto {
        modloader_dir: ml_dir.is_dir().then(|| ml_dir.display().to_string()),
        profile_note: format!(
            "{} mod(s) ignorado(s) e {} prioridade(s) lidos do modloader.ini",
            rules.ignored.len(),
            rules.priority.len()
        ),
        mods,
        totals,
    })
}

/// One object definition read from an `.ide` file.
#[derive(Debug, Clone, Serialize)]
pub struct IdeObjectDto {
    pub section: String,
    pub id: u32,
    pub model_name: String,
    pub txd_name: String,
    pub draw_distance: Option<f32>,
    /// Loose ModLoader `.dff` file for this model (openable in the 3D viewport).
    pub dff_path: Option<String>,
    /// Loose ModLoader `.txd` file for this model's TXD.
    pub txd_path: Option<String>,
    /// Where the game reads the `.dff` from in ModLoader: a file or `"<archive.img>::<entry>"`.
    pub dff_location: Option<String>,
    /// Where the game reads the `.txd` from in ModLoader: a file or `"<archive.img>::<entry>"`.
    pub txd_location: Option<String>,
    /// Mod folder that provides the `.dff`.
    pub dff_mod: Option<String>,
}

/// Parse the `id, model, txd, ...` lines of the model-defining sections of an `.ide` text.
pub fn parse_ide_objects(text: &str) -> Vec<(String, u32, String, String, Option<f32>)> {
    const SECTIONS: &[&str] = &["objs", "tobj", "anim", "peds", "cars", "weap", "hier"];
    let mut out = Vec::new();
    let mut section: Option<String> = None;
    for raw in text.lines() {
        let line = gta_formats::strip_ipl_comment(raw);
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower == "end" {
            section = None;
            continue;
        }
        if section.is_none() {
            if SECTIONS.contains(&lower.as_str()) {
                section = Some(lower);
            } else if !lower.contains(',') {
                section = Some(String::new()); // other section: skip its lines
            }
            continue;
        }
        let Some(sec) = section.as_deref().filter(|s| !s.is_empty()) else { continue };
        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        if cols.len() < 3 {
            continue;
        }
        let Ok(id) = cols[0].parse::<u32>() else { continue };
        let draw = if sec == "objs" || sec == "tobj" {
            cols.get(3).and_then(|s| s.parse::<f32>().ok())
        } else {
            None
        };
        out.push((sec.to_string(), id, cols[1].to_string(), cols[2].to_string(), draw));
    }
    out
}

/// Objects defined by one `.ide` file, with the matching ModLoader `.dff` / `.txd` paths.
#[tauri::command]
pub fn map_inspect_modloader_ide(path: String, cat_state: State<'_, CatalogState>) -> Result<Vec<IdeObjectDto>, String> {
    let root = gta_root(&cat_state)?;
    let bytes = std::fs::read(&path).map_err(|e| format!("Falha ao ler '{path}': {e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(parse_ide_objects(&text)
        .into_iter()
        .map(|(section, id, model, txd, draw)| {
            let find = |name: String| {
                root.as_deref().and_then(|r| modloader_files_named(r, &name).into_iter().next())
            };
            let dff = find(format!("{model}.dff"));
            let txd_hit = find(format!("{txd}.txd"));
            let loose = |a: &Option<IndexedAsset>| {
                a.as_ref().filter(|a| !a.location.contains(IMG_ENTRY_SEP)).map(|a| a.location.clone())
            };
            IdeObjectDto {
                dff_path: loose(&dff),
                txd_path: loose(&txd_hit),
                dff_location: dff.as_ref().map(|a| a.location.clone()),
                txd_location: txd_hit.as_ref().map(|a| a.location.clone()),
                dff_mod: dff.map(|a| a.mod_folder),
                section,
                id,
                model_name: model,
                txd_name: txd,
                draw_distance: draw,
            }
        })
        .collect())
}

/// `id -> (model, txd)` from every ModLoader `.ide`, for IPLs that place ModLoader-only objects.
pub fn modloader_ide_ids(root: &str) -> HashMap<u32, (String, String)> {
    let rules = ModLoaderRules::load(Path::new(root));
    let mut ides: Vec<Walked> = walk_modloader(Path::new(root), &rules)
        .into_iter()
        .filter(|w| !w.ignored && w.kind == "ide")
        .collect();
    // Highest priority defines an id first.
    ides.sort_by(|a, b| b.priority.cmp(&a.priority));
    let mut out = HashMap::new();
    for w in ides {
        let Ok(bytes) = std::fs::read(&w.path) else { continue };
        for (_, id, model, txd, _) in parse_ide_objects(&String::from_utf8_lossy(&bytes)) {
            out.entry(id).or_insert((model, txd));
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
struct TxdPreviewMeta {
    name: String,
    width: u32,
    height: u32,
    original_width: u32,
    original_height: u32,
    has_alpha: bool,
    format: String,
    mip_count: usize,
    byte_len: usize,
}

#[derive(Debug, Clone, Serialize)]
struct TxdPreviewHeader {
    file_name: String,
    texture_count: usize,
    textures: Vec<TxdPreviewMeta>,
}

fn downscale(rgba: &[u8], mut w: u32, mut h: u32, max_dim: u32) -> (Vec<u8>, u32, u32) {
    let mut cur = rgba.to_vec();
    while (w > max_dim || h > max_dim) && w >= 2 && h >= 2 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut acc = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(w - 1);
                        let sy = (y * 2 + dy).min(h - 1);
                        acc += u32::from(cur[((sy * w + sx) * 4 + c) as usize]);
                    }
                    next[((y * nw + x) * 4 + c) as usize] = (acc / 4) as u8;
                }
            }
        }
        cur = next;
        w = nw;
        h = nh;
    }
    (cur, w, h)
}

/// Read-only texture thumbnails of a `.txd` file on disk (u32 header length + JSON header + RGBA).
#[tauri::command]
pub fn map_preview_txd_file(path: String, max_dim: Option<u32>) -> Result<Response, String> {
    let max_dim = max_dim.unwrap_or(128).clamp(16, 512);
    // `path` may also be an entry inside a ModLoader `.img` ("<archive.img>::<entry>").
    let bytes = read_asset_bytes(&path)?;
    let doc = TexDictionary::from_bytes(&bytes, TxdReadOptions { tolerant_block_lengths: true })
        .map_err(|e| format!("TXD inválido '{path}': {e}"))?;
    let mut metas = Vec::new();
    let mut pixels = Vec::new();
    for tex in &doc.textures {
        let Some(m0) = tex.mipmaps.first() else { continue };
        let (rgba, w, h) = downscale(&m0.rgba, m0.width, m0.height, max_dim);
        metas.push(TxdPreviewMeta {
            name: tex.name.clone(),
            width: w,
            height: h,
            original_width: m0.width,
            original_height: m0.height,
            has_alpha: tex.has_alpha,
            format: format!("{:?}", tex.compression),
            mip_count: tex.mipmaps.len(),
            byte_len: rgba.len(),
        });
        pixels.extend_from_slice(&rgba);
    }
    let header = TxdPreviewHeader {
        file_name: path
            .rsplit([IMG_ENTRY_SEP.chars().next().unwrap_or(':'), '/', '\\'])
            .next()
            .unwrap_or(&path)
            .to_string(),
        texture_count: doc.textures.len(),
        textures: metas,
    };
    let json = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(4 + json.len() + pixels.len());
    buf.extend_from_slice(&(json.len() as u32).to_le_bytes());
    buf.extend_from_slice(&json);
    buf.extend_from_slice(&pixels);
    Ok(Response::new(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Diagnostic against a real install: `GTA_STUDIO_ROOT` + `ML_PROBE=model,txd` (skipped otherwise).
    #[test]
    fn probe_real_modloader_model_textures() {
        let (Ok(root), Ok(probe)) = (std::env::var("GTA_STUDIO_ROOT"), std::env::var("ML_PROBE")) else {
            return;
        };
        let (model, txd) = probe.split_once(',').unwrap();
        for a in modloader_files_named(&root, &format!("{model}.dff")) {
            let clump = rw_core::parse_dff(&read_asset_bytes(&a.location).unwrap()).unwrap();
            let names: std::collections::BTreeSet<String> = clump.referenced_textures().into_iter().collect();
            eprintln!("DFF {} (prio {}): {names:?}", a.location, a.priority);
        }
        for a in modloader_files_named(&root, &format!("{txd}.txd")) {
            let doc = TexDictionary::from_bytes(&read_asset_bytes(&a.location).unwrap(), TxdReadOptions { tolerant_block_lengths: true }).unwrap();
            for t in &doc.textures {
                let m = &t.mipmaps[0];
                let n = (m.rgba.len() / 4).max(1) as u64;
                let avg: Vec<u64> = (0..4).map(|c| m.rgba.iter().skip(c).step_by(4).map(|v| u64::from(*v)).sum::<u64>() / n).collect();
                eprintln!("TXD {} (prio {}): {} {}x{} {:?} avg {avg:?}", a.location, a.priority, t.name, m.width, m.height, t.compression);
            }
        }
    }

    #[test]
    fn modloader_ini_profile_rules_are_applied() {
        let ini = "[Folder.Config]\nProfile = Default\n\n[Profiles.Default.Priority]\nproper fixes = 100\nprioridade 10 = 10\n\n[Profiles.Default.IgnoreMods]\nignore mods\n; comment\n\n[Profiles.Other.IgnoreMods]\nproper fixes\n";
        let r = ModLoaderRules::parse(ini);
        let f = |p: &[&str]| r.judge(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(f(&["Proper Fixes", "Additional Models"]), (false, 100));
        assert_eq!(f(&["Ignore Mods", "Inverted Map"]), (true, DEFAULT_PRIORITY));
        assert_eq!(f(&["Prioridade 10", "Proper HD Models"]), (false, 10));
        assert_eq!(f(&["Outro"]), (false, DEFAULT_PRIORITY));
    }

    #[test]
    fn ide_objects_are_read_from_model_sections_only() {
        let text = "# comment\nobjs\n18000, mymodel, mytxd, 299, 0\n18001,other ,othertxd, 100, 4 # tail\nend\ntxdp\nmytxd, generic\nend\ntobj\n18002, night, nighttxd, 300, 0, 20, 6\nend\npath\n1, 2, 3\nend\n";
        let objs = parse_ide_objects(text);
        assert_eq!(objs.len(), 3, "{objs:?}");
        assert_eq!(objs[0], ("objs".into(), 18000, "mymodel".into(), "mytxd".into(), Some(299.0)));
        assert_eq!(objs[1].2, "other");
        assert_eq!(objs[2].0, "tobj");
    }
}
