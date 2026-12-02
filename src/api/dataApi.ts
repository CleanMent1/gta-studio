import { invoke } from "@tauri-apps/api/core";
import type { ModLoaderSaveResult } from "./modloaderApi";

export type DataGroupKind = "cargrp" | "pedgrp";
export type DataEditorKind =
  | DataGroupKind
  | "peds_ide"
  | "ped_stats"
  | "ped_relations"
  | "popcycle"
  | "carcols"
  | "handling"
  | "vehicles_ide"
  | "weapon_dat"
  | "melee_dat"
  | "shopping_dat";

export interface DataFileInfo {
  file_name: string;
  abs_path: string;
  size_bytes: number;
  category: string;
  description: string;
  editor_kind: DataEditorKind | null;
  modloader_override_path: string | null;
}

export interface DataFolderCatalog {
  gta_root: string | null;
  data_dir: string | null;
  files: DataFileInfo[];
}

export interface DataGroupRow {
  index: number;
  comment: string;
  label_pt: string;
  category: "popcycle" | "gang" | "special" | "cheat" | string;
  city: "LS" | "SF" | "LV" | null;
  members: string[];
}

export interface DataGroupFile {
  kind: DataGroupKind;
  file_name: string;
  file_path: string;
  vanilla_limit: number;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  groups: DataGroupRow[];
}

export interface PedVoiceInfo {
  voice_name: string;
  sfx_archive: string;
  bank_1based: number;
  audio_ped_type: string;
  category_label: string;
}

export interface PedIdeEntry {
  id: number;
  model_name: string;
  txd_name: string;
  default_ped_type: string;
  behavior: string;
  anim_group: string;
  cars_can_drive_mask: number;
  flags: number;
  anim_file: string;
  radio1: number;
  radio2: number;
  audio_ped_type: string;
  voice1: string;
  voice2: string;
  comments_before: string[];
  inline_comment: string | null;
}

export interface PedIdeFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  trailing_lines: string[];
  entries: PedIdeEntry[];
}

export interface PedStatEntry {
  index: number;
  name: string;
  flee_distance: number;
  heading_change_rate: number;
  fear: number;
  temper: number;
  lawfulness: number;
  sexiness: number;
  attack_strength: number;
  defend_weakness: number;
  shooting_rate: number;
  default_decision_maker: number;
}

export interface PedStatsFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  entries: PedStatEntry[];
}

export interface PedRelationGroup {
  ped_type: string;
  respect: string[];
  like: string[];
  dislike: string[];
  hate: string[];
}

export interface PedRelationsFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  groups: PedRelationGroup[];
}

export interface PedStudioLoadResponse {
  peds_ide: PedIdeFile;
  ped_stats: PedStatsFile | null;
  ped_relations: PedRelationsFile | null;
  voices: PedVoiceInfo[];
  ped_types: string[];
  behaviors: string[];
  anim_groups: string[];
  anim_files: string[];
}

export interface PopCycleTimeRow {
  slot_index: number;
  time_label: string;
  max_peds: number;
  max_cars: number;
  dealers_pct: number;
  gang_pct: number;
  cops_pct: number;
  other_pct: number;
  workers: number;
  business: number;
  clubbers: number;
  farmers: number;
  beachfolk: number;
  parkfolk: number;
  casual_rich: number;
  casual_average: number;
  casual_poor: number;
  prozzies: number;
  criminals: number;
  golfers: number;
  servants: number;
  aircrew: number;
  entertainers: number;
  oot_fact: number;
  desertfolk: number;
  aircrew_runway: number;
}

export interface PopCycleSchedule {
  schedule_type: "Weekday" | "Weekend" | string;
  rows: PopCycleTimeRow[];
}

export interface PopCycleZone {
  zone_key: string;
  label_pt: string;
  description_pt: string;
  weekday: PopCycleSchedule;
  weekend: PopCycleSchedule;
}

export interface PopCycleFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  zones: PopCycleZone[];
}

export interface CarColor {
  id: number;
  r: number;
  g: number;
  b: number;
  name: string;
  radio_voice: string;
  hex: string;
}

export interface CarColorVariation {
  colors: number[];
}

export interface CarColEntry {
  vehicle_name: string;
  is_quad: boolean;
  variations: CarColorVariation[];
}

export interface CarColsFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  colors: CarColor[];
  cars: CarColEntry[];
}

export interface VehicleHandlingEntry {
  vehicle_identifier: string;
  f_mass: number;
  f_turn_mass: number;
  f_drag_mult: number;
  centre_of_mass_x: number;
  centre_of_mass_y: number;
  centre_of_mass_z: number;
  n_percent_submerged: number;
  f_traction_multiplier: number;
  f_traction_loss: number;
  f_traction_bias: number;
  transmission_gears: number;
  transmission_max_velocity: number;
  transmission_engine_acceleration: number;
  transmission_engine_inertia: number;
  transmission_drive_type: string;
  transmission_engine_type: string;
  f_brake_deceleration: number;
  f_brake_bias: number;
  b_abs: number;
  f_steering_lock: number;
  f_suspension_force_level: number;
  f_suspension_damping_level: number;
  f_suspension_high_spd_com_damp: number;
  f_suspension_upper_limit: number;
  f_suspension_lower_limit: number;
  f_suspension_bias: number;
  f_suspension_anti_dive: number;
  f_seat_offset_distance: number;
  f_collision_damage_multiplier: number;
  n_monetary_value: number;
  model_flags: string;
  handling_flags: string;
  front_lights: number;
  rear_lights: number;
  anim_group: number;
}

export interface BikeHandlingEntry {
  vehicle_identifier: string;
  lean_fwd_com: number;
  lean_fwd_force: number;
  lean_bak_com: number;
  lean_back_force: number;
  max_lean: number;
  full_anim_lean: number;
  des_lean: number;
  speed_steer: number;
  slip_steer: number;
  no_player_com_z: number;
  wheelie_ang: number;
  stoppie_ang: number;
  wheelie_steer: number;
  wheelie_stab_mult: number;
  stoppie_stab_mult: number;
}

export interface FlyingHandlingEntry {
  vehicle_identifier: string;
  thrust: number;
  thrust_fall_off: number;
  yaw: number;
  yaw_stab: number;
  side_slip: number;
  roll: number;
  roll_stab: number;
  pitch: number;
  pitch_stab: number;
  form_lift: number;
  attack_lift: number;
  gear_up_r: number;
  gear_down_l: number;
  wind_mult: number;
  move_res: number;
  turn_res_x: number;
  turn_res_y: number;
  turn_res_z: number;
  speed_res_x: number;
  speed_res_y: number;
  speed_res_z: number;
}

export interface BoatHandlingEntry {
  vehicle_identifier: string;
  thrust_y: number;
  thrust_z: number;
  thrust_app_z: number;
  aq_plane_force: number;
  aq_plane_limit: number;
  aq_plane_offset: number;
  wave_audio_mult: number;
  move_res_x: number;
  move_res_y: number;
  move_res_z: number;
  turn_res_x: number;
  turn_res_y: number;
  turn_res_z: number;
  behind_cam_height: number;
}

export interface AnimGroupEntry {
  group_id: number;
  raw_line: string;
}

export interface HandlingFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  vehicles: VehicleHandlingEntry[];
  bikes: BikeHandlingEntry[];
  flying: FlyingHandlingEntry[];
  boats: BoatHandlingEntry[];
  anim_groups: AnimGroupEntry[];
  other_lines: string[];
}

export interface VehiclesIdeFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  header_comments: string[];
  vehicles: VehicleIdeEntry[];
  other_lines: string[];
}

export interface VehicleIdeEntry {
  id: number;
  model_name: string;
  txd_name: string;
  veh_type: string;
  handling_id: string;
  game_name: string;
  anims: string;
  veh_class: string;
  frequency: number;
  flags: number;
  comprules: string;
  wheel_model_id: number | null;
  wheel_scale_front: number | null;
  wheel_scale_rear: number | null;
  wheel_upgrade_class: number | null;
}

export interface MeleeWeaponEntry {
  weapon_type: string;
  fire_type: string;
  target_range: number;
  weapon_range: number;
  model_id1: number;
  model_id2: number;
  slot: number;
  base_combo: string;
  num_combos: number;
  flags: string;
  stealth_anim_grp: string;
}

export interface ProjectileData {
  speed: number;
  radius: number;
  lifespan: number;
  spread: number;
}

export interface GunWeaponEntry {
  weapon_type: string;
  fire_type: string;
  target_range: number;
  weapon_range: number;
  model_id1: number;
  model_id2: number;
  slot: number;
  anim_group: string;
  ammo_clip: number;
  damage: number;
  fire_offset_x: number;
  fire_offset_y: number;
  fire_offset_z: number;
  skill_level: number;
  req_stat_level: number;
  accuracy: number;
  move_speed: number;
  anim_loop_start: number;
  anim_loop_end: number;
  anim_loop_fire: number;
  anim_loop2_start: number;
  anim_loop2_end: number;
  anim_loop2_fire: number;
  breakout_time: number;
  flags: string;
  projectile?: ProjectileData | null;
}

export interface AimOffsetEntry {
  anim_group: string;
  aim_x: number;
  aim_z: number;
  duck_x: number;
  duck_z: number;
  reload_a: number;
  reload_b: number;
  crouch_reload_a: number;
  crouch_reload_b: number;
}

export interface WeaponDatFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  melee_weapons: MeleeWeaponEntry[];
  gun_weapons: GunWeaponEntry[];
  aim_offsets: AimOffsetEntry[];
}

export interface HitLevelEntry {
  level_name: string;
  x: number;
  y: number;
  z: number;
}

export interface MeleeAttackMove {
  move_type: string;
  hit_frame: number;
  chain_frame: number;
  radius: number;
  hit_level: string;
  damage: number;
  hit_anim: number;
  alt_hit_anim: number;
  ground_loop?: number | null;
}

export interface MeleeBlockMove {
  hit_frame: number;
  chain_frame: number;
}

export interface MeleeComboEntry {
  name: string;
  anim_group: string;
  ranges: number;
  attacks: MeleeAttackMove[];
  block?: MeleeBlockMove | null;
  flags: string;
}

export interface MeleeDatFile {
  file_path: string;
  modloader_path: string | null;
  loaded_from_modloader: boolean;
  hit_levels: HitLevelEntry[];
  combos: MeleeComboEntry[];
}

export type ShoppingItemKind =
  | "carmod"
  | "cloth"
  | "haircut"
  | "tattoo"
  | "food"
  | "weapon"
  | "furniture"
  | "gifts"
  | "property"
  | "custom";

export interface ShoppingItem {
  kind: ShoppingItemKind;
  name: string;
  nametag: string;
  model_name?: string | null;
  item_type_id?: number | null;
  item_type_id2?: string | null;
  ammo?: number | null;
  stat1_name: string;
  stat1_val: number;
  stat2_name: string;
  stat2_val: number;
  price: number;
}

export interface ShopSection {
  name: string;
  comment?: string | null;
  shop_type: string;
  items: string[];
}

export interface ShoppingDatFile {
  prices: ShoppingItem[];
  shops: ShopSection[];
}

export interface CarmodLink {
  part_a: string;
  part_b: string;
}

export interface CarmodVehicle {
  vehicle_name: string;
  parts: string[];
}

export interface CarmodWheel {
  class_id: number;
  wheels: string[];
}

export interface CarmodsFile {
  links: CarmodLink[];
  mods: CarmodVehicle[];
  wheels: CarmodWheel[];
}

export interface ShoppingDatDto {
  file: ShoppingDatFile;
  carmods: CarmodsFile;
  part_to_vehicles: Record<string, string[]>;
  active_path: string;
  source: string;
  is_modloader: boolean;
}

export const dataApi = {
  listFiles: () => invoke<DataFolderCatalog>("data_list_files"),
  loadGroupFile: (kind: DataGroupKind, preferModloader: boolean) =>
    invoke<DataGroupFile>("data_load_group_file", { kind, preferModloader }),
  saveGroupFileDirect: (file: DataGroupFile) =>
    invoke<string>("data_save_group_file_direct", { file }),
  saveGroupFileModLoader: (file: DataGroupFile) =>
    invoke<ModLoaderSaveResult>("data_save_group_file_modloader", { file }),
  loadPedStudio: (preferModloader: boolean) =>
    invoke<PedStudioLoadResponse>("data_load_ped_studio", { preferModloader }),
  savePedStudioDirect: (params: {
    pedsIde: PedIdeFile | null;
    pedStats: PedStatsFile | null;
    pedRelations: PedRelationsFile | null;
  }) => invoke<string>("data_save_ped_studio_direct", params),
  savePedStudioModLoader: (params: {
    pedsIde: PedIdeFile | null;
    pedStats: PedStatsFile | null;
    pedRelations: PedRelationsFile | null;
  }) => invoke<ModLoaderSaveResult>("data_save_ped_studio_modloader", params),
  loadPopCycle: (preferModloader: boolean) =>
    invoke<PopCycleFile>("data_load_popcycle", { preferModloader }),
  savePopCycleDirect: (file: PopCycleFile) =>
    invoke<string>("data_save_popcycle_direct", { file }),
  savePopCycleModLoader: (file: PopCycleFile) =>
    invoke<ModLoaderSaveResult>("data_save_popcycle_modloader", { file }),
  loadCarCols: (preferModloader: boolean) =>
    invoke<CarColsFile>("data_load_carcols", { preferModloader }),
  saveCarColsDirect: (file: CarColsFile) =>
    invoke<string>("data_save_carcols_direct", { file }),
  saveCarColsModLoader: (file: CarColsFile) =>
    invoke<ModLoaderSaveResult>("data_save_carcols_modloader", { file }),
  loadHandling: (preferModloader: boolean) =>
    invoke<HandlingFile>("data_load_handling", { preferModloader }),
  saveHandlingDirect: (file: HandlingFile) =>
    invoke<string>("data_save_handling_direct", { file }),
  saveHandlingModLoader: (file: HandlingFile) =>
    invoke<ModLoaderSaveResult>("data_save_handling_modloader", { file }),
  loadVehiclesIde: (preferModloader: boolean) =>
    invoke<VehiclesIdeFile>("data_load_vehicles_ide", { preferModloader }),
  saveVehiclesIdeDirect: (file: VehiclesIdeFile) =>
    invoke<string>("data_save_vehicles_ide_direct", { file }),
  saveVehiclesIdeModLoader: (file: VehiclesIdeFile) =>
    invoke<ModLoaderSaveResult>("data_save_vehicles_ide_modloader", { file }),
  loadWeaponDat: (preferModloader: boolean) =>
    invoke<WeaponDatFile>("data_load_weapon_dat", { preferModloader }),
  saveWeaponDatDirect: (file: WeaponDatFile) =>
    invoke<string>("data_save_weapon_dat_direct", { file }),
  saveWeaponDatModLoader: (file: WeaponDatFile) =>
    invoke<ModLoaderSaveResult>("data_save_weapon_dat_modloader", { file }),
  loadMeleeDat: (preferModloader: boolean) =>
    invoke<MeleeDatFile>("data_load_melee_dat", { preferModloader }),
  saveMeleeDatDirect: (file: MeleeDatFile) =>
    invoke<string>("data_save_melee_dat_direct", { file }),
  saveMeleeDatModLoader: (file: MeleeDatFile) =>
    invoke<ModLoaderSaveResult>("data_save_melee_dat_modloader", { file }),
  loadShoppingDat: (preferModloader: boolean) =>
    invoke<ShoppingDatDto>("data_load_shopping_dat", { preferModloader }),
  saveShoppingDatDirect: (file: ShoppingDatFile) =>
    invoke<string>("data_save_shopping_dat_direct", { file }),
  saveShoppingDatModLoader: (file: ShoppingDatFile) =>
    invoke<ModLoaderSaveResult>("data_save_shopping_dat_modloader", { file }),
  getTattooTextureRgba: async (
    tattooName: string
  ): Promise<{ width: number; height: number; rgba: Uint8ClampedArray }> => {
    const buffer = await invoke<ArrayBuffer>("data_get_tattoo_texture_rgba", {
      tattooName,
    });
    const view = new DataView(buffer);
    const width = view.getUint32(0, true);
    const height = view.getUint32(4, true);
    const rgba = new Uint8ClampedArray(buffer, 8, width * height * 4);
    return { width, height, rgba };
  },
};
