import React, { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { Home, Loader2, Pause, Play, RotateCcw } from "lucide-react";
import { regionApi } from "../api/regionApi";
import { enexApi } from "../api/enexApi";
import { buildDffSceneGraph } from "../utils/threeBuilders";

interface SaveSafehousePreview3DProps {
  modelName: string;
  txdName: string;
  houseName: string;
  city: string;
  /** Every model that makes up the building; placed as the map places them near `anchor`. */
  parts?: string[];
  /** GTA position the pieces are looked up around (the front door). */
  anchor?: [number, number, number];
}

/** Interactive 3D WebGL preview for a GTA SA Safehouse building (.dff/.txd). */
export const SaveSafehousePreview3D: React.FC<SaveSafehousePreview3DProps> = ({
  modelName,
  txdName,
  houseName,
  city,
  parts,
  anchor,
}) => {
  const partsKey = `${(parts ?? []).join(",")}@${(anchor ?? []).join(",")}`;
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
    if (!canvas || !modelName) return;

    const width = canvas.clientWidth || 380;
    const height = canvas.clientHeight || 220;

    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    renderer.setSize(width, height, false);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x111318);

    const camera = new THREE.PerspectiveCamera(42, width / height, 0.2, 600);

    const ambient = new THREE.AmbientLight(0xffffff, 1.0);
    scene.add(ambient);

    const sun = new THREE.DirectionalLight(0xfff6e5, 1.35);
    sun.position.set(25, 45, 30);
    scene.add(sun);

    const fill = new THREE.DirectionalLight(0x90b4e8, 0.6);
    fill.position.set(-20, 15, -20);
    scene.add(fill);

    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2;
    scene.add(gtaRoot);

    let isMouseDown = false;
    let prevX = 0;
    let prevY = 0;
    let lookAtY = 4;
    let defaultRadius = 22;
    const spherical = { radius: 22, theta: -Math.PI * 0.72, phi: Math.PI / 3 };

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
      spherical.phi = Math.max(0.15, Math.min(Math.PI / 2 - 0.05, spherical.phi - dy * 0.01));
      updateCameraPos();
    };
    const onMouseUp = () => {
      isMouseDown = false;
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      spherical.radius = Math.max(
        defaultRadius * 0.25,
        Math.min(defaultRadius * 3.0, spherical.radius + e.deltaY * defaultRadius * 0.0012)
      );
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

    const buildOpts = {
      lightingMode: "studio" as const,
      nightBlend: 0.85,
      wireframe: false,
      backfaceCulling: false,
      show2dfx: false,
      hiddenAtomics: new Set<number>(),
    };

    // One model, or every piece of a building assembled where the map (IPL) places them.
    const loadPieces = async (): Promise<THREE.Group | null> => {
      const group = new THREE.Group();
      if (!parts || parts.length === 0 || !anchor) {
        const bundle = await regionApi.getModelPreview(modelName.toLowerCase(), txdName.toLowerCase());
        if (!bundle?.clump) return null;
        const built = buildDffSceneGraph(bundle.clump, bundle.textures, buildOpts);
        activeDisposables.push(...built.disposables);
        group.add(built.root);
        return group;
      }
      const near = await enexApi.regionInstances(anchor, 160);
      const dist = (p: [number, number, number]) => (p[0] - anchor[0]) ** 2 + (p[1] - anchor[1]) ** 2;
      const picked = parts
        .map((name) =>
          near
            .filter((i) => i.model_name.toLowerCase() === name.toLowerCase())
            .sort((a, b) => dist(a.pos) - dist(b.pos))[0],
        )
        .filter((i): i is NonNullable<typeof i> => !!i);
      const bundles = await Promise.all(
        picked.map((i) =>
          regionApi
            .getModelPreview(i.model_name.toLowerCase(), (i.txd_name || i.model_name).toLowerCase())
            .catch(() => null),
        ),
      );
      picked.forEach((inst, k) => {
        const bundle = bundles[k];
        if (!bundle?.clump) return;
        const built = buildDffSceneGraph(bundle.clump, bundle.textures, buildOpts);
        activeDisposables.push(...built.disposables);
        built.root.position.set(inst.pos[0] - anchor[0], inst.pos[1] - anchor[1], inst.pos[2] - anchor[2]);
        built.root.quaternion.set(-inst.rot[0], -inst.rot[1], -inst.rot[2], inst.rot[3]).normalize();
        group.add(built.root);
      });
      return group.children.length > 0 ? group : null;
    };

    loadPieces()
      .then((built) => {
        if (cancelled) {
          for (const d of activeDisposables) d.dispose();
          return;
        }
        if (!built) {
          setLoading(false);
          setErrorMsg(`Modelo '${modelName}.dff' não encontrado. Abra a pasta do GTA SA no topo do GTA Studio.`);
          return;
        }

        built.updateMatrixWorld(true);
        const localBox = new THREE.Box3().setFromObject(built);
        if (!localBox.isEmpty()) {
          const center = localBox.getCenter(new THREE.Vector3());
          built.position.sub(center);
        }
        gtaRoot.add(built);

        gtaRoot.updateMatrixWorld(true);
        const worldBox = new THREE.Box3().setFromObject(gtaRoot);
        if (!worldBox.isEmpty()) {
          gtaRoot.position.y = -worldBox.min.y;
          const size = worldBox.getSize(new THREE.Vector3());
          lookAtY = size.y * 0.42;
          defaultRadius = Math.max(size.length() * 0.95, 8);
          spherical.radius = defaultRadius;
          updateCameraPos();
        }
        setLoading(false);
      })
      .catch(() => {
        if (!cancelled) {
          setLoading(false);
          setErrorMsg("Abra a pasta do GTA SA no topo do GTA Studio para carregar o modelo 3D da casa.");
        }
      });

    let rafId = 0;
    const animate = () => {
      rafId = requestAnimationFrame(animate);
      if (autoSpinRef.current && !isMouseDown) {
        spherical.theta += 0.0035;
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
  }, [modelName, txdName, partsKey]);

  return (
    <div className="relative rounded-lg border border-zinc-800 bg-[#111318] overflow-hidden h-52 w-full overscroll-contain">
      <canvas ref={canvasRef} className="w-full h-full block cursor-grab active:cursor-grabbing" />

      <div className="absolute top-2 left-2.5 pointer-events-none flex flex-wrap items-center gap-1.5">
        <span className="rounded bg-zinc-950/85 border border-zinc-800 px-2 py-0.5 text-[10px] font-bold text-amber-300">
          {houseName}
        </span>
        <span className="rounded bg-zinc-950/80 border border-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-400">
          {city}
        </span>
      </div>

      <div className="absolute top-2 right-2 flex items-center gap-1">
        <button
          type="button"
          onClick={() => setAutoSpin((s) => !s)}
          className="p-1 rounded bg-zinc-950/85 border border-zinc-800 text-zinc-300 hover:text-amber-300"
          title={autoSpin ? "Pausar rotação" : "Girar automaticamente"}
        >
          {autoSpin ? <Pause className="w-3 h-3" /> : <Play className="w-3 h-3" />}
        </button>
        <button
          type="button"
          onClick={() => resetCamRef.current?.()}
          className="p-1 rounded bg-zinc-950/85 border border-zinc-800 text-zinc-300 hover:text-amber-300"
          title="Resetar câmera"
        >
          <RotateCcw className="w-3 h-3" />
        </button>
      </div>

      <div className="absolute bottom-1.5 left-2.5 pointer-events-none font-mono text-[9px] text-zinc-500">
        {parts && parts.length > 1 ? parts.join(" + ") : `${modelName}.dff · ${txdName}.txd`} · Arraste p/ girar · Scroll p/ zoom
      </div>

      {loading && (
        <div className="absolute inset-0 bg-zinc-950/65 flex items-center justify-center gap-2 text-xs text-zinc-300">
          <Loader2 className="w-4 h-4 animate-spin text-amber-400" />
          Carregando modelo 3D da casa...
        </div>
      )}

      {errorMsg && !loading && (
        <div className="absolute inset-0 bg-zinc-950/80 flex flex-col items-center justify-center p-4 text-center gap-1">
          <Home className="w-6 h-6 text-zinc-600" />
          <div className="text-[11px] text-zinc-400 max-w-xs">{errorMsg}</div>
        </div>
      )}
    </div>
  );
};
