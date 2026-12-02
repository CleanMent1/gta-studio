use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;

use super::catalog_commands::CatalogState;
use super::history_commands::{make_file_target, record_change};
use super::modloader_commands::{is_asi_loader_present, is_modloader_installed};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModFileEntryDto {
    pub rel_path: String,
    pub abs_path: String,
    pub file_name: String,
    pub ext: String,
    pub size_bytes: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModFolderDto {
    pub name: String,
    pub abs_path: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub disabled_by_dot_prefix: bool,
    pub has_non_ascii_warning: bool,
    pub has_txd_folder_warning: bool,
    pub files: Vec<ModFileEntryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModConflictEntryDto {
    /// Lowercase normalized key (filename for IMG-like assets or relative path for `data/` files)
    pub conflict_key: String,
    pub display_name: String,
    /// Mods that provide this file, sorted by effective priority descending (index 0 wins!)
    pub providers: Vec<ModConflictProviderDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModConflictProviderDto {
    pub mod_name: String,
    pub rel_path: String,
    pub abs_path: String,
    pub priority: u32,
    pub is_winner: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderProfileDto {
    pub name: String,
    pub ignore_all_mods: bool,
    pub exclude_all_mods: bool,
    pub ignore_all_files: bool,
    pub parents: String,
    pub use_if_module: String,
    pub use_if_cmd_arg: String,
    pub priorities: BTreeMap<String, u32>,
    pub ignore_mods: Vec<String>,
    pub include_mods: Vec<String>,
    pub ignore_files: Vec<String>,
    pub exclusive_mods: Vec<String>,
}

impl Default for ModLoaderProfileDto {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
            ignore_all_mods: false,
            exclude_all_mods: false,
            ignore_all_files: false,
            parents: String::new(),
            use_if_module: String::new(),
            use_if_cmd_arg: String::new(),
            priorities: BTreeMap::new(),
            ignore_mods: Vec::new(),
            include_mods: Vec::new(),
            ignore_files: Vec::new(),
            exclusive_mods: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderIniDto {
    pub active_profile: String,
    pub priority_limit: u32,
    pub profiles: Vec<ModLoaderProfileDto>,
}

impl Default for ModLoaderIniDto {
    fn default() -> Self {
        Self {
            active_profile: "Default".to_string(),
            priority_limit: 100,
            profiles: vec![ModLoaderProfileDto::default()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderGlobalConfigDto {
    pub enable_log: bool,
    pub immediate_flush: bool,
    pub max_log_size: u64,
    pub enable_menu: bool,
    pub enable_plugins: bool,
    pub enable_mods: bool,
    pub auto_refresh: bool,
}

impl Default for ModLoaderGlobalConfigDto {
    fn default() -> Self {
        Self {
            enable_log: true,
            immediate_flush: false,
            max_log_size: 5_242_880,
            enable_menu: true,
            enable_plugins: true,
            enable_mods: true,
            auto_refresh: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ModLoaderManagerStateDto {
    pub gta_root: Option<String>,
    pub modloader_dir: Option<String>,
    pub ini_path: Option<String>,
    pub global_config_path: Option<String>,
    pub modloader_log_path: Option<String>,
    pub modloader_installed: bool,
    pub asi_loader_detected: bool,
    pub modloader_dir_exists: bool,
    pub mods: Vec<ModFolderDto>,
    pub ini: ModLoaderIniDto,
    pub global_config: ModLoaderGlobalConfigDto,
    pub conflicts: Vec<ModConflictEntryDto>,
    pub ini_raw_preview: String,
    pub modloader_log_tail: Option<String>,
}

fn require_gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat
        .root_dir
        .clone()
        .ok_or_else(|| "Selecione a Pasta do GTA no topo antes de gerenciar o ModLoader.".to_string())?;
    Ok(PathBuf::from(root))
}

fn strip_ini_comment(line: &str) -> &str {
    // Strip `;` or `#` comments outside values cleanly
    let mut end = line.len();
    for (idx, ch) in line.char_indices() {
        if ch == ';' || ch == '#' {
            end = idx;
            break;
        }
    }
    line[..end].trim()
}

fn parse_ini_bool(val: &str, default: bool) -> bool {
    match val.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => true,
        "false" | "0" | "no" | "off" => false,
        _ => default,
    }
}

/// Parse `modloader/modloader.ini` following `thelink2012/modloader` v0.3.7+ syntax.
pub fn parse_modloader_ini(content: &str) -> ModLoaderIniDto {
    let mut dto = ModLoaderIniDto {
        active_profile: "Default".to_string(),
        priority_limit: 100,
        profiles: Vec::new(),
    };
    let mut profile_order: Vec<String> = Vec::new();
    let mut profile_map: HashMap<String, ModLoaderProfileDto> = HashMap::new();

    let mut current_section = String::new();

    for raw_line in content.lines() {
        let line = strip_ini_comment(raw_line);
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && line.len() >= 2 {
            current_section = line[1..line.len() - 1].trim().to_string();
            // Ensure profile exists even if section is empty
            if let Some(rest) = strip_prefix_ignore_ascii(&current_section, "Profiles.") {
                if let Some((pname, _sub)) = split_profile_section(rest) {
                    ensure_profile(&mut profile_order, &mut profile_map, pname);
                }
            }
            continue;
        }

        if current_section.eq_ignore_ascii_case("Folder.Config") {
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                if key.eq_ignore_ascii_case("Profile") && !val.is_empty() {
                    dto.active_profile = val.to_string();
                } else if key.eq_ignore_ascii_case("PriorityLimit") {
                    if let Ok(n) = val.parse::<u32>() {
                        dto.priority_limit = n.max(1);
                    }
                }
            }
            continue;
        }

        if let Some(rest) = strip_prefix_ignore_ascii(&current_section, "Profiles.") {
            let Some((pname, sub)) = split_profile_section(rest) else {
                continue;
            };
            let prof = ensure_profile(&mut profile_order, &mut profile_map, pname);

            if sub.eq_ignore_ascii_case("Config") {
                if let Some((k, v)) = line.split_once('=') {
                    let key = k.trim();
                    let val = v.trim();
                    if key.eq_ignore_ascii_case("IgnoreAllMods") {
                        prof.ignore_all_mods = parse_ini_bool(val, false);
                    } else if key.eq_ignore_ascii_case("ExcludeAllMods") {
                        prof.exclude_all_mods = parse_ini_bool(val, false);
                    } else if key.eq_ignore_ascii_case("IgnoreAllFiles") {
                        prof.ignore_all_files = parse_ini_bool(val, false);
                    } else if key.eq_ignore_ascii_case("Parents")
                        || key.eq_ignore_ascii_case("Inherit")
                    {
                        prof.parents = val.to_string();
                    } else if key.eq_ignore_ascii_case("UseIfModule") {
                        prof.use_if_module = val.to_string();
                    } else if key.eq_ignore_ascii_case("UseIfCmdArg") {
                        prof.use_if_cmd_arg = val.to_string();
                    }
                }
            } else if sub.eq_ignore_ascii_case("Priority") {
                if let Some((k, v)) = line.split_once('=') {
                    let mod_name = k.trim();
                    if !mod_name.is_empty() {
                        if let Ok(prio) = v.trim().parse::<u32>() {
                            prof.priorities.insert(mod_name.to_string(), prio);
                        }
                    }
                }
            } else if sub.eq_ignore_ascii_case("IgnoreMods") {
                push_unique_ci(&mut prof.ignore_mods, line);
            } else if sub.eq_ignore_ascii_case("IncludeMods") {
                push_unique_ci(&mut prof.include_mods, line);
            } else if sub.eq_ignore_ascii_case("IgnoreFiles") {
                push_unique_ci(&mut prof.ignore_files, line);
            } else if sub.eq_ignore_ascii_case("ExclusiveMods") {
                push_unique_ci(&mut prof.exclusive_mods, line);
            }
        }
    }

    ensure_profile(&mut profile_order, &mut profile_map, &dto.active_profile);
    if profile_order.is_empty() {
        ensure_profile(&mut profile_order, &mut profile_map, "Default");
    }

    for name in profile_order {
        if let Some(p) = profile_map.remove(&name) {
            dto.profiles.push(p);
        }
    }
    dto
}

fn strip_prefix_ignore_ascii<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn split_profile_section(rest: &str) -> Option<(&str, &str)> {
    let dot = rest.rfind('.')?;
    let pname = rest[..dot].trim();
    let sub = rest[dot + 1..].trim();
    if pname.is_empty() || sub.is_empty() {
        return None;
    }
    Some((pname, sub))
}

fn ensure_profile<'a>(
    order: &mut Vec<String>,
    map: &'a mut HashMap<String, ModLoaderProfileDto>,
    name: &str,
) -> &'a mut ModLoaderProfileDto {
    if let Some(existing) = order.iter().find(|n| n.eq_ignore_ascii_case(name)).cloned() {
        return map.get_mut(&existing).unwrap();
    }
    let owned = name.to_string();
    order.push(owned.clone());
    map.insert(
        owned.clone(),
        ModLoaderProfileDto {
            name: owned.clone(),
            ..Default::default()
        },
    );
    map.get_mut(&owned).unwrap()
}

fn push_unique_ci(list: &mut Vec<String>, item: &str) {
    let trimmed = item.trim();
    if trimmed.is_empty() {
        return;
    }
    if !list.iter().any(|x| x.eq_ignore_ascii_case(trimmed)) {
        list.push(trimmed.to_string());
    }
}

/// Serialize `ModLoaderIniDto` into clean `modloader/modloader.ini` format compatible with `thelink2012/modloader`.
pub fn serialize_modloader_ini(ini: &ModLoaderIniDto) -> String {
    let mut out = String::new();
    let limit = ini.priority_limit.max(1);
    let active = if ini.active_profile.trim().is_empty() {
        "Default"
    } else {
        ini.active_profile.trim()
    };

    out.push_str("; Mod Loader Folder Config File (gerenciado pelo GTA Studio)\r\n");
    out.push_str("[Folder.Config]\r\n");
    out.push_str(&format!("Profile = {active}\r\n"));
    out.push_str(&format!("PriorityLimit = {limit}\r\n"));

    for prof in &ini.profiles {
        let pname = prof.name.trim();
        if pname.is_empty() {
            continue;
        }
        out.push_str(&format!("\r\n[Profiles.{pname}.Config]\r\n"));
        out.push_str(&format!("IgnoreAllMods = {}\r\n", prof.ignore_all_mods));
        out.push_str(&format!("ExcludeAllMods = {}\r\n", prof.exclude_all_mods));
        if prof.ignore_all_files {
            out.push_str("IgnoreAllFiles = true\r\n");
        }
        if !prof.parents.trim().is_empty() {
            out.push_str(&format!("Parents = {}\r\n", prof.parents.trim()));
        }
        if !prof.use_if_module.trim().is_empty() {
            out.push_str(&format!("UseIfModule = {}\r\n", prof.use_if_module.trim()));
        }
        if !prof.use_if_cmd_arg.trim().is_empty() {
            out.push_str(&format!("UseIfCmdArg = {}\r\n", prof.use_if_cmd_arg.trim()));
        }

        out.push_str(&format!("\r\n[Profiles.{pname}.Priority]\r\n"));
        // Sort priorities highest-first for clean readability in modloader.ini
        let mut sorted_prios: Vec<(&String, &u32)> = prof.priorities.iter().collect();
        sorted_prios.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase())));
        for (mod_name, prio) in sorted_prios {
            let clamped = (*prio).min(limit);
            out.push_str(&format!("{mod_name} = {clamped}\r\n"));
        }

        out.push_str(&format!("\r\n[Profiles.{pname}.IgnoreMods]\r\n"));
        for item in &prof.ignore_mods {
            let t = item.trim();
            if !t.is_empty() {
                out.push_str(&format!("{t}\r\n"));
            }
        }

        out.push_str(&format!("\r\n[Profiles.{pname}.IncludeMods]\r\n"));
        for item in &prof.include_mods {
            let t = item.trim();
            if !t.is_empty() {
                out.push_str(&format!("{t}\r\n"));
            }
        }

        out.push_str(&format!("\r\n[Profiles.{pname}.IgnoreFiles]\r\n"));
        for item in &prof.ignore_files {
            let t = item.trim();
            if !t.is_empty() {
                out.push_str(&format!("{t}\r\n"));
            }
        }

        out.push_str(&format!("\r\n[Profiles.{pname}.ExclusiveMods]\r\n"));
        for item in &prof.exclusive_mods {
            let t = item.trim();
            if !t.is_empty() {
                out.push_str(&format!("{t}\r\n"));
            }
        }
    }

    out
}

pub fn parse_global_config(content: &str) -> ModLoaderGlobalConfigDto {
    let mut cfg = ModLoaderGlobalConfigDto::default();
    for raw in content.lines() {
        let line = strip_ini_comment(raw);
        if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("EnableLog") {
                cfg.enable_log = parse_ini_bool(val, cfg.enable_log);
            } else if key.eq_ignore_ascii_case("ImmediateFlush") {
                cfg.immediate_flush = parse_ini_bool(val, cfg.immediate_flush);
            } else if key.eq_ignore_ascii_case("MaxLogSize") {
                if let Ok(n) = val.parse::<u64>() {
                    cfg.max_log_size = n;
                }
            } else if key.eq_ignore_ascii_case("EnableMenu") {
                cfg.enable_menu = parse_ini_bool(val, cfg.enable_menu);
            } else if key.eq_ignore_ascii_case("EnablePlugins") {
                cfg.enable_plugins = parse_ini_bool(val, cfg.enable_plugins);
            } else if key.eq_ignore_ascii_case("EnableMods") {
                cfg.enable_mods = parse_ini_bool(val, cfg.enable_mods);
            } else if key.eq_ignore_ascii_case("AutoRefresh") {
                cfg.auto_refresh = parse_ini_bool(val, cfg.auto_refresh);
            }
        }
    }
    cfg
}

pub fn serialize_global_config(cfg: &ModLoaderGlobalConfigDto) -> String {
    format!(
        "[Config]\r\n\
         EnableLog = {}\r\n\
         ImmediateFlush = {}\r\n\
         MaxLogSize = {}\r\n\
         EnableMenu = {}\r\n\
         EnablePlugins = {}\r\n\
         EnableMods = {}\r\n\
         AutoRefresh = {}\r\n",
        cfg.enable_log,
        cfg.immediate_flush,
        cfg.max_log_size,
        cfg.enable_menu,
        cfg.enable_plugins,
        cfg.enable_mods,
        cfg.auto_refresh,
    )
}

/// Simple wildcard matcher (`*` and `?`, case-insensitive) matching ModLoader rules.
pub fn wildcard_match_ci(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let t: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_idx, mut match_idx) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn scan_mod_folder(mod_dir: &Path) -> ModFolderDto {
    let name = mod_dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let disabled_by_dot_prefix = name.starts_with(". ") || name == ".";
    let has_non_ascii_warning = !name.is_ascii();

    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    let mut file_count = 0usize;
    let mut has_txd_folder_warning = false;

    fn walk_dir(
        root: &Path,
        dir: &Path,
        files: &mut Vec<ModFileEntryDto>,
        total_bytes: &mut u64,
        file_count: &mut usize,
        has_txd_folder_warning: &mut bool,
    ) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut items: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
        items.sort_by(|a, b| {
            b.is_dir()
                .cmp(&a.is_dir())
                .then_with(|| a.file_name().cmp(&b.file_name()))
        });

        for p in items {
            let rel = p
                .strip_prefix(root)
                .ok()
                .map(|r| r.display().to_string().replace('\\', "/"))
                .unwrap_or_default();
            let fname = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if p.is_dir() {
                // Warn if a subfolder is literally named `txd` (MixMods critical warning unless real sprites)
                if fname.eq_ignore_ascii_case("txd") && !rel.to_ascii_lowercase().starts_with("models/txd") {
                    *has_txd_folder_warning = true;
                }
                files.push(ModFileEntryDto {
                    rel_path: rel,
                    abs_path: p.display().to_string(),
                    file_name: fname,
                    ext: String::new(),
                    size_bytes: 0,
                    is_dir: true,
                });
                walk_dir(root, &p, files, total_bytes, file_count, has_txd_folder_warning);
            } else {
                let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                let ext = p
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                *total_bytes += sz;
                *file_count += 1;
                files.push(ModFileEntryDto {
                    rel_path: rel,
                    abs_path: p.display().to_string(),
                    file_name: fname,
                    ext,
                    size_bytes: sz,
                    is_dir: false,
                });
            }
        }
    }

    walk_dir(
        mod_dir,
        mod_dir,
        &mut files,
        &mut total_bytes,
        &mut file_count,
        &mut has_txd_folder_warning,
    );

    ModFolderDto {
        name,
        abs_path: mod_dir.display().to_string(),
        file_count,
        total_bytes,
        disabled_by_dot_prefix,
        has_non_ascii_warning,
        has_txd_folder_warning,
        files,
    }
}

fn is_mod_active_in_profile(
    mod_folder: &ModFolderDto,
    active_profile: &ModLoaderProfileDto,
    all_profiles: &[ModLoaderProfileDto],
) -> bool {
    if mod_folder.disabled_by_dot_prefix {
        return false;
    }
    if active_profile.ignore_all_mods {
        return false;
    }
    if let Some(&prio) = active_profile
        .priorities
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(&mod_folder.name))
        .map(|(_, v)| v)
    {
        if prio == 0 {
            return false;
        }
    }
    if active_profile
        .ignore_mods
        .iter()
        .any(|pat| wildcard_match_ci(pat, &mod_folder.name))
    {
        return false;
    }
    if active_profile.exclude_all_mods
        && !active_profile
            .include_mods
            .iter()
            .any(|pat| wildcard_match_ci(pat, &mod_folder.name))
    {
        return false;
    }
    // Check if exclusive to ANOTHER profile
    for other in all_profiles {
        if other.name.eq_ignore_ascii_case(&active_profile.name) {
            continue;
        }
        if other
            .exclusive_mods
            .iter()
            .any(|pat| wildcard_match_ci(pat, &mod_folder.name))
            && !active_profile
                .exclusive_mods
                .iter()
                .any(|pat| wildcard_match_ci(pat, &mod_folder.name))
        {
            return false;
        }
    }
    true
}

fn effective_priority(mod_name: &str, profile: &ModLoaderProfileDto, limit: u32) -> u32 {
    profile
        .priorities
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(mod_name))
        .map(|(_, &p)| p.min(limit))
        .unwrap_or_else(|| 50.min(limit))
}

fn conflict_key_for_file(file: &ModFileEntryDto) -> Option<(String, String)> {
    if file.is_dir {
        return None;
    }
    let ext = file.ext.as_str();
    // Ignore readme/documentation/meta files from conflict noise
    if matches!(ext, "txt" | "md" | "url" | "jpg" | "jpeg" | "png" | "bmp" | "log" | "bak") {
        return None;
    }
    let low_rel = file.rel_path.to_ascii_lowercase();
    let low_name = file.file_name.to_ascii_lowercase();

    // Assets routed into IMG archives collide by filename (except player.img vs gta3.img)
    if matches!(ext, "dff" | "txd" | "col" | "ifp") {
        if low_rel.starts_with("player.img/") {
            return Some((
                format!("player.img/{low_name}"),
                format!("player.img/{}", file.file_name),
            ));
        }
        if low_rel.starts_with("txd/") || low_rel.starts_with("models/txd/") {
            return Some((
                format!("sprites/{low_name}"),
                format!("models/txd/{}", file.file_name),
            ));
        }
        return Some((low_name, file.file_name.clone()));
    }
    // Data/IPL/IDE/CFG/DAT/CS/ASI/IMG files collide by relative path or filename
    Some((low_name, file.file_name.clone()))
}

pub fn detect_mod_conflicts(
    mods: &[ModFolderDto],
    ini: &ModLoaderIniDto,
) -> Vec<ModConflictEntryDto> {
    let active_profile = ini
        .profiles
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(&ini.active_profile))
        .or_else(|| ini.profiles.first());
    let Some(profile) = active_profile else {
        return Vec::new();
    };

    let mut by_key: HashMap<String, (String, Vec<ModConflictProviderDto>)> = HashMap::new();

    for m in mods {
        if !is_mod_active_in_profile(m, profile, &ini.profiles) {
            continue;
        }
        let prio = effective_priority(&m.name, profile, ini.priority_limit.max(1));
        for f in &m.files {
            if profile
                .ignore_files
                .iter()
                .any(|pat| wildcard_match_ci(pat, &f.file_name) || wildcard_match_ci(pat, &f.rel_path))
            {
                continue;
            }
            let Some((key, disp)) = conflict_key_for_file(f) else {
                continue;
            };
            let entry = by_key.entry(key).or_insert_with(|| (disp, Vec::new()));
            if !entry
                .1
                .iter()
                .any(|p| p.mod_name.eq_ignore_ascii_case(&m.name))
            {
                entry.1.push(ModConflictProviderDto {
                    mod_name: m.name.clone(),
                    rel_path: f.rel_path.clone(),
                    abs_path: f.abs_path.clone(),
                    priority: prio,
                    is_winner: false,
                });
            }
        }
    }

    let mut conflicts = Vec::new();
    for (conflict_key, (display_name, mut providers)) in by_key {
        if providers.len() < 2 {
            continue;
        }
        providers.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.mod_name.to_ascii_lowercase().cmp(&b.mod_name.to_ascii_lowercase()))
        });
        if let Some(first) = providers.first_mut() {
            first.is_winner = true;
        }
        conflicts.push(ModConflictEntryDto {
            conflict_key,
            display_name,
            providers,
        });
    }

    conflicts.sort_by(|a, b| {
        b.providers
            .len()
            .cmp(&a.providers.len())
            .then_with(|| a.display_name.to_ascii_lowercase().cmp(&b.display_name.to_ascii_lowercase()))
    });
    conflicts
}

fn read_tail_lines(path: &Path, max_lines: usize) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let lines: Vec<&str> = raw.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    Some(lines[start..].join("\n"))
}

fn build_manager_state(gta_root: &Path) -> ModLoaderManagerStateDto {
    let ml_dir = gta_root.join("modloader");
    let ini_path = ml_dir.join("modloader.ini");
    let global_cfg_path = ml_dir.join(".data").join("config.ini");
    let ml_log_path = ml_dir.join("modloader.log");

    let ini = if ini_path.is_file() {
        fs::read_to_string(&ini_path)
            .map(|s| parse_modloader_ini(&s))
            .unwrap_or_default()
    } else {
        ModLoaderIniDto::default()
    };

    let global_config = if global_cfg_path.is_file() {
        fs::read_to_string(&global_cfg_path)
            .map(|s| parse_global_config(&s))
            .unwrap_or_default()
    } else {
        ModLoaderGlobalConfigDto::default()
    };

    let mut mods = Vec::new();
    if ml_dir.is_dir() {
        if let Ok(rd) = fs::read_dir(&ml_dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if !p.is_dir() {
                    continue;
                }
                let fname = p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                // Skip internal ModLoader metadata directories
                if fname.eq_ignore_ascii_case(".data") || fname.eq_ignore_ascii_case(".profiles") {
                    continue;
                }
                mods.push(scan_mod_folder(&p));
            }
        }
    }

    let active_prof = ini
        .profiles
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(&ini.active_profile))
        .or_else(|| ini.profiles.first());

    if let Some(prof) = active_prof {
        let limit = ini.priority_limit.max(1);
        mods.sort_by(|a, b| {
            let pa = effective_priority(&a.name, prof, limit);
            let pb = effective_priority(&b.name, prof, limit);
            pb.cmp(&pa)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
    }

    let conflicts = detect_mod_conflicts(&mods, &ini);
    let ini_raw_preview = serialize_modloader_ini(&ini);
    let modloader_log_tail = read_tail_lines(&ml_log_path, 200);

    ModLoaderManagerStateDto {
        gta_root: Some(gta_root.display().to_string()),
        modloader_dir: Some(ml_dir.display().to_string()),
        ini_path: Some(ini_path.display().to_string()),
        global_config_path: Some(global_cfg_path.display().to_string()),
        modloader_log_path: Some(ml_log_path.display().to_string()),
        modloader_installed: is_modloader_installed(gta_root),
        asi_loader_detected: is_asi_loader_present(gta_root),
        modloader_dir_exists: ml_dir.is_dir(),
        mods,
        ini,
        global_config,
        conflicts,
        ini_raw_preview,
        modloader_log_tail,
    }
}

/// Inspect the entire `modloader/` folder, `modloader.ini`, `.data/config.ini`, conflicts, and `modloader.log`.
#[tauri::command(async)]
pub fn modloader_manager_get_state(
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderManagerStateDto, String> {
    let root_opt = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.clone()
    };
    let Some(root_str) = root_opt else {
        return Ok(ModLoaderManagerStateDto {
            gta_root: None,
            modloader_dir: None,
            ini_path: None,
            global_config_path: None,
            modloader_log_path: None,
            modloader_installed: false,
            asi_loader_detected: false,
            modloader_dir_exists: false,
            mods: Vec::new(),
            ini: ModLoaderIniDto::default(),
            global_config: ModLoaderGlobalConfigDto::default(),
            conflicts: Vec::new(),
            ini_raw_preview: serialize_modloader_ini(&ModLoaderIniDto::default()),
            modloader_log_tail: None,
        });
    };
    Ok(build_manager_state(Path::new(&root_str)))
}

/// Save the complete `modloader/modloader.ini` (profiles, priorities, IgnoreMods, IncludeMods, IgnoreFiles, ExclusiveMods).
#[tauri::command(async)]
pub fn modloader_manager_save_ini(
    ini: ModLoaderIniDto,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderManagerStateDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_dir = gta_root.join("modloader");
    fs::create_dir_all(&ml_dir).map_err(|e| format!("Falha ao criar pasta modloader/: {e}"))?;
    let ini_path = ml_dir.join("modloader.ini");
    let content = serialize_modloader_ini(&ini);
    fs::write(&ini_path, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar modloader.ini: {e}"))?;

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "modloader",
        "Salvar modloader.ini",
        format!(
            "Atualizado modloader.ini (perfil ativo: {}, {} perfil(is), limite {})",
            ini.active_profile,
            ini.profiles.len(),
            ini.priority_limit
        ),
        None,
        true,
        vec![make_file_target(&ini_path)],
    );

    Ok(build_manager_state(&gta_root))
}

/// Save `modloader/.data/config.ini` (EnableMenu, AutoRefresh, EnableMods, EnablePlugins, EnableLog, etc.).
#[tauri::command(async)]
pub fn modloader_manager_save_global_config(
    config: ModLoaderGlobalConfigDto,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderManagerStateDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = gta_root.join("modloader").join(".data");
    fs::create_dir_all(&data_dir).map_err(|e| format!("Falha ao criar modloader/.data: {e}"))?;
    let cfg_path = data_dir.join("config.ini");
    let content = serialize_global_config(&config);
    fs::write(&cfg_path, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar modloader/.data/config.ini: {e}"))?;

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "modloader",
        "Configurar ModLoader",
        "Salvas configurações globais em modloader/.data/config.ini",
        Some(format!(
            "EnableMenu={} · AutoRefresh={} · EnableMods={} · EnablePlugins={}",
            config.enable_menu, config.auto_refresh, config.enable_mods, config.enable_plugins
        )),
        true,
        vec![make_file_target(&cfg_path)],
    );

    Ok(build_manager_state(&gta_root))
}

/// Create a new mod folder inside `modloader/<name>`.
#[tauri::command(async)]
pub fn modloader_manager_create_folder(
    name: String,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderManagerStateDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("Nome de pasta inválido para o ModLoader.".into());
    }
    if trimmed.eq_ignore_ascii_case(".data") || trimmed.eq_ignore_ascii_case(".profiles") {
        return Err("Nome reservado pelo ModLoader.".into());
    }
    let dir = gta_root.join("modloader").join(trimmed);
    if dir.exists() {
        return Err(format!("A pasta '{trimmed}' já existe no ModLoader."));
    }
    fs::create_dir_all(&dir).map_err(|e| format!("Falha ao criar pasta: {e}"))?;

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "modloader",
        "Criar Pasta no ModLoader",
        format!("Criada pasta modloader/{trimmed}"),
        None,
        true,
        vec![make_file_target(&dir)],
    );
    Ok(build_manager_state(&gta_root))
}

/// Rename a mod folder inside `modloader/` (also used to toggle the MixMods `". "` quick-disable prefix!)
/// and automatically update matching references in `modloader/modloader.ini`.
#[tauri::command(async)]
pub fn modloader_manager_rename_folder(
    old_name: String,
    new_name: String,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderManagerStateDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_dir = gta_root.join("modloader");
    let clean_new = new_name.trim_end();
    if clean_new.is_empty()
        || clean_new.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
    {
        return Err("Novo nome de pasta inválido.".into());
    }
    let src = ml_dir.join(&old_name);
    let dst = ml_dir.join(clean_new);
    if !src.is_dir() {
        return Err(format!("Pasta '{old_name}' não encontrada no ModLoader."));
    }
    if dst.exists() && !old_name.eq_ignore_ascii_case(clean_new) {
        return Err(format!("Já existe uma pasta chamada '{clean_new}'."));
    }
    fs::rename(&src, &dst).map_err(|e| format!("Falha ao renomear pasta: {e}"))?;

    // Update references inside modloader.ini if present
    let ini_path = ml_dir.join("modloader.ini");
    if ini_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&ini_path) {
            let mut ini = parse_modloader_ini(&raw);
            let mut changed = false;
            for prof in &mut ini.profiles {
                let matching_key = prof
                    .priorities
                    .keys()
                    .find(|k| k.eq_ignore_ascii_case(&old_name))
                    .cloned();
                if let Some(k) = matching_key {
                    if let Some(v) = prof.priorities.remove(&k) {
                        prof.priorities.insert(clean_new.to_string(), v);
                        changed = true;
                    }
                }
                for list in [
                    &mut prof.ignore_mods,
                    &mut prof.include_mods,
                    &mut prof.exclusive_mods,
                ] {
                    for item in list.iter_mut() {
                        if item.eq_ignore_ascii_case(&old_name) {
                            *item = clean_new.to_string();
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                let _ = fs::write(&ini_path, serialize_modloader_ini(&ini).as_bytes());
            }
        }
    }

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "modloader",
        "Renomear Pasta no ModLoader",
        format!("Renomeado modloader/{old_name} → modloader/{clean_new}"),
        None,
        true,
        vec![make_file_target(&dst)],
    );
    Ok(build_manager_state(&gta_root))
}

/// Delete a mod folder inside `modloader/` and clean its references from `modloader.ini`.
#[tauri::command(async)]
pub fn modloader_manager_delete_folder(
    name: String,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderManagerStateDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_dir = gta_root.join("modloader");
    if name.eq_ignore_ascii_case(".data") || name.eq_ignore_ascii_case(".profiles") || name.contains(['/', '\\']) {
        return Err("Pasta protegida ou inválida.".into());
    }
    let target = ml_dir.join(&name);
    if !target.is_dir() {
        return Err(format!("Pasta '{name}' não encontrada."));
    }
    fs::remove_dir_all(&target).map_err(|e| format!("Falha ao excluir pasta '{name}': {e}"))?;

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "modloader",
        "Excluir Pasta do ModLoader",
        format!("Removida pasta modloader/{name}"),
        None,
        true,
        vec![make_file_target(&ml_dir)],
    );
    Ok(build_manager_state(&gta_root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modloader_ini_roundtrip_and_conflict_resolution() {
        let sample = r#"
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Config]
IgnoreAllMods = false
ExcludeAllMods = false

[Profiles.Default.Priority]
PackCarrosHD = 80
PackMapa = 40

[Profiles.Default.IgnoreMods]
ModBugado

[Profiles.Default.IgnoreFiles]
*.bak

[Profiles.SAMP.Config]
IgnoreAllMods = false
ExcludeAllMods = true
UseIfModule = samp.dll

[Profiles.SAMP.IncludeMods]
PackCarrosHD

[Profiles.SAMP.ExclusiveMods]
SAMPOnlyHUD
"#;

        let parsed = parse_modloader_ini(sample);
        assert_eq!(parsed.active_profile, "Default");
        assert_eq!(parsed.priority_limit, 100);
        assert_eq!(parsed.profiles.len(), 2);

        let def = &parsed.profiles[0];
        assert_eq!(def.name, "Default");
        assert_eq!(def.priorities.get("PackCarrosHD"), Some(&80));
        assert_eq!(def.priorities.get("PackMapa"), Some(&40));
        assert_eq!(def.ignore_mods, vec!["ModBugado"]);
        assert_eq!(def.ignore_files, vec!["*.bak"]);

        let samp = &parsed.profiles[1];
        assert_eq!(samp.name, "SAMP");
        assert!(samp.exclude_all_mods);
        assert_eq!(samp.use_if_module, "samp.dll");
        assert_eq!(samp.include_mods, vec!["PackCarrosHD"]);
        assert_eq!(samp.exclusive_mods, vec!["SAMPOnlyHUD"]);

        // Re-serialize and re-parse
        let serialized = serialize_modloader_ini(&parsed);
        let reparsed = parse_modloader_ini(&serialized);
        assert_eq!(reparsed.profiles.len(), 2);
        assert_eq!(reparsed.profiles[0].priorities.get("PackCarrosHD"), Some(&80));

        // Conflict detection: PackCarrosHD (80) must beat PackMapa (40), and ModBugado (ignored) is excluded
        let mods = vec![
            ModFolderDto {
                name: "PackCarrosHD".into(),
                abs_path: "C:\\GTA\\modloader\\PackCarrosHD".into(),
                file_count: 1,
                total_bytes: 100,
                disabled_by_dot_prefix: false,
                has_non_ascii_warning: false,
                has_txd_folder_warning: false,
                files: vec![ModFileEntryDto {
                    rel_path: "infernus.txd".into(),
                    abs_path: "C:\\GTA\\modloader\\PackCarrosHD\\infernus.txd".into(),
                    file_name: "infernus.txd".into(),
                    ext: "txd".into(),
                    size_bytes: 100,
                    is_dir: false,
                }],
            },
            ModFolderDto {
                name: "PackMapa".into(),
                abs_path: "C:\\GTA\\modloader\\PackMapa".into(),
                file_count: 1,
                total_bytes: 100,
                disabled_by_dot_prefix: false,
                has_non_ascii_warning: false,
                has_txd_folder_warning: false,
                files: vec![ModFileEntryDto {
                    rel_path: "modelos/infernus.txd".into(),
                    abs_path: "C:\\GTA\\modloader\\PackMapa\\modelos\\infernus.txd".into(),
                    file_name: "infernus.txd".into(),
                    ext: "txd".into(),
                    size_bytes: 100,
                    is_dir: false,
                }],
            },
            ModFolderDto {
                name: "ModBugado".into(),
                abs_path: "C:\\GTA\\modloader\\ModBugado".into(),
                file_count: 1,
                total_bytes: 100,
                disabled_by_dot_prefix: false,
                has_non_ascii_warning: false,
                has_txd_folder_warning: false,
                files: vec![ModFileEntryDto {
                    rel_path: "infernus.txd".into(),
                    abs_path: "C:\\GTA\\modloader\\ModBugado\\infernus.txd".into(),
                    file_name: "infernus.txd".into(),
                    ext: "txd".into(),
                    size_bytes: 100,
                    is_dir: false,
                }],
            },
        ];

        let conflicts = detect_mod_conflicts(&mods, &parsed);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].providers.len(), 2);
        assert_eq!(conflicts[0].providers[0].mod_name, "PackCarrosHD");
        assert!(conflicts[0].providers[0].is_winner);
        assert_eq!(conflicts[0].providers[1].mod_name, "PackMapa");
        assert!(!conflicts[0].providers[1].is_winner);
    }
}
