//! ENEX (entrances/exits) of the map: list, edit and create them, in the game files or ModLoader.
//! The folder scan lives in `gta_formats::enex`, shared with the MCP server.

use crate::commands::backup_commands::before_write_file;
use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{make_file_target, record_change};
use crate::commands::map_commands::{map_list_files, map_load_ipls};
use crate::commands::modloader_commands::{gta_studio_ml_root, write_ml_file};
use gta_formats::enex::{enex_ml_copy, enex_rel_of, replace_ipl_enex, scan_enex, EnexEntry, EnexScan};
use gta_formats::{ensure_backup_file, MapInstance};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::State;

fn game_root(cat_state: &State<'_, CatalogState>) -> Result<(PathBuf, Vec<String>), String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat
        .root_dir
        .clone()
        .ok_or_else(|| "Selecione primeiro a pasta do GTA no topo do GTA Studio.".to_string())?;
    Ok((PathBuf::from(root), cat.ipl_paths.clone()))
}

/// Every ENEX of the text `.ipl` files listed in gta.dat, in load order, reading the GTA Studio
/// ModLoader copy of a file when there is one.
#[tauri::command]
pub fn enex_list(cat_state: State<'_, CatalogState>) -> Result<EnexScan, String> {
    let (root, ipl_paths) = game_root(&cat_state)?;
    Ok(scan_enex(&root, &ipl_paths, &gta_studio_ml_root(&root)))
}

/// Write the ENEX section of one `.ipl`: `target` is `"modloader"` (GTA Studio ModLoader copy) or
/// `"game"` (the original file, with backup).
#[tauri::command]
pub fn enex_save(
    file: String,
    entries: Vec<EnexEntry>,
    target: String,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let (root, ipl_paths) = game_root(&cat_state)?;
    if !ipl_paths.iter().any(|p| p.eq_ignore_ascii_case(&file)) {
        return Err(format!("'{file}' não é um .ipl carregado pelo gta.dat."));
    }
    let game = PathBuf::from(&file);
    let ml = enex_ml_copy(&root, &gta_studio_ml_root(&root), &game);
    let label = enex_rel_of(&root, &game);
    let root_str = root.display().to_string();
    let n = entries.len();
    match target.as_str() {
        "modloader" => {
            let base = std::fs::read(if ml.is_file() { &ml } else { &game })
                .map_err(|e| format!("Falha ao ler {label}: {e}"))?;
            if base.starts_with(b"bnry") {
                return Err(format!("{label} é binário; ENEX só existem em .ipl de texto."));
            }
            let out = replace_ipl_enex(&String::from_utf8_lossy(&base), &entries);
            let saved = write_ml_file(&root, &ml, out.as_bytes())?;
            let summary = format!("ENEX salvos no ModLoader ({n} em {label}): {saved}");
            record_change(Some(&root_str), "map_enex", "Salvar ENEX no ModLoader", summary.clone(), None, true, vec![make_file_target(&ml)]);
            Ok(summary)
        }
        "game" => {
            let base = std::fs::read(&game).map_err(|e| format!("Falha ao ler {label}: {e}"))?;
            if base.starts_with(b"bnry") {
                return Err(format!("{label} é binário; ENEX só existem em .ipl de texto."));
            }
            ensure_backup_file(&game)?;
            before_write_file(Some(&root_str), &game)?;
            let out = replace_ipl_enex(&String::from_utf8_lossy(&base), &entries);
            std::fs::write(&game, out.as_bytes()).map_err(|e| format!("Falha ao salvar {label}: {e}"))?;
            let mut summary = format!("ENEX salvos no jogo ({n} em {label})");
            if ml.is_file() {
                summary.push_str(". Atenção: existe uma cópia no ModLoader, e o jogo usa a cópia");
            }
            record_change(Some(&root_str), "map_enex", "Salvar ENEX", summary.clone(), None, false, vec![make_file_target(&game)]);
            Ok(summary)
        }
        other => Err(format!("Destino desconhecido: '{other}' (use 'modloader' ou 'game').")),
    }
}

struct WorldCache {
    root: String,
    instances: Vec<MapInstance>,
}

fn world_cache() -> &'static Mutex<Option<WorldCache>> {
    static C: OnceLock<Mutex<Option<WorldCache>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

/// Map objects (all IPLs, LODs left out) whose position is within `radius` metres of `center`,
/// to render the place where an ENEX puts the player.
#[tauri::command]
pub fn enex_region_instances(
    center: [f32; 3],
    radius: f32,
    cat_state: State<'_, CatalogState>,
) -> Result<Vec<MapInstance>, String> {
    let (root, _) = game_root(&cat_state)?;
    let root_s = root.display().to_string();
    let mut guard = world_cache().lock().map_err(|e| e.to_string())?;
    if guard.as_ref().map(|c| c.root != root_s).unwrap_or(true) {
        let files = map_list_files(cat_state.clone())?;
        let instances = map_load_ipls(files.ipl_sources, cat_state.clone())?;
        *guard = Some(WorldCache { root: root_s, instances });
    }
    let all = &guard.as_ref().map(|c| &c.instances).ok_or("cache vazio")?;
    let r = radius.clamp(5.0, 400.0);
    Ok(all
        .iter()
        .filter(|i| {
            let d = [i.pos[0] - center[0], i.pos[1] - center[1], i.pos[2] - center[2]];
            d[0] * d[0] + d[1] * d[1] <= r * r
                && d[2].abs() <= r.max(60.0)
                && !i.model_name.to_ascii_lowercase().starts_with("lod")
        })
        .cloned()
        .collect())
}
