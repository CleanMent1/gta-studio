use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_MODLOADER_FOLDER: &str = "gta-studio";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum SaveTarget {
    /// Safe default: writes into `<gta_root>/modloader/<mod_folder>/...` following MixMods/ModLoader rules.
    ModLoader {
        #[serde(default)]
        mod_folder: Option<String>,
    },
    /// Writes directly to the game directory with mandatory `.bak` backup before overwriting.
    Direct,
}

impl Default for SaveTarget {
    fn default() -> Self {
        Self::ModLoader { mod_folder: None }
    }
}

impl SaveTarget {
    pub fn from_mode_str(mode: Option<&str>, mod_folder: Option<String>) -> Result<Self, String> {
        match mode.unwrap_or("modloader").trim().to_ascii_lowercase().as_str() {
            "modloader" | "" => Ok(Self::ModLoader { mod_folder }),
            "direct" => Ok(Self::Direct),
            other => Err(format!(
                "save_mode inválido '{other}'. Use 'modloader' (padrão seguro) ou 'direct'."
            )),
        }
    }

    pub fn is_modloader(&self) -> bool {
        matches!(self, Self::ModLoader { .. })
    }

    pub fn folder_name(&self) -> &str {
        match self {
            Self::ModLoader { mod_folder } => mod_folder
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_MODLOADER_FOLDER),
            Self::Direct => DEFAULT_MODLOADER_FOLDER,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderStatus {
    pub gta_root: String,
    pub modloader_installed: bool,
    pub modloader_dir_exists: bool,
    pub gta_studio_dir: String,
    pub asi_loader_detected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModFolderSummary {
    pub name: String,
    pub path: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub priority: i32,
    pub ignored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModConflictItem {
    pub asset_name: String,
    pub folders: Vec<String>,
    pub winner: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderOverview {
    pub status: ModLoaderStatus,
    pub folders: Vec<ModFolderSummary>,
    pub conflicts: Vec<ModConflictItem>,
    pub ini_path: String,
}

pub fn is_modloader_installed(gta_root: &Path) -> bool {
    gta_root.join("modloader.asi").is_file()
        || gta_root.join("scripts").join("modloader.asi").is_file()
}

pub fn is_asi_loader_present(gta_root: &Path) -> bool {
    for dll in [
        "vorbisHooked.dll",
        "dinput8.dll",
        "d3d9.dll",
        "dsound.dll",
        "msvcr100.dll",
    ] {
        if gta_root.join(dll).is_file() {
            return true;
        }
    }
    false
}

pub fn sanitize_mod_folder_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Ok(DEFAULT_MODLOADER_FOLDER.to_string());
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains(':') {
        return Err(format!(
            "Nome de pasta de mod inválido '{trimmed}': não use '/', '\\', ':' ou '..'."
        ));
    }
    Ok(trimmed.to_string())
}

pub fn modloader_mod_root(gta_root: &Path, mod_folder: Option<&str>) -> Result<PathBuf, String> {
    let folder = match mod_folder {
        Some(f) => sanitize_mod_folder_name(f)?,
        None => DEFAULT_MODLOADER_FOLDER.to_string(),
    };
    Ok(gta_root.join("modloader").join(folder))
}

pub fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for seg in rel.split(['/', '\\']) {
        if !seg.is_empty() && seg != "." && seg != ".." {
            out.push(seg);
        }
    }
    out
}

pub fn display_rel(gta_root: &Path, abs: &Path) -> String {
    abs.strip_prefix(gta_root)
        .unwrap_or(abs)
        .display()
        .to_string()
        .replace('\\', "/")
}

/// Write bytes into a ModLoader destination path and return the GTA-root-relative path.
pub fn write_modloader_file(gta_root: &Path, dest: &Path, bytes: &[u8]) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta {}: {e}", parent.display()))?;
    }
    fs::write(dest, bytes)
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
    Ok(display_rel(gta_root, dest))
}

/// Back up a game file before directly modifying it: the shared backup store
/// (`<GTA>/gta-studio-backups`: game original + the version before this change, so the change can
/// be reverted) and the legacy `.bak` next to the file.
pub fn ensure_backup(path: &Path) -> Result<Option<PathBuf>, String> {
    gta_formats::backup_store::before_write_file(
        gta_formats::backup_store::active_root().as_deref(),
        path,
    )?;
    if !path.is_file() {
        return Ok(None);
    }
    let bak = PathBuf::from(format!("{}.bak", path.display()));
    if !bak.exists() {
        fs::copy(path, &bak)
            .map_err(|e| format!("Falha ao criar backup {}: {e}", bak.display()))?;
    }
    Ok(Some(bak))
}

/// Resolve the preferred read path for a relative game file (e.g. `data/handling.cfg`):
/// if `prefer_modloader` is true and `<gta_root>/modloader/<mod_folder>/<rel>` exists, returns it.
pub fn resolve_data_read_path(
    gta_root: &Path,
    rel_path: &str,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> (PathBuf, bool) {
    if prefer_modloader {
        if let Ok(ml_root) = modloader_mod_root(gta_root, mod_folder) {
            let candidate = join_rel(&ml_root, rel_path);
            if candidate.is_file() {
                return (candidate, true);
            }
        }
    }
    (join_rel(gta_root, rel_path), false)
}

/// Priorities and ignored mods of the active `modloader.ini` profile (names lowercased).
fn active_profile_rules(gta_root: &Path) -> (HashMap<String, i32>, Vec<String>) {
    let mut priorities = HashMap::new();
    let mut ignored = Vec::new();
    let Ok(text) = fs::read_to_string(gta_root.join("modloader").join("modloader.ini")) else {
        return (priorities, ignored);
    };
    let mut profile = "default".to_string();
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut section = String::new();
    for raw in text.lines() {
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
        sections.push((section.clone(), line.to_string()));
    }
    for (sec, line) in &sections {
        if *sec == format!("profiles.{profile}.priority") {
            if let Some((k, v)) = line.split_once('=') {
                if let Ok(p) = v.trim().parse::<i32>() {
                    priorities.insert(k.trim().to_ascii_lowercase(), p);
                }
            }
        } else if *sec == format!("profiles.{profile}.ignoremods") {
            ignored.push(line.to_ascii_lowercase());
        }
    }
    (priorities, ignored)
}

/// The copy of `file_name` the game loads through ModLoader: the highest-priority file with that
/// name (any depth; any folder on its path can be a mod) outside ignored mods of the active
/// profile. Returns the path and its `/`-separated path under `modloader/`.
pub fn find_active_modloader_file(gta_root: &Path, file_name: &str) -> Option<(PathBuf, String)> {
    let ml = gta_root.join("modloader");
    let (priorities, ignored) = active_profile_rules(gta_root);
    let want = file_name.to_ascii_lowercase();
    let mut mods: Vec<PathBuf> = fs::read_dir(&ml).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    mods.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()));
    let mut best: Option<(PathBuf, String, i32)> = None;
    for m in mods {
        if m.file_name().is_none_or(|n| n.to_string_lossy().starts_with('.')) {
            continue;
        }
        let mut stack = vec![m];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if !p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase() == want) {
                    continue;
                }
                let rel = p.strip_prefix(&ml).unwrap_or(&p).to_path_buf();
                let folders: Vec<String> = rel
                    .parent()
                    .map(|d| d.components().map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase()).collect())
                    .unwrap_or_default();
                if folders.iter().any(|f| ignored.contains(f)) {
                    continue;
                }
                let priority = folders.iter().filter_map(|f| priorities.get(f).copied()).max().unwrap_or(50);
                if best.as_ref().is_some_and(|b| b.2 >= priority) {
                    continue;
                }
                best = Some((p.clone(), rel.display().to_string().replace('\\', "/"), priority));
            }
        }
    }
    best.map(|(p, rel, _)| (p, rel))
}

pub fn get_modloader_status(gta_root: &Path) -> ModLoaderStatus {
    let ml_dir = gta_root.join("modloader");
    let studio_dir = ml_dir.join(DEFAULT_MODLOADER_FOLDER);
    ModLoaderStatus {
        gta_root: gta_root.display().to_string(),
        modloader_installed: is_modloader_installed(gta_root),
        modloader_dir_exists: ml_dir.is_dir(),
        gta_studio_dir: studio_dir.display().to_string(),
        asi_loader_detected: is_asi_loader_present(gta_root),
    }
}

/// Scan `modloader/` subfolders, parse `modloader.ini` priorities/IgnoreMods and detect asset conflicts.
pub fn inspect_modloader_overview(gta_root: &Path) -> ModLoaderOverview {
    let status = get_modloader_status(gta_root);
    let ml_dir = gta_root.join("modloader");
    let ini_path = ml_dir.join("modloader.ini");

    let mut priorities: HashMap<String, i32> = HashMap::new();
    let mut ignored: HashMap<String, bool> = HashMap::new();

    if let Ok(text) = fs::read_to_string(&ini_path) {
        let mut section = String::new();
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                continue;
            }
            if t.starts_with('[') && t.ends_with(']') {
                section = t[1..t.len() - 1].trim().to_ascii_lowercase();
                continue;
            }
            if section.ends_with(".priority") {
                if let Some((k, v)) = t.split_once('=') {
                    if let Ok(p) = v.trim().parse::<i32>() {
                        priorities.insert(k.trim().to_ascii_lowercase(), p);
                    }
                }
            } else if section.ends_with(".ignoremods") {
                let name = t.split('=').next().unwrap_or(t).trim().to_ascii_lowercase();
                if !name.is_empty() {
                    ignored.insert(name, true);
                }
            }
        }
    }

    let mut folders = Vec::new();
    let mut asset_owners: BTreeMap<String, Vec<(String, i32)>> = BTreeMap::new();

    if let Ok(rd) = fs::read_dir(&ml_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            let priority = *priorities.get(&lower).unwrap_or(&50);
            let is_ignored = *ignored.get(&lower).unwrap_or(&false);

            let mut file_count = 0usize;
            let mut total_bytes = 0u64;
            let mut stack = vec![p.clone()];
            while let Some(dir) = stack.pop() {
                if let Ok(sub) = fs::read_dir(&dir) {
                    for e in sub.flatten() {
                        let ep = e.path();
                        if ep.is_dir() {
                            stack.push(ep);
                        } else if ep.is_file() {
                            file_count += 1;
                            total_bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
                            if !is_ignored {
                                if let Some(fname) = ep.file_name().and_then(|n| n.to_str()) {
                                    let fl = fname.to_ascii_lowercase();
                                    if !fl.ends_with(".txt") && !fl.ends_with(".md") && !fl.ends_with(".ini") {
                                        asset_owners
                                            .entry(fl)
                                            .or_default()
                                            .push((name.clone(), priority));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            folders.push(ModFolderSummary {
                name,
                path: p.display().to_string(),
                file_count,
                total_bytes,
                priority,
                ignored: is_ignored,
            });
        }
    }

    folders.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.name.cmp(&b.name)));

    let mut conflicts = Vec::new();
    for (asset_name, mut owners) in asset_owners {
        owners.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        owners.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
        if owners.len() > 1 {
            let winner = owners[0].0.clone();
            let folder_names = owners.into_iter().map(|(f, _)| f).collect();
            conflicts.push(ModConflictItem {
                asset_name,
                folders: folder_names,
                winner,
            });
        }
    }

    ModLoaderOverview {
        status,
        folders,
        conflicts,
        ini_path: ini_path.display().to_string(),
    }
}

pub fn create_mod_folder(gta_root: &Path, folder_name: &str) -> Result<PathBuf, String> {
    let clean = sanitize_mod_folder_name(folder_name)?;
    let dir = gta_root.join("modloader").join(&clean);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Falha ao criar pasta de mod {}: {e}", dir.display()))?;
    Ok(dir)
}

pub fn rename_mod_folder(gta_root: &Path, old_name: &str, new_name: &str) -> Result<PathBuf, String> {
    let old_clean = sanitize_mod_folder_name(old_name)?;
    let new_clean = sanitize_mod_folder_name(new_name)?;
    let src = gta_root.join("modloader").join(&old_clean);
    let dst = gta_root.join("modloader").join(&new_clean);
    if !src.is_dir() {
        return Err(format!("Pasta de mod não encontrada: {}", src.display()));
    }
    if dst.exists() {
        return Err(format!("Já existe uma pasta de mod com o nome '{new_clean}'."));
    }
    fs::rename(&src, &dst)
        .map_err(|e| format!("Falha ao renomear pasta de mod: {e}"))?;
    Ok(dst)
}

pub fn delete_mod_folder(gta_root: &Path, folder_name: &str) -> Result<(), String> {
    let clean = sanitize_mod_folder_name(folder_name)?;
    let dir = gta_root.join("modloader").join(&clean);
    if !dir.is_dir() {
        return Err(format!("Pasta de mod não encontrada: {}", dir.display()));
    }
    fs::remove_dir_all(&dir)
        .map_err(|e| format!("Falha ao remover pasta de mod {}: {e}", dir.display()))?;
    Ok(())
}
