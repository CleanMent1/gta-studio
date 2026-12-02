import { invoke } from "@tauri-apps/api/core";
import type { ColModel, DffClump } from "../types/viewport";

export interface RigBoneSummary {
  bone_index: number;
  bone_id: number;
  canonical_name: string | null;
  frame_index: number | null;
  frame_name: string;
  parent_bone_index: number;
  hanim_flags: number;
  world_position: [number, number, number];
  weighted_vertex_count: number;
}

export interface RigFrameSummary {
  index: number;
  name: string;
  parent_index: number;
  position: [number, number, number];
  world_position: [number, number, number];
  flags: number;
  bone_id: number | null;
}

export interface DffGameValidationReport {
  game_ready: boolean;
  score: number;
  target_kind: string;
  rw_version: string;
  rw_version_hex: string;
  is_skinned: boolean;
  has_hanim_skeleton: boolean;
  has_embedded_col: boolean;
  frame_count: number;
  bone_count: number;
  geometry_count: number;
  total_vertices: number;
  total_triangles: number;
  unnormalized_weight_vertices: number;
  out_of_bounds_bone_vertices: number;
  nan_value_count: number;
  missing_core_ped_bones: string[];
  errors: string[];
  warnings: string[];
}

export interface RigSkinSummary {
  geometry_index: number;
  num_bones: number;
  max_weights_per_vertex: number;
  vertex_count: number;
  unnormalized_vertices: number;
}

export interface DffRigInspection {
  rw_version: string;
  rw_version_hex: string;
  is_skinned: boolean;
  has_embedded_col: boolean;
  embedded_col_bytes_len: number;
  total_vertices: number;
  total_triangles: number;
  bounds_min: [number, number, number];
  bounds_max: [number, number, number];
  frames: RigFrameSummary[];
  bones: RigBoneSummary[];
  skin_summary: RigSkinSummary | null;
  validation: DffGameValidationReport;
}

export interface RigTextureMeta {
  name: string;
  width: number;
  height: number;
  has_alpha: boolean;
}

export interface RigStudioDto {
  model_name: string | null;
  source_label: string | null;
  target_kind: string;
  clump: DffClump | null;
  inspection: DffRigInspection | null;
  col_models: ColModel[];
  textures: RigTextureMeta[];
  can_undo: boolean;
  can_redo: boolean;
  dirty: boolean;
  size_bytes: number;
}

export interface SkeletonBonePatch {
  frame_index?: number;
  bone_id?: number;
  frame_name?: string;
  new_name?: string;
  new_bone_id?: number;
  new_parent_index?: number;
  translate?: [number, number, number];
  set_position?: [number, number, number];
  rotate_deg?: [number, number, number];
  scale?: [number, number, number];
}

export interface AddDummyFrameSpec {
  name: string;
  parent_index?: number;
  position?: [number, number, number];
  rotate_deg?: [number, number, number];
  bone_id?: number | null;
}

export type SkinWeightOp =
  | { op: "normalize_all" }
  | { op: "auto_rig_proximity"; sharpness?: number; max_influences?: number }
  | {
      op: "paint_sphere";
      bone_index: number;
      center: [number, number, number];
      radius: number;
      weight: number;
      strength?: number;
    }
  | { op: "remap_bone"; from_bone_index: number; to_bone_index: number }
  | { op: "smooth_weights"; iterations?: number; factor?: number }
  | {
      op: "set_vertex_weights";
      vertex_indices: number[];
      bone_indices: [number, number, number, number];
      bone_weights: [number, number, number, number];
    };

export type MeshSculptOp =
  | {
      op: "grab_sphere";
      center: [number, number, number];
      radius: number;
      delta: [number, number, number];
      symmetry_x?: boolean;
    }
  | {
      op: "inflate_sphere";
      center: [number, number, number];
      radius: number;
      amount: number;
      symmetry_x?: boolean;
    }
  | {
      op: "smooth_sphere";
      center: [number, number, number];
      radius: number;
      strength?: number;
      iterations?: number;
    }
  | {
      op: "scale_bone_region";
      bone_id: number;
      use_bone_index?: boolean;
      scale: [number, number, number];
      offset?: [number, number, number];
    }
  | { op: "mirror_x" };

export interface RigSaveResult {
  dff_path: string;
  col_path: string | null;
  txd_path: string | null;
  size_bytes: number;
}

export interface ExternalJointInfo {
  joint_index: number;
  node_index: number;
  name: string;
  parent_joint_index: number | null;
  world_position: [number, number, number];
  suggested_gta_bone_id: number | null;
  suggested_gta_bone_name: string | null;
  confidence: string;
}

export interface ExtractedTextureSummary {
  name: string;
  width: number;
  height: number;
  has_alpha: boolean;
}

export interface ExternalCharacterInspection {
  source_format: string;
  detected_convention: string;
  is_y_up_native: boolean;
  vertex_count: number;
  triangle_count: number;
  material_count: number;
  material_names: string[];
  has_skeleton: boolean;
  joint_count: number;
  mapped_joint_count: number;
  joints: ExternalJointInfo[];
  embedded_textures: ExtractedTextureSummary[];
  bounds_min: [number, number, number];
  bounds_max: [number, number, number];
}

export interface CharacterConvertOptions {
  model_name: string;
  input_up_axis?: "auto" | "y" | "z";
  transfer_mode?:
    | "auto"
    | "skeleton_convert"
    | "nearest_vertex_transfer"
    | "proximity_heat";
  bone_mapping_overrides?: Record<string, number>;
  fit_to_base_skeleton?: boolean;
  scale?: [number, number, number];
  offset?: [number, number, number];
  rotate_deg?: [number, number, number];
  arm_pose_correction_deg?: number;
  default_texture?: string | null;
  smooth_iterations?: number;
  replace_mesh?: boolean;
}

export interface CharacterConvertReport {
  model_name: string;
  source_format: string;
  detected_convention: string;
  transfer_mode_used: string;
  replace_mesh: boolean;
  vertices: number;
  triangles: number;
  bone_count: number;
  mapped_joints: number;
  total_source_joints: number;
  materials: string[];
  extracted_textures: ExtractedTextureSummary[];
  validation: DffGameValidationReport;
}

export interface RigConvertOutcome {
  state: RigStudioDto;
  report: CharacterConvertReport;
}

export const GTA_SA_BONE_OPTIONS: Array<{ id: number; label: string }> = [
  { id: 0, label: "0 — Root" },
  { id: 1, label: "1 — Pelvis (Quadril)" },
  { id: 2, label: "2 — Spine (Coluna Inf.)" },
  { id: 3, label: "3 — Spine1 (Peito / Torso)" },
  { id: 4, label: "4 — Neck (Pescoço)" },
  { id: 5, label: "5 — Head (Cabeça)" },
  { id: 8, label: "8 — Jaw (Mandíbula)" },
  { id: 21, label: "21 — R Clavicle (Ombro Dir.)" },
  { id: 22, label: "22 — R UpperArm (Braço Dir.)" },
  { id: 23, label: "23 — R Forearm (Antebraço Dir.)" },
  { id: 24, label: "24 — R Hand (Mão Dir.)" },
  { id: 25, label: "25 — R Fingers (Dedos Dir.)" },
  { id: 31, label: "31 — L Clavicle (Ombro Esq.)" },
  { id: 32, label: "32 — L UpperArm (Braço Esq.)" },
  { id: 33, label: "33 — L Forearm (Antebraço Esq.)" },
  { id: 34, label: "34 — L Hand (Mão Esq.)" },
  { id: 35, label: "35 — L Fingers (Dedos Esq.)" },
  { id: 41, label: "41 — L Thigh (Coxa Esq.)" },
  { id: 42, label: "42 — L Calf (Canela Esq.)" },
  { id: 43, label: "43 — L Foot (Pé Esq.)" },
  { id: 44, label: "44 — L Toe (Dedos Pé Esq.)" },
  { id: 51, label: "51 — R Thigh (Coxa Dir.)" },
  { id: 52, label: "52 — R Calf (Canela Dir.)" },
  { id: 53, label: "53 — R Foot (Pé Dir.)" },
  { id: 54, label: "54 — R Toe (Dedos Pé Dir.)" },
  { id: 201, label: "201 — Belly (Barriga)" },
];

export const rigApi = {
  getState: () => invoke<RigStudioDto>("rig_get_state"),

  getTextureRgba: async (textureName: string): Promise<Uint8Array> => {
    const raw = await invoke<ArrayBuffer | number[]>("rig_get_texture_rgba", {
      textureName,
    });
    return raw instanceof ArrayBuffer ? new Uint8Array(raw) : new Uint8Array(raw);
  },

  loadModel: (
    source: string,
    targetKind?: string,
    preferModloader?: boolean,
  ) =>
    invoke<RigStudioDto>("rig_load_model", {
      source,
      targetKind: targetKind ?? "auto",
      preferModloader: preferModloader ?? true,
    }),

  importObj: (args: {
    objPath: string;
    modelName: string;
    targetKind: string;
    inputUpAxis: string;
    donorPedDff?: string | null;
    defaultTexture?: string | null;
    scale?: number;
    fitToDonorSkeleton?: boolean;
    centerBaseAtOrigin?: boolean;
    embedCol3?: boolean;
  }) => invoke<RigStudioDto>("rig_import_obj", args),

  editSkeleton: (args: {
    patches: SkeletonBonePatch[];
    addFrames?: AddDummyFrameSpec[];
    syncSkinBindPose?: boolean;
    deformMesh?: boolean;
  }) => invoke<RigStudioDto>("rig_apply_skeleton_edit", args),

  editWeights: (args: { geometryIndex?: number; ops: SkinWeightOp[] }) =>
    invoke<RigStudioDto>("rig_apply_weight_edit", args),

  sculptMesh: (args: {
    geometryIndex?: number;
    ops: MeshSculptOp[];
    recomputeNormals?: boolean;
  }) => invoke<RigStudioDto>("rig_apply_mesh_sculpt", args),

  generateEmbedCol: (surfaceMaterial?: number) =>
    invoke<RigStudioDto>("rig_generate_embed_col", {
      surfaceMaterial: surfaceMaterial ?? 0,
    }),

  undo: () => invoke<RigStudioDto>("rig_undo"),
  redo: () => invoke<RigStudioDto>("rig_redo"),

  saveToModloader: (args: {
    modFolder?: string | null;
    fileStemOverride?: string | null;
    alsoSaveStandaloneCol?: boolean;
    alsoSaveTxd?: boolean;
  }) => invoke<RigSaveResult>("rig_save_to_modloader", args),

  saveToDisk: (args: {
    outputPath: string;
    alsoSaveStandaloneCol?: boolean;
    alsoSaveTxd?: boolean;
  }) => invoke<RigSaveResult>("rig_save_to_disk", args),

  exportObj: (outputObjPath: string) =>
    invoke<string>("rig_export_obj", { outputObjPath }),

  inspectExternalCharacter: (source: string) =>
    invoke<ExternalCharacterInspection>("rig_inspect_external_character", {
      source,
    }),

  convertExternalCharacter: (args: {
    source: string;
    donorPedDff?: string | null;
    options: CharacterConvertOptions;
  }) => invoke<RigConvertOutcome>("rig_convert_external_character", args),

  overlaySkinOntoCurrent: (args: {
    skinSource: string;
    options: CharacterConvertOptions;
    preferModloader?: boolean;
  }) => invoke<RigConvertOutcome>("rig_overlay_skin_onto_current", args),
};
