/** One directed link of an editable path node. */
export interface EditLink {
  /** Key of the linked node. */
  to: number;
  /** Key of the navi (lane) node; null for pedestrian links. */
  navi: number | null;
  length: number;
  intersection_flags: number;
}

/** Editable path node. Loaded keys are `area << 16 | id`; new keys start at FIRST_NEW_KEY. */
export interface EditNode {
  key: number;
  is_vehicle: boolean;
  pos: [number, number, number];
  width: number;
  flood_fill: number;
  /** Bits 0-3 (link count) are recomputed on save. */
  flags: number;
  links: EditLink[];
}

/** Editable navi (lane) node shared by both directions of a vehicle link. */
export interface EditNavi {
  key: number;
  pos: [number, number];
  /** Unit direction pointing at `target`. */
  dir: [number, number];
  /** Bits 0-7 median width ×8, 8-10 lanes against dir, 11-13 lanes along dir, 16-17 traffic light. */
  flags: number;
  target: number;
}

export interface PathGraph {
  nodes: EditNode[];
  navis: EditNavi[];
}

export interface PathAreaSource {
  area: number;
  kind: "modloader" | "img" | "loose" | "missing";
  label: string;
  location: string | null;
  node_count: number;
}

export interface PathEditorLoad {
  graph: PathGraph;
  areas: PathAreaSource[];
  total_nodes: number;
  vehicle_nodes: number;
  ped_nodes: number;
}

export interface PathEditorSave {
  written: string[];
  changed_areas: number[];
  warnings: string[];
  summary: string;
  modloader_installed: boolean;
  reloaded: PathEditorLoad;
}

export const FIRST_NEW_KEY = 64 << 16;
