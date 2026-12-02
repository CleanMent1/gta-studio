use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::State;

use super::backup_commands::{take_pending_for, BackupItem};
use super::catalog_commands::CatalogState;

static LOG_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static LOG_SEQ: AtomicU64 = AtomicU64::new(1);

const TEXT_LOG_FILENAME: &str = "gta-studio-changes.log";
const JSONL_LOG_FILENAME: &str = "gta-studio-history.jsonl";
/// Folder (in the GTA root) where the MCP server (`gta_engine::history`) keeps its log.
const MCP_LOG_DIR: &str = "gta-studio-logs";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeLogTarget {
    /// Human-friendly label shown in the UI button/chip (e.g. "LAe.ipl", "gta3.img -> infernus.txd").
    pub label: String,
    /// Absolute filesystem path to the modified file (or IMG archive if `img_entry` is set).
    pub file_path: String,
    /// Optional entry name when the modification was written inside an `.img` archive.
    pub img_entry: Option<String>,
    /// File kind for smart in-app navigation:
    /// `"txd" | "img" | "ipl" | "ide" | "ifp" | "dff" | "col" | "txt" | "asi" | "dir" | "other"`
    pub kind: String,
    /// Populated dynamically on `history_list` so the UI knows whether the file still exists on disk.
    #[serde(default = "default_true")]
    pub exists: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeLogEntry {
    pub id: String,
    pub timestamp_ms: u64,
    pub timestamp_iso: String,
    /// `"txd" | "img" | "map_ipl" | "map_ide" | "ifp" | "dff" | "modloader" | "artcraft" | "batch" | "other"`
    pub category: String,
    /// Short action badge, e.g. `"Salvar TXD"`, `"Salvar no ModLoader"`, `"Substituir no IMG"`.
    pub action: String,
    /// Concise summary of the change.
    pub summary: String,
    /// Optional technical details (e.g. texture count, flags/draw distance, rename from->to, backup).
    pub details: Option<String>,
    /// Whether this change wrote into `modloader/gta-studio/` instead of directly mutating game files.
    pub via_modloader: bool,
    /// Clickable target files affected by this change.
    pub targets: Vec<ChangeLogTarget>,
    /// State of each directly modified file/entry right before this change (enables "Reverter").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backups: Vec<BackupItem>,
    /// ModLoader changes: copy of each written file right after this change. Reverting the change
    /// puts back the copy left by the previous change of that file (or removes a file it created).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<BackupItem>,
    /// When this entry is itself a revert: the id of the change it undid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverts_id: Option<String>,
    /// Who made the change: `None`/"gui" for the app, "mcp" for the MCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Filled by `history_list`: id of the later entry that reverted this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverted_by: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistorySnapshotDto {
    pub entries: Vec<ChangeLogEntry>,
    pub log_file_path: String,
    pub jsonl_file_path: String,
    pub gta_root: Option<String>,
    pub total_count: usize,
}

/// Convert UNIX timestamp seconds into UTC `(year, month, day, hour, minute, second)`.
fn unix_secs_to_utc(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = (rem / 3_600) as u32;
    let min = ((rem % 3_600) / 60) as u32;
    let sec = (rem % 60) as u32;

    // Howard Hinnant civil_from_days algorithm (exact for Gregorian calendar)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d, hour, min, sec)
}

fn now_timestamp() -> (u64, String, String) {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let ms = dur.as_millis() as u64;
    let (y, m, d, hh, mm, ss) = unix_secs_to_utc(dur.as_secs());
    let iso = format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z");
    let human = format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02} UTC");
    (ms, iso, human)
}

pub fn infer_target_kind(path: &str, img_entry: Option<&str>) -> String {
    let probe = img_entry.unwrap_or(path);
    let low = probe.to_ascii_lowercase();
    if low.ends_with(".txd") {
        "txd".into()
    } else if low.ends_with(".img") || low.ends_with(".dir") {
        "img".into()
    } else if low.ends_with(".ipl") {
        "ipl".into()
    } else if low.ends_with(".ide") {
        "ide".into()
    } else if low.ends_with(".ifp") {
        "ifp".into()
    } else if low.ends_with(".dff") {
        "dff".into()
    } else if low.ends_with(".col") {
        "col".into()
    } else if low.ends_with(".asi") {
        "asi".into()
    } else if low.ends_with(".wav") || low.ends_with(".ogg") || low.ends_with(".mp3") {
        "audio".into()
    } else if low.ends_with(".txt")
        || low.ends_with(".dat")
        || low.ends_with(".cfg")
        || low.ends_with(".log")
    {
        "txt".into()
    } else if Path::new(path).is_dir() {
        "dir".into()
    } else {
        "other".into()
    }
}

pub fn make_file_target(path: &Path) -> ChangeLogTarget {
    let file_path = path.display().to_string();
    let label = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_path.clone());
    let kind = infer_target_kind(&file_path, None);
    ChangeLogTarget {
        label,
        file_path,
        img_entry: None,
        kind,
        exists: true,
    }
}

pub fn make_img_entry_target(img_path: &Path, entry_name: &str) -> ChangeLogTarget {
    let img_path_str = img_path.display().to_string();
    let img_name = img_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| img_path_str.clone());
    let kind = infer_target_kind(&img_path_str, Some(entry_name));
    ChangeLogTarget {
        label: format!("{img_name} → {entry_name}"),
        file_path: img_path_str,
        img_entry: Some(entry_name.to_string()),
        kind,
        exists: true,
    }
}

/// Resolve `(text_log_path, jsonl_path)`:
/// - Inside `<GTA_ROOT>` when a GTA installation folder is active.
/// - Inside `%LOCALAPPDATA%\GTA Studio` (or temp fallback) when no GTA folder is selected.
pub fn resolve_log_paths(gta_root: Option<&str>) -> (PathBuf, PathBuf) {
    let base_dir = if let Some(root) = gta_root {
        let p = PathBuf::from(root);
        if p.is_dir() {
            p
        } else {
            fallback_log_dir()
        }
    } else {
        fallback_log_dir()
    };
    (
        base_dir.join(TEXT_LOG_FILENAME),
        base_dir.join(JSONL_LOG_FILENAME),
    )
}

fn fallback_log_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local).join("GTA Studio");
        if fs::create_dir_all(&p).is_ok() {
            return p;
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".gta-studio");
        if fs::create_dir_all(&p).is_ok() {
            return p;
        }
    }
    let p = std::env::temp_dir().join("gta-studio-logs");
    let _ = fs::create_dir_all(&p);
    p
}

pub fn current_gta_root(cat_state: &State<'_, CatalogState>) -> Option<String> {
    cat_state
        .inner
        .lock()
        .ok()
        .and_then(|c| c.root_dir.clone())
}

/// Append a change record to both `gta-studio-history.jsonl` and human-readable `gta-studio-changes.log`.
pub fn record_change(
    gta_root: Option<&str>,
    category: &str,
    action: &str,
    summary: impl Into<String>,
    details: Option<String>,
    via_modloader: bool,
    targets: Vec<ChangeLogTarget>,
) {
    record_change_ext(gta_root, category, action, summary, details, via_modloader, targets, None);
}

/// `record_change` that can mark the entry as the revert of an earlier change. Backups taken on
/// this thread for the target files (see `backup_commands`) are attached to the entry.
#[allow(clippy::too_many_arguments)]
pub fn record_change_ext(
    gta_root: Option<&str>,
    category: &str,
    action: &str,
    summary: impl Into<String>,
    details: Option<String>,
    via_modloader: bool,
    targets: Vec<ChangeLogTarget>,
    reverts_id: Option<String>,
) {
    record_change_full(gta_root, category, action, summary, details, via_modloader, targets, reverts_id, Vec::new());
}

/// Whether `path` lies inside `<root>/modloader/`.
pub fn is_in_modloader(root: &Path, path: &Path) -> bool {
    let r = root.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase() + "\\modloader\\";
    path.to_string_lossy().replace('/', "\\").to_ascii_lowercase().starts_with(&r)
}

/// `record_change_ext` with snapshots taken by the caller (`extra_backups`, e.g. a manual backup).
#[allow(clippy::too_many_arguments)]
pub fn record_change_full(
    gta_root: Option<&str>,
    category: &str,
    action: &str,
    summary: impl Into<String>,
    details: Option<String>,
    via_modloader: bool,
    targets: Vec<ChangeLogTarget>,
    reverts_id: Option<String>,
    extra_backups: Vec<BackupItem>,
) {
    let summary = summary.into();
    let (timestamp_ms, timestamp_iso, human_ts) = now_timestamp();
    let seq = LOG_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut backups = take_pending_for(&targets);
    backups.extend(extra_backups);
    let mut after = Vec::new();
    if let Some(root) = gta_root.map(Path::new) {
        for t in &targets {
            let p = Path::new(&t.file_path);
            if t.img_entry.is_none() && !p.is_dir() && is_in_modloader(root, p) {
                if let Ok(item) = gta_formats::backup_store::snapshot_file(root, p) {
                    after.push(item);
                }
            }
        }
    }
    let entry = ChangeLogEntry {
        id: format!("{timestamp_ms}-{seq}"),
        timestamp_ms,
        timestamp_iso,
        category: category.to_string(),
        action: action.to_string(),
        summary: summary.clone(),
        details: details.clone(),
        via_modloader,
        targets: targets.clone(),
        backups,
        after,
        reverts_id,
        source: None,
        reverted_by: None,
    };

    let (text_path, jsonl_path) = resolve_log_paths(gta_root);
    let lock = LOG_WRITE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = match lock.lock() {
        Ok(g) => g,
        Err(_) => return,
    };

    if let Some(parent) = text_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    // 1. Append structured JSONL line
    if let Ok(json_line) = serde_json::to_string(&entry) {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&jsonl_path) {
            let _ = writeln!(f, "{json_line}");
        }
    }

    // 2. Append human-readable text log line
    let mode_tag = if via_modloader { "MODLOADER" } else { "DIRETO" };
    let cat_tag = category.to_ascii_uppercase();
    let target_list: Vec<String> = targets
        .iter()
        .map(|t| match &t.img_entry {
            Some(e) => format!("{} ({e})", t.file_path),
            None => t.file_path.clone(),
        })
        .collect();
    let details_part = details
        .as_deref()
        .filter(|d| !d.trim().is_empty())
        .map(|d| format!(" | Detalhes: {d}"))
        .unwrap_or_default();
    let files_part = if target_list.is_empty() {
        String::new()
    } else {
        format!(" | Arquivos: {}", target_list.join("; "))
    };
    let text_line = format!(
        "[{human_ts}] [{mode_tag}] [{cat_tag}] {action}: {summary}{details_part}{files_part}"
    );
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&text_path) {
        let _ = writeln!(f, "{text_line}");
    }
}

/// Every recorded change of the given scope, oldest first.
/// Includes the changes made by the MCP server (`<GTA>/gta-studio-logs/`), so agents' edits show
/// up (and can be reverted) here too.
pub fn read_history_entries(gta_root: Option<&str>) -> Result<Vec<ChangeLogEntry>, String> {
    let (_, jsonl_path) = resolve_log_paths(gta_root);
    let mut files = vec![jsonl_path];
    if let Some(root) = gta_root.filter(|r| Path::new(r).is_dir()) {
        files.push(Path::new(root).join(MCP_LOG_DIR).join(JSONL_LOG_FILENAME));
    }
    let mut entries: Vec<ChangeLogEntry> = Vec::new();
    for path in files {
        if !path.is_file() {
            continue;
        }
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("Falha ao ler histórico {}: {e}", path.display()))?;
        for e in raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .filter_map(|l| serde_json::from_str::<ChangeLogEntry>(l).ok())
        {
            if !entries.iter().any(|x| x.id == e.id) {
                entries.push(e);
            }
        }
    }
    entries.sort_by_key(|e| e.timestamp_ms);
    Ok(entries)
}

/// Read all logged changes (newest first) for the active GTA installation (or global fallback).
#[tauri::command]
pub fn history_list(cat_state: State<'_, CatalogState>) -> Result<HistorySnapshotDto, String> {
    let gta_root = current_gta_root(&cat_state);
    let (text_path, jsonl_path) = resolve_log_paths(gta_root.as_deref());

    let mut entries = read_history_entries(gta_root.as_deref())?;
    for e in &mut entries {
        for t in &mut e.targets {
            t.exists = Path::new(&t.file_path).exists();
        }
    }
    let reverts: Vec<(String, String)> = entries
        .iter()
        .filter_map(|e| e.reverts_id.clone().map(|r| (r, e.id.clone())))
        .collect();
    for (reverted, by) in reverts {
        if let Some(e) = entries.iter_mut().find(|e| e.id == reverted) {
            e.reverted_by = Some(by);
        }
    }

    // Show newest changes first
    entries.reverse();
    let total_count = entries.len();

    Ok(HistorySnapshotDto {
        entries,
        log_file_path: text_path.display().to_string(),
        jsonl_file_path: jsonl_path.display().to_string(),
        gta_root,
        total_count,
    })
}

/// Clear the structured history and truncate the `.log` file for the active scope.
#[tauri::command]
pub fn history_clear(cat_state: State<'_, CatalogState>) -> Result<HistorySnapshotDto, String> {
    let gta_root = current_gta_root(&cat_state);
    let (text_path, jsonl_path) = resolve_log_paths(gta_root.as_deref());
    let lock = LOG_WRITE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().map_err(|e| e.to_string())?;

    if jsonl_path.is_file() {
        fs::write(&jsonl_path, "").map_err(|e| format!("Falha ao limpar histórico: {e}"))?;
    }
    if text_path.is_file() {
        fs::write(&text_path, "").map_err(|e| format!("Falha ao limpar arquivo .log: {e}"))?;
    }

    Ok(HistorySnapshotDto {
        entries: Vec::new(),
        log_file_path: text_path.display().to_string(),
        jsonl_file_path: jsonl_path.display().to_string(),
        gta_root,
        total_count: 0,
    })
}

/// Reveal a file or directory in Windows Explorer (`explorer.exe /select,"<path>"`).
#[tauri::command]
pub fn history_reveal_in_explorer(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    #[cfg(target_os = "windows")]
    {
        if p.is_dir() {
            Command::new("explorer.exe")
                .arg(&path)
                .spawn()
                .map_err(|e| format!("Falha ao abrir pasta no Explorer: {e}"))?;
        } else if p.exists() {
            Command::new("explorer.exe")
                .arg(format!("/select,{}", path))
                .spawn()
                .map_err(|e| format!("Falha ao revelar arquivo no Explorer: {e}"))?;
        } else if let Some(parent) = p.parent().filter(|par| par.exists()) {
            Command::new("explorer.exe")
                .arg(parent)
                .spawn()
                .map_err(|e| format!("Falha ao abrir pasta pai no Explorer: {e}"))?;
        } else {
            return Err(format!("Caminho não encontrado no disco: {path}"));
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let target = if p.exists() {
            p.parent().unwrap_or(p)
        } else {
            return Err(format!("Caminho não encontrado no disco: {path}"));
        };
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| format!("Falha ao abrir pasta: {e}"))?;
        Ok(())
    }
}

/// Open a file (e.g. `.log`, `.ipl`, `.ide`, `.txt`) with the OS default application.
#[tauri::command]
pub fn history_open_external(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("Arquivo não encontrado: {path}"));
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", &path])
            .spawn()
            .map_err(|e| format!("Falha ao abrir arquivo: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Falha ao abrir arquivo: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_change_writes_both_jsonl_and_readable_log() {
        let dir = std::env::temp_dir().join(format!(
            "gta_studio_history_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sample_file = dir.join("infernus.txd");
        fs::write(&sample_file, b"txd").unwrap();

        record_change(
            Some(dir.to_str().unwrap()),
            "txd",
            "Salvar TXD",
            "Salvo infernus.txd (4 texturas)",
            Some("RW 3.6.0.3".into()),
            true,
            vec![make_file_target(&sample_file)],
        );

        let (text_path, jsonl_path) = resolve_log_paths(Some(dir.to_str().unwrap()));
        let text = fs::read_to_string(&text_path).unwrap();
        let jsonl = fs::read_to_string(&jsonl_path).unwrap();

        assert!(text.contains("[MODLOADER] [TXD] Salvar TXD: Salvo infernus.txd (4 texturas)"));
        assert!(text.contains("infernus.txd"));

        let parsed: ChangeLogEntry = serde_json::from_str(jsonl.trim()).unwrap();
        assert_eq!(parsed.category, "txd");
        assert!(parsed.via_modloader);
        assert_eq!(parsed.targets.len(), 1);
        assert_eq!(parsed.targets[0].kind, "txd");
        assert_eq!(parsed.targets[0].label, "infernus.txd");

        let _ = fs::remove_dir_all(&dir);
    }
}
