export interface MapIplSource {
  key: string;
  label: string;
  region: string;
  macro_zone: string;
  is_binary: boolean;
  file_path: string | null;
  img_path: string | null;
  entry_name: string | null;
}

export interface MapIdeFileEntry {
  rel_path: string;
  abs_path: string;
  region: string;
  macro_zone: string;
  model_count: number;
}

export interface MapFilesCatalog {
  root_dir: string | null;
  ipl_sources: MapIplSource[];
  ide_files: MapIdeFileEntry[];
}

export interface MapInstance {
  uid: number;
  source_key: string;
  id: number;
  model_name: string;
  txd_name: string;
  interior: number;
  pos: [number, number, number];
  rot: [number, number, number, number];
  lod: number;
  source_ide: string | null;
  draw_distance: number | null;
  flags: number | null;
  time_on: number | null;
  time_off: number | null;
}

export type TimecycZone = "LA" | "SF" | "LV" | "Country" | "Desert";

export interface TimecycEntry {
  ambient: [number, number, number];
  ambient_obj: [number, number, number];
  direct_light: [number, number, number];
  sky_top: [number, number, number];
  sky_bottom: [number, number, number];
  sun_core: [number, number, number];
  sun_corona: [number, number, number];
  sun_size: number;
  far_clip: number;
  fog_start: number;
  low_clouds: [number, number, number];
  bottom_clouds: [number, number, number];
  water_rgba: [number, number, number, number];
  dir_mult: number;
}

export interface TimecycWeather {
  id: number;
  name: string;
  zone: string;
  hours: TimecycEntry[];
}

export interface TimecycData {
  source_label: string;
  is_fallback: boolean;
  hour_slots: number[];
  weathers: TimecycWeather[];
}
