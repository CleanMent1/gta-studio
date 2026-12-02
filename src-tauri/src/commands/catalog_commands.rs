use crate::commands::history_commands::{current_gta_root, make_file_target, record_change};
use crate::commands::img_commands::ImgState;
use crate::commands::txd_commands::AppState;
use gta_formats::{decompile_ipl, DecompiledIpl, GameCatalog, TxdRelationInfo};
use rw_core::{flip_dff_uvs, inspect_dff, DffInspection};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use tauri::State;

/// Global catalog state — starts pre-populated with the bundled Offline GTA SA database!
pub struct CatalogState {
    pub inner: Mutex<GameCatalog>,
}

impl Default for CatalogState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(GameCatalog::empty()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffCheckMatch {
    pub name: String,
    pub kind: String, // "diffuse" | "alpha" | "spec"
    pub found_in_txd: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffCheckReport {
    pub dff_name: String,
    pub txd_name: Option<String>,
    pub inspection: DffInspection,
    pub dff_textures: Vec<DffCheckMatch>,
    pub unused_in_txd: Vec<String>,
    pub missing_count: usize,
    pub matched_count: usize,
}

fn build_dff_check_report(
    dff_name: String,
    dff_bytes: &[u8],
    txd_state: &State<'_, AppState>,
) -> Result<DffCheckReport, String> {
    let inspection = inspect_dff(dff_bytes).map_err(|e| e.to_string())?;

    let (txd_name, txd_tex_names, txd_mask_names) = {
        let sess = txd_state.inner.lock().map_err(|e| e.to_string())?;
        if let Some(doc) = &sess.document {
            let names: Vec<String> = doc.textures.iter().map(|t| t.name.clone()).collect();
            let masks: Vec<String> = doc
                .textures
                .iter()
                .filter(|t| !t.mask_name.is_empty())
                .map(|t| t.mask_name.clone())
                .collect();
            let tname = sess
                .img_origin
                .as_ref()
                .map(|o| o.entry_name.clone())
                .or_else(|| {
                    sess.file_path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| "TXD aberto".to_string());
            (Some(tname), names, masks)
        } else {
            (None, Vec::new(), Vec::new())
        }
    };

    let txd_set: HashSet<String> = txd_tex_names
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mask_set: HashSet<String> = txd_mask_names
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();

    let mut dff_used_lower = HashSet::new();
    let mut matches = Vec::new();
    let mut missing_count = 0usize;
    let mut matched_count = 0usize;

    // Shared built-in vehicle/generic texture names that normally live in vehicle.txd / generic.txd
    let shared_builtin = |lower: &str| -> Option<String> {
        if lower.starts_with("vehicle") || lower.contains("remap") || lower.starts_with("carp") {
            Some("Textura compartilhada (normalmente em models/generic/vehicle.txd)".to_string())
        } else {
            None
        }
    };

    for d in &inspection.diffuse_textures {
        let dl = d.to_ascii_lowercase();
        dff_used_lower.insert(dl.clone());
        let found = txd_set.contains(&dl);
        if found {
            matched_count += 1;
        } else {
            missing_count += 1;
        }
        matches.push(DffCheckMatch {
            name: d.clone(),
            kind: "diffuse".to_string(),
            found_in_txd: found,
            note: if !found { shared_builtin(&dl) } else { None },
        });
    }

    for a in &inspection.alpha_masks {
        let al = a.to_ascii_lowercase();
        dff_used_lower.insert(al.clone());
        let found = mask_set.contains(&al) || txd_set.contains(&al);
        if found {
            matched_count += 1;
        } else {
            missing_count += 1;
        }
        matches.push(DffCheckMatch {
            name: a.clone(),
            kind: "alpha".to_string(),
            found_in_txd: found,
            note: None,
        });
    }

    for s in &inspection.env_spec_textures {
        let sl = s.to_ascii_lowercase();
        dff_used_lower.insert(sl.clone());
        let found = txd_set.contains(&sl);
        if found {
            matched_count += 1;
        } else {
            missing_count += 1;
        }
        matches.push(DffCheckMatch {
            name: s.clone(),
            kind: "spec".to_string(),
            found_in_txd: found,
            note: if !found {
                shared_builtin(&sl).or_else(|| Some("Mapa Specular/EnvMap (MatFX/SPECA)".to_string()))
            } else {
                None
            },
        });
    }

    let unused_in_txd: Vec<String> = txd_tex_names
        .into_iter()
        .filter(|n| !dff_used_lower.contains(&n.to_ascii_lowercase()))
        .collect();

    Ok(DffCheckReport {
        dff_name,
        txd_name,
        inspection,
        dff_textures: matches,
        unused_in_txd,
        missing_count,
        matched_count,
    })
}

#[tauri::command]
pub fn get_catalog_state(state: State<'_, CatalogState>) -> Result<GameCatalog, String> {
    let guard = state.inner.lock().map_err(|e| e.to_string())?;
    Ok(guard.clone())
}

#[tauri::command]
pub async fn load_gta_folder(
    state: State<'_, CatalogState>,
    path: String,
) -> Result<GameCatalog, String> {
    let catalog = tauri::async_runtime::spawn_blocking(move || {
        GameCatalog::load_from_gta_dir(Path::new(&path))
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    *guard = catalog.clone();
    Ok(catalog)
}

#[tauri::command]
pub fn reset_catalog_offline(state: State<'_, CatalogState>) -> Result<GameCatalog, String> {
    let catalog = GameCatalog::empty();
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    *guard = catalog.clone();
    Ok(catalog)
}

#[tauri::command]
pub fn resolve_txd_relations(
    state: State<'_, CatalogState>,
    txd_name: String,
) -> Result<TxdRelationInfo, String> {
    let guard = state.inner.lock().map_err(|e| e.to_string())?;
    Ok(guard.resolve_txd_relations(&txd_name))
}

#[tauri::command]
pub fn dff_check_file(
    txd_state: State<'_, AppState>,
    dff_path: String,
) -> Result<DffCheckReport, String> {
    let p = Path::new(&dff_path);
    let bytes = std::fs::read(p).map_err(|e| format!("Failed to read {dff_path}: {e}"))?;
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| dff_path.clone());
    build_dff_check_report(name, &bytes, &txd_state)
}

#[tauri::command]
pub fn dff_check_img_entry(
    txd_state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    entry_index: usize,
) -> Result<DffCheckReport, String> {
    let (name, bytes) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let archive = guard
            .as_ref()
            .ok_or_else(|| "No IMG archive is open".to_string())?;
        let entry = archive
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entry {entry_index} out of range"))?;
        let raw = archive
            .read_entry_bytes(entry_index)
            .map_err(|e| e.to_string())?;
        (entry.name.clone(), raw)
    };
    build_dff_check_report(name, &bytes, &txd_state)
}

#[tauri::command]
pub fn dff_flip_uvs(
    cat_state: State<'_, CatalogState>,
    dff_path: String,
    out_path: String,
) -> Result<usize, String> {
    let bytes = std::fs::read(&dff_path).map_err(|e| format!("Failed to read {dff_path}: {e}"))?;
    let (flipped, count) = flip_dff_uvs(&bytes).map_err(|e| e.to_string())?;
    crate::commands::backup_commands::before_write_file(current_gta_root(&cat_state).as_deref(), Path::new(&out_path))?;
    std::fs::write(&out_path, flipped).map_err(|e| format!("Failed to write {out_path}: {e}"))?;
    let out_p = Path::new(&out_path);
    let fname = out_p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| out_path.clone());
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "dff",
        "Inverter UVs (DFF)",
        format!("UVs invertidas em {fname} ({count} geometria(s))"),
        Some(format!("Origem: {dff_path}")),
        false,
        vec![make_file_target(out_p)],
    );
    Ok(count)
}

#[tauri::command]
pub fn decompile_ipl_file(
    catalog_state: State<'_, CatalogState>,
    path: String,
) -> Result<DecompiledIpl, String> {
    let p = Path::new(&path);
    let bytes = std::fs::read(p).map_err(|e| format!("Failed to read {path}: {e}"))?;
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let map = catalog_state
        .inner
        .lock()
        .map_err(|e| e.to_string())?
        .id_to_name_map();
    decompile_ipl(&bytes, &name, Some(&map))
}

#[tauri::command]
pub fn decompile_ipl_from_img(
    catalog_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
    entry_index: usize,
) -> Result<DecompiledIpl, String> {
    let (name, bytes) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let archive = guard
            .as_ref()
            .ok_or_else(|| "No IMG archive is open".to_string())?;
        let entry = archive
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entry {entry_index} out of range"))?;
        let raw = archive
            .read_entry_bytes(entry_index)
            .map_err(|e| e.to_string())?;
        (entry.name.clone(), raw)
    };
    let map = catalog_state
        .inner
        .lock()
        .map_err(|e| e.to_string())?
        .id_to_name_map();
    decompile_ipl(&bytes, &name, Some(&map))
}

#[tauri::command]
pub fn save_text_file(
    cat_state: State<'_, CatalogState>,
    path: String,
    content: String,
) -> Result<(), String> {
    crate::commands::backup_commands::before_write_file(current_gta_root(&cat_state).as_deref(), Path::new(&path))?;
    std::fs::write(&path, &content).map_err(|e| format!("Failed to write {path}: {e}"))?;
    let p = Path::new(&path);
    let fname = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    record_change(
        current_gta_root(&cat_state).as_deref(),
        if fname.to_ascii_lowercase().ends_with(".ipl") {
            "map_ipl"
        } else {
            "other"
        },
        "Salvar Arquivo Texto",
        format!("Salvo {fname} ({} bytes)", content.len()),
        None,
        false,
        vec![make_file_target(p)],
    );
    Ok(())
}
