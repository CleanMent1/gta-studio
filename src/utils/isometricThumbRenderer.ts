import * as THREE from "three";
import { regionApi } from "../api/regionApi";
import { dataApi, type CarColsFile, type CarColor } from "../api/dataApi";
import type { LightingMode } from "../types/viewport";
import { buildDffSceneGraph } from "./threeBuilders";
import { hideWeaponMuzzleFlash } from "./weaponMuzzle";

export type IsoAngle = "ne" | "se" | "sw" | "nw";

export type AdaptiveBgTone = "light" | "neutral" | "dark";

export interface ThumbRenderOptions {
  angle: IsoAngle;
  lightingMode: LightingMode;
  wireframe: boolean;
  framing?: "full" | "head_closeup";
  /** IMG file name (e.g. `player.img`) whose model/TXD win over same-named files elsewhere. */
  sourceImg?: string;
  vehicleColors?: {
    color1?: [number, number, number];
    color2?: [number, number, number];
    color3?: [number, number, number];
    color4?: [number, number, number];
  };
}

export interface ThumbResult {
  dataUrl: string;
  avgLuminance: number;
  bgTone: AdaptiveBgTone;
}

/**
 * Tailwind-friendly adaptive background style chosen from the rendered model's perceptual luminance:
 * - Dark object/NPC -> soft bright studio background so dark silhouettes are crystal clear
 * - Mid-tone object/NPC -> balanced medium slate studio background
 * - Bright/white object/NPC -> deep dark background for high contrast
 */
export function adaptiveThumbBgClass(tone: AdaptiveBgTone): string {
  switch (tone) {
    case "light":
      return "bg-[radial-gradient(circle_at_50%_35%,_#f4f4f5_0%,_#d4d4d8_65%,_#a1a1aa_100%)] border-zinc-400/50";
    case "neutral":
      return "bg-[radial-gradient(circle_at_50%_35%,_#63636e_0%,_#3f3f46_65%,_#27272a_100%)] border-zinc-600/70";
    case "dark":
      return "bg-[radial-gradient(circle_at_50%_35%,_#27272a_0%,_#18181b_65%,_#09090b_100%)] border-zinc-700/80";
  }
}

export function adaptiveThumbBgLabel(tone: AdaptiveBgTone): string {
  switch (tone) {
    case "light":
      return "Fundo claro (item escuro)";
    case "neutral":
      return "Fundo neutro (contraste médio)";
    case "dark":
      return "Fundo escuro (item claro)";
  }
}

const THUMB_SIZE = 224;
const MAX_CACHE_ENTRIES = 1200;

const ANGLE_DIRS: Record<IsoAngle, [number, number, number]> = {
  ne: [1, 0.82, 1],
  se: [1, 0.82, -1],
  sw: [-1, 0.82, -1],
  nw: [-1, 0.82, 1],
};

let carColsCache: CarColsFile | null = null;
let carColsLoading: Promise<CarColsFile | null> | null = null;

export async function getCarColsData(): Promise<CarColsFile | null> {
  if (carColsCache) return carColsCache;
  if (!carColsLoading) {
    carColsLoading = dataApi
      .loadCarCols(true)
      .then(
        (res) => {
          carColsCache = res;
          return res;
        },
        () => {
          return dataApi.loadCarCols(false).then(
            (res2) => {
              carColsCache = res2;
              return res2;
            },
            () => null
          );
        }
      )
      .finally(() => {
        carColsLoading = null;
      });
  }
  return carColsLoading;
}

export function clearCarColsCache(): void {
  carColsCache = null;
}

interface QueueJob {
  key: string;
  modelName: string;
  txdName: string;
  options: ThumbRenderOptions;
  resolve: (res: ThumbResult) => void;
  reject: (err: string) => void;
}

/**
 * Shared single-context offscreen WebGL2 renderer for crisp true-isometric (OrthographicCamera)
 * 3D object/vehicle/ped/weapon thumbnails with TXD textures and automatic luminance-based
 * adaptive contrast background detection.
 *
 * Uses a single WebGL context + serialized job queue + LRU cache to avoid exhausting WebGL context limits.
 */
class IsometricThumbRenderer {
  private renderer: THREE.WebGLRenderer | null = null;
  private scene: THREE.Scene | null = null;
  private camera: THREE.OrthographicCamera | null = null;
  private studioLights: THREE.Group | null = null;
  private gtaRoot: THREE.Group | null = null;
  private pixelBuf: Uint8Array | null = null;

  private cache = new Map<string, ThumbResult>();
  private inFlight = new Map<string, Promise<ThumbResult>>();
  private queue: QueueJob[] = [];
  private processing = false;

  private ensureInit() {
    if (this.renderer) return;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      preserveDrawingBuffer: true,
      powerPreference: "high-performance",
    });
    renderer.setSize(THUMB_SIZE, THUMB_SIZE, false);
    renderer.setPixelRatio(1);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.08;
    this.renderer = renderer;
    this.pixelBuf = new Uint8Array(THUMB_SIZE * THUMB_SIZE * 4);

    const scene = new THREE.Scene();
    this.scene = scene;

    const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.01, 5000);
    this.camera = camera;

    // 3-point isometric studio lighting
    const lights = new THREE.Group();
    const hemi = new THREE.HemisphereLight(0xe0f2fe, 0x27272a, 1.05);
    const key = new THREE.DirectionalLight(0xfffbeb, 1.45);
    key.position.set(12, 18, 14);
    const fill = new THREE.DirectionalLight(0x93c5fd, 0.55);
    fill.position.set(-14, 8, -10);
    lights.add(hemi, key, fill);
    scene.add(lights);
    this.studioLights = lights;

    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2; // GTA Z-up -> Three.js Y-up
    scene.add(gtaRoot);
    this.gtaRoot = gtaRoot;
  }

  public makeKey(
    modelName: string,
    txdName: string,
    opts: ThumbRenderOptions,
    cacheEpoch: number,
  ): string {
    const vcKey = opts.vehicleColors
      ? `|vc:${opts.vehicleColors.color1?.join(",") ?? ""}_${opts.vehicleColors.color2?.join(",") ?? ""}_${opts.vehicleColors.color3?.join(",") ?? ""}_${opts.vehicleColors.color4?.join(",") ?? ""}`
      : "";
    const frKey = opts.framing === "head_closeup" ? "|head" : "";
    const srcKey = opts.sourceImg ? `|src:${opts.sourceImg.toLowerCase()}` : "";
    return `v2|${cacheEpoch}|${modelName.toLowerCase()}|${txdName.toLowerCase()}|${opts.angle}|${opts.lightingMode}|${opts.wireframe ? 1 : 0}${frKey}${srcKey}${vcKey}`;
  }

  public getCached(key: string): string | undefined {
    return this.cache.get(key)?.dataUrl;
  }

  public getCachedResult(key: string): ThumbResult | undefined {
    return this.cache.get(key);
  }

  public clearCache(): void {
    this.cache.clear();
    carColsCache = null;
  }

  /** Remove a still-queued (not yet started) job if a virtualized row scrolled off screen. */
  public cancelQueued(key: string): void {
    const idx = this.queue.findIndex((j) => j.key === key);
    if (idx >= 0) {
      this.queue.splice(idx, 1);
      this.inFlight.delete(key);
    }
  }

  public requestThumbnail(
    modelName: string,
    txdName: string,
    options: ThumbRenderOptions,
    cacheEpoch: number,
  ): Promise<string> {
    return this.requestThumbnailWithContrast(
      modelName,
      txdName,
      options,
      cacheEpoch,
    ).then((r) => r.dataUrl);
  }

  public requestThumbnailWithContrast(
    modelName: string,
    txdName: string,
    options: ThumbRenderOptions,
    cacheEpoch: number,
  ): Promise<ThumbResult> {
    const key = this.makeKey(modelName, txdName, options, cacheEpoch);
    const hit = this.cache.get(key);
    if (hit) return Promise.resolve(hit);

    const pending = this.inFlight.get(key);
    if (pending) return pending;

    const promise = new Promise<ThumbResult>((resolve, reject) => {
      this.queue.push({ key, modelName, txdName, options, resolve, reject });
      this.pumpQueue();
    }).finally(() => {
      this.inFlight.delete(key);
    });

    this.inFlight.set(key, promise);
    return promise;
  }

  private async pumpQueue(): Promise<void> {
    if (this.processing) return;
    this.processing = true;

    try {
      while (this.queue.length > 0) {
        const job = this.queue.shift()!;
        try {
          const res = await this.renderOne(job);
          if (this.cache.size >= MAX_CACHE_ENTRIES) {
            const firstKey = this.cache.keys().next().value;
            if (firstKey !== undefined) this.cache.delete(firstKey);
          }
          this.cache.set(job.key, res);
          job.resolve(res);
        } catch (err) {
          job.reject(String(err));
        }
        // Yield briefly to keep UI scrolling butter-smooth at 60fps
        await new Promise((r) => setTimeout(r, 0));
      }
    } finally {
      this.processing = false;
    }
  }

  /**
   * Measure perceptual luminance (`0..1`) of all non-transparent rendered pixels in the
   * WebGL framebuffer and pick the highest-contrast adaptive background tone.
   */
  private measureRenderedContrast(renderer: THREE.WebGLRenderer): {
    avgLuminance: number;
    bgTone: AdaptiveBgTone;
  } {
    const gl = renderer.getContext();
    const buf = this.pixelBuf;
    if (!buf) return { avgLuminance: 0.45, bgTone: "neutral" };

    try {
      gl.readPixels(
        0,
        0,
        THUMB_SIZE,
        THUMB_SIZE,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        buf,
      );
    } catch {
      return { avgLuminance: 0.45, bgTone: "neutral" };
    }

    let sumLum = 0;
    let count = 0;
    // Sample every 2nd pixel in X & Y (112x112 = 12,544 samples -> <0.1ms)
    for (let y = 0; y < THUMB_SIZE; y += 2) {
      const rowOff = y * THUMB_SIZE * 4;
      for (let x = 0; x < THUMB_SIZE; x += 2) {
        const idx = rowOff + x * 4;
        const a = buf[idx + 3];
        if (a < 40) continue;
        // Undo premultiplied alpha when applicable so edge pixels don't skew darker
        const invA = a < 255 ? 255 / a : 1;
        const r = Math.min(255, buf[idx] * invA) / 255;
        const g = Math.min(255, buf[idx + 1] * invA) / 255;
        const b = Math.min(255, buf[idx + 2] * invA) / 255;
        sumLum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        count += 1;
      }
    }

    if (count === 0) {
      return { avgLuminance: 0.45, bgTone: "neutral" };
    }
    const avgLuminance = sumLum / count;
    const bgTone: AdaptiveBgTone =
      avgLuminance < 0.34 ? "light" : avgLuminance > 0.60 ? "dark" : "neutral";
    return { avgLuminance, bgTone };
  }

  private async renderOne(job: QueueJob): Promise<ThumbResult> {
    this.ensureInit();
    const renderer = this.renderer!;
    const scene = this.scene!;
    const camera = this.camera!;
    const gtaRoot = this.gtaRoot!;
    const lights = this.studioLights!;

    const bundle = await regionApi.getModelPreview(
      job.modelName,
      job.txdName,
      job.options.sourceImg,
    );

    // 1. Determine model category: Vehicle vs Ped vs Prop/Weapon
    const carCols = await getCarColsData();
    const carEntry = carCols?.cars.find(
      (c) => c.vehicle_name.toLowerCase() === job.modelName.toLowerCase()
    );
    const hasVehicleFrames = bundle.clump.frames.some((f) =>
      /^(chassis|wheel_|bonnet|boot|windscreen|exhaust|ped_frontseat|ped_backseat|door_|wing_|rudder|elevator|rotor)/i.test(
        f.name
      )
    );
    const isSkinned =
      bundle.clump.bone_hierarchy.length > 0 ||
      bundle.clump.geometries.some(
        (g) => g.has_skin_plg || (g.skin && g.skin.num_bones > 0)
      );
    // A skinned model is never a vehicle, even when its name is in carcols.dat
    // (the `coach` jacket in player.img shares its name with the bus).
    const isVehicle = hasVehicleFrames || (Boolean(carEntry) && !isSkinned);

    const isHeadCloseup = job.options.framing === "head_closeup";
    const isPed =
      !isVehicle &&
      (isHeadCloseup ||
        isSkinned ||
        bundle.clump.frames.some((f) =>
          /^(pelvis|bip01|bip02|spine|head|neck|jaw|face|skel|clavicle|l_foot|r_foot|l_hand|r_hand|l_leg|r_leg|l_arm|r_arm)/i.test(
            f.name
          )
        ));

    // 2. Resolve vehicle colors from carcols.dat if not explicitly provided
    let vehicleColors = job.options.vehicleColors;
    if (!vehicleColors && isVehicle && carEntry && carCols && carEntry.variations.length > 0) {
      const colorMap = new Map<number, CarColor>();
      for (const c of carCols.colors) colorMap.set(c.id, c);
      const firstVar = carEntry.variations[0];
      if (firstVar) {
        const c1 = firstVar.colors[0] !== undefined ? colorMap.get(firstVar.colors[0]) : undefined;
        const c2 = firstVar.colors[1] !== undefined ? colorMap.get(firstVar.colors[1]) : undefined;
        const c3 = firstVar.colors[2] !== undefined ? colorMap.get(firstVar.colors[2]) : undefined;
        const c4 = firstVar.colors[3] !== undefined ? colorMap.get(firstVar.colors[3]) : undefined;
        vehicleColors = {
          color1: c1 ? [c1.r, c1.g, c1.b] : undefined,
          color2: c2 ? [c2.r, c2.g, c2.b] : undefined,
          color3: c3 ? [c3.r, c3.g, c3.b] : undefined,
          color4: c4 ? [c4.r, c4.g, c4.b] : undefined,
        };
      }
    }

    // Hide damaged (`_dam`) and low-detail LOD (`_vlo`) parts on vehicles for cleaner thumbnails
    const hiddenAtomics = new Set<number>();
    const atomics = bundle.clump.atomics;
    for (const a of atomics) {
      const fname = (bundle.clump.frames[a.frame_index]?.name ?? "").toLowerCase();
      if (fname.includes("_dam") || fname.includes("_vlo")) {
        hiddenAtomics.add(a.index);
      }
    }

    const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
      lightingMode: job.options.lightingMode,
      nightBlend: 0.88,
      wireframe: job.options.wireframe,
      backfaceCulling: false,
      show2dfx: job.options.lightingMode === "gta_night",
      hiddenAtomics,
      vehicleColors,
    });

    // 3. Set orientation according to model type:
    // - Peds: already oriented with +Y up in RenderWare skeleton -> rotation (0, 0, 0)
    // - Vehicles & Props: GTA Z-up -> Three.js Y-up -> rotation.x = -Math.PI / 2
    if (isPed) {
      gtaRoot.rotation.set(0, 0, 0);
    } else {
      gtaRoot.rotation.set(-Math.PI / 2, 0, 0);
    }

    // Weapons: no muzzle flash in the thumbnail (only weapon DFFs use that texture)
    hideWeaponMuzzleFlash(built.root);

    // 4. Center model locally at origin before mounting into gtaRoot
    built.root.position.set(0, 0, 0);
    built.root.updateMatrixWorld(true);
    const localBox = new THREE.Box3().setFromObject(built.root);
    if (!localBox.isEmpty()) {
      const localCenter = localBox.getCenter(new THREE.Vector3());
      built.root.position.sub(localCenter);
    }

    while (gtaRoot.children.length > 0) {
      gtaRoot.remove(gtaRoot.children[0]);
    }
    gtaRoot.add(built.root);
    lights.visible = job.options.lightingMode === "studio";

    // Compute tight world-space bounding box and frame perfectly in true isometric orthographic view
    gtaRoot.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(gtaRoot);
    const center = box.isEmpty()
      ? new THREE.Vector3(0, 0, 0)
      : box.getCenter(new THREE.Vector3());
    const size = box.isEmpty()
      ? new THREE.Vector3(2, 2, 2)
      : box.getSize(new THREE.Vector3());
    const radius = Math.max(size.length() * 0.5, 0.25);

    // 5. Select direction vector:
    // - Pedestrians: facing +Z, camera in portrait 3/4 view
    // - Vehicles: front is -Z, camera in showroom 3/4 view (front-left / front-right)
    // - Props / Other: standard isometric
    let dirVec: THREE.Vector3;
    if (isHeadCloseup) {
      // Retrato close-up próximo ao rosto do personagem
      dirVec = new THREE.Vector3(0.22, 0.04, 1.0).normalize();
    } else if (isPed) {
      const isAltAngle = job.options.angle === "nw" || job.options.angle === "sw";
      dirVec = new THREE.Vector3(isAltAngle ? -0.38 : 0.38, 0.12, 1.0).normalize();
    } else if (isVehicle) {
      const vehAngles: Record<IsoAngle, [number, number, number]> = {
        ne: [-1.15, 0.52, -1.0], // Front-Left showroom (default)
        nw: [1.15, 0.52, -1.0],  // Front-Right
        se: [-1.15, 0.52, 1.0],  // Rear-Left
        sw: [1.15, 0.52, 1.0],   // Rear-Right
      };
      dirVec = new THREE.Vector3(...vehAngles[job.options.angle]).normalize();
    } else {
      dirVec = new THREE.Vector3(...ANGLE_DIRS[job.options.angle]).normalize();
    }

    const focusPoint =
      isHeadCloseup && !box.isEmpty()
        ? new THREE.Vector3(center.x, box.max.y - size.y * 0.14, center.z)
        : center;

    camera.position.copy(focusPoint).addScaledVector(dirVec, radius * 3.5);
    camera.lookAt(focusPoint);
    camera.updateMatrixWorld(true);

    // Project all 8 AABB corners into camera space for razor-sharp isometric auto-framing
    let maxExtent = 0.5;
    if (isHeadCloseup && !box.isEmpty()) {
      // Se for apenas a cabeça (ex.: head.dff do player.img), usa metade da altura; se for corpo inteiro, enquadra os ~30% superiores (rosto + ombros)
      const isHeadOnly = size.y < 0.7;
      maxExtent = isHeadOnly
        ? Math.max(size.x, size.y, size.z) * 0.62
        : Math.max(size.y * 0.165, 0.15);
    } else if (!box.isEmpty()) {
      const invCam = new THREE.Matrix4().copy(camera.matrixWorldInverse);
      const corners = [
        new THREE.Vector3(box.min.x, box.min.y, box.min.z),
        new THREE.Vector3(box.min.x, box.min.y, box.max.z),
        new THREE.Vector3(box.min.x, box.max.y, box.min.z),
        new THREE.Vector3(box.min.x, box.max.y, box.max.z),
        new THREE.Vector3(box.max.x, box.min.y, box.min.z),
        new THREE.Vector3(box.max.x, box.min.y, box.max.z),
        new THREE.Vector3(box.max.x, box.max.y, box.min.z),
        new THREE.Vector3(box.max.x, box.max.y, box.max.z),
      ];
      let minX = Infinity,
        maxX = -Infinity,
        minY = Infinity,
        maxY = -Infinity;
      for (const c of corners) {
        c.applyMatrix4(invCam);
        if (c.x < minX) minX = c.x;
        if (c.x > maxX) maxX = c.x;
        if (c.y < minY) minY = c.y;
        if (c.y > maxY) maxY = c.y;
      }
      maxExtent = Math.max((maxX - minX) * 0.5, (maxY - minY) * 0.5, 0.15) * 1.16;
    }

    camera.left = -maxExtent;
    camera.right = maxExtent;
    camera.top = maxExtent;
    camera.bottom = -maxExtent;
    camera.near = 0.01;
    camera.far = Math.max(1000, radius * 12);
    camera.updateProjectionMatrix();

    renderer.setClearColor(
      job.options.lightingMode === "gta_night" ? 0x090b16 : 0x000000,
      job.options.lightingMode === "gta_night" ? 1 : 0,
    );
    renderer.clear();
    renderer.render(scene, camera);

    const { avgLuminance, bgTone } =
      job.options.lightingMode === "gta_night"
        ? { avgLuminance: 0.7, bgTone: "dark" as AdaptiveBgTone }
        : this.measureRenderedContrast(renderer);

    const dataUrl = renderer.domElement.toDataURL("image/webp", 0.86);

    // Dispose GPU resources immediately so VRAM stays flat even after 10,000+ thumbnails
    gtaRoot.remove(built.root);
    for (const d of built.disposables) d.dispose();

    return { dataUrl, avgLuminance, bgTone };
  }
}

export const isometricThumbRenderer = new IsometricThumbRenderer();
