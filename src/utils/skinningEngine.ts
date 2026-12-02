import * as THREE from "three";
import type { IfpAnimation, IfpBoneTrack, IfpKeyframe } from "../types/ifp";
import type {
  DecodedRgbaTexture,
  DffClump,
  DffMaterial,
} from "../types/viewport";
import { buildThreeTexture } from "./threeBuilders";

export interface PedRigInstance {
  root: THREE.Group;
  bones: THREE.Bone[];
  restPositions: THREE.Vector3[];
  restQuaternions: THREE.Quaternion[];
  frameByBoneId: Map<number, number>;
  frameByNameLower: Map<string, number>;
  rightHandFrameIndex: number | null;
  meshGroup: THREE.Group;
  skeletonLines: THREE.LineSegments;
  skeletonPositions: Float32Array;
  skeletonPairs: Array<[number, number]>;
  weaponSlot: THREE.Group;
  disposables: Array<{ dispose: () => void }>;
}

/** Canonical GTA San Andreas HAnim BoneTag -> BoneName map (matches `ConvertBoneTag2BoneName`). */
const GTA_SA_BONE_TAG_NAMES: Record<number, string> = {
  0: "Root",
  1: "Pelvis",
  2: "Spine",
  3: "Spine1",
  4: "Neck",
  5: "Head",
  6: "L Brow",
  7: "R Brow",
  8: "Jaw",
  21: "Bip01 R Clavicle",
  22: "R UpperArm",
  23: "R Forearm",
  24: "R Hand",
  25: "R Fingers",
  26: "R Finger01",
  31: "Bip01 L Clavicle",
  32: "L UpperArm",
  33: "L Forearm",
  34: "L Hand",
  35: "L Fingers",
  36: "L Finger01",
  41: "L Thigh",
  42: "L Calf",
  43: "L Foot",
  44: "L Toe",
  51: "R Thigh",
  52: "R Calf",
  53: "R Foot",
  54: "R Toe",
  201: "Belly",
  301: "R Breast",
  302: "L Breast",
};

/** Convert RenderWare row-major 4x4 matrix (16 floats) to Three.js column-major Matrix4. */
function rwMat4ToThree(m: number[], offset: number): THREE.Matrix4 {
  const out = new THREE.Matrix4();
  out.set(
    m[offset + 0] ?? 1,
    m[offset + 4] ?? 0,
    m[offset + 8] ?? 0,
    m[offset + 12] ?? 0,
    m[offset + 1] ?? 0,
    m[offset + 5] ?? 1,
    m[offset + 9] ?? 0,
    m[offset + 13] ?? 0,
    m[offset + 2] ?? 0,
    m[offset + 6] ?? 0,
    m[offset + 10] ?? 1,
    m[offset + 14] ?? 0,
    0,
    0,
    0,
    1,
  );
  return out;
}

/** Build a Three.js SkinnedMesh rig (GPU skinning via HAnimPLG + SkinPLG) from a pedestrian DFF. */
export function buildPedRig(
  clump: DffClump,
  textureMap: Map<string, DecodedRgbaTexture>,
  wireframe: boolean,
): PedRigInstance {
  const root = new THREE.Group();
  root.name = "ped_rig_root";
  const meshGroup = new THREE.Group();
  meshGroup.name = "ped_meshes";
  root.add(meshGroup);

  const disposables: Array<{ dispose: () => void }> = [];
  const bones: THREE.Bone[] = [];
  const restPositions: THREE.Vector3[] = [];
  const restQuaternions: THREE.Quaternion[] = [];
  const frameByBoneId = new Map<number, number>();
  const frameByNameLower = new Map<string, number>();
  const skeletonPairs: Array<[number, number]> = [];

  const atomics =
    clump.atomics.length > 0
      ? clump.atomics
      : clump.geometries.map((_, idx) => ({
          index: idx,
          frame_index: 0,
          geometry_index: idx,
          flags: 0,
        }));

  // Locate primary SkinPLG data (if this is a skinned pedestrian clump)
  const primarySkin =
    clump.geometries.find((g) => g.skin !== null && g.skin.num_bones > 0)?.skin ?? null;
  const useHAnimSkinHierarchy =
    primarySkin !== null && clump.bone_hierarchy.length > 0;

  let orderedSkinBones: THREE.Bone[] = [];

  if (useHAnimSkinHierarchy && primarySkin) {
    // 1A. Build exact RenderWare RpHAnimHierarchy + SkinPLG bone tree (matches `RpAnimBlendClumpInitSkinned`!).
    // In GTA SA, skinned peds derive bone hierarchy strictly from HAnimPLG PUSH (0x02) / POP (0x01) flags
    // and bone rest local transforms from `skinToBoneMatrices[parent] * inv(skinToBoneMatrices[i])`.
    const nBones = primarySkin.num_bones;
    const parentIndices: number[] = new Array(nBones).fill(-1);
    const stack: number[] = [];
    let currParent = 0;

    for (let i = 1; i < nBones; i++) {
      parentIndices[i] = currParent;
      const nodeFlags = clump.bone_hierarchy[i]?.flags ?? 0;
      if ((nodeFlags & 0x02) !== 0) {
        // rpHANIMPUSHPARENTMATRIX
        stack.push(currParent);
      }
      if ((nodeFlags & 0x01) !== 0) {
        // rpHANIMPOPPARENTMATRIX
        currParent = stack.length > 0 ? stack.pop()! : 0;
      } else {
        currParent = i;
      }
    }

    const invBinds: THREE.Matrix4[] = [];
    const bindWorlds: THREE.Matrix4[] = [];
    for (let i = 0; i < nBones; i++) {
      const inv =
        (i + 1) * 16 <= primarySkin.inverse_bind_matrices.length
          ? rwMat4ToThree(primarySkin.inverse_bind_matrices, i * 16)
          : new THREE.Matrix4();
      invBinds.push(inv);
      const world = inv.clone();
      if (Math.abs(world.determinant()) > 1e-8) {
        world.invert();
      } else {
        world.identity();
      }
      bindWorlds.push(world);
    }

    for (let i = 0; i < nBones; i++) {
      const entry = clump.bone_hierarchy[i];
      const boneId = entry?.bone_id ?? -1;
      const canonicalName = GTA_SA_BONE_TAG_NAMES[boneId];
      const boneName = entry?.frame_name ?? canonicalName ?? `bone_${i}`;

      const bone = new THREE.Bone();
      bone.name = boneName;

      const pIdx = parentIndices[i];
      const localBind =
        i === 0 || pIdx < 0
          ? bindWorlds[i].clone()
          : invBinds[pIdx].clone().multiply(bindWorlds[i]);

      const pos = new THREE.Vector3();
      const quat = new THREE.Quaternion();
      const scale = new THREE.Vector3();
      localBind.decompose(pos, quat, scale);

      bone.position.copy(pos);
      bone.quaternion.copy(quat);
      bone.scale.set(1, 1, 1);

      bones.push(bone);
      restPositions.push(pos.clone());
      restQuaternions.push(quat.clone());

      if (entry) {
        frameByBoneId.set(entry.bone_id, i);
      }
      frameByNameLower.set(boneName.toLowerCase(), i);
      if (canonicalName) {
        const cnLower = canonicalName.toLowerCase();
        if (!frameByNameLower.has(cnLower)) {
          frameByNameLower.set(cnLower, i);
        }
      }
    }

    for (let i = 0; i < nBones; i++) {
      const pIdx = parentIndices[i];
      if (pIdx >= 0 && pIdx < bones.length && pIdx !== i) {
        bones[pIdx].add(bones[i]);
        skeletonPairs.push([pIdx, i]);
      } else {
        root.add(bones[i]);
      }
    }

    orderedSkinBones = bones;
  } else {
    // 1B. Non-skinned fallback: build Bone hierarchy from RenderWare FrameList
    for (let i = 0; i < clump.frames.length; i++) {
      const f = clump.frames[i];
      const bone = new THREE.Bone();
      bone.name = f.name;

      const r = f.rotation;
      const p = f.position;
      const mat = new THREE.Matrix4();
      mat.set(
        r[0] ?? 1,
        r[3] ?? 0,
        r[6] ?? 0,
        p[0] ?? 0,
        r[1] ?? 0,
        r[4] ?? 1,
        r[7] ?? 0,
        p[1] ?? 0,
        r[2] ?? 0,
        r[5] ?? 0,
        r[8] ?? 1,
        p[2] ?? 0,
        0,
        0,
        0,
        1,
      );
      const pos = new THREE.Vector3();
      const quat = new THREE.Quaternion();
      const scale = new THREE.Vector3();
      mat.decompose(pos, quat, scale);

      bone.position.copy(pos);
      bone.quaternion.copy(quat);
      bone.scale.set(1, 1, 1);

      bones.push(bone);
      restPositions.push(pos.clone());
      restQuaternions.push(quat.clone());

      if (f.bone_id !== null) {
        frameByBoneId.set(f.bone_id, i);
      }
      frameByNameLower.set(f.name.toLowerCase(), i);
    }

    for (let i = 0; i < clump.frames.length; i++) {
      const parentIdx = clump.frames[i].parent_index;
      if (parentIdx >= 0 && parentIdx < bones.length && parentIdx !== i) {
        bones[parentIdx].add(bones[i]);
        skeletonPairs.push([parentIdx, i]);
      } else {
        root.add(bones[i]);
      }
    }

    orderedSkinBones = bones;
  }

  root.updateMatrixWorld(true);

  // Locate Right Hand bone for Arm Weapon attachment (GTA SA Bone ID 24 = R Hand, 25 = R Finger)
  let rightHandFrameIndex: number | null =
    frameByBoneId.get(24) ?? frameByBoneId.get(25) ?? null;
  if (rightHandFrameIndex === null) {
    for (const [name, idx] of frameByNameLower.entries()) {
      if (
        name.includes("r hand") ||
        name.includes("righthand") ||
        name.includes("r_hand") ||
        name.includes("bip01 r hand")
      ) {
        rightHandFrameIndex = idx;
        break;
      }
    }
  }

  const weaponSlot = new THREE.Group();
  weaponSlot.name = "weapon_slot";
  if (rightHandFrameIndex !== null && bones[rightHandFrameIndex]) {
    bones[rightHandFrameIndex].add(weaponSlot);
  } else {
    root.add(weaponSlot);
  }

  // Texture cache
  const threeTexCache = new Map<string, THREE.DataTexture>();
  const getTex = (name: string | null, mat: DffMaterial) => {
    const key = name?.toLowerCase() ?? "";
    let decoded = key ? textureMap.get(key) : undefined;
    let resolvedKey = key;
    // Fallback for player.img CJ clothes/hair DFFs whose material has an empty diffuse_texture
    if (!decoded && textureMap.size > 0) {
      const firstKey = textureMap.keys().next().value;
      if (firstKey) {
        decoded = textureMap.get(firstKey);
        resolvedKey = firstKey;
      }
    }
    if (!decoded) return null;
    let t = threeTexCache.get(resolvedKey);
    if (!t) {
      t = buildThreeTexture(decoded, mat);
      threeTexCache.set(resolvedKey, t);
      disposables.push(t);
    }
    return { tex: t, hasAlpha: decoded.hasAlpha };
  };

  // 2. Create SkinnedMesh (if SkinPLG is present) or standard Mesh
  for (const atomic of atomics) {
    const geom = clump.geometries[atomic.geometry_index];
    if (!geom || geom.positions.length === 0) continue;

    const skin = geom.skin;
    const isSkinned =
      skin !== null &&
      orderedSkinBones.length > 0 &&
      skin.bone_indices.length >= geom.vertex_count * 4 &&
      skin.bone_weights.length >= geom.vertex_count * 4;

    // Build shared THREE.Skeleton for this geometry if skinned
    let skeleton: THREE.Skeleton | null = null;
    if (isSkinned && skin) {
      const skBones: THREE.Bone[] = [];
      const skInverses: THREE.Matrix4[] = [];
      for (let b = 0; b < skin.num_bones; b++) {
        skBones.push(orderedSkinBones[b] ?? bones[0]);
        if ((b + 1) * 16 <= skin.inverse_bind_matrices.length) {
          skInverses.push(rwMat4ToThree(skin.inverse_bind_matrices, b * 16));
        } else {
          skInverses.push(new THREE.Matrix4());
        }
      }
      skeleton = new THREE.Skeleton(skBones, skInverses);
    }

    for (const split of geom.splits) {
      if (split.indices.length < 3) continue;

      const bg = new THREE.BufferGeometry();
      bg.setAttribute(
        "position",
        new THREE.Float32BufferAttribute(geom.positions, 3),
      );
      if (geom.normals.length === geom.positions.length) {
        bg.setAttribute(
          "normal",
          new THREE.Float32BufferAttribute(geom.normals, 3),
        );
      }
      if (geom.uvs.length === geom.vertex_count * 2) {
        bg.setAttribute("uv", new THREE.Float32BufferAttribute(geom.uvs, 2));
      }
      if (isSkinned && skin) {
        bg.setAttribute(
          "skinIndex",
          new THREE.Uint16BufferAttribute(skin.bone_indices, 4),
        );
        bg.setAttribute(
          "skinWeight",
          new THREE.Float32BufferAttribute(skin.bone_weights, 4),
        );
      }
      bg.setIndex(split.indices);
      if (geom.normals.length !== geom.positions.length) {
        bg.computeVertexNormals();
      }
      disposables.push(bg);

      const dffMat = geom.materials[split.material_index];
      const texEntry = dffMat ? getTex(dffMat.diffuse_texture, dffMat) : null;
      const matA = dffMat ? dffMat.color[3] / 255 : 1;
      const baseColor =
        texEntry && !geom.modulate_material_color
          ? new THREE.Color(1, 1, 1)
          : new THREE.Color(
              (dffMat?.color[0] ?? 255) / 255,
              (dffMat?.color[1] ?? 255) / 255,
              (dffMat?.color[2] ?? 255) / 255,
            );

      const material = new THREE.MeshStandardMaterial({
        color: baseColor,
        map: texEntry?.tex ?? null,
        roughness: 0.78,
        metalness: 0.05,
        transparent: matA < 0.98 || (texEntry?.hasAlpha ?? false),
        opacity: matA,
        alphaTest: texEntry?.hasAlpha && matA >= 0.98 ? 0.15 : 0,
        wireframe,
        side: THREE.DoubleSide,
      });
      disposables.push(material);

      const textureName = dffMat?.diffuse_texture?.toLowerCase() ?? null;
      if (isSkinned && skeleton) {
        const sm = new THREE.SkinnedMesh(bg, material);
        sm.bind(skeleton, new THREE.Matrix4());
        sm.frustumCulled = false;
        sm.userData.textureName = textureName;
        meshGroup.add(sm);
      } else {
        const m = new THREE.Mesh(bg, material);
        m.userData.textureName = textureName;
        const targetParent = bones[atomic.frame_index] ?? meshGroup;
        targetParent.add(m);
      }
    }
  }

  // 3. Build visual skeleton bone line overlay (GTAAnimManager style!)
  const skeletonPositions = new Float32Array(Math.max(1, skeletonPairs.length) * 6);
  const skelGeom = new THREE.BufferGeometry();
  skelGeom.setAttribute(
    "position",
    new THREE.BufferAttribute(skeletonPositions, 3),
  );
  const skelMat = new THREE.LineBasicMaterial({
    color: 0x38bdf8,
    depthTest: false,
    transparent: true,
    opacity: 0.9,
  });
  disposables.push(skelGeom, skelMat);
  const skeletonLines = new THREE.LineSegments(skelGeom, skelMat);
  skeletonLines.renderOrder = 999;
  skeletonLines.frustumCulled = false;
  root.add(skeletonLines);

  const instance: PedRigInstance = {
    root,
    bones,
    restPositions,
    restQuaternions,
    frameByBoneId,
    frameByNameLower,
    rightHandFrameIndex,
    meshGroup,
    skeletonLines,
    skeletonPositions,
    skeletonPairs,
    weaponSlot,
    disposables,
  };

  updateSkeletonOverlay(instance);
  return instance;
}

export interface CompositePedPartInput {
  clump: DffClump;
  textures: Map<string, DecodedRgbaTexture>;
  /** Optional base CJ skin texture (e.g. player_torso / player_legs / player_face) to composite under semi-transparent clothing alpha cutouts */
  baseSkinTexture?: DecodedRgbaTexture | null;
}

/**
 * Alpha-blends a GTA SA CJ clothing texture over the underlying bare skin texture
 * (matching GTA SA's `CClothesBuilder::ConstructTextures` so tank tops, shorts, and haircuts
 * show real CJ skin through their transparent sleeves/neck/legs cutouts instead of invisible holes).
 */
export function compositeClothingOverSkin(
  cloth: DecodedRgbaTexture,
  skin: DecodedRgbaTexture,
): DecodedRgbaTexture {
  if (!cloth.hasAlpha) return cloth;
  const w = cloth.width;
  const h = cloth.height;
  const out = new Uint8Array(w * h * 4);
  const sw = skin.width;
  const sh = skin.height;
  for (let y = 0; y < h; y++) {
    const sy = Math.min(sh - 1, Math.floor((y * sh) / h));
    for (let x = 0; x < w; x++) {
      const sx = Math.min(sw - 1, Math.floor((x * sw) / w));
      const ci = (y * w + x) * 4;
      const si = (sy * sw + sx) * 4;
      const a = (cloth.rgba[ci + 3] ?? 255) / 255;
      const invA = 1 - a;
      out[ci] = Math.round((cloth.rgba[ci] ?? 0) * a + (skin.rgba[si] ?? 0) * invA);
      out[ci + 1] = Math.round((cloth.rgba[ci + 1] ?? 0) * a + (skin.rgba[si + 1] ?? 0) * invA);
      out[ci + 2] = Math.round((cloth.rgba[ci + 2] ?? 0) * a + (skin.rgba[si + 2] ?? 0) * invA);
      out[ci + 3] = 255;
    }
  }
  return {
    width: w,
    height: h,
    rgba: out,
    hasAlpha: false,
  };
}

/** CJ body part whose bare skin shows through clothing cutouts. */
export type CjSkinPart = "torso" | "legs" | "feet" | "head";

/** `player.img` model + TXD holding each part's bare skin, and the texture name inside it. */
export const CJ_BASE_SKIN: Record<CjSkinPart, { dff: string; txd: string; tex: string }> = {
  torso: { dff: "torso", txd: "player_torso", tex: "torso" },
  legs: { dff: "legs", txd: "player_legs", tex: "legs" },
  feet: { dff: "feet", txd: "player_feet", tex: "foot" },
  head: { dff: "head", txd: "player_face", tex: "face" },
};

/** How much of each body build CJ shows (they sum to 1). */
export interface CjBodyWeights {
  normal: number;
  fat: number;
  ripped: number;
}

export const CJ_NORMAL_BODY: CjBodyWeights = { normal: 1, fat: 0, ripped: 0 };

/**
 * Body build weights from the fat and muscle stats (0..1000), as the game computes them in
 * `CClothesBuilder::CreateSkinnedClump`: muscle = stat/1000, fat = (stat-200)/800 (both 0..1),
 * normal = the rest; when fat + muscle exceed 1 they are scaled down to sum 1.
 */
export function cjBodyWeights(fatStat: number, muscleStat: number): CjBodyWeights {
  const clamp = (v: number) => Math.min(1, Math.max(0, Number.isFinite(v) ? v : 0));
  let ripped = clamp(muscleStat / 1000);
  let fat = clamp((fatStat - 200) / 800);
  let normal = 1 - ripped - fat;
  if (normal <= 0) {
    const t = 1 / (fat + ripped);
    ripped *= t;
    fat *= t;
    normal = 0;
  }
  return { normal, fat, ripped };
}

/** `clump` with its mesh blended between the Normal/Fat/Ripped builds (unchanged without them). */
export function applyCjBodyBuild(clump: DffClump, w: CjBodyWeights): DffClump {
  const b = clump.body_builds;
  if (!b) return clump;
  const geometries = clump.geometries.map((g, i) => {
    const n = b.normal[i];
    const f = b.fat[i];
    const r = b.ripped[i];
    if (!n || !f || !r || n.positions.length !== g.positions.length) return g;
    const mix = (a: number[], c: number[], d: number[]) => a.map((v, k) => v * w.normal + (c[k] ?? v) * w.fat + (d[k] ?? v) * w.ripped);
    const positions = mix(n.positions, f.positions, r.positions);
    let normals = g.normals;
    if (n.normals.length === g.normals.length && n.normals.length > 0) {
      normals = mix(n.normals, f.normals, r.normals);
      for (let k = 0; k + 2 < normals.length; k += 3) {
        const len = Math.hypot(normals[k]!, normals[k + 1]!, normals[k + 2]!) || 1;
        normals[k] = normals[k]! / len;
        normals[k + 1] = normals[k + 1]! / len;
        normals[k + 2] = normals[k + 2]! / len;
      }
    }
    return { ...g, positions, normals };
  });
  return { ...clump, geometries };
}

/**
 * Bare skin texture of a `player_*` TXD for a body build: `torso`, `torso_fat` and
 * `torso_ripped` (same for legs) mixed by the build weights, like the game's texture blend.
 */
export function pickCjBaseSkin(
  textures: Map<string, DecodedRgbaTexture>,
  part: CjSkinPart,
  w: CjBodyWeights = CJ_NORMAL_BODY,
): DecodedRgbaTexture | null {
  const name = CJ_BASE_SKIN[part].tex;
  const base = textures.get(name) ?? textures.values().next().value ?? null;
  const fat = textures.get(`${name}_fat`);
  const ripped = textures.get(`${name}_ripped`);
  if (!base || (!fat && !ripped) || w.normal >= 0.999) return base;
  const same = (t: DecodedRgbaTexture | undefined) => !!t && t.width === base.width && t.height === base.height;
  const wf = same(fat) ? w.fat : 0;
  const wr = same(ripped) ? w.ripped : 0;
  const wn = 1 - wf - wr;
  const out = new Uint8Array(base.rgba.length);
  for (let i = 0; i < out.length; i++) {
    if ((i & 3) === 3) {
      out[i] = base.rgba[i] ?? 255;
      continue;
    }
    out[i] = Math.round((base.rgba[i] ?? 0) * wn + (fat?.rgba[i] ?? 0) * wf + (ripped?.rgba[i] ?? 0) * wr);
  }
  return { width: base.width, height: base.height, hasAlpha: base.hasAlpha, rgba: out };
}

/** `textures` with every alpha-cut clothing texture composited over `skin`. */
export function compositeTexturesOverSkin(
  textures: Map<string, DecodedRgbaTexture>,
  skin: DecodedRgbaTexture,
): Map<string, DecodedRgbaTexture> {
  const out = new Map<string, DecodedRgbaTexture>();
  for (const [k, v] of textures) out.set(k, v.hasAlpha ? compositeClothingOverSkin(v, skin) : v);
  return out;
}

/**
 * Builds a single GPU-skinned composite PedRigInstance from multiple `player.img` parts
 * (e.g. CJ's torso/shirt + head/hair + hands + legs/pants + feet/shoes + hat/glasses/chain/watch).
 * Every clothing part binds its SkinPLG weights to the shared master HAnim skeleton by canonical `bone_id`,
 * so ALL clothes deform synchronously during any `.ifp` animation!
 */
export function buildCompositePedRig(
  parts: CompositePedPartInput[],
  wireframe: boolean,
): PedRigInstance {
  if (parts.length === 0) {
    throw new Error("buildCompositePedRig requires at least one part.");
  }

  // Preprocess base-skin compositing for parts that provide a baseSkinTexture
  const prepared = parts.map((p) => {
    if (!p.baseSkinTexture || p.textures.size === 0) return p;
    return { ...p, textures: compositeTexturesOverSkin(p.textures, p.baseSkinTexture) };
  });

  // Pick the best master skeleton donor (the part with the most HAnim bones, usually torso/head/special)
  let masterIdx = 0;
  let bestBones = -1;
  for (let i = 0; i < prepared.length; i++) {
    const c = prepared[i]!.clump;
    const bCount = c.bone_hierarchy.length;
    const hasSkin = c.geometries.some((g) => g.skin !== null && g.skin.num_bones > 0);
    const score = (hasSkin ? 1000 : 0) + bCount;
    if (score > bestBones) {
      bestBones = score;
      masterIdx = i;
    }
  }

  const masterPart = prepared[masterIdx]!;
  const rig = buildPedRig(masterPart.clump, masterPart.textures, wireframe);

  // Attach all other clothing / body / accessory parts onto the SAME master skeleton
  for (let i = 0; i < prepared.length; i++) {
    if (i === masterIdx) continue;
    const part = prepared[i]!;
    const clump = part.clump;
    const texMap = part.textures;

    const threeTexCache = new Map<string, THREE.DataTexture>();
    const getTex = (name: string | null, mat: DffMaterial) => {
      const key = name?.toLowerCase() ?? "";
      let decoded = key ? texMap.get(key) : undefined;
      let resolvedKey = key;
      if (!decoded && texMap.size > 0) {
        const firstKey = texMap.keys().next().value;
        if (firstKey) {
          decoded = texMap.get(firstKey);
          resolvedKey = firstKey;
        }
      }
      if (!decoded) return null;
      let t = threeTexCache.get(resolvedKey);
      if (!t) {
        t = buildThreeTexture(decoded, mat);
        threeTexCache.set(resolvedKey, t);
        rig.disposables.push(t);
      }
      return { tex: t, hasAlpha: decoded.hasAlpha };
    };

    const atomics =
      clump.atomics.length > 0
        ? clump.atomics
        : clump.geometries.map((_, idx) => ({
            index: idx,
            frame_index: 0,
            geometry_index: idx,
            flags: 0,
          }));

    for (const atomic of atomics) {
      const geom = clump.geometries[atomic.geometry_index];
      if (!geom || geom.positions.length === 0) continue;

      const skin = geom.skin;
      const isSkinned =
        skin !== null &&
        rig.bones.length > 0 &&
        skin.bone_indices.length >= geom.vertex_count * 4 &&
        skin.bone_weights.length >= geom.vertex_count * 4;

      let skeleton: THREE.Skeleton | null = null;
      if (isSkinned && skin) {
        const skBones: THREE.Bone[] = [];
        const skInverses: THREE.Matrix4[] = [];
        for (let b = 0; b < skin.num_bones; b++) {
          const entry = clump.bone_hierarchy[b];
          let mappedBone: THREE.Bone | undefined;
          if (entry && entry.bone_id >= 0) {
            const masterBoneIdx = rig.frameByBoneId.get(entry.bone_id);
            if (masterBoneIdx !== undefined) mappedBone = rig.bones[masterBoneIdx];
          }
          if (!mappedBone && entry?.frame_name) {
            const byName = rig.frameByNameLower.get(entry.frame_name.toLowerCase());
            if (byName !== undefined) mappedBone = rig.bones[byName];
          }
          skBones.push(mappedBone ?? rig.bones[b] ?? rig.bones[0]!);
          if ((b + 1) * 16 <= skin.inverse_bind_matrices.length) {
            skInverses.push(rwMat4ToThree(skin.inverse_bind_matrices, b * 16));
          } else {
            skInverses.push(new THREE.Matrix4());
          }
        }
        skeleton = new THREE.Skeleton(skBones, skInverses);
      }

      for (const split of geom.splits) {
        if (split.indices.length < 3) continue;
        const bg = new THREE.BufferGeometry();
        bg.setAttribute("position", new THREE.Float32BufferAttribute(geom.positions, 3));
        if (geom.normals.length === geom.positions.length) {
          bg.setAttribute("normal", new THREE.Float32BufferAttribute(geom.normals, 3));
        }
        if (geom.uvs.length === geom.vertex_count * 2) {
          bg.setAttribute("uv", new THREE.Float32BufferAttribute(geom.uvs, 2));
        }
        if (isSkinned && skin) {
          bg.setAttribute("skinIndex", new THREE.Uint16BufferAttribute(skin.bone_indices, 4));
          bg.setAttribute("skinWeight", new THREE.Float32BufferAttribute(skin.bone_weights, 4));
        }
        bg.setIndex(split.indices);
        if (geom.normals.length !== geom.positions.length) {
          bg.computeVertexNormals();
        }
        rig.disposables.push(bg);

        const dffMat = geom.materials[split.material_index];
        const texEntry = dffMat ? getTex(dffMat.diffuse_texture, dffMat) : null;
        const matA = dffMat ? dffMat.color[3] / 255 : 1;
        const baseColor =
          texEntry && !geom.modulate_material_color
            ? new THREE.Color(1, 1, 1)
            : new THREE.Color(
                (dffMat?.color[0] ?? 255) / 255,
                (dffMat?.color[1] ?? 255) / 255,
                (dffMat?.color[2] ?? 255) / 255,
              );

        const material = new THREE.MeshStandardMaterial({
          color: baseColor,
          map: texEntry?.tex ?? null,
          roughness: 0.78,
          metalness: 0.05,
          transparent: matA < 0.98 || (texEntry?.hasAlpha ?? false),
          opacity: matA,
          alphaTest: texEntry?.hasAlpha && matA >= 0.98 ? 0.15 : 0,
          wireframe,
          side: THREE.DoubleSide,
        });
        rig.disposables.push(material);

        const textureName = dffMat?.diffuse_texture?.toLowerCase() ?? null;
        if (isSkinned && skeleton) {
          const sm = new THREE.SkinnedMesh(bg, material);
          sm.bind(skeleton, new THREE.Matrix4());
          sm.frustumCulled = false;
          sm.userData.textureName = textureName;
          rig.meshGroup.add(sm);
        } else {
          const m = new THREE.Mesh(bg, material);
          m.userData.textureName = textureName;
          rig.meshGroup.add(m);
        }
      }
    }
  }

  return rig;
}

const tmpV1 = new THREE.Vector3();
const tmpV2 = new THREE.Vector3();
const tmpQ1 = new THREE.Quaternion();
const tmpQ2 = new THREE.Quaternion();

/** Update the visual bone overlay lines to match the current bone world positions. */
export function updateSkeletonOverlay(rig: PedRigInstance): void {
  rig.root.updateMatrixWorld(true);
  const invRoot = new THREE.Matrix4().copy(rig.root.matrixWorld).invert();

  for (let i = 0; i < rig.skeletonPairs.length; i++) {
    const [pIdx, cIdx] = rig.skeletonPairs[i];
    rig.bones[pIdx].getWorldPosition(tmpV1).applyMatrix4(invRoot);
    rig.bones[cIdx].getWorldPosition(tmpV2).applyMatrix4(invRoot);
    const o = i * 6;
    rig.skeletonPositions[o + 0] = tmpV1.x;
    rig.skeletonPositions[o + 1] = tmpV1.y;
    rig.skeletonPositions[o + 2] = tmpV1.z;
    rig.skeletonPositions[o + 3] = tmpV2.x;
    rig.skeletonPositions[o + 4] = tmpV2.y;
    rig.skeletonPositions[o + 5] = tmpV2.z;
  }
  const attr = rig.skeletonLines.geometry.getAttribute(
    "position",
  ) as THREE.BufferAttribute;
  attr.needsUpdate = true;
}

/** Sample a single IFP bone track at timestamp `time` using Quaternion SLERP + linear translation lerp. */
function sampleTrack(
  track: IfpBoneTrack,
  time: number,
  outQuat: THREE.Quaternion,
  outPos: THREE.Vector3 | null,
): boolean {
  const frames: IfpKeyframe[] = track.frames;
  if (frames.length === 0) return false;

  if (frames.length === 1 || time <= frames[0].time) {
    const f = frames[0];
    outQuat.set(f.rotation[0], f.rotation[1], f.rotation[2], f.rotation[3]).normalize();
    if (outPos && f.translation) {
      outPos.set(f.translation[0], f.translation[1], f.translation[2]);
      return true;
    }
    return false;
  }

  const last = frames[frames.length - 1];
  if (time >= last.time) {
    outQuat.set(last.rotation[0], last.rotation[1], last.rotation[2], last.rotation[3]).normalize();
    if (outPos && last.translation) {
      outPos.set(last.translation[0], last.translation[1], last.translation[2]);
      return true;
    }
    return false;
  }

  // Binary search keyframe bracket
  let lo = 0;
  let hi = frames.length - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (frames[mid].time <= time) lo = mid;
    else hi = mid;
  }
  const k0 = frames[lo];
  const k1 = frames[hi];
  const dt = Math.max(1e-6, k1.time - k0.time);
  const alpha = Math.max(0, Math.min(1, (time - k0.time) / dt));

  tmpQ1.set(k0.rotation[0], k0.rotation[1], k0.rotation[2], k0.rotation[3]).normalize();
  tmpQ2.set(k1.rotation[0], k1.rotation[1], k1.rotation[2], k1.rotation[3]).normalize();
  // Shortest-arc SLERP
  if (tmpQ1.dot(tmpQ2) < 0) {
    tmpQ2.set(-tmpQ2.x, -tmpQ2.y, -tmpQ2.z, -tmpQ2.w);
  }
  outQuat.copy(tmpQ1).slerp(tmpQ2, alpha);

  if (outPos && k0.translation && k1.translation) {
    outPos.set(
      k0.translation[0] + (k1.translation[0] - k0.translation[0]) * alpha,
      k0.translation[1] + (k1.translation[1] - k0.translation[1]) * alpha,
      k0.translation[2] + (k1.translation[2] - k0.translation[2]) * alpha,
    );
    return true;
  }
  return false;
}

/** Reset pedestrian rig to its neutral bind pose. */
export function resetRigPose(rig: PedRigInstance): void {
  for (let i = 0; i < rig.bones.length; i++) {
    rig.bones[i].position.copy(rig.restPositions[i]);
    rig.bones[i].quaternion.copy(rig.restQuaternions[i]);
  }
  updateSkeletonOverlay(rig);
}

/**
 * True when the clip does not drive the body base (Pelvis, bone tag 1). GTA SA plays such
 * "partial" clips (e.g. `IDLE_chat`, `gangs.ifp` `prtial_*`) blended over a full-body base
 * animation; on their own they leave the root and legs in the DFF bind pose, which for
 * regular peds is not a standing pose.
 */
export function isPartialAnimation(anim: IfpAnimation): boolean {
  return !anim.tracks.some((t) => t.bone_id === 1 || t.bone_name.toLowerCase() === "pelvis");
}

/**
 * Evaluate an IFP animation at `time` seconds and apply it to `rig` (with optional Root Lock).
 * When `anim` is partial (see `isPartialAnimation`) and a full-body `baseAnim` is given
 * (normally `IDLE_stance` from ped.ifp), the base is applied first and `anim` overrides only
 * the bones it animates, like the game's blend of partial clips.
 */
export function applyIfpPose(
  rig: PedRigInstance,
  anim: IfpAnimation,
  time: number,
  rootLock: boolean,
  baseAnim?: IfpAnimation | null,
): void {
  // Start from bind pose so un-animated bones stay clean
  for (let i = 0; i < rig.bones.length; i++) {
    rig.bones[i].position.copy(rig.restPositions[i]);
    rig.bones[i].quaternion.copy(rig.restQuaternions[i]);
  }

  if (baseAnim && baseAnim !== anim && isPartialAnimation(anim) && !isPartialAnimation(baseAnim)) {
    const baseDur = baseAnim.tracks.reduce((mx, t) => Math.max(mx, t.frames[t.frames.length - 1]?.time ?? 0), 0);
    applyIfpTracks(rig, baseAnim, baseDur > 0 ? time % baseDur : 0, rootLock);
  }
  applyIfpTracks(rig, anim, time, rootLock);
  updateSkeletonOverlay(rig);
}

/**
 * Helper bones whose IFP tracks are authored for a fixed parent in the standard ped skeleton
 * (breasts under Spine1, belly under Spine). CJ's player.img parts hang the "breast" bones off
 * the upper arms as shoulder helpers, so the stock chest rotation throws the shoulder out of place.
 */
const HELPER_BONE_PARENT_TAG: ReadonlyMap<number, number> = new Map([
  [301, 3],
  [302, 3],
  [201, 2],
]);

const mismatchedHelperCache = new WeakMap<PedRigInstance, Set<number>>();

/** Bone tags of helper bones that sit under a different parent than the IFP tracks assume. */
function mismatchedHelperBones(rig: PedRigInstance): Set<number> {
  let out = mismatchedHelperCache.get(rig);
  if (out) return out;
  out = new Set<number>();
  const tagByIndex = new Map<number, number>();
  for (const [tag, idx] of rig.frameByBoneId) tagByIndex.set(idx, tag);
  for (const [tag, parentTag] of HELPER_BONE_PARENT_TAG) {
    const idx = rig.frameByBoneId.get(tag);
    if (idx === undefined) continue;
    const parent = rig.bones[idx]?.parent;
    const parentIdx = parent instanceof THREE.Bone ? rig.bones.indexOf(parent) : -1;
    if (tagByIndex.get(parentIdx) !== parentTag) out.add(tag);
  }
  mismatchedHelperCache.set(rig, out);
  return out;
}

/** Write the sampled tracks of `anim` onto the rig bones they target (no reset, no overlay update). */
function applyIfpTracks(rig: PedRigInstance, anim: IfpAnimation, time: number, rootLock: boolean): void {
  const skipTags = mismatchedHelperBones(rig);
  const hasExplicitRootTransTrack = anim.tracks.some(
    (t) =>
      (t.bone_id === 0 || t.bone_name.toLowerCase() === "root") &&
      t.keyframe_type !== "Rotation",
  );

  for (const track of anim.tracks) {
    if (skipTags.has(track.bone_id)) continue;
    let frameIdx: number | undefined;
    if (track.bone_id >= 0) {
      frameIdx = rig.frameByBoneId.get(track.bone_id);
    }
    if (frameIdx === undefined && track.bone_name) {
      frameIdx = rig.frameByNameLower.get(track.bone_name.toLowerCase());
    }
    if (frameIdx === undefined || !rig.bones[frameIdx]) continue;

    const bone = rig.bones[frameIdx];
    const hasPos = sampleTrack(track, time, tmpQ1, tmpV1);
    bone.quaternion.copy(tmpQ1);

    if (hasPos) {
      // Matches GTA SA `RpAnimBlendClumpInit`: only Root (bone index 0 / tag 0) carries velocity extraction.
      // Fall back to Pelvis (tag 1) only for legacy anims lacking an explicit Root translation track.
      const isRootBone =
        track.bone_id === 0 ||
        frameIdx === 0 ||
        (!hasExplicitRootTransTrack &&
          (track.bone_id === 1 || track.bone_name.toLowerCase().includes("root")));
      if (rootLock && isRootBone) {
        // Keep vertical bobbing (Z in GTA Z-up) while locking horizontal X/Y drift
        bone.position.set(
          rig.restPositions[frameIdx].x,
          rig.restPositions[frameIdx].y,
          tmpV1.z,
        );
      } else {
        bone.position.copy(tmpV1);
      }
    }
  }
}
