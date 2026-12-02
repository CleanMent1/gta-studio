import { invoke } from "@tauri-apps/api/core";
import type { MapInstance } from "../types/map";

/** One `enex` line of a text `.ipl` (an entrance/exit marker). */
export interface EnexEntry {
  uid: number;
  /** Game `.ipl` the entry belongs to. */
  source_file: string;
  enter_pos: [number, number, number];
  /** Rotation of the entrance area, radians. */
  enter_rot: number;
  size: [number, number];
  unknown: number;
  /** Where the player appears when arriving through this marker. */
  exit_pos: [number, number, number];
  /** Player heading at `exit_pos`, degrees (0 = north, counter-clockwise). */
  exit_angle: number;
  /** Interior this marker lives in (0 = outside). */
  interior: number;
  flags: number;
  name: string;
  sky: number;
  num_peds: number;
  time_on: number;
  time_off: number;
  raw?: string | null;
}

export interface EnexFile {
  path: string;
  label: string;
  modloader_path: string | null;
  count: number;
}

export interface EnexLimitInfo {
  vanilla: number;
  adjuster: { value: number; file: string; line: string } | null;
  total: number;
}

export interface EnexList {
  entries: EnexEntry[];
  files: EnexFile[];
  limit: EnexLimitInfo;
  /** Path of the game's 3D marker model (models/generic/arrow.dff), when found. */
  marker_dff: string | null;
}

export const enexApi = {
  list: () => invoke<EnexList>("enex_list"),
  save: (file: string, entries: EnexEntry[], target: "modloader" | "game") =>
    invoke<string>("enex_save", { file, entries, target }),
  regionInstances: (center: [number, number, number], radius: number) =>
    invoke<MapInstance[]>("enex_region_instances", { center, radius }),
};

/** Flag bits of an ENEX (CEntryExit flags in GTA SA). */
export const ENEX_FLAGS: Array<{ bit: number; label: string }> = [
  { bit: 0x1, label: "Interior desconhecido" },
  { bit: 0x2, label: "Par desconhecido" },
  { bit: 0x4, label: "Cria par ligado" },
  { bit: 0x8, label: "Interior de recompensa" },
  { bit: 0x10, label: "Entrada de recompensa usada" },
  { bit: 0x20, label: "Carros e aeronaves" },
  { bit: 0x40, label: "Bicicletas e motos" },
  { bit: 0x80, label: "Bloqueia a pé" },
  { bit: 0x100, label: "Aceita grupo de NPCs" },
  { bit: 0x200, label: "Encontro (comida)" },
  { bit: 0x400, label: "Assalto (desconhecido)" },
  { bit: 0x800, label: "Desativa a saída" },
  { bit: 0x1000, label: "Acesso de assalto" },
  { bit: 0x2000, label: "Entrou sem sair" },
  { bit: 0x4000, label: "Ativado" },
  { bit: 0x8000, label: "Apagar ENEX" },
];

/** Markers linked to `e` (same name, case-insensitive), other than itself. */
export function enexLinked(e: EnexEntry, all: EnexEntry[]): EnexEntry[] {
  const n = e.name.trim().toLowerCase();
  if (!n) return [];
  const same = all.filter((o) => o.uid !== e.uid && o.name.trim().toLowerCase() === n);
  // The destination is in another interior; fall back to any other marker with the name.
  const other = same.filter((o) => o.interior !== e.interior);
  return other.length > 0 ? other : same;
}

/** Unit vector (GTA X/Y) the player faces at a heading in degrees. */
export function headingDir(deg: number): [number, number] {
  const r = (deg * Math.PI) / 180;
  return [-Math.sin(r), Math.cos(r)];
}
