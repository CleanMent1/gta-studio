import type { PaletteType, TextureMeta } from "./txd";

export type ImgVersion = "V1" | "V2";

export interface ImgTxdInfo {
  entry_index: number;
  entry_name: string;
  platform_id: number;
  platform_name: string;
  rw_version: string;
  rw_version_hex: string;
  game_preset: string;
  warnings: string[];
  textures: TextureMeta[];
}

export interface ImgEntry {
  index: number;
  name: string;
  offset_sectors: number;
  size_sectors: number;
  offset_bytes: number;
  size_bytes: number;
  ext: string;
}

export interface ImgState {
  img_path: string;
  img_name: string;
  dir_path: string | null;
  version: ImgVersion;
  file_size: number;
  entry_count: number;
  entries: ImgEntry[];
}

export interface ImgOverlap {
  first_index: number;
  first_name: string;
  second_index: number;
  second_name: string;
  overlap_sectors: number;
}

export interface ImgIntegrityReport {
  version: ImgVersion;
  entry_count: number;
  file_size_bytes: number;
  total_sectors: number;
  used_sectors: number;
  unused_sectors: number;
  wasted_bytes: number;
  fragmentation_percent: number;
  overlaps: ImgOverlap[];
  out_of_bounds: [number, string][];
  invalid_names: [number, string][];
  duplicate_names: string[];
  is_healthy: boolean;
}

export type ImgEntryDiffStatus = "intact" | "modified" | "added";

export interface ImgEntryDiffItem {
  index: number;
  name: string;
  status: ImgEntryDiffStatus;
  current_sectors: number;
  current_bytes: number;
  current_crc32: string;
  vanilla_sectors: number | null;
  vanilla_bytes: number | null;
  vanilla_crc32: string | null;
  size_delta_bytes: number;
  same_sector_size: boolean;
}

export interface ImgMissingVanillaItem {
  name: string;
  vanilla_sectors: number;
  vanilla_bytes: number;
  vanilla_crc32: string;
}

export interface ImgVanillaDiffReport {
  img_name: string;
  reference_source: string;
  total_current: number;
  total_vanilla: number;
  intact_count: number;
  modified_count: number;
  added_count: number;
  removed_count: number;
  is_completely_vanilla: boolean;
  items: ImgEntryDiffItem[];
  missing_entries: ImgMissingVanillaItem[];
}

export type MassExportLayout =
  | "TextureNameOnly"
  | "PrefixedWithTxd"
  | "SeparateFolders";

export interface MassExportOptions {
  input_root: string;
  output_root: string;
  format_ext: string;
  layout: MassExportLayout;
  include_img_archives: boolean;
  tolerant_block_lengths: boolean;
}

export interface MassConvertOptions {
  input_root: string;
  output_root: string;
  target_platform_id: number;
  target_rw_version: string;
  compress_textures: boolean;
  prefer_dxt5_for_alpha: boolean;
  generate_mipmaps: boolean;
  clear_mipmaps: boolean;
  max_mip_levels: number | null;
  improve_filtering: boolean;
  reconstruct_img_archives: boolean;
  tolerant_block_lengths: boolean;
}

export interface MassBuildOptions {
  input_root: string;
  output_root: string;
  target_platform_id: number;
  target_rw_version: string;
  compress_textures: boolean;
  prefer_dxt5_for_alpha: boolean;
  palettized: boolean;
  palette_type: PaletteType;
  generate_mipmaps: boolean;
  max_mip_levels: number | null;
}

export interface BatchSummary {
  files_processed: number;
  textures_processed: number;
  img_archives_processed: number;
  errors: string[];
}
