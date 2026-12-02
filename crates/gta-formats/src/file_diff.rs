use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::img_diff::crc32_ieee;

const EMBEDDED_VANILLA_FILES_MANIFEST: &str = include_str!("data/sa_vanilla_files_manifest.tsv");

/// Pasta padrão de uma instalação limpa do GTA SA: `GTA_SA_DIR` se definida,
/// senão `Documentos\Grand Theft Auto San Andreas` do usuário atual.
pub fn default_documents_gta_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("GTA_SA_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Documents").join("Grand Theft Auto San Andreas")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileDiffCategory {
    Data,
    ModelsTxd,
    Audio,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileDiffStatus {
    Intact,
    Modified,
    Added,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VanillaFileEntryRef {
    pub category: String,
    pub rel_path: String,
    pub size_bytes: u64,
    pub crc32: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileDiffItem {
    pub category: String,
    pub rel_path: String,
    pub file_name: String,
    pub status: FileDiffStatus,
    pub current_bytes: Option<u64>,
    pub current_crc32: Option<String>,
    pub vanilla_bytes: Option<u64>,
    pub vanilla_crc32: Option<String>,
    pub size_delta_bytes: i64,
    pub modloader_override: Option<String>,
    pub has_bak_backup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileCategorySummary {
    pub category: String,
    pub display_name: String,
    pub total_vanilla: usize,
    pub total_current: usize,
    pub intact_count: usize,
    pub modified_count: usize,
    pub added_count: usize,
    pub missing_count: usize,
    pub modloader_override_count: usize,
    pub is_completely_vanilla: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileIntegrityReport {
    pub gta_root: String,
    pub reference_source: String,
    pub total_files_scanned: usize,
    pub intact_count: usize,
    pub modified_count: usize,
    pub added_count: usize,
    pub missing_count: usize,
    pub modloader_override_count: usize,
    pub is_completely_vanilla: bool,
    pub summaries: Vec<FileCategorySummary>,
    pub items: Vec<FileDiffItem>,
}

#[derive(Debug, Clone, Default)]
pub struct VanillaFilesManifest {
    pub entries_by_category: HashMap<String, Vec<VanillaFileEntryRef>>,
}

static PARSED_MANIFEST_CACHE: OnceLock<VanillaFilesManifest> = OnceLock::new();

/// Parse manifest TSV content.
/// Format lines: `category\trelative_path\tsize_bytes\tcrc32_hex`
pub fn parse_files_manifest(content: &str) -> VanillaFilesManifest {
    let mut manifest = VanillaFilesManifest::default();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        if parts.len() < 4 {
            continue;
        }
        let cat = parts[0].trim().to_ascii_lowercase();
        let rel = parts[1].trim().replace('\\', "/");
        let size_bytes = parts[2].trim().parse::<u64>().unwrap_or(0);
        let crc32 = u32::from_str_radix(parts[3].trim(), 16).unwrap_or(0);

        manifest
            .entries_by_category
            .entry(cat.clone())
            .or_default()
            .push(VanillaFileEntryRef {
                category: cat,
                rel_path: rel,
                size_bytes,
                crc32,
            });
    }
    manifest
}

fn get_embedded_manifest() -> &'static VanillaFilesManifest {
    PARSED_MANIFEST_CACHE.get_or_init(|| parse_files_manifest(EMBEDDED_VANILLA_FILES_MANIFEST))
}

/// Fast file CRC32 calculation by reading full buffer or chunks with standard IEEE table.
pub fn calculate_file_crc32(path: &Path) -> Result<(u64, u32), String> {
    let metadata = fs::metadata(path)
        .map_err(|e| format!("Falha ao ler metadados {}: {e}", path.display()))?;
    let size = metadata.len();

    // For files < 64MB, read in one pass
    if size < 64 * 1024 * 1024 {
        let bytes = fs::read(path)
            .map_err(|e| format!("Falha ao ler {}: {e}", path.display()))?;
        return Ok((size, crc32_ieee(&bytes)));
    }

    // For very large audio stream/sfx files, stream in 256KB chunks
    let mut file = File::open(path)
        .map_err(|e| format!("Falha ao abrir {}: {e}", path.display()))?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0u64;

    // Standard IEEE CRC32 with rolling state
    let mut crc: u32 = 0xFFFF_FFFF;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Falha ao ler {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        for &b in &buf[..n] {
            crc = (crc >> 8) ^ IEEE_TABLE[((crc ^ (b as u32)) & 0xFF) as usize];
        }
    }
    Ok((total, crc ^ 0xFFFF_FFFF))
}

const IEEE_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            if (c & 1) != 0 {
                c = 0xEDB8_8320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
            j += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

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

/// Scan a specific directory on disk recursively and collect relative paths -> (size, crc32).
fn scan_disk_files(
    base_dir: &Path,
    filter_ext: Option<&str>,
) -> HashMap<String, (PathBuf, u64, u32)> {
    let mut results = HashMap::new();
    if !base_dir.exists() {
        return results;
    }

    fn walk(
        cur_dir: &Path,
        base_dir: &Path,
        filter_ext: Option<&str>,
        results: &mut HashMap<String, (PathBuf, u64, u32)>,
    ) {
        if let Ok(rd) = fs::read_dir(cur_dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() {
                    walk(&p, base_dir, filter_ext, results);
                } else if p.is_file() {
                    let fname = ent.file_name().to_string_lossy().to_string();
                    if let Some(ext) = filter_ext {
                        if !fname.to_ascii_lowercase().ends_with(ext) {
                            continue;
                        }
                    }
                    if fname.to_ascii_lowercase().ends_with(".bak") {
                        continue;
                    }
                    if let Ok(rel) = p.strip_prefix(base_dir) {
                        let rel_str = rel.to_string_lossy().replace('\\', "/");
                        if let Ok((sz, crc)) = calculate_file_crc32(&p) {
                            results.insert(rel_str.to_ascii_lowercase(), (p, sz, crc));
                        }
                    }
                }
            }
        }
    }

    walk(base_dir, base_dir, filter_ext, &mut results);
    results
}

/// Check if ModLoader has an active override file for a given category & relative path.
fn find_modloader_override(gta_root: &Path, category: &str, rel_path: &str) -> Option<String> {
    let ml_dir = find_child_ci(gta_root, "modloader")?;
    let rd = fs::read_dir(&ml_dir).ok()?;

    for mod_ent in rd.flatten() {
        let mod_p = mod_ent.path();
        if !mod_p.is_dir() {
            continue;
        }

        // Check mod_p/<category>/<rel_path>
        let candidate_in_cat = mod_p.join(category).join(rel_path);
        if candidate_in_cat.is_file() {
            return candidate_in_cat.strip_prefix(gta_root).ok().map(|p| p.to_string_lossy().replace('\\', "/"));
        }

        // For models loose TXD: also check mod_p/<file_name>
        if category == "models" {
            let fname = Path::new(rel_path).file_name()?.to_string_lossy();
            let candidate_root = mod_p.join(fname.as_ref());
            if candidate_root.is_file() {
                return candidate_root.strip_prefix(gta_root).ok().map(|p| p.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    None
}

/// Compare files of a game installation against vanilla reference.
pub fn compare_game_files(
    gta_root: &Path,
    category_filter: Option<FileDiffCategory>,
    custom_manifest_path: Option<&Path>,
) -> Result<FileIntegrityReport, String> {
    let manifest = if let Some(custom_path) = custom_manifest_path {
        let content = fs::read_to_string(custom_path)
            .map_err(|e| format!("Falha ao ler snapshot de referência {}: {e}", custom_path.display()))?;
        parse_files_manifest(&content)
    } else {
        get_embedded_manifest().clone()
    };

    let categories_to_check: Vec<(&str, &str, Option<&str>)> = match category_filter {
        Some(FileDiffCategory::Data) => vec![("data", "data", None)],
        Some(FileDiffCategory::ModelsTxd) => vec![("models", "models", Some(".txd"))],
        Some(FileDiffCategory::Audio) => vec![("audio", "audio", None)],
        _ => vec![
            ("data", "data", None),
            ("models", "models", Some(".txd")),
            ("audio", "audio", None),
        ],
    };

    let mut all_items = Vec::new();
    let mut summaries = Vec::new();
    let mut global_intact = 0usize;
    let mut global_modified = 0usize;
    let mut global_added = 0usize;
    let mut global_missing = 0usize;
    let mut global_ml = 0usize;
    let mut global_scanned = 0usize;

    for (cat_key, folder_name, filter_ext) in categories_to_check {
        let cat_dir = find_child_ci(gta_root, folder_name).unwrap_or_else(|| gta_root.join(folder_name));
        let vanilla_entries = manifest.entries_by_category.get(cat_key).cloned().unwrap_or_default();

        let disk_files = scan_disk_files(&cat_dir, filter_ext);
        global_scanned += disk_files.len();

        let mut vanilla_by_rel: HashMap<String, &VanillaFileEntryRef> = HashMap::with_capacity(vanilla_entries.len());
        for ve in &vanilla_entries {
            vanilla_by_rel.insert(ve.rel_path.to_ascii_lowercase(), ve);
        }

        let mut seen_vanilla: HashSet<String> = HashSet::with_capacity(vanilla_entries.len());
        let mut cat_items = Vec::new();
        let mut cat_intact = 0usize;
        let mut cat_modified = 0usize;
        let mut cat_added = 0usize;
        let mut cat_ml = 0usize;

        // Process disk files
        for (rel_low, (full_path, cur_sz, cur_crc)) in &disk_files {
            let rel_orig = full_path.strip_prefix(&cat_dir).unwrap_or(full_path).to_string_lossy().replace('\\', "/");
            let file_name = full_path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
            let ml_override = find_modloader_override(gta_root, cat_key, &rel_orig);
            if ml_override.is_some() {
                cat_ml += 1;
                global_ml += 1;
            }
            let bak_path = full_path.with_extension(format!("{}.bak", full_path.extension().and_then(|s| s.to_str()).unwrap_or("dat")));
            let has_bak = bak_path.exists();

            if let Some(ve) = vanilla_by_rel.get(rel_low) {
                seen_vanilla.insert(rel_low.clone());
                let cur_crc_hex = format!("{:08x}", cur_crc);
                let van_crc_hex = format!("{:08x}", ve.crc32);

                if *cur_sz == ve.size_bytes && cur_crc_hex.eq_ignore_ascii_case(&van_crc_hex) {
                    cat_intact += 1;
                    global_intact += 1;
                    cat_items.push(FileDiffItem {
                        category: cat_key.to_string(),
                        rel_path: ve.rel_path.clone(),
                        file_name,
                        status: FileDiffStatus::Intact,
                        current_bytes: Some(*cur_sz),
                        current_crc32: Some(cur_crc_hex),
                        vanilla_bytes: Some(ve.size_bytes),
                        vanilla_crc32: Some(van_crc_hex),
                        size_delta_bytes: 0,
                        modloader_override: ml_override,
                        has_bak_backup: has_bak,
                    });
                } else {
                    cat_modified += 1;
                    global_modified += 1;
                    cat_items.push(FileDiffItem {
                        category: cat_key.to_string(),
                        rel_path: ve.rel_path.clone(),
                        file_name,
                        status: FileDiffStatus::Modified,
                        current_bytes: Some(*cur_sz),
                        current_crc32: Some(cur_crc_hex),
                        vanilla_bytes: Some(ve.size_bytes),
                        vanilla_crc32: Some(van_crc_hex),
                        size_delta_bytes: (*cur_sz as i64) - (ve.size_bytes as i64),
                        modloader_override: ml_override,
                        has_bak_backup: has_bak,
                    });
                }
            } else {
                cat_added += 1;
                global_added += 1;
                cat_items.push(FileDiffItem {
                    category: cat_key.to_string(),
                    rel_path: rel_orig,
                    file_name,
                    status: FileDiffStatus::Added,
                    current_bytes: Some(*cur_sz),
                    current_crc32: Some(format!("{:08x}", cur_crc)),
                    vanilla_bytes: None,
                    vanilla_crc32: None,
                    size_delta_bytes: *cur_sz as i64,
                    modloader_override: ml_override,
                    has_bak_backup: has_bak,
                });
            }
        }

        // Process missing vanilla files
        let mut cat_missing = 0usize;
        for ve in &vanilla_entries {
            let rel_low = ve.rel_path.to_ascii_lowercase();
            if !seen_vanilla.contains(&rel_low) {
                cat_missing += 1;
                global_missing += 1;
                let fname = Path::new(&ve.rel_path)
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_else(|| ve.rel_path.clone());
                let ml_override = find_modloader_override(gta_root, cat_key, &ve.rel_path);
                if ml_override.is_some() {
                    cat_ml += 1;
                    global_ml += 1;
                }

                cat_items.push(FileDiffItem {
                    category: cat_key.to_string(),
                    rel_path: ve.rel_path.clone(),
                    file_name: fname,
                    status: FileDiffStatus::Missing,
                    current_bytes: None,
                    current_crc32: None,
                    vanilla_bytes: Some(ve.size_bytes),
                    vanilla_crc32: Some(format!("{:08x}", ve.crc32)),
                    size_delta_bytes: -(ve.size_bytes as i64),
                    modloader_override: ml_override,
                    has_bak_backup: false,
                });
            }
        }

        // Sort items: Missing & Modified first, then Added, then Intact
        cat_items.sort_by(|a, b| {
            let order = |st: FileDiffStatus| match st {
                FileDiffStatus::Missing => 0,
                FileDiffStatus::Modified => 1,
                FileDiffStatus::Added => 2,
                FileDiffStatus::Intact => 3,
            };
            order(a.status)
                .cmp(&order(b.status))
                .then_with(|| a.rel_path.cmp(&b.rel_path))
        });

        let disp_name = match cat_key {
            "data" => "Pasta Data (data/)",
            "models" => "Texturas Soltas (models/)",
            "audio" => "Áudio do Jogo (audio/)",
            _ => cat_key,
        };

        let is_completely_vanilla = cat_modified == 0 && cat_missing == 0 && cat_added == 0;

        summaries.push(FileCategorySummary {
            category: cat_key.to_string(),
            display_name: disp_name.to_string(),
            total_vanilla: vanilla_entries.len(),
            total_current: disk_files.len(),
            intact_count: cat_intact,
            modified_count: cat_modified,
            added_count: cat_added,
            missing_count: cat_missing,
            modloader_override_count: cat_ml,
            is_completely_vanilla,
        });

        all_items.extend(cat_items);
    }

    let is_completely_vanilla = global_modified == 0 && global_missing == 0 && global_added == 0;

    Ok(FileIntegrityReport {
        gta_root: gta_root.display().to_string(),
        reference_source: custom_manifest_path
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Catálogo Original Oficial GTA San Andreas (PC v1.0)".to_string()),
        total_files_scanned: global_scanned,
        intact_count: global_intact,
        modified_count: global_modified,
        added_count: global_added,
        missing_count: global_missing,
        modloader_override_count: global_ml,
        is_completely_vanilla,
        summaries,
        items: all_items,
    })
}

/// Restore a single file from clean original game directory (or .bak).
pub fn restore_file_from_vanilla(
    gta_root: &Path,
    category: &str,
    rel_path: &str,
    clean_gta_dir: Option<&Path>,
) -> Result<String, String> {
    let dest_cat_dir = find_child_ci(gta_root, category).unwrap_or_else(|| gta_root.join(category));
    let dest_file = dest_cat_dir.join(rel_path);

    // 1. Try finding clean file in provided clean_gta_dir or default Documents directory
    // Pasta padrão do jogo em Documentos de quem usa (calculada no PC, nunca fixa).
    let default_clean = default_documents_gta_dir();
    let clean_root = clean_gta_dir.unwrap_or(default_clean.as_path());

    let src_cat_dir = find_child_ci(clean_root, category).unwrap_or_else(|| clean_root.join(category));
    let src_file = src_cat_dir.join(rel_path);

    if src_file.exists() && src_file.is_file() {
        // Create parent if missing
        if let Some(parent) = dest_file.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        // Backup current modified file if exists
        if dest_file.exists() {
            let bak = dest_file.with_extension(format!(
                "{}.bak",
                dest_file.extension().and_then(|s| s.to_str()).unwrap_or("dat")
            ));
            if !bak.exists() {
                let _ = fs::copy(&dest_file, &bak);
            }
        }

        fs::copy(&src_file, &dest_file).map_err(|e| {
            format!(
                "Falha ao copiar original de {} para {}: {e}",
                src_file.display(),
                dest_file.display()
            )
        })?;

        return Ok(format!(
            "Arquivo '{}/{}' restaurado com sucesso a partir da instalação original limpa!",
            category, rel_path
        ));
    }

    // 2. Fallback: check if .bak backup exists
    let bak = dest_file.with_extension(format!(
        "{}.bak",
        dest_file.extension().and_then(|s| s.to_str()).unwrap_or("dat")
    ));
    if bak.exists() {
        fs::copy(&bak, &dest_file).map_err(|e| format!("Falha ao restaurar de {}: {e}", bak.display()))?;
        return Ok(format!(
            "Arquivo '{}/{}' restaurado com sucesso a partir do backup de segurança (.bak)!",
            category, rel_path
        ));
    }

    Err(format!(
        "Não foi possível encontrar a cópia original limpa de '{}/{}' em {}.",
        category,
        rel_path,
        clean_root.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedded_files_manifest_loads_all_categories() {
        let manifest = get_embedded_manifest();
        assert!(manifest.entries_by_category.contains_key("data"));
        assert!(manifest.entries_by_category.contains_key("models"));
        assert!(manifest.entries_by_category.contains_key("audio"));

        let data = &manifest.entries_by_category["data"];
        assert!(data.len() >= 250);
        assert!(data.iter().any(|e| e.rel_path == "handling.cfg"));
        assert!(data.iter().any(|e| e.rel_path == "carcols.dat"));
        assert!(data.iter().any(|e| e.rel_path == "shopping.dat"));
        assert!(data.iter().any(|e| e.rel_path == "weapon.dat"));

        let models = &manifest.entries_by_category["models"];
        assert!(models.len() >= 50);
        assert!(models.iter().any(|e| e.rel_path == "fonts.txd"));
        assert!(models.iter().any(|e| e.rel_path == "hud.txd"));

        let audio = &manifest.entries_by_category["audio"];
        assert!(audio.len() >= 30);
        assert!(audio.iter().any(|e| e.rel_path == "SFX/GENRL"));
        assert!(audio.iter().any(|e| e.rel_path == "CONFIG/BankSlot.dat"));
    }

    #[test]
    fn test_compare_clean_vanilla_installation() {
        let root = default_documents_gta_dir();
        if root.exists() {
            let rep = compare_game_files(&root, Some(FileDiffCategory::ModelsTxd), None)
                .expect("compare models txd");
            assert!(rep.intact_count >= 50);
        }
    }
}
