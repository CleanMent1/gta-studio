import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { open } from "../i18n/dialog";
import {
  Box,
  Eye,
  EyeOff,
  FolderOpen,
  Grid3x3,
  Image as ImageIcon,
  Layers,
  Lightbulb,
  Moon,
  Package,
  RefreshCw,
  RotateCw,
  Shield,
  Sparkles,
  Sun,
  Trash2,
} from "lucide-react";
import {
  modloaderApi,
  type ModLoaderSaveResult,
} from "../api/modloaderApi";
import { viewportApi } from "../api/viewportApi";
import type {
  DecodedRgbaTexture,
  LightingMode,
  ViewportScene,
} from "../types/viewport";
import type { TxdState } from "../types/txd";
import { buildColSceneGraph, buildDffSceneGraph } from "../utils/threeBuilders";
import { ViewportTxdPanel } from "./ViewportTxdPanel";

interface Viewport3DViewProps {
  isActive?: boolean;
  scene: ViewportScene | null;
  txdRevision: number;
  /** TXD open in the TXD editor (edited from the Textures panel too). */
  txd: TxdState | null;
  onTxdState: (next: TxdState) => void;
  onSaveTxdOriginal: () => Promise<void>;
  onSaveTxdModLoader: () => Promise<void>;
  onSceneChange: (next: ViewportScene) => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type InspectorTab = "parts" | "collision" | "textures";

export function Viewport3DView({
  isActive = true,
  scene,
  txdRevision,
  txd,
  onTxdState,
  onSaveTxdOriginal,
  onSaveTxdModLoader,
  onSceneChange,
  onModLoaderSaved,
  notify,
}: Viewport3DViewProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const threeSceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const gtaRootRef = useRef<THREE.Group | null>(null);
  const gridRef = useRef<THREE.GridHelper | null>(null);
  const axesRef = useRef<THREE.AxesHelper | null>(null);
  const studioLightsRef = useRef<THREE.Group | null>(null);
  const dffHolderRef = useRef<THREE.Group | null>(null);
  const colHolderRef = useRef<THREE.Group | null>(null);
  const dffDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const colDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const atomicMeshesRef = useRef<Map<number, THREE.Object3D[]>>(new Map());
  const autoRotateRef = useRef(false);
  const isActiveRef = useRef(isActive);
  isActiveRef.current = isActive;

  // Render settings
  const [lightingMode, setLightingMode] = useState<LightingMode>("studio");
  const [nightBlend, setNightBlend] = useState(0.85);
  const [wireframe, setWireframe] = useState(false);
  const [backfaceCulling, setBackfaceCulling] = useState(false);
  const [show2dfx, setShow2dfx] = useState(true);
  const [showGrid, setShowGrid] = useState(true);
  const [showDff, setShowDff] = useState(true);
  const [autoRotate, setAutoRotate] = useState(false);

  // Parts visibility
  const [hiddenAtomics, setHiddenAtomics] = useState<Set<number>>(new Set());
  // Textures hidden on the model (lowercase names); those areas render untextured.
  const [hiddenTextures, setHiddenTextures] = useState<Set<string>>(new Set());

  // Collision display settings
  const [selectedColIdx, setSelectedColIdx] = useState(0);
  const [colFilter, setColFilter] = useState("");
  const [colShowMesh, setColShowMesh] = useState(true);
  const [colShowShadow, setColShowShadow] = useState(true);
  const [colShowSpheres, setColShowSpheres] = useState(true);
  const [colShowBoxes, setColShowBoxes] = useState(true);
  const [colShowBounds, setColShowBounds] = useState(false);
  const [colOpacity, setColOpacity] = useState(0.55);

  // Decoded RGBA textures map
  const [texVersion, setTexVersion] = useState(0);
  const textureMapRef = useRef<Map<string, DecodedRgbaTexture>>(new Map());
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("parts");

  useEffect(() => {
    autoRotateRef.current = autoRotate;
  }, [autoRotate]);

  // Reset part visibility and default selected COL index whenever a new DFF/COL is loaded
  const sceneKey = `${scene?.dff_source_path ?? ""}|${scene?.col_source ?? ""}`;
  useEffect(() => {
    setHiddenAtomics(new Set());
    setHiddenTextures(new Set());
    if (scene?.col_models && scene.col_models.length > 0) {
      // Auto-select matching collision model name if multiple models exist in the .col
      const stem = (scene.dff_name ?? "")
        .replace(/\.dff$/i, "")
        .toLowerCase();
      const matchIdx = stem
        ? scene.col_models.findIndex(
            (m) => m.model_name.toLowerCase() === stem,
          )
        : -1;
      setSelectedColIdx(matchIdx >= 0 ? matchIdx : 0);
    } else {
      setSelectedColIdx(0);
    }
  }, [sceneKey, scene?.dff_name, scene?.col_models]);

  // Live-sync textures whenever the user edits the TXD in the Editor TXD tab!
  useEffect(() => {
    if (!scene?.clump) return;
    viewportApi
      .syncEditorTxd()
      .then((updated) => onSceneChange(updated))
      .catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [txdRevision]);

  // Fetch binary RGBA textures for all found bindings
  useEffect(() => {
    let cancelled = false;
    const found = (scene?.textures ?? []).filter((t) => t.found);
    if (found.length === 0) {
      textureMapRef.current.clear();
      setTexVersion((v) => v + 1);
      return;
    }

    Promise.all(
      found.map(async (b) => {
        try {
          const decoded = await viewportApi.getTextureRgba(b.name);
          return [b.name.toLowerCase(), decoded] as const;
        } catch {
          return null;
        }
      }),
    ).then((results) => {
      if (cancelled) return;
      const next = new Map<string, DecodedRgbaTexture>();
      for (const item of results) {
        if (item) next.set(item[0], item[1]);
      }
      textureMapRef.current = next;
      setTexVersion((v) => v + 1);
    });

    return () => {
      cancelled = true;
    };
  }, [scene?.textures, scene?.resolved_txd_sources, txdRevision]);

  // Fit camera nicely around current scene content (DFF or COL)
  const fitCameraToBounds = useCallback(
    (direction?: [number, number, number]) => {
      const root = gtaRootRef.current;
      const cam = cameraRef.current;
      const controls = controlsRef.current;
      if (!root || !cam || !controls) return;

      root.updateMatrixWorld(true);
      const box = new THREE.Box3().setFromObject(root);
      if (box.isEmpty()) {
        cam.position.set(4, 3, 5);
        controls.target.set(0, 0.5, 0);
        controls.update();
        return;
      }

      const center = box.getCenter(new THREE.Vector3());
      const sphere = box.getBoundingSphere(new THREE.Sphere());
      const radius = Math.max(sphere.radius, 0.5);
      const fovRad = (cam.fov * Math.PI) / 180;
      const dist = (radius / Math.sin(fovRad / 2)) * 1.25;

      const dir = direction
        ? new THREE.Vector3(...direction).normalize()
        : new THREE.Vector3(0.8, 0.45, 0.95).normalize();

      cam.position.copy(center).addScaledVector(dir, dist);
      cam.near = Math.max(0.01, radius * 0.005);
      cam.far = Math.max(500, radius * 40);
      cam.updateProjectionMatrix();
      controls.target.copy(center);
      controls.update();
    },
    [],
  );

  // Initialize Three.js WebGL2 engine once
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: false,
      powerPreference: "high-performance",
    });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(el.clientWidth || 800, el.clientHeight || 600);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.08;
    el.innerHTML = "";
    el.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const threeScene = new THREE.Scene();
    threeScene.background = new THREE.Color(0x111216);
    threeSceneRef.current = threeScene;

    const camera = new THREE.PerspectiveCamera(
      48,
      (el.clientWidth || 800) / Math.max(1, el.clientHeight || 600),
      0.05,
      2000,
    );
    camera.position.set(4, 2.5, 5);
    cameraRef.current = camera;

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.08;
    controls.screenSpacePanning = true;
    controlsRef.current = controls;

    // 3-Point Studio Lighting Rig
    const studioLights = new THREE.Group();
    const hemi = new THREE.HemisphereLight(0xdbeafe, 0x27272a, 0.95);
    const key = new THREE.DirectionalLight(0xfffbeb, 1.45);
    key.position.set(12, 18, 14);
    const fill = new THREE.DirectionalLight(0x93c5fd, 0.55);
    fill.position.set(-14, 8, -10);
    const rim = new THREE.DirectionalLight(0xfbbf24, 0.35);
    rim.position.set(0, -10, -12);
    studioLights.add(hemi, key, fill, rim);
    threeScene.add(studioLights);
    studioLightsRef.current = studioLights;

    // Ground Grid & Axis helper
    const grid = new THREE.GridHelper(24, 24, 0x3f3f46, 0x27272a);
    threeScene.add(grid);
    gridRef.current = grid;

    const axes = new THREE.AxesHelper(2);
    threeScene.add(axes);
    axesRef.current = axes;

    // GTA Z-up -> Three.js Y-up root container
    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2;
    threeScene.add(gtaRoot);
    gtaRootRef.current = gtaRoot;

    const dffHolder = new THREE.Group();
    const colHolder = new THREE.Group();
    gtaRoot.add(dffHolder, colHolder);
    dffHolderRef.current = dffHolder;
    colHolderRef.current = colHolder;

    let rafId = 0;
    const animate = () => {
      rafId = requestAnimationFrame(animate);
      if (!isActiveRef.current) return;
      if (autoRotateRef.current && gtaRootRef.current) {
        gtaRootRef.current.rotation.z += 0.006;
      }
      controls.update();
      renderer.render(threeScene, camera);
    };
    animate();

    const ro = new ResizeObserver(() => {
      const w = el.clientWidth;
      const h = el.clientHeight;
      if (w > 0 && h > 0) {
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
        renderer.setSize(w, h);
      }
    });
    ro.observe(el);

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      controls.dispose();
      renderer.dispose();
      for (const d of dffDisposablesRef.current) d.dispose();
      for (const d of colDisposablesRef.current) d.dispose();
    };
  }, []);

  // Toggle grid, background color (day/night), and studio lights
  useEffect(() => {
    if (gridRef.current) gridRef.current.visible = showGrid;
    if (axesRef.current) axesRef.current.visible = showGrid;
    if (studioLightsRef.current) {
      studioLightsRef.current.visible = lightingMode === "studio";
    }
    if (threeSceneRef.current) {
      threeSceneRef.current.background = new THREE.Color(
        lightingMode === "gta_night"
          ? 0x090b14
          : lightingMode === "gta_day"
            ? 0x1a202c
            : 0x111216,
      );
    }
  }, [showGrid, lightingMode]);

  // Rebuild DFF mesh group when clump, textures, lighting, or render toggles change
  useEffect(() => {
    const holder = dffHolderRef.current;
    if (!holder) return;

    while (holder.children.length > 0) {
      holder.remove(holder.children[0]);
    }
    for (const d of dffDisposablesRef.current) d.dispose();
    dffDisposablesRef.current = [];
    atomicMeshesRef.current = new Map();

    if (!scene?.clump) return;

    const visibleTextures =
      hiddenTextures.size === 0
        ? textureMapRef.current
        : new Map([...textureMapRef.current].filter(([name]) => !hiddenTextures.has(name)));
    const built = buildDffSceneGraph(scene.clump, visibleTextures, {
      lightingMode,
      nightBlend,
      wireframe,
      backfaceCulling,
      show2dfx,
      hiddenAtomics,
    });

    built.root.visible = showDff;
    holder.add(built.root);
    atomicMeshesRef.current = built.atomicMeshes;
    dffDisposablesRef.current = built.disposables;
  }, [
    scene?.clump,
    texVersion,
    hiddenTextures,
    lightingMode,
    nightBlend,
    wireframe,
    backfaceCulling,
    show2dfx,
    showDff,
    // hiddenAtomics is also toggled cheaply below without rebuilding GPU buffers
    // eslint-disable-next-line react-hooks/exhaustive-deps
  ]);

  // Fast visibility toggle for DFF Atomic checkboxes without rebuilding geometry
  useEffect(() => {
    for (const [atomicIdx, meshes] of atomicMeshesRef.current.entries()) {
      const vis = !hiddenAtomics.has(atomicIdx);
      for (const m of meshes) m.visible = vis;
    }
  }, [hiddenAtomics]);

  // Rebuild Collision overlay group when active collision model or layer toggles change
  const activeCol = scene?.col_models[selectedColIdx] ?? null;
  useEffect(() => {
    const holder = colHolderRef.current;
    if (!holder) return;

    while (holder.children.length > 0) {
      holder.remove(holder.children[0]);
    }
    for (const d of colDisposablesRef.current) d.dispose();
    colDisposablesRef.current = [];

    if (!activeCol) return;

    const built = buildColSceneGraph(activeCol, {
      showMesh: colShowMesh,
      showShadowMesh: colShowShadow,
      showSpheres: colShowSpheres,
      showBoxes: colShowBoxes,
      showBounds: colShowBounds,
      opacity: colOpacity,
    });
    holder.add(built.group);
    colDisposablesRef.current = built.disposables;
  }, [
    activeCol,
    colShowMesh,
    colShowShadow,
    colShowSpheres,
    colShowBoxes,
    colShowBounds,
    colOpacity,
  ]);

  // Auto-fit camera whenever a new DFF or COL is loaded
  useEffect(() => {
    if (scene?.clump || activeCol) {
      if (gtaRootRef.current) gtaRootRef.current.rotation.z = 0;
      const id = setTimeout(() => fitCameraToBounds(), 40);
      return () => clearTimeout(id);
    }
  }, [sceneKey, selectedColIdx, fitCameraToBounds, scene?.clump, activeCol]);

  // File pickers
  const handleOpenDff = async () => {
    const picked = await open({
      title: "Abrir modelo 3D RenderWare (.dff)",
      filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const next = await viewportApi.loadDffFile(picked);
      onSceneChange(next);
      const foundCount = next.textures.filter((t) => t.found).length;
      notify(
        "ok",
        `DFF carregado: ${next.dff_name} (${next.total_triangles.toLocaleString()} tris, ${foundCount}/${next.textures.length} texturas)`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleAttachTxd = async () => {
    const picked = await open({
      title: "Anexar arquivo TXD ao modelo 3D",
      filters: [{ name: "RenderWare TXD", extensions: ["txd"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const next = await viewportApi.attachTxdFile(picked);
      onSceneChange(next);
      const foundCount = next.textures.filter((t) => t.found).length;
      notify(
        "ok",
        `TXD anexado (${foundCount}/${next.textures.length} texturas aplicadas)`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleOpenCol = async () => {
    const picked = await open({
      title: "Abrir arquivo de colisão GTA (.col)",
      filters: [{ name: "GTA Collision", extensions: ["col"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const next = await viewportApi.loadColFile(picked);
      onSceneChange(next);
      setInspectorTab("collision");
      notify(
        "ok",
        `Colisão carregada: ${next.col_source} (${next.col_models.length} modelo(s))`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  // Atomic part rows for Parts inspector
  const partRows = useMemo(() => {
    const clump = scene?.clump;
    if (!clump) return [];
    const atomics =
      clump.atomics.length > 0
        ? clump.atomics
        : clump.geometries.map((_, idx) => ({
            index: idx,
            frame_index: 0,
            geometry_index: idx,
            flags: 0,
          }));
    return atomics.map((a) => {
      const frame = clump.frames[a.frame_index];
      const geom = clump.geometries[a.geometry_index];
      return {
        atomicIndex: a.index,
        name: frame?.name ?? `atomic_${a.index}`,
        verts: geom?.vertex_count ?? 0,
        tris: geom?.triangle_count ?? 0,
        isDamaged: (frame?.name ?? "").toLowerCase().includes("_dam"),
        isLod: (frame?.name ?? "").toLowerCase().includes("_vlo"),
      };
    });
  }, [scene?.clump]);

  const filteredCols = useMemo(() => {
    const models = scene?.col_models ?? [];
    const q = colFilter.trim().toLowerCase();
    return models
      .map((m, idx) => ({ m, idx }))
      .filter(
        ({ m }) =>
          !q ||
          m.model_name.toLowerCase().includes(q) ||
          String(m.model_id).includes(q),
      );
  }, [scene?.col_models, colFilter]);

  const foundTexCount = (scene?.textures ?? []).filter((t) => t.found).length;
  const totalTexCount = (scene?.textures ?? []).length;

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950">
      {/* Top 3D Viewport Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/60 px-3 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            onClick={handleOpenDff}
            className="flex items-center gap-1.5 rounded-md bg-amber-500 px-2.5 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
          >
            <FolderOpen className="h-3.5 w-3.5" />
            Abrir DFF
          </button>
          <button
            onClick={handleAttachTxd}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
          >
            <ImageIcon className="h-3.5 w-3.5 text-amber-400" />
            Anexar TXD
          </button>
          <button
            onClick={handleOpenCol}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-zinc-200 hover:border-emerald-500/60 hover:text-emerald-300"
          >
            <Shield className="h-3.5 w-3.5 text-emerald-400" />
            Abrir COL
          </button>
          <button
            onClick={() =>
              viewportApi
                .syncEditorTxd()
                .then((next) => {
                  onSceneChange(next);
                  notify("ok", "Texturas sincronizadas com o Editor TXD");
                })
                .catch((e) => notify("err", String(e)))
            }
            title="Reaplica as texturas do TXD aberto no Editor TXD"
            className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            <RefreshCw className="h-3.5 w-3.5 text-sky-400" />
            Sync TXD
          </button>
          {scene?.dff_name && (
            <button
              onClick={() =>
                modloaderApi
                  .saveViewportDff()
                  .then(onModLoaderSaved)
                  .catch((e) => notify("err", String(e)))
              }
              title={`Salvar ${scene.dff_name} em modloader/gta-studio/ seguindo as regras do ModLoader`}
              className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1.5 font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
            >
              <Package className="h-3.5 w-3.5" />
              Salvar no ModLoader
            </button>
          )}
        </div>

        {/* Lighting Mode Switcher */}
        <div className="flex flex-wrap items-center gap-1.5">
          <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5 text-[11px]">
            {(
              [
                ["studio", "Estúdio", Lightbulb],
                ["unlit", "Unlit", Sparkles],
                ["gta_day", "GTA Dia", Sun],
                ["gta_night", "GTA Noite", Moon],
              ] as const
            ).map(([mode, label, Icon]) => (
              <button
                key={mode}
                onClick={() => setLightingMode(mode)}
                className={`flex items-center gap-1 rounded px-2 py-1 font-medium transition ${
                  lightingMode === mode
                    ? "bg-amber-500 text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-100"
                }`}
              >
                <Icon className="h-3 w-3" />
                {label}
              </button>
            ))}
          </div>

          {lightingMode === "gta_night" && (
            <div className="flex items-center gap-1.5 rounded-md border border-indigo-500/40 bg-indigo-500/10 px-2 py-1 text-[11px] text-indigo-200">
              <span>Dia</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={nightBlend}
                onChange={(e) => setNightBlend(Number(e.target.value))}
                className="w-20 accent-indigo-400"
              />
              <span>Noite ({Math.round(nightBlend * 100)}%)</span>
            </div>
          )}

          <button
            onClick={() => setShow2dfx((v) => !v)}
            title="Exibir luzes e coronas 2DFX (0x0253F2F8)"
            className={`rounded-md border px-2 py-1 text-[11px] font-medium ${
              show2dfx
                ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            2DFX ({scene?.total_2dfx_lights ?? 0})
          </button>
          <button
            onClick={() => setWireframe((v) => !v)}
            className={`rounded-md border px-2 py-1 text-[11px] font-medium ${
              wireframe
                ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            Wireframe
          </button>
          <button
            onClick={() => setShowGrid((v) => !v)}
            title="Mostrar/ocultar Grade e Eixos"
            className={`rounded-md border p-1.5 ${
              showGrid
                ? "border-zinc-700 bg-zinc-800 text-zinc-100"
                : "border-zinc-800 bg-zinc-900 text-zinc-500"
            }`}
          >
            <Grid3x3 className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => setAutoRotate((v) => !v)}
            title="Auto-girar modelo (Turntable)"
            className={`rounded-md border p-1.5 ${
              autoRotate
                ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-500"
            }`}
          >
            <RotateCw className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Main Split: WebGL2 Canvas + Inspector Sidebar */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* 3D WebGL2 Canvas Stage */}
        <div className="relative flex-1 overflow-hidden bg-zinc-950">
          <div ref={containerRef} className="h-full w-full" />

          {/* Empty State Overlay */}
          {!scene?.clump && !activeCol && (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center p-6">
              <div className="pointer-events-auto max-w-md rounded-2xl border border-dashed border-zinc-700 bg-zinc-900/90 p-7 text-center shadow-2xl backdrop-blur">
                <Box className="mx-auto mb-3 h-10 w-10 text-amber-400" />
                <h2 className="text-sm font-semibold text-zinc-100">
                  Viewport 3D Unificado (DFF + TXD + Luz + Colisão)
                </h2>
                <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                  Abra um modelo <code className="text-amber-400">.dff</code> ou colisão{" "}
                  <code className="text-emerald-400">.col</code>, dê duplo clique em um{" "}
                  <code>.dff</code> / <code>.col</code> no <strong>IMG Explorer</strong>, ou
                  arraste arquivos direto para a janela. Texturas editadas no{" "}
                  <strong>Editor TXD</strong> atualizam aqui em tempo real.
                </p>
                <div className="mt-4 flex justify-center gap-2 text-xs">
                  <button
                    onClick={handleOpenDff}
                    className="rounded-lg bg-amber-500 px-3.5 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
                  >
                    Abrir DFF
                  </button>
                  <button
                    onClick={handleOpenCol}
                    className="rounded-lg border border-zinc-700 bg-zinc-800 px-3.5 py-1.5 font-medium text-zinc-200 hover:bg-zinc-700"
                  >
                    Abrir COL
                  </button>
                </div>
              </div>
            </div>
          )}

          {/* Top-Left HUD Stats */}
          {(scene?.clump || activeCol) && (
            <div className="pointer-events-none absolute left-3 top-3 flex flex-col gap-1 rounded-lg border border-zinc-800/80 bg-zinc-950/80 px-3 py-2 text-[11px] backdrop-blur">
              {scene?.clump && (
                <>
                  <div className="flex items-center gap-2">
                    <span className="font-mono font-semibold text-amber-400">
                      {scene.dff_name}
                    </span>
                    <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] text-zinc-300">
                      RW {scene.clump.rw_version}
                    </span>
                  </div>
                  <div className="text-zinc-400">
                    {scene.total_vertices.toLocaleString()} vértices ·{" "}
                    {scene.total_triangles.toLocaleString()} triângulos ·{" "}
                    {partRows.length} peça(s) · Texturas:{" "}
                    <span
                      className={
                        foundTexCount === totalTexCount
                          ? "text-emerald-400"
                          : "text-amber-300"
                      }
                    >
                      {foundTexCount}/{totalTexCount}
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-1.5 text-[10px]">
                    {scene.has_day_colors && (
                      <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-amber-300">
                        Prelight Dia
                      </span>
                    )}
                    {scene.has_night_colors && (
                      <span className="rounded bg-indigo-500/20 px-1.5 py-0.5 text-indigo-300">
                        Noite 0x0253F2F9
                      </span>
                    )}
                    {scene.total_2dfx_lights > 0 && (
                      <span className="rounded bg-yellow-500/15 px-1.5 py-0.5 text-yellow-300">
                        {scene.total_2dfx_lights} Luz(es) 2DFX
                      </span>
                    )}
                  </div>
                </>
              )}
              {activeCol && (
                <div className="text-emerald-300">
                  COL: <span className="font-mono">{activeCol.model_name}</span> (
                  {activeCol.version_label}) ·{" "}
                  {Math.floor(activeCol.mesh_indices.length / 3)} faces ·{" "}
                  {activeCol.spheres.length} esf · {activeCol.boxes.length} caixas
                </div>
              )}
            </div>
          )}

          {/* Bottom-Left Quick Camera Presets */}
          {(scene?.clump || activeCol) && (
            <div className="absolute bottom-3 left-3 flex items-center gap-1 rounded-lg border border-zinc-800 bg-zinc-950/85 p-1 text-[11px] backdrop-blur">
              {(
                [
                  ["Persp", [0.8, 0.45, 0.95]],
                  ["Frente", [0, 0.15, 1]],
                  ["Trás", [0, 0.15, -1]],
                  ["Lateral", [1, 0.15, 0]],
                  ["Topo", [0, 1, 0.01]],
                ] as const
              ).map(([label, dir]) => (
                <button
                  key={label}
                  onClick={() =>
                    fitCameraToBounds([dir[0], dir[1], dir[2]])
                  }
                  className="rounded px-2 py-1 text-zinc-300 hover:bg-zinc-800 hover:text-amber-300"
                >
                  {label}
                </button>
              ))}
            </div>
          )}
        </div>

        {/* Right Inspector Sidebar (Parts / Collision / Textures) */}
        <aside className="flex w-80 shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/75 text-xs">
          <div className="grid grid-cols-3 border-b border-zinc-800 text-[11px] font-semibold">
            {(
              [
                ["parts", `Peças (${partRows.length})`, Layers],
                ["collision", `Colisão (${scene?.col_models.length ?? 0})`, Shield],
                ["textures", `Texturas (${foundTexCount}/${totalTexCount})`, ImageIcon],
              ] as const
            ).map(([id, label, Icon]) => (
              <button
                key={id}
                onClick={() => setInspectorTab(id)}
                className={`flex items-center justify-center gap-1 border-b-2 px-2 py-2.5 transition ${
                  inspectorTab === id
                    ? "border-amber-500 text-amber-400"
                    : "border-transparent text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <Icon className="h-3.5 w-3.5 shrink-0" />
                <span className="truncate">{label}</span>
              </button>
            ))}
          </div>

          <div className="flex-1 overflow-y-auto p-3 space-y-3">
            {/* TAB 1: DFF PARTS / FRAME HIERARCHY */}
            {inspectorTab === "parts" && (
              <>
                <div className="flex items-center justify-between">
                  <label className="flex items-center gap-1.5 text-zinc-200">
                    <input
                      type="checkbox"
                      checked={showDff}
                      onChange={(e) => setShowDff(e.target.checked)}
                      className="accent-amber-500"
                    />
                    Exibir Modelo 3D (DFF)
                  </label>
                  <label className="flex items-center gap-1.5 text-[11px] text-zinc-400">
                    <input
                      type="checkbox"
                      checked={backfaceCulling}
                      onChange={(e) => setBackfaceCulling(e.target.checked)}
                      className="accent-amber-500"
                    />
                    Cull Faces
                  </label>
                </div>

                {partRows.length === 0 ? (
                  <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-zinc-500">
                    Nenhum modelo DFF carregado.
                  </div>
                ) : (
                  <>
                    <div className="flex flex-wrap gap-1 text-[11px]">
                      <button
                        onClick={() => setHiddenAtomics(new Set())}
                        className="rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300 hover:bg-zinc-800"
                      >
                        Mostrar Todas
                      </button>
                      <button
                        onClick={() =>
                          setHiddenAtomics(
                            new Set(
                              partRows
                                .filter((p) => p.isDamaged)
                                .map((p) => p.atomicIndex),
                            ),
                          )
                        }
                        className="rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300 hover:bg-zinc-800"
                      >
                        Ocultar _dam
                      </button>
                      <button
                        onClick={() =>
                          setHiddenAtomics((prev) => {
                            const next = new Set(prev);
                            for (const p of partRows) {
                              if (p.isLod) next.add(p.atomicIndex);
                            }
                            return next;
                          })
                        }
                        className="rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300 hover:bg-zinc-800"
                      >
                        Ocultar LOD
                      </button>
                    </div>

                    <div className="space-y-1">
                      {partRows.map((p) => {
                        const visible = !hiddenAtomics.has(p.atomicIndex);
                        return (
                          <label
                            key={p.atomicIndex}
                            className={`flex cursor-pointer items-center justify-between rounded-md border px-2.5 py-1.5 transition ${
                              visible
                                ? "border-zinc-800 bg-zinc-950 text-zinc-100"
                                : "border-zinc-900 bg-zinc-950/40 text-zinc-500"
                            }`}
                          >
                            <div className="flex min-w-0 items-center gap-2">
                              <input
                                type="checkbox"
                                checked={visible}
                                onChange={(e) => {
                                  setHiddenAtomics((prev) => {
                                    const next = new Set(prev);
                                    if (e.target.checked)
                                      next.delete(p.atomicIndex);
                                    else next.add(p.atomicIndex);
                                    return next;
                                  });
                                }}
                                className="accent-amber-500"
                              />
                              <span className="truncate font-mono text-[11px]">
                                {p.name}
                              </span>
                            </div>
                            <span className="ml-2 shrink-0 text-[10px] text-zinc-500">
                              {p.tris} tris
                            </span>
                          </label>
                        );
                      })}
                    </div>
                  </>
                )}
              </>
            )}

            {/* TAB 2: COLLISION VIEWER (COLL / COL2 / COL3) */}
            {inspectorTab === "collision" && (
              <>
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate font-medium text-emerald-400">
                    {scene?.col_source ?? "Nenhuma colisão carregada"}
                  </span>
                  {scene?.col_models && scene.col_models.length > 0 && (
                    <button
                      onClick={() =>
                        viewportApi
                          .clearCol()
                          .then(onSceneChange)
                          .catch(() => {})
                      }
                      title="Remover colisão da cena"
                      className="rounded p-1 text-rose-400 hover:bg-rose-500/15"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>

                {!activeCol ? (
                  <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-zinc-400 space-y-2">
                    <p>
                      Veículos do GTA SA já possuem colisão embutida (chunk{" "}
                      <code>0x0253F2FA</code>) carregada automaticamente. Para objetos do
                      mapa, abra um arquivo <code>.col</code> externo ou direto do{" "}
                      <strong>IMG Explorer</strong>.
                    </p>
                    <button
                      onClick={handleOpenCol}
                      className="w-full rounded-md bg-emerald-500/20 py-1.5 font-semibold text-emerald-300 hover:bg-emerald-500/30"
                    >
                      Abrir arquivo .col
                    </button>
                  </div>
                ) : (
                  <>
                    {/* Layer toggles */}
                    <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-2.5 space-y-2">
                      <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                        <span>Camadas de Colisão</span>
                        <button
                          onClick={() => setShowDff((v) => !v)}
                          className="flex items-center gap-1 rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-normal text-zinc-200 hover:bg-zinc-700"
                        >
                          {showDff ? (
                            <>
                              <EyeOff className="h-3 w-3" /> Ocultar DFF
                            </>
                          ) : (
                            <>
                              <Eye className="h-3 w-3" /> Mostrar DFF
                            </>
                          )}
                        </button>
                      </div>

                      <label className="flex items-center justify-between text-zinc-200">
                        <span className="flex items-center gap-2">
                          <input
                            type="checkbox"
                            checked={colShowMesh}
                            onChange={(e) => setColShowMesh(e.target.checked)}
                            className="accent-emerald-500"
                          />
                          <span className="h-2.5 w-2.5 rounded-sm bg-emerald-400" />
                          Malha de Colisão
                        </span>
                        <span className="font-mono text-[10px] text-zinc-400">
                          {Math.floor(activeCol.mesh_indices.length / 3)} faces
                        </span>
                      </label>

                      <label className="flex items-center justify-between text-zinc-200">
                        <span className="flex items-center gap-2">
                          <input
                            type="checkbox"
                            checked={colShowShadow}
                            onChange={(e) => setColShowShadow(e.target.checked)}
                            className="accent-purple-500"
                          />
                          <span className="h-2.5 w-2.5 rounded-sm bg-purple-400" />
                          Shadow Mesh (COL3)
                        </span>
                        <span className="font-mono text-[10px] text-zinc-400">
                          {Math.floor(activeCol.shadow_indices.length / 3)} faces
                        </span>
                      </label>

                      <label className="flex items-center justify-between text-zinc-200">
                        <span className="flex items-center gap-2">
                          <input
                            type="checkbox"
                            checked={colShowSpheres}
                            onChange={(e) => setColShowSpheres(e.target.checked)}
                            className="accent-cyan-500"
                          />
                          <span className="h-2.5 w-2.5 rounded-full bg-cyan-400" />
                          Esferas
                        </span>
                        <span className="font-mono text-[10px] text-zinc-400">
                          {activeCol.spheres.length}
                        </span>
                      </label>

                      <label className="flex items-center justify-between text-zinc-200">
                        <span className="flex items-center gap-2">
                          <input
                            type="checkbox"
                            checked={colShowBoxes}
                            onChange={(e) => setColShowBoxes(e.target.checked)}
                            className="accent-amber-500"
                          />
                          <span className="h-2.5 w-2.5 rounded-sm bg-amber-400" />
                          Caixas (Boxes)
                        </span>
                        <span className="font-mono text-[10px] text-zinc-400">
                          {activeCol.boxes.length}
                        </span>
                      </label>

                      <label className="flex items-center justify-between text-zinc-200">
                        <span className="flex items-center gap-2">
                          <input
                            type="checkbox"
                            checked={colShowBounds}
                            onChange={(e) => setColShowBounds(e.target.checked)}
                            className="accent-lime-500"
                          />
                          <span className="h-2.5 w-2.5 rounded-sm bg-lime-400" />
                          Bounding Box / Sphere
                        </span>
                        <span className="font-mono text-[10px] text-zinc-400">
                          r={activeCol.bounds.sphere_radius.toFixed(1)}
                        </span>
                      </label>

                      <div className="pt-1">
                        <div className="mb-1 flex justify-between text-[11px] text-zinc-400">
                          <span>Opacidade COL</span>
                          <span>{Math.round(colOpacity * 100)}%</span>
                        </div>
                        <input
                          type="range"
                          min={0.1}
                          max={0.95}
                          step={0.05}
                          value={colOpacity}
                          onChange={(e) => setColOpacity(Number(e.target.value))}
                          className="w-full accent-emerald-500"
                        />
                      </div>
                    </div>

                    {/* Multi-model selector if the .col archive contains multiple collision models */}
                    {(scene?.col_models.length ?? 0) > 1 && (
                      <div className="space-y-1.5">
                        <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                          Modelos neste .col ({scene?.col_models.length})
                        </div>
                        <input
                          value={colFilter}
                          onChange={(e) => setColFilter(e.target.value)}
                          placeholder="Filtrar modelo COL..."
                          className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-100 outline-none focus:border-emerald-500"
                        />
                        <div className="max-h-56 space-y-1 overflow-y-auto">
                          {filteredCols.slice(0, 150).map(({ m, idx }) => (
                            <button
                              key={`${idx}-${m.model_name}`}
                              onClick={() => setSelectedColIdx(idx)}
                              className={`flex w-full items-center justify-between rounded border px-2 py-1 text-left font-mono text-[11px] ${
                                idx === selectedColIdx
                                  ? "border-emerald-500/60 bg-emerald-500/15 text-emerald-200"
                                  : "border-zinc-800 bg-zinc-950 text-zinc-300 hover:bg-zinc-800"
                              }`}
                            >
                              <span className="truncate">{m.model_name || `model_${idx}`}</span>
                              <span className="text-[10px] text-zinc-500">
                                {Math.floor(m.mesh_indices.length / 3)}f
                              </span>
                            </button>
                          ))}
                        </div>
                      </div>
                    )}
                  </>
                )}
              </>
            )}

            {/* TAB 3: RESOLVED TEXTURES & 2DFX LIGHTS */}
            {inspectorTab === "textures" && (
              <>
                <ViewportTxdPanel
                  scene={scene}
                  txd={txd}
                  hiddenTextures={hiddenTextures}
                  onToggleHidden={(name) =>
                    setHiddenTextures((prev) => {
                      const n = new Set(prev);
                      const key = name.toLowerCase();
                      if (n.has(key)) n.delete(key);
                      else n.add(key);
                      return n;
                    })
                  }
                  onShowAll={() => setHiddenTextures(new Set())}
                  onAttachTxd={() => void handleAttachTxd()}
                  onDetachTxd={async (label) => {
                    try {
                      onSceneChange(await viewportApi.detachTxd(label));
                      notify("ok", `TXD removido do modelo: ${label}`);
                    } catch (e) {
                      notify("err", String(e));
                    }
                  }}
                  onTxdState={onTxdState}
                  onSaveOriginal={onSaveTxdOriginal}
                  onSaveModLoader={onSaveTxdModLoader}
                  notify={notify}
                />

                {/* 2DFX Lights list */}
                {scene?.clump && scene.total_2dfx_lights > 0 && (
                  <div className="space-y-1 border-t border-zinc-800 pt-2">
                    <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                      Luzes 2DFX ({scene.total_2dfx_lights})
                    </div>
                    {scene.clump.geometries
                      .flatMap((g) => g.effects_2dfx)
                      .filter((e) => e.effect_type === 0)
                      .map((e, i) => {
                        const [r, g, b] = e.color ?? [255, 220, 120, 255];
                        return (
                          <div
                            key={i}
                            className="flex items-center justify-between rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-[11px]"
                          >
                            <span className="flex items-center gap-2 font-mono text-zinc-200">
                              <span
                                className="h-3 w-3 rounded-full border border-white/20"
                                style={{
                                  backgroundColor: `rgb(${r},${g},${b})`,
                                }}
                              />
                              {e.corona_tex ?? "Light"} #{i + 1}
                            </span>
                            <span className="text-[10px] text-zinc-500">
                              r={(e.pointlight_range ?? 0).toFixed(1)}m
                            </span>
                          </div>
                        );
                      })}
                  </div>
                )}
              </>
            )}
          </div>
        </aside>
      </div>
    </div>
  );
}
