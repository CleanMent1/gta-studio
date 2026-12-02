export interface DffFrame {
  index: number;
  name: string;
  parent_index: number;
  rotation: number[]; // 9 floats
  position: number[]; // 3 floats
  flags: number;
  bone_id: number | null;
}

export interface DffMaterial {
  color: [number, number, number, number];
  ambient: number;
  specular: number;
  diffuse: number;
  diffuse_texture: string | null;
  alpha_mask: string | null;
  env_spec_texture: string | null;
  filter_mode: number;
  u_addressing: number;
  v_addressing: number;
}

export interface DffMaterialSplit {
  material_index: number;
  indices: number[];
}

export interface Dff2dfxEffect {
  position: [number, number, number];
  effect_type: number;
  type_name: string;
  color: [number, number, number, number] | null;
  corona_far_clip: number | null;
  pointlight_range: number | null;
  corona_size: number | null;
  shadow_size: number | null;
  corona_tex: string | null;
  shadow_tex: string | null;
}

export interface DffBoneEntry {
  bone_id: number;
  bone_index: number;
  flags: number;
  frame_index: number | null;
  frame_name: string | null;
}

export interface DffSkinData {
  num_bones: number;
  max_weights_per_vertex: number;
  bone_indices: number[];
  bone_weights: number[];
  inverse_bind_matrices: number[];
}

export interface DffGeometry {
  index: number;
  flags: number;
  modulate_material_color: boolean;
  positions: number[];
  normals: number[];
  uvs: number[];
  day_colors: number[];
  night_colors: number[];
  bounding_sphere: [number, number, number, number];
  materials: DffMaterial[];
  splits: DffMaterialSplit[];
  effects_2dfx: Dff2dfxEffect[];
  has_skin_plg: boolean;
  skin: DffSkinData | null;
  vertex_count: number;
  triangle_count: number;
}

export interface DffAtomic {
  index: number;
  frame_index: number;
  geometry_index: number;
  flags: number;
}

export interface DffClump {
  rw_version: string;
  rw_version_hex: string;
  frames: DffFrame[];
  geometries: DffGeometry[];
  atomics: DffAtomic[];
  bone_hierarchy: DffBoneEntry[];
  /** CJ models (`player.img`): Normal/Fat/Ripped meshes the game blends by the fat and muscle stats. */
  body_builds?: DffBodyBuilds;
}

/** Positions and normals of one geometry in one CJ body build. */
export interface DffBuildMesh {
  positions: number[];
  normals: number[];
}

/** The three CJ body builds, indexed like `DffClump.geometries`. */
export interface DffBodyBuilds {
  normal: DffBuildMesh[];
  fat: DffBuildMesh[];
  ripped: DffBuildMesh[];
}

export interface ColBounds {
  min: [number, number, number];
  max: [number, number, number];
  sphere_center: [number, number, number];
  sphere_radius: number;
}

export interface ColSphere {
  center: [number, number, number];
  radius: number;
  material: number;
  flags: number;
  light: number;
}

export interface ColBox {
  min: [number, number, number];
  max: [number, number, number];
  material: number;
  flags: number;
  light: number;
}

export interface ColModel {
  version: "Col1" | "Col2" | "Col3" | "Col4";
  version_label: string;
  model_name: string;
  model_id: number;
  bounds: ColBounds;
  spheres: ColSphere[];
  boxes: ColBox[];
  mesh_vertices: number[];
  mesh_indices: number[];
  mesh_materials: number[];
  shadow_vertices: number[];
  shadow_indices: number[];
}

export interface ViewportTextureBinding {
  name: string;
  found: boolean;
  source: string | null;
  width: number | null;
  height: number | null;
  has_alpha: boolean;
}

/** One texture inside a TXD that feeds the viewport model. */
export interface ViewportTxdTexture {
  name: string;
  width: number;
  height: number;
  has_alpha: boolean;
  /** This copy is the one the model renders (a higher-priority TXD may shadow it). */
  effective: boolean;
  used_by_model: boolean;
}

/** A TXD feeding the viewport model, with all its textures, in priority order. */
export interface ViewportTxdSource {
  label: string;
  /** The live Editor TXD document. */
  is_editor: boolean;
  textures: ViewportTxdTexture[];
}

export interface ViewportScene {
  dff_name: string | null;
  dff_source_path: string | null;
  clump: DffClump | null;
  total_vertices: number;
  total_triangles: number;
  has_day_colors: boolean;
  has_night_colors: boolean;
  total_2dfx_lights: number;
  resolved_txd_sources: string[];
  textures: ViewportTextureBinding[];
  txd_sources: ViewportTxdSource[];
  col_source: string | null;
  col_models: ColModel[];
}

export type LightingMode = "studio" | "unlit" | "gta_day" | "gta_night";

export interface DecodedRgbaTexture {
  width: number;
  height: number;
  hasAlpha: boolean;
  rgba: Uint8Array;
}
