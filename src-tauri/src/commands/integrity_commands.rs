use std::path::{Path, PathBuf};
use tauri::State;

use gta_formats::file_diff::{
    compare_game_files, restore_file_from_vanilla, FileDiffCategory, FileIntegrityReport,
};

use super::catalog_commands::CatalogState;
use super::history_commands::{make_file_target, record_change};

fn require_gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat.root_dir.clone().ok_or_else(|| {
        "Selecione primeiro a Pasta do GTA no topo para verificar a integridade e originalidade dos arquivos.".to_string()
    })?;
    Ok(PathBuf::from(root))
}

#[tauri::command]
pub async fn integrity_compare_files(
    cat_state: State<'_, CatalogState>,
    category: Option<String>,
    custom_manifest_path: Option<String>,
) -> Result<FileIntegrityReport, String> {
    let gta_root = require_gta_root(&cat_state)?;

    let cat_enum = match category.as_deref() {
        Some("data") => Some(FileDiffCategory::Data),
        Some("models") | Some("models_txd") => Some(FileDiffCategory::ModelsTxd),
        Some("audio") => Some(FileDiffCategory::Audio),
        _ => Some(FileDiffCategory::All),
    };

    tauri::async_runtime::spawn_blocking(move || {
        let custom_ref = custom_manifest_path.as_deref().map(Path::new);
        compare_game_files(&gta_root, cat_enum, custom_ref)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
pub fn integrity_restore_vanilla_file(
    cat_state: State<'_, CatalogState>,
    category: String,
    rel_path: String,
    clean_gta_dir: Option<String>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let clean_ref = clean_gta_dir.as_deref().map(Path::new);

    let msg = restore_file_from_vanilla(&gta_root, &category, &rel_path, clean_ref)?;

    let dest_cat_dir = gta_root.join(&category);
    let dest_file = dest_cat_dir.join(&rel_path);

    record_change(
        Some(&gta_root.display().to_string()),
        "integrity",
        "Restaurar Arquivo Original",
        msg.clone(),
        Some(format!(
            "Restaurado a partir de instalação original limpa para '{}/{}'",
            category, rel_path
        )),
        false,
        vec![make_file_target(&dest_file)],
    );

    Ok(msg)
}

#[tauri::command]
pub async fn integrity_create_snapshot(
    cat_state: State<'_, CatalogState>,
    out_path: String,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let out = PathBuf::from(&out_path);

    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let rep = compare_game_files(&gta_root, Some(FileDiffCategory::All), None)?;
        let mut lines = vec![
            "# GTA San Andreas File Snapshot Manifest".to_string(),
            "# category\trel_path\tsize_bytes\tcrc32_hex".to_string(),
        ];

        for item in rep.items {
            if let (Some(bytes), Some(crc)) = (item.current_bytes, item.current_crc32) {
                lines.push(format!("{}\t{}\t{}\t{}", item.category, item.rel_path, bytes, crc));
            }
        }

        std::fs::write(&out, lines.join("\n") + "\n")
            .map_err(|e| format!("Falha ao gravar {}: {e}", out.display()))?;

        Ok(format!(
            "Snapshot de integridade salvo com sucesso em {} ({} arquivos catalogados).",
            out.display(),
            lines.len() - 2
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}
