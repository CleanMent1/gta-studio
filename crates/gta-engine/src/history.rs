use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use gta_formats::backup_store::{take_pending_for_paths, BackupItem};
use serde::{Deserialize, Serialize};

static LOG_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static LOG_SEQ: AtomicU64 = AtomicU64::new(1);

pub const TEXT_LOG_FILENAME: &str = "gta-studio-changes.log";
pub const JSONL_LOG_FILENAME: &str = "gta-studio-history.jsonl";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeLogTarget {
    pub label: String,
    pub file_path: String,
    pub img_entry: Option<String>,
    pub kind: String,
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
    pub category: String,
    pub action: String,
    pub summary: String,
    pub details: Option<String>,
    pub via_modloader: bool,
    #[serde(default)]
    pub source: Option<String>,
    pub targets: Vec<ChangeLogTarget>,
    /// State of each directly modified file/entry right before this change (enables reverting it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backups: Vec<BackupItem>,
    /// When this entry is itself a revert: the id of the change it undid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverts_id: Option<String>,
    /// Filled when listing: id of the later entry that reverted this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverted_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistorySnapshot {
    pub entries: Vec<ChangeLogEntry>,
    pub log_file_path: String,
    pub jsonl_file_path: String,
    pub gta_root: Option<String>,
    pub total_count: usize,
}

fn unix_secs_to_utc(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = (rem / 3_600) as u32;
    let min = ((rem % 3_600) / 60) as u32;
    let sec = (rem % 60) as u32;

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
    } else if low.ends_with(".gxt") {
        "gxt".into()
    } else if low.ends_with(".wav") || low.ends_with(".ogg") || low.ends_with(".mp3") {
        "audio".into()
    } else if low.ends_with(".dat") || low.ends_with(".cfg") || low.ends_with(".txt") {
        "txt".into()
    } else if Path::new(path).is_dir() {
        "dir".into()
    } else {
        "other".into()
    }
}

pub fn make_file_target(path: &Path, img_entry: Option<&str>) -> ChangeLogTarget {
    let file_path = path.display().to_string();
    let base_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&file_path);
    let label = match img_entry {
        Some(entry) => format!("{base_name} -> {entry}"),
        None => base_name.to_string(),
    };
    let kind = infer_target_kind(&file_path, img_entry);
    ChangeLogTarget {
        label,
        file_path,
        img_entry: img_entry.map(|s| s.to_string()),
        kind,
        exists: path.exists(),
    }
}

pub fn resolve_log_dir(gta_root: Option<&Path>) -> PathBuf {
    if let Some(root) = gta_root {
        let dir = root.join("gta-studio-logs");
        if fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    let fallback = std::env::temp_dir().join("gta-studio-logs");
    let _ = fs::create_dir_all(&fallback);
    fallback
}

#[allow(clippy::too_many_arguments)]
pub fn record_change(
    gta_root: Option<&Path>,
    category: &str,
    action: &str,
    summary: impl Into<String>,
    details: Option<String>,
    via_modloader: bool,
    source: Option<&str>,
    targets: Vec<ChangeLogTarget>,
) {
    record_change_ext(gta_root, category, action, summary, details, via_modloader, source, targets, None);
}

/// `record_change` that can mark the entry as the revert of an earlier change. Backups taken
/// (`gta_formats::backup_store`) for the target files are attached to the entry.
#[allow(clippy::too_many_arguments)]
pub fn record_change_ext(
    gta_root: Option<&Path>,
    category: &str,
    action: &str,
    summary: impl Into<String>,
    details: Option<String>,
    via_modloader: bool,
    source: Option<&str>,
    targets: Vec<ChangeLogTarget>,
    reverts_id: Option<String>,
) {
    let paths: Vec<&str> = targets.iter().map(|t| t.file_path.as_str()).collect();
    let backups = take_pending_for_paths(&paths);
    let (timestamp_ms, timestamp_iso, human_ts) = now_timestamp();
    let seq = LOG_SEQ.fetch_add(1, Ordering::Relaxed);
    let entry = ChangeLogEntry {
        id: format!("{timestamp_ms}-{seq}"),
        timestamp_ms,
        timestamp_iso,
        category: category.to_string(),
        action: action.to_string(),
        summary: summary.into(),
        details,
        via_modloader,
        source: source.map(|s| s.to_string()),
        targets,
        backups,
        reverts_id,
        reverted_by: None,
    };

    let dir = resolve_log_dir(gta_root);
    let jsonl_path = dir.join(JSONL_LOG_FILENAME);
    let text_path = dir.join(TEXT_LOG_FILENAME);

    let lock = LOG_WRITE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock();

    if let Ok(line) = serde_json::to_string(&entry) {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&jsonl_path) {
            let _ = writeln!(f, "{line}");
        }
    }

    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&text_path) {
        let mode = if entry.via_modloader { "ModLoader" } else { "Direto" };
        let src = entry.source.as_deref().unwrap_or("gui");
        let _ = writeln!(
            f,
            "[{human_ts}] [{src}] [{mode}] [{}] {} — {}",
            entry.category, entry.action, entry.summary
        );
        if let Some(det) = &entry.details {
            let _ = writeln!(f, "    Detalhes: {det}");
        }
        for t in &entry.targets {
            let _ = writeln!(f, "    Arquivo: {} ({})", t.file_path, t.label);
        }
    }
}

/// Every recorded change, oldest first: the MCP log (`<GTA>/gta-studio-logs/`) plus the app's
/// own log (`<GTA>/gta-studio-history.jsonl`), so both see and can revert each other's changes.
pub fn read_all_entries(gta_root: Option<&Path>) -> Vec<ChangeLogEntry> {
    let mut files = vec![resolve_log_dir(gta_root).join(JSONL_LOG_FILENAME)];
    if let Some(root) = gta_root {
        files.push(root.join(JSONL_LOG_FILENAME));
    }
    let mut entries: Vec<ChangeLogEntry> = Vec::new();
    for path in files {
        let Ok(content) = fs::read_to_string(&path) else { continue };
        for line in content.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Ok(entry) = serde_json::from_str::<ChangeLogEntry>(line) {
                if !entries.iter().any(|e| e.id == entry.id) {
                    entries.push(entry);
                }
            }
        }
    }
    entries.sort_by_key(|e| e.timestamp_ms);
    let reverts: Vec<(String, String)> = entries
        .iter()
        .filter_map(|e| e.reverts_id.clone().map(|r| (r, e.id.clone())))
        .collect();
    for (reverted, by) in reverts {
        if let Some(e) = entries.iter_mut().find(|e| e.id == reverted) {
            e.reverted_by = Some(by);
        }
    }
    entries
}

pub fn list_history(gta_root: Option<&Path>, limit: usize) -> HistorySnapshot {
    let dir = resolve_log_dir(gta_root);
    let jsonl_path = dir.join(JSONL_LOG_FILENAME);
    let text_path = dir.join(TEXT_LOG_FILENAME);

    let mut entries = read_all_entries(gta_root);
    for entry in &mut entries {
        for t in &mut entry.targets {
            t.exists = Path::new(&t.file_path).exists();
        }
    }
    let total_count = entries.len();
    entries.reverse();
    if limit > 0 && entries.len() > limit {
        entries.truncate(limit);
    }

    HistorySnapshot {
        entries,
        log_file_path: text_path.display().to_string(),
        jsonl_file_path: jsonl_path.display().to_string(),
        gta_root: gta_root.map(|p| p.display().to_string()),
        total_count,
    }
}
