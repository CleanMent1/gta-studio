import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import * as THREE from "three";
import {
  ArrowLeftRight,
  Car,
  Eye,
  EyeOff,
  Flame,
  FolderSearch,
  Gauge,
  HardDrive,
  Mountain,
  Package,
  Palette,
  RefreshCw,
  RotateCcw,
  RotateCw,
  Save,
  Search,
  Shield,
  Sliders,
  Paintbrush,
  Sparkles,
  Wrench,
  Zap,
} from "lucide-react";
import {
  dataApi,
  type CarColsFile,
  type CarColor,
  type CarmodsFile,
  type HandlingFile,
  type VehicleHandlingEntry,
  type VehicleIdeEntry,
  type VehiclesIdeFile,
} from "../api/dataApi";
import { regionApi } from "../api/regionApi";
import type { ModLoaderSaveResult } from "../api/modloaderApi";
import type { GameCatalog } from "../types/catalog";
import { buildDffSceneGraph, buildThreeTexture } from "../utils/threeBuilders";
import { GarageSendToSaveModal } from "./GarageSendToSaveModal";

interface GarageStudioViewProps {
  isActive: boolean;
  catalog: GameCatalog | null;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  notify: (kind: "ok" | "err", msg: string) => void;
  /** Open a TXD by name in the TXD editor (used to edit paintjob textures). */
  onOpenTxdGlobal?: (txdName: string) => void;
  /** Open a TXD file from disk in the TXD editor (ModLoader copies). */
  onOpenTxdFile?: (absPath: string) => void;
}

type GarageTheme = "showroom" | "garage" | "neon";
type RightTab = "performance" | "paint" | "parts";

interface PartCategory {
  id: string;
  label: string;
  dummyCandidates: string[];
  parts: string[];
}

interface DffPartItem {
  atomicIndex: number;
  name: string;
  isDam: boolean;
  isLod: boolean;
}

function classifyCarmodPart(partName: string): {
  catId: string;
  label: string;
  dummyCandidates: string[];
} {
  const p = partName.toLowerCase();
  if (p.startsWith("spl_") || p.includes("wing")) {
    return { catId: "spoiler", label: "Aerofólio", dummyCandidates: ["ug_spoiler", "ug_wing", "wing"] };
  }
  if (p.startsWith("fbmp_")) {
    return { catId: "fbmp", label: "Para-choque Dianteiro", dummyCandidates: ["bump_front_dummy", "bump_front_ok"] };
  }
  if (p.startsWith("rbmp_")) {
    return { catId: "rbmp", label: "Para-choque Traseiro", dummyCandidates: ["bump_rear_dummy", "bump_rear_ok"] };
  }
  if (p.startsWith("exh_")) {
    return { catId: "exhaust", label: "Escapamento", dummyCandidates: ["exhaust_ok", "ug_exhaust", "exhaust"] };
  }
  if (p.startsWith("bntl_")) {
    return { catId: "hood_l", label: "Capô (Esq.)", dummyCandidates: ["ug_bonnet_left", "ug_bonnet", "bonnet_dummy"] };
  }
  if (p.startsWith("bntr_")) {
    return { catId: "hood_r", label: "Capô (Dir.)", dummyCandidates: ["ug_bonnet_right", "ug_bonnet", "bonnet_dummy"] };
  }
  if (p.startsWith("bnt_")) {
    return { catId: "hood", label: "Capô / Entrada de Ar", dummyCandidates: ["ug_bonnet", "ug_bonnet_left", "bonnet_dummy"] };
  }
  if (p.startsWith("wg_l_")) {
    return { catId: "skirt_l", label: "Saia Lateral (Esq.)", dummyCandidates: ["ug_wing_left", "chassis_dummy"] };
  }
  if (p.startsWith("wg_r_")) {
    return { catId: "skirt_r", label: "Saia Lateral (Dir.)", dummyCandidates: ["ug_wing_right", "chassis_dummy"] };
  }
  if (p.includes("skirt")) {
    return { catId: "skirt", label: "Saias Laterais", dummyCandidates: ["ug_wing_left", "chassis_dummy"] };
  }
  if (p.startsWith("rf_")) {
    return { catId: "roof", label: "Teto / Scoop", dummyCandidates: ["ug_roof", "chassis_dummy"] };
  }
  if (p.startsWith("nto_")) {
    return { catId: "nitro", label: "Nitro (NOS)", dummyCandidates: ["ug_nitro", "boot_dummy"] };
  }
  if (p.startsWith("fbb_")) {
    return { catId: "fbullbar", label: "Santo-antônio Dianteiro", dummyCandidates: ["ug_frontbullbar"] };
  }
  if (p.startsWith("bbb_")) {
    return { catId: "rbullbar", label: "Santo-antônio Traseiro", dummyCandidates: ["ug_backbullbar"] };
  }
  if (p.startsWith("lgt_") || p.startsWith("misc_")) {
    return { catId: "misc", label: "Faróis / Extras", dummyCandidates: ["ug_lights", "headlights"] };
  }
  return { catId: "other", label: "Outras Peças", dummyCandidates: ["chassis_dummy"] };
}

/**
 * Where the game mounts an upgrade and which stock component it replaces.
 * The game drops the upgrade DFF's own frame offsets and places its geometry
 * at the car's dummy frame; bumpers and exhausts hide the stock part.
 */
function upgradeMount(partName: string): { attach: string[]; replaces: string | null } {
  const p = partName.toLowerCase();
  if (p.startsWith("fbmp_")) return { attach: ["bump_front_dummy"], replaces: "bump_front_dummy" };
  if (p.startsWith("rbmp_")) return { attach: ["bump_rear_dummy"], replaces: "bump_rear_dummy" };
  if (p.startsWith("exh_")) return { attach: ["exhaust_ok"], replaces: "exhaust_ok" };
  if (p.startsWith("spl_")) return { attach: ["ug_spoiler"], replaces: null };
  if (p.startsWith("bntl_")) return { attach: ["ug_bonnet_left", "ug_bonnet"], replaces: null };
  if (p.startsWith("bntr_")) return { attach: ["ug_bonnet_right", "ug_bonnet"], replaces: null };
  if (p.startsWith("bnt_")) return { attach: ["ug_bonnet"], replaces: null };
  if (p.startsWith("wg_l_")) return { attach: ["ug_wing_left"], replaces: null };
  if (p.startsWith("wg_r_")) return { attach: ["ug_wing_right"], replaces: null };
  if (p.startsWith("rf_")) return { attach: ["ug_roof"], replaces: null };
  if (p.startsWith("nto_")) return { attach: ["ug_nitro"], replaces: null };
  if (p.startsWith("lgt_")) return { attach: ["ug_lights"], replaces: null };
  if (p.startsWith("fbb_")) return { attach: ["ug_frontbullbar"], replaces: null };
  if (p.startsWith("bbb_")) return { attach: ["ug_backbullbar"], replaces: null };
  return { attach: [], replaces: null };
}

function clampPct(val: number, max: number): number {
  return Math.max(0, Math.min(100, Math.round((val / max) * 100)));
}

export function GarageStudioView({
  isActive,
  catalog,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  onModLoaderSaved,
  notify,
  onOpenTxdGlobal,
  onOpenTxdFile,
}: GarageStudioViewProps) {
  // Loaded GTA data files
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [vehiclesIde, setVehiclesIde] = useState<VehiclesIdeFile | null>(null);
  const [handlingFile, setHandlingFile] = useState<HandlingFile | null>(null);
  const [initialHandling, setInitialHandling] = useState<HandlingFile | null>(null);
  const [carColsFile, setCarColsFile] = useState<CarColsFile | null>(null);
  const [initialCarCols, setInitialCarCols] = useState<CarColsFile | null>(null);
  const [carmodsFile, setCarmodsFile] = useState<CarmodsFile | null>(null);

  // Selection & UI state
  const [searchVeh, setSearchVeh] = useState("");
  const [vehFilter, setVehFilter] = useState<"all" | "tunable" | "cars" | "bikes">("all");
  const [selectedModel, setSelectedModel] = useState<string>("elegy");
  const [compareModel, setCompareModel] = useState<string>("");
  const [rightTab, setRightTab] = useState<RightTab>("performance");
  const [selectedVarIdx, setSelectedVarIdx] = useState<number>(0);
  const [activeColorSlot, setActiveColorSlot] = useState<number>(0);
  const [equippedParts, setEquippedParts] = useState<Record<string, string | null>>({});
  const [garageTheme, setGarageTheme] = useState<GarageTheme>("showroom");
  const [autoRotate, setAutoRotate] = useState<boolean>(true);
  const [loading3D, setLoading3D] = useState<boolean>(false);
  /** Where the garage reads cars, parts, paintjobs and data files from. */
  const [assetSource, setAssetSource] = useState<"original" | "modloader">(() => {
    try {
      return localStorage.getItem("garage_asset_source") === "original" ? "original" : "modloader";
    } catch {
      return "modloader";
    }
  });
  const useModloader = assetSource === "modloader";
  const [paintjobs, setPaintjobs] = useState<Awaited<ReturnType<typeof regionApi.getPaintjobs>>>([]);
  /** 0 = original body texture, N = paintjob `<txd>N.txd`. */
  const [activePaintjob, setActivePaintjob] = useState<number>(0);
  const paintjobTexRef = useRef(new Map<number, THREE.DataTexture>());
  const applyPaintjobRef = useRef<() => void>(() => {});
  const [loadingPart, setLoadingPart] = useState<string | null>(null);
  const [dffParts, setDffParts] = useState<DffPartItem[]>([]);
  const [hiddenAtomics, setHiddenAtomics] = useState<Set<number>>(new Set());
  const [sendToSaveOpen, setSendToSaveOpen] = useState(false);

  // Three.js Showroom Refs
  const canvasHostRef = useRef<HTMLDivElement | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const carRootRef = useRef<THREE.Group | null>(null);
  const atomicMeshesRef = useRef<Map<number, THREE.Object3D[]>>(new Map());
  const partsGroupRef = useRef<THREE.Group | null>(null);
  const turntableRef = useRef<THREE.Group | null>(null);
  const platformRingRef = useRef<THREE.Mesh | null>(null);
  const disposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const partDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  /** Stock meshes hidden because an equipped upgrade replaces them. */
  const hiddenStockRef = useRef<THREE.Object3D[]>([]);
  const animIdRef = useRef<number | null>(null);
  const autoRotateRef = useRef<boolean>(true);
  const isDraggingRef = useRef<boolean>(false);
  const lastMouseRef = useRef<{ x: number; y: number }>({ x: 0, y: 0 });
  const orbitRef = useRef<{ theta: number; phi: number; radius: number }>({
    theta: -Math.PI * 0.72,
    phi: Math.PI * 0.36,
    radius: 5.4,
  });
  const [sceneReady, setSceneReady] = useState(false);

  useEffect(() => {
    autoRotateRef.current = autoRotate;
  }, [autoRotate]);

  // Load all vehicle files in parallel when tab becomes active or GTA folder changes
  const loadGarageData = useCallback(async () => {
    if (!catalog?.root_dir) return;
    setLoading(true);
    try {
      const [vIde, hFile, cFile, sDto] = await Promise.all([
        dataApi.loadVehiclesIde(useModloader),
        dataApi.loadHandling(useModloader),
        dataApi.loadCarCols(useModloader),
        dataApi.loadShoppingDat(useModloader).catch(() => null),
      ]);
      setVehiclesIde(vIde);
      setHandlingFile(hFile);
      setInitialHandling(JSON.parse(JSON.stringify(hFile)));
      setCarColsFile(cFile);
      setInitialCarCols(JSON.parse(JSON.stringify(cFile)));
      setCarmodsFile(sDto?.carmods ?? null);

      if (
        vIde.vehicles.length > 0 &&
        !vIde.vehicles.some((e) => e.model_name.toLowerCase() === selectedModel.toLowerCase())
      ) {
        const preferred =
          vIde.vehicles.find((e) => e.model_name.toLowerCase() === "elegy") ??
          vIde.vehicles.find((e) => e.model_name.toLowerCase() === "infernus") ??
          vIde.vehicles[0];
        if (preferred) setSelectedModel(preferred.model_name);
      }
    } catch (e) {
      notify("err", `Falha ao carregar dados da Garagem 3D: ${e}`);
    } finally {
      setLoading(false);
    }
  }, [catalog?.root_dir, notify, selectedModel, useModloader]);

  useEffect(() => {
    if (isActive && catalog?.root_dir && !vehiclesIde) {
      void loadGarageData();
    }
  }, [isActive, catalog?.root_dir, vehiclesIde, loadGarageData]);

  // Switching Original/ModLoader re-reads vehicles.ide, handling.cfg, carcols.dat and carmods.
  const loadedSourceRef = useRef(assetSource);
  useEffect(() => {
    if (loadedSourceRef.current === assetSource) return;
    loadedSourceRef.current = assetSource;
    if (catalog?.root_dir) void loadGarageData();
  }, [assetSource, catalog?.root_dir, loadGarageData]);

  // Fast lookup maps
  const handlingMap = useMemo(() => {
    const m = new Map<string, VehicleHandlingEntry>();
    if (!handlingFile) return m;
    for (const v of handlingFile.vehicles) {
      m.set(v.vehicle_identifier.toUpperCase(), v);
    }
    return m;
  }, [handlingFile]);

  const carmodsMap = useMemo(() => {
    const m = new Map<string, string[]>();
    if (!carmodsFile) return m;
    for (const cm of carmodsFile.mods) {
      m.set(cm.vehicle_name.toLowerCase(), cm.parts);
    }
    return m;
  }, [carmodsFile]);

  const colorMap = useMemo(() => {
    const m = new Map<number, CarColor>();
    if (!carColsFile) return m;
    for (const c of carColsFile.colors) {
      m.set(c.id, c);
    }
    return m;
  }, [carColsFile]);

  // Filtered vehicles list
  const filteredVehicles = useMemo<VehicleIdeEntry[]>(() => {
    if (!vehiclesIde) return [];
    const q = searchVeh.trim().toLowerCase();
    return vehiclesIde.vehicles.filter((v) => {
      const low = v.model_name.toLowerCase();
      if (vehFilter === "tunable" && !(carmodsMap.get(low)?.length)) return false;
      if (vehFilter === "cars" && v.veh_type.toLowerCase() !== "car") return false;
      if (vehFilter === "bikes" && v.veh_type.toLowerCase() !== "bike" && v.veh_type.toLowerCase() !== "bmx")
        return false;
      if (!q) return true;
      return (
        low.includes(q) ||
        v.game_name.toLowerCase().includes(q) ||
        v.handling_id.toLowerCase().includes(q) ||
        v.veh_class.toLowerCase().includes(q)
      );
    });
  }, [vehiclesIde, searchVeh, vehFilter, carmodsMap]);

  // Active vehicle records across all 4 files
  const activeIde = useMemo(() => {
    if (!vehiclesIde) return null;
    return (
      vehiclesIde.vehicles.find(
        (e) => e.model_name.toLowerCase() === selectedModel.toLowerCase()
      ) ?? vehiclesIde.vehicles[0] ?? null
    );
  }, [vehiclesIde, selectedModel]);

  const activeHandling = useMemo(() => {
    if (!activeIde) return null;
    return (
      handlingMap.get(activeIde.handling_id.toUpperCase()) ??
      handlingMap.get(activeIde.model_name.toUpperCase()) ??
      null
    );
  }, [activeIde, handlingMap]);

  const compareHandling = useMemo(() => {
    if (!compareModel || !vehiclesIde) return null;
    const ide = vehiclesIde.vehicles.find(
      (e) => e.model_name.toLowerCase() === compareModel.toLowerCase()
    );
    if (!ide) return null;
    return (
      handlingMap.get(ide.handling_id.toUpperCase()) ??
      handlingMap.get(ide.model_name.toUpperCase()) ??
      null
    );
  }, [compareModel, vehiclesIde, handlingMap]);

  const activeCarCol = useMemo(() => {
    if (!carColsFile || !activeIde) return null;
    return (
      carColsFile.cars.find(
        (c) => c.vehicle_name.toLowerCase() === activeIde.model_name.toLowerCase()
      ) ?? null
    );
  }, [carColsFile, activeIde]);

  const activeVariation = useMemo(() => {
    if (!activeCarCol || activeCarCol.variations.length === 0) return null;
    return activeCarCol.variations[selectedVarIdx] ?? activeCarCol.variations[0] ?? null;
  }, [activeCarCol, selectedVarIdx]);

  const activeVariationRgb = useMemo(() => {
    if (!activeVariation) return undefined;
    const toRgb = (idx: number): [number, number, number] | undefined => {
      const cId = activeVariation.colors[idx];
      if (cId === undefined) return undefined;
      const c = colorMap.get(cId);
      return c ? [c.r, c.g, c.b] : undefined;
    };
    return {
      color1: toRgb(0),
      color2: toRgb(1),
      color3: toRgb(2),
      color4: toRgb(3),
    };
  }, [activeVariation, colorMap]);

  // Categorized carmods parts for active vehicle
  const activePartCategories = useMemo<PartCategory[]>(() => {
    if (!activeIde) return [];
    const rawParts = carmodsMap.get(activeIde.model_name.toLowerCase()) ?? [];
    const grouped = new Map<string, PartCategory>();
    for (const part of rawParts) {
      const info = classifyCarmodPart(part);
      const existing = grouped.get(info.catId);
      if (existing) {
        existing.parts.push(part);
      } else {
        grouped.set(info.catId, {
          id: info.catId,
          label: info.label,
          dummyCandidates: info.dummyCandidates,
          parts: [part],
        });
      }
    }
    return Array.from(grouped.values());
  }, [activeIde, carmodsMap]);

  const handlingDirty = useMemo(() => {
    if (!handlingFile || !initialHandling) return false;
    return JSON.stringify(handlingFile) !== JSON.stringify(initialHandling);
  }, [handlingFile, initialHandling]);

  const carColsDirty = useMemo(() => {
    if (!carColsFile || !initialCarCols) return false;
    return JSON.stringify(carColsFile) !== JSON.stringify(initialCarCols);
  }, [carColsFile, initialCarCols]);

  const isDirty = handlingDirty || carColsDirty;

  // Reset variation & parts when switching vehicle
  useEffect(() => {
    setSelectedVarIdx(0);
    setActiveColorSlot(0);
    setEquippedParts({});
  }, [activeIde?.model_name]);

  // -------------------------------------------------------------------------
  // 3D Showroom Setup (Three.js + Turntable Platform + Studio Lights)
  // -------------------------------------------------------------------------
  useEffect(() => {
    if (!isActive || !catalog?.root_dir) return;
    const container = canvasHostRef.current;
    if (!container) return;

    const width = container.clientWidth || 640;
    const height = container.clientHeight || 420;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: "high-performance",
    });
    renderer.setSize(width, height);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    container.innerHTML = "";
    container.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const scene = new THREE.Scene();
    sceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(36, width / height, 0.1, 120);
    cameraRef.current = camera;

    // 3-Point Garage Showroom Lighting
    scene.add(new THREE.AmbientLight(0xffffff, 0.85));
    const keyLight = new THREE.DirectionalLight(0xfff6e5, 1.5);
    keyLight.position.set(6, 9, 6);
    scene.add(keyLight);

    const fillLight = new THREE.DirectionalLight(0x88b4ff, 0.8);
    fillLight.position.set(-7, 5, -5);
    scene.add(fillLight);

    const rimLight = new THREE.DirectionalLight(0xf59e0b, 0.45);
    rimLight.position.set(0, 4, -8);
    scene.add(rimLight);

    // Turntable group (rotates slowly when autoRotate is ON)
    const turntable = new THREE.Group();
    scene.add(turntable);
    turntableRef.current = turntable;

    // Showroom circular platform disc + neon accent ring
    const platGeo = new THREE.CylinderGeometry(3.15, 3.35, 0.18, 64);
    const platMat = new THREE.MeshStandardMaterial({
      color: 0x18181b,
      roughness: 0.35,
      metalness: 0.75,
    });
    const platform = new THREE.Mesh(platGeo, platMat);
    platform.position.y = -0.09;
    turntable.add(platform);

    const ringGeo = new THREE.RingGeometry(3.05, 3.16, 64);
    const ringMat = new THREE.MeshBasicMaterial({
      color: 0xf59e0b,
      side: THREE.DoubleSide,
    });
    const ring = new THREE.Mesh(ringGeo, ringMat);
    ring.rotation.x = -Math.PI / 2;
    ring.position.y = 0.005;
    turntable.add(ring);
    platformRingRef.current = ring;

    const grid = new THREE.PolarGridHelper(3.0, 12, 6, 64, 0x3f3f46, 0x27272a);
    grid.position.y = 0.003;
    turntable.add(grid);

    // GTA Z-up -> Three.js Y-up root
    const carRoot = new THREE.Group();
    carRoot.rotation.x = -Math.PI / 2;
    turntable.add(carRoot);
    carRootRef.current = carRoot;

    const partsGroup = new THREE.Group();
    carRoot.add(partsGroup);
    partsGroupRef.current = partsGroup;

    const animate = () => {
      if (autoRotateRef.current && !isDraggingRef.current && turntableRef.current) {
        turntableRef.current.rotation.y += 0.0035;
      }
      if (rendererRef.current && sceneRef.current && cameraRef.current) {
        const { theta, phi, radius } = orbitRef.current;
        cameraRef.current.position.set(
          radius * Math.sin(phi) * Math.sin(theta),
          Math.max(0.35, radius * Math.cos(phi)),
          radius * Math.sin(phi) * Math.cos(theta)
        );
        cameraRef.current.lookAt(0, 0.65, 0);
        rendererRef.current.render(sceneRef.current, cameraRef.current);
      }
      animIdRef.current = requestAnimationFrame(animate);
    };
    animate();

    const ro = new ResizeObserver(() => {
      if (!canvasHostRef.current || !rendererRef.current || !cameraRef.current) return;
      const w = canvasHostRef.current.clientWidth;
      const h = canvasHostRef.current.clientHeight;
      if (w > 0 && h > 0) {
        cameraRef.current.aspect = w / h;
        cameraRef.current.updateProjectionMatrix();
        rendererRef.current.setSize(w, h);
      }
    });
    ro.observe(container);
    setSceneReady(true);

    return () => {
      setSceneReady(false);
      ro.disconnect();
      if (animIdRef.current !== null) cancelAnimationFrame(animIdRef.current);
      for (const d of disposablesRef.current) d.dispose();
      for (const d of partDisposablesRef.current) d.dispose();
      disposablesRef.current = [];
      partDisposablesRef.current = [];
      platGeo.dispose();
      platMat.dispose();
      ringGeo.dispose();
      ringMat.dispose();
      renderer.dispose();
      container.innerHTML = "";
    };
  }, [isActive, catalog?.root_dir]);

  // Update neon ring accent color when garageTheme changes
  useEffect(() => {
    const ring = platformRingRef.current;
    if (!ring) return;
    const mat = ring.material as THREE.MeshBasicMaterial;
    if (garageTheme === "neon") mat.color.setHex(0x38bdf8);
    else if (garageTheme === "garage") mat.color.setHex(0x22c55e);
    else mat.color.setHex(0xf59e0b);
  }, [garageTheme]);

  // Load 3D vehicle DFF when active vehicle changes
  useEffect(() => {
    if (!sceneReady || !activeIde || !carRootRef.current) return;
    let cancelled = false;
    setLoading3D(true);

    const loadCar = async () => {
      try {
        const preview = await regionApi.getModelPreviewHd({
          modelName: activeIde.model_name,
          txdName: activeIde.txd_name || activeIde.model_name,
          assetSource,
        });
        if (cancelled || !carRootRef.current) return;

        // Clear previous car meshes (keep partsGroup)
        const carRoot = carRootRef.current;
        for (const child of [...carRoot.children]) {
          if (child !== partsGroupRef.current) {
            carRoot.remove(child);
          }
        }
        for (const d of disposablesRef.current) d.dispose();
        disposablesRef.current = [];

        const built = buildDffSceneGraph(preview.clump, preview.textures, {
          lightingMode: "studio",
          nightBlend: 0,
          wireframe: false,
          backfaceCulling: false,
          show2dfx: false,
          hiddenAtomics: new Set<number>(),
          vehicleColors: activeVariationRgb,
        });
        disposablesRef.current = built.disposables;
        atomicMeshesRef.current = built.atomicMeshes;

        // Extract individual DFF atomic parts for instant visibility toggling
        const partsList: DffPartItem[] = [];
        const defaultHidden = new Set<number>();
        const atomicsSource =
          preview.clump.atomics.length > 0
            ? preview.clump.atomics
            : preview.clump.geometries.map((_, idx) => ({
                index: idx,
                frame_index: idx,
                geometry_index: idx,
              }));
        for (const a of atomicsSource) {
          const frame = preview.clump.frames[a.frame_index];
          const rawName = (frame?.name || `atomic_${a.index}`).trim();
          const low = rawName.toLowerCase();
          const isDam = low.endsWith("_dam") || low.includes("_dam_");
          const isLod = low.endsWith("_vlo") || low.includes("_vlo") || low.startsWith("lod");
          partsList.push({
            atomicIndex: a.index,
            name: rawName,
            isDam,
            isLod,
          });
          if (isDam || isLod) {
            defaultHidden.add(a.index);
          }
        }
        setDffParts(partsList);
        setHiddenAtomics(defaultHidden);
        // Apply initial visibility immediately before measuring bounds
        for (const [aIdx, objs] of built.atomicMeshes.entries()) {
          const vis = !defaultHidden.has(aIdx);
          for (const o of objs) o.visible = vis;
        }

        // Align vehicle wheels onto the turntable floor (Y = 0)
        carRoot.add(built.root);
        carRoot.updateMatrixWorld(true);
        const box = new THREE.Box3().setFromObject(built.root);
        if (!box.isEmpty()) {
          const center = box.getCenter(new THREE.Vector3());
          // Adjust in carRoot local space (remember carRoot is rotated -90 deg X)
          built.root.position.set(-center.x, center.z, -box.min.y);
          // Re-measure and fit camera nicely
          carRoot.updateMatrixWorld(true);
          const box2 = new THREE.Box3().setFromObject(built.root);
          const size = box2.getSize(new THREE.Vector3());
          const maxDim = Math.max(size.x, size.y, size.z, 2.2);
          orbitRef.current.radius = Math.max(4.4, maxDim * 1.45);
        }
      } catch {
        // Vehicle DFF might not exist in IMG
      } finally {
        if (!cancelled) setLoading3D(false);
      }
    };

    void loadCar();
    return () => {
      cancelled = true;
    };
  }, [sceneReady, activeIde?.model_name, activeIde?.txd_name, assetSource]);

  // Live paint update on 3D car & equipped parts when colors change (zero reload!)
  useEffect(() => {
    for (const [aIdx, objs] of atomicMeshesRef.current.entries()) {
      const vis = !hiddenAtomics.has(aIdx);
      for (const o of objs) o.visible = vis;
    }
  }, [hiddenAtomics]);

  const togglePartGroup = useCallback(
    (matcher: (p: DffPartItem) => boolean) => {
      const matching = dffParts.filter(matcher);
      if (matching.length === 0) return;
      setHiddenAtomics((prev) => {
        const next = new Set(prev);
        const allCurrentlyHidden = matching.every((p) => next.has(p.atomicIndex));
        for (const p of matching) {
          if (allCurrentlyHidden) next.delete(p.atomicIndex);
          else next.add(p.atomicIndex);
        }
        return next;
      });
    },
    [dffParts]
  );

  useEffect(() => {
    if (!carRootRef.current || !activeVariationRgb) return;
    const slots: Array<[number, [number, number, number] | undefined]> = [
      [1, activeVariationRgb.color1],
      [2, activeVariationRgb.color2],
      [3, activeVariationRgb.color3],
      [4, activeVariationRgb.color4],
    ];
    carRootRef.current.traverse((obj) => {
      if ((obj as THREE.Mesh).isMesh) {
        const slot = obj.userData?.carColorSlot as number | undefined;
        if (!slot) return;
        const found = slots.find(([s]) => s === slot)?.[1];
        if (!found) return;
        const mat = (obj as THREE.Mesh).material as THREE.MeshStandardMaterial;
        if (mat && mat.color) {
          mat.color.setRGB(found[0] / 255, found[1] / 255, found[2] / 255);
          mat.needsUpdate = true;
        }
      }
    });
  }, [activeVariationRgb]);

  // Mount equipped 3D tuning parts from carmods.dat onto the car!
  useEffect(() => {
    if (!sceneReady || !partsGroupRef.current || !carRootRef.current) return;
    let cancelled = false;

    const mountParts = async () => {
      const pGroup = partsGroupRef.current;
      if (!pGroup) return;
      while (pGroup.children.length > 0) {
        pGroup.remove(pGroup.children[0]!);
      }
      for (const d of partDisposablesRef.current) d.dispose();
      partDisposablesRef.current = [];

      // Bring back stock parts hidden by a previous selection
      for (const n of hiddenStockRef.current) n.visible = true;
      hiddenStockRef.current = [];

      const activeEntries = Object.entries(equippedParts).filter(
        (pair): pair is [string, string] => Boolean(pair[1])
      );
      if (activeEntries.length === 0) return;

      // Find car base mesh offset & dummy positions inside carRoot
      const baseRoot = carRootRef.current?.children.find((c) => c !== pGroup);
      const baseOffset = baseRoot ? baseRoot.position.clone() : new THREE.Vector3();
      const findFrame = (name: string): THREE.Object3D | null => {
        let hit: THREE.Object3D | null = null;
        baseRoot?.traverse((node) => {
          if (!hit && node.name.toLowerCase() === name) hit = node;
        });
        return hit;
      };

      for (const [, partName] of activeEntries) {
        if (cancelled) return;
        setLoadingPart(partName);
        try {
          const preview = await regionApi.getModelPreviewHd({
            modelName: partName,
            txdName: activeIde?.txd_name || partName,
            assetSource,
          });
          if (cancelled) return;
          const built = buildDffSceneGraph(preview.clump, preview.textures, {
            lightingMode: "studio",
            nightBlend: 0,
            wireframe: false,
            backfaceCulling: false,
            show2dfx: false,
            hiddenAtomics: new Set<number>(),
            vehicleColors: activeVariationRgb,
          });
          partDisposablesRef.current.push(...built.disposables);

          // Ensure matrices are up to date before computing dummy transforms in carRoot space
          carRootRef.current?.updateMatrixWorld(true);
          built.root.updateMatrixWorld(true);

          // Like the game: ignore the upgrade's own frame offsets and show only the intact atomic
          built.root.traverse((node) => {
            if (node === built.root) return;
            const low = node.name.toLowerCase();
            if (low.endsWith("_dam") || low.endsWith("_vlo")) node.visible = false;
            // Upgrade geometry is authored in the stock part's local space (same bounds),
            // so the DFF's own frame offsets must not be applied.
            // Frames use fixed matrices (matrixAutoUpdate = false), so reset the matrix itself.
            node.position.set(0, 0, 0);
            node.quaternion.identity();
            node.scale.set(1, 1, 1);
            node.matrix.identity();
          });
          built.root.updateMatrixWorld(true);

          const mount = upgradeMount(partName);
          if (mount.replaces) {
            const stock = findFrame(mount.replaces);
            if (stock) {
              // Hide the stock part's meshes, keep the frame so its children dummies still exist
              stock.traverse((n) => {
                if ((n as THREE.Mesh).isMesh && n.visible) {
                  n.visible = false;
                  hiddenStockRef.current.push(n);
                }
              });
            }
          }

          let snapped = false;

          if (baseRoot && carRootRef.current) {
            let bestNode: THREE.Object3D | null = null;
            for (const cand of mount.attach) {
              bestNode = findFrame(cand);
              if (bestNode) break;
            }

            if (bestNode) {
              const targetNode = bestNode as THREE.Object3D;
              const worldPos = new THREE.Vector3();
              const worldQuat = new THREE.Quaternion();
              targetNode.getWorldPosition(worldPos);
              targetNode.getWorldQuaternion(worldQuat);

              const localPos = carRootRef.current.worldToLocal(worldPos.clone());
              const rootWorldQuat = new THREE.Quaternion();
              carRootRef.current.getWorldQuaternion(rootWorldQuat);
              const localQuat = rootWorldQuat.invert().multiply(worldQuat);

              built.root.position.copy(localPos);
              built.root.quaternion.copy(localQuat);

              snapped = true;
            }
          }

          if (!snapped) {
            // Mount in exact vehicle chassis space (matches car-specific bumpers, skirts, spoilers, hoods)
            built.root.position.copy(baseOffset);
          }
          pGroup.add(built.root);

          // The game mirrors left side skirts onto the right wing dummy
          if (snapped && partName.toLowerCase().startsWith("wg_l_") && carRootRef.current) {
            const right = findFrame("ug_wing_right");
            if (right) {
              const wp = new THREE.Vector3();
              const wq = new THREE.Quaternion();
              right.getWorldPosition(wp);
              right.getWorldQuaternion(wq);
              const mirror = built.root.clone(true);
              const rq = new THREE.Quaternion();
              carRootRef.current.getWorldQuaternion(rq);
              mirror.position.copy(carRootRef.current.worldToLocal(wp));
              mirror.quaternion.copy(rq.invert().multiply(wq));
              mirror.scale.set(-1, 1, 1);
              pGroup.add(mirror);
            }
          }
        } catch {
          // Part DFF not present in IMG
        } finally {
          if (!cancelled) setLoadingPart(null);
        }
      }
      if (!cancelled) applyPaintjobRef.current();
    };

    void mountParts();
    return () => {
      cancelled = true;
    };
  }, [sceneReady, equippedParts, activeIde?.txd_name, activePartCategories, assetSource]);

  // -------------------------------------------------------------------------
  // Paintjobs: like the game, the paintjob texture replaces the `remap*` body
  // texture; the car's colour still multiplies it, so it tints the paintjob.
  // -------------------------------------------------------------------------
  useEffect(() => {
    setActivePaintjob(0);
    setPaintjobs([]);
  }, [activeIde?.txd_name, activeIde?.model_name]);

  // Re-read paintjobs whenever the garage is shown again, so edits made in the
  // TXD editor (or saved to ModLoader) appear without reloading the car.
  useEffect(() => {
    const txd = activeIde?.txd_name || activeIde?.model_name;
    if (!txd || !isActive) return;
    let cancelled = false;
    regionApi
      .getPaintjobs(txd, useModloader)
      .then((list) => {
        if (!cancelled) setPaintjobs(list);
      })
      .catch(() => {
        if (!cancelled) setPaintjobs([]);
      });
    return () => {
      cancelled = true;
    };
  }, [activeIde?.txd_name, activeIde?.model_name, isActive, useModloader]);

  useEffect(() => {
    const cache = paintjobTexRef.current;
    return () => {
      for (const t of cache.values()) t.dispose();
      cache.clear();
    };
  }, [paintjobs]);

  applyPaintjobRef.current = () => {
    const root = carRootRef.current;
    if (!root) return;
    const pj = paintjobs.find((p) => p.paintjob === activePaintjob);
    let tex: THREE.DataTexture | null = null;
    if (pj) {
      tex = paintjobTexRef.current.get(pj.paintjob) ?? null;
      if (!tex) {
        tex = buildThreeTexture(pj.texture);
        paintjobTexRef.current.set(pj.paintjob, tex);
      }
    }
    root.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      if (!mesh.isMesh) return;
      const name = (mesh.userData.textureName as string | null) ?? "";
      if (!name.replace(/^#/, "").startsWith("remap")) return;
      const mat = mesh.material as THREE.MeshStandardMaterial;
      if (!("origMap" in mesh.userData)) mesh.userData.origMap = mat.map;
      const next = tex ?? (mesh.userData.origMap as THREE.Texture | null);
      if (mat.map !== next) {
        mat.map = next;
        mat.needsUpdate = true;
      }
    });
  };

  useEffect(() => {
    if (!loading3D) applyPaintjobRef.current();
  }, [activePaintjob, paintjobs, loading3D]);

  // -------------------------------------------------------------------------
  // Handling Patch Helpers & Presets
  // -------------------------------------------------------------------------
  const updateHandlingField = useCallback(
    <K extends keyof VehicleHandlingEntry>(field: K, value: VehicleHandlingEntry[K]) => {
      if (!activeHandling) return;
      const targetId = activeHandling.vehicle_identifier.toUpperCase();
      setHandlingFile((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          vehicles: prev.vehicles.map((v) =>
            v.vehicle_identifier.toUpperCase() === targetId ? { ...v, [field]: value } : v
          ),
        };
      });
    },
    [activeHandling]
  );

  const applyHandlingPreset = useCallback(
    (preset: "supercar" | "drift" | "offroad" | "armored" | "balanced") => {
      if (!activeHandling) return;
      const targetId = activeHandling.vehicle_identifier.toUpperCase();
      const patch: Partial<VehicleHandlingEntry> =
        preset === "supercar"
          ? {
              transmission_max_velocity: 320,
              transmission_engine_acceleration: 42,
              f_traction_multiplier: 1.15,
              f_traction_loss: 0.92,
              transmission_drive_type: "4",
              f_brake_deceleration: 13.5,
              f_steering_lock: 34,
              f_suspension_lower_limit: -0.1,
            }
          : preset === "drift"
            ? {
                transmission_max_velocity: 230,
                transmission_engine_acceleration: 34,
                f_traction_multiplier: 0.68,
                f_traction_loss: 0.72,
                f_traction_bias: 0.44,
                transmission_drive_type: "R",
                f_steering_lock: 46,
                f_brake_deceleration: 9.5,
              }
            : preset === "offroad"
              ? {
                  transmission_max_velocity: 195,
                  transmission_engine_acceleration: 28,
                  f_traction_multiplier: 1.05,
                  transmission_drive_type: "4",
                  f_suspension_force_level: 1.6,
                  f_suspension_lower_limit: -0.28,
                  f_mass: Math.max(activeHandling.f_mass, 2200),
                }
              : preset === "armored"
                ? {
                    f_mass: Math.max(activeHandling.f_mass * 2.5, 4500),
                    f_turn_mass: Math.max(activeHandling.f_turn_mass * 2.0, 9000),
                    f_collision_damage_multiplier: 0.08,
                    transmission_engine_acceleration: Math.max(activeHandling.transmission_engine_acceleration, 26),
                    transmission_drive_type: "4",
                  }
                : {
                    transmission_max_velocity: 210,
                    transmission_engine_acceleration: 26,
                    f_traction_multiplier: 0.9,
                    f_traction_loss: 0.85,
                    f_brake_deceleration: 10.5,
                    f_steering_lock: 36,
                  };

      setHandlingFile((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          vehicles: prev.vehicles.map((v) =>
            v.vehicle_identifier.toUpperCase() === targetId ? { ...v, ...patch } : v
          ),
        };
      });
      notify("ok", `Preset "${preset.toUpperCase()}" aplicado em ${activeHandling.vehicle_identifier}!`);
    },
    [activeHandling, notify]
  );

  const assignCarColor = useCallback(
    (colorId: number) => {
      if (!activeCarCol) return;
      const vehLow = activeCarCol.vehicle_name.toLowerCase();
      setCarColsFile((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          cars: prev.cars.map((car) => {
            if (car.vehicle_name.toLowerCase() !== vehLow) return car;
            const vars = car.variations.map((v, idx) => {
              if (idx !== selectedVarIdx) return v;
              const nextCols = [...v.colors];
              while (nextCols.length <= activeColorSlot) nextCols.push(0);
              nextCols[activeColorSlot] = colorId;
              return { colors: nextCols };
            });
            return { ...car, variations: vars };
          }),
        };
      });
    },
    [activeCarCol, selectedVarIdx, activeColorSlot]
  );

  // Unified Save (ModLoader / Direct)
  const handleSaveAll = useCallback(
    async (mode: "modloader" | "direct") => {
      if (!isDirty) return;
      setSaving(true);
      try {
        const savedFiles: string[] = [];
        let lastMl: ModLoaderSaveResult | null = null;

        if (handlingDirty && handlingFile) {
          if (mode === "modloader") {
            const res = await dataApi.saveHandlingModLoader(handlingFile);
            lastMl = res;
            savedFiles.push(...res.saved_files);
          } else {
            await dataApi.saveHandlingDirect(handlingFile);
            savedFiles.push("data/handling.cfg");
          }
          setInitialHandling(JSON.parse(JSON.stringify(handlingFile)));
        }

        if (carColsDirty && carColsFile) {
          if (mode === "modloader") {
            const res = await dataApi.saveCarColsModLoader(carColsFile);
            lastMl = res;
            savedFiles.push(...res.saved_files);
          } else {
            await dataApi.saveCarColsDirect(carColsFile);
            savedFiles.push("data/carcols.dat");
          }
          setInitialCarCols(JSON.parse(JSON.stringify(carColsFile)));
        }

        if (mode === "modloader" && lastMl) {
          onModLoaderSaved({
            ...lastMl,
            saved_files: savedFiles,
            summary: `Garagem 3D salva no ModLoader (${savedFiles.join(", ")})`,
          });
        }
        notify(
          "ok",
          mode === "modloader"
            ? `Alterações salvas no ModLoader (${savedFiles.length} arquivo(s))!`
            : `Alterações salvas diretamente em data/ com backup .bak!`
        );
      } catch (e) {
        notify("err", `Erro ao salvar alterações da Garagem: ${e}`);
      } finally {
        setSaving(false);
      }
    },
    [isDirty, handlingDirty, handlingFile, carColsDirty, carColsFile, onModLoaderSaved, notify]
  );

  const handleResetChanges = useCallback(() => {
    if (initialHandling) setHandlingFile(JSON.parse(JSON.stringify(initialHandling)));
    if (initialCarCols) setCarColsFile(JSON.parse(JSON.stringify(initialCarCols)));
    notify("ok", "Alterações da Garagem revertidas.");
  }, [initialHandling, initialCarCols, notify]);

  // Mouse Orbit Handlers
  const onCanvasMouseDown = (e: React.MouseEvent) => {
    isDraggingRef.current = true;
    lastMouseRef.current = { x: e.clientX, y: e.clientY };
  };
  const onCanvasMouseMove = (e: React.MouseEvent) => {
    if (!isDraggingRef.current) return;
    const dx = e.clientX - lastMouseRef.current.x;
    const dy = e.clientY - lastMouseRef.current.y;
    lastMouseRef.current = { x: e.clientX, y: e.clientY };
    orbitRef.current.theta -= dx * 0.008;
    orbitRef.current.phi = Math.max(0.25, Math.min(Math.PI * 0.48, orbitRef.current.phi - dy * 0.006));
  };
  const onCanvasMouseUp = () => {
    isDraggingRef.current = false;
  };
  const onCanvasWheel = (e: React.WheelEvent) => {
    orbitRef.current.radius = Math.max(2.6, Math.min(11, orbitRef.current.radius + e.deltaY * 0.004));
  };

  // No GTA folder connected screen
  if (!catalog?.root_dir) {
    return (
      <div className="flex h-full flex-col items-center justify-center bg-zinc-950 p-6 text-center text-zinc-300 gap-4">
        <div className="flex h-16 w-16 items-center justify-center rounded-2xl border border-amber-500/30 bg-amber-500/10 text-amber-400">
          <Car className="h-8 w-8" />
        </div>
        <div className="max-w-md space-y-1.5">
          <h2 className="text-base font-bold text-zinc-100">Garagem 3D Interativa</h2>
          <p className="text-xs text-zinc-400">
            Selecione a pasta do seu GTA San Andreas para visualizar veículos em 3D no showroom,
            trocar pinturas, montar peças de tuning e ajustar física em tempo real.
          </p>
        </div>
        <button
          onClick={onPickGlobalGtaFolder}
          disabled={loadingGtaFolder}
          className="flex items-center gap-2 rounded-lg bg-amber-500 px-4 py-2 text-xs font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-50"
        >
          <FolderSearch className="h-4 w-4" />
          {loadingGtaFolder ? "Indexando..." : "Selecionar Pasta do GTA"}
        </button>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col bg-zinc-950 text-zinc-100 select-none">
      {/* Top Garage Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/80 px-4 py-2">
        <div className="flex items-center gap-2.5">
          <Car className="h-5 w-5 text-amber-400" />
          <span className="text-sm font-bold text-zinc-100">Garagem 3D Interativa</span>
          {activeIde && (
            <span className="rounded bg-amber-500/15 border border-amber-500/30 px-2 py-0.5 font-mono text-xs font-semibold text-amber-300">
              {activeIde.model_name.toUpperCase()} · ID #{activeIde.id}
            </span>
          )}
          {isDirty && (
            <span className="rounded bg-emerald-500/20 border border-emerald-500/40 px-2 py-0.5 text-[11px] font-semibold text-emerald-300 animate-pulse">
              Alterações pendentes
            </span>
          )}
        </div>

        <div className="flex items-center gap-2">
          <div
            className="flex items-center rounded border border-zinc-700 bg-zinc-900 p-0.5"
            title="De onde vêm os carros, peças, paintjobs, carcols.dat, handling.cfg e vehicles.ide"
          >
            {(
              [
                ["original", "Original"],
                ["modloader", "ModLoader"],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                onClick={() => {
                  setAssetSource(id);
                  try {
                    localStorage.setItem("garage_asset_source", id);
                  } catch {
                    // per-viewer convenience only
                  }
                }}
                className={`rounded px-2.5 py-0.5 text-xs font-semibold transition ${
                  assetSource === id
                    ? id === "modloader"
                      ? "bg-emerald-500/25 text-emerald-200"
                      : "bg-amber-500/25 text-amber-200"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
          <button
            onClick={() => void loadGarageData()}
            disabled={loading}
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-700 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Recarregar
          </button>

          {isDirty && (
            <button
              onClick={handleResetChanges}
              className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-700"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Reverter
            </button>
          )}

          <button
            onClick={() => setSendToSaveOpen(true)}
            disabled={!activeIde}
            className="flex items-center gap-1 rounded border border-amber-500/40 bg-amber-500/15 px-3 py-1 text-xs font-semibold text-amber-200 hover:bg-amber-500/25 disabled:opacity-40"
            title="Enviar este carro (com pintura e peças de tuning montadas) para a garagem de uma casa em um Savegame"
          >
            <HardDrive className="h-3.5 w-3.5" />
            Salvar em Savegame
          </button>

          <button
            onClick={() => void handleSaveAll("modloader")}
            disabled={!isDirty || saving}
            className="flex items-center gap-1 rounded border border-purple-500/40 bg-purple-600/20 px-3 py-1 text-xs font-medium text-purple-200 hover:bg-purple-600/30 disabled:opacity-40"
          >
            <Package className="h-3.5 w-3.5" />
            Salvar no ModLoader
          </button>

          <button
            onClick={async () => { if (await confirmGameWrite("data/ (handling, vehicles.ide, carcols, carmods)")) void handleSaveAll("direct"); }}
            disabled={!isDirty || saving}
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-3 py-1 text-xs font-medium text-zinc-200 hover:bg-zinc-700 disabled:opacity-40"
          >
            <Save className="h-3.5 w-3.5" />
            Salvar no jogo
          </button>
        </div>
      </div>

      {/* Main 3-Column Garage Workspace */}
      <div className="flex min-h-0 flex-1">
        {/* LEFT COLUMN: Vehicle Selector */}
        <div className="flex w-64 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/40">
          <div className="border-b border-zinc-800 p-2.5 space-y-2">
            <div className="relative">
              <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
              <input
                type="text"
                placeholder="Buscar veículo (ex: elegy, infernus)..."
                value={searchVeh}
                onChange={(e) => setSearchVeh(e.target.value)}
                className="w-full rounded border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2 text-xs text-zinc-200 placeholder-zinc-500 focus:border-amber-500 focus:outline-none"
              />
            </div>

            <div className="flex items-center gap-1">
              {(
                [
                  ["all", "Todos"],
                  ["tunable", "Tunáveis"],
                  ["cars", "Carros"],
                  ["bikes", "Motos"],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  onClick={() => setVehFilter(id)}
                  className={`flex-1 rounded px-1.5 py-1 text-[10px] font-semibold border transition ${
                    vehFilter === id
                      ? "border-amber-500/60 bg-amber-500/20 text-amber-300"
                      : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-zinc-800/40">
            {filteredVehicles.map((v) => {
              const isSel = v.model_name.toLowerCase() === activeIde?.model_name.toLowerCase();
              const partsCount = carmodsMap.get(v.model_name.toLowerCase())?.length ?? 0;
              const h =
                handlingMap.get(v.handling_id.toUpperCase()) ??
                handlingMap.get(v.model_name.toUpperCase());
              return (
                <button
                  key={v.id}
                  onClick={() => setSelectedModel(v.model_name)}
                  className={`flex w-full items-center justify-between px-3 py-2 text-left transition ${
                    isSel
                      ? "bg-amber-500/15 border-l-2 border-amber-400 text-amber-200"
                      : "text-zinc-300 hover:bg-zinc-800/40"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="truncate font-mono text-xs font-semibold">
                        {v.model_name}
                      </span>
                      {partsCount > 0 && (
                        <span
                          title={`${partsCount} peças tunáveis no carmods.dat`}
                          className="rounded bg-sky-500/15 border border-sky-500/30 px-1 text-[9px] text-sky-300"
                        >
                          +{partsCount}
                        </span>
                      )}
                    </div>
                    <div className="text-[10px] text-zinc-500 truncate">
                      {v.veh_class} · #{v.id}
                    </div>
                  </div>
                  {h && (
                    <span className="shrink-0 font-mono text-[10px] text-zinc-400">
                      {Math.round(h.transmission_max_velocity)} km/h
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>

        {/* CENTER COLUMN: Interactive 3D Showroom */}
        <div
          className={`relative flex min-w-0 flex-1 flex-col overflow-hidden ${
            garageTheme === "neon"
              ? "bg-[radial-gradient(ellipse_at_center,_#0f172a_0%,_#090d16_65%,_#020617_100%)]"
              : garageTheme === "garage"
                ? "bg-[radial-gradient(ellipse_at_center,_#1c241e_0%,_#111613_65%,_#09090b_100%)]"
                : "bg-[radial-gradient(ellipse_at_center,_#27272a_0%,_#141417_65%,_#09090b_100%)]"
          }`}
        >
          {/* Floating Top Camera & Environment Controls */}
          <div className="absolute top-3 left-3 right-3 z-10 flex flex-wrap items-center justify-between gap-2 pointer-events-none">
            <div className="flex items-center gap-1 rounded-lg border border-zinc-700/70 bg-zinc-950/80 p-1 backdrop-blur-md pointer-events-auto">
              {(
                [
                  ["showroom", "Showroom"],
                  ["garage", "Grove Garage"],
                  ["neon", "Noite Neon"],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  onClick={() => setGarageTheme(id)}
                  className={`rounded px-2 py-1 text-[11px] font-medium transition ${
                    garageTheme === id
                      ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                      : "text-zinc-400 hover:text-zinc-200 border border-transparent"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className="flex items-center gap-1 rounded-lg border border-zinc-700/70 bg-zinc-950/80 p-1 backdrop-blur-md pointer-events-auto">
              <button
                onClick={() => setAutoRotate((v) => !v)}
                className={`flex items-center gap-1 rounded px-2 py-1 text-[11px] font-medium transition ${
                  autoRotate
                    ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
                    : "text-zinc-400 hover:text-zinc-200 border border-transparent"
                }`}
              >
                <RotateCw className={`h-3 w-3 ${autoRotate ? "animate-spin" : ""}`} />
                Girar
              </button>
              <button
                onClick={() => {
                  orbitRef.current = { theta: -Math.PI * 0.72, phi: Math.PI * 0.36, radius: orbitRef.current.radius };
                  if (turntableRef.current) turntableRef.current.rotation.y = 0;
                }}
                className="rounded px-2 py-1 text-[11px] text-zinc-400 hover:text-zinc-200"
              >
                3/4
              </button>
              <button
                onClick={() => {
                  orbitRef.current = { theta: Math.PI * 0.5, phi: Math.PI * 0.44, radius: orbitRef.current.radius };
                  if (turntableRef.current) turntableRef.current.rotation.y = 0;
                }}
                className="rounded px-2 py-1 text-[11px] text-zinc-400 hover:text-zinc-200"
              >
                Lateral
              </button>
              <button
                onClick={() => {
                  orbitRef.current = { theta: Math.PI * 0.2, phi: Math.PI * 0.36, radius: orbitRef.current.radius };
                  if (turntableRef.current) turntableRef.current.rotation.y = 0;
                }}
                className="rounded px-2 py-1 text-[11px] text-zinc-400 hover:text-zinc-200"
              >
                Traseira
              </button>
            </div>
          </div>

          {/* 3D WebGL Canvas */}
          <div
            ref={canvasHostRef}
            onMouseDown={onCanvasMouseDown}
            onMouseMove={onCanvasMouseMove}
            onMouseUp={onCanvasMouseUp}
            onMouseLeave={onCanvasMouseUp}
            onWheel={onCanvasWheel}
            className="flex-1 w-full cursor-grab active:cursor-grabbing"
          />

          {(loading3D || loadingPart) && (
            <div className="absolute bottom-16 left-1/2 -translate-x-1/2 rounded-full border border-zinc-700 bg-zinc-950/90 px-3 py-1 text-xs text-amber-300 backdrop-blur">
              {loadingPart ? `Montando peça ${loadingPart}.dff...` : "Carregando modelo 3D..."}
            </div>
          )}

          {/* Bottom HUD Spec Strip */}
          {activeHandling && (
            <div className="border-t border-zinc-800/80 bg-zinc-950/90 px-4 py-2.5 backdrop-blur flex flex-wrap items-center justify-between gap-4 text-xs">
              <div className="flex items-center gap-4">
                <div>
                  <div className="text-[10px] uppercase text-zinc-500">Vel. Máxima</div>
                  <div className="font-mono text-sm font-bold text-amber-300">
                    {Math.round(activeHandling.transmission_max_velocity)} km/h
                  </div>
                </div>
                <div>
                  <div className="text-[10px] uppercase text-zinc-500">Aceleração</div>
                  <div className="font-mono text-sm font-bold text-emerald-300">
                    {activeHandling.transmission_engine_acceleration.toFixed(1)}
                  </div>
                </div>
                <div>
                  <div className="text-[10px] uppercase text-zinc-500">Tração</div>
                  <div className="font-mono text-sm font-bold text-sky-300">
                    {activeHandling.transmission_drive_type === "4"
                      ? "4x4 AWD"
                      : activeHandling.transmission_drive_type === "F"
                        ? "Dianteira FWD"
                        : "Traseira RWD"}
                  </div>
                </div>
                <div>
                  <div className="text-[10px] uppercase text-zinc-500">Massa</div>
                  <div className="font-mono text-sm font-bold text-zinc-200">
                    {Math.round(activeHandling.f_mass)} kg
                  </div>
                </div>
              </div>

              <div className="text-[11px] text-zinc-500">
                Arraste para girar 360° · Scroll para zoom
              </div>
            </div>
          )}
        </div>

        {/* RIGHT COLUMN: Tuning Inspector (Performance / Paint / Parts) */}
        <div className="flex w-[390px] xl:w-[430px] shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/50">
          {/* Inspector Tabs */}
          <div className="grid grid-cols-3 border-b border-zinc-800 bg-zinc-950/60 p-1.5 gap-1">
            <button
              onClick={() => setRightTab("performance")}
              className={`flex items-center justify-center gap-1.5 rounded py-1.5 text-xs font-semibold transition ${
                rightTab === "performance"
                  ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                  : "text-zinc-400 hover:text-zinc-200 border border-transparent"
              }`}
            >
              <Gauge className="h-3.5 w-3.5" />
              Motor & Física
            </button>
            <button
              onClick={() => setRightTab("paint")}
              className={`flex items-center justify-center gap-1.5 rounded py-1.5 text-xs font-semibold transition ${
                rightTab === "paint"
                  ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                  : "text-zinc-400 hover:text-zinc-200 border border-transparent"
              }`}
            >
              <Palette className="h-3.5 w-3.5" />
              Pintura
            </button>
            <button
              onClick={() => setRightTab("parts")}
              className={`flex items-center justify-center gap-1.5 rounded py-1.5 text-xs font-semibold transition ${
                rightTab === "parts"
                  ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                  : "text-zinc-400 hover:text-zinc-200 border border-transparent"
              }`}
            >
              <Wrench className="h-3.5 w-3.5" />
              Peças ({activePartCategories.reduce((a, c) => a + c.parts.length, 0)})
            </button>
          </div>

          <div className="flex-1 overflow-y-auto p-4 space-y-4">
            {rightTab === "performance" && activeHandling && (
              <>
                {/* 1-Click Presets */}
                <div className="space-y-2">
                  <div className="flex items-center gap-1.5 text-[11px] font-bold uppercase tracking-wider text-zinc-400">
                    <Sparkles className="h-3.5 w-3.5 text-amber-400" />
                    Presets Rápidos de Tuning
                  </div>
                  <div className="grid grid-cols-2 gap-1.5">
                    <button
                      onClick={() => applyHandlingPreset("supercar")}
                      className="flex items-center gap-1.5 rounded-lg border border-amber-500/30 bg-amber-500/10 px-2.5 py-2 text-xs font-semibold text-amber-200 hover:bg-amber-500/20"
                    >
                      <Zap className="h-3.5 w-3.5 text-amber-400" />
                      Supercarro 320km/h
                    </button>
                    <button
                      onClick={() => applyHandlingPreset("drift")}
                      className="flex items-center gap-1.5 rounded-lg border border-purple-500/30 bg-purple-500/10 px-2.5 py-2 text-xs font-semibold text-purple-200 hover:bg-purple-500/20"
                    >
                      <Flame className="h-3.5 w-3.5 text-purple-400" />
                      Drift Pro (RWD)
                    </button>
                    <button
                      onClick={() => applyHandlingPreset("offroad")}
                      className="flex items-center gap-1.5 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-2 text-xs font-semibold text-emerald-200 hover:bg-emerald-500/20"
                    >
                      <Mountain className="h-3.5 w-3.5 text-emerald-400" />
                      Off-Road / 4x4
                    </button>
                    <button
                      onClick={() => applyHandlingPreset("armored")}
                      className="flex items-center gap-1.5 rounded-lg border border-sky-500/30 bg-sky-500/10 px-2.5 py-2 text-xs font-semibold text-sky-200 hover:bg-sky-500/20"
                    >
                      <Shield className="h-3.5 w-3.5 text-sky-400" />
                      Blindado Pesado
                    </button>
                  </div>
                </div>

                {/* Comparison Bars */}
                <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="flex items-center gap-1 text-[11px] font-bold uppercase text-zinc-400">
                      <ArrowLeftRight className="h-3.5 w-3.5 text-sky-400" />
                      Desempenho vs:
                    </span>
                    <select
                      value={compareModel}
                      onChange={(e) => setCompareModel(e.target.value)}
                      className="rounded border border-zinc-700 bg-zinc-900 px-2 py-0.5 text-[11px] text-zinc-200 focus:border-amber-500 focus:outline-none"
                    >
                      <option value="">(Sem comparação)</option>
                      {vehiclesIde?.vehicles.map((e) => (
                        <option key={e.id} value={e.model_name}>
                          {e.model_name}
                        </option>
                      ))}
                    </select>
                  </div>

                  {[
                    {
                      label: "Velocidade Máxima",
                      val: activeHandling.transmission_max_velocity,
                      cmp: compareHandling?.transmission_max_velocity,
                      max: 350,
                      unit: "km/h",
                      bar: "bg-amber-400",
                    },
                    {
                      label: "Aceleração",
                      val: activeHandling.transmission_engine_acceleration,
                      cmp: compareHandling?.transmission_engine_acceleration,
                      max: 50,
                      unit: "",
                      bar: "bg-emerald-400",
                    },
                    {
                      label: "Tração / Curva",
                      val: activeHandling.f_traction_multiplier,
                      cmp: compareHandling?.f_traction_multiplier,
                      max: 1.6,
                      unit: "",
                      bar: "bg-sky-400",
                    },
                    {
                      label: "Frenagem",
                      val: activeHandling.f_brake_deceleration,
                      cmp: compareHandling?.f_brake_deceleration,
                      max: 18,
                      unit: "",
                      bar: "bg-rose-400",
                    },
                  ].map((stat) => {
                    const pct = clampPct(stat.val, stat.max);
                    const cmpPct = stat.cmp !== undefined ? clampPct(stat.cmp, stat.max) : null;
                    const diff = stat.cmp !== undefined ? stat.val - stat.cmp : null;
                    return (
                      <div key={stat.label} className="space-y-1">
                        <div className="flex items-center justify-between text-[11px]">
                          <span className="text-zinc-400">{stat.label}</span>
                          <span className="font-mono font-semibold text-zinc-200">
                            {stat.val.toFixed(stat.unit ? 0 : 2)} {stat.unit}
                            {diff !== null && (
                              <span
                                className={`ml-1.5 text-[10px] ${
                                  diff >= 0 ? "text-emerald-400" : "text-red-400"
                                }`}
                              >
                                ({diff >= 0 ? "+" : ""}
                                {diff.toFixed(stat.unit ? 0 : 2)})
                              </span>
                            )}
                          </span>
                        </div>
                        <div className="relative h-2 w-full overflow-hidden rounded-full bg-zinc-800">
                          <div
                            className={`h-full rounded-full transition-all ${stat.bar}`}
                            style={{ width: `${pct}%` }}
                          />
                          {cmpPct !== null && (
                            <div
                              title={`Comparação (${compareModel})`}
                              className="absolute top-0 bottom-0 w-0.5 bg-white shadow"
                              style={{ left: `${cmpPct}%` }}
                            />
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>

                {/* Fine-Tuning Sliders */}
                <div className="space-y-3">
                  <div className="flex items-center gap-1.5 text-[11px] font-bold uppercase tracking-wider text-zinc-400">
                    <Sliders className="h-3.5 w-3.5 text-amber-400" />
                    Ajuste Fino (handling.cfg)
                  </div>

                  {/* Drive Type */}
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs text-zinc-300">Tipo de Tração</span>
                    <div className="flex gap-1">
                      {(
                        [
                          ["R", "Traseira (RWD)"],
                          ["F", "Dianteira (FWD)"],
                          ["4", "4x4 (AWD)"],
                        ] as const
                      ).map(([code, lbl]) => (
                        <button
                          key={code}
                          onClick={() => updateHandlingField("transmission_drive_type", code)}
                          className={`rounded border px-2 py-1 text-[10px] font-semibold ${
                            activeHandling.transmission_drive_type.toUpperCase() === code
                              ? "border-amber-400 bg-amber-500/20 text-amber-200"
                              : "border-zinc-700 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                          }`}
                        >
                          {lbl}
                        </button>
                      ))}
                    </div>
                  </div>

                  {[
                    {
                      label: "Velocidade Máxima (km/h)",
                      field: "transmission_max_velocity" as const,
                      min: 60,
                      max: 380,
                      step: 5,
                    },
                    {
                      label: "Aceleração do Motor",
                      field: "transmission_engine_acceleration" as const,
                      min: 5,
                      max: 60,
                      step: 0.5,
                    },
                    {
                      label: "Multiplicador de Tração",
                      field: "f_traction_multiplier" as const,
                      min: 0.4,
                      max: 1.8,
                      step: 0.05,
                    },
                    {
                      label: "Força dos Freios",
                      field: "f_brake_deceleration" as const,
                      min: 3,
                      max: 20,
                      step: 0.5,
                    },
                    {
                      label: "Ângulo de Esterço (°)",
                      field: "f_steering_lock" as const,
                      min: 20,
                      max: 55,
                      step: 1,
                    },
                    {
                      label: "Altura da Suspensão (Lower Limit)",
                      field: "f_suspension_lower_limit" as const,
                      min: -0.35,
                      max: -0.02,
                      step: 0.01,
                    },
                    {
                      label: "Massa do Veículo (kg)",
                      field: "f_mass" as const,
                      min: 400,
                      max: 8000,
                      step: 50,
                    },
                    {
                      label: "Multiplicador de Dano (0 = indestrutível)",
                      field: "f_collision_damage_multiplier" as const,
                      min: 0,
                      max: 1.5,
                      step: 0.05,
                    },
                  ].map((s) => (
                    <div key={s.field} className="space-y-1">
                      <div className="flex items-center justify-between text-xs">
                        <span className="text-zinc-300">{s.label}</span>
                        <span className="font-mono text-amber-300 font-semibold">
                          {activeHandling[s.field]}
                        </span>
                      </div>
                      <input
                        type="range"
                        min={s.min}
                        max={s.max}
                        step={s.step}
                        value={activeHandling[s.field]}
                        onChange={(e) =>
                          updateHandlingField(s.field, parseFloat(e.target.value))
                        }
                        className="w-full accent-amber-400"
                      />
                    </div>
                  ))}
                </div>
              </>
            )}

            {rightTab === "paint" && (
              <div className="space-y-4">
                <div className="space-y-1.5">
                  <div className="text-[11px] font-bold uppercase text-zinc-400">
                    Paintjobs ({paintjobs.length})
                  </div>
                  {paintjobs.length === 0 ? (
                    <p className="text-xs text-zinc-500">Este veículo não tem paintjobs.</p>
                  ) : (
                    <>
                      <div className="flex flex-wrap gap-1.5">
                        {[0, ...paintjobs.map((p) => p.paintjob)].map((n) => (
                          <button
                            key={n}
                            onClick={() => setActivePaintjob(n)}
                            title={n === 0 ? undefined : paintjobs.find((p) => p.paintjob === n)?.txdName + ".txd"}
                            className={`rounded-md border px-2.5 py-1 text-[11px] font-semibold transition ${
                              activePaintjob === n
                                ? "border-amber-400 bg-amber-500/20 text-amber-200"
                                : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:border-zinc-600"
                            }`}
                          >
                            {n === 0 ? "Original" : `Paintjob ${n}`}
                          </button>
                        ))}
                      </div>
                      <p className="text-[11px] text-zinc-500">
                        A cor do carro tinge o paintjob, como no jogo.
                      </p>
                      {(() => {
                        const src = paintjobs.find((p) => p.paintjob === activePaintjob)?.source;
                        if (!src) return null;
                        const label =
                          src === "editor"
                            ? "Textura: a que está aberta no Editor de TXD"
                            : src === "modloader"
                              ? "Textura: cópia do ModLoader"
                              : "Textura: original do jogo";
                        return <p className="text-[11px] text-sky-300">{label}</p>;
                      })()}
                      {activePaintjob > 0 && onOpenTxdGlobal && (
                        <button
                          onClick={() => {
                            const pj = paintjobs.find((p) => p.paintjob === activePaintjob);
                            if (!pj) return;
                            // Edit the copy the game loads: the ModLoader one when it exists.
                            if (pj.path && onOpenTxdFile) onOpenTxdFile(pj.path);
                            else onOpenTxdGlobal(pj.txdName);
                          }}
                          className="flex items-center gap-1.5 rounded-md border border-sky-500/50 bg-sky-500/10 px-2.5 py-1 text-[11px] font-semibold text-sky-200 hover:bg-sky-500/20"
                        >
                          <Paintbrush className="h-3.5 w-3.5" />
                          Editar textura do paintjob
                        </button>
                      )}
                    </>
                  )}
                </div>
                {!activeCarCol ? (
                  <p className="text-xs text-zinc-500">
                    Este veículo não possui entradas configuradas no carcols.dat.
                  </p>
                ) : (
                  <>
                    {/* Variations selector */}
                    <div className="space-y-1.5">
                      <div className="text-[11px] font-bold uppercase text-zinc-400">
                        Variações de Pintura ({activeCarCol.variations.length})
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        {activeCarCol.variations.map((v, idx) => {
                          const c0 = colorMap.get(v.colors[0] ?? 0);
                          const c1 = colorMap.get(v.colors[1] ?? 0);
                          return (
                            <button
                              key={idx}
                              onClick={() => setSelectedVarIdx(idx)}
                              className={`flex items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-mono transition ${
                                selectedVarIdx === idx
                                  ? "border-amber-400 bg-amber-500/20 text-amber-200"
                                  : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:border-zinc-600"
                              }`}
                            >
                              <span
                                className="h-3 w-3 rounded-full border border-white/30"
                                style={{ backgroundColor: c0?.hex ?? "#fff" }}
                              />
                              <span
                                className="h-3 w-3 rounded-full border border-white/30"
                                style={{ backgroundColor: c1?.hex ?? "#fff" }}
                              />
                              <span>#{idx + 1}</span>
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    {/* Color Slot selector */}
                    <div className="space-y-1.5">
                      <div className="text-[11px] font-bold uppercase text-zinc-400">
                        Slot de Cor Ativo
                      </div>
                      <div className="flex gap-2">
                        {[0, 1, ...(activeCarCol.is_quad ? [2, 3] : [])].map((slot) => {
                          const cId = activeVariation?.colors[slot] ?? 0;
                          const col = colorMap.get(cId);
                          return (
                            <button
                              key={slot}
                              onClick={() => setActiveColorSlot(slot)}
                              className={`flex flex-1 items-center gap-2 rounded-lg border p-2 text-left transition ${
                                activeColorSlot === slot
                                  ? "border-amber-400 bg-amber-500/15"
                                  : "border-zinc-800 bg-zinc-950 hover:border-zinc-600"
                              }`}
                            >
                              <span
                                className="h-5 w-5 shrink-0 rounded-full border border-white/30"
                                style={{ backgroundColor: col?.hex ?? "#fff" }}
                              />
                              <div className="min-w-0">
                                <div className="text-[10px] text-zinc-400">Cor {slot + 1}</div>
                                <div className="truncate font-mono text-[11px] font-semibold text-zinc-200">
                                  #{cId}
                                </div>
                              </div>
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    {/* CarCols Palette Grid */}
                    <div className="space-y-1.5">
                      <div className="text-[11px] font-bold uppercase text-zinc-400">
                        Paleta Oficial carcols.dat (clique para pintar ao vivo)
                      </div>
                      <div className="grid grid-cols-8 gap-1.5">
                        {carColsFile?.colors.map((c) => {
                          const isCurrent = activeVariation?.colors[activeColorSlot] === c.id;
                          return (
                            <button
                              key={c.id}
                              title={`#${c.id} ${c.name} (${c.hex})`}
                              onClick={() => assignCarColor(c.id)}
                              style={{ backgroundColor: c.hex }}
                              className={`h-7 w-full rounded border transition ${
                                isCurrent
                                  ? "border-white ring-2 ring-amber-400 scale-110 z-10"
                                  : "border-black/40 hover:scale-110"
                              }`}
                            />
                          );
                        })}
                      </div>
                    </div>
                  </>
                )}
              </div>
            )}

            {rightTab === "parts" && (
              <div className="space-y-4">
                {/* 1. Vehicle DFF Part Visibility Controls (LOD, Doors, Hood, Wheels, Bumpers, etc.) */}
                <div className="rounded-lg border border-zinc-800 bg-zinc-950/70 p-3 space-y-2.5">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-1.5 text-[11px] font-bold uppercase text-amber-400">
                      <Eye className="h-3.5 w-3.5" />
                      Ocultar / Exibir Peças do Carro ({dffParts.length})
                    </span>
                    <button
                      onClick={() => setHiddenAtomics(new Set())}
                      className="text-[10px] text-sky-300 hover:underline"
                    >
                      Mostrar Tudo
                    </button>
                  </div>

                  {/* Quick Category Toggles */}
                  <div className="flex flex-wrap gap-1.5">
                    {(
                      [
                        ["LOD / _vlo", (p: DffPartItem) => p.isLod],
                        ["Danificadas (_dam)", (p: DffPartItem) => p.isDam],
                        ["Capô", (p: DffPartItem) => p.name.toLowerCase().includes("bonnet")],
                        ["Portas", (p: DffPartItem) => p.name.toLowerCase().includes("door")],
                        ["Porta-Malas", (p: DffPartItem) => p.name.toLowerCase().includes("boot")],
                        ["Para-choques", (p: DffPartItem) => p.name.toLowerCase().includes("bump")],
                        ["Rodas", (p: DffPartItem) => p.name.toLowerCase().includes("wheel")],
                        ["Vidros", (p: DffPartItem) => p.name.toLowerCase().includes("windscreen")],
                      ] as const
                    ).map(([label, matcher]) => {
                      const matches = dffParts.filter(matcher);
                      if (matches.length === 0) return null;
                      const allHidden = matches.every((p) => hiddenAtomics.has(p.atomicIndex));
                      return (
                        <button
                          key={label}
                          onClick={() => togglePartGroup(matcher)}
                          className={`inline-flex items-center gap-1 rounded border px-2 py-1 text-[11px] font-medium transition ${
                            allHidden
                              ? "border-red-500/40 bg-red-500/15 text-red-300 line-through"
                              : "border-zinc-700 bg-zinc-900 text-zinc-200 hover:border-amber-500/50"
                          }`}
                        >
                          {allHidden ? (
                            <EyeOff className="h-3 w-3 shrink-0" />
                          ) : (
                            <Eye className="h-3 w-3 shrink-0 text-emerald-400" />
                          )}
                          <span>{label}</span>
                          <span className="font-mono text-[9px] opacity-70">({matches.length})</span>
                        </button>
                      );
                    })}
                  </div>

                  {/* Individual DFF Atomics List */}
                  {dffParts.length > 0 && (
                    <div className="max-h-44 overflow-y-auto rounded border border-zinc-800/80 bg-zinc-900/50 divide-y divide-zinc-800/40">
                      {dffParts.map((p) => {
                        const isHidden = hiddenAtomics.has(p.atomicIndex);
                        return (
                          <button
                            key={p.atomicIndex}
                            onClick={() =>
                              setHiddenAtomics((prev) => {
                                const next = new Set(prev);
                                if (next.has(p.atomicIndex)) next.delete(p.atomicIndex);
                                else next.add(p.atomicIndex);
                                return next;
                              })
                            }
                            className={`flex w-full items-center justify-between px-2.5 py-1.5 text-left text-[11px] transition ${
                              isHidden
                                ? "text-zinc-500 hover:bg-zinc-800/50"
                                : "text-zinc-200 hover:bg-zinc-800/50"
                            }`}
                          >
                            <span className={`font-mono truncate ${isHidden ? "line-through" : ""}`}>
                              {p.name}
                            </span>
                            <div className="flex items-center gap-1.5 shrink-0">
                              {p.isLod && (
                                <span className="rounded bg-amber-500/15 px-1 text-[9px] text-amber-300">
                                  LOD
                                </span>
                              )}
                              {p.isDam && (
                                <span className="rounded bg-red-500/15 px-1 text-[9px] text-red-300">
                                  DAM
                                </span>
                              )}
                              {isHidden ? (
                                <EyeOff className="h-3.5 w-3.5 text-zinc-600" />
                              ) : (
                                <Eye className="h-3.5 w-3.5 text-emerald-400" />
                              )}
                            </div>
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>

                {/* 2. Carmods Tuning Parts */}
                {activePartCategories.length === 0 ? (
                  <div className="rounded-lg border border-zinc-800 bg-zinc-950/60 p-4 text-center space-y-1.5">
                    <Wrench className="h-6 w-6 text-zinc-600 mx-auto" />
                    <p className="text-xs text-zinc-400">
                      Este veículo não possui peças de carroceria listadas no <code>carmods.dat</code>.
                    </p>
                    <p className="text-[11px] text-zinc-500">
                      Use o filtro <strong>Tunáveis</strong> na lista à esquerda (ex.: Elegy, Sultan, Jester, Flash, Stratum, Savanna, Blade) para testar peças 3D ao vivo!
                    </p>
                  </div>
                ) : (
                  <>
                    <div className="flex items-center justify-between">
                      <span className="text-[11px] font-bold uppercase text-zinc-400">
                        Peças 3D Disponíveis (carmods.dat)
                      </span>
                      {Object.values(equippedParts).some(Boolean) && (
                        <button
                          onClick={() => setEquippedParts({})}
                          className="text-[11px] text-amber-300 hover:underline"
                        >
                          Remover todas
                        </button>
                      )}
                    </div>

                    {activePartCategories.map((cat) => (
                      <div
                        key={cat.id}
                        className="rounded-lg border border-zinc-800 bg-zinc-950/60 p-2.5 space-y-2"
                      >
                        <div className="text-xs font-semibold text-zinc-200">{cat.label}</div>
                        <div className="flex flex-wrap gap-1.5">
                          <button
                            onClick={() =>
                              setEquippedParts((prev) => ({ ...prev, [cat.id]: null }))
                            }
                            className={`rounded border px-2 py-1 text-[11px] transition ${
                              !equippedParts[cat.id]
                                ? "border-amber-400 bg-amber-500/20 text-amber-200 font-semibold"
                                : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                            }`}
                          >
                            Original
                          </button>
                          {cat.parts.map((part) => {
                            const isEq = equippedParts[cat.id] === part;
                            return (
                              <button
                                key={part}
                                onClick={() =>
                                  setEquippedParts((prev) => ({
                                    ...prev,
                                    [cat.id]: isEq ? null : part,
                                  }))
                                }
                                className={`rounded border px-2 py-1 font-mono text-[11px] transition ${
                                  isEq
                                    ? "border-sky-400 bg-sky-500/20 text-sky-200 font-semibold"
                                    : "border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-zinc-600"
                                }`}
                              >
                                {part}
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    ))}
                  </>
                )}
              </div>
            )}
          </div>
        </div>
      </div>

      {activeIde && (
        <GarageSendToSaveModal
          open={sendToSaveOpen}
          onClose={() => setSendToSaveOpen(false)}
          modelId={activeIde.id}
          modelName={activeIde.model_name}
          gameName={activeIde.game_name}
          color1={activeVariation?.colors[0] ?? 0}
          color2={activeVariation?.colors[1] ?? 0}
          color3={activeVariation?.colors[2] ?? 0}
          color4={activeVariation?.colors[3] ?? 0}
          paintjob={activePaintjob}
          color1Hex={
            activeVariationRgb?.color1
              ? `rgb(${activeVariationRgb.color1[0]}, ${activeVariationRgb.color1[1]}, ${activeVariationRgb.color1[2]})`
              : undefined
          }
          color2Hex={
            activeVariationRgb?.color2
              ? `rgb(${activeVariationRgb.color2[0]}, ${activeVariationRgb.color2[1]}, ${activeVariationRgb.color2[2]})`
              : undefined
          }
          equippedModNames={Object.values(equippedParts).filter((v): v is string => Boolean(v))}
          notify={notify}
        />
      )}
    </div>
  );
}
