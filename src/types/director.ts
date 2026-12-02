export type DirectorActorKind = "ped" | "vehicle" | "prop" | "light" | "effect";

export type DirectorAssetSourceMode = "original" | "modloader";

export type DirectorVideoFormat = "horizontal" | "vertical";

export type DirectorCjSlotKey =
  | "torso"
  | "head"
  | "legs"
  | "feet"
  | "necklace"
  | "watch"
  | "glasses"
  | "hat"
  | "special";

export interface DirectorCjSlotItem {
  dff: string;
  txd: string;
}

export interface DirectorCjOutfit {
  torso?: DirectorCjSlotItem | null;
  head?: DirectorCjSlotItem | null;
  legs?: DirectorCjSlotItem | null;
  feet?: DirectorCjSlotItem | null;
  necklace?: DirectorCjSlotItem | null;
  watch?: DirectorCjSlotItem | null;
  glasses?: DirectorCjSlotItem | null;
  hat?: DirectorCjSlotItem | null;
  special?: DirectorCjSlotItem | null;
}

export const DEFAULT_CJ_OUTFIT: DirectorCjOutfit = {
  torso: { dff: "vest", txd: "vest" },
  head: { dff: "head", txd: "player_face" },
  legs: { dff: "jeans", txd: "jeansdenim" },
  feet: { dff: "sneaker", txd: "sneakerbincblk" },
  necklace: null,
  watch: null,
  glasses: null,
  hat: null,
  special: null,
};

export function isCjActor(
  actor: Pick<DirectorActor, "kind" | "modelName" | "cjOutfit"> | null | undefined,
): boolean {
  if (!actor || actor.kind !== "ped") return false;
  const m = actor.modelName.trim().toLowerCase();
  return m === "cj" || m === "player" || m === "carl" || Boolean(actor.cjOutfit);
}

/** Name of an official FX system from the game's `models/effects.fxp` (e.g. "explosion_medium"). */
export type DirectorEffectType = string;

export type DirectorEasing =
  | "smooth"
  | "linear"
  | "ease_in"
  | "ease_out"
  | "ease_in_out_expo"
  | "ease_out_back"
  | "ease_out_bounce"
  | "ease_out_elastic"
  | "cut"
  | "step";

export interface ActorTransformKeyframe {
  id: string;
  time: number;
  /** Native GTA SA world position (Z-up) */
  pos: [number, number, number];
  /** Heading rotation in degrees around GTA Z axis */
  rotZ: number;
  rotX: number;
  rotY: number;
  scale: number;
  /** Transition / velocity curve from this keyframe to the next */
  easing?: DirectorEasing;
}

export interface DirectorIfpRef {
  name: string;
  filePath: string | null;
  imgPath: string | null;
  entryName: string | null;
}

/** Visibility change from `time` onward (step, no interpolation). */
export interface ActorVisibilityKey {
  time: number;
  visible: boolean;
}

/** Show or hide every part of the actor drawn with `texture`, from `time` onward (step). */
export interface ActorTextureKey {
  time: number;
  /** Texture name as referenced by the DFF materials (case-insensitive), e.g. "muzzle_texture4". */
  texture: string;
  visible: boolean;
}

/**
 * Texture of the muzzle-flash part (`gunflash` frame) that every GTA SA weapon DFF carries.
 * The game only draws it while firing, so the Director hides it unless a `textureTrack` key shows it.
 */
export const WEAPON_MUZZLE_TEXTURE = "muzzle_texture4";

/** Animation switch from `time` onward; the clip starts playing at `time`. */
export interface ActorAnimKey {
  time: number;
  /** IFP of the clip; omitted = the actor's current `ifpRef`. */
  ifpRef?: DirectorIfpRef | null;
  /** Agent shorthand resolved into `ifpRef` against the game catalog. */
  ifpName?: string;
  /** Clip name; `null` = back to the rest pose. */
  animName: string | null;
  animLoop?: boolean;
  animSpeed?: number;
}

export interface ActorBoneAttachment {
  targetActorId: string;
  /**
   * GTA SA HAnim bone tag (5=Head, 24=R Hand, 34=L Hand, 3=Spine1, etc.) when the target is a ped.
   * Ignored when the target is a vehicle/prop: the offset is then in the target's local space
   * (x = right, y = forward, z = up), e.g. a ped seated in a car.
   */
  boneId: number;
  offsetPos: [number, number, number];
  /** Local Euler offset in degrees [rotX, rotY, rotZ] */
  offsetRot: [number, number, number];
  /**
   * Vehicle targets only: seat the actor on the model's real seat point (DFF `ped_frontseat` /
   * `ped_backseat` dummies; the driver sits on the left). `offsetPos` is added as a fine-tune.
   */
  seat?: VehicleSeat | null;
}

/** Seats resolved from a vehicle DFF's seat dummies. */
export type VehicleSeat = "driver" | "passenger" | "rear_left" | "rear_right";

export interface DirectorActor {
  id: string;
  name: string;
  kind: DirectorActorKind;
  modelName: string;
  txdName: string;
  /** Asset origin: "original" (vanilla game IMG) or "modloader" (override from modloader/) */
  assetSource?: DirectorAssetSourceMode;
  /** Optional specific modloader subfolder (e.g. "pack-carros"); omitted = auto-detect first match */
  modFolder?: string | null;
  visible: boolean;
  /** Native GTA SA coordinates (Z-up) */
  pos: [number, number, number];
  rotZ: number;
  rotX: number;
  rotY: number;
  scale: number;
  // Ped-only animation & weapon fields
  ifpRef?: DirectorIfpRef | null;
  animName?: string | null;
  animSpeed: number;
  animLoop: boolean;
  animStartTime: number;
  rootLock: boolean;
  weaponModel?: string | null;
  weaponTxd?: string | null;
  /** CJ-only modular wardrobe (player.img clothes/hair/accessories/special outfits) */
  cjOutfit?: DirectorCjOutfit | null;
  // Vehicle-only fields
  color1?: string;
  color2?: string;
  wheelSpinSpeed?: number;
  headlightsOn?: boolean;
  // Light-only fields
  lightColor?: string;
  lightIntensity?: number;
  lightDistance?: number;
  // Effect-only fields: an official GTA SA particle system played on the timeline
  /** FX system name from `effects.fxp` (e.g. "fire_car", "explosion_large", "gunflash"). */
  effectType?: DirectorEffectType;
  /** The system starts here. */
  effectStartTime?: number;
  /** Emission stops here; live particles finish their life. */
  effectEndTime?: number;
  /** One-shot systems (explosions, gunflash): replay every system LENGTH while active. */
  effectLoop?: boolean;
  /** One-shot systems: extra times that fire the system again (e.g. each gunshot). */
  effectTriggers?: number[];
  // Timeline keyframes
  keyframes: ActorTransformKeyframe[];
  /** Appear/disappear during the scene; before the first key the actor uses `visible`. */
  visibilityTrack?: ActorVisibilityKey[];
  /** Switch animations during the scene; before the first key the actor uses `ifpRef`/`animName`. */
  animTrack?: ActorAnimKey[];
  /**
   * Textures hidden from the start: the parts drawn with them become invisible (not untextured).
   * The weapon muzzle flash (`muzzle_texture4`) is always hidden by default.
   */
  hiddenTextures?: string[];
  /** Show/hide individual textures during the scene (e.g. the weapon muzzle flash while firing). */
  textureTrack?: ActorTextureKey[];
  /** Optional bone attachment (attach this prop/object/light to a Ped's bone!) */
  attachment?: ActorBoneAttachment | null;
}

export type CameraEasing = DirectorEasing;

export interface CameraKeyframe {
  id: string;
  time: number;
  /** Three.js Y-up camera position */
  pos: [number, number, number];
  /** Three.js Y-up LookAt target */
  target: [number, number, number];
  fov: number;
  easing: CameraEasing;
  /** Optional actor ID to dynamically LookAt during this shot */
  trackActorId?: string | null;
}

export interface DirectorSubtitle {
  id: string;
  startTime: number;
  endTime: number;
  speaker: string;
  text: string;
}

export interface DirectorSceneProject {
  version: 1;
  title: string;
  loadedRegions: string[];
  duration: number;
  /** Video orientation/aspect format: "horizontal" (16:9 widescreen) or "vertical" (9:16 Shorts/Reels/TikTok). */
  videoFormat?: DirectorVideoFormat;
  timeHours: number;
  weatherId: number | null;
  letterbox: boolean;
  vignette: boolean;
  actors: DirectorActor[];
  cameraKeyframes: CameraKeyframe[];
  subtitles: DirectorSubtitle[];
}

export interface GtaSubtitleSpan {
  text: string;
  color: string;
}
