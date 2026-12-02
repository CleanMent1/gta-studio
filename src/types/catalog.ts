export type ModelCategory =
  | "Ped"
  | "Vehicle"
  | "Weapon"
  | "VehMod"
  | "Object"
  | "TimeObject"
  | "AnimObject"
  | "Hier";

export type GtaGame = "GtaSa" | "GtaVc" | "Gta3" | "Unknown";

export interface CatalogModel {
  id: number;
  category: ModelCategory;
  model_name: string;
  txd_name: string;
  game_display_name: string | null;
  source_ide: string;
  region: string;
  macro_zone: string;
  ipl_regions: string[];
  ipl_instance_count: number;
  draw_distance: number | null;
  flags: number | null;
  time_on: number | null;
  time_off: number | null;
  anim_file: string | null;
  anim_group: string | null;
  ped_type: string | null;
  veh_type: string | null;
  handling_id: string | null;
  veh_class: string | null;
  wheel_scale: number | null;
}

export interface RegionTxdEntry {
  txd_name: string;
  dff_count: number;
}

export interface RegionSummary {
  id: string;
  label: string;
  macro_zone: string;
  source_ide: string | null;
  ide_model_count: number;
  ipl_model_count: number;
  total_unique_models: number;
  txds: RegionTxdEntry[];
}

export interface GameFileEntry {
  name: string;
  rel_path: string;
  abs_path: string;
  size_bytes: number;
}

export interface GameIfpEntry {
  name: string;
  source_label: string;
  file_path: string | null;
  img_path: string | null;
  entry_name: string | null;
  size_bytes: number;
}

export interface GameCatalog {
  game: GtaGame;
  game_name: string;
  is_offline_fallback: boolean;
  root_dir: string | null;
  models: CatalogModel[];
  regions: RegionSummary[];
  txd_parents: Record<string, string>;
  img_paths: string[];
  img_files: GameFileEntry[];
  standalone_txds: GameFileEntry[];
  ifp_entries: GameIfpEntry[];
  col_paths: string[];
  ipl_paths: string[];
  ide_files_loaded: number;
  ipl_files_indexed: number;
  gxt_entries_loaded: number;
}

export interface TxdRelationInfo {
  txd_name: string;
  parent_chain: string[];
  referencing_models: CatalogModel[];
}

export interface DffInspection {
  rw_version: string;
  rw_version_hex: string;
  frame_count: number;
  geometry_count: number;
  total_vertices: number;
  total_triangles: number;
  diffuse_textures: string[];
  alpha_masks: string[];
  env_spec_textures: string[];
  has_skin_plg: boolean;
  has_hanim_plg: boolean;
  has_night_vert_colors: boolean;
  has_2dfx: boolean;
  has_embedded_col: boolean;
}

export interface DffCheckMatch {
  name: string;
  kind: "diffuse" | "alpha" | "spec";
  found_in_txd: boolean;
  note: string | null;
}

export interface DffCheckReport {
  dff_name: string;
  txd_name: string | null;
  inspection: DffInspection;
  dff_textures: DffCheckMatch[];
  unused_in_txd: string[];
  missing_count: number;
  matched_count: number;
}

export interface DecompiledIpl {
  is_binary: boolean;
  inst_count: number;
  cars_count: number;
  text: string;
}
