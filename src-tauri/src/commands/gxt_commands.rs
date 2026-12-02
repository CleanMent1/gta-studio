use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use tauri::State;

use gta_formats::gxt::{get_known_key_name, gta_sa_gxt_hash, GxtEntry, GxtFile, GxtNamedTable};

use super::catalog_commands::CatalogState;
use super::history_commands::{make_file_target, record_change};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtLanguageInfoDto {
    pub file_name: String,
    pub display_name: String,
    pub abs_path: String,
    pub is_modloader: bool,
    pub has_backup: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtEntryDto {
    pub key_name: Option<String>,
    pub hash: u32,
    pub hash_hex: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtTableDto {
    pub name: String,
    pub entries_count: usize,
    pub entries: Vec<GxtEntryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtFileDto {
    pub file_name: String,
    pub abs_path: String,
    pub is_modloader: bool,
    pub version: u16,
    pub char_bits: u16,
    pub total_tables: usize,
    pub total_entries: usize,
    pub tables: Vec<GxtTableDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtSaveResultDto {
    pub success: bool,
    pub path: String,
    pub backup_path: Option<String>,
    pub bytes_written: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtKeyHashResultDto {
    pub key_name: String,
    pub hash: u32,
    pub hash_hex: String,
    pub known: bool,
}

fn require_gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat.root_dir.clone().ok_or_else(|| {
        "Selecione primeiro a Pasta do GTA no topo para visualizar ou editar as legendas.".to_string()
    })?;
    Ok(PathBuf::from(root))
}

fn find_child_ci(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    let rd = fs::read_dir(dir).ok()?;
    for ent in rd.flatten() {
        if ent.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(ent.path());
        }
    }
    None
}

fn friendly_language_name(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    let base = lower.strip_suffix(".gxt").unwrap_or(&lower);
    match base {
        "american" => "Inglês Americano (Padrão)".to_string(),
        "spanish" => "Espanhol (Español)".to_string(),
        "french" => "Francês (Français)".to_string(),
        "german" => "Alemão (Deutsch)".to_string(),
        "italian" => "Italiano".to_string(),
        "portuguese" | "portugues" | "brazilian" | "pt-br" | "ptbr" => {
            "Português Brasil (Tradução)".to_string()
        }
        "russian" | "rus" => "Russo (Русский)".to_string(),
        "polish" | "polski" => "Polonês (Polski)".to_string(),
        _ => {
            let mut c = base.chars();
            match c.next() {
                None => "Desconhecido".to_string(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str() + " (.gxt)",
            }
        }
    }
}

/// Ensures a `.bak` backup copy of the target file exists before saving.
fn ensure_backup_file(path: &Path) -> Result<Option<PathBuf>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let mut bak = path.to_path_buf();
    let ext = bak
        .extension()
        .map(|e| format!("{}.bak", e.to_string_lossy()))
        .unwrap_or_else(|| "bak".to_string());
    bak.set_extension(ext);

    if !bak.exists() {
        fs::copy(path, &bak).map_err(|e| {
            format!(
                "Falha ao criar backup de segurança {}: {e}",
                bak.display()
            )
        })?;
        Ok(Some(bak))
    } else {
        Ok(Some(bak))
    }
}

#[tauri::command]
pub fn gxt_list_languages(
    cat_state: State<'_, CatalogState>,
) -> Result<Vec<GxtLanguageInfoDto>, String> {
    let mut results = Vec::new();

    // Texts come only from the user's installed game: nothing to list without a GTA folder.
    let Ok(gta_root) = require_gta_root(&cat_state) else {
        return Ok(results);
    };

    // 1. Scan vanilla text/ directory
    if let Some(text_dir) = find_child_ci(&gta_root, "text") {
        if let Ok(rd) = fs::read_dir(&text_dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_file() {
                    let fname = ent.file_name().to_string_lossy().to_string();
                    if fname.to_ascii_lowercase().ends_with(".gxt") {
                        let bak_path = p.with_extension("gxt.bak");
                        let size_bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                        results.push(GxtLanguageInfoDto {
                            file_name: fname.clone(),
                            display_name: friendly_language_name(&fname),
                            abs_path: p.display().to_string(),
                            is_modloader: false,
                            has_backup: bak_path.exists(),
                            size_bytes,
                        });
                    }
                }
            }
        }
    }

    // 2. Scan modloader for any active or override .gxt files
    if let Some(ml_dir) = find_child_ci(&gta_root, "modloader") {
        if ml_dir.is_dir() {
            // Scan subdirectories for text/*.gxt or *.gxt
            if let Ok(mods) = fs::read_dir(&ml_dir) {
                for mod_ent in mods.flatten() {
                    let mod_path = mod_ent.path();
                    if mod_path.is_dir() {
                        let mod_name = mod_ent.file_name().to_string_lossy().to_string();
                        // Check mod_dir/text/*.gxt
                        let target_dirs = vec![mod_path.join("text"), mod_path.clone()];
                        for tdir in target_dirs {
                            if let Ok(files) = fs::read_dir(&tdir) {
                                for f in files.flatten() {
                                    let fp = f.path();
                                    if fp.is_file() {
                                        let fname = f.file_name().to_string_lossy().to_string();
                                        if fname.to_ascii_lowercase().ends_with(".gxt") {
                                            let bak_path = fp.with_extension("gxt.bak");
                                            let size_bytes = fs::metadata(&fp).map(|m| m.len()).unwrap_or(0);
                                            let mut disp = friendly_language_name(&fname);
                                            disp.push_str(&format!(" (ModLoader: {})", mod_name));
                                            results.push(GxtLanguageInfoDto {
                                                file_name: fname,
                                                display_name: disp,
                                                abs_path: fp.display().to_string(),
                                                is_modloader: true,
                                                has_backup: bak_path.exists(),
                                                size_bytes,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Sort: Vanilla files first (american first), then by display name
    results.sort_by(|a, b| {
        let a_is_am = a.file_name.eq_ignore_ascii_case("american.gxt") && !a.is_modloader;
        let b_is_am = b.file_name.eq_ignore_ascii_case("american.gxt") && !b.is_modloader;
        b_is_am
            .cmp(&a_is_am)
            .then_with(|| a.is_modloader.cmp(&b.is_modloader))
            .then_with(|| a.file_name.cmp(&b.file_name))
    });

    Ok(results)
}

#[tauri::command]
pub fn gxt_load_file(
    cat_state: State<'_, CatalogState>,
    file_name: String,
    prefer_modloader: bool,
) -> Result<GxtFileDto, String> {
    let mut resolved_path: Option<PathBuf> = None;
    let mut is_modloader = false;

    let gta_root = require_gta_root(&cat_state)?;
    {
        // If prefer_modloader, check modloader first
        if prefer_modloader {
            if let Some(ml_dir) = find_child_ci(&gta_root, "modloader") {
                let candidate = ml_dir.join("gta-studio").join("text").join(&file_name);
                if candidate.exists() {
                    resolved_path = Some(candidate);
                    is_modloader = true;
                }
            }
        }

        // Check vanilla text/ directory
        if resolved_path.is_none() {
            if let Some(text_dir) = find_child_ci(&gta_root, "text") {
                if let Some(vanilla_file) = find_child_ci(&text_dir, &file_name) {
                    resolved_path = Some(vanilla_file);
                    is_modloader = false;
                }
            }
        }

        // If not found in text/, search modloader
        if resolved_path.is_none() {
            if let Some(ml_dir) = find_child_ci(&gta_root, "modloader") {
                if let Ok(mods) = fs::read_dir(&ml_dir) {
                    for mod_ent in mods.flatten() {
                        let mp = mod_ent.path();
                        if mp.is_dir() {
                            let in_text = mp.join("text").join(&file_name);
                            if in_text.exists() {
                                resolved_path = Some(in_text);
                                is_modloader = true;
                                break;
                            }
                            let in_root = mp.join(&file_name);
                            if in_root.exists() {
                                resolved_path = Some(in_root);
                                is_modloader = true;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    let final_path = match resolved_path {
        Some(p) => p,
        None => {
            return Err(format!(
                "Arquivo '{}' não foi encontrado na pasta text/ nem no ModLoader.",
                file_name
            ));
        }
    };

    let bytes = fs::read(&final_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", final_path.display()))?;
    let parsed = GxtFile::from_bytes(&bytes)?;

    Ok(convert_to_dto(
        &file_name,
        &final_path.display().to_string(),
        is_modloader,
        parsed,
    ))
}

fn convert_to_dto(file_name: &str, abs_path: &str, is_modloader: bool, file: GxtFile) -> GxtFileDto {
    let total_tables = file.tables.len();
    let total_entries = file.total_entries_count();

    let tables = file
        .tables
        .into_iter()
        .map(|tbl| {
            let entries_count = tbl.entries.len();
            let entries = tbl
                .entries
                .into_iter()
                .map(|e| GxtEntryDto {
                    key_name: e.key_name,
                    hash: e.hash,
                    hash_hex: format!("0x{:08X}", e.hash),
                    value: e.value,
                })
                .collect();
            GxtTableDto {
                name: tbl.name,
                entries_count,
                entries,
            }
        })
        .collect();

    GxtFileDto {
        file_name: file_name.to_string(),
        abs_path: abs_path.to_string(),
        is_modloader,
        version: file.version,
        char_bits: file.char_bits,
        total_tables,
        total_entries,
        tables,
    }
}

fn convert_from_dto(dto: GxtFileDto) -> GxtFile {
    let tables = dto
        .tables
        .into_iter()
        .map(|t| {
            let entries = t
                .entries
                .into_iter()
                .map(|e| {
                    let hash = if e.hash != 0 {
                        e.hash
                    } else if let Some(ref k) = e.key_name {
                        gta_sa_gxt_hash(k)
                    } else {
                        0
                    };
                    GxtEntry {
                        key_name: e.key_name,
                        hash,
                        value: e.value,
                    }
                })
                .collect();
            GxtNamedTable {
                name: t.name,
                entries,
            }
        })
        .collect();

    GxtFile {
        version: dto.version,
        char_bits: dto.char_bits,
        tables,
    }
}

#[tauri::command]
pub fn gxt_save_file_direct(
    cat_state: State<'_, CatalogState>,
    file_name: String,
    file_dto: GxtFileDto,
) -> Result<GxtSaveResultDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let text_dir = find_child_ci(&gta_root, "text")
        .ok_or_else(|| "Pasta text/ não encontrada na raiz do GTA San Andreas.".to_string())?;

    let dest = find_child_ci(&text_dir, &file_name)
        .unwrap_or_else(|| text_dir.join(&file_name));

    let backup_path = ensure_backup_file(&dest)?;
    super::backup_commands::before_write_file(gta_root.to_str(), &dest)?;
    let gxt_model = convert_from_dto(file_dto);
    let bytes = gxt_model.to_bytes();

    fs::write(&dest, &bytes)
        .map_err(|e| format!("Falha ao gravar {}: {e}", dest.display()))?;

    let total_t = gxt_model.tables.len();
    let total_e = gxt_model.total_entries_count();
    let summary = format!(
        "Salvo text/{} ({} tabelas · {} entradas; backup .bak garantido)",
        file_name, total_t, total_e
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "text",
        "Salvar GXT Direto",
        summary.clone(),
        Some(format!(
            "{} tabelas, {} entradas. Backup: {:?}",
            total_t, total_e, backup_path
        )),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(GxtSaveResultDto {
        success: true,
        path: dest.display().to_string(),
        backup_path: backup_path.map(|p| p.display().to_string()),
        bytes_written: bytes.len(),
        message: summary,
    })
}

#[tauri::command]
pub fn gxt_save_file_modloader(
    cat_state: State<'_, CatalogState>,
    file_name: String,
    file_dto: GxtFileDto,
    mod_name: Option<String>,
) -> Result<GxtSaveResultDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_root = find_child_ci(&gta_root, "modloader")
        .unwrap_or_else(|| gta_root.join("modloader"));

    let chosen_mod = mod_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "gta-studio".to_string());

    let target_dir = ml_root.join(&chosen_mod).join("text");
    fs::create_dir_all(&target_dir).map_err(|e| {
        format!(
            "Falha ao criar diretório modloader {}: {e}",
            target_dir.display()
        )
    })?;

    let dest = target_dir.join(&file_name);
    let gxt_model = convert_from_dto(file_dto);
    let bytes = gxt_model.to_bytes();

    fs::write(&dest, &bytes)
        .map_err(|e| format!("Falha ao salvar no ModLoader {}: {e}", dest.display()))?;

    let total_t = gxt_model.tables.len();
    let total_e = gxt_model.total_entries_count();
    let summary = format!(
        "Salvo via ModLoader (modloader/{}/text/{}) - {} tabelas, {} entradas",
        chosen_mod, file_name, total_t, total_e
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "text",
        "Salvar GXT ModLoader",
        summary.clone(),
        Some(format!(
            "Mod: {}, {} tabelas, {} entradas",
            chosen_mod, total_t, total_e
        )),
        true,
        vec![make_file_target(&dest)],
    );

    Ok(GxtSaveResultDto {
        success: true,
        path: dest.display().to_string(),
        backup_path: None,
        bytes_written: bytes.len(),
        message: summary,
    })
}

#[tauri::command]
pub fn gxt_calc_key_hash(key_name: String) -> GxtKeyHashResultDto {
    let hash = gta_sa_gxt_hash(&key_name);
    let known = get_known_key_name(hash).is_some();
    GxtKeyHashResultDto {
        key_name,
        hash,
        hash_hex: format!("0x{:08X}", hash),
        known,
    }
}

#[tauri::command]
pub fn gxt_export_table_json(file_dto: GxtFileDto, table_name: Option<String>) -> Result<String, String> {
    if let Some(tname) = table_name {
        let tbl = file_dto
            .tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(&tname))
            .ok_or_else(|| format!("Tabela '{}' não encontrada no arquivo.", tname))?;
        serde_json::to_string_pretty(tbl).map_err(|e| e.to_string())
    } else {
        serde_json::to_string_pretty(&file_dto).map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub fn gxt_import_table_json(json_content: String) -> Result<Vec<GxtTableDto>, String> {
    // Attempt parsing as full GxtFileDto
    if let Ok(file) = serde_json::from_str::<GxtFileDto>(&json_content) {
        return Ok(file.tables);
    }
    // Attempt parsing as single GxtTableDto
    if let Ok(tbl) = serde_json::from_str::<GxtTableDto>(&json_content) {
        return Ok(vec![tbl]);
    }
    // Attempt parsing as Vec<GxtTableDto>
    if let Ok(tbls) = serde_json::from_str::<Vec<GxtTableDto>>(&json_content) {
        return Ok(tbls);
    }

    Err("Formato JSON inválido para importação de tabelas GXT.".to_string())
}
