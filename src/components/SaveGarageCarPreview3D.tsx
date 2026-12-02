import React, { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { Car, Loader2, Pause, Play, RotateCcw } from "lucide-react";
import { regionApi } from "../api/regionApi";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import {
  adaptiveThumbBgClass,
  getCarColsData,
  isometricThumbRenderer,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

const GARAGE_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

interface GarageCarThumbProps {
  modelName: string | null;
  txdName: string | null;
}

/** Mini 3D isometric thumbnail rendered via the shared isometricThumbRenderer cache (same as Handling & NPC views). */
export const GarageCarMiniThumb: React.FC<GarageCarThumbProps> = ({ modelName, txdName }) => {
  const dff = modelName?.toLowerCase() ?? "";
  const txd = (txdName || modelName || "").toLowerCase();
  const key = dff ? isometricThumbRenderer.makeKey(dff, txd, GARAGE_THUMB_OPTS, 0) : "";
  const cachedInit = key ? isometricThumbRenderer.getCachedResult(key) ?? null : null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle"
  );

  useEffect(() => {
    if (!dff || !key) {
      setThumb(null);
      setStatus("missing");
      return;
    }
    const hit = isometricThumbRenderer.getCachedResult(key);
    if (hit) {
      setThumb(hit);
      setStatus("ready");
      return;
    }
    let cancelled = false;
    setStatus("loading");
    isometricThumbRenderer
      .requestThumbnailWithContrast(dff, txd, GARAGE_THUMB_OPTS, 0)
      .then((res) => {
        if (!cancelled) {
          setThumb(res);
          setStatus("ready");
        }
      })
      .catch(() => {
        if (!cancelled) setStatus("missing");
      });
    return () => {
      cancelled = true;
      isometricThumbRenderer.cancelQueued(key);
    };
  }, [dff, txd, key]);

  const bgClass = adaptiveThumbBgClass(thumb?.bgTone ?? "neutral");

  return (
    <div
      className={`w-16 h-12 rounded-lg border border-zinc-800 overflow-hidden shrink-0 flex items-center justify-center ${bgClass}`}
    >
      {thumb?.dataUrl ? (
        <img
          src={thumb.dataUrl}
          alt={dff}
          className="w-full h-full object-contain"
          draggable={false}
        />
      ) : status === "loading" ? (
        <Loader2 className="w-4 h-4 animate-spin text-zinc-500" />
      ) : (
        <Car className="w-5 h-5 text-zinc-600" />
      )}
    </div>
  );
};

interface SaveGarageCarPreview3DProps {
  modelName: string | null;
  txdName: string | null;
  displayLabel: string;
  color1: number;
  color2: number;
  color3: number;
  color4: number;
}

/** Interactive 3D WebGL preview for a saved garage vehicle with live carcols.dat paint colors. */
export const SaveGarageCarPreview3D: React.FC<SaveGarageCarPreview3DProps> = ({
  modelName,
  txdName,
  displayLabel,
  color1,
  color2,
  color3,
  color4,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [loading, setLoading] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [autoSpin, setAutoSpin] = useState(true);
  const autoSpinRef = useRef(true);
  const resetCamRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    autoSpinRef.current = autoSpin;
  }, [autoSpin]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !modelName) {
      setErrorMsg(modelName ? null : "Abra a pasta do GTA SA no topo do GTA Studio para ver o modelo 3D.");
      return;
    }

    const width = canvas.clientWidth || 420;
    const height = canvas.clientHeight || 240;

    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    renderer.setSize(width, height, false);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x111216);

    const camera = new THREE.PerspectiveCamera(40, width / height, 0.1, 100);

    const ambient = new THREE.AmbientLight(0xffffff, 0.95);
    scene.add(ambient);

    const dirLight1 = new THREE.DirectionalLight(0xffffff, 1.4);
    dirLight1.position.set(5, 10, 7);
    scene.add(dirLight1);

    const dirLight2 = new THREE.DirectionalLight(0x90b0e0, 0.7);
    dirLight2.position.set(-5, 4, -5);
    scene.add(dirLight2);

    const grid = new THREE.GridHelper(8, 16, 0x3f3f46, 0x27272a);
    grid.position.y = -0.01;
    scene.add(grid);

    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2;
    scene.add(gtaRoot);

    let isMouseDown = false;
    let prevX = 0;
    let prevY = 0;
    let lookAtY = 0.6;
    let defaultRadius = 5.5;
    const spherical = { radius: 5.5, theta: -Math.PI * 0.72, phi: Math.PI / 3 };

    const updateCameraPos = () => {
      camera.position.x = spherical.radius * Math.sin(spherical.phi) * Math.sin(spherical.theta);
      camera.position.y = lookAtY + spherical.radius * Math.cos(spherical.phi);
      camera.position.z = spherical.radius * Math.sin(spherical.phi) * Math.cos(spherical.theta);
      camera.lookAt(0, lookAtY, 0);
    };
    updateCameraPos();

    resetCamRef.current = () => {
      spherical.radius = defaultRadius;
      spherical.theta = -Math.PI * 0.72;
      spherical.phi = Math.PI / 3;
      updateCameraPos();
    };

    const onMouseDown = (e: MouseEvent) => {
      isMouseDown = true;
      prevX = e.clientX;
      prevY = e.clientY;
    };
    const onMouseMove = (e: MouseEvent) => {
      if (!isMouseDown) return;
      const dx = e.clientX - prevX;
      const dy = e.clientY - prevY;
      prevX = e.clientX;
      prevY = e.clientY;
      spherical.theta -= dx * 0.01;
      spherical.phi = Math.max(0.12, Math.min(Math.PI / 2 - 0.04, spherical.phi - dy * 0.01));
      updateCameraPos();
    };
    const onMouseUp = () => {
      isMouseDown = false;
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      spherical.radius = Math.max(1.8, Math.min(18, spherical.radius + e.deltaY * 0.005));
      updateCameraPos();
    };

    canvas.addEventListener("mousedown", onMouseDown);
    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
    canvas.addEventListener("wheel", onWheel, { passive: false });

    const resizeObs = new ResizeObserver(() => {
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (w > 0 && h > 0) {
        renderer.setSize(w, h, false);
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
      }
    });
    resizeObs.observe(canvas);

    let activeDisposables: Array<{ dispose: () => void }> = [];
    let cancelled = false;
    setLoading(true);
    setErrorMsg(null);

    const vehDff = modelName.toLowerCase();
    const vehTxd = (txdName || modelName).toLowerCase();

    Promise.all([regionApi.getModelPreview(vehDff, vehTxd), getCarColsData()])
      .then(([bundle, carCols]) => {
        if (cancelled) return;
        if (!bundle?.clump) {
          setLoading(false);
          setErrorMsg(`Modelo '${vehDff}.dff' não encontrado no catálogo do GTA SA.`);
          return;
        }

        let vehicleColors:
          | {
              color1?: [number, number, number];
              color2?: [number, number, number];
              color3?: [number, number, number];
              color4?: [number, number, number];
            }
          | undefined;

        if (carCols) {
          const cmap = new Map(carCols.colors.map((c) => [c.id, c]));
          const c1 = cmap.get(color1);
          const c2 = cmap.get(color2);
          const c3 = cmap.get(color3);
          const c4 = cmap.get(color4);
          vehicleColors = {
            color1: c1 ? [c1.r, c1.g, c1.b] : undefined,
            color2: c2 ? [c2.r, c2.g, c2.b] : undefined,
            color3: c3 ? [c3.r, c3.g, c3.b] : undefined,
            color4: c4 ? [c4.r, c4.g, c4.b] : undefined,
          };
        }

        const hiddenAtomics = new Set<number>();
        for (const a of bundle.clump.atomics) {
          const fname = (bundle.clump.frames[a.frame_index]?.name ?? "").toLowerCase();
          if (fname.includes("_dam") || fname.includes("_vlo")) {
            hiddenAtomics.add(a.index);
          }
        }

        const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
          lightingMode: "studio",
          nightBlend: 0.88,
          wireframe: false,
          backfaceCulling: false,
          show2dfx: false,
          hiddenAtomics,
          vehicleColors,
        });

        if (cancelled) {
          for (const d of built.disposables) d.dispose();
          return;
        }
        activeDisposables = built.disposables;

        built.root.position.set(0, 0, 0);
        built.root.updateMatrixWorld(true);
        const localBox = new THREE.Box3().setFromObject(built.root);
        if (!localBox.isEmpty()) {
          const center = localBox.getCenter(new THREE.Vector3());
          built.root.position.sub(center);
        }
        gtaRoot.add(built.root);

        gtaRoot.updateMatrixWorld(true);
        const worldBox = new THREE.Box3().setFromObject(gtaRoot);
        if (!worldBox.isEmpty()) {
          gtaRoot.position.y = -worldBox.min.y;
          const size = worldBox.getSize(new THREE.Vector3());
          lookAtY = size.y * 0.45;
          defaultRadius = Math.max(size.length() * 1.15, 3.8);
          spherical.radius = defaultRadius;
          updateCameraPos();
        }
        setLoading(false);
      })
      .catch((err) => {
        if (!cancelled) {
          setLoading(false);
          setErrorMsg(String(err));
        }
      });

    let rafId = 0;
    const animate = () => {
      rafId = requestAnimationFrame(animate);
      if (autoSpinRef.current && !isMouseDown) {
        spherical.theta += 0.0045;
        updateCameraPos();
      }
      renderer.render(scene, camera);
    };
    animate();

    return () => {
      cancelled = true;
      cancelAnimationFrame(rafId);
      resizeObs.disconnect();
      canvas.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
      canvas.removeEventListener("wheel", onWheel);
      for (const d of activeDisposables) d.dispose();
      renderer.dispose();
    };
  }, [modelName, txdName, color1, color2, color3, color4]);

  return (
    <div className="relative rounded-xl border border-zinc-800 bg-[#111216] overflow-hidden h-64 w-full">
      <canvas ref={canvasRef} className="w-full h-full block cursor-grab active:cursor-grabbing" />

      {/* Top overlay title */}
      <div className="absolute top-2.5 left-3 pointer-events-none flex items-center gap-2">
        <span className="rounded-md bg-zinc-950/85 border border-zinc-800 px-2 py-0.5 text-[11px] font-bold text-amber-300">
          {displayLabel}
        </span>
        {modelName && (
          <span className="rounded-md bg-zinc-950/80 border border-zinc-800 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
            {modelName}.dff
          </span>
        )}
      </div>

      {/* Controls */}
      <div className="absolute top-2.5 right-2.5 flex items-center gap-1">
        <button
          type="button"
          onClick={() => setAutoSpin((s) => !s)}
          className="p-1.5 rounded-md bg-zinc-950/85 border border-zinc-800 text-zinc-300 hover:text-amber-300"
          title={autoSpin ? "Pausar rotação" : "Girar automaticamente"}
        >
          {autoSpin ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
        </button>
        <button
          type="button"
          onClick={() => resetCamRef.current?.()}
          className="p-1.5 rounded-md bg-zinc-950/85 border border-zinc-800 text-zinc-300 hover:text-amber-300"
          title="Resetar câmera"
        >
          <RotateCcw className="w-3.5 h-3.5" />
        </button>
      </div>

      <div className="absolute bottom-2 left-3 pointer-events-none text-[10px] text-zinc-500">
        Arraste p/ girar 360° · Role p/ zoom · Cores reais do <code className="text-zinc-400">carcols.dat</code>
      </div>

      {loading && (
        <div className="absolute inset-0 bg-zinc-950/60 flex items-center justify-center gap-2 text-xs text-zinc-300">
          <Loader2 className="w-4 h-4 animate-spin text-amber-400" />
          Carregando modelo 3D...
        </div>
      )}

      {errorMsg && !loading && (
        <div className="absolute inset-0 bg-zinc-950/80 flex flex-col items-center justify-center p-4 text-center gap-1">
          <Car className="w-7 h-7 text-zinc-600" />
          <div className="text-xs text-zinc-400 max-w-xs">{errorMsg}</div>
        </div>
      )}
    </div>
  );
};
