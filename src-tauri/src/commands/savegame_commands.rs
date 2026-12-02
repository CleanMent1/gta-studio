use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::current_gta_root;
use gta_formats::{
    garage_names_list, parse_savegame, patch_savegame_bytes, upsert_garage_car_bytes, ImgArchive,
    SaveGameData, SaveGameSummary,
};
use rw_core::codecs::resize_rgba;
use rw_core::{TexDictionary, TxdReadOptions};
use serde::Serialize;
use tauri::ipc::Response;
use tauri::State;

const BACKUPS_SUBDIR: &str = "GTA Studio Backups";

#[derive(Debug, Clone, Serialize)]
pub struct SaveBackupEntry {
    pub backup_path: String,
    pub backup_name: String,
    pub source_file_name: String,
    pub label: Option<String>,
    pub save_name: String,
    pub money: i32,
    pub file_size: usize,
    pub created_epoch_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveDirListing {
    pub dir_path: String,
    pub exists: bool,
    pub saves: Vec<SaveGameSummary>,
}

fn default_user_files_dir() -> PathBuf {
    // Windows standard: %USERPROFILE%\Documents\GTA San Andreas User Files
    // Also check OneDrive\Documents if local Documents doesn't exist
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p1 = PathBuf::from(&profile)
            .join("Documents")
            .join("GTA San Andreas User Files");
        if p1.is_dir() {
            return p1;
        }
        let p2 = PathBuf::from(&profile)
            .join("OneDrive")
            .join("Documents")
            .join("GTA San Andreas User Files");
        if p2.is_dir() {
            return p2;
        }
        return p1;
    }
    PathBuf::from("GTA San Andreas User Files")
}

fn parse_slot_number(file_name: &str) -> Option<u8> {
    let low = file_name.to_ascii_lowercase();
    if let Some(rest) = low.strip_prefix("gtasasf") {
        if let Some(num_str) = rest.strip_suffix(".b") {
            if let Ok(n) = num_str.parse::<u8>() {
                if (1..=8).contains(&n) {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn file_modified_epoch(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_timestamp_compact() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

fn count_backups_for(dir: &Path, file_name: &str) -> usize {
    let bdir = dir.join(BACKUPS_SUBDIR);
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name)
        .to_ascii_lowercase();
    let prefix = format!("{stem}_");
    let Ok(rd) = fs::read_dir(&bdir) else {
        return 0;
    };
    rd.flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            n.starts_with(&prefix) && n.ends_with(".b")
        })
        .count()
}

fn create_backup_internal(file_path: &Path, label: Option<&str>) -> Result<PathBuf, String> {
    if !file_path.is_file() {
        return Err(format!("Arquivo de save não encontrado: {}", file_path.display()));
    }
    let parent = file_path
        .parent()
        .ok_or_else(|| "Caminho de save inválido.".to_string())?;
    let bdir = parent.join(BACKUPS_SUBDIR);
    fs::create_dir_all(&bdir).map_err(|e| format!("Falha ao criar pasta de backups: {e}"))?;

    let stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("save");
    let ts = now_timestamp_compact();
    let clean_label: String = label
        .unwrap_or("")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(32)
        .collect();
    let clean_label = clean_label.trim_matches('_');

    let backup_name = if clean_label.is_empty() {
        format!("{stem}_{ts}.b")
    } else {
        format!("{stem}_{ts}_{clean_label}.b")
    };
    let dest = bdir.join(backup_name);
    fs::copy(file_path, &dest).map_err(|e| format!("Falha ao copiar backup: {e}"))?;
    Ok(dest)
}

#[tauri::command]
pub fn savegame_get_default_dir() -> String {
    default_user_files_dir().display().to_string()
}

#[tauri::command]
pub fn savegame_list(dir_path: Option<String>) -> Result<SaveDirListing, String> {
    let dir = dir_path
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_user_files_dir);

    if !dir.is_dir() {
        return Ok(SaveDirListing {
            dir_path: dir.display().to_string(),
            exists: false,
            saves: Vec::new(),
        });
    }

    let mut saves = Vec::new();
    let rd = fs::read_dir(&dir).map_err(|e| format!("Falha ao ler pasta de saves: {e}"))?;
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let is_b = p
            .extension()
            .and_then(|x| x.to_str())
            .map(|x| x.eq_ignore_ascii_case("b"))
            .unwrap_or(false);
        if !is_b {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        let Ok(bytes) = fs::read(&p) else {
            continue;
        };
        let Ok(parsed) = parse_savegame(&bytes, &p.display().to_string(), &fname) else {
            continue;
        };
        let progress_pct = if parsed.stats.total_progress > 0.0 {
            ((parsed.stats.progress_made / parsed.stats.total_progress) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        saves.push(SaveGameSummary {
            file_path: p.display().to_string(),
            file_name: fname.clone(),
            slot_number: parse_slot_number(&fname),
            save_name: parsed.save_name,
            money: parsed.money,
            progress_pct,
            game_hour: parsed.game_hour,
            game_minute: parsed.game_minute,
            cheated: parsed.cheated,
            checksum_valid: parsed.checksum_valid,
            version_label: parsed.version_label,
            file_size: parsed.file_size,
            modified_epoch_secs: file_modified_epoch(&p),
            backup_count: count_backups_for(&dir, &fname),
        });
    }

    // Sort official slots 1..8 first, then other .b files alphabetically
    saves.sort_by(|a, b| match (a.slot_number, b.slot_number) {
        (Some(sa), Some(sb)) => sa.cmp(&sb),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.file_name.to_ascii_lowercase().cmp(&b.file_name.to_ascii_lowercase()),
    });

    Ok(SaveDirListing {
        dir_path: dir.display().to_string(),
        exists: true,
        saves,
    })
}

#[tauri::command]
pub fn savegame_load(file_path: String) -> Result<SaveGameData, String> {
    let p = PathBuf::from(&file_path);
    let fname = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("save.b")
        .to_string();
    let bytes = fs::read(&p).map_err(|e| format!("Falha ao ler savegame: {e}"))?;
    parse_savegame(&bytes, &file_path, &fname)
}

#[tauri::command]
pub fn savegame_save(
    file_path: String,
    data: SaveGameData,
    auto_backup: bool,
) -> Result<String, String> {
    let p = PathBuf::from(&file_path);
    let orig = fs::read(&p).map_err(|e| format!("Falha ao ler save original: {e}"))?;

    let backup_msg = if auto_backup {
        let bp = create_backup_internal(&p, Some("auto"))?;
        format!(
            " (backup automático salvo em {})",
            bp.file_name().and_then(|s| s.to_str()).unwrap_or("backup")
        )
    } else {
        String::new()
    };

    let patched = patch_savegame_bytes(&orig, &data)?;
    fs::write(&p, &patched).map_err(|e| format!("Falha ao gravar savegame: {e}"))?;

    Ok(format!(
        "Save '{}' gravado com sucesso e checksum recalculado!{}",
        data.file_name, backup_msg
    ))
}

#[tauri::command]
pub fn savegame_list_backups(
    dir_path: String,
    file_name: String,
) -> Result<Vec<SaveBackupEntry>, String> {
    let bdir = PathBuf::from(&dir_path).join(BACKUPS_SUBDIR);
    if !bdir.is_dir() {
        return Ok(Vec::new());
    }
    let stem = Path::new(&file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&file_name)
        .to_ascii_lowercase();
    let prefix = format!("{stem}_");

    let mut out = Vec::new();
    let rd = fs::read_dir(&bdir).map_err(|e| format!("Falha ao listar backups: {e}"))?;
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let bname = entry.file_name().to_string_lossy().to_string();
        let low = bname.to_ascii_lowercase();
        if !low.starts_with(&prefix) || !low.ends_with(".b") {
            continue;
        }
        let Ok(bytes) = fs::read(&p) else {
            continue;
        };
        let (save_name, money) = match parse_savegame(&bytes, &p.display().to_string(), &bname) {
            Ok(parsed) => (parsed.save_name, parsed.money),
            Err(_) => ("(Desconhecido)".to_string(), 0),
        };
        // Parse optional label from `{stem}_{ts}_{label}.b`
        let rest = &bname[prefix.len()..bname.len().saturating_sub(2)];
        let label = rest.split_once('_').map(|(_, lbl)| lbl.to_string());

        out.push(SaveBackupEntry {
            backup_path: p.display().to_string(),
            backup_name: bname,
            source_file_name: file_name.clone(),
            label,
            save_name,
            money,
            file_size: bytes.len(),
            created_epoch_secs: file_modified_epoch(&p),
        });
    }

    out.sort_by(|a, b| b.created_epoch_secs.cmp(&a.created_epoch_secs));
    Ok(out)
}

#[tauri::command]
pub fn savegame_create_backup(file_path: String, label: Option<String>) -> Result<String, String> {
    let p = PathBuf::from(&file_path);
    let dest = create_backup_internal(&p, label.as_deref())?;
    Ok(format!(
        "Backup criado: {}",
        dest.file_name().and_then(|s| s.to_str()).unwrap_or("backup.b")
    ))
}

#[tauri::command]
pub fn savegame_restore_backup(
    backup_path: String,
    target_file_path: String,
) -> Result<String, String> {
    let bp = PathBuf::from(&backup_path);
    let tp = PathBuf::from(&target_file_path);
    if !bp.is_file() {
        return Err("Arquivo de backup não encontrado.".to_string());
    }
    if tp.is_file() {
        let _ = create_backup_internal(&tp, Some("pre_restore"));
    }
    fs::copy(&bp, &tp).map_err(|e| format!("Falha ao restaurar backup: {e}"))?;
    Ok(format!(
        "Backup '{}' restaurado com sucesso em '{}'!",
        bp.file_name().and_then(|s| s.to_str()).unwrap_or("backup"),
        tp.file_name().and_then(|s| s.to_str()).unwrap_or("save")
    ))
}

#[tauri::command]
pub fn savegame_delete_backup(backup_path: String) -> Result<String, String> {
    let bp = PathBuf::from(&backup_path);
    if bp.is_file() {
        fs::remove_file(&bp).map_err(|e| format!("Falha ao excluir backup: {e}"))?;
    }
    Ok("Backup excluído.".to_string())
}

#[tauri::command]
pub fn savegame_clone_slot(source_path: String, target_slot: u8) -> Result<String, String> {
    if !(1..=8).contains(&target_slot) {
        return Err("Slot de destino deve ser entre 1 e 8.".to_string());
    }
    let src = PathBuf::from(&source_path);
    let parent = src
        .parent()
        .ok_or_else(|| "Caminho de origem inválido.".to_string())?;
    let target_name = format!("GTASAsf{target_slot}.b");
    let dest = parent.join(&target_name);
    if dest.is_file() {
        let _ = create_backup_internal(&dest, Some("pre_clone"));
    }
    fs::copy(&src, &dest).map_err(|e| format!("Falha ao clonar save para Slot {target_slot}: {e}"))?;
    Ok(format!("Save clonado com sucesso para {target_name}!"))
}

static RADAR_MAP_CACHE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
static HUD_ICONS_CACHE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();

fn collect_modloader_overrides(root: &Path, target_files: &mut HashMap<String, PathBuf>) {
    let ml = root.join("modloader");
    if !ml.is_dir() {
        return;
    }
    let mut stack = vec![ml];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                if let Some(fname) = p.file_name().and_then(|s| s.to_str()) {
                    let low = fname.to_ascii_lowercase();
                    if low == "hud.txd" || (low.starts_with("radar") && low.ends_with(".txd")) {
                        target_files.insert(low, p);
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RadarSourcesInfo {
    pub has_modloader_radar: bool,
    pub modloader_tile_count: usize,
}

#[tauri::command]
pub fn savegame_get_radar_sources(
    cat_state: State<'_, CatalogState>,
) -> Result<RadarSourcesInfo, String> {
    let root_key = current_gta_root(&cat_state)
        .ok_or_else(|| "Pasta do GTA San Andreas não carregada no catálogo.".to_string())?;
    let gta_root = PathBuf::from(&root_key);
    let mut overrides = HashMap::new();
    collect_modloader_overrides(&gta_root, &mut overrides);
    let tile_count = overrides
        .keys()
        .filter(|k| k.starts_with("radar") && k.ends_with(".txd"))
        .count();
    Ok(RadarSourcesInfo {
        has_modloader_radar: tile_count > 0,
        modloader_tile_count: tile_count,
    })
}

/// Stitches all 144 in-game radar chunks (`radar00.txd`..`radar143.txd` in 12×12 grid)
/// from `models/gta3.img` (optionally applying ModLoader overrides when `use_modloader` is true)
/// into a 1536×1536 RGBA buffer: `[width: u32 LE, height: u32 LE, rgba_bytes...]`.
#[tauri::command]
pub fn savegame_get_radar_map_rgba(
    use_modloader: Option<bool>,
    cat_state: State<'_, CatalogState>,
) -> Result<Response, String> {
    let use_ml = use_modloader.unwrap_or(true);
    let root_key = current_gta_root(&cat_state)
        .ok_or_else(|| "Pasta do GTA San Andreas não carregada no catálogo.".to_string())?;
    let gta_root = PathBuf::from(&root_key);
    let cache_key = format!("{root_key}|ml={use_ml}");

    let cache = RADAR_MAP_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&cache_key) {
            return Ok(Response::new(hit.clone()));
        }
    }

    let mut overrides = HashMap::new();
    if use_ml {
        collect_modloader_overrides(&gta_root, &mut overrides);
    }

    let img_path = gta_root.join("models").join("gta3.img");
    let archive = ImgArchive::open(&img_path)
        .map_err(|e| format!("Falha ao abrir models/gta3.img: {e}"))?;

    let mut entry_map: HashMap<String, usize> = HashMap::new();
    for (idx, e) in archive.entries.iter().enumerate() {
        let low = e.name.to_ascii_lowercase();
        if low.starts_with("radar") && low.ends_with(".txd") {
            entry_map.insert(low, idx);
        }
    }

    const TILE_SZ: usize = 128;
    const GRID: usize = 12;
    const FULL_W: usize = TILE_SZ * GRID; // 1536
    const FULL_H: usize = TILE_SZ * GRID; // 1536

    let mut out = vec![0u8; 8 + FULL_W * FULL_H * 4];
    out[0..4].copy_from_slice(&(FULL_W as u32).to_le_bytes());
    out[4..8].copy_from_slice(&(FULL_H as u32).to_le_bytes());
    // Fill ocean blue fallback (#46688a) in case any tile is missing
    for px in out[8..].chunks_exact_mut(4) {
        px[0] = 70;
        px[1] = 104;
        px[2] = 138;
        px[3] = 255;
    }

    for tile_idx in 0..144usize {
        let fname = format!("radar{tile_idx:02}.txd");
        let raw_opt = if let Some(ov_path) = overrides.get(&fname) {
            fs::read(ov_path).ok()
        } else if let Some(&img_idx) = entry_map.get(&fname) {
            archive.read_entry_bytes(img_idx).ok()
        } else {
            None
        };
        let Some(raw) = raw_opt else { continue };
        let Ok(dict) = TexDictionary::from_bytes(
            &raw,
            TxdReadOptions {
                tolerant_block_lengths: true,
            },
        ) else {
            continue;
        };
        let Some(tex) = dict.textures.first() else { continue };
        let Some(mip) = tex.mipmaps.first() else { continue };
        let tile_rgba = if mip.width as usize == TILE_SZ && mip.height as usize == TILE_SZ {
            mip.rgba.clone()
        } else {
            let Ok(resized) =
                resize_rgba(&mip.rgba, mip.width, mip.height, TILE_SZ as u32, TILE_SZ as u32)
            else {
                continue;
            };
            resized
        };

        let col = tile_idx % GRID;
        let row = tile_idx / GRID;
        let dst_x = col * TILE_SZ;
        let dst_y = row * TILE_SZ;
        for y in 0..TILE_SZ {
            let src_off = y * TILE_SZ * 4;
            let dst_off = 8 + ((dst_y + y) * FULL_W + dst_x) * 4;
            if src_off + TILE_SZ * 4 <= tile_rgba.len() && dst_off + TILE_SZ * 4 <= out.len() {
                out[dst_off..dst_off + TILE_SZ * 4]
                    .copy_from_slice(&tile_rgba[src_off..src_off + TILE_SZ * 4]);
            }
        }
    }

    if let Ok(mut guard) = cache.lock() {
        guard.insert(cache_key, out.clone());
    }
    Ok(Response::new(out))
}

/// Extracts all `radar_*` mission/blip icons from `models/hud.txd` (respecting ModLoader overrides)
/// as a packed binary buffer:
/// `[count: u32 LE, repeated: (name_len: u16 LE, name_utf8, w: u16 LE, h: u16 LE, rgba: w*h*4)]`.
#[tauri::command]
pub fn savegame_get_hud_icons_rgba(cat_state: State<'_, CatalogState>) -> Result<Response, String> {
    let root_key = current_gta_root(&cat_state)
        .ok_or_else(|| "Pasta do GTA San Andreas não carregada no catálogo.".to_string())?;
    let gta_root = PathBuf::from(&root_key);

    let cache = HUD_ICONS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&root_key) {
            return Ok(Response::new(hit.clone()));
        }
    }

    let mut overrides = HashMap::new();
    collect_modloader_overrides(&gta_root, &mut overrides);

    let hud_path = overrides
        .get("hud.txd")
        .cloned()
        .unwrap_or_else(|| gta_root.join("models").join("hud.txd"));

    let raw = fs::read(&hud_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", hud_path.display()))?;
    let dict = TexDictionary::from_bytes(
        &raw,
        TxdReadOptions {
            tolerant_block_lengths: true,
        },
    )
    .map_err(|e| format!("Falha ao decodificar hud.txd: {e}"))?;

    let mut items: Vec<(String, u16, u16, Vec<u8>)> = Vec::new();
    for tex in &dict.textures {
        let low = tex.name.to_ascii_lowercase();
        if !low.starts_with("radar_") {
            continue;
        }
        let Some(mip) = tex.mipmaps.first() else { continue };
        let w = mip.width.min(64) as u16;
        let h = mip.height.min(64) as u16;
        let rgba = if mip.width as u16 == w && mip.height as u16 == h {
            mip.rgba.clone()
        } else {
            let Ok(resized) = resize_rgba(&mip.rgba, mip.width, mip.height, w as u32, h as u32)
            else {
                continue;
            };
            resized
        };
        items.push((low, w, h, rgba));
    }

    let mut out = Vec::with_capacity(64 * 1024);
    out.extend_from_slice(&(items.len() as u32).to_le_bytes());
    for (name, w, h, rgba) in items {
        let nb = name.as_bytes();
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(&rgba);
    }

    if let Ok(mut guard) = cache.lock() {
        guard.insert(root_key, out.clone());
    }
    Ok(Response::new(out))
}

fn load_veh_mod_id_map(gta_root: &Path) -> HashMap<String, u16> {
    let mut map = HashMap::new();
    let ide_path = gta_root
        .join("data")
        .join("maps")
        .join("veh_mods")
        .join("veh_mods.ide");
    let Ok(txt) = fs::read_to_string(&ide_path) else {
        return map;
    };
    let mut in_objs = false;
    for line in txt.lines() {
        let t = line.trim();
        if t.eq_ignore_ascii_case("objs") {
            in_objs = true;
            continue;
        }
        if t.eq_ignore_ascii_case("end") {
            in_objs = false;
            continue;
        }
        if !in_objs || t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mut parts = t.split(',').map(|s| s.trim());
        let Some(id_str) = parts.next() else { continue };
        let Some(model_name) = parts.next() else { continue };
        if let Ok(id) = id_str.parse::<u16>() {
            map.insert(model_name.to_ascii_lowercase(), id);
        }
    }
    map
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct PutGarageCarRequest {
    pub file_path: String,
    pub garage_index: usize,
    pub slot_in_garage: usize,
    pub model_id: u16,
    pub color1: u8,
    pub color2: u8,
    pub color3: u8,
    pub color4: u8,
    pub mod_names: Vec<String>,
    pub nitros: u8,
    pub hydraulics: bool,
    pub bulletproof: bool,
    pub fireproof: bool,
    pub explosion_proof: bool,
    pub collision_proof: bool,
    pub radio: u8,
    pub paintjob: u8,
    pub auto_backup: bool,
}

/// Inserts or replaces a customized vehicle from the 3D Garage directly into a safehouse garage
/// slot inside a GTA SA `.b` savegame, resolving `carmods` part names via `veh_mods.ide`.
#[tauri::command]
pub fn savegame_put_garage_car(
    req: PutGarageCarRequest,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let p = PathBuf::from(&req.file_path);
    let orig = fs::read(&p).map_err(|e| format!("Falha ao ler savegame: {e}"))?;

    let mut mods = [0xFFFFu16; 15];
    let mut resolved_mods = 0usize;
    if !req.mod_names.is_empty() {
        if let Some(root_str) = current_gta_root(&cat_state) {
            let id_map = load_veh_mod_id_map(&PathBuf::from(root_str));
            for name in &req.mod_names {
                if resolved_mods >= 15 {
                    break;
                }
                if let Some(&id) = id_map.get(&name.to_ascii_lowercase()) {
                    mods[resolved_mods] = id;
                    resolved_mods += 1;
                }
            }
        }
    }

    let backup_msg = if req.auto_backup {
        let bp = create_backup_internal(&p, Some("garage3d"))?;
        format!(
            " (backup salvo em {})",
            bp.file_name().and_then(|s| s.to_str()).unwrap_or("backup")
        )
    } else {
        String::new()
    };

    let patched = upsert_garage_car_bytes(
        &orig,
        req.garage_index,
        req.slot_in_garage,
        req.model_id,
        req.color1,
        req.color2,
        req.color3,
        req.color4,
        &mods,
        req.nitros,
        req.hydraulics,
        req.bulletproof,
        req.fireproof,
        req.explosion_proof,
        req.collision_proof,
        req.radio,
        req.paintjob,
    )?;

    fs::write(&p, &patched).map_err(|e| format!("Falha ao gravar savegame: {e}"))?;

    let gname = garage_names_list()
        .get(req.garage_index)
        .copied()
        .unwrap_or("Garagem");
    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("save.b");
    Ok(format!(
        "Veículo ID {} salvo em '{}' (Vaga #{}) no save '{}' com {} peça(s) de tuning e checksum recalculado!{}",
        req.model_id,
        gname,
        req.slot_in_garage + 1,
        fname,
        resolved_mods,
        backup_msg
    ))
}
