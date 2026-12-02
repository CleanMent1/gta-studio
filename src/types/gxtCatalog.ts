export type GxtLineContext =
  | "cutscene"
  | "ingame"
  | "objective"
  | "tip"
  | "fail"
  | "ui";

export interface GxtSpeakerInfo {
  id: string;
  name: string;
  short_name: string;
  model: string;
  txd: string;
  fallback_model: string;
  fallback_txd: string;
  color: string;
}

export interface GxtOrderedEntry {
  /** CRC32 (JAMCRC) unsigned 32-bit hash matching GxtEntry.hash */
  h: number;
  /** 1-based chronological sequence order within the mission */
  o: number;
  /** Semantic context */
  c: GxtLineContext;
  /** Resolved speaker ID from catalog.speakers */
  s?: string;
  /** Raw speaker name from script when not in main speaker registry */
  sn?: string;
  /** Scene or section label (e.g. "Intro", "Gameplay", "Outro") */
  sc?: string;
}

export interface GxtCatalogMission {
  table: string;
  title: string;
  giver: string;
  wiki_slug?: string | null;
  wiki_matched?: number;
  total_entries?: number;
  ordered_entries?: GxtOrderedEntry[];
}

export interface GxtCatalogGroup {
  id: string;
  title: string;
  icon?: string;
  tables: GxtCatalogMission[];
}

export interface GxtMainSubgroup {
  id: string;
  title: string;
  icon?: string;
  key_prefixes: string[];
  description?: string;
}

export interface GxtCatalogOrder {
  version: number;
  generated_at?: string;
  speakers: Record<string, GxtSpeakerInfo>;
  groups: GxtCatalogGroup[];
  main_subgroups: GxtMainSubgroup[];
  stats?: {
    total_mission_entries: number;
    wiki_scripts_found: number;
    wiki_lines_matched: number;
  };
}

export interface GxtAudioSfxEntry {
  t: "sfx";
  /** 1-based bank index in audio/SFX/SCRIPT */
  b: number;
  /** 1-based sound index inside the bank */
  s: number;
}

export interface GxtAudioCutsceneEntry {
  t: "cut";
  /** 1-based track index in audio/streams/CUTSCENE */
  tr: number;
  /** Cutscene internal name (e.g. "SWEET3A") */
  cn: string;
  /** Start timestamp in milliseconds */
  ms: number;
  /** Duration in milliseconds */
  dur: number;
}

export type GxtAudioEntry = GxtAudioSfxEntry | GxtAudioCutsceneEntry;

export interface GxtAudioMap {
  version: number;
  stats: {
    cutscene_tracks: number;
    cutscene_lines: number;
    sfx_lines: number;
    total_mapped: number;
  };
  by_hash: Record<string, GxtAudioEntry>;
}
