import type { ImgOrigin } from "./txd";
import type { DffClump } from "./viewport";

export type IfpVersion = "Anpk" | "Anp3";

export type KeyframeType =
  | "Rotation"
  | "RotationTranslation"
  | "RotationTranslationScale";

export interface IfpKeyframe {
  time: number;
  rotation: [number, number, number, number];
  translation: [number, number, number] | null;
  scale: [number, number, number] | null;
}

export interface IfpBoneTrack {
  bone_name: string;
  bone_id: number;
  keyframe_type: KeyframeType;
  frames: IfpKeyframe[];
}

export interface IfpAnimation {
  name: string;
  tracks: IfpBoneTrack[];
}

export interface IfpAnimSummary {
  index: number;
  name: string;
  track_count: number;
  keyframe_count: number;
  duration: number;
  has_translation: boolean;
}

export interface WeaponScene {
  name: string;
  clump: DffClump;
  found_textures: string[];
}

export interface IfpState {
  file_name: string;
  file_path: string | null;
  img_origin: ImgOrigin | null;
  dirty: boolean;
  version: IfpVersion;
  version_label: string;
  internal_name: string;
  animations: IfpAnimSummary[];
  weapon: WeaponScene | null;
}

export interface IfpMergeResult {
  state: IfpState;
  added: number;
  replaced: number;
}
