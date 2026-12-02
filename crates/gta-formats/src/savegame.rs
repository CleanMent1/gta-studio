//! GTA San Andreas PC Savegame (`.b`) parser and patch-in-place serializer.
//!
//! Preserves 100% of untouched bytes across all 30+ `BLOCK` segments and recalculates
//! the trailing 32-bit additive checksum automatically on save.

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

const BLOCK_SIG: &[u8; 5] = b"BLOCK";

fn default_forced_weather() -> i16 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveWeaponSlot {
    pub slot: usize,
    pub weapon_id: u32,
    pub state: u32,
    pub ammo_in_clip: u32,
    pub total_ammo: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGarageCar {
    pub slot_index: usize,
    pub garage_index: usize,
    pub garage_name: String,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub model_id: u16,
    pub handling_flags: u32,
    pub flags: u8,
    pub bulletproof: bool,
    pub fireproof: bool,
    pub explosion_proof: bool,
    pub collision_proof: bool,
    pub player_proof: bool,
    pub hydraulics: bool,
    pub mods: [u16; 15],
    pub color1: u8,
    pub color2: u8,
    pub color3: u8,
    pub color4: u8,
    pub radio: u8,
    pub paintjob: u8,
    pub nitros: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavePlayerStats {
    pub progress_made: f32,
    pub total_progress: f32,
    pub fat: f32,
    pub stamina: f32,
    pub muscle: f32,
    pub max_health_stat: f32,
    pub sex_appeal: f32,
    pub respect: f32,
    pub weapon_pistol: f32,
    pub weapon_silenced: f32,
    pub weapon_deagle: f32,
    pub weapon_shotgun: f32,
    pub weapon_sawnoff: f32,
    pub weapon_spas12: f32,
    pub weapon_uzi: f32,
    pub weapon_mp5: f32,
    pub weapon_ak47: f32,
    pub weapon_m4: f32,
    pub weapon_rifle: f32,
    // Integer stats (Block 16, starting at +0x15C = stat ID 120)
    pub driving_skill: i32,
    pub flying_skill: i32,
    pub lung_capacity: i32,
    pub bike_skill: i32,
    pub cycling_skill: i32,
    pub luck: i32,
    pub gf_denise: i32,
    pub gf_michelle: i32,
    pub gf_helena: i32,
    pub gf_barbara: i32,
    pub gf_katie: i32,
    pub gf_millie: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavePickupCollectible {
    pub index: usize,
    pub kind: String, // "horseshoe" | "oyster" | "snapshot" | "property"
    pub model_id: u16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub collected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavePlayerClothes {
    /// 10 model JAMCRC hashes at Block 2 + 0x1AC:
    /// 0=Torso, 1=Head/Hair, 2=Hands, 3=Legs, 4=Feet,
    /// 5=Necklace, 6=Watch, 7=Glasses, 8=Hat, 9=Special
    pub model_keys: [u32; 10],
    /// 18 texture JAMCRC hashes at Block 2 + 0x1D4:
    /// 0=Torso, 1=Head/Hair, 2=Legs, 3=Feet, 4..12=Tattoos (9 body parts),
    /// 13=Necklace, 14=Watch, 15=Glasses, 16=Hat, 17=Special
    pub texture_keys: [u32; 18],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGangZone {
    pub zone_index: usize,
    pub info_index: usize,
    pub name: String,
    pub label: String,
    pub x1: i16,
    pub y1: i16,
    pub x2: i16,
    pub y2: i16,
    /// Gang strength/density (0..255) for the 10 GTA SA gangs:
    /// 0=Ballas, 1=Grove Street, 2=Vagos, 3=SF Rifa, 4=Da Nang,
    /// 5=Mafia, 6=Triads, 7=Aztecas, 8=Gang 9, 9=Gang 10
    pub gang_density: [u8; 10],
    pub drug_dealer_counter: u8,
    pub flags: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveCompletionSnapshot {
    pub tags_sprayed: Vec<bool>,
    pub tags_count: usize,
    pub collectibles: Vec<SavePickupCollectible>,
    pub script_globals: HashMap<String, i32>,
    pub stats_extra: HashMap<String, i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGameData {
    pub file_path: String,
    pub file_name: String,
    pub file_size: usize,
    pub block_count: usize,
    pub checksum_valid: bool,
    pub version_id: u32,
    pub version_label: String,

    // Block 0 (SimpleVars)
    pub save_name: String,
    pub game_hour: u8,
    pub game_minute: u8,
    pub game_weekday: u8,
    #[serde(default)]
    pub old_weather: i16,
    #[serde(default)]
    pub new_weather: i16,
    #[serde(default = "default_forced_weather")]
    pub forced_weather: i16,
    #[serde(default)]
    pub interior_id: u32,
    pub max_wanted_level: u32,
    pub cheated: bool,
    pub riot_mode: bool,
    pub taxi_nitro: bool,
    pub pimp_bonus: bool,
    pub lose_stuff_wasted: bool,
    pub lose_stuff_busted: bool,

    // Block 2 (Player Ped)
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub health: f32,
    pub armor: f32,
    #[serde(default)]
    pub fighting_style: u8,
    #[serde(default)]
    pub allowed_attack_moves: u8,
    pub weapons: Vec<SaveWeaponSlot>,

    // Block 15 (PlayerInfo)
    pub money: i32,
    pub money_on_screen: i32,
    pub infinite_run: bool,
    pub fast_reload: bool,
    pub fireproof: bool,
    pub max_health_cap: u8,
    pub max_armor_cap: u8,
    pub free_busted_once: bool,
    pub free_wasted_once: bool,
    pub enable_driveby: bool,

    // Block 16 (Stats)
    pub stats: SavePlayerStats,

    // Block 3 (Garages)
    pub garage_cars: Vec<SaveGarageCar>,

    // 100% Completion & Collectibles (Block 1, Block 6, Block 16, Block 20)
    #[serde(default)]
    pub completion: SaveCompletionSnapshot,

    // Gang Territories / Zones (Block 10: CTheZones)
    #[serde(default)]
    pub gang_zones: Vec<SaveGangZone>,

    // CJ Equipped Clothes, Hair & Tattoos (Block 2 + 0x1AC: CPedClothesDesc)
    #[serde(default)]
    pub clothes: SavePlayerClothes,

    // Full Raw Stats Table (Block 16: 82 floats [0..81] + 218 ints [120..337])
    #[serde(default)]
    pub raw_float_stats: Vec<f32>,
    #[serde(default)]
    pub raw_int_stats: Vec<i32>,

    // === 12 Advanced Blocks (beyond Ryosuke839) ===
    // 1) Block 11: CGangs (10 gangs x 3 weapons + ped model override)
    #[serde(default)]
    pub gang_weapons: Vec<SaveGangInfo>,
    // 2) Block 19: CPedType (32 ped types x 5 acquaintance bitmasks)
    #[serde(default)]
    pub ped_relations: Vec<SavePedRelation>,
    // 3) Block 12: CTheCarGenerators (~221 parked cars across the map)
    #[serde(default)]
    pub car_generators: Vec<SaveCarGenerator>,
    // 4) Block 10 tail: Map fog-of-war (100 squares + revealed count)
    #[serde(default)]
    pub map_zones_visited: Vec<u8>,
    #[serde(default)]
    pub map_zones_revealed: i32,
    // 6) Block 22: CShopping (545 bought wardrobe/shop items)
    #[serde(default)]
    pub bought_items: Vec<bool>,
    // 7) Block 3 header: Free Pay 'n' Spray & Free Car Bombs
    #[serde(default)]
    pub free_bombs: bool,
    #[serde(default)]
    pub free_resprays: bool,
    // 8) Block 6: World Pickups (weapons, health, armor, police bribes, etc.)
    #[serde(default)]
    pub world_pickups: Vec<SaveWorldPickup>,
    // 9) Block 24: CStuntJumpManager (70 individual Unique Stunt Jumps)
    #[serde(default)]
    pub stunt_jumps: Vec<SaveStuntJump>,
    // 10) Block 25: CEntryExitManager (~400 interior doors unlocked/locked)
    #[serde(default)]
    pub entry_exits: Vec<SaveEntryExit>,
    // 11 & 12) Block 1: TheScripts global $VAR space count + editable $VAR map
    #[serde(default)]
    pub script_vars_count: usize,
    #[serde(default)]
    pub script_vars_editable: HashMap<String, i32>,
    // Block 9: CRadar (175 x 40 bytes — active radar blips, for extra/mod blip detection & cleanup)
    #[serde(default)]
    pub radar_blips: Vec<SaveRadarBlip>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveRadarBlip {
    pub index: usize,
    pub color: u32,
    pub entity_handle: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub sprite: u8,
    pub flags: u8,
    pub type_display: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGangInfo {
    pub gang_index: usize,
    pub ped_model_override: i8,
    pub weapon1: i32,
    pub weapon2: i32,
    pub weapon3: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavePedRelation {
    pub ped_type: usize,
    pub respect: u32,
    pub like: u32,
    pub ignore: u32,
    pub dislike: u32,
    pub hate: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveCarGenerator {
    pub index: usize,
    pub slot_id: u16,
    pub model_id: u16,
    pub color1: i8,
    pub color2: i8,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub angle: u8,
    pub alarm_chance: u8,
    pub lock_chance: u8,
    pub remaining_spawns: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveWorldPickup {
    pub index: usize,
    pub model_id: u16,
    pub pickup_type: u8,
    pub flags: u8,
    pub ammo: u16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveStuntJump {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub reward: i32,
    pub done: bool,
    pub found: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveEntryExit {
    pub index: usize,
    pub flags: u16,
    pub linked_id: u16,
    pub enex_id: u16,
    pub unlocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGameSummary {
    pub file_path: String,
    pub file_name: String,
    pub slot_number: Option<u8>,
    pub save_name: String,
    pub money: i32,
    pub progress_pct: f32,
    pub game_hour: u8,
    pub game_minute: u8,
    pub cheated: bool,
    pub checksum_valid: bool,
    pub version_label: String,
    pub file_size: usize,
    pub modified_epoch_secs: u64,
    pub backup_count: usize,
}

const GARAGE_NAMES: [&str; 20] = [
    "Johnson House (Grove St)",
    "Santa Maria Beach",
    "Rockshore West",
    "Fort Carson",
    "Verdant Meadows",
    "Dillimore",
    "Prickle Pine",
    "Whitewood Estates",
    "Palomino Creek",
    "Redlands West",
    "El Corona",
    "Mulholland",
    "LSPD Impound",
    "SFPD Impound",
    "LVPD Impound",
    "Calton Heights",
    "Paradiso",
    "Doherty Garage",
    "Hashbury",
    "Verdant Meadows Hangar",
];

/// Safe interior spawn coordinates (x, y, z) for each of the 20 safehouse garages.
pub const GARAGE_COORDS: [(f32, f32, f32); 20] = [
    (2505.5, -1694.5, 13.6),   // 0: Johnson House (Grove St)
    (321.5, -1775.0, 4.9),     // 1: Santa Maria Beach
    (2452.5, 691.5, 11.4),     // 2: Rockshore West
    (-361.5, 1197.0, 19.7),    // 3: Fort Carson
    (423.5, 2536.5, 16.2),     // 4: Verdant Meadows
    (785.5, -491.0, 17.3),     // 5: Dillimore
    (1281.5, 2529.0, 10.8),    // 6: Prickle Pine
    (934.0, 2012.0, 11.4),     // 7: Whitewood Estates
    (2231.5, 162.5, 27.3),     // 8: Palomino Creek
    (1408.5, 1903.5, 11.4),    // 9: Redlands West
    (1699.5, -2091.5, 13.5),   // 10: El Corona
    (1299.5, -799.0, 84.1),    // 11: Mulholland
    (1558.5, -1610.0, 13.4),   // 12: LSPD Impound
    (-1616.0, 686.0, 7.2),     // 13: SFPD Impound
    (2258.0, 2457.0, 10.8),    // 14: LVPD Impound
    (-2106.0, 899.5, 76.7),    // 15: Calton Heights
    (-2697.5, 817.5, 50.0),    // 16: Paradiso
    (-2027.0, 129.0, 28.9),    // 17: Doherty Garage
    (-2452.0, -124.5, 26.2),   // 18: Hashbury
    (403.0, 2469.0, 16.5),     // 19: Verdant Meadows Hangar
];

/// Number of safehouse garages in the stored-car table of Block 3.
pub const NUM_SAFEHOUSE_GARAGES: usize = 20;

/// Global index (0..80) of a stored car in Block 3. The game writes the table slot-major:
/// all 20 garages' first slot, then all second slots, and so on (`slot * 20 + garage`).
/// Observed in real saves: three impounded cars sit at indices 12, 32 and 52 (LSPD Impound,
/// slots 0..2), with positions on Los Santos streets.
pub fn garage_slot_index(garage_index: usize, slot_in_garage: usize) -> usize {
    slot_in_garage * NUM_SAFEHOUSE_GARAGES + garage_index
}

/// Inverse of [`garage_slot_index`]: `(garage_index, slot_in_garage)`.
pub fn garage_slot_parts(slot_index: usize) -> (usize, usize) {
    (slot_index % NUM_SAFEHOUSE_GARAGES, slot_index / NUM_SAFEHOUSE_GARAGES)
}

pub fn garage_names_list() -> &'static [&'static str; 20] {
    &GARAGE_NAMES
}

fn garage_name_for(idx: usize) -> String {
    GARAGE_NAMES
        .get(idx)
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| format!("Garagem #{}", idx + 1))
}

pub fn version_label_for(ver: u32) -> String {
    match ver {
        0x35DA8175 => "PC v1.00 (Unmodified)".to_string(),
        0x86716254 => "PC v1.00 (Modified)".to_string(),
        0x52171283 => "PC v1.01 (Unmodified)".to_string(),
        0x53455650 => "PC v2.00".to_string(),
        other => format!("GTA SA (0x{other:08X})"),
    }
}

fn find_block_offsets(bytes: &[u8]) -> Vec<usize> {
    let mut out = Vec::with_capacity(36);
    if bytes.len() < 9 {
        return out;
    }
    let mut i = 0;
    while i + 5 <= bytes.len().saturating_sub(4) {
        if &bytes[i..i + 5] == BLOCK_SIG {
            out.push(i + 5);
            i += 5;
        } else {
            i += 1;
        }
    }
    out
}

pub fn compute_save_checksum(bytes: &[u8]) -> u32 {
    if bytes.len() < 4 {
        return 0;
    }
    let mut sum: u32 = 0;
    for &b in &bytes[..bytes.len() - 4] {
        sum = sum.wrapping_add(b as u32);
    }
    sum
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    if off + 2 <= b.len() {
        u16::from_le_bytes([b[off], b[off + 1]])
    } else {
        0
    }
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    if off + 4 <= b.len() {
        u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
    } else {
        0
    }
}

fn read_i32(b: &[u8], off: usize) -> i32 {
    read_u32(b, off) as i32
}

fn read_f32(b: &[u8], off: usize) -> f32 {
    f32::from_bits(read_u32(b, off))
}

fn write_u16(b: &mut [u8], off: usize, val: u16) {
    if off + 2 <= b.len() {
        b[off..off + 2].copy_from_slice(&val.to_le_bytes());
    }
}

fn write_u32(b: &mut [u8], off: usize, val: u32) {
    if off + 4 <= b.len() {
        b[off..off + 4].copy_from_slice(&val.to_le_bytes());
    }
}

fn write_i32(b: &mut [u8], off: usize, val: i32) {
    write_u32(b, off, val as u32);
}

fn write_f32(b: &mut [u8], off: usize, val: f32) {
    write_u32(b, off, val.to_bits());
}

fn read_stat_int(b: &[u8], b16: usize, stat_id: usize) -> i32 {
    if stat_id < 120 {
        return 0;
    }
    // Block 16: 82 floats (0x148) + 20 bytes header = 0x15C for stat ID 120
    let off = b16 + 0x15C + (stat_id - 120) * 4;
    read_i32(b, off)
}

fn write_stat_int(b: &mut [u8], b16: usize, stat_id: usize, val: i32) {
    if stat_id < 120 {
        return;
    }
    let off = b16 + 0x15C + (stat_id - 120) * 4;
    write_i32(b, off, val);
}

pub fn parse_savegame(bytes: &[u8], file_path: &str, file_name: &str) -> Result<SaveGameData, String> {
    if bytes.len() < 1024 || &bytes[0..5] != BLOCK_SIG {
        return Err("Arquivo não parece ser um savegame válido de GTA San Andreas (marcador BLOCK ausente).".to_string());
    }
    let blocks = find_block_offsets(bytes);
    if blocks.len() < 17 {
        return Err(format!(
            "Savegame incompleto: encontrados apenas {} blocos (esperado >= 17).",
            blocks.len()
        ));
    }

    let stored_csum = read_u32(bytes, bytes.len() - 4);
    let calc_csum = compute_save_checksum(bytes);
    let checksum_valid = stored_csum == calc_csum;

    // Block 0: SimpleVars
    let b0 = blocks[0];
    let version_id = read_u32(bytes, b0);
    let name_slice = &bytes[b0 + 4..(b0 + 104).min(bytes.len())];
    let nul = name_slice.iter().position(|&c| c == 0).unwrap_or(name_slice.len());
    let save_name = String::from_utf8_lossy(&name_slice[..nul]).to_string();
    let game_hour = *bytes.get(b0 + 0x86).unwrap_or(&0);
    let game_minute = *bytes.get(b0 + 0x87).unwrap_or(&0);
    let game_weekday = *bytes.get(b0 + 0x88).unwrap_or(&0);
    let old_weather = read_u16(bytes, b0 + 0xA8) as i16;
    let new_weather = read_u16(bytes, b0 + 0xAA) as i16;
    let forced_weather = read_u16(bytes, b0 + 0xAC) as i16;
    let interior_id = read_u32(bytes, b0 + 0xB8);
    let max_wanted_level = read_u32(bytes, b0 + 0xE4).min(6);
    let cheated = *bytes.get(b0 + 0xF8).unwrap_or(&0) != 0;
    let riot_mode = *bytes.get(b0 + 0x120).unwrap_or(&0) != 0 && *bytes.get(b0 + 0x120).unwrap_or(&0) == 1;
    let taxi_nitro = *bytes.get(b0 + 0xEE).unwrap_or(&0) != 0;
    let pimp_bonus = *bytes.get(b0 + 0xEF).unwrap_or(&0) != 0;
    let lose_stuff_wasted = *bytes.get(b0 + 0xEC).unwrap_or(&1) != 0;
    let lose_stuff_busted = *bytes.get(b0 + 0xED).unwrap_or(&1) != 0;

    // Block 2: Player Ped
    let b2 = blocks[2];
    let pos_x = read_f32(bytes, b2 + 0x14);
    let pos_y = read_f32(bytes, b2 + 0x18);
    let pos_z = read_f32(bytes, b2 + 0x1C);
    let health = read_f32(bytes, b2 + 0x20);
    let armor = read_f32(bytes, b2 + 0x24);
    let fighting_style = if b2 + 0x19E <= bytes.len() { bytes[b2 + 0x19C] } else { 15 };
    let allowed_attack_moves = if b2 + 0x19E <= bytes.len() { bytes[b2 + 0x19D] } else { 15 };

    let mut weapons = Vec::with_capacity(13);
    for s in 0..13 {
        let off = b2 + 0x28 + s * 28;
        weapons.push(SaveWeaponSlot {
            slot: s,
            weapon_id: read_u32(bytes, off),
            state: read_u32(bytes, off + 4),
            ammo_in_clip: read_u32(bytes, off + 8),
            total_ammo: read_u32(bytes, off + 12),
        });
    }

    // Block 2 + 0x1AC: CPedClothesDesc (10 model CRC32 keys + 18 texture CRC32 keys)
    let mut clothes = SavePlayerClothes::default();
    if b2 + 0x21C <= bytes.len() {
        for i in 0..10 {
            clothes.model_keys[i] = read_u32(bytes, b2 + 0x1AC + i * 4);
        }
        for i in 0..18 {
            clothes.texture_keys[i] = read_u32(bytes, b2 + 0x1D4 + i * 4);
        }
    }

    // Block 15: PlayerInfo
    let b15 = blocks[15];
    let money = read_i32(bytes, b15 + 4);
    let money_on_screen = read_i32(bytes, b15 + 16);
    let infinite_run = *bytes.get(b15 + 0x20).unwrap_or(&0) != 0;
    let fast_reload = *bytes.get(b15 + 0x21).unwrap_or(&0) != 0;
    let fireproof = *bytes.get(b15 + 0x22).unwrap_or(&0) != 0;
    let max_health_cap = *bytes.get(b15 + 0x23).unwrap_or(&100);
    let max_armor_cap = *bytes.get(b15 + 0x24).unwrap_or(&100);
    let free_busted_once = *bytes.get(b15 + 0x25).unwrap_or(&0) != 0;
    let free_wasted_once = *bytes.get(b15 + 0x26).unwrap_or(&0) != 0;
    let enable_driveby = *bytes.get(b15 + 0x27).unwrap_or(&0) != 0;

    // Block 16: Stats
    let b16 = blocks[16];
    let stats = SavePlayerStats {
        progress_made: read_f32(bytes, b16 + 0 * 4),
        total_progress: read_f32(bytes, b16 + 1 * 4),
        fat: read_f32(bytes, b16 + 21 * 4),
        stamina: read_f32(bytes, b16 + 22 * 4),
        muscle: read_f32(bytes, b16 + 23 * 4),
        max_health_stat: read_f32(bytes, b16 + 24 * 4),
        sex_appeal: read_f32(bytes, b16 + 25 * 4),
        respect: read_f32(bytes, b16 + 68 * 4),
        weapon_pistol: read_f32(bytes, b16 + 69 * 4),
        weapon_silenced: read_f32(bytes, b16 + 70 * 4),
        weapon_deagle: read_f32(bytes, b16 + 71 * 4),
        weapon_shotgun: read_f32(bytes, b16 + 72 * 4),
        weapon_sawnoff: read_f32(bytes, b16 + 73 * 4),
        weapon_spas12: read_f32(bytes, b16 + 74 * 4),
        weapon_uzi: read_f32(bytes, b16 + 75 * 4),
        weapon_mp5: read_f32(bytes, b16 + 76 * 4),
        weapon_ak47: read_f32(bytes, b16 + 77 * 4),
        weapon_m4: read_f32(bytes, b16 + 78 * 4),
        weapon_rifle: read_f32(bytes, b16 + 79 * 4),
        driving_skill: read_stat_int(bytes, b16, 160),
        flying_skill: read_stat_int(bytes, b16, 223),
        lung_capacity: read_stat_int(bytes, b16, 225),
        bike_skill: read_stat_int(bytes, b16, 229),
        cycling_skill: read_stat_int(bytes, b16, 230),
        luck: read_stat_int(bytes, b16, 231),
        gf_denise: read_stat_int(bytes, b16, 252),
        gf_michelle: read_stat_int(bytes, b16, 253),
        gf_helena: read_stat_int(bytes, b16, 254),
        gf_barbara: read_stat_int(bytes, b16, 255),
        gf_katie: read_stat_int(bytes, b16, 256),
        gf_millie: read_stat_int(bytes, b16, 257),
    };

    let mut raw_float_stats = Vec::with_capacity(82);
    for i in 0..82 {
        raw_float_stats.push(read_f32(bytes, b16 + i * 4));
    }
    let mut raw_int_stats = Vec::with_capacity(218);
    for i in 0..218 {
        raw_int_stats.push(read_stat_int(bytes, b16, 120 + i));
    }

    // Block 3: Garages (CStoredCar array starts at b3 + 0x27, 80 slots * 64 bytes)
    let b3 = blocks[3];
    let b3_end = blocks.get(4).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
    let mut garage_cars = Vec::new();
    for slot_idx in 0..80 {
        let off = b3 + 0x27 + slot_idx * 64;
        if off + 64 > b3_end {
            break;
        }
        let model_id = read_u16(bytes, off + 0x12);
        if !(400..=611).contains(&model_id) {
            continue;
        }
        let flags = bytes[off + 0x10];
        let mut mods = [0xFFFFu16; 15];
        for m in 0..15 {
            mods[m] = read_u16(bytes, off + 0x14 + m * 2);
        }
        let (garage_index, _) = garage_slot_parts(slot_idx);
        garage_cars.push(SaveGarageCar {
            slot_index: slot_idx,
            garage_index,
            garage_name: garage_name_for(garage_index),
            pos_x: read_f32(bytes, off),
            pos_y: read_f32(bytes, off + 4),
            pos_z: read_f32(bytes, off + 8),
            model_id,
            handling_flags: read_u32(bytes, off + 0x0C),
            flags,
            bulletproof: (flags & 0x02) != 0,
            fireproof: (flags & 0x04) != 0,
            explosion_proof: (flags & 0x08) != 0,
            collision_proof: (flags & 0x10) != 0,
            player_proof: (flags & 0x20) != 0,
            hydraulics: (flags & 0x40) != 0,
            mods,
            color1: bytes[off + 0x32],
            color2: bytes[off + 0x33],
            color3: bytes[off + 0x34],
            color4: bytes[off + 0x35],
            radio: bytes[off + 0x36],
            paintjob: bytes[off + 0x3A],
            nitros: bytes[off + 0x3B],
        });
    }

    // Block 1 (Script globals), Block 6 (Pickups/Collectibles), Block 20 (Tags)
    let mut script_globals = HashMap::new();
    if let Some(&b1) = blocks.get(1) {
        let var_space_bytes = read_u32(bytes, b1) as usize;
        let b1_end = blocks.get(2).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        let max_vars = (var_space_bytes / 4).min((b1_end.saturating_sub(b1 + 4)) / 4);
        let read_gvar = |idx: usize| -> i32 {
            if idx < max_vars {
                read_i32(bytes, b1 + 4 + idx * 4)
            } else {
                0
            }
        };
        let named_globals: &[(&str, usize)] = &[
            ("intro", 448),
            ("sweet", 452),
            ("ryder", 453),
            ("smoke", 454),
            ("ogloc", 455),
            ("crash_ls", 456),
            ("la1fin", 458),
            ("truth", 491),
            ("catalina", 492),
            ("bcrash", 493),
            ("garage", 541),
            ("zero", 542),
            ("wuzi", 543),
            ("steal", 544),
            ("synd", 545),
            ("scra", 546),
            ("desert", 593),
            ("casino", 597),
            ("vcrash", 598),
            ("heist", 600),
            ("mansion", 626),
            ("grove", 627),
            ("riot", 629),
            ("races_won_count", 2330),
            ("stad_03", 2325),
            ("stad_01", 2326),
            ("nrg500", 2796),
            ("cesar_vialpando", 195),
            ("desert5", 87),
            ("heist3", 2555),
        ];
        for &(name, idx) in named_globals {
            script_globals.insert(name.to_string(), read_gvar(idx));
        }
        // Individual 25 race flags (var[2300..2325])
        for r in 0..25 {
            script_globals.insert(format!("race_{r}"), read_gvar(2300 + r));
        }
    }

    let mut collectibles = Vec::new();
    if let Some(&b6) = blocks.get(6) {
        let b6_end = blocks.get(7).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        let max_pickups = ((b6_end.saturating_sub(b6)) / 32).min(620);
        for p_idx in 0..max_pickups {
            let off = b6 + p_idx * 32;
            if off + 32 > b6_end {
                break;
            }
            let model_id = read_u16(bytes, off + 24);
            let ptype = bytes[off + 28];
            let flags = bytes[off + 29];
            let kind = match model_id {
                954 => Some("horseshoe"),
                953 => Some("oyster"),
                1253 => Some("snapshot"),
                1272 | 1273 => Some("property"),
                _ if ptype == 20 => Some("snapshot"),
                _ => None,
            };
            let Some(kind) = kind else {
                continue;
            };
            let x = (read_u16(bytes, off + 16) as i16) as f32 / 8.0;
            let y = (read_u16(bytes, off + 18) as i16) as f32 / 8.0;
            let z = (read_u16(bytes, off + 20) as i16) as f32 / 8.0;
            let collected = if kind == "property" {
                model_id == 1272
            } else {
                ptype == 0 || (flags & 0x02) != 0
            };
            collectibles.push(SavePickupCollectible {
                index: p_idx,
                kind: kind.to_string(),
                model_id,
                x,
                y,
                z,
                collected,
            });
        }
    }

    let mut tags_sprayed = vec![false; 100];
    let mut tags_count = 0usize;
    if let Some(&b20) = blocks.get(20) {
        if b20 + 104 <= bytes.len() {
            for i in 0..100 {
                let sprayed = bytes[b20 + 4 + i] >= 228;
                tags_sprayed[i] = sprayed;
                if sprayed {
                    tags_count += 1;
                }
            }
        }
    }

    let mut stats_extra = HashMap::new();
    let extra_stat_ids: &[(&str, usize)] = &[
        ("unique_jumps_done", 142),
        ("vigilante_level", 144),
        ("paramedic_level", 145),
        ("firefighter_level", 146),
        ("pimping_level", 147),
        ("taxi_fares", 148),
        ("houses_burgled", 149),
        ("gambling", 233),
        ("territories_taken", 236),
        ("tags_sprayed_stat", 247),
        ("snapshots_stat", 248),
        ("horseshoes_stat", 249),
        ("oysters_stat", 250),
    ];
    for &(name, sid) in extra_stat_ids {
        stats_extra.insert(name.to_string(), read_stat_int(bytes, b16, sid));
    }

    let completion = SaveCompletionSnapshot {
        tags_sprayed,
        tags_count,
        collectibles,
        script_globals,
        stats_extra,
    };

    // Block 10: TheZones (Gang Territories, Densities, Fog-of-War)
    let mut gang_zones = Vec::new();
    let mut map_zones_visited = Vec::new();
    let mut map_zones_revealed = 0i32;
    if let Some(&b10) = blocks.get(10) {
        let b10_end = blocks.get(11).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        if b10 + 10 <= b10_end {
            let num_nav = read_u16(bytes, b10 + 4) as usize;
            let num_info = read_u16(bytes, b10 + 6) as usize;
            let info_start = b10 + 10 + num_nav * 32;
            if info_start + num_info * 17 <= b10_end {
                for z_idx in 0..num_nav {
                    let z_off = b10 + 10 + z_idx * 32;
                    let raw_name = &bytes[z_off..z_off + 8];
                    let n_nul = raw_name.iter().position(|&c| c == 0).unwrap_or(8);
                    let name = String::from_utf8_lossy(&raw_name[..n_nul]).to_string();
                    // Skip the full-map root zone "SAN_AND"
                    if name.eq_ignore_ascii_case("SAN_AND") || name.is_empty() {
                        continue;
                    }
                    let raw_lbl = &bytes[z_off + 8..z_off + 16];
                    let l_nul = raw_lbl.iter().position(|&c| c == 0).unwrap_or(8);
                    let label = String::from_utf8_lossy(&raw_lbl[..l_nul]).to_string();
                    let x1 = read_u16(bytes, z_off + 16) as i16;
                    let y1 = read_u16(bytes, z_off + 18) as i16;
                    let x2 = read_u16(bytes, z_off + 22) as i16;
                    let y2 = read_u16(bytes, z_off + 24) as i16;
                    let info_idx = read_u16(bytes, z_off + 28) as usize;
                    if info_idx >= num_info {
                        continue;
                    }
                    let i_off = info_start + info_idx * 17;
                    let mut gang_density = [0u8; 10];
                    gang_density.copy_from_slice(&bytes[i_off..i_off + 10]);
                    let drug_dealer_counter = bytes[i_off + 10];
                    let flags = bytes[i_off + 15];
                    gang_zones.push(SaveGangZone {
                        zone_index: z_idx,
                        info_index: info_idx,
                        name,
                        label,
                        x1,
                        y1,
                        x2,
                        y2,
                        gang_density,
                        drug_dealer_counter,
                        flags,
                    });
                }
            }
            if b10_end >= b10 + 104 {
                map_zones_visited = bytes[b10_end - 104..b10_end - 4].to_vec();
                map_zones_revealed = read_i32(bytes, b10_end - 4);
            }
        }
    }

    // Block 3 header: FreeBombs (+4) & FreeResprays (+5)
    let free_bombs = b3 + 6 <= bytes.len() && bytes[b3 + 4] != 0;
    let free_resprays = b3 + 6 <= bytes.len() && bytes[b3 + 5] != 0;

    // Block 6: World Pickups (weapons, health, armor, bribes, etc.)
    let mut world_pickups = Vec::new();
    if let Some(&b6) = blocks.get(6) {
        let b6_end = blocks.get(7).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        let max_pickups = ((b6_end.saturating_sub(b6)) / 32).min(620);
        for p_idx in 0..max_pickups {
            let off = b6 + p_idx * 32;
            if off + 32 > b6_end {
                break;
            }
            let model_id = read_u16(bytes, off + 24);
            let pickup_type = bytes[off + 28];
            let flags = bytes[off + 29];
            if pickup_type == 0 || model_id == 0 {
                continue;
            }
            // Exclude collectibles already managed in completion tab
            if matches!(model_id, 953 | 954 | 1253 | 1272 | 1273) {
                continue;
            }
            let ammo = read_u16(bytes, off + 26);
            let x = (read_u16(bytes, off + 16) as i16) as f32 / 8.0;
            let y = (read_u16(bytes, off + 18) as i16) as f32 / 8.0;
            let z = (read_u16(bytes, off + 20) as i16) as f32 / 8.0;
            world_pickups.push(SaveWorldPickup {
                index: p_idx,
                model_id,
                pickup_type,
                flags,
                ammo,
                x,
                y,
                z,
            });
        }
    }

    // Block 11: CGangs (10 gangs x 16 bytes: pedModelOverride, weapon1, weapon2, weapon3)
    let mut gang_weapons = Vec::new();
    if let Some(&b11) = blocks.get(11) {
        let b11_end = blocks.get(12).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        if b11 + 160 <= b11_end {
            for g in 0..10 {
                let o = b11 + g * 16;
                gang_weapons.push(SaveGangInfo {
                    gang_index: g,
                    ped_model_override: bytes[o] as i8,
                    weapon1: read_i32(bytes, o + 4),
                    weapon2: read_i32(bytes, o + 8),
                    weapon3: read_i32(bytes, o + 12),
                });
            }
        }
    }

    // Block 12: CTheCarGenerators (parked cars across the map)
    let mut car_generators = Vec::new();
    if let Some(&b12) = blocks.get(12) {
        let b12_end = blocks.get(13).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        if b12 + 6 <= b12_end {
            let num_gen = (read_u32(bytes, b12) as usize).min((b12_end.saturating_sub(b12 + 6)) / 34);
            for i in 0..num_gen {
                let o = b12 + 6 + i * 34;
                if o + 34 > b12_end {
                    break;
                }
                let slot_id = read_u16(bytes, o);
                let model_id = read_u16(bytes, o + 2);
                let color1 = bytes[o + 4] as i8;
                let color2 = bytes[o + 5] as i8;
                let x = (read_u16(bytes, o + 6) as i16) as f32 / 8.0;
                let y = (read_u16(bytes, o + 8) as i16) as f32 / 8.0;
                let z = (read_u16(bytes, o + 10) as i16) as f32 / 8.0;
                let angle = bytes[o + 12];
                let alarm_chance = bytes[o + 13];
                let lock_chance = bytes[o + 14];
                let remaining_spawns = read_u16(bytes, o + 28) as i16;
                car_generators.push(SaveCarGenerator {
                    index: i,
                    slot_id,
                    model_id,
                    color1,
                    color2,
                    x,
                    y,
                    z,
                    angle,
                    alarm_chance,
                    lock_chance,
                    remaining_spawns,
                });
            }
        }
    }

    // Block 19: CPedType (32 ped types x 20 bytes = 5 u32 acquaintance bitmasks)
    let mut ped_relations = Vec::new();
    if let Some(&b19) = blocks.get(19) {
        let b19_end = blocks.get(20).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        if b19 + 640 <= b19_end {
            for pt in 0..32 {
                let o = b19 + pt * 20;
                ped_relations.push(SavePedRelation {
                    ped_type: pt,
                    respect: read_u32(bytes, o),
                    like: read_u32(bytes, o + 4),
                    ignore: read_u32(bytes, o + 8),
                    dislike: read_u32(bytes, o + 12),
                    hate: read_u32(bytes, o + 16),
                });
            }
        }
    }

    // Block 22: CShopping (545 bought wardrobe/shop items)
    let mut bought_items = Vec::new();
    if let Some(&b22) = blocks.get(22) {
        let b22_end = blocks.get(23).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        if b22 + 8 <= b22_end {
            let cnt = (read_u32(bytes, b22 + 4) as usize).min(b22_end.saturating_sub(b22 + 8));
            bought_items = (0..cnt).map(|i| bytes[b22 + 8 + i] != 0).collect();
        }
    }

    // Block 24: CStuntJumpManager (70 x 68 bytes)
    let mut stunt_jumps = Vec::new();
    if let Some(&b24) = blocks.get(24) {
        let b24_end = blocks.get(25).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        if b24 + 4 <= b24_end {
            let cnt = (read_u32(bytes, b24) as usize).min((b24_end.saturating_sub(b24 + 4)) / 68);
            for i in 0..cnt {
                let o = b24 + 4 + i * 68;
                stunt_jumps.push(SaveStuntJump {
                    index: i,
                    x: read_f32(bytes, o),
                    y: read_f32(bytes, o + 4),
                    z: read_f32(bytes, o + 8),
                    reward: read_i32(bytes, o + 60),
                    done: bytes[o + 64] != 0,
                    found: bytes[o + 65] != 0,
                });
            }
        }
    }

    // Block 25: CEntryExitManager (~400 interior doors x 6 bytes starting at b25 + 6)
    let mut entry_exits = Vec::new();
    if let Some(&b25) = blocks.get(25) {
        let b25_end = blocks.get(26).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        if b25 + 6 <= b25_end {
            let cnt = (b25_end.saturating_sub(b25 + 6)) / 6;
            for i in 0..cnt {
                let o = b25 + 6 + i * 6;
                let flags = read_u16(bytes, o);
                let linked_id = read_u16(bytes, o + 2);
                let enex_id = read_u16(bytes, o + 4);
                entry_exits.push(SaveEntryExit {
                    index: i,
                    flags,
                    linked_id,
                    enex_id,
                    unlocked: (flags & 0x4000) != 0,
                });
            }
        }
    }

    // Block 1: TheScripts global $VAR count & editable preset globals
    let mut script_vars_count = 0usize;
    let mut script_vars_editable = HashMap::new();
    if let Some(&b1) = blocks.get(1) {
        let var_space_bytes = read_u32(bytes, b1) as usize;
        let b1_end = blocks.get(2).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        script_vars_count = (var_space_bytes / 4).min((b1_end.saturating_sub(b1 + 4)) / 4);
        let key_indices: &[usize] = &[
            112, // CITIES_PASSED (0=LS, 1=LS+SF, 2=LS+SF+LV)
            195, // CESAR_VIALPANDO
            448, 452, 453, 454, 455, 456, 458, 491, 492, 493, 541, 542, 543, 544, 545, 546,
            593, 597, 598, 600, 626, 627, 629,
            1067, // GYM_DAY (gym glitch cooldown)
            1068, // GYM_MONTH
            2330, // RACES_WON_COUNT
        ];
        for &idx in key_indices {
            if idx < script_vars_count {
                script_vars_editable.insert(idx.to_string(), read_i32(bytes, b1 + 4 + idx * 4));
            }
        }
    }

    // Block 9: CRadar (175 x 40 bytes — active radar blips)
    let mut radar_blips = Vec::new();
    if let Some(&b9) = blocks.get(9) {
        let b9_end = blocks.get(10).map(|x| x.saturating_sub(5)).unwrap_or(bytes.len());
        let max_blips = ((b9_end.saturating_sub(b9)) / 40).min(175);
        for i in 0..max_blips {
            let o = b9 + i * 40;
            let sprite = bytes[o + 36];
            let flags = bytes[o + 37];
            let type_display = bytes[o + 38];
            if type_display == 0 && sprite == 0 {
                continue;
            }
            radar_blips.push(SaveRadarBlip {
                index: i,
                color: read_u32(bytes, o),
                entity_handle: read_i32(bytes, o + 4),
                x: read_f32(bytes, o + 8),
                y: read_f32(bytes, o + 12),
                z: read_f32(bytes, o + 16),
                sprite,
                flags,
                type_display,
            });
        }
    }

    Ok(SaveGameData {
        file_path: file_path.to_string(),
        file_name: file_name.to_string(),
        file_size: bytes.len(),
        block_count: blocks.len(),
        checksum_valid,
        version_id,
        version_label: version_label_for(version_id),
        save_name,
        game_hour,
        game_minute,
        game_weekday,
        old_weather,
        new_weather,
        forced_weather,
        interior_id,
        max_wanted_level,
        cheated,
        riot_mode,
        taxi_nitro,
        pimp_bonus,
        lose_stuff_wasted,
        lose_stuff_busted,
        pos_x,
        pos_y,
        pos_z,
        health,
        armor,
        fighting_style,
        allowed_attack_moves,
        weapons,
        money,
        money_on_screen,
        infinite_run,
        fast_reload,
        fireproof,
        max_health_cap,
        max_armor_cap,
        free_busted_once,
        free_wasted_once,
        enable_driveby,
        stats,
        garage_cars,
        completion,
        gang_zones,
        clothes,
        raw_float_stats,
        raw_int_stats,
        gang_weapons,
        ped_relations,
        car_generators,
        map_zones_visited,
        map_zones_revealed,
        bought_items,
        free_bombs,
        free_resprays,
        world_pickups,
        stunt_jumps,
        entry_exits,
        script_vars_count,
        script_vars_editable,
        radar_blips,
    })
}

/// Applies edits from `data` onto `original_bytes` in-place, keeping all untouched blocks intact
/// and recalculating the official 32-bit additive checksum at the end of the file.
pub fn patch_savegame_bytes(original_bytes: &[u8], data: &SaveGameData) -> Result<Vec<u8>, String> {
    let blocks = find_block_offsets(original_bytes);
    if blocks.len() < 17 {
        return Err("Arquivo de savegame original inválido (blocos insuficientes).".to_string());
    }
    let mut out = original_bytes.to_vec();

    // Block 0: SimpleVars
    let b0 = blocks[0];
    if data.version_id != 0 {
        write_u32(&mut out, b0, data.version_id);
    }
    let mut name_buf = [0u8; 100];
    let name_bytes = data.save_name.as_bytes();
    let copy_len = name_bytes.len().min(99);
    name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
    if b0 + 104 <= out.len() {
        out[b0 + 4..b0 + 104].copy_from_slice(&name_buf);
    }
    if b0 + 0x89 <= out.len() {
        out[b0 + 0x86] = data.game_hour.min(23);
        out[b0 + 0x87] = data.game_minute.min(59);
        out[b0 + 0x88] = data.game_weekday.min(6);
    }
    write_u16(&mut out, b0 + 0xA8, data.old_weather as u16);
    write_u16(&mut out, b0 + 0xAA, data.new_weather as u16);
    write_u16(&mut out, b0 + 0xAC, data.forced_weather as u16);
    write_u32(&mut out, b0 + 0xB8, data.interior_id);
    write_u32(&mut out, b0 + 0xE4, data.max_wanted_level.min(6));
    if b0 + 0xF9 <= out.len() {
        out[b0 + 0xEC] = u8::from(data.lose_stuff_wasted);
        out[b0 + 0xED] = u8::from(data.lose_stuff_busted);
        out[b0 + 0xEE] = u8::from(data.taxi_nitro);
        out[b0 + 0xEF] = u8::from(data.pimp_bonus);
        // Keep the game's own non-zero value when the flag did not change.
        if (out[b0 + 0xF8] != 0) != data.cheated {
            out[b0 + 0xF8] = u8::from(data.cheated);
        }
    }

    // Block 2: Player Ped
    let b2 = blocks[2];
    let orig_x = read_f32(original_bytes, b2 + 0x14);
    let orig_y = read_f32(original_bytes, b2 + 0x18);
    let orig_z = read_f32(original_bytes, b2 + 0x1C);
    let moved = (orig_x - data.pos_x).abs() > 0.05
        || (orig_y - data.pos_y).abs() > 0.05
        || (orig_z - data.pos_z).abs() > 0.05;
    if moved {
        // Also update Block 0 spawn camera position so the game loads the new house/location cleanly
        write_f32(&mut out, b0 + 0x70, data.pos_x);
        write_f32(&mut out, b0 + 0x74, data.pos_y);
        write_f32(&mut out, b0 + 0x78, data.pos_z + 1.8);
    }
    write_f32(&mut out, b2 + 0x14, data.pos_x);
    write_f32(&mut out, b2 + 0x18, data.pos_y);
    write_f32(&mut out, b2 + 0x1C, data.pos_z);
    write_f32(&mut out, b2 + 0x20, data.health);
    write_f32(&mut out, b2 + 0x24, data.armor);
    if b2 + 0x19E <= out.len() {
        if data.fighting_style != 0 {
            out[b2 + 0x19C] = data.fighting_style;
        }
        if data.allowed_attack_moves != 0 {
            out[b2 + 0x19D] = data.allowed_attack_moves;
        }
    }
    for w in &data.weapons {
        if w.slot >= 13 {
            continue;
        }
        let off = b2 + 0x28 + w.slot * 28;
        write_u32(&mut out, off, w.weapon_id);
        write_u32(&mut out, off + 4, w.state);
        write_u32(&mut out, off + 8, w.ammo_in_clip);
        write_u32(&mut out, off + 12, w.total_ammo);
    }

    // Block 2 + 0x1AC: CPedClothesDesc (only write when populated)
    let has_clothes = data.clothes.model_keys.iter().any(|&k| k != 0)
        || data.clothes.texture_keys.iter().any(|&k| k != 0);
    if has_clothes && b2 + 0x21C <= out.len() {
        for i in 0..10 {
            write_u32(&mut out, b2 + 0x1AC + i * 4, data.clothes.model_keys[i]);
        }
        for i in 0..18 {
            write_u32(&mut out, b2 + 0x1D4 + i * 4, data.clothes.texture_keys[i]);
        }
    }

    // Block 15: PlayerInfo
    let b15 = blocks[15];
    write_i32(&mut out, b15 + 4, data.money);
    write_i32(&mut out, b15 + 16, data.money_on_screen);
    if b15 + 0x28 <= out.len() {
        out[b15 + 0x20] = u8::from(data.infinite_run);
        out[b15 + 0x21] = u8::from(data.fast_reload);
        out[b15 + 0x22] = u8::from(data.fireproof);
        out[b15 + 0x23] = data.max_health_cap;
        out[b15 + 0x24] = data.max_armor_cap;
        out[b15 + 0x25] = u8::from(data.free_busted_once);
        out[b15 + 0x26] = u8::from(data.free_wasted_once);
        out[b15 + 0x27] = u8::from(data.enable_driveby);
    }

    // Block 16: Stats — write full raw table first (if provided), then named fields
    let b16 = blocks[16];
    if data.raw_float_stats.len() == 82 {
        for (i, &val) in data.raw_float_stats.iter().enumerate() {
            write_f32(&mut out, b16 + i * 4, val);
        }
    }
    if data.raw_int_stats.len() == 218 {
        for (i, &val) in data.raw_int_stats.iter().enumerate() {
            write_stat_int(&mut out, b16, 120 + i, val);
        }
    }
    let st = &data.stats;
    write_f32(&mut out, b16 + 21 * 4, st.fat);
    write_f32(&mut out, b16 + 22 * 4, st.stamina);
    write_f32(&mut out, b16 + 23 * 4, st.muscle);
    write_f32(&mut out, b16 + 24 * 4, st.max_health_stat);
    write_f32(&mut out, b16 + 25 * 4, st.sex_appeal);
    write_f32(&mut out, b16 + 68 * 4, st.respect);
    write_f32(&mut out, b16 + 69 * 4, st.weapon_pistol);
    write_f32(&mut out, b16 + 70 * 4, st.weapon_silenced);
    write_f32(&mut out, b16 + 71 * 4, st.weapon_deagle);
    write_f32(&mut out, b16 + 72 * 4, st.weapon_shotgun);
    write_f32(&mut out, b16 + 73 * 4, st.weapon_sawnoff);
    write_f32(&mut out, b16 + 74 * 4, st.weapon_spas12);
    write_f32(&mut out, b16 + 75 * 4, st.weapon_uzi);
    write_f32(&mut out, b16 + 76 * 4, st.weapon_mp5);
    write_f32(&mut out, b16 + 77 * 4, st.weapon_ak47);
    write_f32(&mut out, b16 + 78 * 4, st.weapon_m4);
    write_f32(&mut out, b16 + 79 * 4, st.weapon_rifle);

    write_stat_int(&mut out, b16, 160, st.driving_skill);
    write_stat_int(&mut out, b16, 223, st.flying_skill);
    write_stat_int(&mut out, b16, 225, st.lung_capacity);
    write_stat_int(&mut out, b16, 229, st.bike_skill);
    write_stat_int(&mut out, b16, 230, st.cycling_skill);
    write_stat_int(&mut out, b16, 231, st.luck);
    write_stat_int(&mut out, b16, 252, st.gf_denise);
    write_stat_int(&mut out, b16, 253, st.gf_michelle);
    write_stat_int(&mut out, b16, 254, st.gf_helena);
    write_stat_int(&mut out, b16, 255, st.gf_barbara);
    write_stat_int(&mut out, b16, 256, st.gf_katie);
    write_stat_int(&mut out, b16, 257, st.gf_millie);

    // Block 3: Garages (supports editing existing cars, creating cars in empty slots, and deleting cars)
    let b3 = blocks[3];
    let b3_end = blocks.get(4).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
    let active_slots: std::collections::HashSet<usize> =
        data.garage_cars.iter().map(|c| c.slot_index).collect();

    // 1) Clear slots that had a valid vehicle originally but were removed by the user
    for slot_idx in 0..80 {
        if active_slots.contains(&slot_idx) {
            continue;
        }
        let off = b3 + 0x27 + slot_idx * 64;
        if off + 64 > b3_end {
            break;
        }
        let orig_model = read_u16(original_bytes, off + 0x12);
        if (400..=611).contains(&orig_model) {
            for b in &mut out[off..off + 64] {
                *b = 0;
            }
        }
    }

    // 2) Upsert all cars in `data.garage_cars`
    for car in &data.garage_cars {
        if car.slot_index >= 80 {
            continue;
        }
        let off = b3 + 0x27 + car.slot_index * 64;
        if off + 64 > b3_end {
            continue;
        }
        let orig_model = read_u16(original_bytes, off + 0x12);
        if !(400..=611).contains(&orig_model) {
            // Newly created car in a previously empty garage slot: initialize full 64-byte CStoredCar
            for b in &mut out[off..off + 64] {
                *b = 0;
            }
            let (g_idx, s_in_g) = garage_slot_parts(car.slot_index);
            let (base_x, base_y, base_z) = GARAGE_COORDS[g_idx];
            let slot_dx = if s_in_g % 2 == 0 { -1.6f32 } else { 1.6f32 };
            let slot_dy = if s_in_g < 2 { -1.4f32 } else { 1.4f32 };
            write_f32(&mut out, off, base_x + slot_dx);
            write_f32(&mut out, off + 4, base_y + slot_dy);
            write_f32(&mut out, off + 8, base_z);
            write_u32(&mut out, off + 0x0C, 0);
            out[off + 0x37] = 0xFF;
            out[off + 0x38] = 0xFF;
            out[off + 0x3C] = 0;
            out[off + 0x3D] = 100;
            out[off + 0x3E] = 0;
        }

        let mut flags = car.flags & !0x7E;
        if car.bulletproof { flags |= 0x02; }
        if car.fireproof { flags |= 0x04; }
        if car.explosion_proof { flags |= 0x08; }
        if car.collision_proof { flags |= 0x10; }
        if car.player_proof { flags |= 0x20; }
        if car.hydraulics { flags |= 0x40; }

        out[off + 0x10] = flags;
        write_u16(&mut out, off + 0x12, car.model_id);
        for m in 0..15 {
            write_u16(&mut out, off + 0x14 + m * 2, car.mods[m]);
        }
        out[off + 0x32] = car.color1;
        out[off + 0x33] = car.color2;
        out[off + 0x34] = car.color3;
        out[off + 0x35] = car.color4;
        out[off + 0x36] = car.radio;
        out[off + 0x3A] = car.paintjob;
        out[off + 0x3B] = car.nitros;
    }

    // Block 20: Gang Tags (100 bytes at b20 + 4)
    if let Some(&b20) = blocks.get(20) {
        if b20 + 104 <= out.len() && data.completion.tags_sprayed.len() == 100 {
            // The game's stat is authoritative: only shift it by what the user changed.
            let mut delta = 0i32;
            for i in 0..100 {
                let want = data.completion.tags_sprayed[i];
                let cur = out[b20 + 4 + i];
                if want {
                    if cur < 228 {
                        out[b20 + 4 + i] = 255;
                        delta += 1;
                    }
                } else if cur >= 228 {
                    out[b20 + 4 + i] = 0;
                    delta -= 1;
                }
            }
            if delta != 0 {
                let cur = read_stat_int(&out, b16, 247);
                write_stat_int(&mut out, b16, 247, (cur + delta).clamp(0, 100));
            }
        }
    }

    // Block 6: Collectibles (Horseshoes, Oysters, Snapshots) & Properties (1272=owned, 1273=for sale)
    if let Some(&b6) = blocks.get(6) {
        let b6_end = blocks.get(7).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if !data.completion.collectibles.is_empty() {
            let mut hs_done = 0i32;
            let mut oy_done = 0i32;
            let mut sn_done = 0i32;
            for item in &data.completion.collectibles {
                let off = b6 + item.index * 32;
                if off + 32 > b6_end {
                    continue;
                }
                match item.kind.as_str() {
                    "property" => {
                        let desired_model: u16 = if item.collected { 1272 } else { 1273 };
                        write_u16(&mut out, off + 24, desired_model);
                    }
                    "horseshoe" | "oyster" | "snapshot" => {
                        let cur_ptype = out[off + 28];
                        let cur_flags = out[off + 29];
                        let was_collected = cur_ptype == 0 || (cur_flags & 0x02) != 0;
                        if item.collected {
                            if !was_collected {
                                out[off + 28] = 0;
                                out[off + 29] = cur_flags | 0x02;
                            }
                            match item.kind.as_str() {
                                "horseshoe" => hs_done += 1,
                                "oyster" => oy_done += 1,
                                "snapshot" => sn_done += 1,
                                _ => {}
                            }
                        } else if was_collected {
                            out[off + 28] = if item.kind == "snapshot" { 20 } else { 3 };
                            out[off + 29] = cur_flags & !0x02;
                        }
                    }
                    _ => {}
                }
            }
            write_stat_int(&mut out, b16, 248, sn_done);
            write_stat_int(&mut out, b16, 249, hs_done);
            write_stat_int(&mut out, b16, 250, oy_done);
        }
    }

    // Block 10: TheZones (Gang Territory Densities, Radar Flag & Custom Zone Bounds)
    if let Some(&b10) = blocks.get(10) {
        let b10_end = blocks.get(11).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if b10 + 10 <= b10_end && !data.gang_zones.is_empty() {
            let num_nav = read_u16(&out, b10 + 4) as usize;
            let num_info = read_u16(&out, b10 + 6) as usize;
            let info_start = b10 + 10 + num_nav * 32;
            if info_start + num_info * 17 <= b10_end {
                for z in &data.gang_zones {
                    if z.zone_index < num_nav {
                        let z_off = b10 + 10 + z.zone_index * 32;
                        let mut name_buf = [0u8; 8];
                        let nb = z.name.as_bytes();
                        let nlen = nb.len().min(7);
                        name_buf[..nlen].copy_from_slice(&nb[..nlen]);
                        out[z_off..z_off + 8].copy_from_slice(&name_buf);

                        let mut lbl_buf = [0u8; 8];
                        let lb = z.label.as_bytes();
                        let llen = lb.len().min(7);
                        lbl_buf[..llen].copy_from_slice(&lb[..llen]);
                        out[z_off + 8..z_off + 16].copy_from_slice(&lbl_buf);

                        write_u16(&mut out, z_off + 16, z.x1 as u16);
                        write_u16(&mut out, z_off + 18, z.y1 as u16);
                        write_u16(&mut out, z_off + 22, z.x2 as u16);
                        write_u16(&mut out, z_off + 24, z.y2 as u16);
                    }
                    if z.info_index < num_info {
                        let i_off = info_start + z.info_index * 17;
                        out[i_off..i_off + 10].copy_from_slice(&z.gang_density);
                        out[i_off + 10] = z.drug_dealer_counter;
                        out[i_off + 15] = z.flags;
                    }
                }
            }
        }
        // Block 10 tail: Map fog-of-war (100 squares + ZonesRevealed)
        if b10_end >= b10 + 104 && data.map_zones_visited.len() == 100 {
            out[b10_end - 104..b10_end - 4].copy_from_slice(&data.map_zones_visited);
            write_i32(&mut out, b10_end - 4, data.map_zones_revealed);
        }
    }

    // Block 3 header: FreeBombs (+4) & FreeResprays (+5)
    if b3 + 6 <= out.len() {
        out[b3 + 4] = u8::from(data.free_bombs);
        out[b3 + 5] = u8::from(data.free_resprays);
    }

    // Block 6: World Pickups (weapons, health, armor, bribes, etc.)
    if let Some(&b6) = blocks.get(6) {
        let b6_end = blocks.get(7).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        for wp in &data.world_pickups {
            let off = b6 + wp.index * 32;
            if off + 32 > b6_end {
                continue;
            }
            write_u16(&mut out, off + 16, (wp.x * 8.0).round() as i16 as u16);
            write_u16(&mut out, off + 18, (wp.y * 8.0).round() as i16 as u16);
            write_u16(&mut out, off + 20, (wp.z * 8.0).round() as i16 as u16);
            write_u16(&mut out, off + 24, wp.model_id);
            write_u16(&mut out, off + 26, wp.ammo);
            out[off + 28] = wp.pickup_type;
            out[off + 29] = wp.flags;
        }
    }

    // Block 11: CGangs (10 gangs x 16 bytes)
    if let Some(&b11) = blocks.get(11) {
        let b11_end = blocks.get(12).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if b11 + 160 <= b11_end {
            for g in &data.gang_weapons {
                if g.gang_index >= 10 {
                    continue;
                }
                let o = b11 + g.gang_index * 16;
                out[o] = g.ped_model_override as u8;
                write_i32(&mut out, o + 4, g.weapon1);
                write_i32(&mut out, o + 8, g.weapon2);
                write_i32(&mut out, o + 12, g.weapon3);
            }
        }
    }

    // Block 12: CTheCarGenerators (parked cars across the map)
    if let Some(&b12) = blocks.get(12) {
        let b12_end = blocks.get(13).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if b12 + 6 <= b12_end {
            let num_gen = (read_u32(&out, b12) as usize).min((b12_end.saturating_sub(b12 + 6)) / 34);
            for cg in &data.car_generators {
                if cg.index >= num_gen {
                    continue;
                }
                let o = b12 + 6 + cg.index * 34;
                if o + 34 > b12_end {
                    continue;
                }
                write_u16(&mut out, o + 2, cg.model_id);
                out[o + 4] = cg.color1 as u8;
                out[o + 5] = cg.color2 as u8;
                write_u16(&mut out, o + 6, (cg.x * 8.0).round() as i16 as u16);
                write_u16(&mut out, o + 8, (cg.y * 8.0).round() as i16 as u16);
                write_u16(&mut out, o + 10, (cg.z * 8.0).round() as i16 as u16);
                out[o + 12] = cg.angle;
                out[o + 13] = cg.alarm_chance;
                out[o + 14] = cg.lock_chance;
                write_u16(&mut out, o + 28, cg.remaining_spawns as u16);
            }
        }
    }

    // Block 19: CPedType (32 ped types x 20 bytes)
    if let Some(&b19) = blocks.get(19) {
        let b19_end = blocks.get(20).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if b19 + 640 <= b19_end {
            for pr in &data.ped_relations {
                if pr.ped_type >= 32 {
                    continue;
                }
                let o = b19 + pr.ped_type * 20;
                write_u32(&mut out, o, pr.respect);
                write_u32(&mut out, o + 4, pr.like);
                write_u32(&mut out, o + 8, pr.ignore);
                write_u32(&mut out, o + 12, pr.dislike);
                write_u32(&mut out, o + 16, pr.hate);
            }
        }
    }

    // Block 22: CShopping (545 bought wardrobe/shop items)
    if let Some(&b22) = blocks.get(22) {
        let b22_end = blocks.get(23).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if b22 + 8 <= b22_end && !data.bought_items.is_empty() {
            let cnt = (read_u32(&out, b22 + 4) as usize)
                .min(b22_end.saturating_sub(b22 + 8))
                .min(data.bought_items.len());
            for i in 0..cnt {
                out[b22 + 8 + i] = u8::from(data.bought_items[i]);
            }
        }
    }

    // Block 24: CStuntJumpManager (70 Unique Stunt Jumps)
    if let Some(&b24) = blocks.get(24) {
        let b24_end = blocks.get(25).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if b24 + 4 <= b24_end && !data.stunt_jumps.is_empty() {
            let cnt = (read_u32(&out, b24) as usize).min((b24_end.saturating_sub(b24 + 4)) / 68);
            // The game's stat is authoritative: only shift it by what the user changed.
            let mut delta = 0i32;
            for sj in &data.stunt_jumps {
                if sj.index >= cnt {
                    continue;
                }
                let o = b24 + 4 + sj.index * 68;
                let was_done = out[o + 64] != 0;
                write_i32(&mut out, o + 60, sj.reward);
                out[o + 64] = u8::from(sj.done);
                out[o + 65] = u8::from(sj.found);
                delta += i32::from(sj.done) - i32::from(was_done);
            }
            if delta != 0 {
                let cur = read_stat_int(&out, b16, 142);
                write_stat_int(&mut out, b16, 142, (cur + delta).clamp(0, 70));
            }
        }
    }

    // Block 25: CEntryExitManager (~400 interior doors)
    if let Some(&b25) = blocks.get(25) {
        let b25_end = blocks.get(26).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        if b25 + 6 <= b25_end && !data.entry_exits.is_empty() {
            let cnt = (b25_end.saturating_sub(b25 + 6)) / 6;
            for ee in &data.entry_exits {
                if ee.index >= cnt {
                    continue;
                }
                let o = b25 + 6 + ee.index * 6;
                let flags = if ee.unlocked {
                    ee.flags | 0x4000
                } else {
                    ee.flags & !0x4000
                };
                write_u16(&mut out, o, flags);
            }
        }
    }

    // Block 9: CRadar (delete blips removed from `data.radar_blips` cleanly using vanilla empty-slot layout)
    if let Some(&b9) = blocks.get(9) {
        let b9_end = blocks.get(10).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        let max_blips = ((b9_end.saturating_sub(b9)) / 40).min(175);
        // Only apply deletions if the save originally had blips and caller preserved the list
        let kept_indices: std::collections::HashSet<usize> =
            data.radar_blips.iter().map(|bl| bl.index).collect();
        for i in 0..max_blips {
            if kept_indices.contains(&i) {
                continue;
            }
            let o = b9 + i * 40;
            let orig_sprite = original_bytes[o + 36];
            let orig_td = original_bytes[o + 38];
            if orig_td != 0 || orig_sprite != 0 {
                // Reset 40-byte tRadarTrace to exact vanilla empty slot layout
                for b in &mut out[o..o + 40] {
                    *b = 0;
                }
                write_u16(&mut out, o + 20, 1); // counter = 1
                write_f32(&mut out, o + 24, 1.0); // radius = 1.0f
                write_u16(&mut out, o + 28, 1); // size = 1
                out[o + 37] = 0x01; // inactive/empty flag
            }
        }
    }

    // Block 1: TheScripts global $VAR patches
    if let Some(&b1) = blocks.get(1) {
        let var_space_bytes = read_u32(&out, b1) as usize;
        let b1_end = blocks.get(2).map(|x| x.saturating_sub(5)).unwrap_or(out.len());
        let max_vars = (var_space_bytes / 4).min((b1_end.saturating_sub(b1 + 4)) / 4);
        for (k, &val) in &data.script_vars_editable {
            if let Ok(idx) = k.parse::<usize>() {
                if idx < max_vars {
                    write_i32(&mut out, b1 + 4 + idx * 4, val);
                }
            }
        }
    }

    // Recalculate official trailing 32-bit additive checksum!
    let new_csum = compute_save_checksum(&out);
    let len = out.len();
    write_u32(&mut out, len - 4, new_csum);

    Ok(out)
}

/// Inserts or replaces a complete 64-byte `CStoredCar` entry inside Block 3 (`Garages`)
/// for a given `garage_index` (0..20) and `slot_in_garage` (0..4), preserving all other blocks
/// and recalculating the trailing 32-bit additive checksum.
#[allow(clippy::too_many_arguments)]
pub fn upsert_garage_car_bytes(
    original_bytes: &[u8],
    garage_index: usize,
    slot_in_garage: usize,
    model_id: u16,
    color1: u8,
    color2: u8,
    color3: u8,
    color4: u8,
    mods: &[u16; 15],
    nitros: u8,
    hydraulics: bool,
    bulletproof: bool,
    fireproof: bool,
    explosion_proof: bool,
    collision_proof: bool,
    radio: u8,
    paintjob: u8,
) -> Result<Vec<u8>, String> {
    if garage_index >= 20 {
        return Err("Índice de garagem inválido (deve ser 0..19).".to_string());
    }
    if slot_in_garage >= 4 {
        return Err("Slot da garagem inválido (deve ser 0..3).".to_string());
    }
    if !(400..=611).contains(&model_id) {
        return Err("Model ID do veículo deve estar entre 400 e 611.".to_string());
    }

    let blocks = find_block_offsets(original_bytes);
    if blocks.len() < 5 {
        return Err("Savegame inválido: Bloco 3 (Garagens) ausente.".to_string());
    }

    let slot_index = garage_slot_index(garage_index, slot_in_garage);
    let b3 = blocks[3];
    let b3_end = blocks[4].saturating_sub(5);
    let off = b3 + 0x27 + slot_index * 64;
    if off + 64 > b3_end || off + 64 > original_bytes.len() {
        return Err("Slot de garagem fora dos limites do Bloco 3 deste savegame.".to_string());
    }

    let mut out = original_bytes.to_vec();
    let (base_x, base_y, base_z) = GARAGE_COORDS[garage_index];
    // Slight offset per slot so multiple cars don't stack on identical coordinates
    let slot_dx = match slot_in_garage {
        0 => -1.6f32,
        1 => 1.6f32,
        2 => -1.6f32,
        _ => 1.6f32,
    };
    let slot_dy = if slot_in_garage < 2 { -1.4f32 } else { 1.4f32 };

    // Zero out the 64-byte CStoredCar entry first for a clean write
    for b in &mut out[off..off + 64] {
        *b = 0;
    }

    write_f32(&mut out, off, base_x + slot_dx);
    write_f32(&mut out, off + 4, base_y + slot_dy);
    write_f32(&mut out, off + 8, base_z);
    write_u32(&mut out, off + 0x0C, 0); // handling flags

    let mut flags: u8 = 0;
    if bulletproof { flags |= 0x02; }
    if fireproof { flags |= 0x04; }
    if explosion_proof { flags |= 0x08; }
    if collision_proof { flags |= 0x10; }
    if hydraulics { flags |= 0x40; }
    out[off + 0x10] = flags;
    out[off + 0x11] = 0;

    write_u16(&mut out, off + 0x12, model_id);
    for m in 0..15 {
        write_u16(&mut out, off + 0x14 + m * 2, mods[m]);
    }
    out[off + 0x32] = color1;
    out[off + 0x33] = color2;
    out[off + 0x34] = color3;
    out[off + 0x35] = color4;
    out[off + 0x36] = radio;
    out[off + 0x37] = 0xFF; // variation 1 (default)
    out[off + 0x38] = 0xFF; // variation 2 (default)
    out[off + 0x39] = 0;    // bomb type (none)
    out[off + 0x3A] = paintjob;
    out[off + 0x3B] = nitros.min(10);
    // Direction vector (i8 x, y, z): facing +Y (0, 100, 0)
    out[off + 0x3C] = 0;
    out[off + 0x3D] = 100;
    out[off + 0x3E] = 0;
    out[off + 0x3F] = 0;

    let new_csum = compute_save_checksum(&out);
    let len = out.len();
    write_u32(&mut out, len - 4, new_csum);
    Ok(out)
}
