import { invoke } from "@tauri-apps/api/core";

export interface SaveWeaponSlot {
  slot: number;
  weapon_id: number;
  state: number;
  ammo_in_clip: number;
  total_ammo: number;
}

/**
 * Global index (0..79) of a stored car in the save's garage table. The game writes it
 * slot-major (`slot * 20 + garage`), matching `garage_slot_index` in the Rust parser.
 */
export const garageSlotIndex = (garageIndex: number, slotInGarage: number): number =>
  slotInGarage * 20 + garageIndex;

export interface SaveGarageCar {
  slot_index: number;
  garage_index: number;
  garage_name: string;
  pos_x: number;
  pos_y: number;
  pos_z: number;
  model_id: number;
  handling_flags: number;
  flags: number;
  bulletproof: boolean;
  fireproof: boolean;
  explosion_proof: boolean;
  collision_proof: boolean;
  player_proof: boolean;
  hydraulics: boolean;
  mods: number[];
  color1: number;
  color2: number;
  color3: number;
  color4: number;
  radio: number;
  paintjob: number;
  nitros: number;
}

export interface SavePlayerStats {
  progress_made: number;
  total_progress: number;
  fat: number;
  stamina: number;
  muscle: number;
  max_health_stat: number;
  sex_appeal: number;
  respect: number;
  weapon_pistol: number;
  weapon_silenced: number;
  weapon_deagle: number;
  weapon_shotgun: number;
  weapon_sawnoff: number;
  weapon_spas12: number;
  weapon_uzi: number;
  weapon_mp5: number;
  weapon_ak47: number;
  weapon_m4: number;
  weapon_rifle: number;
  driving_skill: number;
  flying_skill: number;
  lung_capacity: number;
  bike_skill: number;
  cycling_skill: number;
  luck: number;
  gf_denise: number;
  gf_michelle: number;
  gf_helena: number;
  gf_barbara: number;
  gf_katie: number;
  gf_millie: number;
}

export interface SavePickupCollectible {
  index: number;
  kind: "horseshoe" | "oyster" | "snapshot" | "property" | string;
  model_id: number;
  x: number;
  y: number;
  z: number;
  collected: boolean;
}

export interface SavePlayerClothes {
  model_keys: number[];
  texture_keys: number[];
}

export function gtaUppercaseCrc32(str: string): number {
  let crc = 0xffffffff;
  const up = str.trim().toUpperCase();
  for (let i = 0; i < up.length; i++) {
    crc ^= up.charCodeAt(i);
    for (let j = 0; j < 8; j++) {
      crc = (crc & 1) !== 0 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
    }
  }
  return crc >>> 0;
}

export interface SaveGangZone {
  zone_index: number;
  info_index: number;
  name: string;
  label: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  gang_density: number[];
  drug_dealer_counter: number;
  flags: number;
}

export interface SaveCompletionSnapshot {
  tags_sprayed: boolean[];
  tags_count: number;
  collectibles: SavePickupCollectible[];
  script_globals: Record<string, number>;
  stats_extra: Record<string, number>;
}

export interface SaveGangInfo {
  gang_index: number;
  ped_model_override: number;
  weapon1: number;
  weapon2: number;
  weapon3: number;
}

export interface SavePedRelation {
  ped_type: number;
  respect: number;
  like: number;
  ignore: number;
  dislike: number;
  hate: number;
}

export interface SaveCarGenerator {
  index: number;
  slot_id: number;
  model_id: number;
  color1: number;
  color2: number;
  x: number;
  y: number;
  z: number;
  angle: number;
  alarm_chance: number;
  lock_chance: number;
  remaining_spawns: number;
}

export interface SaveWorldPickup {
  index: number;
  model_id: number;
  pickup_type: number;
  flags: number;
  ammo: number;
  x: number;
  y: number;
  z: number;
}

export interface SaveStuntJump {
  index: number;
  x: number;
  y: number;
  z: number;
  reward: number;
  done: boolean;
  found: boolean;
}

export interface SaveEntryExit {
  index: number;
  flags: number;
  linked_id: number;
  enex_id: number;
  unlocked: boolean;
}

export interface SaveRadarBlip {
  index: number;
  color: number;
  entity_handle: number;
  x: number;
  y: number;
  z: number;
  sprite: number;
  flags: number;
  type_display: number;
}

export interface SaveGameData {
  file_path: string;
  file_name: string;
  file_size: number;
  block_count: number;
  checksum_valid: boolean;
  version_id: number;
  version_label: string;
  save_name: string;
  game_hour: number;
  game_minute: number;
  game_weekday: number;
  old_weather?: number;
  new_weather?: number;
  forced_weather?: number;
  interior_id?: number;
  max_wanted_level: number;
  cheated: boolean;
  riot_mode: boolean;
  taxi_nitro: boolean;
  pimp_bonus: boolean;
  lose_stuff_wasted: boolean;
  lose_stuff_busted: boolean;
  pos_x: number;
  pos_y: number;
  pos_z: number;
  health: number;
  armor: number;
  fighting_style?: number;
  allowed_attack_moves?: number;
  weapons: SaveWeaponSlot[];
  money: number;
  money_on_screen: number;
  infinite_run: boolean;
  fast_reload: boolean;
  fireproof: boolean;
  max_health_cap: number;
  max_armor_cap: number;
  free_busted_once: boolean;
  free_wasted_once: boolean;
  enable_driveby: boolean;
  stats: SavePlayerStats;
  garage_cars: SaveGarageCar[];
  completion?: SaveCompletionSnapshot;
  gang_zones?: SaveGangZone[];
  clothes?: SavePlayerClothes;
  raw_float_stats?: number[];
  raw_int_stats?: number[];
  gang_weapons?: SaveGangInfo[];
  ped_relations?: SavePedRelation[];
  car_generators?: SaveCarGenerator[];
  map_zones_visited?: number[];
  map_zones_revealed?: number;
  bought_items?: boolean[];
  free_bombs?: boolean;
  free_resprays?: boolean;
  world_pickups?: SaveWorldPickup[];
  stunt_jumps?: SaveStuntJump[];
  entry_exits?: SaveEntryExit[];
  script_vars_count?: number;
  script_vars_editable?: Record<string, number>;
  radar_blips?: SaveRadarBlip[];
}

export interface SaveGameSummary {
  file_path: string;
  file_name: string;
  slot_number: number | null;
  save_name: string;
  money: number;
  progress_pct: number;
  game_hour: number;
  game_minute: number;
  cheated: boolean;
  checksum_valid: boolean;
  version_label: string;
  file_size: number;
  modified_epoch_secs: number;
  backup_count: number;
}

export interface SaveDirListing {
  dir_path: string;
  exists: boolean;
  saves: SaveGameSummary[];
}

export interface SaveBackupEntry {
  backup_path: string;
  backup_name: string;
  source_file_name: string;
  label: string | null;
  save_name: string;
  money: number;
  file_size: number;
  created_epoch_secs: number;
}

export interface PutGarageCarRequest {
  file_path: string;
  garage_index: number;
  slot_in_garage: number;
  model_id: number;
  color1: number;
  color2: number;
  color3: number;
  color4: number;
  mod_names: string[];
  nitros: number;
  hydraulics: boolean;
  bulletproof: boolean;
  fireproof: boolean;
  explosion_proof: boolean;
  collision_proof: boolean;
  radio: number;
  paintjob: number;
  auto_backup: boolean;
}

export const SAFEHOUSE_GARAGE_NAMES: readonly string[] = [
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

export interface RadarSourcesInfo {
  has_modloader_radar: boolean;
  modloader_tile_count: number;
}

export const savegameApi = {
  getDefaultDir: () => invoke<string>("savegame_get_default_dir"),
  list: (dirPath?: string) =>
    invoke<SaveDirListing>("savegame_list", { dirPath: dirPath ?? null }),
  load: (filePath: string) => invoke<SaveGameData>("savegame_load", { filePath }),
  save: (filePath: string, data: SaveGameData, autoBackup = true) =>
    invoke<string>("savegame_save", { filePath, data, autoBackup }),
  listBackups: (dirPath: string, fileName: string) =>
    invoke<SaveBackupEntry[]>("savegame_list_backups", { dirPath, fileName }),
  createBackup: (filePath: string, label?: string) =>
    invoke<string>("savegame_create_backup", { filePath, label: label ?? null }),
  restoreBackup: (backupPath: string, targetFilePath: string) =>
    invoke<string>("savegame_restore_backup", { backupPath, targetFilePath }),
  deleteBackup: (backupPath: string) =>
    invoke<string>("savegame_delete_backup", { backupPath }),
  cloneSlot: (sourcePath: string, targetSlot: number) =>
    invoke<string>("savegame_clone_slot", { sourcePath, targetSlot }),
  getRadarSources: () => invoke<RadarSourcesInfo>("savegame_get_radar_sources"),
  getRadarMapRgba: (useModloader = true) =>
    invoke<ArrayBuffer>("savegame_get_radar_map_rgba", { useModloader }),
  getHudIconsRgba: () => invoke<ArrayBuffer>("savegame_get_hud_icons_rgba"),
  putGarageCar: (req: PutGarageCarRequest) =>
    invoke<string>("savegame_put_garage_car", { req }),
};

const cachedRadarUrls: Record<string, string> = {};
let cachedHudIcons: Record<string, string> | null = null;

/** Loads and caches the stitched 12x12 in-game radar map (radar00..radar143) as an object URL. */
export async function loadRadarMapUrl(useModloader = true): Promise<string> {
  const key = useModloader ? "modloader" : "official";
  if (cachedRadarUrls[key]) return cachedRadarUrls[key]!;
  const buf = await savegameApi.getRadarMapRgba(useModloader);
  const view = new DataView(buf);
  const w = view.getUint32(0, true);
  const h = view.getUint32(4, true);
  const rgba = new Uint8ClampedArray(buf, 8, w * h * 4);
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D indisponível");
  ctx.putImageData(new ImageData(rgba, w, h), 0, 0);
  const blob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("Falha ao gerar PNG do radar"))), "image/png");
  });
  const url = URL.createObjectURL(blob);
  cachedRadarUrls[key] = url;
  return url;
}

/** Loads and caches all `radar_*` icons from models/hud.txd as PNG data URLs keyed by lowercase texture name. */
export async function loadHudIconsMap(): Promise<Record<string, string>> {
  if (cachedHudIcons) return cachedHudIcons;
  const buf = await savegameApi.getHudIconsRgba();
  const view = new DataView(buf);
  const bytes = new Uint8Array(buf);
  const decoder = new TextDecoder("utf-8");
  const count = view.getUint32(0, true);
  let off = 4;
  const out: Record<string, string> = {};
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx) return out;

  for (let i = 0; i < count && off + 6 <= bytes.length; i++) {
    const nameLen = view.getUint16(off, true);
    off += 2;
    const name = decoder.decode(bytes.subarray(off, off + nameLen));
    off += nameLen;
    const w = view.getUint16(off, true);
    const h = view.getUint16(off + 2, true);
    off += 4;
    const byteLen = w * h * 4;
    if (off + byteLen > bytes.length) break;
    const rgba = new Uint8ClampedArray(buf, off, byteLen);
    off += byteLen;
    if (w > 0 && h > 0) {
      canvas.width = w;
      canvas.height = h;
      ctx.clearRect(0, 0, w, h);
      ctx.putImageData(new ImageData(rgba, w, h), 0, 0);
      out[name] = canvas.toDataURL("image/png");
    }
  }
  cachedHudIcons = out;
  return out;
}
