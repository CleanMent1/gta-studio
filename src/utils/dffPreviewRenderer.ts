import * as THREE from "three";
import { regionApi } from "../api/regionApi";
import { buildDffSceneGraph } from "./threeBuilders";
import { tr } from "../i18n";

export interface DffPreview3DRequest {
  model_name?: string;
  txd_name?: string;
  dff_file_path?: string | null;
  txd_file_path?: string | null;
  lighting_mode?: "studio" | "day" | "night";
  night_blend?: number;
  size?: number;
}

/**
 * Render a `.dff` + `.txd` (from game catalog or ModLoader disk paths) from 4 camera angles
 * into a labeled 2x2 PNG sheet using an offscreen Three.js WebGL2 renderer.
 */
export async function renderDffPreviewGrid2x2(
  req: DffPreview3DRequest,
): Promise<{ png_base64: string; width: number; height: number }> {
  const modelName = String(req.model_name ?? "").trim();
  const txdName = String(req.txd_name ?? modelName).trim();
  const totalSize = Math.max(384, Math.min(1024, Number(req.size) || 768));
  const half = Math.floor(totalSize / 2);
  const lightingMode =
    req.lighting_mode === "day" || req.lighting_mode === "night"
      ? req.lighting_mode
      : "studio";
  const nightBlend = Math.max(
    0,
    Math.min(1, Number(req.night_blend ?? (lightingMode === "night" ? 1.0 : 0.0))),
  );

  const bundle = await regionApi.getModelPreviewHd({
    modelName,
    txdName,
    dffFilePath: req.dff_file_path ?? null,
    txdFilePath: req.txd_file_path ?? null,
  });

  const renderer = new THREE.WebGLRenderer({
    antialias: true,
    preserveDrawingBuffer: true,
    alpha: false,
  });
  renderer.setSize(half, half);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.setPixelRatio(1);

  const scene = new THREE.Scene();
  scene.background = new THREE.Color(
    lightingMode === "night" ? 0x0b1020 : lightingMode === "day" ? 0x93c5fd : 0x18181b,
  );

  // Studio / Day / Night lighting rig
  const hemi = new THREE.HemisphereLight(
    lightingMode === "night" ? 0x3b82f6 : 0xf8fafc,
    lightingMode === "night" ? 0x09090b : 0x27272a,
    lightingMode === "night" ? 0.55 : 1.15,
  );
  const key = new THREE.DirectionalLight(
    lightingMode === "night" ? 0x93c5fd : 0xfff7ed,
    lightingMode === "night" ? 0.85 : 1.45,
  );
  key.position.set(12, 18, 14);
  const fill = new THREE.DirectionalLight(0x94a3b8, 0.55);
  fill.position.set(-12, 6, -10);
  scene.add(hemi, key, fill);

  // Convert GTA SA Z-up to Three.js Y-up
  const gtaRoot = new THREE.Group();
  gtaRoot.rotation.x = -Math.PI / 2;
  scene.add(gtaRoot);

  const hiddenAtomics = new Set<number>();
  for (const a of bundle.clump.atomics) {
    const fn = (bundle.clump.frames[a.frame_index]?.name ?? "").toLowerCase();
    if (fn.includes("_dam") || fn.includes("_vlo")) hiddenAtomics.add(a.index);
  }

  const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
    lightingMode:
      lightingMode === "day"
        ? "gta_day"
        : lightingMode === "night"
          ? "gta_night"
          : "studio",
    nightBlend,
    wireframe: false,
    backfaceCulling: false,
    show2dfx: true,
    hiddenAtomics,
  });
  gtaRoot.add(built.root);
  scene.updateMatrixWorld(true);

  const box = new THREE.Box3().setFromObject(gtaRoot);
  const center = new THREE.Vector3();
  const sizeVec = new THREE.Vector3();
  box.getCenter(center);
  box.getSize(sizeVec);
  const radius = Math.max(0.5, sizeVec.length() * 0.5);

  // Subtle floor grid beneath model
  const grid = new THREE.GridHelper(Math.max(6, radius * 3.5), 12, 0x3f3f46, 0x27272a);
  grid.position.set(center.x, box.min.y - 0.02, center.z);
  scene.add(grid);

  const camera = new THREE.PerspectiveCamera(40, 1, 0.05, Math.max(500, radius * 25));
  const dist = (radius / Math.sin(THREE.MathUtils.degToRad(20))) * 1.12;

  const views: Array<{ label: string; azDeg: number; elDeg: number; gx: number; gy: number }> = [
    { label: "3/4 Frente", azDeg: 38, elDeg: 22, gx: 0, gy: 0 },
    { label: "Frente", azDeg: 0, elDeg: 10, gx: half, gy: 0 },
    { label: "Lateral", azDeg: 90, elDeg: 12, gx: 0, gy: half },
    { label: "Costas", azDeg: 180, elDeg: 16, gx: half, gy: half },
  ];

  const outCanvas = document.createElement("canvas");
  outCanvas.width = half * 2;
  outCanvas.height = half * 2;
  const ctx = outCanvas.getContext("2d");
  if (!ctx) {
    renderer.dispose();
    throw new Error("Falha ao criar canvas 2D para preview 3D.");
  }

  for (const v of views) {
    const az = THREE.MathUtils.degToRad(v.azDeg);
    const el = THREE.MathUtils.degToRad(v.elDeg);
    camera.position.set(
      center.x + Math.sin(az) * Math.cos(el) * dist,
      center.y + Math.sin(el) * dist,
      center.z + Math.cos(az) * Math.cos(el) * dist,
    );
    camera.lookAt(center);
    renderer.render(scene, camera);

    ctx.drawImage(renderer.domElement, v.gx, v.gy, half, half);

    // Subtle divider & angle label badge
    ctx.strokeStyle = "rgba(255,255,255,0.18)";
    ctx.lineWidth = 2;
    ctx.strokeRect(v.gx + 1, v.gy + 1, half - 2, half - 2);

    ctx.fillStyle = "rgba(9,9,11,0.75)";
    ctx.fillRect(v.gx + 8, v.gy + 8, 92, 22);
    ctx.fillStyle = "#facc15";
    ctx.font = "bold 12px sans-serif";
    ctx.fillText(tr(v.label), v.gx + 14, v.gy + 23);
  }

  // Cleanup GPU resources
  for (const d of built.disposables) d.dispose();
  renderer.dispose();

  const dataUrl = outCanvas.toDataURL("image/png");
  const png_base64 = dataUrl.replace(/^data:image\/png;base64,/, "");
  return { png_base64, width: outCanvas.width, height: outCanvas.height };
}
