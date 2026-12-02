import React, { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import * as THREE from "three";
import {
  Car,
  Search,
  Save,
  RotateCcw,
  Sparkles,
  Info,
  CircleDot,
  Wrench,
  RefreshCw,
  Hash,
  FileCode,
  Gauge,
  Activity,
  Check,
} from "lucide-react";
import {
  dataApi,
  VehiclesIdeFile,
  VehicleIdeEntry,
} from "../api/dataApi";
import { regionApi } from "../api/regionApi";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import type { GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import {
  isometricThumbRenderer,
  adaptiveThumbBgClass,
  getCarColsData,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

interface DataVehiclesIdeEditorProps {
  catalog: GameCatalog | null;
  img?: ImgState | null;
  onNotify?: (message: string, type: "success" | "error" | "info") => void;
}

interface VehicleMiniThumbProps {
  vehicleName: string;
  canRender3D: boolean;
}

const VEH_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

function VehicleMiniThumb({ vehicleName, canRender3D }: VehicleMiniThumbProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);

  const key = isometricThumbRenderer.makeKey(vehicleName, vehicleName, VEH_THUMB_OPTS, 0);
  const cachedInit = canRender3D
    ? isometricThumbRenderer.getCachedResult(key) ?? null
    : null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle"
  );

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          observer.disconnect();
        }
      },
      { rootMargin: "200px" }
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!canRender3D) {
      setThumb(null);
      setStatus("idle");
      return;
    }
    const hit = isometricThumbRenderer.getCachedResult(key);
    if (hit) {
      setThumb(hit);
      setStatus("ready");
      return;
    }
    if (!inView) return;

    let cancelled = false;
    setStatus("loading");
    isometricThumbRenderer
      .requestThumbnailWithContrast(vehicleName, vehicleName, VEH_THUMB_OPTS, 0)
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
  }, [canRender3D, inView, key, vehicleName]);

  const bgTone = thumb?.bgTone ?? "neutral";
  const bgClass = adaptiveThumbBgClass(bgTone);

  return (
    <div
      ref={wrapRef}
      className={`relative flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-md border border-zinc-700/60 ${bgClass}`}
    >
      {status === "ready" && thumb ? (
        <img
          src={thumb.dataUrl}
          alt={vehicleName}
          className="h-full w-full object-contain pointer-events-none"
        />
      ) : (
        <Car className="h-5 w-5 text-zinc-600" />
      )}
    </div>
  );
}

// Explanatory field wrapper with hover tooltip
function IdeFieldInfo({
  label,
  desc,
  impact,
  children,
}: {
  label: string;
  desc: string;
  impact?: string;
  children: React.ReactNode;
}) {
  const [showTooltip, setShowTooltip] = useState(false);

  return (
    <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-2.5 transition hover:border-zinc-700">
      <div className="flex items-center justify-between gap-1 mb-1.5">
        <span className="text-xs font-semibold text-zinc-200 truncate">{label}</span>
        <div className="relative">
          <button
            type="button"
            onMouseEnter={() => setShowTooltip(true)}
            onMouseLeave={() => setShowTooltip(false)}
            onClick={() => setShowTooltip((p) => !p)}
            className="flex h-4 w-4 items-center justify-center rounded-full text-zinc-400 hover:bg-zinc-800 hover:text-amber-300 transition"
          >
            <Info className="h-3.5 w-3.5" />
          </button>
          {showTooltip && (
            <div className="absolute right-0 top-6 z-50 w-72 rounded-lg border border-amber-500/30 bg-zinc-900 p-3 shadow-2xl text-xs space-y-1.5 text-zinc-300 pointer-events-none">
              <div className="font-bold text-amber-300 flex items-center gap-1">
                <Info className="h-3.5 w-3.5" />
                {label}
              </div>
              <p className="text-[11px] leading-relaxed text-zinc-300">{desc}</p>
              {impact && (
                <div className="border-t border-zinc-800 pt-1.5 text-[10px]">
                  <span className="font-semibold text-amber-400">Impacto no Jogo: </span>
                  <span className="text-zinc-400">{impact}</span>
                </div>
              )}
            </div>
          )}
        </div>
      </div>
      {children}
    </div>
  );
}

const VEHICLE_TYPES = [
  "car",
  "bike",
  "heli",
  "plane",
  "boat",
  "train",
  "trailer",
  "bmx",
  "quad",
  "mtruck",
];

const VEHICLE_CLASSES = [
  "normal",
  "poorfamily",
  "richfamily",
  "executive",
  "worker",
  "big",
  "taxi",
  "motorbike",
  "moped",
  "bicycle",
  "leisureboat",
  "workerboat",
  "ignore",
];

const ANIM_GROUPS = [
  "null",
  "truck",
  "van",
  "rustler",
  "bikev",
  "bikes",
  "bikeh",
  "biked",
  "bmx",
  "mtb",
  "choppa",
  "quad",
  "dozer",
  "coach",
  "bus",
  "tank",
  "BF_injection",
  "KART",
  "vortex",
  "shamal",
  "nevada",
];

export function DataVehiclesIdeEditor({ catalog, img: _img, onNotify }: DataVehiclesIdeEditorProps) {
  const [fileData, setFileData] = useState<VehiclesIdeFile | null>(null);
  const [initialData, setInitialData] = useState<VehiclesIdeFile | null>(null);
  const [loading, setLoading] = useState(true);
  const [savingDirect, setSavingDirect] = useState(false);
  const [savingModLoader, setSavingModLoader] = useState(false);

  // Search & Filter
  const [search, setSearch] = useState("");
  const [typeFilter, setTypeFilter] = useState<string>("all");
  // Selection is the row's position, not its ID: editing the ID (or two rows sharing one)
  // must not jump the panel to another vehicle and hide the change.
  const [selectedIdx, setSelectedIdx] = useState<number>(-1);

  // 3D Canvas
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [sceneLoading, setSceneLoading] = useState(false);

  // Load vehicles.ide
  const loadData = useCallback(async () => {
    setLoading(true);
    try {
      const res = await dataApi.loadVehiclesIde(true);
      setFileData(res);
      setInitialData(JSON.parse(JSON.stringify(res)));
      setSelectedIdx((prev) => {
        if (prev >= 0 && prev < res.vehicles.length) return prev;
        const infernus = res.vehicles.findIndex((v) => v.id === 411);
        return infernus >= 0 ? infernus : 0;
      });
    } catch (e) {
      onNotify?.(`Erro ao carregar vehicles.ide: ${e}`, "error");
    } finally {
      setLoading(false);
    }
  }, [onNotify]);

  useEffect(() => {
    loadData();
  }, [loadData]);

  // Selected vehicle entry
  const activeVeh = useMemo(() => {
    if (!fileData) return null;
    return fileData.vehicles[selectedIdx] ?? fileData.vehicles[0] ?? null;
  }, [fileData, selectedIdx]);

  // IDs used by more than one vehicle (the game keeps only one of them per ID).
  const duplicateIds = useMemo(() => {
    const byId = new Map<number, string[]>();
    for (const v of fileData?.vehicles ?? []) {
      const names = byId.get(v.id) ?? [];
      names.push(v.model_name);
      byId.set(v.id, names);
    }
    return new Map([...byId].filter(([, names]) => names.length > 1));
  }, [fileData]);

  /** Refuse to save while two vehicles share an ID; returns false after notifying. */
  const checkNoDuplicateIds = useCallback((): boolean => {
    if (duplicateIds.size === 0) return true;
    const list = [...duplicateIds]
      .map(([id, names]) => `${id} (${names.join(", ")})`)
      .join("; ");
    onNotify?.(`ID repetido no vehicles.ide: ${list}. Corrija antes de salvar.`, "error");
    return false;
  }, [duplicateIds, onNotify]);

  // Filtered vehicle list
  const filteredVehicles = useMemo(() => {
    if (!fileData) return [];
    const q = search.trim().toLowerCase();
    return fileData.vehicles.filter((v) => {
      if (typeFilter !== "all" && v.veh_type.toLowerCase() !== typeFilter.toLowerCase()) {
        return false;
      }
      if (!q) return true;
      return (
        v.id.toString().includes(q) ||
        v.model_name.toLowerCase().includes(q) ||
        v.game_name.toLowerCase().includes(q) ||
        v.handling_id.toLowerCase().includes(q)
      );
    });
  }, [fileData, search, typeFilter]);

  // Update a single field on the active vehicle
  const updateField = useCallback(
    <K extends keyof VehicleIdeEntry>(key: K, value: VehicleIdeEntry[K]) => {
      if (!activeVeh) return;
      setFileData((prev) => {
        if (!prev) return null;
        const newVehicles = prev.vehicles.map((v, i) => {
          if (i !== selectedIdx) return v;
          return { ...v, [key]: value };
        });
        return { ...prev, vehicles: newVehicles };
      });
    },
    [activeVeh, selectedIdx]
  );

  const activeVehModel = activeVeh?.model_name ?? null;
  const activeVehTxd = activeVeh?.txd_name ?? null;

  // 3D Scene setup
  useEffect(() => {
    if (!canvasRef.current || !activeVehModel) return;
    const canvas = canvasRef.current;
    const width = canvas.clientWidth || 320;
    const height = canvas.clientHeight || 200;

    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    renderer.setSize(width, height);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x121214);

    const camera = new THREE.PerspectiveCamera(40, width / height, 0.1, 100);

    const ambient = new THREE.AmbientLight(0xffffff, 0.95);
    scene.add(ambient);

    const dirLight1 = new THREE.DirectionalLight(0xffffff, 1.35);
    dirLight1.position.set(5, 10, 7);
    scene.add(dirLight1);

    const dirLight2 = new THREE.DirectionalLight(0x90b0e0, 0.65);
    dirLight2.position.set(-5, 4, -5);
    scene.add(dirLight2);

    const grid = new THREE.GridHelper(8, 16, 0x3f3f46, 0x27272a);
    grid.position.y = -0.01;
    scene.add(grid);

    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2; // GTA Z-up -> Three.js Y-up
    scene.add(gtaRoot);

    let isMouseDown = false;
    let prevMouseX = 0;
    let prevMouseY = 0;
    let lookAtY = 0.6;
    const spherical = { radius: 5.5, theta: -Math.PI * 0.75, phi: Math.PI / 3 };

    const updateCameraPos = () => {
      camera.position.x = spherical.radius * Math.sin(spherical.phi) * Math.sin(spherical.theta);
      camera.position.y = lookAtY + spherical.radius * Math.cos(spherical.phi);
      camera.position.z = spherical.radius * Math.sin(spherical.phi) * Math.cos(spherical.theta);
      camera.lookAt(0, lookAtY, 0);
    };
    updateCameraPos();

    const onMouseDown = (e: MouseEvent) => {
      isMouseDown = true;
      prevMouseX = e.clientX;
      prevMouseY = e.clientY;
    };
    const onMouseMove = (e: MouseEvent) => {
      if (!isMouseDown) return;
      const dx = e.clientX - prevMouseX;
      const dy = e.clientY - prevMouseY;
      prevMouseX = e.clientX;
      prevMouseY = e.clientY;

      spherical.theta -= dx * 0.01;
      spherical.phi = Math.max(0.1, Math.min(Math.PI / 2 - 0.05, spherical.phi - dy * 0.01));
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

    let activeModelNode: THREE.Group | null = null;
    let activeDisposables: Array<{ dispose: () => void }> = [];
    let cancelled = false;
    setSceneLoading(true);

    const vehName = activeVehModel.toLowerCase();
    const txdName = (activeVehTxd || activeVehModel).toLowerCase();

    Promise.all([regionApi.getModelPreview(vehName, txdName), getCarColsData()])
      .then(([bundle, carCols]) => {
        if (cancelled || !bundle?.clump) {
          setSceneLoading(false);
          return;
        }

        const carEntry = carCols?.cars.find(
          (c) => c.vehicle_name.toLowerCase() === vehName,
        );
        let vehicleColors:
          | {
              color1?: [number, number, number];
              color2?: [number, number, number];
              color3?: [number, number, number];
              color4?: [number, number, number];
            }
          | undefined;
        if (carEntry && carCols && carEntry.variations.length > 0) {
          const colorMap = new Map(carCols.colors.map((c) => [c.id, c]));
          const firstVar = carEntry.variations[0];
          const c1 = firstVar?.colors[0] !== undefined ? colorMap.get(firstVar.colors[0]) : undefined;
          const c2 = firstVar?.colors[1] !== undefined ? colorMap.get(firstVar.colors[1]) : undefined;
          const c3 = firstVar?.colors[2] !== undefined ? colorMap.get(firstVar.colors[2]) : undefined;
          const c4 = firstVar?.colors[3] !== undefined ? colorMap.get(firstVar.colors[3]) : undefined;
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
        activeModelNode = built.root;
        activeDisposables = built.disposables;

        // Center locally, mount in GTA Z-up -> Three.js Y-up root, then rest tires cleanly on y = 0
        built.root.position.set(0, 0, 0);
        built.root.updateMatrixWorld(true);
        const localBox = new THREE.Box3().setFromObject(built.root);
        if (!localBox.isEmpty()) {
          const localCenter = localBox.getCenter(new THREE.Vector3());
          built.root.position.sub(localCenter);
        }
        gtaRoot.add(built.root);

        gtaRoot.updateMatrixWorld(true);
        const worldBox = new THREE.Box3().setFromObject(gtaRoot);
        if (!worldBox.isEmpty()) {
          gtaRoot.position.y = -worldBox.min.y;
          const size = worldBox.getSize(new THREE.Vector3());
          lookAtY = size.y * 0.45;
          spherical.radius = Math.max(size.length() * 1.15, 3.8);
          updateCameraPos();
        }
        setSceneLoading(false);
      })
      .catch(() => {
        if (!cancelled) setSceneLoading(false);
      });

    let animId = 0;
    const animate = () => {
      animId = requestAnimationFrame(animate);
      renderer.render(scene, camera);
    };
    animate();

    return () => {
      cancelAnimationFrame(animId);
      cancelled = true;
      canvas.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
      canvas.removeEventListener("wheel", onWheel);
      if (activeModelNode) gtaRoot.remove(activeModelNode);
      for (const d of activeDisposables) {
        try {
          d.dispose();
        } catch {}
      }
      renderer.dispose();
    };
  }, [activeVehModel, activeVehTxd]);

  // Undo changes
  const handleUndo = useCallback(() => {
    if (!initialData) return;
    setFileData(JSON.parse(JSON.stringify(initialData)));
    onNotify?.("Alterações revertidas para o estado original carregado.", "info");
  }, [initialData, onNotify]);

  // Save to ModLoader
  const handleSaveModLoader = useCallback(async () => {
    if (!fileData || !checkNoDuplicateIds()) return;
    setSavingModLoader(true);
    try {
      const res = await dataApi.saveVehiclesIdeModLoader(fileData);
      onNotify?.(res.summary, "success");
      setInitialData(JSON.parse(JSON.stringify(fileData)));
    } catch (e) {
      onNotify?.(`Falha ao salvar no ModLoader: ${e}`, "error");
    } finally {
      setSavingModLoader(false);
    }
  }, [fileData, onNotify, checkNoDuplicateIds]);

  // Save Direct to data/vehicles.ide with .bak backup
  const handleSaveDirect = useCallback(async () => {
    if (!fileData || !checkNoDuplicateIds()) return;
    if (!(await confirmGameWrite("data/vehicles.ide"))) return;
    setSavingDirect(true);
    try {
      const res = await dataApi.saveVehiclesIdeDirect(fileData);
      onNotify?.(res, "success");
      setInitialData(JSON.parse(JSON.stringify(fileData)));
    } catch (e) {
      onNotify?.(`Falha ao salvar no jogo: ${e}`, "error");
    } finally {
      setSavingDirect(false);
    }
  }, [fileData, onNotify, checkNoDuplicateIds]);

  if (loading) {
    return (
      <div className="flex flex-1 items-center justify-center bg-zinc-950 p-6 text-zinc-400">
        <RefreshCw className="mr-2 h-5 w-5 animate-spin text-amber-500" />
        Carregando definições de veículos (vehicles.ide)...
      </div>
    );
  }

  if (!fileData || !activeVeh) {
    return (
      <div className="flex flex-1 items-center justify-center bg-zinc-950 p-6 text-zinc-400">
        Nenhum veículo encontrado no vehicles.ide.
      </div>
    );
  }

  const upgradeClass = activeVeh.wheel_upgrade_class ?? -1;

  return (
    <div className="flex flex-1 overflow-hidden bg-zinc-950 text-zinc-100">
      {/* Sidebar: Vehicle List */}
      <aside className="flex w-64 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/40">
        <div className="p-2.5 border-b border-zinc-800 space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-xs font-bold text-zinc-200 flex items-center gap-1.5">
              <Car className="h-4 w-4 text-amber-400" />
              vehicles.ide
            </span>
            <span className="text-[10px] text-zinc-500">
              {filteredVehicles.length} veículos
            </span>
          </div>

          <div className="relative">
            <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
            <input
              type="text"
              placeholder="Buscar por ID ou nome (ex: 411, infernus)..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-200 placeholder-zinc-500 outline-none focus:border-amber-500"
            />
          </div>

          {/* Type Filter Pills */}
          <div className="flex items-center gap-1 text-[10px] overflow-x-auto pb-0.5">
            {[
              { id: "all", label: "Todos" },
              { id: "car", label: "Carros" },
              { id: "bike", label: "Motos" },
              { id: "heli", label: "Hélis" },
              { id: "plane", label: "Aviões" },
              { id: "boat", label: "Barcos" },
            ].map((tab) => (
              <button
                key={tab.id}
                onClick={() => setTypeFilter(tab.id)}
                className={`rounded px-1.5 py-0.5 font-semibold transition shrink-0 ${
                  typeFilter === tab.id
                    ? "bg-amber-500 text-zinc-950"
                    : "bg-zinc-800 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </div>

        {/* Vehicles list */}
        <div className="min-h-0 flex-1 overflow-y-auto p-1.5 space-y-1">
          {filteredVehicles.map((v) => {
            const rowIdx = fileData.vehicles.indexOf(v);
            const isSelected = v === activeVeh;
            const upg = v.wheel_upgrade_class ?? -1;

            return (
              <button
                key={`${rowIdx}-${v.model_name}`}
                onClick={() => setSelectedIdx(rowIdx)}
                className={`flex w-full items-center gap-2 rounded-lg p-1.5 text-left transition ${
                  isSelected
                    ? "bg-amber-500/15 border border-amber-500/50 text-amber-200"
                    : "hover:bg-zinc-800/60 border border-transparent text-zinc-300"
                }`}
              >
                <VehicleMiniThumb vehicleName={v.model_name} canRender3D={Boolean(catalog)} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1">
                    <span className="truncate font-mono text-xs font-bold text-zinc-100">
                      {v.model_name}
                    </span>
                    <span className="font-mono text-[10px] text-zinc-400">#{v.id}</span>
                  </div>
                  <div className="flex items-center gap-1.5 text-[10px] text-zinc-400 mt-0.5">
                    <span className="capitalize">{v.veh_type}</span>
                    <span>•</span>
                    <span className="truncate">{v.veh_class}</span>
                    {upg === 1 && (
                      <span className="rounded bg-sky-500/20 px-1 text-[8px] font-bold text-sky-300 border border-sky-500/30">
                        WAA
                      </span>
                    )}
                    {upg === 2 && (
                      <span className="rounded bg-purple-500/20 px-1 text-[8px] font-bold text-purple-300 border border-purple-500/30">
                        Loco
                      </span>
                    )}
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      </aside>

      {/* Main Content Area */}
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        {/* Top Header Actions */}
        <header className="flex items-center justify-between border-b border-zinc-800 bg-zinc-900/70 px-4 py-2.5">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-amber-500/20 text-amber-400 border border-amber-500/40">
              <Car className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h1 className="font-mono text-base font-bold text-zinc-100 uppercase">
                  {activeVeh.model_name}
                </h1>
                <span className="font-mono text-xs text-amber-400 font-bold">
                  ID {activeVeh.id}
                </span>
                {fileData.loaded_from_modloader && (
                  <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[9px] font-bold text-emerald-300 border border-emerald-500/30">
                    ModLoader
                  </span>
                )}
                <span className="text-xs text-zinc-400">
                  GXT: <span className="font-mono font-bold text-zinc-200">{activeVeh.game_name}</span> · Tipo: {activeVeh.veh_type}
                </span>
              </div>
              <p className="text-[11px] text-zinc-400">
                Passe o mouse sobre os ícones de informação <Info className="inline h-3 w-3 text-amber-400" /> para ver a explicação de cada parâmetro do vehicles.ide.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={handleUndo}
              title="Desfazer alterações e recarregar arquivo original"
              className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800/80 px-2.5 py-1.5 text-xs font-semibold text-zinc-300 hover:bg-zinc-700 transition"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Desfazer
            </button>

            <button
              onClick={handleSaveModLoader}
              disabled={savingModLoader}
              className="flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/20 px-3 py-1.5 text-xs font-bold text-emerald-300 hover:bg-emerald-500/30 transition disabled:opacity-50"
            >
              <Sparkles className="h-3.5 w-3.5" />
              {savingModLoader ? "Salvando..." : "Salvar no ModLoader"}
            </button>

            <button
              onClick={handleSaveDirect}
              disabled={savingDirect}
              className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-bold text-zinc-950 hover:bg-amber-400 transition disabled:opacity-50"
            >
              <Save className="h-3.5 w-3.5" />
              {savingDirect ? "Salvando..." : "Salvar no jogo"}
            </button>
          </div>
        </header>

        {/* 3D WebGL Vehicle Preview + Quick Specs */}
        <div className="flex border-b border-zinc-800 bg-zinc-950/80 p-3 gap-3">
          <div className="relative h-44 w-72 shrink-0 rounded-lg border border-zinc-800 overflow-hidden bg-zinc-900 shadow-inner">
            <canvas ref={canvasRef} className="h-full w-full cursor-grab active:cursor-grabbing" />
            {sceneLoading && (
              <div className="absolute inset-0 flex items-center justify-center bg-zinc-950/70 text-xs text-amber-400">
                <RefreshCw className="mr-1.5 h-3.5 w-3.5 animate-spin" />
                Carregando 3D...
              </div>
            )}
            <div className="pointer-events-none absolute bottom-1.5 left-2 flex items-center gap-1 text-[10px] text-zinc-400 bg-zinc-900/80 px-1.5 py-0.5 rounded">
              <span>Arraste para girar · Roda para zoom</span>
            </div>
          </div>

          {/* Quick Specs Dashboard */}
          <div className="flex-1 grid grid-cols-2 md:grid-cols-4 gap-2">
            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Identificador & GXT</span>
                <Hash className="h-4 w-4 text-amber-400" />
              </div>
              <div className="text-lg font-bold font-mono text-zinc-100 truncate">
                {activeVeh.game_name} <span className="text-xs text-zinc-500">({activeVeh.id})</span>
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Perfil de Física</span>
                <Gauge className="h-4 w-4 text-sky-400" />
              </div>
              <div className="text-base font-bold font-mono text-sky-300 truncate">
                {activeVeh.handling_id}
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Classe & Raras</span>
                <Activity className="h-4 w-4 text-emerald-400" />
              </div>
              <div className="text-base font-bold font-mono text-zinc-100 capitalize">
                {activeVeh.veh_class} <span className="text-xs text-zinc-500 font-normal">({activeVeh.frequency}/10)</span>
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Oficina de Tuning</span>
                <Wrench className="h-4 w-4 text-purple-400" />
              </div>
              <div className="text-base font-bold font-mono text-zinc-100">
                {upgradeClass === 0
                  ? "TransFender"
                  : upgradeClass === 1
                  ? "Wheel Arch Angels"
                  : upgradeClass === 2
                  ? "Loco Low Co."
                  : "Sem Tuning"}
              </div>
            </div>
          </div>
        </div>

        {/* Form Body */}
        <div className="min-h-0 flex-1 overflow-y-auto p-4 space-y-4">
          {/* Seção 1: Identificação & Modelos 3D */}
          <div>
            <h2 className="text-xs font-bold text-amber-400 uppercase tracking-wider mb-2 flex items-center gap-1.5">
              <FileCode className="h-3.5 w-3.5" />
              Identificação & Arquivos 3D
            </h2>
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3">
              <IdeFieldInfo
                label="ID do Veículo"
                desc="Número identificador exclusivo no jogo (faixa oficial: 400 a 611)."
                impact="Define a referência interna usada por scripts, missões e spawn."
              >
                <input
                  type="number"
                  min={400}
                  max={650}
                  value={activeVeh.id}
                  onChange={(e) => updateField("id", parseInt(e.target.value, 10) || 400)}
                  // the mouse wheel over a focused number field silently changes the ID
                  onWheel={(e) => e.currentTarget.blur()}
                  className={`w-full rounded border bg-zinc-950 px-2.5 py-1 text-xs font-mono font-bold text-zinc-100 outline-none focus:border-amber-500 ${
                    duplicateIds.has(activeVeh.id) ? "border-rose-500" : "border-zinc-700"
                  }`}
                />
                {duplicateIds.has(activeVeh.id) && (
                  <p className="mt-1 text-[10px] font-semibold text-rose-400">
                    {`ID repetido: ${duplicateIds.get(activeVeh.id)?.join(", ") ?? ""}`}
                  </p>
                )}
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Nome do Modelo DFF"
                desc="Nome base do arquivo de malha 3D (.dff) dentro dos arquivos IMG (gta3.img)."
                impact="Se você renomear ou trocar um carro modificado, aponte para o DFF correspondente."
              >
                <input
                  type="text"
                  value={activeVeh.model_name}
                  onChange={(e) => updateField("model_name", e.target.value.toLowerCase())}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-mono text-zinc-100 outline-none focus:border-amber-500"
                />
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Dicionário de Texturas TXD"
                desc="Nome base do arquivo de texturas (.txd) dentro dos arquivos IMG."
                impact="Geralmente tem o mesmo nome do DFF, mas veículos variantes podem compartilhar o mesmo TXD."
              >
                <input
                  type="text"
                  value={activeVeh.txd_name}
                  onChange={(e) => updateField("txd_name", e.target.value.toLowerCase())}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-mono text-zinc-100 outline-none focus:border-amber-500"
                />
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Chave de Texto GXT (Game Name)"
                desc="Chave da tabela de textos GXT usada para exibir o nome do veículo no canto da tela quando o CJ entra nele."
                impact="Ex: INFERNU mostra 'Infernus', LANDSTK mostra 'Landstalker'."
              >
                <input
                  type="text"
                  value={activeVeh.game_name}
                  onChange={(e) => updateField("game_name", e.target.value.toUpperCase())}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-mono font-bold text-amber-300 outline-none focus:border-amber-500"
                />
              </IdeFieldInfo>
            </div>
          </div>

          {/* Seção 2: Tipo, Física & Animações */}
          <div>
            <h2 className="text-xs font-bold text-amber-400 uppercase tracking-wider mb-2 flex items-center gap-1.5">
              <Gauge className="h-3.5 w-3.5" />
              Tipo, Física & Comportamento
            </h2>
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3">
              <IdeFieldInfo
                label="Tipo de Veículo (VehType)"
                desc="Define a engine física básica (carro, moto, helicóptero, avião, barco, trem, quadriciclo ou bmx)."
                impact="Altera a resposta dos controles, se tomba como moto, se flutua como barco ou se levanta voo."
              >
                <select
                  value={activeVeh.veh_type}
                  onChange={(e) => updateField("veh_type", e.target.value)}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-100 outline-none"
                >
                  {VEHICLE_TYPES.map((t) => (
                    <option key={t} value={t}>
                      {t}
                    </option>
                  ))}
                </select>
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Perfil de Física (HandlingId)"
                desc="Identificador correspondente na tabela do handling.cfg que fornece massa, velocidade, suspensão e freios."
                impact="Você pode fazer qualquer carro usar a física de outro alterando este campo (ex: colocar física de INFERNUS num trator)."
              >
                <input
                  type="text"
                  value={activeVeh.handling_id}
                  onChange={(e) => updateField("handling_id", e.target.value.toUpperCase())}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-mono font-bold text-sky-300 outline-none focus:border-amber-500"
                />
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Classe de Tráfego / Social"
                desc="Define as zonas da cidade onde o carro transita e quem costuma dirigi-lo."
                impact="richfamily aparece em bairros nobres e cassinos; poorfamily em guetos; worker em áreas industriais."
              >
                <select
                  value={activeVeh.veh_class}
                  onChange={(e) => updateField("veh_class", e.target.value)}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-100 outline-none capitalize"
                >
                  {VEHICLE_CLASSES.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </select>
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Frequência de Spawn (Frq)"
                desc="Raridade do veículo nas ruas no tráfego ambiente (1 a 10)."
                impact="1 = raríssimo (aparece esporadicamente); 10 = muito comum (aparece o tempo todo)."
              >
                <div className="flex items-center gap-2">
                  <input
                    type="range"
                    min={1}
                    max={10}
                    step={1}
                    value={activeVeh.frequency}
                    onChange={(e) => updateField("frequency", parseInt(e.target.value, 10) || 10)}
                    className="h-1.5 flex-1 cursor-pointer appearance-none rounded-lg bg-zinc-800 accent-amber-500"
                  />
                  <span className="w-8 text-right font-mono text-xs font-bold text-amber-300">
                    {activeVeh.frequency}/10
                  </span>
                </div>
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Estilo de Animação (Anims)"
                desc="Define a forma como o CJ e passageiros entram, sentam e conduzem o veículo."
                impact="Ex: truck faz o motorista subir estribo; bikev estilo vespa; bikes moto esportiva inclinada."
              >
                <select
                  value={activeVeh.anims}
                  onChange={(e) => updateField("anims", e.target.value)}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs text-zinc-100 outline-none font-mono"
                >
                  {ANIM_GROUPS.map((a) => (
                    <option key={a} value={a}>
                      {a}
                    </option>
                  ))}
                </select>
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Flags Especiais (flags)"
                desc="Flags operacionais do veículo (0 padrão; 1 streamed out após 1 exemplar para caminhões de sorvete/lixo)."
              >
                <input
                  type="number"
                  min={0}
                  max={10}
                  value={activeVeh.flags}
                  onChange={(e) => updateField("flags", parseInt(e.target.value, 10) || 0)}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-mono text-zinc-100 outline-none focus:border-amber-500"
                />
              </IdeFieldInfo>

              <IdeFieldInfo
                label="Regras de Peças Extras (CompRules)"
                desc="Código hexadecimal que define combinações de peças variantes (ex: spoilers, teto solar, santantônio)."
                impact="0 significa sem regras extras ou tudo liberado."
              >
                <input
                  type="text"
                  value={activeVeh.comprules}
                  onChange={(e) => updateField("comprules", e.target.value.toLowerCase())}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-mono font-bold text-zinc-100 outline-none focus:border-amber-500"
                />
              </IdeFieldInfo>
            </div>
          </div>

          {/* Seção 3: Rodas & Oficina de Tuning Oficial */}
          {activeVeh.wheel_scale_front !== null && (
            <div>
              <h2 className="text-xs font-bold text-amber-400 uppercase tracking-wider mb-2 flex items-center gap-1.5">
                <CircleDot className="h-3.5 w-3.5" />
                Dimensões de Rodas & Oficina de Tuning
              </h2>
              <div className="space-y-3">
                <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                  <IdeFieldInfo
                    label="Escala da Roda Dianteira"
                    desc="Multiplicador do tamanho visual e raio de colisão da roda dianteira."
                    impact="Valores maiores aumentam a roda (estilo Monster/Bigfoot). Valores menores rebaixam o perfil."
                  >
                    <div className="flex items-center gap-2">
                      <input
                        type="range"
                        min={0.2}
                        max={2.5}
                        step={0.02}
                        value={activeVeh.wheel_scale_front ?? 0.7}
                        onChange={(e) => updateField("wheel_scale_front", parseFloat(e.target.value) || 0.7)}
                        className="h-1.5 flex-1 cursor-pointer appearance-none rounded-lg bg-zinc-800 accent-amber-500"
                      />
                      <input
                        type="number"
                        step={0.01}
                        value={activeVeh.wheel_scale_front ?? 0.7}
                        onChange={(e) => updateField("wheel_scale_front", parseFloat(e.target.value) || 0.7)}
                        className="w-16 rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-right font-mono text-xs text-zinc-100 outline-none"
                      />
                    </div>
                  </IdeFieldInfo>

                  <IdeFieldInfo
                    label="Escala da Roda Traseira"
                    desc="Multiplicador do tamanho da roda traseira."
                    impact="Permite criar configurações 'escalonadas' (Staggered / Dragster) onde as rodas traseiras são bem maiores que as dianteiras."
                  >
                    <div className="flex items-center gap-2">
                      <input
                        type="range"
                        min={0.2}
                        max={2.5}
                        step={0.02}
                        value={activeVeh.wheel_scale_rear ?? 0.7}
                        onChange={(e) => updateField("wheel_scale_rear", parseFloat(e.target.value) || 0.7)}
                        className="h-1.5 flex-1 cursor-pointer appearance-none rounded-lg bg-zinc-800 accent-amber-500"
                      />
                      <input
                        type="number"
                        step={0.01}
                        value={activeVeh.wheel_scale_rear ?? 0.7}
                        onChange={(e) => updateField("wheel_scale_rear", parseFloat(e.target.value) || 0.7)}
                        className="w-16 rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-right font-mono text-xs text-zinc-100 outline-none"
                      />
                    </div>
                  </IdeFieldInfo>

                  <IdeFieldInfo
                    label="ID do Modelo de Roda (WheelModelId)"
                    desc="Geralmente -1 para usar as rodas originais da malha DFF do carro. Em motos e bicicletas, usa IDs especiais como 16 ou 23."
                  >
                    <input
                      type="number"
                      value={activeVeh.wheel_model_id ?? -1}
                      onChange={(e) => updateField("wheel_model_id", parseInt(e.target.value, 10))}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-xs font-mono text-zinc-100 outline-none focus:border-amber-500"
                    />
                  </IdeFieldInfo>
                </div>

                {/* Oficina de Tuning Selector Cards */}
                <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
                  <div className="text-xs font-semibold text-zinc-200 mb-2 flex items-center gap-1.5">
                    <Wrench className="h-4 w-4 text-amber-400" />
                    Oficina de Customização & Tuning Autorizada (UpgradeClass)
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-4 gap-2.5">
                    {[
                      {
                        id: 0,
                        name: "TransFender",
                        badge: "Padrão",
                        desc: "Oficina geral para carros de passeio, esportivos leves e sedãs.",
                        color: "border-amber-500 bg-amber-500/15 text-amber-200",
                      },
                      {
                        id: 1,
                        name: "Wheel Arch Angels",
                        badge: "Street Racers / JDM",
                        desc: "Oficina especializada em carros de racha (Sultan, Elegy, Jester, Flash, Uranus, Stratum).",
                        color: "border-sky-500 bg-sky-500/15 text-sky-200",
                      },
                      {
                        id: 2,
                        name: "Loco Low Co.",
                        badge: "Lowriders",
                        desc: "Oficina de Lowriders em Willowfield com suspensão hidráulica pesada (Blade, Remington, Slamvan, Savanna).",
                        color: "border-purple-500 bg-purple-500/15 text-purple-200",
                      },
                      {
                        id: -1,
                        name: "Sem Oficina (Nenhum)",
                        badge: "Bloqueado",
                        desc: "Veículos de serviço, caminhões, ambulâncias, policiais e veículos especiais.",
                        color: "border-zinc-700 bg-zinc-800/40 text-zinc-400",
                      },
                    ].map((w) => {
                      const isSelected = upgradeClass === w.id;
                      return (
                        <button
                          key={w.id}
                          type="button"
                          onClick={() => updateField("wheel_upgrade_class", w.id)}
                          className={`rounded-lg border p-2.5 text-left transition ${
                            isSelected
                              ? w.color
                              : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                          }`}
                        >
                          <div className="flex items-center justify-between">
                            <span className="font-bold text-xs">{w.name}</span>
                            {isSelected && <Check className="h-3.5 w-3.5 stroke-[3]" />}
                          </div>
                          <span className="text-[10px] font-semibold text-zinc-400 block mt-0.5">
                            {w.badge}
                          </span>
                          <p className="text-[10px] text-zinc-500 leading-snug mt-1.5">{w.desc}</p>
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
