use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::img::{ImgArchive, SECTOR_SIZE};

const EMBEDDED_SA_VANILLA_MANIFEST: &str = include_str!("data/sa_vanilla_img_manifest.tsv");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VanillaImgEntryRef {
    pub name: String,
    pub size_sectors: u32,
    pub crc32: u32,
}

#[derive(Debug, Clone, Default)]
pub struct VanillaImgManifest {
    /// Map of lowercase archive filename (e.g. `"gta3.img"`) -> entries in vanilla archive.
    pub archives: HashMap<String, Vec<VanillaImgEntryRef>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImgEntryDiffStatus {
    Intact,
    Modified,
    Added,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgEntryDiffItem {
    pub index: usize,
    pub name: String,
    pub status: ImgEntryDiffStatus,
    pub current_sectors: u32,
    pub current_bytes: u64,
    pub current_crc32: String,
    pub vanilla_sectors: Option<u32>,
    pub vanilla_bytes: Option<u64>,
    pub vanilla_crc32: Option<String>,
    pub size_delta_bytes: i64,
    /// True when the entry was modified in-place while keeping the exact same 2048-byte sector count.
    pub same_sector_size: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgMissingVanillaItem {
    pub name: String,
    pub vanilla_sectors: u32,
    pub vanilla_bytes: u64,
    pub vanilla_crc32: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgVanillaDiffReport {
    pub img_name: String,
    pub reference_source: String,
    pub total_current: usize,
    pub total_vanilla: usize,
    pub intact_count: usize,
    pub modified_count: usize,
    pub added_count: usize,
    pub removed_count: usize,
    pub is_completely_vanilla: bool,
    pub items: Vec<ImgEntryDiffItem>,
    pub missing_entries: Vec<ImgMissingVanillaItem>,
}

static CRC32_TABLE: OnceLock<[u32; 256]> = OnceLock::new();
static EMBEDDED_MANIFEST_CACHE: OnceLock<VanillaImgManifest> = OnceLock::new();

fn crc32_table() -> &'static [u32; 256] {
    CRC32_TABLE.get_or_init(|| {
        let mut table = [0u32; 256];
        for i in 0..256u32 {
            let mut c = i;
            for _ in 0..8 {
                if (c & 1) != 0 {
                    c = 0xEDB8_8320 ^ (c >> 1);
                } else {
                    c >>= 1;
                }
            }
            table[i as usize] = c;
        }
        table
    })
}

/// Standard IEEE 802.3 CRC-32 (exact match to Python `zlib.crc32`).
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let table = crc32_table();
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        let idx = ((crc ^ (b as u32)) & 0xFF) as usize;
        crc = table[idx] ^ (crc >> 8);
    }
    !crc
}

pub fn parse_manifest_tsv(raw: &str) -> VanillaImgManifest {
    let mut archives: HashMap<String, Vec<VanillaImgEntryRef>> = HashMap::new();
    let mut cur_archive: Option<String> = None;

    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') && t.len() >= 3 {
            let name = t[1..t.len() - 1].trim().to_ascii_lowercase();
            archives.entry(name.clone()).or_default();
            cur_archive = Some(name);
            continue;
        }
        let Some(ref arc) = cur_archive else {
            continue;
        };
        let mut parts = t.split('\t');
        let (Some(name), Some(sec_s), Some(crc_s)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(size_sectors) = sec_s.parse::<u32>() else {
            continue;
        };
        let Ok(crc32) = u32::from_str_radix(crc_s.trim(), 16) else {
            continue;
        };
        if let Some(list) = archives.get_mut(arc) {
            list.push(VanillaImgEntryRef {
                name: name.to_string(),
                size_sectors,
                crc32,
            });
        }
    }

    VanillaImgManifest { archives }
}

pub fn embedded_sa_vanilla_manifest() -> &'static VanillaImgManifest {
    EMBEDDED_MANIFEST_CACHE.get_or_init(|| parse_manifest_tsv(EMBEDDED_SA_VANILLA_MANIFEST))
}

/// Compare an open `ImgArchive` against the embedded GTA SA vanilla manifest (or a custom `.tsv` snapshot).
/// Uses sequential disk reads sorted by `offset_sectors` for maximum throughput.
pub fn compare_img_with_manifest(
    archive: &ImgArchive,
    custom_manifest_path: Option<&Path>,
) -> Result<ImgVanillaDiffReport, String> {
    let img_name = archive
        .img_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive.img".to_string());
    let img_key = img_name.to_ascii_lowercase();

    let (vanilla_entries, reference_source): (Vec<VanillaImgEntryRef>, String) =
        if let Some(mp) = custom_manifest_path {
            let raw = fs::read_to_string(mp)
                .map_err(|e| format!("Falha ao ler snapshot {}: {e}", mp.display()))?;
            let parsed = parse_manifest_tsv(&raw);
            let entries = parsed
                .archives
                .get(&img_key)
                .or_else(|| {
                    // If snapshot has only 1 archive section, allow comparing directly
                    if parsed.archives.len() == 1 {
                        parsed.archives.values().next()
                    } else {
                        None
                    }
                })
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "O snapshot '{}' não contém seção para [{}].",
                        mp.display(),
                        img_name
                    )
                })?;
            (entries, format!("Snapshot: {}", mp.display()))
        } else {
            let embedded = embedded_sa_vanilla_manifest();
            let entries = embedded
                .archives
                .get(&img_key)
                .cloned()
                .ok_or_else(|| {
                    let supported: Vec<&String> = embedded.archives.keys().collect();
                    format!(
                        "'{img_name}' não está no manifesto padrão embutido (suportados: {:?}). Você pode gerar ou selecionar um Snapshot de Referência customizado.",
                        supported
                    )
                })?;
            (
                entries,
                "Manifesto Oficial GTA SA (embutido)".to_string(),
            )
        };

    // Index vanilla entries by lowercase filename
    let mut vanilla_by_name: HashMap<String, Vec<&VanillaImgEntryRef>> =
        HashMap::with_capacity(vanilla_entries.len());
    for ve in &vanilla_entries {
        vanilla_by_name
            .entry(ve.name.to_ascii_lowercase())
            .or_default()
            .push(ve);
    }

    // Compute CRC32 for every entry in sequential offset order (minimizes disk seeks!)
    let mut order: Vec<usize> = (0..archive.entries.len()).collect();
    order.sort_by_key(|&i| archive.entries[i].offset_sectors);

    let mut file = File::open(&archive.img_path)
        .map_err(|e| format!("Falha ao abrir {}: {e}", archive.img_path.display()))?;
    let mut crcs = vec![0u32; archive.entries.len()];
    let mut scratch: Vec<u8> = Vec::new();

    for idx in order {
        let entry = &archive.entries[idx];
        let byte_len = entry.size_bytes as usize;
        if byte_len == 0 {
            crcs[idx] = crc32_ieee(&[]);
            continue;
        }
        scratch.resize(byte_len, 0);
        file.seek(SeekFrom::Start(entry.offset_bytes))
            .map_err(|e| format!("Falha ao ler '{}' no offset {}: {e}", entry.name, entry.offset_bytes))?;
        match file.read_exact(&mut scratch) {
            Ok(()) => {
                crcs[idx] = crc32_ieee(&scratch);
            }
            Err(_) => {
                // Truncated/corrupt entry at EOF: hash whatever bytes are readable
                let _ = file.seek(SeekFrom::Start(entry.offset_bytes));
                let mut partial = Vec::new();
                let _ = file.by_ref().take(byte_len as u64).read_to_end(&mut partial);
                crcs[idx] = crc32_ieee(&partial);
            }
        }
    }

    let mut seen_vanilla_names: HashSet<String> = HashSet::with_capacity(archive.entries.len());
    let mut items = Vec::with_capacity(archive.entries.len());
    let mut intact_count = 0usize;
    let mut modified_count = 0usize;
    let mut added_count = 0usize;

    for (idx, entry) in archive.entries.iter().enumerate() {
        let low = entry.name.to_ascii_lowercase();
        let cur_crc = crcs[idx];

        if let Some(candidates) = vanilla_by_name.get(&low) {
            seen_vanilla_names.insert(low);
            // Match exact `(size_sectors, crc32)` if any candidate matches (handles duplicate names cleanly)
            if let Some(exact) = candidates
                .iter()
                .find(|v| v.size_sectors == entry.size_sectors && v.crc32 == cur_crc)
            {
                intact_count += 1;
                let v_bytes = exact.size_sectors as u64 * SECTOR_SIZE;
                items.push(ImgEntryDiffItem {
                    index: idx,
                    name: entry.name.clone(),
                    status: ImgEntryDiffStatus::Intact,
                    current_sectors: entry.size_sectors,
                    current_bytes: entry.size_bytes,
                    current_crc32: format!("{cur_crc:08x}"),
                    vanilla_sectors: Some(exact.size_sectors),
                    vanilla_bytes: Some(v_bytes),
                    vanilla_crc32: Some(format!("{:08x}", exact.crc32)),
                    size_delta_bytes: 0,
                    same_sector_size: true,
                });
            } else {
                let first = candidates[0];
                modified_count += 1;
                let v_bytes = first.size_sectors as u64 * SECTOR_SIZE;
                items.push(ImgEntryDiffItem {
                    index: idx,
                    name: entry.name.clone(),
                    status: ImgEntryDiffStatus::Modified,
                    current_sectors: entry.size_sectors,
                    current_bytes: entry.size_bytes,
                    current_crc32: format!("{cur_crc:08x}"),
                    vanilla_sectors: Some(first.size_sectors),
                    vanilla_bytes: Some(v_bytes),
                    vanilla_crc32: Some(format!("{:08x}", first.crc32)),
                    size_delta_bytes: entry.size_bytes as i64 - v_bytes as i64,
                    same_sector_size: entry.size_sectors == first.size_sectors,
                });
            }
        } else {
            added_count += 1;
            items.push(ImgEntryDiffItem {
                index: idx,
                name: entry.name.clone(),
                status: ImgEntryDiffStatus::Added,
                current_sectors: entry.size_sectors,
                current_bytes: entry.size_bytes,
                current_crc32: format!("{cur_crc:08x}"),
                vanilla_sectors: None,
                vanilla_bytes: None,
                vanilla_crc32: None,
                size_delta_bytes: entry.size_bytes as i64,
                same_sector_size: false,
            });
        }
    }

    let mut missing_entries = Vec::new();
    let mut emitted_missing = HashSet::new();
    for ve in &vanilla_entries {
        let low = ve.name.to_ascii_lowercase();
        if !seen_vanilla_names.contains(&low) && emitted_missing.insert(low) {
            missing_entries.push(ImgMissingVanillaItem {
                name: ve.name.clone(),
                vanilla_sectors: ve.size_sectors,
                vanilla_bytes: ve.size_sectors as u64 * SECTOR_SIZE,
                vanilla_crc32: format!("{:08x}", ve.crc32),
            });
        }
    }
    let removed_count = missing_entries.len();

    Ok(ImgVanillaDiffReport {
        img_name,
        reference_source,
        total_current: archive.entries.len(),
        total_vanilla: vanilla_entries.len(),
        intact_count,
        modified_count,
        added_count,
        removed_count,
        is_completely_vanilla: modified_count == 0 && added_count == 0 && removed_count == 0,
        items,
        missing_entries,
    })
}

/// Generate a lightweight `.tsv` reference snapshot from a single `.img` file or a directory of `.img` files.
pub fn generate_reference_snapshot(source_path: &Path, out_path: &Path) -> Result<(usize, usize), String> {
    let mut img_paths = Vec::new();
    if source_path.is_file() {
        img_paths.push(source_path.to_path_buf());
    } else if source_path.is_dir() {
        let rd = fs::read_dir(source_path)
            .map_err(|e| format!("Falha ao listar pasta {}: {e}", source_path.display()))?;
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("img"))
            {
                img_paths.push(p);
            }
        }
        img_paths.sort();
    } else {
        return Err(format!("Caminho inválido: {}", source_path.display()));
    }

    if img_paths.is_empty() {
        return Err("Nenhum arquivo .img encontrado no caminho selecionado.".into());
    }

    let mut out = String::from(
        "# GTA Studio IMG Reference Snapshot (name, size_sectors, crc32_ieee_hex)\n",
    );
    let mut total_entries = 0usize;

    for p in &img_paths {
        let arc = ImgArchive::open(p).map_err(|e| e.to_string())?;
        let fname = p
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive.img".to_string());
        out.push_str(&format!("[{fname}]\n"));

        let mut order: Vec<usize> = (0..arc.entries.len()).collect();
        order.sort_by_key(|&i| arc.entries[i].offset_sectors);

        let mut file = File::open(p).map_err(|e| e.to_string())?;
        let mut crcs = vec![0u32; arc.entries.len()];
        let mut buf = Vec::new();
        for idx in order {
            let e = &arc.entries[idx];
            buf.resize(e.size_bytes as usize, 0);
            file.seek(SeekFrom::Start(e.offset_bytes))
                .map_err(|err| err.to_string())?;
            file.read_exact(&mut buf).map_err(|err| err.to_string())?;
            crcs[idx] = crc32_ieee(&buf);
        }

        for (idx, e) in arc.entries.iter().enumerate() {
            out.push_str(&format!("{}\t{}\t{:08x}\n", e.name, e.size_sectors, crcs[idx]));
        }
        total_entries += arc.entries.len();
    }

    fs::write(out_path, out.as_bytes())
        .map_err(|e| format!("Falha ao salvar snapshot {}: {e}", out_path.display()))?;
    Ok((img_paths.len(), total_entries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::img::ImgVersion;

    #[test]
    fn crc32_matches_ieee_standard_and_embedded_manifest_loads() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);

        let m = embedded_sa_vanilla_manifest();
        assert_eq!(m.archives.get("gta3.img").map(|v| v.len()), Some(16316));
        assert_eq!(m.archives.get("gta_int.img").map(|v| v.len()), Some(2484));
        assert_eq!(m.archives.get("player.img").map(|v| v.len()), Some(542));
        assert_eq!(m.archives.get("cutscene.img").map(|v| v.len()), Some(634));
    }

    #[test]
    fn compare_detects_intact_modified_same_sector_added_and_removed() {
        let dir = std::env::temp_dir().join(format!("gta_studio_img_diff_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let vanilla_img_path = dir.join("test.img");
        let snapshot_path = dir.join("ref.tsv");

        let mut arc = ImgArchive::create_new(&vanilla_img_path, ImgVersion::V2).unwrap();
        arc.add_entry("intact.txd", &[0x11u8; 100]).unwrap();
        arc.add_entry("mod_same_sec.dff", &[0x22u8; 100]).unwrap();
        arc.add_entry("removed.txd", &[0x33u8; 100]).unwrap();

        let (img_cnt, ent_cnt) = generate_reference_snapshot(&vanilla_img_path, &snapshot_path).unwrap();
        assert_eq!(img_cnt, 1);
        assert_eq!(ent_cnt, 3);

        // Mutate the archive: modify 1 entry keeping exact same 1-sector size, remove 1, add 1
        let idx_mod = arc.find_by_name("mod_same_sec.dff").unwrap();
        arc.replace_entry(idx_mod, &[0x99u8; 150]).unwrap(); // still 1 sector (2048 bytes)!
        let idx_rem = arc.find_by_name("removed.txd").unwrap();
        arc.remove_entry(idx_rem).unwrap();
        arc.add_entry("custom_car.dff", &[0x77u8; 5000]).unwrap();

        let report = compare_img_with_manifest(&arc, Some(&snapshot_path)).unwrap();
        assert!(!report.is_completely_vanilla);
        assert_eq!(report.intact_count, 1);
        assert_eq!(report.modified_count, 1);
        assert_eq!(report.added_count, 1);
        assert_eq!(report.removed_count, 1);

        let mod_item = report
            .items
            .iter()
            .find(|i| i.name == "mod_same_sec.dff")
            .unwrap();
        assert_eq!(mod_item.status, ImgEntryDiffStatus::Modified);
        assert!(mod_item.same_sector_size);
        assert_eq!(report.missing_entries[0].name, "removed.txd");

        let _ = fs::remove_dir_all(&dir);
    }
}
