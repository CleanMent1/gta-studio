//! Savegame (`.b`) management, editing, safehouse relocation, garage car insertion,
//! backup/restore, and 100% completion reporting for both Tauri and the MCP server.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gta_formats::{
    garage_names_list, parse_savegame, patch_savegame_bytes, upsert_garage_car_bytes,
    SaveGameData, SaveGameSummary,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::workspace::EngineSession;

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

#[derive(Debug, Clone, Serialize)]
pub struct SafehouseInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub city: &'static str,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Save disk position (PICKUPSAVE in main.scm) inside the house interior; CJ spawns here.
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub spawn_z: f32,
    pub interior: u32,
}

pub const SAFEHOUSES: &[SafehouseInfo] = &[
    SafehouseInfo { id: "johnson", name: "Johnson House (Grove Street)", city: "Los Santos", x: 2495.3, y: -1690.2, z: 13.8, spawn_x: 2495.53, spawn_y: -1711.88, spawn_z: 1014.24, interior: 3 },
    SafehouseInfo { id: "madddogg", name: "Mansão do Madd Dogg (Mulholland)", city: "Los Santos", x: 1255.9, y: -785.3, z: 91.0, spawn_x: 1263.05, spawn_y: -773.67, spawn_z: 1091.39, interior: 5 },
    SafehouseInfo { id: "willowfield", name: "Willowfield", city: "Los Santos", x: 2483.4, y: -1999.2, z: 12.9, spawn_x: 2278.14, spawn_y: -1139.58, spawn_z: 1050.4, interior: 11 },
    SafehouseInfo { id: "jefferson", name: "Jefferson", city: "Los Santos", x: 2111.2, y: -1281.2, z: 24.8, spawn_x: 2278.14, spawn_y: -1139.58, spawn_z: 1050.4, interior: 11 },
    SafehouseInfo { id: "elcorona", name: "El Corona", city: "Los Santos", x: 1684.8, y: -2102.0, z: 12.9, spawn_x: 2367.19, spawn_y: -1121.52, spawn_z: 1050.38, interior: 8 },
    SafehouseInfo { id: "verona", name: "Verona Beach", city: "Los Santos", x: 893.7, y: -1637.5, z: 14.0, spawn_x: 2367.19, spawn_y: -1121.52, spawn_z: 1050.38, interior: 8 },
    SafehouseInfo { id: "santamaria", name: "Santa Maria Beach", city: "Los Santos", x: 315.8, y: -1773.9, z: 3.6, spawn_x: 2367.19, spawn_y: -1121.52, spawn_z: 1050.38, interior: 8 },
    SafehouseInfo { id: "mulholland", name: "Mulholland Safehouse", city: "Los Santos", x: 1333.3, y: -628.9, z: 108.3, spawn_x: 2186.01, spawn_y: -1203.83, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "palomino", name: "Palomino Creek", city: "Red County", x: 2237.6, y: 160.4, z: 26.6, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "dillimore", name: "Dillimore", city: "Red County", x: 794.0, y: -514.3, z: 16.6, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "blueberry", name: "Blueberry", city: "Red County", x: 206.2, y: -109.4, z: 4.4, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "whetstone", name: "Whetstone (Trailer)", city: "Whetstone", x: -1438.7, y: -1542.6, z: 100.7, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "angelpine", name: "Angel Pine", city: "Whetstone", x: -2079.9, y: -2309.6, z: 29.7, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "doherty", name: "Garagem Doherty", city: "San Fierro", x: -2028.0, y: 156.5, z: 29.0, spawn_x: -2026.48, spawn_y: 156.8, spawn_z: 28.54, interior: 0 },
    SafehouseInfo { id: "hashbury", name: "Hashbury", city: "San Fierro", x: -2455.4, y: -135.9, z: 25.2, spawn_x: 2249.4, spawn_y: -1209.45, spawn_z: 1048.52, interior: 10 },
    SafehouseInfo { id: "vankhoff", name: "Vank Hoff in the Park", city: "San Fierro", x: -2424.9, y: 337.4, z: 36.0, spawn_x: 2233.02, spawn_y: -1105.72, spawn_z: 1050.39, interior: 5 },
    SafehouseInfo { id: "paradiso", name: "Paradiso", city: "San Fierro", x: -2700.3, y: 818.7, z: 49.0, spawn_x: 2313.37, spawn_y: -1208.74, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "chinatown", name: "Chinatown", city: "San Fierro", x: -2214.1, y: 725.0, z: 48.4, spawn_x: 2313.37, spawn_y: -1208.74, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "calton", name: "Calton Heights", city: "San Fierro", x: -2103.8, y: 901.7, z: 75.7, spawn_x: 2186.01, spawn_y: -1203.83, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "verdant", name: "Verdant Meadows", city: "Bone County", x: 416.5, y: 2536.0, z: 16.6, spawn_x: 416.95, spawn_y: 2538.81, spawn_z: 9.51, interior: 0 },
    SafehouseInfo { id: "elquebrados", name: "El Quebrados", city: "Tierra Robada", x: -1534.1, y: 2650.5, z: 54.9, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "lasbarrancas", name: "Las Barrancas", city: "Tierra Robada", x: -1046.5, y: 1552.6, z: 32.1, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "fortcarson", name: "Fort Carson", city: "Bone County", x: -366.4, y: 1166.5, z: 18.9, spawn_x: 2342.87, spawn_y: -1063.94, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "fourdragons", name: "Cassino Four Dragons", city: "Las Venturas", x: 2022.5, y: 1007.5, z: 10.9, spawn_x: 2024.56, spawn_y: 996.47, spawn_z: 10.32, interior: 0 },
    SafehouseInfo { id: "rockshore", name: "Rockshore West", city: "Las Venturas", x: 2446.1, y: 689.8, z: 10.5, spawn_x: 2367.19, spawn_y: -1121.52, spawn_z: 1050.38, interior: 8 },
    SafehouseInfo { id: "camelstoe", name: "The Camel's Toe", city: "Las Venturas", x: 2236.0, y: 1284.9, z: 9.8, spawn_x: 2205.38, spawn_y: -1074.59, spawn_z: 1049.98, interior: 1 },
    SafehouseInfo { id: "pirates", name: "Pirates in Men's Pants", city: "Las Venturas", x: 1968.1, y: 1622.4, z: 11.9, spawn_x: 2244.53, spawn_y: -1077.66, spawn_z: 1048.52, interior: 2 },
    SafehouseInfo { id: "clownspocket", name: "The Clown's Pocket", city: "Las Venturas", x: 2222.9, y: 1837.9, z: 10.0, spawn_x: 2205.38, spawn_y: -1074.59, spawn_z: 1049.98, interior: 1 },
    SafehouseInfo { id: "oldventuras", name: "Old Venturas Strip", city: "Las Venturas", x: 2370.1, y: 2164.1, z: 9.9, spawn_x: 2244.53, spawn_y: -1077.66, spawn_z: 1048.52, interior: 2 },
    SafehouseInfo { id: "creek", name: "Creek", city: "Las Venturas", x: 2818.9, y: 2148.6, z: 9.9, spawn_x: 2313.37, spawn_y: -1208.74, spawn_z: 1048.52, interior: 6 },
    SafehouseInfo { id: "redsandswest", name: "Redsands West", city: "Las Venturas", x: 1405.9, y: 1897.1, z: 10.6, spawn_x: 2367.19, spawn_y: -1121.52, spawn_z: 1050.38, interior: 8 },
    SafehouseInfo { id: "whitewood", name: "Whitewood Estates", city: "Las Venturas", x: 926.0, y: 2006.4, z: 10.5, spawn_x: 2367.19, spawn_y: -1121.52, spawn_z: 1050.38, interior: 8 },
    SafehouseInfo { id: "pricklepine", name: "Prickle Pine", city: "Las Venturas", x: 1277.4, y: 2522.5, z: 10.0, spawn_x: 2320.1, spawn_y: -1009.12, spawn_z: 1049.72, interior: 9 },
];

pub fn default_user_files_dir() -> PathBuf {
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
    let rest = low.strip_prefix("gtasasf")?;
    let num_str = rest.strip_suffix(".b")?;
    let n = num_str.parse::<u8>().ok()?;
    (1..=8).contains(&n).then_some(n)
}

fn file_modified_epoch(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn count_backups_for(dir: &Path, file_name: &str) -> usize {
    let bdir = dir.join(BACKUPS_SUBDIR);
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name)
        .to_ascii_lowercase();
    let prefix = format!("{stem}_");
    let Ok(rd) = fs::read_dir(&bdir) else { return 0 };
    rd.flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            n.starts_with(&prefix) && n.ends_with(".b")
        })
        .count()
}

fn create_backup_internal(file_path: &Path, label: Option<&str>) -> Result<PathBuf, String> {
    if !file_path.is_file() {
        return Err(format!("Savegame não encontrado: {}", file_path.display()));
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
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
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

/// Resolves a save path from either an explicit file path or a slot/filename like `"GTASAsf1.b"` / `"1"`.
pub fn resolve_save_path(file_or_slot: &str, dir_path: Option<&str>) -> PathBuf {
    let trimmed = file_or_slot.trim();
    let candidate = PathBuf::from(trimmed);
    if candidate.is_file() || trimmed.contains('\\') || trimmed.contains('/') {
        return candidate;
    }
    let base = dir_path
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_user_files_dir);
    if let Ok(slot) = trimmed.parse::<u8>() {
        if (1..=8).contains(&slot) {
            return base.join(format!("GTASAsf{slot}.b"));
        }
    }
    base.join(trimmed)
}

pub fn savegame_list(dir_path: Option<&str>) -> Result<SaveDirListing, String> {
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
        let Ok(bytes) = fs::read(&p) else { continue };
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

pub fn savegame_load(file_or_slot: &str, dir_path: Option<&str>) -> Result<SaveGameData, String> {
    let p = resolve_save_path(file_or_slot, dir_path);
    let fname = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("save.b")
        .to_string();
    let bytes = fs::read(&p).map_err(|e| format!("Falha ao ler savegame '{}': {e}", p.display()))?;
    parse_savegame(&bytes, &p.display().to_string(), &fname)
}

pub fn find_safehouse(query: &str) -> Option<&'static SafehouseInfo> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return None;
    }
    SAFEHOUSES
        .iter()
        .find(|s| s.id.eq_ignore_ascii_case(&q))
        .or_else(|| {
            SAFEHOUSES
                .iter()
                .find(|s| s.name.to_ascii_lowercase().contains(&q))
        })
}

fn gta_uppercase_crc32(input: &str) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for b in input.trim().bytes() {
        crc ^= u32::from(b.to_ascii_uppercase());
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc
}

pub fn savegame_edit(
    file_or_slot: &str,
    dir_path: Option<&str>,
    patch: &Value,
    auto_backup: bool,
) -> Result<Value, String> {
    let p = resolve_save_path(file_or_slot, dir_path);
    let fname = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("save.b")
        .to_string();
    let orig = fs::read(&p).map_err(|e| format!("Falha ao ler savegame '{}': {e}", p.display()))?;
    let mut data = parse_savegame(&orig, &p.display().to_string(), &fname)?;

    let mut applied = Vec::<String>::new();
    if let Some(obj) = patch.as_object() {
        if let Some(v) = obj.get("save_name").and_then(|x| x.as_str()) {
            data.save_name = v.to_string();
            applied.push("save_name".into());
        }
        if let Some(v) = obj.get("money").and_then(|x| x.as_i64()) {
            data.money = v as i32;
            data.money_on_screen = v as i32;
            applied.push("money".into());
        }
        if let Some(v) = obj.get("health").and_then(|x| x.as_f64()) {
            data.health = v as f32;
            applied.push("health".into());
        }
        if let Some(v) = obj.get("armor").and_then(|x| x.as_f64()) {
            data.armor = v as f32;
            applied.push("armor".into());
        }
        if let Some(v) = obj.get("fighting_style").and_then(|x| x.as_u64()) {
            data.fighting_style = v as u8;
            data.allowed_attack_moves = 0x0F;
            applied.push("fighting_style".into());
        }
        if let Some(sh_q) = obj.get("safehouse").and_then(|x| x.as_str()) {
            let sh = find_safehouse(sh_q).ok_or_else(|| {
                format!(
                    "Casa/safehouse '{}' não encontrada. Use ids como: johnson, madddogg, doherty, verdant, fourdragons, mulholland, pricklepine.",
                    sh_q
                )
            })?;
            data.pos_x = sh.spawn_x;
            data.pos_y = sh.spawn_y;
            data.pos_z = sh.spawn_z;
            data.interior_id = sh.interior;
            applied.push(format!("safehouse({})", sh.name));
        }
        if let Some(v) = obj.get("pos_x").and_then(|x| x.as_f64()) {
            data.pos_x = v as f32;
            applied.push("pos_x".into());
        }
        if let Some(v) = obj.get("pos_y").and_then(|x| x.as_f64()) {
            data.pos_y = v as f32;
            applied.push("pos_y".into());
        }
        if let Some(v) = obj.get("pos_z").and_then(|x| x.as_f64()) {
            data.pos_z = v as f32;
            applied.push("pos_z".into());
        }
        if let Some(v) = obj.get("interior_id").and_then(|x| x.as_u64()) {
            data.interior_id = v as u32;
            applied.push("interior_id".into());
        }
        if let Some(v) = obj.get("game_hour").and_then(|x| x.as_u64()) {
            data.game_hour = (v as u8).min(23);
            applied.push("game_hour".into());
        }
        if let Some(v) = obj.get("game_minute").and_then(|x| x.as_u64()) {
            data.game_minute = (v as u8).min(59);
            applied.push("game_minute".into());
        }
        if let Some(v) = obj.get("game_weekday").and_then(|x| x.as_u64()) {
            data.game_weekday = (v as u8).min(6);
            applied.push("game_weekday".into());
        }
        if let Some(v) = obj.get("old_weather").and_then(|x| x.as_i64()) {
            data.old_weather = (v as i16).clamp(0, 22);
            applied.push("old_weather".into());
        }
        if let Some(v) = obj.get("new_weather").and_then(|x| x.as_i64()) {
            data.new_weather = (v as i16).clamp(0, 22);
            applied.push("new_weather".into());
        }
        if let Some(v) = obj.get("forced_weather").and_then(|x| x.as_i64()) {
            data.forced_weather = (v as i16).clamp(-1, 22);
            applied.push("forced_weather".into());
        }
        if let Some(v) = obj.get("max_wanted_level").and_then(|x| x.as_u64()) {
            data.max_wanted_level = (v as u32).min(6);
            applied.push("max_wanted_level".into());
        }
        if let Some(v) = obj.get("cheated").and_then(|x| x.as_bool()) {
            data.cheated = v;
            applied.push("cheated".into());
        }
        if let Some(v) = obj.get("riot_mode").and_then(|x| x.as_bool()) {
            data.riot_mode = v;
            applied.push("riot_mode".into());
        }
        if let Some(v) = obj.get("lose_stuff_wasted").and_then(|x| x.as_bool()) {
            data.lose_stuff_wasted = v;
            applied.push("lose_stuff_wasted".into());
        }
        if let Some(v) = obj.get("lose_stuff_busted").and_then(|x| x.as_bool()) {
            data.lose_stuff_busted = v;
            applied.push("lose_stuff_busted".into());
        }
        if let Some(v) = obj.get("infinite_run").and_then(|x| x.as_bool()) {
            data.infinite_run = v;
            applied.push("infinite_run".into());
        }
        if let Some(v) = obj.get("fast_reload").and_then(|x| x.as_bool()) {
            data.fast_reload = v;
            applied.push("fast_reload".into());
        }
        if let Some(v) = obj.get("fireproof").and_then(|x| x.as_bool()) {
            data.fireproof = v;
            applied.push("fireproof".into());
        }
        if let Some(v) = obj.get("taxi_nitro").and_then(|x| x.as_bool()) {
            data.taxi_nitro = v;
            applied.push("taxi_nitro".into());
        }
        if let Some(v) = obj.get("pimp_bonus").and_then(|x| x.as_bool()) {
            data.pimp_bonus = v;
            applied.push("pimp_bonus".into());
        }
        if let Some(v) = obj.get("max_health_cap").and_then(|x| x.as_u64()) {
            data.max_health_cap = v.min(255) as u8;
            applied.push("max_health_cap".into());
        }
        if let Some(v) = obj.get("max_armor_cap").and_then(|x| x.as_u64()) {
            data.max_armor_cap = v.min(255) as u8;
            applied.push("max_armor_cap".into());
        }
        if let Some(st) = obj.get("stats").and_then(|x| x.as_object()) {
            if let Some(v) = st.get("fat").and_then(|x| x.as_f64()) { data.stats.fat = v as f32; }
            if let Some(v) = st.get("stamina").and_then(|x| x.as_f64()) { data.stats.stamina = v as f32; }
            if let Some(v) = st.get("muscle").and_then(|x| x.as_f64()) { data.stats.muscle = v as f32; }
            if let Some(v) = st.get("respect").and_then(|x| x.as_f64()) { data.stats.respect = v as f32; }
            if let Some(v) = st.get("sex_appeal").and_then(|x| x.as_f64()) { data.stats.sex_appeal = v as f32; }
            if let Some(v) = st.get("driving_skill").and_then(|x| x.as_i64()) { data.stats.driving_skill = v as i32; }
            if let Some(v) = st.get("flying_skill").and_then(|x| x.as_i64()) { data.stats.flying_skill = v as i32; }
            if let Some(v) = st.get("bike_skill").and_then(|x| x.as_i64()) { data.stats.bike_skill = v as i32; }
            if let Some(v) = st.get("cycling_skill").and_then(|x| x.as_i64()) { data.stats.cycling_skill = v as i32; }
            if let Some(v) = st.get("lung_capacity").and_then(|x| x.as_i64()) { data.stats.lung_capacity = v as i32; }
            if let Some(v) = st.get("luck").and_then(|x| x.as_i64()) { data.stats.luck = v as i32; }
            if let Some(v) = st.get("gf_denise").and_then(|x| x.as_i64()) { data.stats.gf_denise = v as i32; }
            if let Some(v) = st.get("gf_michelle").and_then(|x| x.as_i64()) { data.stats.gf_michelle = v as i32; }
            if let Some(v) = st.get("gf_helena").and_then(|x| x.as_i64()) { data.stats.gf_helena = v as i32; }
            if let Some(v) = st.get("gf_barbara").and_then(|x| x.as_i64()) { data.stats.gf_barbara = v as i32; }
            if let Some(v) = st.get("gf_katie").and_then(|x| x.as_i64()) { data.stats.gf_katie = v as i32; }
            if let Some(v) = st.get("gf_millie").and_then(|x| x.as_i64()) { data.stats.gf_millie = v as i32; }
            applied.push("stats".into());
        }
        if let Some(rf) = obj.get("raw_float_stats").and_then(|x| x.as_object()) {
            if data.raw_float_stats.len() < 82 {
                data.raw_float_stats.resize(82, 0.0);
            }
            for (k, val) in rf {
                if let (Ok(id), Some(f)) = (k.parse::<usize>(), val.as_f64()) {
                    if id < 82 {
                        let fv = f as f32;
                        data.raw_float_stats[id] = fv;
                        match id {
                            21 => data.stats.fat = fv,
                            22 => data.stats.stamina = fv,
                            23 => data.stats.muscle = fv,
                            24 => data.stats.max_health_stat = fv,
                            25 => data.stats.sex_appeal = fv,
                            68 => data.stats.respect = fv,
                            69 => data.stats.weapon_pistol = fv,
                            70 => data.stats.weapon_silenced = fv,
                            71 => data.stats.weapon_deagle = fv,
                            72 => data.stats.weapon_shotgun = fv,
                            73 => data.stats.weapon_sawnoff = fv,
                            74 => data.stats.weapon_spas12 = fv,
                            75 => data.stats.weapon_uzi = fv,
                            76 => data.stats.weapon_mp5 = fv,
                            77 => data.stats.weapon_ak47 = fv,
                            78 => data.stats.weapon_m4 = fv,
                            79 => data.stats.weapon_rifle = fv,
                            _ => {}
                        }
                    }
                }
            }
            applied.push("raw_float_stats".into());
        }
        if let Some(ri) = obj.get("raw_int_stats").and_then(|x| x.as_object()) {
            if data.raw_int_stats.len() < 218 {
                data.raw_int_stats.resize(218, 0);
            }
            for (k, val) in ri {
                if let (Ok(id), Some(iv)) = (k.parse::<usize>(), val.as_i64()) {
                    if (120..338).contains(&id) {
                        let v32 = iv as i32;
                        data.raw_int_stats[id - 120] = v32;
                        match id {
                            160 => data.stats.driving_skill = v32,
                            223 => data.stats.flying_skill = v32,
                            225 => data.stats.lung_capacity = v32,
                            229 => data.stats.bike_skill = v32,
                            230 => data.stats.cycling_skill = v32,
                            231 => data.stats.luck = v32,
                            252 => data.stats.gf_denise = v32,
                            253 => data.stats.gf_michelle = v32,
                            254 => data.stats.gf_helena = v32,
                            255 => data.stats.gf_barbara = v32,
                            256 => data.stats.gf_katie = v32,
                            257 => data.stats.gf_millie = v32,
                            _ => {}
                        }
                    }
                }
            }
            applied.push("raw_int_stats".into());
        }
        if let Some(cl) = obj.get("clothes").and_then(|x| x.as_object()) {
            if let Some(arr) = cl.get("model_keys").and_then(|x| x.as_array()) {
                for (i, v) in arr.iter().take(10).enumerate() {
                    if let Some(n) = v.as_u64() {
                        data.clothes.model_keys[i] = n as u32;
                    }
                }
            }
            if let Some(arr) = cl.get("texture_keys").and_then(|x| x.as_array()) {
                for (i, v) in arr.iter().take(18).enumerate() {
                    if let Some(n) = v.as_u64() {
                        data.clothes.texture_keys[i] = n as u32;
                    }
                }
            }
            if let Some(items) = cl.get("items").and_then(|x| x.as_array()) {
                for item in items {
                    let Some(slot) = item.get("slot").and_then(|x| x.as_u64()).map(|n| n as usize) else {
                        continue;
                    };
                    if slot >= 18 {
                        continue;
                    }
                    if item.get("clear").and_then(|x| x.as_bool()).unwrap_or(false) {
                        data.clothes.texture_keys[slot] = 0;
                        if slot < 10 {
                            data.clothes.model_keys[slot] = 0;
                        }
                        continue;
                    }
                    if let Some(tex) = item.get("texture").and_then(|x| x.as_str()) {
                        data.clothes.texture_keys[slot] = if tex.trim().is_empty() {
                            0
                        } else {
                            gta_uppercase_crc32(tex)
                        };
                    }
                    if slot < 10 {
                        if let Some(mdl) = item.get("model").and_then(|x| x.as_str()) {
                            data.clothes.model_keys[slot] = if mdl.trim().is_empty() {
                                0
                            } else {
                                gta_uppercase_crc32(mdl)
                            };
                        }
                    }
                }
            }
            applied.push("clothes".into());
        }
        if let Some(gz) = obj.get("gang_zones").and_then(|x| x.as_object()) {
            if gz
                .get("conquer_los_santos_grove")
                .and_then(|x| x.as_bool())
                .unwrap_or(false)
            {
                for z in &mut data.gang_zones {
                    let is_ls_gang = z.x1 >= 0
                        && z.y2 <= -650
                        && z.gang_density.iter().any(|&d| d > 0);
                    if is_ls_gang {
                        z.gang_density = [0, 40, 0, 0, 0, 0, 0, 0, 0, 0];
                    }
                }
                applied.push("gang_zones(conquer_los_santos_grove)".into());
            }
            if let Some(zlist) = gz.get("zones").and_then(|x| x.as_array()) {
                for zpatch in zlist {
                    let Some(dens_arr) = zpatch.get("gang_density").and_then(|x| x.as_array()) else {
                        continue;
                    };
                    let mut dens = [0u8; 10];
                    for (i, v) in dens_arr.iter().take(10).enumerate() {
                        dens[i] = v.as_u64().unwrap_or(0).min(255) as u8;
                    }
                    if let Some(zidx) = zpatch.get("zone_index").and_then(|x| x.as_u64()) {
                        if let Some(z) = data.gang_zones.iter_mut().find(|z| z.zone_index == zidx as usize) {
                            z.gang_density = dens;
                        }
                    } else if let Some(zname) = zpatch.get("name").and_then(|x| x.as_str()) {
                        for z in data.gang_zones.iter_mut().filter(|z| {
                            z.name.eq_ignore_ascii_case(zname) || z.label.eq_ignore_ascii_case(zname)
                        }) {
                            z.gang_density = dens;
                        }
                    }
                }
                applied.push("gang_zones(zones)".into());
            }
        }
        // === 12 Advanced Blocks (beyond Ryosuke839) ===
        if let Some(v) = obj.get("free_resprays").and_then(|x| x.as_bool()) {
            data.free_resprays = v;
            applied.push("free_resprays".into());
        }
        if let Some(v) = obj.get("free_bombs").and_then(|x| x.as_bool()) {
            data.free_bombs = v;
            applied.push("free_bombs".into());
        }
        if obj.get("reveal_full_map").and_then(|x| x.as_bool()).unwrap_or(false) {
            data.map_zones_visited = vec![1u8; 100];
            data.map_zones_revealed = 100;
            applied.push("reveal_full_map".into());
        }
        if obj.get("no_cops_all_zones").and_then(|x| x.as_bool()).unwrap_or(false) {
            for z in &mut data.gang_zones {
                z.flags |= 0x40;
            }
            applied.push("no_cops_all_zones".into());
        }
        if obj.get("unlock_all_wardrobe").and_then(|x| x.as_bool()).unwrap_or(false) {
            for b in &mut data.bought_items {
                *b = true;
            }
            applied.push("unlock_all_wardrobe".into());
        }
        if obj.get("complete_all_stunt_jumps").and_then(|x| x.as_bool()).unwrap_or(false) {
            for s in &mut data.stunt_jumps {
                s.done = true;
                s.found = true;
            }
            applied.push("complete_all_stunt_jumps".into());
        }
        if obj.get("unlock_all_interiors").and_then(|x| x.as_bool()).unwrap_or(false) {
            for e in &mut data.entry_exits {
                e.unlocked = true;
            }
            applied.push("unlock_all_interiors".into());
        }
        if obj.get("unlock_all_bridges").and_then(|x| x.as_bool()).unwrap_or(false) {
            data.script_vars_editable.insert("112".to_string(), 2);
            applied.push("unlock_all_bridges".into());
        }
        if obj.get("fix_gym_glitch").and_then(|x| x.as_bool()).unwrap_or(false) {
            data.script_vars_editable.insert("1067".to_string(), 0);
            data.script_vars_editable.insert("1068".to_string(), 0);
            applied.push("fix_gym_glitch".into());
        }
        if let Some(gw_arr) = obj.get("gang_weapons").and_then(|x| x.as_array()) {
            for item in gw_arr {
                let Some(gi) = item.get("gang_index").and_then(|x| x.as_u64()).map(|n| n as usize) else {
                    continue;
                };
                if let Some(g) = data.gang_weapons.iter_mut().find(|g| g.gang_index == gi) {
                    if let Some(w1) = item.get("weapon1").and_then(|x| x.as_i64()) { g.weapon1 = w1 as i32; }
                    if let Some(w2) = item.get("weapon2").and_then(|x| x.as_i64()) { g.weapon2 = w2 as i32; }
                    if let Some(w3) = item.get("weapon3").and_then(|x| x.as_i64()) { g.weapon3 = w3 as i32; }
                }
            }
            applied.push("gang_weapons".into());
        }
        if let Some(pr_arr) = obj.get("ped_relations").and_then(|x| x.as_array()) {
            for item in pr_arr {
                let Some(pt) = item.get("ped_type").and_then(|x| x.as_u64()).map(|n| n as usize) else {
                    continue;
                };
                if let Some(p) = data.ped_relations.iter_mut().find(|p| p.ped_type == pt) {
                    if let Some(v) = item.get("respect").and_then(|x| x.as_u64()) { p.respect = v as u32; }
                    if let Some(v) = item.get("like").and_then(|x| x.as_u64()) { p.like = v as u32; }
                    if let Some(v) = item.get("ignore").and_then(|x| x.as_u64()) { p.ignore = v as u32; }
                    if let Some(v) = item.get("dislike").and_then(|x| x.as_u64()) { p.dislike = v as u32; }
                    if let Some(v) = item.get("hate").and_then(|x| x.as_u64()) { p.hate = v as u32; }
                }
            }
            applied.push("ped_relations".into());
        }
        if let Some(cg_arr) = obj.get("car_generators").and_then(|x| x.as_array()) {
            for item in cg_arr {
                let Some(idx) = item.get("index").and_then(|x| x.as_u64()).map(|n| n as usize) else {
                    continue;
                };
                if let Some(c) = data.car_generators.iter_mut().find(|c| c.index == idx) {
                    if let Some(v) = item.get("model_id").and_then(|x| x.as_u64()) { c.model_id = v as u16; }
                    if let Some(v) = item.get("color1").and_then(|x| x.as_i64()) { c.color1 = v as i8; }
                    if let Some(v) = item.get("color2").and_then(|x| x.as_i64()) { c.color2 = v as i8; }
                    if let Some(v) = item.get("remaining_spawns").and_then(|x| x.as_i64()) { c.remaining_spawns = v as i16; }
                }
            }
            applied.push("car_generators".into());
        }
        if let Some(sv_obj) = obj.get("script_vars").and_then(|x| x.as_object()) {
            for (k, v) in sv_obj {
                if let Some(iv) = v.as_i64() {
                    data.script_vars_editable.insert(k.clone(), iv as i32);
                }
            }
            applied.push("script_vars".into());
        }
        if let Some(vid) = obj.get("version_id").and_then(|x| x.as_u64()) {
            data.version_id = vid as u32;
            applied.push("version_id".into());
        }
        if obj.get("clear_cheated").and_then(|x| x.as_bool()).unwrap_or(false) {
            data.cheated = false;
            if data.raw_int_stats.len() >= 18 {
                data.raw_int_stats[137 - 120] = 0;
            }
            applied.push("clear_cheated".into());
        }
        if obj.get("fix_madd_dogg_glitch").and_then(|x| x.as_bool()).unwrap_or(false) {
            data.pos_x = 1261.1;
            data.pos_y = -785.4;
            data.pos_z = 92.1;
            data.interior_id = 0;
            data.script_vars_editable.insert("1067".to_string(), 0);
            data.script_vars_editable.insert("1068".to_string(), 0);
            applied.push("fix_madd_dogg_glitch".into());
        }
        if obj.get("delete_suspicious_radar_blips").and_then(|x| x.as_bool()).unwrap_or(false) {
            let mut seen: Vec<(u8, f32, f32)> = Vec::new();
            data.radar_blips.retain(|b| {
                let bad_sprite = b.sprite == 0 || b.sprite > 63;
                let bad_pos = b.x.abs() > 3000.0 || b.y.abs() > 3000.0 || (b.x.abs() < 1.0 && b.y.abs() < 1.0);
                let bad_ent = b.entity_handle != 0;
                let is_dup = seen.iter().any(|&(sp, x, y)| sp == b.sprite && (x - b.x).hypot(y - b.y) < 15.0);
                if bad_sprite || bad_pos || bad_ent || is_dup {
                    false
                } else {
                    seen.push((b.sprite, b.x, b.y));
                    true
                }
            });
            applied.push("delete_suspicious_radar_blips".into());
        }
        if let Some(del_arr) = obj.get("delete_radar_blips").and_then(|x| x.as_array()) {
            let to_del: std::collections::HashSet<usize> = del_arr
                .iter()
                .filter_map(|x| x.as_u64().map(|n| n as usize))
                .collect();
            data.radar_blips.retain(|b| !to_del.contains(&b.index));
            applied.push("delete_radar_blips".into());
        }
    }

    let backup_path = if auto_backup {
        Some(create_backup_internal(&p, Some("mcp"))?.display().to_string())
    } else {
        None
    };

    let patched = patch_savegame_bytes(&orig, &data)?;
    fs::write(&p, &patched).map_err(|e| format!("Falha ao gravar savegame: {e}"))?;

    Ok(json!({
        "saved_path": p.display().to_string(),
        "file_name": fname,
        "applied_fields": applied,
        "backup_path": backup_path,
        "checksum_recalculated": true
    }))
}

#[derive(Debug, Clone, Deserialize)]
pub struct PutGarageCarInput {
    pub file_path: String,
    pub garage_index: usize,
    pub slot_in_garage: usize,
    pub model_id: u16,
    #[serde(default)]
    pub color1: u8,
    #[serde(default)]
    pub color2: u8,
    #[serde(default)]
    pub color3: u8,
    #[serde(default)]
    pub color4: u8,
    #[serde(default)]
    pub mod_names: Vec<String>,
    #[serde(default)]
    pub mod_ids: Vec<u16>,
    #[serde(default)]
    pub nitros: u8,
    #[serde(default)]
    pub hydraulics: bool,
    #[serde(default)]
    pub bulletproof: bool,
    #[serde(default)]
    pub fireproof: bool,
    #[serde(default)]
    pub explosion_proof: bool,
    #[serde(default)]
    pub collision_proof: bool,
    #[serde(default = "default_radio")]
    pub radio: u8,
    #[serde(default)]
    pub paintjob: u8,
    #[serde(default = "default_true")]
    pub auto_backup: bool,
}

fn default_radio() -> u8 { 5 }
fn default_true() -> bool { true }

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
        if t.eq_ignore_ascii_case("objs") { in_objs = true; continue; }
        if t.eq_ignore_ascii_case("end") { in_objs = false; continue; }
        if !in_objs || t.is_empty() || t.starts_with('#') { continue; }
        let mut parts = t.split(',').map(|s| s.trim());
        let Some(id_str) = parts.next() else { continue };
        let Some(model_name) = parts.next() else { continue };
        if let Ok(id) = id_str.parse::<u16>() {
            map.insert(model_name.to_ascii_lowercase(), id);
        }
    }
    map
}

pub fn savegame_put_garage_car(
    session: &EngineSession,
    req: &PutGarageCarInput,
) -> Result<Value, String> {
    let p = resolve_save_path(&req.file_path, None);
    let orig = fs::read(&p).map_err(|e| format!("Falha ao ler savegame '{}': {e}", p.display()))?;

    let mut mods = [0xFFFFu16; 15];
    let mut resolved = Vec::new();
    for &mid in &req.mod_ids {
        if resolved.len() >= 15 { break; }
        if mid != 0xFFFF && mid >= 1000 && mid <= 1193 {
            mods[resolved.len()] = mid;
            resolved.push(json!({ "id": mid }));
        }
    }
    if !req.mod_names.is_empty() {
        if let Some(root) = session.gta_root.as_deref() {
            let id_map = load_veh_mod_id_map(root);
            for name in &req.mod_names {
                if resolved.len() >= 15 { break; }
                if let Some(&id) = id_map.get(&name.to_ascii_lowercase()) {
                    mods[resolved.len()] = id;
                    resolved.push(json!({ "name": name, "id": id }));
                }
            }
        }
    }

    let backup_path = if req.auto_backup {
        Some(create_backup_internal(&p, Some("mcp_garage"))?.display().to_string())
    } else {
        None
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

    let garage_name = garage_names_list()
        .get(req.garage_index)
        .copied()
        .unwrap_or("Garagem");

    Ok(json!({
        "saved_path": p.display().to_string(),
        "garage_index": req.garage_index,
        "garage_name": garage_name,
        "slot_in_garage": req.slot_in_garage,
        "model_id": req.model_id,
        "paintjob": req.paintjob,
        "resolved_mods": resolved,
        "backup_path": backup_path
    }))
}

pub fn savegame_delete_garage_car(
    file_or_slot: &str,
    dir_path: Option<&str>,
    garage_index: usize,
    slot_in_garage: usize,
    slot_index_override: Option<usize>,
    auto_backup: bool,
) -> Result<Value, String> {
    let p = resolve_save_path(file_or_slot, dir_path);
    let fname = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("save.b")
        .to_string();
    let orig = fs::read(&p).map_err(|e| format!("Falha ao ler savegame '{}': {e}", p.display()))?;
    let mut data = parse_savegame(&orig, &p.display().to_string(), &fname)?;

    let target_slot = slot_index_override.unwrap_or_else(|| gta_formats::savegame::garage_slot_index(garage_index, slot_in_garage));
    if target_slot >= 80 {
        return Err(format!("slot_index inválido ({target_slot}); deve ser 0..79."));
    }
    let before = data.garage_cars.len();
    let removed_model = data
        .garage_cars
        .iter()
        .find(|c| c.slot_index == target_slot)
        .map(|c| c.model_id);
    data.garage_cars.retain(|c| c.slot_index != target_slot);
    if data.garage_cars.len() == before {
        return Err(format!(
            "Nenhum carro encontrado na vaga global {target_slot} (garagem {}, vaga {}).",
            gta_formats::savegame::garage_slot_parts(target_slot).0,
            gta_formats::savegame::garage_slot_parts(target_slot).1
        ));
    }

    let backup_path = if auto_backup {
        Some(create_backup_internal(&p, Some("mcp_garage_del"))?.display().to_string())
    } else {
        None
    };

    let patched = patch_savegame_bytes(&orig, &data)?;
    fs::write(&p, &patched).map_err(|e| format!("Falha ao gravar savegame: {e}"))?;

    let (g_idx, s_in_g) = gta_formats::savegame::garage_slot_parts(target_slot);
    let garage_name = garage_names_list().get(g_idx).copied().unwrap_or("Garagem");
    Ok(json!({
        "saved_path": p.display().to_string(),
        "deleted_slot_index": target_slot,
        "garage_index": g_idx,
        "garage_name": garage_name,
        "slot_in_garage": s_in_g,
        "removed_model_id": removed_model,
        "backup_path": backup_path,
        "checksum_recalculated": true
    }))
}

pub fn savegame_backup_action(
    action: &str,
    file_or_slot: &str,
    dir_path: Option<&str>,
    label: Option<&str>,
    backup_path: Option<&str>,
    target_slot: Option<u8>,
) -> Result<Value, String> {
    let p = resolve_save_path(file_or_slot, dir_path);
    match action {
        "list" => {
            let parent = p
                .parent()
                .ok_or_else(|| "Caminho inválido.".to_string())?;
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("save.b");
            let bdir = parent.join(BACKUPS_SUBDIR);
            if !bdir.is_dir() {
                return Ok(json!({ "backups": [] }));
            }
            let stem = Path::new(fname)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(fname)
                .to_ascii_lowercase();
            let prefix = format!("{stem}_");
            let mut out = Vec::new();
            if let Ok(rd) = fs::read_dir(&bdir) {
                for entry in rd.flatten() {
                    let bp = entry.path();
                    if !bp.is_file() { continue; }
                    let bname = entry.file_name().to_string_lossy().to_string();
                    let low = bname.to_ascii_lowercase();
                    if !low.starts_with(&prefix) || !low.ends_with(".b") { continue; }
                    let Ok(bytes) = fs::read(&bp) else { continue };
                    let (save_name, money) = match parse_savegame(&bytes, &bp.display().to_string(), &bname) {
                        Ok(parsed) => (parsed.save_name, parsed.money),
                        Err(_) => ("(Desconhecido)".to_string(), 0),
                    };
                    let rest = &bname[prefix.len()..bname.len().saturating_sub(2)];
                    let lbl = rest.split_once('_').map(|(_, l)| l.to_string());
                    out.push(SaveBackupEntry {
                        backup_path: bp.display().to_string(),
                        backup_name: bname,
                        source_file_name: fname.to_string(),
                        label: lbl,
                        save_name,
                        money,
                        file_size: bytes.len(),
                        created_epoch_secs: file_modified_epoch(&bp),
                    });
                }
            }
            out.sort_by(|a, b| b.created_epoch_secs.cmp(&a.created_epoch_secs));
            Ok(json!({ "backups": out }))
        }
        "create" => {
            let dest = create_backup_internal(&p, label)?;
            Ok(json!({ "backup_path": dest.display().to_string() }))
        }
        "restore" => {
            let bp = PathBuf::from(
                backup_path.ok_or_else(|| "Informe 'backup_path' para restaurar.".to_string())?,
            );
            if !bp.is_file() {
                return Err(format!("Backup não encontrado: {}", bp.display()));
            }
            if p.is_file() {
                let _ = create_backup_internal(&p, Some("pre_restore"));
            }
            fs::copy(&bp, &p).map_err(|e| format!("Falha ao restaurar backup: {e}"))?;
            Ok(json!({ "restored_to": p.display().to_string(), "from_backup": bp.display().to_string() }))
        }
        "clone" => {
            let slot = target_slot.ok_or_else(|| "Informe 'target_slot' (1..8) para clonar.".to_string())?;
            if !(1..=8).contains(&slot) {
                return Err("target_slot deve ser entre 1 e 8.".to_string());
            }
            let parent = p.parent().ok_or_else(|| "Caminho inválido.".to_string())?;
            let dest = parent.join(format!("GTASAsf{slot}.b"));
            if dest.is_file() {
                let _ = create_backup_internal(&dest, Some("pre_clone"));
            }
            fs::copy(&p, &dest).map_err(|e| format!("Falha ao clonar save: {e}"))?;
            Ok(json!({ "cloned_to": dest.display().to_string(), "target_slot": slot }))
        }
        other => Err(format!("Ação de backup desconhecida: '{other}'. Use list, create, restore ou clone.")),
    }
}

pub fn savegame_completion_report(
    file_or_slot: &str,
    dir_path: Option<&str>,
    include_pending_coords: bool,
) -> Result<Value, String> {
    let data = savegame_load(file_or_slot, dir_path)?;
    let total = data.stats.total_progress.max(1.0);
    let made = data.stats.progress_made;
    let pct = ((made / total) * 100.0).clamp(0.0, 100.0);

    let comp = &data.completion;
    let count_kind = |k: &str| -> (usize, usize) {
        let mut done = 0usize;
        let mut tot = 0usize;
        for c in &comp.collectibles {
            if c.kind == k {
                tot += 1;
                if c.collected { done += 1; }
            }
        }
        (done, tot)
    };
    let (hs_done, hs_tot) = count_kind("horseshoe");
    let (oy_done, oy_tot) = count_kind("oyster");
    let (sn_done, sn_tot) = count_kind("snapshot");
    let (pr_done, pr_tot) = count_kind("property");

    let mut pending_pickups = Vec::new();
    if include_pending_coords {
        for c in &comp.collectibles {
            if !c.collected {
                pending_pickups.push(json!({
                    "kind": c.kind,
                    "x": c.x,
                    "y": c.y,
                    "z": c.z
                }));
            }
        }
    }

    Ok(json!({
        "file_name": data.file_name,
        "save_name": data.save_name,
        "progress_made": made,
        "total_progress": total,
        "progress_pct": (pct * 10.0).round() / 10.0,
        "collectibles": {
            "tags": { "done": comp.tags_count, "total": 100 },
            "horseshoes": { "done": hs_done, "total": hs_tot },
            "oysters": { "done": oy_done, "total": oy_tot },
            "snapshots": { "done": sn_done, "total": sn_tot },
            "properties": { "owned": pr_done, "total": pr_tot }
        },
        "mission_strand_counters": comp.script_globals,
        "extra_stats": comp.stats_extra,
        "pending_pickups": if include_pending_coords { Value::Array(pending_pickups) } else { Value::Null },
        "safehouses_available": SAFEHOUSES,
        "garages_available": garage_names_list()
    }))
}
