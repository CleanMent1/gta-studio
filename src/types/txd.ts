export type RasterFormat =
  | "Default"
  | "C1555"
  | "C565"
  | "C4444"
  | "Lum8"
  | "C8888"
  | "C888"
  | "D16"
  | "D24"
  | "D32"
  | "C555";

export type Compression = "None" | "Dxt1" | "Dxt3" | "Dxt5";
export type PaletteType = "None" | "Pal4" | "Pal8";

export type FilterMode =
  | "None"
  | "Nearest"
  | "Linear"
  | "MipNearest"
  | "MipLinear"
  | "LinearMipNearest"
  | "LinearMipLinear";

export type AddressingMode = "None" | "Wrap" | "Mirror" | "Clamp" | "Border";

export type ChannelViewMode = "mixed" | "rgb" | "alpha";

export interface TextureHeaderDebug {
  platform_id: number;
  filter_flags: number;
  raster_format_raw: number;
  d3d_format_or_alpha: number;
  depth: number;
  mipmap_count: number;
  raster_type: number;
  compression_or_flags: number;
}

export interface TextureMeta {
  index: number;
  name: string;
  mask_name: string;
  width: number;
  height: number;
  mipmap_count: number;
  mip_dimensions: [number, number][];
  depth: number;
  raster_format: RasterFormat;
  raster_label: string;
  compression: Compression;
  palette_type: PaletteType;
  has_alpha: boolean;
  is_power_of_two: boolean;
  filter_mode: FilterMode;
  u_addressing: AddressingMode;
  v_addressing: AddressingMode;
  auto_mipmaps: boolean;
  sky_mipmap_val: number | null;
  header_debug: TextureHeaderDebug;
}

export interface ImgOrigin {
  img_path: string;
  img_name: string;
  entry_name: string;
}

export interface TxdState {
  file_path: string | null;
  file_name: string;
  img_origin: ImgOrigin | null;
  dirty: boolean;
  platform_id: number;
  platform_name: string;
  rw_version: string;
  rw_version_hex: string;
  game_preset: string;
  can_undo: boolean;
  can_redo: boolean;
  warnings: string[];
  textures: TextureMeta[];
}

export interface GameVersionPreset {
  id: string;
  name: string;
  platform: string;
  platform_id: number;
  rw_version_str: string;
  rw_version_hex: string;
}

export interface DecodedRgba {
  width: number;
  height: number;
  rgba: Uint8ClampedArray;
}

export interface AddTextureInput {
  path: string;
  name?: string;
  mask_name?: string;
  compression: Compression;
  raster_format: RasterFormat;
  palette_type: PaletteType;
  gen_mipmaps: boolean;
  max_mip_levels?: number | null;
}

export interface UpdateTexturePropsInput {
  index: number;
  name: string;
  mask_name: string;
  has_alpha: boolean;
  compression: Compression;
  raster_format: RasterFormat;
  palette_type: PaletteType;
  filter_mode: FilterMode;
  u_addressing: AddressingMode;
  v_addressing: AddressingMode;
  auto_mipmaps: boolean;
}
