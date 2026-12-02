//! App commands over the shared backup store (`gta_formats::backup_store`): revert a change of
//! the history, restore the game's original of a file/entry and list what GTA Studio changed.
//! The MCP server uses the same store through `gta_engine::backup_service`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gta_formats::backup_store::{
    self, discard_pending_for, item_label, list_stored_originals, read_backup, store_root, stored_original,
    write_entry_content, write_file_content,
};
use gta_formats::ImgArchive;
use serde::Serialize;
use tauri::State;

pub use gta_formats::backup_store::{before_write_file, before_write_img_entry, BackupItem};

use super::catalog_commands::CatalogState;
use super::history_commands::{
    current_gta_root, infer_target_kind, make_file_target, make_img_entry_target, read_history_entries,
    record_change_ext, ChangeLogTarget,
};
use super::img_commands::ImgState;

/// Hand the waiting snapshots of the target files to the change being recorded.
pub fn take_pending_for(targets: &[ChangeLogTarget]) -> Vec<BackupItem> {
    let paths: Vec<&str> = targets.iter().map(|t| t.file_path.as_str()).collect();
    backup_store::take_pending_for_paths(&paths)
}

/// Run `f` on the archive at `img_path`, reusing the one open in the IMG Explorer so its
/// in-memory directory stays in sync with the file.
fn with_archive<R>(
    img_state: &State<'_, ImgState>,
    img_path: &Path,
    f: impl FnOnce(&mut ImgArchive) -> Result<R, String>,
) -> Result<R, String> {
    let mut guard = img_state.inner.lock().map_err(|e| e.to_string())?;
    if let Some(a) = guard.as_mut() {
        if a.img_path.display().to_string().eq_ignore_ascii_case(&img_path.display().to_string()) {
            return f(a);
        }
    }
    drop(guard);
    let mut archive =
        ImgArchive::open(img_path).map_err(|e| format!("Falha ao abrir {}: {e}", img_path.display()))?;
    f(&mut archive)
}

/// Put `content` (or remove when `None`) into a file or IMG entry, backing up the current state first.
fn write_content(
    root: Option<&str>,
    img_state: &State<'_, ImgState>,
    file_path: &Path,
    img_entry: Option<&str>,
    content: Option<Vec<u8>>,
) -> Result<(), String> {
    match img_entry {
        None => write_file_content(root, file_path, content.as_deref()),
        Some(entry) => with_archive(img_state, file_path, |archive| {
            write_entry_content(root, archive, entry, content.as_deref())
        }),
    }
}

/// Byte-equal files (size first, then streamed in chunks).
fn files_equal(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    if ma.len() != mb.len() {
        return false;
    }
    let (Ok(mut fa), Ok(mut fb)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let mut ba = vec![0u8; 1 << 20];
    let mut bb = vec![0u8; 1 << 20];
    loop {
        let na = match fa.read(&mut ba) {
            Ok(n) => n,
            Err(_) => return false,
        };
        if na == 0 {
            return true;
        }
        if fb.read_exact(&mut bb[..na]).is_err() || ba[..na] != bb[..na] {
            return false;
        }
    }
}

/// Whether a file/entry already has the content of `src` (`None` = must be absent).
fn already_matches(
    img_state: &State<'_, ImgState>,
    file_path: &Path,
    img_entry: Option<&str>,
    src: Option<&BackupItem>,
) -> Result<bool, String> {
    let target = src.and_then(|s| s.backup_path.as_deref());
    match img_entry {
        None => Ok(match target {
            None => !file_path.exists(),
            Some(b) => files_equal(Path::new(b), file_path),
        }),
        Some(_) => {
            let cur = current_content(img_state, file_path, img_entry)?;
            let want = match src {
                Some(s) => read_backup(s)?,
                None => None,
            };
            Ok(cur == want)
        }
    }
}

/// Latest copy of a file/entry already kept by an earlier history entry, when it still equals
/// `current` (loose file path) / `current_bytes` (IMG entry): a new backup can reuse it.
fn reusable_copy(
    entries: &[super::history_commands::ChangeLogEntry],
    file_path: &Path,
    img_entry: Option<&str>,
    current_bytes: Option<&[u8]>,
) -> Option<BackupItem> {
    let fp = file_path.display().to_string();
    let same = |b: &&BackupItem| {
        b.file_path.eq_ignore_ascii_case(&fp)
            && b.img_entry.as_deref().map(str::to_ascii_lowercase) == img_entry.map(str::to_ascii_lowercase)
    };
    let prev = entries.iter().rev().find_map(|e| e.after.iter().chain(e.backups.iter()).find(same))?;
    let path = prev.backup_path.as_deref()?;
    let equal = match img_entry {
        None => files_equal(Path::new(path), file_path),
        Some(_) => current_bytes.is_some_and(|c| std::fs::read(path).is_ok_and(|b| b == c)),
    };
    equal.then(|| prev.clone())
}

fn target_for(file_path: &Path, img_entry: Option<&str>) -> ChangeLogTarget {
    match img_entry {
        Some(e) => make_img_entry_target(file_path, e),
        None => make_file_target(file_path),
    }
}

fn category_for(file_path: &str, img_entry: Option<&str>) -> String {
    match infer_target_kind(file_path, img_entry).as_str() {
        "txd" => "txd".into(),
        "img" => "img".into(),
        "ipl" => "map_ipl".into(),
        "ide" => "map_ide".into(),
        "ifp" => "ifp".into(),
        "dff" | "col" => "dff".into(),
        "audio" => "audio".into(),
        "txt" => "data".into(),
        _ => "other".into(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RevertResultDto {
    pub message: String,
    pub restored: usize,
}

/// Undo one direct change of the history: every file/entry it touched goes back to the content
/// it had right before that change. The revert itself is recorded (and can be reverted too).
#[tauri::command(async)]
pub fn history_revert(
    id: String,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<RevertResultDto, String> {
    let root = current_gta_root(&cat_state);
    let entries = read_history_entries(root.as_deref())?;
    let entry = entries
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("Alteração {id} não encontrada no histórico."))?;
    if entry.backups.is_empty() && entry.after.is_empty() {
        return Err("Esta alteração não tem cópia do estado anterior (foi feita antes do sistema de backup).".into());
    }
    let is_backup = entry.action == MANUAL_BACKUP_ACTION;
    // What each file/entry goes back to: a stored copy, or `None` = it must not exist.
    let mut plan: Vec<(PathBuf, Option<String>, Option<BackupItem>)> = Vec::new();
    for item in &entry.backups {
        plan.push((PathBuf::from(&item.file_path), item.img_entry.clone(), Some(item.clone())));
    }
    // Restoring a backup brings modloader/gta-studio back exactly: files added later go away.
    if is_backup {
        if let Some(r) = root.as_deref() {
            for f in backup_store::files_under(&Path::new(r).join("modloader").join("gta-studio")) {
                let fs_ = f.display().to_string();
                if !entry.backups.iter().any(|b| b.img_entry.is_none() && b.file_path.eq_ignore_ascii_case(&fs_)) {
                    plan.push((f, None, None));
                }
            }
        }
    }
    for item in &entry.after {
        let same = |b: &BackupItem| b.img_entry.is_none() && b.file_path.eq_ignore_ascii_case(&item.file_path);
        // Already covered by this entry's own "before" copy.
        if entry.backups.iter().any(same) {
            continue;
        }
        // Latest earlier copy of this file: what a change left behind, or a manual backup.
        let prev = entries
            .iter()
            .filter(|e| e.timestamp_ms < entry.timestamp_ms)
            .rev()
            .find_map(|e| e.after.iter().find(|a| same(a)).or_else(|| e.backups.iter().find(|b| same(b))));
        let content = match prev {
            Some(p) => Some(p.clone()),
            None => {
                // Remove the file only when it was demonstrably created by this change.
                let created_ms = std::fs::metadata(&item.file_path)
                    .and_then(|m| m.created())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64);
                match created_ms {
                    Some(c) if c + 5_000 >= entry.timestamp_ms => None,
                    _ => {
                        return Err(format!(
                            "Não há cópia de como {} estava antes desta alteração (ele já existia antes do sistema de backup). Use \"Fazer backup agora\" para guardar o estado atual daqui em diante.",
                            item_label(&item.file_path, None)
                        ));
                    }
                }
            }
        };
        plan.push((PathBuf::from(&item.file_path), None, content));
    }

    // Skip what already has the target content (no rewrite, no extra copy).
    let mut kept = Vec::new();
    for (fp, img_entry, src) in plan {
        if !already_matches(&img_state, &fp, img_entry.as_deref(), src.as_ref())? {
            kept.push((fp, img_entry, src));
        }
    }
    let plan = kept;
    if plan.is_empty() {
        return Ok(RevertResultDto {
            message: "Nada a fazer: os arquivos já estão nesse estado.".into(),
            restored: 0,
        });
    }

    // ModLoader files are outside the automatic backup: keep their current state so this revert
    // can be undone exactly.
    let mut before_ml = Vec::new();
    if let Some(r) = root.as_deref().map(Path::new) {
        for (fp, img_entry, _) in &plan {
            if img_entry.is_none() && super::history_commands::is_in_modloader(r, fp) {
                before_ml.push(backup_store::snapshot_file(r, fp)?);
            }
        }
    }
    let mut targets = Vec::new();
    let mut labels = Vec::new();
    let result = (|| -> Result<(), String> {
        for (fp, img_entry, src) in &plan {
            let content = match src {
                Some(item) => read_backup(item)?,
                None => None,
            };
            write_content(root.as_deref(), &img_state, fp, img_entry.as_deref(), content)?;
            targets.push(target_for(fp, img_entry.as_deref()));
            labels.push(item_label(&fp.display().to_string(), img_entry.as_deref()));
        }
        Ok(())
    })();
    if let Err(e) = result {
        for (fp, _, _) in &plan {
            discard_pending_for(fp);
        }
        return Err(e);
    }
    let summary = if is_backup {
        format!("Backup de {} restaurado ({} arquivo(s))", entry.timestamp_iso, labels.len())
    } else {
        format!("Revertido: {} ({})", entry.action, labels.join(", "))
    };
    super::history_commands::record_change_full(
        root.as_deref(),
        &entry.category,
        if is_backup { "Restaurar backup" } else { "Reverter alteração" },
        summary.clone(),
        Some(format!("Desfaz \"{}\" de {}", entry.summary, entry.timestamp_iso)),
        entry.via_modloader,
        targets,
        // Restoring a backup keeps it restorable again; a normal revert marks the change as undone.
        (!is_backup).then(|| entry.id.clone()),
        before_ml,
    );
    Ok(RevertResultDto { message: summary, restored: labels.len() })
}

/// History action of a manual backup; reverting such an entry restores the backup.
pub const MANUAL_BACKUP_ACTION: &str = "Backup manual";

/// Save the current state of everything GTA Studio changed: each game file/IMG entry it ever
/// modified directly and every file in `modloader/gta-studio/`. Recorded as a history entry
/// whose "Restaurar" puts all of them back as they are now.
#[tauri::command(async)]
pub fn history_manual_backup(
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<String, String> {
    let root = current_gta_root(&cat_state).ok_or("Abra a pasta do GTA antes de fazer backup.")?;
    let root_p = PathBuf::from(&root);
    // Unchanged files reuse the copy an earlier entry already keeps instead of copying again.
    let history = read_history_entries(Some(&root))?;
    let mut items = Vec::new();
    let mut targets = Vec::new();
    for o in list_stored_originals(&root_p) {
        let entry = o.img_entry.as_deref();
        let cur = current_content(&img_state, &o.file_path, entry)?;
        let item = match cur.as_deref().and_then(|c| reusable_copy(&history, &o.file_path, entry, Some(c))) {
            Some(prev) => prev,
            None => backup_store::snapshot_bytes(&root_p, &o.file_path, entry, cur.as_deref())?,
        };
        items.push(item);
        targets.push(target_for(&o.file_path, entry));
    }
    let ml = root_p.join("modloader").join("gta-studio");
    let mut ml_count = 0usize;
    for f in backup_store::files_under(&ml) {
        let item = match reusable_copy(&history, &f, None, None) {
            Some(prev) => prev,
            None => backup_store::snapshot_file(&root_p, &f)?,
        };
        items.push(item);
        ml_count += 1;
    }
    if items.is_empty() {
        return Err("Nada para guardar: o GTA Studio ainda não alterou nenhum arquivo do jogo nem do ModLoader.".into());
    }
    let game_count = targets.len();
    if ml_count > 0 {
        targets.push(make_file_target(&ml));
    }
    let summary = format!(
        "Backup de {} arquivo(s) do jogo alterados e {} arquivo(s) do ModLoader (gta-studio)",
        game_count, ml_count
    );
    super::history_commands::record_change_full(
        Some(&root),
        "other",
        MANUAL_BACKUP_ACTION,
        summary.clone(),
        Some(format!("Guardado em {}", store_root(&root_p).display())),
        false,
        targets,
        None,
        items,
    );
    Ok(summary)
}

fn current_content(
    img_state: &State<'_, ImgState>,
    file_path: &Path,
    img_entry: Option<&str>,
) -> Result<Option<Vec<u8>>, String> {
    match img_entry {
        None => Ok(std::fs::read(file_path).ok()),
        Some(entry) => {
            if !file_path.is_file() {
                return Ok(None);
            }
            with_archive(img_state, file_path, |a| match a.find_by_name(entry) {
                Some(i) => a.read_entry_bytes(i).map(Some).map_err(|e| e.to_string()),
                None => Ok(None),
            })
        }
    }
}

/// Reference used by "Restaurar padrão" in editors: the stored original when GTA Studio already
/// changed the file, otherwise what is on disk now (the game's own version).
pub fn reference_content(
    root: Option<&str>,
    img_state: &State<'_, ImgState>,
    file_path: &Path,
    img_entry: Option<&str>,
) -> Result<(Option<Vec<u8>>, bool), String> {
    if let Some(root) = root {
        if let Some(orig) = stored_original(Path::new(root), file_path, img_entry)? {
            return Ok((orig, true));
        }
    }
    Ok((current_content(img_state, file_path, img_entry)?, false))
}

/// Restore a file or IMG entry to the version it had before GTA Studio first changed it.
#[tauri::command(async)]
pub fn backup_restore_original(
    file_path: String,
    img_entry: Option<String>,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<String, String> {
    let root = current_gta_root(&cat_state).ok_or("Abra a pasta do GTA antes de restaurar arquivos.")?;
    let fp = PathBuf::from(&file_path);
    let entry = img_entry.as_deref();
    let original = stored_original(Path::new(&root), &fp, entry)?
        .ok_or_else(|| format!("Não há original guardado para {}.", item_label(&file_path, entry)))?;
    let existed = original.is_some();
    if let Err(e) = write_content(Some(&root), &img_state, &fp, entry, original) {
        discard_pending_for(&fp);
        return Err(e);
    }
    let label = item_label(&file_path, entry);
    let summary = if existed {
        format!("{label} restaurado para o original do jogo")
    } else {
        format!("{label} removido (não existia no jogo original)")
    };
    record_change_ext(
        Some(&root),
        &category_for(&file_path, entry),
        "Restaurar original",
        summary.clone(),
        None,
        false,
        vec![target_for(&fp, entry)],
        None,
    );
    Ok(summary)
}

#[derive(Debug, Clone, Serialize)]
pub struct OriginalItemDto {
    pub label: String,
    pub file_path: String,
    pub img_entry: Option<String>,
    pub kind: String,
    /// The file/entry did not exist in the original game (GTA Studio created it).
    pub created: bool,
    /// Current content differs from the stored original.
    pub modified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OriginalsDto {
    pub store_path: String,
    pub items: Vec<OriginalItemDto>,
}

/// Every file/entry GTA Studio changed directly in the game, with whether it still differs from the original.
#[tauri::command(async)]
pub fn backup_list_originals(
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<OriginalsDto, String> {
    let root = current_gta_root(&cat_state).ok_or("Abra a pasta do GTA para ver os originais.")?;
    let root_p = PathBuf::from(&root);
    let found = list_stored_originals(&root_p);

    let mut modified = vec![false; found.len()];
    let mut by_img: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, o) in found.iter().enumerate() {
        match &o.img_entry {
            Some(_) => by_img.entry(o.file_path.display().to_string()).or_default().push(i),
            None => {
                let cur = std::fs::read(&o.file_path).ok();
                modified[i] = if o.created {
                    cur.is_some()
                } else {
                    cur != stored_original(&root_p, &o.file_path, None)?.flatten()
                };
            }
        }
    }
    // Read each archive once when comparing entries.
    for (img, idxs) in by_img {
        let img_p = PathBuf::from(&img);
        let res = with_archive(&img_state, &img_p, |a| {
            let mut flags = Vec::new();
            for &i in &idxs {
                let entry = found[i].img_entry.as_deref().unwrap_or("");
                let cur = a.find_by_name(entry).and_then(|k| a.read_entry_bytes(k).ok());
                let orig = stored_original(&root_p, &img_p, Some(entry))?.flatten();
                flags.push((i, cur != orig));
            }
            Ok(flags)
        });
        if let Ok(flags) = res {
            for (i, m) in flags {
                modified[i] = m;
            }
        }
    }

    let items = found
        .into_iter()
        .enumerate()
        .map(|(i, o)| {
            let fp = o.file_path.display().to_string();
            OriginalItemDto {
                label: item_label(&fp, o.img_entry.as_deref()),
                kind: infer_target_kind(&fp, o.img_entry.as_deref()),
                file_path: fp,
                img_entry: o.img_entry,
                created: o.created,
                modified: modified[i],
            }
        })
        .collect();
    Ok(OriginalsDto { store_path: store_root(&root_p).display().to_string(), items })
}
