//! Backup store shared by the GTA Studio app and its MCP server, for edits written directly into
//! the game folder (not via ModLoader).
//!
//! Layout under `<GTA>/gta-studio-backups/` (outside `modloader/`, so ModLoader never loads it):
//! - `originais/<rel path>`: the file as it was before GTA Studio first changed it (never overwritten).
//! - `originais/<rel img>.entries/<entry>`: the same for a single entry inside an `.img` archive.
//! - `versoes/<id>/...`: the state right before each change, used to revert that change.
//! - A `<name>.ausente` marker records that the file/entry did not exist at that point.
//!
//! Every direct write calls [`before_write_file`] / [`before_write_img_entry`] first; the
//! snapshots waiting for a change are attached to the history entry that names those files
//! ([`take_pending_for_paths`]).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::img::ImgArchive;

/// Folder (in the GTA root) that holds every backup.
pub const BACKUP_DIR_NAME: &str = "gta-studio-backups";
const ORIGINALS: &str = "originais";
const VERSIONS: &str = "versoes";
const ABSENT_SUFFIX: &str = ".ausente";
const ENTRIES_SUFFIX: &str = ".entries";

static SNAP_SEQ: AtomicU64 = AtomicU64::new(1);

/// One file (or IMG entry) captured before a direct change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupItem {
    /// Absolute path of the modified file (the `.img` archive for an entry).
    pub file_path: String,
    /// Entry name inside the archive, when the change was inside an `.img`.
    #[serde(default)]
    pub img_entry: Option<String>,
    /// Copy of the previous content; `None` = it did not exist before the change.
    #[serde(default)]
    pub backup_path: Option<String>,
}

/// A file/entry that has a stored original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredOriginal {
    pub file_path: PathBuf,
    pub img_entry: Option<String>,
    /// The file/entry did not exist in the original game (GTA Studio created it).
    pub created: bool,
}

/// Snapshots taken for changes still being written, waiting for their history entry.
/// Global (not per thread) because some writes run on a blocking worker thread.
static PENDING: Mutex<Vec<(Instant, BackupItem)>> = Mutex::new(Vec::new());
const PENDING_TTL: Duration = Duration::from_secs(600);

fn pending() -> std::sync::MutexGuard<'static, Vec<(Instant, BackupItem)>> {
    PENDING.lock().unwrap_or_else(|p| p.into_inner())
}

static ACTIVE_ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);

/// GTA folder of the current workspace, used by writers that only know the destination path
/// (the MCP engine's `ensure_backup`).
pub fn set_active_root(root: Option<&Path>) {
    *ACTIVE_ROOT.lock().unwrap_or_else(|p| p.into_inner()) = root.map(Path::to_path_buf);
}

/// See [`set_active_root`].
pub fn active_root() -> Option<String> {
    ACTIVE_ROOT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|p| p.display().to_string())
}

/// `<GTA>/gta-studio-backups`.
pub fn store_root(root: &Path) -> PathBuf {
    root.join(BACKUP_DIR_NAME)
}

/// Path of `path` relative to the GTA folder, or `None` when it is outside it, inside
/// `modloader/` (already isolated) or inside the backup store itself.
pub fn rel_in_root(root: &Path, path: &Path) -> Option<PathBuf> {
    let r = root.to_string_lossy().replace('/', "\\");
    let r = r.trim_end_matches('\\');
    let p = path.to_string_lossy().replace('/', "\\");
    if p.len() <= r.len() + 1
        || !p.is_char_boundary(r.len())
        || !p[..r.len()].eq_ignore_ascii_case(r)
        || p.as_bytes()[r.len()] != b'\\'
    {
        return None;
    }
    let rel = &p[r.len() + 1..];
    let first = rel.split('\\').next().unwrap_or("");
    if first.eq_ignore_ascii_case("modloader") || first.eq_ignore_ascii_case(BACKUP_DIR_NAME) {
        return None;
    }
    Some(PathBuf::from(rel))
}

fn sanitize_entry(entry: &str) -> String {
    entry
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect::<String>()
        .to_ascii_lowercase()
}

fn entry_rel(img_rel: &Path, entry: &str) -> PathBuf {
    let mut dir = img_rel.as_os_str().to_owned();
    dir.push(ENTRIES_SUFFIX);
    PathBuf::from(dir).join(sanitize_entry(entry))
}

fn absent_marker(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(ABSENT_SUFFIX);
    PathBuf::from(s)
}

fn write_bytes(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar a pasta {}: {e}", parent.display()))?;
    }
    fs::write(dest, bytes).map_err(|e| format!("Falha ao gravar {}: {e}", dest.display()))
}

fn copy_file(src: &Path, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar a pasta de backup {}: {e}", parent.display()))?;
    }
    fs::copy(src, dest)
        .map(|_| ())
        .map_err(|e| format!("Falha ao copiar {} para o backup: {e}", src.display()))
}

fn new_snap_id() -> String {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    format!("{ms}-{}-{}", std::process::id(), SNAP_SEQ.fetch_add(1, Ordering::Relaxed))
}

fn same_item(i: &BackupItem, file_path: &str, img_entry: Option<&str>) -> bool {
    i.file_path.eq_ignore_ascii_case(file_path)
        && match (&i.img_entry, img_entry) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            (None, None) => true,
            _ => false,
        }
}

/// Folder for a new snapshot, or `None` when that file/entry already has a snapshot waiting for
/// its change (the state before the change is already captured).
fn pending_slot(root: &Path, file_path: &Path, img_entry: Option<&str>, rel: &Path) -> Option<PathBuf> {
    let mut p = pending();
    p.retain(|(t, _)| t.elapsed() < PENDING_TTL);
    let fp = file_path.display().to_string();
    if p.iter().any(|(_, i)| same_item(i, &fp, img_entry)) {
        return None;
    }
    Some(store_root(root).join(VERSIONS).join(new_snap_id()).join(rel))
}

fn push_pending(item: BackupItem) {
    pending().push((Instant::now(), item));
}

/// Back up a loose game file before it is overwritten, created or deleted.
/// No-op without a GTA root, outside it or inside `modloader/`.
pub fn before_write_file(root: Option<&str>, path: &Path) -> Result<(), String> {
    let Some(root) = root.map(PathBuf::from) else { return Ok(()) };
    let Some(rel) = rel_in_root(&root, path) else { return Ok(()) };
    let exists = path.is_file();

    // 1. Pristine original, once. An older `.bak` made by GTA Studio predates the first edit.
    let orig = store_root(&root).join(ORIGINALS).join(&rel);
    if !orig.exists() && !absent_marker(&orig).exists() {
        let legacy_bak = PathBuf::from(format!("{}.bak", path.display()));
        if legacy_bak.is_file() {
            copy_file(&legacy_bak, &orig)?;
        } else if exists {
            copy_file(path, &orig)?;
        } else {
            write_bytes(&absent_marker(&orig), b"")?;
        }
    }

    // 2. State right before this change (to revert it).
    if let Some(slot) = pending_slot(&root, path, None, &rel) {
        let backup_path = if exists {
            copy_file(path, &slot)?;
            Some(slot.display().to_string())
        } else {
            None
        };
        push_pending(BackupItem { file_path: path.display().to_string(), img_entry: None, backup_path });
    }
    Ok(())
}

/// Back up one entry of an `.img` archive before it is replaced, added, renamed or removed.
pub fn before_write_img_entry(root: Option<&str>, archive: &ImgArchive, entry: &str) -> Result<(), String> {
    let Some(root) = root.map(PathBuf::from) else { return Ok(()) };
    let Some(img_rel) = rel_in_root(&root, &archive.img_path) else { return Ok(()) };
    let rel = entry_rel(&img_rel, entry);
    let current = match archive.find_by_name(entry) {
        Some(i) => Some(
            archive
                .read_entry_bytes(i)
                .map_err(|e| format!("Falha ao ler {entry} para o backup: {e}"))?,
        ),
        None => None,
    };

    let orig = store_root(&root).join(ORIGINALS).join(&rel);
    if !orig.exists() && !absent_marker(&orig).exists() {
        match &current {
            Some(bytes) => write_bytes(&orig, bytes)?,
            None => write_bytes(&absent_marker(&orig), b"")?,
        }
    }

    if let Some(slot) = pending_slot(&root, &archive.img_path, Some(entry), &rel) {
        let backup_path = match &current {
            Some(bytes) => {
                write_bytes(&slot, bytes)?;
                Some(slot.display().to_string())
            }
            None => None,
        };
        push_pending(BackupItem {
            file_path: archive.img_path.display().to_string(),
            img_entry: Some(entry.to_string()),
            backup_path,
        });
    }
    Ok(())
}

/// Copy of `bytes` (`None` = absent) as a snapshot of `file_path`/`img_entry` in a new version
/// folder. Unlike [`before_write_file`] it also accepts files inside `modloader/`.
pub fn snapshot_bytes(
    root: &Path,
    file_path: &Path,
    img_entry: Option<&str>,
    bytes: Option<&[u8]>,
) -> Result<BackupItem, String> {
    let rel = file_path
        .strip_prefix(root)
        .map(Path::to_path_buf)
        .unwrap_or_else(|_| PathBuf::from(file_path.file_name().unwrap_or_default()));
    let rel = match img_entry {
        Some(e) => entry_rel(&rel, e),
        None => rel,
    };
    let backup_path = match bytes {
        Some(b) => {
            let slot = store_root(root).join(VERSIONS).join(new_snap_id()).join(rel);
            write_bytes(&slot, b)?;
            Some(slot.display().to_string())
        }
        None => None,
    };
    Ok(BackupItem {
        file_path: file_path.display().to_string(),
        img_entry: img_entry.map(str::to_string),
        backup_path,
    })
}

/// [`snapshot_bytes`] of a loose file's current content.
pub fn snapshot_file(root: &Path, file_path: &Path) -> Result<BackupItem, String> {
    let cur = if file_path.is_file() {
        Some(fs::read(file_path).map_err(|e| format!("Falha ao ler {}: {e}", file_path.display()))?)
    } else {
        None
    };
    snapshot_bytes(root, file_path, None, cur.as_deref())
}

/// Every file under `dir` (recursive).
pub fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(dir, &mut out);
    out
}

/// Hand the waiting snapshots of these files (absolute paths; for IMG entries the archive path)
/// to the history entry being recorded.
pub fn take_pending_for_paths(paths: &[&str]) -> Vec<BackupItem> {
    let mut p = pending();
    let (taken, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut *p)
        .into_iter()
        .partition(|(_, i)| paths.iter().any(|t| t.eq_ignore_ascii_case(&i.file_path)));
    *p = rest;
    taken.into_iter().map(|(_, i)| i).collect()
}

/// Drop the waiting snapshots of a file whose write failed.
pub fn discard_pending_for(file_path: &Path) {
    let fp = file_path.display().to_string();
    pending().retain(|(_, i)| !i.file_path.eq_ignore_ascii_case(&fp));
}

/// Original (pre-GTA Studio) content: `Some(Some(bytes))`, `Some(None)` = did not exist,
/// `None` = never modified by GTA Studio (no original stored).
pub fn stored_original(
    root: &Path,
    file_path: &Path,
    img_entry: Option<&str>,
) -> Result<Option<Option<Vec<u8>>>, String> {
    let Some(rel) = rel_in_root(root, file_path) else { return Ok(None) };
    let rel = match img_entry {
        Some(e) => entry_rel(&rel, e),
        None => rel,
    };
    let orig = store_root(root).join(ORIGINALS).join(rel);
    if orig.is_file() {
        return fs::read(&orig)
            .map(|b| Some(Some(b)))
            .map_err(|e| format!("Falha ao ler o original {}: {e}", orig.display()));
    }
    if absent_marker(&orig).exists() {
        return Ok(Some(None));
    }
    Ok(None)
}

/// Content of a previous version recorded in a history entry (`None` = it did not exist).
pub fn read_backup(item: &BackupItem) -> Result<Option<Vec<u8>>, String> {
    match &item.backup_path {
        Some(b) => fs::read(b).map(Some).map_err(|e| format!("Backup ausente ({b}): {e}")),
        None => Ok(None),
    }
}

/// Put `content` into a loose file (or delete it when `None`), backing up the current state first.
pub fn write_file_content(root: Option<&str>, file_path: &Path, content: Option<&[u8]>) -> Result<(), String> {
    before_write_file(root, file_path)?;
    match content {
        Some(bytes) => write_bytes(file_path, bytes),
        None => {
            if file_path.is_file() {
                fs::remove_file(file_path)
                    .map_err(|e| format!("Falha ao remover {}: {e}", file_path.display()))?;
            }
            Ok(())
        }
    }
}

/// Put `content` into an IMG entry (or remove it when `None`), backing up the current state first.
pub fn write_entry_content(
    root: Option<&str>,
    archive: &mut ImgArchive,
    entry: &str,
    content: Option<&[u8]>,
) -> Result<(), String> {
    before_write_img_entry(root, archive, entry)?;
    match (content, archive.find_by_name(entry)) {
        (Some(bytes), Some(i)) => archive.replace_entry(i, bytes).map_err(|e| e.to_string()),
        (Some(bytes), None) => archive.add_entry(entry, bytes).map(|_| ()).map_err(|e| e.to_string()),
        (None, Some(i)) => archive.remove_entry(i).map_err(|e| e.to_string()),
        (None, None) => Ok(()),
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Every file/entry that has a stored original (i.e. GTA Studio changed it directly at least once).
pub fn list_stored_originals(root: &Path) -> Vec<StoredOriginal> {
    let base = store_root(root).join(ORIGINALS);
    let mut files = Vec::new();
    walk(&base, &mut files);
    let mut out = Vec::new();
    for f in files {
        let Ok(rel) = f.strip_prefix(&base) else { continue };
        let rel_s = rel.to_string_lossy().to_string();
        let (rel_s, created) = match rel_s.strip_suffix(ABSENT_SUFFIX) {
            Some(r) => (r.to_string(), true),
            None => (rel_s, false),
        };
        let parts: Vec<&str> = rel_s.split(['\\', '/']).collect();
        if let Some(pos) = parts.iter().position(|c| c.to_ascii_lowercase().ends_with(ENTRIES_SUFFIX)) {
            let mut img_rel: Vec<String> = parts[..pos].iter().map(|s| s.to_string()).collect();
            img_rel.push(parts[pos][..parts[pos].len() - ENTRIES_SUFFIX.len()].to_string());
            out.push(StoredOriginal {
                file_path: root.join(img_rel.join("\\")),
                img_entry: Some(parts[pos + 1..].join("\\")),
                created,
            });
        } else {
            out.push(StoredOriginal { file_path: root.join(&rel_s), img_entry: None, created });
        }
    }
    out
}

/// Short label: `file.ext` or `archive.img → entry`.
pub fn item_label(file_path: &str, img_entry: Option<&str>) -> String {
    let name = Path::new(file_path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    match img_entry {
        Some(e) => format!("{name} → {e}"),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rel_in_root_skips_outside_modloader_and_store() {
        let root = Path::new(r"C:\Games\GTA SA");
        assert_eq!(rel_in_root(root, Path::new(r"C:\Games\GTA SA\models\gta3.img")), Some(PathBuf::from(r"models\gta3.img")));
        assert_eq!(rel_in_root(root, Path::new(r"c:\games\gta sa\data\handling.cfg")), Some(PathBuf::from(r"data\handling.cfg")));
        assert_eq!(rel_in_root(root, Path::new(r"C:\Games\GTA SA\modloader\x\a.txd")), None);
        assert_eq!(rel_in_root(root, Path::new(r"C:\Games\GTA SA\gta-studio-backups\originais\a")), None);
        assert_eq!(rel_in_root(root, Path::new(r"C:\Games\GTA SAX\a.txd")), None);
        assert_eq!(rel_in_root(root, Path::new(r"D:\outro\a.txd")), None);
    }

    #[test]
    fn file_backup_keeps_first_original_and_restores_versions() {
        let dir = std::env::temp_dir().join(format!("gta_backup_store_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("data")).unwrap();
        let root = dir.display().to_string();
        let file = dir.join("data").join("handling.cfg");
        let fs_ = file.display().to_string();
        fs::write(&file, b"v1").unwrap();

        before_write_file(Some(&root), &file).unwrap();
        fs::write(&file, b"v2").unwrap();
        let items = take_pending_for_paths(&[&fs_]);
        assert_eq!(items.len(), 1);
        assert_eq!(read_backup(&items[0]).unwrap(), Some(b"v1".to_vec()));

        write_file_content(Some(&root), &file, Some(b"v3")).unwrap();
        let items2 = take_pending_for_paths(&[&fs_]);
        assert_eq!(read_backup(&items2[0]).unwrap(), Some(b"v2".to_vec()));
        assert_eq!(stored_original(&dir, &file, None).unwrap(), Some(Some(b"v1".to_vec())));

        // Revert the last change.
        write_file_content(Some(&root), &file, read_backup(&items2[0]).unwrap().as_deref()).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"v2");
        take_pending_for_paths(&[&fs_]);

        // A new file is recorded as absent in the original game.
        let created = dir.join("data").join("novo.dat");
        before_write_file(Some(&root), &created).unwrap();
        let items3 = take_pending_for_paths(&[&created.display().to_string()]);
        assert!(items3[0].backup_path.is_none());
        assert_eq!(stored_original(&dir, &created, None).unwrap(), Some(None));

        let listed = list_stored_originals(&dir);
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().any(|o| o.created && o.file_path.ends_with("novo.dat")));

        // Snapshots of other files are not handed to an unrelated change.
        before_write_file(Some(&root), &file).unwrap();
        assert!(take_pending_for_paths(&[]).is_empty());
        discard_pending_for(&file);
        let _ = fs::remove_dir_all(&dir);
    }
}
