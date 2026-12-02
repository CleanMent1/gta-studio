import * as THREE from "three";
import type {
  ColModel,
  DecodedRgbaTexture,
  DffClump,
  DffGeometry,
  DffMaterial,
  LightingMode,
} from "../types/viewport";

function rwAddressingToThree(mode: number): THREE.Wrapping {
  switch (mode) {
    case 2:
      return THREE.MirroredRepeatWrapping;
    case 3:
    case 4:
      return THREE.ClampToEdgeWrapping;
    default:
      return THREE.RepeatWrapping;
  }
}

/** Build a Three.js DataTexture from a decoded RGBA buffer with RenderWare UV orientation. */
export function buildThreeTexture(
  decoded: DecodedRgbaTexture,
  mat?: DffMaterial,
): THREE.DataTexture {
  // Clone into a standard ArrayBuffer-backed Uint8Array for WebGL upload safety
  const pixels = new Uint8Array(decoded.rgba.length);
  pixels.set(decoded.rgba);
  const tex = new THREE.DataTexture(
    pixels,
    decoded.width,
    decoded.height,
    THREE.RGBAFormat,
  );
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.flipY = false; // RenderWare UVs have v=0 at top, matching raw top-down RGBA rows
  tex.wrapS = rwAddressingToThree(mat?.u_addressing ?? 1);
  tex.wrapT = rwAddressingToThree(mat?.v_addressing ?? 1);
  const nearest = mat && (mat.filter_mode === 1 || mat.filter_mode === 3);
  tex.magFilter = nearest ? THREE.NearestFilter : THREE.LinearFilter;
  tex.minFilter = nearest ? THREE.NearestFilter : THREE.LinearMipmapLinearFilter;
  tex.generateMipmaps = !nearest;
  tex.needsUpdate = true;
  return tex;
}

/** Generate a procedural radial glow texture for 2DFX coronas. */
export function createCoronaGlowTexture(): THREE.CanvasTexture {
  const size = 64;
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const grad = ctx.createRadialGradient(
      size / 2,
      size / 2,
      1,
      size / 2,
      size / 2,
      size / 2,
    );
    grad.addColorStop(0, "rgba(255,255,255,1.0)");
    grad.addColorStop(0.25, "rgba(255,255,255,0.85)");
    grad.addColorStop(0.6, "rgba(255,255,255,0.22)");
    grad.addColorStop(1, "rgba(255,255,255,0.0)");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, size, size);
  }
  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  return tex;
}

/**
 * Compute smooth vertex normals for a DFF split that ships without normals, then set its index.
 *
 * GTA map meshes (e.g. `Lae2_roads89`) contain coincident faces with opposite winding that share
 * vertices. Plain `computeVertexNormals` mixes +N and -N on those vertices, so the interpolated
 * normal crosses zero and whole triangles render black. Here each face contributes with the sign
 * that agrees with the vertex's running normal, and a corner whose face disagrees with the final
 * vertex normal gets a duplicated vertex carrying the flipped normal.
 */
export function applyOrientedVertexNormals(
  geometry: THREE.BufferGeometry,
  indices: ArrayLike<number>,
): void {
  const position = geometry.getAttribute("position");
  const vertexCount = position.count;
  const p = position.array as ArrayLike<number>;
  const triCount = Math.floor(indices.length / 3);
  const faceN = new Float32Array(triCount * 3);
  const acc = new Float32Array(vertexCount * 3);

  for (let t = 0; t < triCount; t++) {
    const a = indices[t * 3] ?? 0;
    const b = indices[t * 3 + 1] ?? 0;
    const c = indices[t * 3 + 2] ?? 0;
    const e1x = (p[b * 3] ?? 0) - (p[a * 3] ?? 0);
    const e1y = (p[b * 3 + 1] ?? 0) - (p[a * 3 + 1] ?? 0);
    const e1z = (p[b * 3 + 2] ?? 0) - (p[a * 3 + 2] ?? 0);
    const e2x = (p[c * 3] ?? 0) - (p[a * 3] ?? 0);
    const e2y = (p[c * 3 + 1] ?? 0) - (p[a * 3 + 1] ?? 0);
    const e2z = (p[c * 3 + 2] ?? 0) - (p[a * 3 + 2] ?? 0);
    const nx = e1y * e2z - e1z * e2y;
    const ny = e1z * e2x - e1x * e2z;
    const nz = e1x * e2y - e1y * e2x;
    faceN[t * 3] = nx;
    faceN[t * 3 + 1] = ny;
    faceN[t * 3 + 2] = nz;
    for (const v of [a, b, c]) {
      const dot = acc[v * 3]! * nx + acc[v * 3 + 1]! * ny + acc[v * 3 + 2]! * nz;
      const s = dot < 0 ? -1 : 1;
      acc[v * 3] += s * nx;
      acc[v * 3 + 1] += s * ny;
      acc[v * 3 + 2] += s * nz;
    }
  }
  for (let v = 0; v < vertexCount; v++) {
    const len = Math.hypot(acc[v * 3]!, acc[v * 3 + 1]!, acc[v * 3 + 2]!);
    if (len > 1e-12) {
      acc[v * 3] /= len;
      acc[v * 3 + 1] /= len;
      acc[v * 3 + 2] /= len;
    }
  }

  // Corners whose face points against the vertex normal get a flipped duplicate vertex.
  const flippedOf = new Map<number, number>();
  const extraSources: number[] = [];
  const newIndex: number[] = new Array(triCount * 3);
  for (let t = 0; t < triCount; t++) {
    const fx = faceN[t * 3]!;
    const fy = faceN[t * 3 + 1]!;
    const fz = faceN[t * 3 + 2]!;
    for (let k = 0; k < 3; k++) {
      const v = indices[t * 3 + k] ?? 0;
      const dot = acc[v * 3]! * fx + acc[v * 3 + 1]! * fy + acc[v * 3 + 2]! * fz;
      if (dot < 0) {
        let dup = flippedOf.get(v);
        if (dup === undefined) {
          dup = vertexCount + extraSources.length;
          extraSources.push(v);
          flippedOf.set(v, dup);
        }
        newIndex[t * 3 + k] = dup;
      } else {
        newIndex[t * 3 + k] = v;
      }
    }
  }

  const total = vertexCount + extraSources.length;
  const normals = new Float32Array(total * 3);
  normals.set(acc);
  extraSources.forEach((src, i) => {
    const o = (vertexCount + i) * 3;
    normals[o] = -acc[src * 3]!;
    normals[o + 1] = -acc[src * 3 + 1]!;
    normals[o + 2] = -acc[src * 3 + 2]!;
  });

  if (extraSources.length > 0) {
    for (const name of Object.keys(geometry.attributes)) {
      const attr = geometry.getAttribute(name);
      const size = attr.itemSize;
      const src = attr.array as ArrayLike<number>;
      const grown = new Float32Array(total * size);
      for (let i = 0; i < vertexCount * size; i++) grown[i] = src[i] ?? 0;
      extraSources.forEach((s, i) => {
        for (let j = 0; j < size; j++) {
          grown[(vertexCount + i) * size + j] = src[s * size + j] ?? 0;
        }
      });
      geometry.setAttribute(name, new THREE.Float32BufferAttribute(grown, size));
    }
  }
  geometry.setAttribute("normal", new THREE.Float32BufferAttribute(normals, 3));
  geometry.setIndex(newIndex);
}

/**
 * Replace zero-length / non-finite vertex normals in place.
 *
 * GTA map DFFs carry no normals and their triangle strips contain zero-area triangles, so
 * `computeVertexNormals` leaves some vertices at (0,0,0). The shader normalizes that into NaN and
 * every triangle touching such a vertex renders solid black. A broken normal takes the average of
 * its triangles' valid neighbour normals, falling back to GTA's world up (+Z).
 */
export function repairDegenerateNormals(geometry: THREE.BufferGeometry): number {
  const normal = geometry.getAttribute("normal");
  if (!normal) return 0;
  const n = normal.array as Float32Array;
  const count = normal.count;
  const isBroken = (i: number): boolean => {
    const x = n[i * 3] ?? 0;
    const y = n[i * 3 + 1] ?? 0;
    const z = n[i * 3 + 2] ?? 0;
    const lenSq = x * x + y * y + z * z;
    return !Number.isFinite(lenSq) || lenSq < 1e-8;
  };
  const broken: number[] = [];
  for (let i = 0; i < count; i++) if (isBroken(i)) broken.push(i);
  if (broken.length === 0) return 0;

  const brokenSet = new Set(broken);
  const sums = new Map<number, [number, number, number]>();
  const index = geometry.getIndex();
  if (index) {
    const idx = index.array;
    for (let t = 0; t + 2 < idx.length; t += 3) {
      const tri = [idx[t] ?? 0, idx[t + 1] ?? 0, idx[t + 2] ?? 0];
      for (const v of tri) {
        if (!brokenSet.has(v)) continue;
        for (const o of tri) {
          if (o === v || brokenSet.has(o)) continue;
          const s = sums.get(v) ?? [0, 0, 0];
          s[0] += n[o * 3] ?? 0;
          s[1] += n[o * 3 + 1] ?? 0;
          s[2] += n[o * 3 + 2] ?? 0;
          sums.set(v, s);
        }
      }
    }
  }
  for (const v of broken) {
    const s = sums.get(v);
    const len = s ? Math.hypot(s[0], s[1], s[2]) : 0;
    if (s && len > 1e-6) {
      n[v * 3] = s[0] / len;
      n[v * 3 + 1] = s[1] / len;
      n[v * 3 + 2] = s[2] / len;
    } else {
      n[v * 3] = 0;
      n[v * 3 + 1] = 0;
      n[v * 3 + 2] = 1;
    }
  }
  normal.needsUpdate = true;
  return broken.length;
}

/** Compute vertex colors Float32Array (RGB 0..1) for a DFF geometry according to lighting mode & day/night blend. */
export function computeVertexColors(
  geom: DffGeometry,
  mode: LightingMode,
  nightBlend: number,
): Float32Array | null {
  const n = geom.vertex_count;
  if (n === 0) return null;

  const hasDay = geom.day_colors.length >= n * 4;
  const hasNight = geom.night_colors.length >= n * 4;

  if (mode === "studio" || mode === "unlit") {
    return null;
  }

  const out = new Float32Array(n * 3);
  if (mode === "gta_day") {
    if (hasDay) {
      for (let i = 0; i < n; i++) {
        out[i * 3] = geom.day_colors[i * 4] / 255;
        out[i * 3 + 1] = geom.day_colors[i * 4 + 1] / 255;
        out[i * 3 + 2] = geom.day_colors[i * 4 + 2] / 255;
      }
    } else {
      out.fill(0.92);
    }
    return out;
  }

  // mode === "gta_night": continuous lerp between Day Prelight and Night Extra Vert Colours (0x0253F2F9)
  const t = Math.max(0, Math.min(1, nightBlend));
  for (let i = 0; i < n; i++) {
    const dr = hasDay ? geom.day_colors[i * 4] / 255 : 0.9;
    const dg = hasDay ? geom.day_colors[i * 4 + 1] / 255 : 0.9;
    const db = hasDay ? geom.day_colors[i * 4 + 2] / 255 : 0.9;

    const nr = hasNight ? geom.night_colors[i * 4] / 255 : dr * 0.24;
    const ng = hasNight ? geom.night_colors[i * 4 + 1] / 255 : dg * 0.28;
    const nb = hasNight ? geom.night_colors[i * 4 + 2] / 255 : db * 0.42;

    out[i * 3] = dr * (1 - t) + nr * t;
    out[i * 3 + 1] = dg * (1 - t) + ng * t;
    out[i * 3 + 2] = db * (1 - t) + nb * t;
  }
  return out;
}

export interface BuiltDffScene {
  root: THREE.Group;
  atomicMeshes: Map<number, THREE.Object3D[]>;
  fxGroup: THREE.Group;
  disposables: Array<{ dispose: () => void }>;
}

/**
 * Build a complete Three.js scene graph for a RenderWare DFF Clump,
 * preserving the full FrameList hierarchy, materials, textures, vertex prelight, and 2DFX lights.
 */
export function buildDffSceneGraph(
  clump: DffClump,
  textureMap: Map<string, DecodedRgbaTexture>,
  options: {
    lightingMode: LightingMode;
    nightBlend: number;
    wireframe: boolean;
    backfaceCulling: boolean;
    show2dfx: boolean;
    hiddenAtomics: Set<number>;
    vehicleColors?: {
      color1?: [number, number, number];
      color2?: [number, number, number];
      color3?: [number, number, number];
      color4?: [number, number, number];
    };
  },
): BuiltDffScene {
  const root = new THREE.Group();
  root.name = "dff_root";
  const fxGroup = new THREE.Group();
  fxGroup.name = "dff_2dfx_group";
  const atomicMeshes = new Map<number, THREE.Object3D[]>();
  const disposables: Array<{ dispose: () => void }> = [];

  // 1. Build Frame hierarchy
  const frameObjects: THREE.Object3D[] = clump.frames.map((frame) => {
    const obj = new THREE.Group();
    obj.name = frame.name;
    const r = frame.rotation;
    const p = frame.position;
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
    obj.matrixAutoUpdate = false;
    obj.matrix.copy(mat);
    return obj;
  });

  for (let i = 0; i < clump.frames.length; i++) {
    const parentIdx = clump.frames[i].parent_index;
    if (parentIdx >= 0 && parentIdx < frameObjects.length && parentIdx !== i) {
      frameObjects[parentIdx].add(frameObjects[i]);
    } else {
      root.add(frameObjects[i]);
    }
  }

  // Cache created Three.js textures per (name + addressing/filter)
  const threeTexCache = new Map<string, THREE.DataTexture>();
  const getThreeTexture = (
    texName: string | null,
    mat: DffMaterial,
  ): { tex: THREE.DataTexture; hasAlpha: boolean } | null => {
    if (!texName) return null;
    const key = texName.toLowerCase();
    const decoded = textureMap.get(key);
    if (!decoded) return null;
    const cacheKey = `${key}_${mat.filter_mode}_${mat.u_addressing}_${mat.v_addressing}`;
    let t = threeTexCache.get(cacheKey);
    if (!t) {
      t = buildThreeTexture(decoded, mat);
      threeTexCache.set(cacheKey, t);
      disposables.push(t);
    }
    return { tex: t, hasAlpha: decoded.hasAlpha };
  };

  // Fallback atomics if a DFF had geometries without explicit Atomic chunks
  const atomics =
    clump.atomics.length > 0
      ? clump.atomics
      : clump.geometries.map((_, idx) => ({
          index: idx,
          frame_index: 0,
          geometry_index: idx,
          flags: 0,
        }));

  const coronaTex = createCoronaGlowTexture();
  disposables.push(coronaTex);

  // Detect whether this vehicle DFF already uses the standard GTA SA Primary Color marker (#3CFF00).
  // Military & special vehicles (e.g. Patriot, Barracks, Rhino) bake a fixed body color like [130,115,100]
  // on `vehiclegrunge256` / `vehiclegeneric256` instead of #3CFF00, so we allow `vehicleColors.color1`
  // to tint their body panels cleanly when no #3CFF00 marker exists in the clump!
  let clumpHasPrimaryColorMarker = false;
  if (options.vehicleColors?.color1) {
    for (const g of clump.geometries) {
      for (const m of g.materials) {
        const [cr, cg, cb] = m.color;
        if (Math.abs(cr - 60) <= 15 && cg >= 235 && cb <= 25) {
          clumpHasPrimaryColorMarker = true;
          break;
        }
      }
      if (clumpHasPrimaryColorMarker) break;
    }
  }

  // 2. Build meshes for each Atomic
  for (const atomic of atomics) {
    const geom = clump.geometries[atomic.geometry_index];
    if (!geom || geom.positions.length === 0) continue;

    const parentObj =
      atomic.frame_index < frameObjects.length
        ? frameObjects[atomic.frame_index]
        : root;

    const created: THREE.Object3D[] = [];
    const vertColors = computeVertexColors(
      geom,
      options.lightingMode,
      options.nightBlend,
    );
    const useVertexColors = vertColors !== null;

    for (const split of geom.splits) {
      if (split.indices.length < 3) continue;

      const bufferGeom = new THREE.BufferGeometry();
      bufferGeom.setAttribute(
        "position",
        new THREE.Float32BufferAttribute(geom.positions, 3),
      );
      if (geom.normals.length === geom.positions.length) {
        bufferGeom.setAttribute(
          "normal",
          new THREE.Float32BufferAttribute(geom.normals, 3),
        );
      }
      if (geom.uvs.length === geom.vertex_count * 2) {
        bufferGeom.setAttribute(
          "uv",
          new THREE.Float32BufferAttribute(geom.uvs, 2),
        );
      }
      if (vertColors) {
        bufferGeom.setAttribute(
          "color",
          new THREE.Float32BufferAttribute(vertColors, 3),
        );
      }
      if (geom.normals.length !== geom.positions.length) {
        applyOrientedVertexNormals(bufferGeom, split.indices);
      } else {
        bufferGeom.setIndex(split.indices);
      }
      repairDegenerateNormals(bufferGeom);
      disposables.push(bufferGeom);

      const dffMat = geom.materials[split.material_index];
      let texEntry = dffMat
        ? getThreeTexture(dffMat.diffuse_texture, dffMat)
        : null;

      // Fallback ONLY for models whose materials truly have no hardcoded texture name (e.g. CJ clothing parts).
      // Never substitute a random texture (like interior/wheel) when a vehicle explicitly asked for shared `vehiclegrunge256`!
      if (!texEntry && dffMat && !dffMat.diffuse_texture && textureMap.size > 0) {
        const firstKey = textureMap.keys().next().value;
        if (firstKey) {
          texEntry = getThreeTexture(firstKey, dffMat);
        }
      }

      let matR = dffMat ? dffMat.color[0] / 255 : 1;
      let matG = dffMat ? dffMat.color[1] / 255 : 1;
      let matB = dffMat ? dffMat.color[2] / 255 : 1;
      const matA = dffMat ? dffMat.color[3] / 255 : 1;
      let carColorSlot: 1 | 2 | 3 | 4 | null = null;

      // RenderWare GTA San Andreas vehicle color mapping:
      // - Color 1 (Primary): [60, 255, 0] (Green marker #3CFF00)
      // - Color 2 (Secondary): [255, 0, 175] (Pink/Magenta marker #FF00AF)
      // - Color 3 (Tertiary): [0, 255, 255] (Cyan marker #00FFFF)
      // - Color 4 (Quaternary): [255, 255, 0] (Yellow marker #FFFF00)
      if (dffMat) {
        const [cr, cg, cb] = dffMat.color;
        if (Math.abs(cr - 60) <= 15 && cg >= 235 && cb <= 25) {
          carColorSlot = 1;
          if (options.vehicleColors?.color1) {
            matR = options.vehicleColors.color1[0] / 255;
            matG = options.vehicleColors.color1[1] / 255;
            matB = options.vehicleColors.color1[2] / 255;
          }
        } else if (cr >= 235 && cg <= 25 && Math.abs(cb - 175) <= 25) {
          carColorSlot = 2;
          if (options.vehicleColors?.color2) {
            matR = options.vehicleColors.color2[0] / 255;
            matG = options.vehicleColors.color2[1] / 255;
            matB = options.vehicleColors.color2[2] / 255;
          }
        } else if (cr <= 25 && cg >= 235 && cb >= 235) {
          carColorSlot = 3;
          if (options.vehicleColors?.color3) {
            matR = options.vehicleColors.color3[0] / 255;
            matG = options.vehicleColors.color3[1] / 255;
            matB = options.vehicleColors.color3[2] / 255;
          }
        } else if (cr >= 235 && cg >= 235 && cb <= 25) {
          carColorSlot = 4;
          if (options.vehicleColors?.color4) {
            matR = options.vehicleColors.color4[0] / 255;
            matG = options.vehicleColors.color4[1] / 255;
            matB = options.vehicleColors.color4[2] / 255;
          }
        } else if (options.vehicleColors?.color1 && !clumpHasPrimaryColorMarker && matA >= 0.95) {
          // Military & special vehicles (Patriot, Barracks, Rhino, etc.) do not use the #3CFF00 marker;
          // instead their body panels use `vehiclegrunge256`, tinted `vehiclegeneric256` (e.g. [130,115,100]),
          // or dedicated body textures (`texpage`, `cammo`, `tarp`, painted wheel hubs).
          const texLow = (dffMat.diffuse_texture ?? "").toLowerCase();
          const isExcludedPart =
            texLow.includes("tyre") ||
            texLow.includes("tire") ||
            texLow.includes("light") ||
            texLow.includes("shatter") ||
            texLow.includes("scratch") ||
            texLow.includes("plate") ||
            texLow.includes("carpback") ||
            texLow.includes("interior") ||
            texLow.includes("dash") ||
            texLow.includes("steering") ||
            texLow.includes("glass") ||
            texLow.includes("mesh") ||
            texLow.includes("crate") ||
            texLow.includes("decal");
          const isBlackTrim = cr <= 25 && cg <= 25 && cb <= 25;
          const isHeadlightMarker =
            (cr >= 240 && Math.abs(cg - 175) <= 20 && cb <= 20) ||
            (Math.abs(cr - 185) <= 20 && cg >= 240 && cb <= 20) ||
            (cr <= 20 && cg >= 240 && Math.abs(cb - 200) <= 20) ||
            (cr >= 240 && Math.abs(cg - 60) <= 20 && cb <= 20);
          const isPaintedBodyColor =
            !isBlackTrim && !(cr >= 242 && cg >= 242 && cb >= 242);
          const isBodyTexture =
            texLow.includes("vehiclegrunge") ||
            texLow.includes("texpage") ||
            texLow.includes("cammo") ||
            texLow.includes("tarp") ||
            texLow.includes("remap") ||
            (texLow.includes("vehiclegeneric") && isPaintedBodyColor) ||
            (texLow.includes("wheel") && isPaintedBodyColor);

          if (!isExcludedPart && !isHeadlightMarker && isBodyTexture) {
            carColorSlot = 1;
            matR = options.vehicleColors.color1[0] / 255;
            matG = options.vehicleColors.color1[1] / 255;
            matB = options.vehicleColors.color1[2] / 255;
          }
        }
      }

      const baseColor =
        carColorSlot !== null || !texEntry || geom.modulate_material_color
          ? new THREE.Color(matR, matG, matB)
          : new THREE.Color(1, 1, 1);

      const isTranslucent = matA < 0.98 || (texEntry?.hasAlpha ?? false);
      const side = options.backfaceCulling ? THREE.FrontSide : THREE.DoubleSide;

      let material: THREE.Material;
      if (options.lightingMode === "studio") {
        material = new THREE.MeshStandardMaterial({
          color: baseColor,
          map: texEntry?.tex ?? null,
          roughness: carColorSlot !== null ? 0.45 : 0.72,
          metalness:
            carColorSlot !== null
              ? 0.35
              : dffMat && dffMat.specular > 0.25
                ? 0.22
                : 0.04,
          transparent: isTranslucent,
          opacity: matA,
          alphaTest: texEntry?.hasAlpha && matA >= 0.98 ? 0.12 : 0,
          depthWrite: matA >= 0.95,
          wireframe: options.wireframe,
          side,
        });
      } else {
        // Unlit / GTA Day / GTA Night: pure RenderWare vertex-color + texture shading
        material = new THREE.MeshBasicMaterial({
          color: baseColor,
          map: texEntry?.tex ?? null,
          vertexColors: useVertexColors && carColorSlot === null,
          transparent: isTranslucent,
          opacity: matA,
          alphaTest: texEntry?.hasAlpha && matA >= 0.98 ? 0.12 : 0,
          depthWrite: matA >= 0.95,
          wireframe: options.wireframe,
          side,
        });
      }
      disposables.push(material);

      const mesh = new THREE.Mesh(bufferGeom, material);
      mesh.userData.carColorSlot = carColorSlot;
      mesh.userData.textureName = dffMat?.diffuse_texture?.toLowerCase() ?? null;
      mesh.visible = !options.hiddenAtomics.has(atomic.index);
      parentObj.add(mesh);
      created.push(mesh);
    }

    // 3. Build 2DFX lights attached to this geometry
    if (options.show2dfx && geom.effects_2dfx.length > 0) {
      for (const eff of geom.effects_2dfx) {
        if (eff.effect_type !== 0) continue;
        const [r, g, b] = eff.color ?? [255, 220, 120, 255];
        const color = new THREE.Color(r / 255, g / 255, b / 255);
        const coronaSize = Math.max(0.25, Math.min(eff.corona_size ?? 0.6, 3.0));

        const spriteMat = new THREE.SpriteMaterial({
          map: coronaTex,
          color,
          blending: THREE.AdditiveBlending,
          transparent: true,
          depthWrite: false,
        });
        disposables.push(spriteMat);

        const sprite = new THREE.Sprite(spriteMat);
        sprite.position.set(eff.position[0], eff.position[1], eff.position[2]);
        sprite.scale.set(coronaSize, coronaSize, 1);
        fxGroup.add(sprite);

        const range = Math.max(2, Math.min(eff.pointlight_range ?? 8, 25));
        const pt = new THREE.PointLight(color, 1.8, range);
        pt.position.set(eff.position[0], eff.position[1], eff.position[2]);
        fxGroup.add(pt);
      }
    }

    atomicMeshes.set(atomic.index, created);
  }

  instantiateVehicleWheels(clump, frameObjects, atomics, atomicMeshes);

  root.add(fxGroup);
  return { root, atomicMeshes, fxGroup, disposables };
}

const WHEEL_DUMMY_RE = /^wheel_([lr])([fbm])_dummy$/i;

/**
 * GTA SA (and III/VC) vehicle DFFs ship a single wheel model, normally under `wheel_rf_dummy`.
 * The game instances it on every other `wheel_??_dummy` at runtime and turns left-side wheels
 * 180° about Z so the rim faces outwards. Do the same so cars show all their wheels.
 * Clones share geometry and materials with the source and are registered under the source
 * atomic, so hiding that atomic hides every wheel.
 */
function instantiateVehicleWheels(
  clump: DffClump,
  frameObjects: THREE.Object3D[],
  atomics: Array<{ index: number; frame_index: number }>,
  atomicMeshes: Map<number, THREE.Object3D[]>,
): void {
  const dummies = new Map<number, { side: string }>();
  clump.frames.forEach((f, i) => {
    const m = WHEEL_DUMMY_RE.exec(f.name);
    if (m) dummies.set(i, { side: m[1]!.toLowerCase() });
  });
  if (dummies.size < 2) return;

  // Which dummy (if any) each atomic hangs under, and the frame chain from that dummy down to it.
  const owner = (frameIdx: number): { dummy: number; chain: number[] } | null => {
    const chain: number[] = [];
    let cur = frameIdx;
    for (let guard = 0; guard < 64 && cur >= 0 && cur < clump.frames.length; guard++) {
      if (dummies.has(cur)) return { dummy: cur, chain: chain.reverse() };
      chain.push(cur);
      const parent = clump.frames[cur]!.parent_index;
      if (parent === cur) break;
      cur = parent;
    }
    return null;
  };

  const occupied = new Set<number>();
  let source: { dummy: number; chain: number[]; atomicIndex: number; meshes: THREE.Object3D[] } | null = null;
  for (const atomic of atomics) {
    const meshes = atomicMeshes.get(atomic.index);
    if (!meshes || meshes.length === 0) continue;
    const frameName = (clump.frames[atomic.frame_index]?.name ?? "").toLowerCase();
    if (frameName.includes("_vlo")) continue;
    const o = owner(atomic.frame_index);
    if (!o) continue;
    occupied.add(o.dummy);
    // Prefer the right-front wheel: that is where the game reads the model from.
    if (!source || /^wheel_rf/i.test(clump.frames[o.dummy]!.name)) {
      // Copy: clones are appended to the registered list while iterating these.
      source = { ...o, atomicIndex: atomic.index, meshes: [...meshes] };
    }
  }
  if (!source) return;

  // Transform of the wheel atomic relative to its dummy.
  const rel = new THREE.Matrix4();
  for (const f of source.chain) rel.multiply(frameObjects[f]!.matrix);
  const flip = new THREE.Matrix4().makeRotationZ(Math.PI);
  const sourceSide = dummies.get(source.dummy)!.side;
  const registered = atomicMeshes.get(source.atomicIndex)!;

  for (const [dummyIdx, { side }] of dummies) {
    if (occupied.has(dummyIdx)) continue;
    const holder = new THREE.Group();
    holder.name = "wheel";
    holder.matrixAutoUpdate = false;
    holder.matrix.copy(side === sourceSide ? rel : flip.clone().multiply(rel));
    for (const mesh of source.meshes) {
      const clone = mesh.clone();
      holder.add(clone);
      registered.push(clone);
    }
    frameObjects[dummyIdx]!.add(holder);
  }
}

export interface ColDisplayOptions {
  showMesh: boolean;
  showShadowMesh: boolean;
  showSpheres: boolean;
  showBoxes: boolean;
  showBounds: boolean;
  opacity: number;
}

/**
 * Build a Three.js Group visualizing a GTA Collision model (COLL / COL2 / COL3 / COL4):
 * collision mesh, COL3 shadow mesh, spheres, boxes, and bounding box/sphere.
 */
export function buildColSceneGraph(
  col: ColModel,
  opts: ColDisplayOptions,
): { group: THREE.Group; disposables: Array<{ dispose: () => void }> } {
  const group = new THREE.Group();
  group.name = `col_${col.model_name}`;
  const disposables: Array<{ dispose: () => void }> = [];

  // 1. Collision Mesh (emerald translucent fill + crisp wireframe overlay)
  if (opts.showMesh && col.mesh_vertices.length > 0 && col.mesh_indices.length > 0) {
    const geom = new THREE.BufferGeometry();
    geom.setAttribute(
      "position",
      new THREE.Float32BufferAttribute(col.mesh_vertices, 3),
    );
    geom.setIndex(col.mesh_indices);
    geom.computeVertexNormals();
    disposables.push(geom);

    const fillMat = new THREE.MeshBasicMaterial({
      color: 0x10b981,
      transparent: true,
      opacity: opts.opacity * 0.45,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const wireMat = new THREE.MeshBasicMaterial({
      color: 0x34d399,
      wireframe: true,
      transparent: true,
      opacity: Math.min(1, opts.opacity + 0.25),
    });
    disposables.push(fillMat, wireMat);

    group.add(new THREE.Mesh(geom, fillMat));
    group.add(new THREE.Mesh(geom, wireMat));
  }

  // 2. COL3/COL4 Shadow Mesh (purple/indigo)
  if (
    opts.showShadowMesh &&
    col.shadow_vertices.length > 0 &&
    col.shadow_indices.length > 0
  ) {
    const geom = new THREE.BufferGeometry();
    geom.setAttribute(
      "position",
      new THREE.Float32BufferAttribute(col.shadow_vertices, 3),
    );
    geom.setIndex(col.shadow_indices);
    geom.computeVertexNormals();
    disposables.push(geom);

    const fillMat = new THREE.MeshBasicMaterial({
      color: 0xa855f7,
      transparent: true,
      opacity: opts.opacity * 0.35,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    const wireMat = new THREE.MeshBasicMaterial({
      color: 0xc084fc,
      wireframe: true,
      transparent: true,
      opacity: Math.min(1, opts.opacity + 0.2),
    });
    disposables.push(fillMat, wireMat);

    group.add(new THREE.Mesh(geom, fillMat));
    group.add(new THREE.Mesh(geom, wireMat));
  }

  // 3. Collision Spheres (cyan)
  if (opts.showSpheres && col.spheres.length > 0) {
    const unitSphere = new THREE.SphereGeometry(1, 16, 12);
    const fillMat = new THREE.MeshBasicMaterial({
      color: 0x06b6d4,
      transparent: true,
      opacity: opts.opacity * 0.4,
      depthWrite: false,
    });
    const wireMat = new THREE.MeshBasicMaterial({
      color: 0x22d3ee,
      wireframe: true,
      transparent: true,
      opacity: Math.min(1, opts.opacity + 0.2),
    });
    disposables.push(unitSphere, fillMat, wireMat);

    for (const sp of col.spheres) {
      if (sp.radius <= 0) continue;
      const m1 = new THREE.Mesh(unitSphere, fillMat);
      m1.position.set(sp.center[0], sp.center[1], sp.center[2]);
      m1.scale.setScalar(sp.radius);
      const m2 = new THREE.Mesh(unitSphere, wireMat);
      m2.position.copy(m1.position);
      m2.scale.setScalar(sp.radius);
      group.add(m1, m2);
    }
  }

  // 4. Collision Boxes (amber)
  if (opts.showBoxes && col.boxes.length > 0) {
    const unitBox = new THREE.BoxGeometry(1, 1, 1);
    const fillMat = new THREE.MeshBasicMaterial({
      color: 0xf59e0b,
      transparent: true,
      opacity: opts.opacity * 0.35,
      depthWrite: false,
    });
    const edgesGeom = new THREE.EdgesGeometry(unitBox);
    const lineMat = new THREE.LineBasicMaterial({
      color: 0xfbbf24,
      transparent: true,
      opacity: Math.min(1, opts.opacity + 0.3),
    });
    disposables.push(unitBox, edgesGeom, fillMat, lineMat);

    for (const bx of col.boxes) {
      const sx = Math.max(0.001, bx.max[0] - bx.min[0]);
      const sy = Math.max(0.001, bx.max[1] - bx.min[1]);
      const sz = Math.max(0.001, bx.max[2] - bx.min[2]);
      const cx = (bx.min[0] + bx.max[0]) * 0.5;
      const cy = (bx.min[1] + bx.max[1]) * 0.5;
      const cz = (bx.min[2] + bx.max[2]) * 0.5;

      const mesh = new THREE.Mesh(unitBox, fillMat);
      mesh.position.set(cx, cy, cz);
      mesh.scale.set(sx, sy, sz);
      const lines = new THREE.LineSegments(edgesGeom, lineMat);
      lines.position.set(cx, cy, cz);
      lines.scale.set(sx, sy, sz);
      group.add(mesh, lines);
    }
  }

  // 5. Bounding Box + Bounding Sphere (lime wireframe)
  if (opts.showBounds) {
    const b = col.bounds;
    const sx = Math.max(0.001, b.max[0] - b.min[0]);
    const sy = Math.max(0.001, b.max[1] - b.min[1]);
    const sz = Math.max(0.001, b.max[2] - b.min[2]);
    const cx = (b.min[0] + b.max[0]) * 0.5;
    const cy = (b.min[1] + b.max[1]) * 0.5;
    const cz = (b.min[2] + b.max[2]) * 0.5;

    const boxGeom = new THREE.BoxGeometry(sx, sy, sz);
    const edges = new THREE.EdgesGeometry(boxGeom);
    const mat = new THREE.LineBasicMaterial({
      color: 0x84cc16,
      transparent: true,
      opacity: 0.7,
    });
    disposables.push(boxGeom, edges, mat);
    const wireBox = new THREE.LineSegments(edges, mat);
    wireBox.position.set(cx, cy, cz);
    group.add(wireBox);

    if (b.sphere_radius > 0.001) {
      const sphGeom = new THREE.SphereGeometry(b.sphere_radius, 18, 12);
      const sphMat = new THREE.MeshBasicMaterial({
        color: 0x84cc16,
        wireframe: true,
        transparent: true,
        opacity: 0.2,
      });
      disposables.push(sphGeom, sphMat);
      const sph = new THREE.Mesh(sphGeom, sphMat);
      sph.position.set(
        b.sphere_center[0],
        b.sphere_center[1],
        b.sphere_center[2],
      );
      group.add(sph);
    }
  }

  return { group, disposables };
}
