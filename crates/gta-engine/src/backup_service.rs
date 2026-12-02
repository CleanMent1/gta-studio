//! Backups of direct game edits, shared with the GTA Studio app (`gta_formats::backup_store`):
//! revert a change of the history, restore a file/IMG entry to the game's original, list what was
//! changed, and compare/restore TXD textures against the game's own version.
//!
//! Every write here backs up the current state first, so it can itself be reverted.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use gta_formats::backup_store::{
    discard_pending_for, item_label, list_stored_originals, read_backup, store_root, stored_original,
    write_entry_content, write_file_content,
};
use gta_formats::ImgArchive;
use rw_core::{TexDictionary, Texture, TxdReadOptions};
use serde::Serialize;

use crate::history::{
    infer_target_kind, make_file_target, read_all_entries, record_change_ext, ChangeLogTarget,
};
use crate::img_txd_service::load_txd_from_source;
use crate::modloader::{display_rel, modloader_mod_root, write_modloader_file, SaveTarget};
use crate::workspace::EngineSession;

fn root_str(root: &Path) -> String {
    root.display().to_string()
}

/// Put `content` (or remove when `None`) into a file or IMG entry, backing up the current state.
fn write_content(root: &Path, file_path: &Path, img_entry: Option<&str>, content: Option<&[u8]>) -> Result<(), String> {
    let r = root_str(root);
    let res = match img_entry {
        None => write_file_content(Some(&r), file_path, content),
        Some(entry) => {
            let mut archive = ImgArchive::open(file_path)
                .map_err(|e| format!("Falha ao abrir {}: {e}", file_path.display()))?;
            write_entry_content(Some(&r), &mut archive, entry, content)
        }
    };
    if res.is_err() {
        discard_pending_for(file_path);
    }
    res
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
pub struct RevertResult {
    pub reverted_id: String,
    pub message: String,
    pub restored: Vec<String>,
}

/// Undo one direct change recorded in the history (by the app or the MCP): each file/entry it
/// touched gets back the content it had right before. The revert is recorded too.
pub fn history_revert(session: &EngineSession, id: &str) -> Result<RevertResult, String> {
    let root = session.require_gta_root()?;
    let entries = read_all_entries(Some(root));
    let entry = entries
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("Alteração '{id}' não encontrada no histórico (veja os ids com `gta_history_list`)."))?;
    if entry.backups.is_empty() {
        return Err(if entry.via_modloader {
            "Esta alteração foi feita pelo ModLoader: o jogo original não foi tocado. Para desfazê-la, remova o arquivo da pasta do mod (`gta_modloader_manage_folder`).".into()
        } else {
            "Esta alteração não tem backup (é anterior ao sistema de backup). Use `gta_backup_restore_original` se o arquivo tiver original guardado.".into()
        });
    }
    if let Some(by) = &entry.reverted_by {
        return Err(format!("Esta alteração já foi revertida pela entrada '{by}'. Para refazê-la, reverta '{by}'."));
    }
    let mut targets: Vec<ChangeLogTarget> = Vec::new();
    let mut labels = Vec::new();
    for item in &entry.backups {
        let content = read_backup(item)?;
        let fp = PathBuf::from(&item.file_path);
        write_content(root, &fp, item.img_entry.as_deref(), content.as_deref())?;
        targets.push(make_file_target(&fp, item.img_entry.as_deref()));
        labels.push(item_label(&item.file_path, item.img_entry.as_deref()));
    }
    let message = format!("Revertido: {} ({})", entry.action, labels.join(", "));
    record_change_ext(
        Some(root),
        &entry.category,
        "Reverter alteração (MCP)",
        message.clone(),
        Some(format!("Desfaz \"{}\" de {}", entry.summary, entry.timestamp_iso)),
        false,
        Some("mcp"),
        targets,
        Some(entry.id.clone()),
    );
    Ok(RevertResult { reverted_id: entry.id.clone(), message, restored: labels })
}

/// Restore a file or IMG entry to the version it had before GTA Studio first changed it
/// (removes it when it did not exist in the game).
pub fn restore_original(session: &EngineSession, file_path: &str, img_entry: Option<&str>) -> Result<String, String> {
    let root = session.require_gta_root()?;
    let fp = resolve_game_path(root, file_path);
    let label = item_label(&fp.display().to_string(), img_entry);
    let original = stored_original(root, &fp, img_entry)?.ok_or_else(|| {
        format!("Não há original guardado para {label}: ele nunca foi alterado diretamente pelo GTA Studio (veja `gta_backup_list_originals`).")
    })?;
    write_content(root, &fp, img_entry, original.as_deref())?;
    let summary = if original.is_some() {
        format!("{label} restaurado para o original do jogo")
    } else {
        format!("{label} removido (não existia no jogo original)")
    };
    record_change_ext(
        Some(root),
        &category_for(&fp.display().to_string(), img_entry),
        "Restaurar original (MCP)",
        summary.clone(),
        None,
        false,
        Some("mcp"),
        vec![make_file_target(&fp, img_entry)],
        None,
    );
    Ok(summary)
}

/// Absolute path, or relative to the GTA folder (`models/gta3.img`).
fn resolve_game_path(root: &Path, p: &str) -> PathBuf {
    let path = Path::new(p);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        crate::modloader::join_rel(root, p)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OriginalItem {
    pub label: String,
    pub file_path: String,
    pub rel_path: String,
    pub img_entry: Option<String>,
    pub kind: String,
    /// Did not exist in the original game (GTA Studio created it).
    pub created: bool,
    /// Current content differs from the stored original.
    pub modified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OriginalsList {
    pub store_path: String,
    pub total: usize,
    pub modified_count: usize,
    pub items: Vec<OriginalItem>,
}

/// Every file/entry GTA Studio (app or MCP) changed directly in the game, with whether it still
/// differs from the original. `only_modified` hides the ones already back to the original.
pub fn list_originals(session: &EngineSession, only_modified: bool) -> Result<OriginalsList, String> {
    let root = session.require_gta_root()?;
    let found = list_stored_originals(root);
    let mut modified = vec![false; found.len()];
    let mut by_img: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, o) in found.iter().enumerate() {
        match &o.img_entry {
            Some(_) => by_img.entry(o.file_path.display().to_string()).or_default().push(i),
            None => {
                let cur = fs::read(&o.file_path).ok();
                modified[i] = if o.created {
                    cur.is_some()
                } else {
                    cur != stored_original(root, &o.file_path, None)?.flatten()
                };
            }
        }
    }
    for (img, idxs) in by_img {
        let img_p = PathBuf::from(&img);
        let archive = ImgArchive::open(&img_p).ok();
        for i in idxs {
            let entry = found[i].img_entry.as_deref().unwrap_or("");
            let cur = archive
                .as_ref()
                .and_then(|a| a.find_by_name(entry).and_then(|k| a.read_entry_bytes(k).ok()));
            let orig = stored_original(root, &img_p, Some(entry))?.flatten();
            modified[i] = cur != orig;
        }
    }
    let items: Vec<OriginalItem> = found
        .into_iter()
        .enumerate()
        .map(|(i, o)| {
            let fp = o.file_path.display().to_string();
            OriginalItem {
                label: item_label(&fp, o.img_entry.as_deref()),
                kind: infer_target_kind(&fp, o.img_entry.as_deref()),
                rel_path: display_rel(root, &o.file_path),
                file_path: fp,
                img_entry: o.img_entry,
                created: o.created,
                modified: modified[i],
            }
        })
        .filter(|it| !only_modified || it.modified)
        .collect();
    Ok(OriginalsList {
        store_path: store_root(root).display().to_string(),
        total: items.len(),
        modified_count: items.iter().filter(|i| i.modified).count(),
        items,
    })
}

// -------------------------------------------------------------------------------------------
// TXD: compare with the game's version and restore textures.
// -------------------------------------------------------------------------------------------

/// `resolved` from `find_entry_bytes`: `C:\..\x.txd` or `C:\..\gta3.img::x.txd`.
fn split_resolved(resolved: &str) -> (PathBuf, Option<String>) {
    match resolved.split_once("::") {
        Some((img, entry)) => (PathBuf::from(img), Some(entry.to_string())),
        None => (PathBuf::from(resolved), None),
    }
}

fn same_texture(a: &Texture, b: &Texture) -> bool {
    let ma = a.mipmaps.first().map(|m| (m.width, m.height, &m.rgba));
    let mb = b.mipmaps.first().map(|m| (m.width, m.height, &m.rgba));
    ma == mb
        && a.compression == b.compression
        && a.has_alpha == b.has_alpha
        && a.mipmaps.len() == b.mipmaps.len()
        && a.mask_name.eq_ignore_ascii_case(&b.mask_name)
}

fn parse_txd(bytes: &[u8], what: &str) -> Result<TexDictionary, String> {
    TexDictionary::from_bytes(bytes, TxdReadOptions { tolerant_block_lengths: true })
        .map_err(|e| format!("Falha ao ler {what}: {e}"))
}

struct TxdPair {
    /// Game file (or `.img`) the TXD lives in.
    game_path: PathBuf,
    game_entry: Option<String>,
    /// TXD being compared (the game's current one, or `compare_path`).
    current: TexDictionary,
    current_source: String,
    /// `original` | `jogo` | `criado`.
    reference: &'static str,
    reference_doc: Option<TexDictionary>,
    file_name: String,
}

fn load_pair(session: &EngineSession, txd: &str, compare_path: Option<&str>) -> Result<TxdPair, String> {
    let root = session.require_gta_root()?;
    let (game_doc, resolved, file_name) = load_txd_from_source(session, txd)?;
    let (game_path, game_entry) = split_resolved(&resolved);
    let stored = stored_original(root, &game_path, game_entry.as_deref())?;
    let (current, current_source) = match compare_path {
        Some(p) => {
            let p = resolve_game_path(root, p);
            let bytes = fs::read(&p).map_err(|e| format!("Falha ao ler {}: {e}", p.display()))?;
            (parse_txd(&bytes, &p.display().to_string())?, p.display().to_string())
        }
        None => (game_doc.clone(), resolved.clone()),
    };
    let (reference, reference_doc) = match stored {
        Some(Some(bytes)) => ("original", Some(parse_txd(&bytes, "o original guardado")?)),
        Some(None) => ("criado", None),
        // Never changed directly: the game's current file is the original.
        None => ("jogo", Some(game_doc)),
    };
    Ok(TxdPair { game_path, game_entry, current, current_source, reference, reference_doc, file_name })
}

#[derive(Debug, Clone, Serialize)]
pub struct TxdOriginalDiff {
    pub txd: String,
    pub compared_source: String,
    /// `original`: version stored before GTA Studio first changed the game file; `jogo`: the
    /// game's file was never changed directly, so it is the reference; `criado`: the file did not
    /// exist in the original game.
    pub reference: String,
    pub changed: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub identical: bool,
}

/// Which textures of a TXD differ from the game's original version.
pub fn txd_original_diff(session: &EngineSession, txd: &str, compare_path: Option<&str>) -> Result<TxdOriginalDiff, String> {
    let pair = load_pair(session, txd, compare_path)?;
    let (mut changed, mut added, mut removed) = (Vec::new(), Vec::new(), Vec::new());
    match &pair.reference_doc {
        Some(r) => {
            for t in &pair.current.textures {
                match r.textures.iter().find(|o| o.name.eq_ignore_ascii_case(&t.name)) {
                    Some(o) if !same_texture(o, t) => changed.push(t.name.to_ascii_lowercase()),
                    Some(_) => {}
                    None => added.push(t.name.to_ascii_lowercase()),
                }
            }
            for o in &r.textures {
                if !pair.current.textures.iter().any(|t| t.name.eq_ignore_ascii_case(&o.name)) {
                    removed.push(o.name.to_ascii_lowercase());
                }
            }
        }
        None => added = pair.current.textures.iter().map(|t| t.name.to_ascii_lowercase()).collect(),
    }
    let identical = changed.is_empty() && added.is_empty() && removed.is_empty();
    Ok(TxdOriginalDiff {
        txd: pair.file_name,
        compared_source: pair.current_source,
        reference: pair.reference.into(),
        changed,
        added,
        removed,
        identical,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct TxdRestoreResult {
    pub saved_path: String,
    pub via_modloader: bool,
    pub restored: Vec<String>,
    pub removed: Vec<String>,
    pub message: String,
}

/// Put back the game's original of some textures (`textures` empty = every texture, i.e. the
/// whole TXD) and save: into the game file (`direct`, with backup; also inside `.img`) or into a
/// ModLoader folder (`modloader`, the game stays untouched). With `compare_path` the textures are
/// restored inside that TXD (e.g. a ModLoader copy) and it is written back there.
pub fn txd_restore_original(
    session: &EngineSession,
    txd: &str,
    textures: &[String],
    compare_path: Option<&str>,
    target: &SaveTarget,
) -> Result<TxdRestoreResult, String> {
    let root = session.require_gta_root()?;
    let pair = load_pair(session, txd, compare_path)?;
    let mut doc = pair.current.clone();
    let mut restored = Vec::new();
    let mut removed = Vec::new();
    match &pair.reference_doc {
        Some(reference) if textures.is_empty() => {
            doc = reference.clone();
            restored = reference.textures.iter().map(|t| t.name.to_ascii_lowercase()).collect();
        }
        Some(reference) => {
            for name in textures {
                match reference.textures.iter().find(|t| t.name.eq_ignore_ascii_case(name)) {
                    Some(orig) => {
                        match doc.textures.iter().position(|t| t.name.eq_ignore_ascii_case(name)) {
                            Some(i) => doc.textures[i] = orig.clone(),
                            None => doc.textures.push(orig.clone()),
                        }
                        restored.push(name.to_ascii_lowercase());
                    }
                    None => {
                        // Not in the original: restoring "to default" means removing it.
                        let before = doc.textures.len();
                        doc.textures.retain(|t| !t.name.eq_ignore_ascii_case(name));
                        if doc.textures.len() == before {
                            return Err(format!("A textura '{name}' não existe nem no TXD nem no original."));
                        }
                        removed.push(name.to_ascii_lowercase());
                    }
                }
            }
        }
        None => {
            return Err(format!(
                "{} não existia no jogo original. Para voltar ao padrão, remova-o com `gta_backup_restore_original`.",
                pair.file_name
            ))
        }
    }
    let bytes = doc.to_bytes().map_err(|e| format!("Falha ao serializar TXD: {e}"))?;
    let summary = format!(
        "{}: textura(s) restaurada(s) ao original: {}{}",
        pair.file_name,
        if restored.is_empty() { "-".to_string() } else { restored.join(", ") },
        if removed.is_empty() { String::new() } else { format!("; removida(s): {}", removed.join(", ")) }
    );

    // Where to write: the compared file, a ModLoader folder or the game file itself.
    let (saved_path, via_modloader, targets) = if let Some(p) = compare_path {
        let dest = resolve_game_path(root, p);
        let is_ml = dest.display().to_string().to_ascii_lowercase().contains("\\modloader\\");
        if !is_ml && !session.allow_direct_write {
            return Err("Escrita direta está desabilitada nesta sessão.".into());
        }
        write_content(root, &dest, None, Some(&bytes))?;
        (display_rel(root, &dest), is_ml, vec![make_file_target(&dest, None)])
    } else {
        match target {
            SaveTarget::ModLoader { mod_folder } => {
                let dest = modloader_mod_root(root, mod_folder.as_deref())?.join(&pair.file_name);
                let rel = write_modloader_file(root, &dest, &bytes)?;
                (rel, true, vec![make_file_target(&dest, None)])
            }
            SaveTarget::Direct => {
                if !session.allow_direct_write {
                    return Err("Escrita direta está desabilitada nesta sessão. Use save_mode='modloader'.".into());
                }
                write_content(root, &pair.game_path, pair.game_entry.as_deref(), Some(&bytes))?;
                let shown = match &pair.game_entry {
                    Some(e) => format!("{}::{e}", display_rel(root, &pair.game_path)),
                    None => display_rel(root, &pair.game_path),
                };
                (shown, false, vec![make_file_target(&pair.game_path, pair.game_entry.as_deref())])
            }
        }
    };
    record_change_ext(
        Some(root),
        "txd",
        "Restaurar texturas originais (MCP)",
        summary.clone(),
        None,
        via_modloader,
        Some("mcp"),
        targets,
        None,
    );
    Ok(TxdRestoreResult { saved_path, via_modloader, restored, removed, message: summary })
}
