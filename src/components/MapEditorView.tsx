import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { TransformControls } from "three/examples/jsm/controls/TransformControls.js";
import {
  ArrowDownToLine,
  Box,
  CheckSquare,
  ChevronDown,
  ChevronRight,
  Clock,
  CloudSun,
  Copy,
  Crosshair,
  Eye,
  EyeOff,
  FileCode2,
  FolderSearch,
  Layers,
  Lightbulb,
  Loader2,
  Map as MapIcon,
  Moon,
  MousePointerClick,
  Move,
  Package,
  Paintbrush,
  Plus,
  Redo2,
  RotateCcw,
  RotateCw,
  Save,
  Search,
  Shield,
  Sun,
  Trash2,
  Undo2,
  X,
} from "lucide-react";
import { mapApi } from "../api/mapApi";
import { modloaderApi, type ModLoaderSaveResult } from "../api/modloaderApi";
import { regionApi } from "../api/regionApi";
import type { CatalogModel, GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import type {
  MapFilesCatalog,
  MapInstance,
  MapIplSource,
  TimecycData,
  TimecycZone,
} from "../types/map";
import type { ColModel, LightingMode } from "../types/viewport";
import { buildColSceneGraph, buildDffSceneGraph } from "../utils/threeBuilders";
import {
  buildLoadedZoneBounds,
  createGtaSkyDome,
  evaluateTimecyc,
  formatGtaTime,
  pickTimecycWeather,
  type RegionBounds2D,
  resolveActiveTimecycZone,
  TIMECYC_ZONE_LABELS,
} from "../utils/timecycEngine";
import { RegionCatalogView } from "./RegionCatalogView";
import { ModLoaderAssetBrowser } from "./ModLoaderAssetBrowser";
import { EnexLayer, type EnexClickHandler } from "./enex/EnexLayer";
import type { ModLoaderAssetFile } from "../api/mapApi";

interface MapEditorViewProps {
  isActive?: boolean;
  catalog: GameCatalog | null;
  img: ImgState | null;
  tolerantMode: boolean;
  loadingGtaFolder: boolean;
  onCatalogChange: (next: GameCatalog) => void;
  onPickGlobalGtaFolder: () => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  /** Open a ModLoader file in the TXD editor or the 3D viewport. */
  onOpenModLoaderFile?: (kind: "txd" | "dff" | "col" | "img", absPath: string) => void;
  /** Open a map object's model in the full 3D Viewport. */
  onOpenModelInViewport?: (modelName: string, txdName: string, preferModLoader: boolean) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type LeftTab = "files" | "modloader" | "instances";
type RightTab = "inst" | "ide";
type GizmoMode = "translate" | "rotate";

interface BrushObjectSpec {
  id: number;
  name: string;
  label: string;
  txdName?: string;
  sourceIde?: string | null;
  drawDistance?: number | null;
  flags?: number | null;
  timeOn?: number | null;
  timeOff?: number | null;
}

const BRUSH_PRESETS: BrushObjectSpec[] = [
  { id: 621, name: "veg_palm02", label: "🌴 Palmeira" },
  { id: 615, name: "veg_tree3", label: "🌳 Árvore" },
  { id: 1226, name: "lamppost1", label: "💡 Poste de Luz" },
  { id: 1238, name: "trafficcone", label: "🚧 Cone" },
  { id: 1459, name: "roadworkbarrier1", label: "🧱 Barreira" },
  { id: 1280, name: "parkbench1", label: "🪑 Banco" },
  { id: 1337, name: "binnt07_la", label: "🗑️ Lixeira" },
];

/** Convert GTA IPL quaternion `[qx, qy, qz, qw]` (conjugate) to Three.js Quaternion. */
function iplQuatToThree(rot: [number, number, number, number]): THREE.Quaternion {
  return new THREE.Quaternion(-rot[0], -rot[1], -rot[2], rot[3]).normalize();
}

/**
 * World-space bounds of the shown meshes under `root` (the root's own visibility is ignored).
 * Skips the preview outline, sprites and lights so only real geometry decides placement.
 */
function meshBounds(root: THREE.Object3D): THREE.Box3 {
  root.updateWorldMatrix(true, true);
  const box = new THREE.Box3();
  const part = new THREE.Box3();
  const visit = (o: THREE.Object3D) => {
    if (o !== root && !o.visible) return;
    const mesh = o as THREE.Mesh;
    if (mesh.isMesh && !o.userData?.ghostOutline) {
      if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox();
      const bb = mesh.geometry.boundingBox;
      if (bb && !bb.isEmpty()) box.union(part.copy(bb).applyMatrix4(mesh.matrixWorld));
    }
    for (const child of o.children) visit(child);
  };
  visit(root);
  return box;
}

/** Convert Three.js Quaternion back to GTA IPL quaternion `[qx, qy, qz, qw]`. */
function threeQuatToIpl(q: THREE.Quaternion): [number, number, number, number] {
  const n = q.clone().normalize();
  return [-n.x, -n.y, -n.z, n.w];
}

export function MapEditorView({
  isActive = true,
  catalog,
  img,
  tolerantMode,
  loadingGtaFolder,
  onCatalogChange,
  onPickGlobalGtaFolder,
  onModLoaderSaved,
  onOpenModLoaderFile,
  onOpenModelInViewport,
  notify,
}: MapEditorViewProps) {
  // Available IPL/IDE files from global GTA folder
  const [filesCatalog, setFilesCatalog] = useState<MapFilesCatalog | null>(null);
  const [checkedIplKeys, setCheckedIplKeys] = useState<Set<string>>(new Set());
  const [expandedRegions, setExpandedRegions] = useState<Set<string>>(new Set());
  const [loadedSources, setLoadedSources] = useState<MapIplSource[]>([]);
  const [activeTargetIplKey, setActiveTargetIplKey] = useState<string>("");
  const [instances, setInstances] = useState<MapInstance[]>([]);
  const [undoStack, setUndoStack] = useState<MapInstance[][]>([]);
  const [redoStack, setRedoStack] = useState<MapInstance[][]>([]);
  const [dirtyIplKeys, setDirtyIplKeys] = useState<Set<string>>(new Set());
  const [selectedUid, setSelectedUid] = useState<number | null>(null);

  // UI state
  const [leftTab, setLeftTab] = useState<LeftTab>("files");
  const [rightTab, setRightTab] = useState<RightTab>("inst");
  const [fileQuery, setFileQuery] = useState("");
  const [instQuery, setInstQuery] = useState("");
  const [loadingIpls, setLoadingIpls] = useState(false);
  const [savingIpls, setSavingIpls] = useState(false);
  const [savingIde, setSavingIde] = useState(false);
  const [showObjectPicker, setShowObjectPicker] = useState(false);

  // 3D Render, TimeCyc Sky & Gizmo controls
  const [gizmoMode, setGizmoMode] = useState<GizmoMode>("translate");
  const [moveToClickMode, setMoveToClickMode] = useState(false);
  const [shiftHeld, setShiftHeld] = useState(false);
  const [lightingMode, setLightingMode] = useState<LightingMode>("studio");
  const lightingModeRef = useRef<LightingMode>("studio");
  lightingModeRef.current = lightingMode;
  const [timecycData, setTimecycData] = useState<TimecycData | null>(null);
  const [timeHours, setTimeHours] = useState<number>(6.0); // Padrão GTA TimeCyc: 06:00
  const [selectedWeatherId, setSelectedWeatherId] = useState<number | null>(null); // null = Auto por região (SUNNY_LA / SUNNY_SF / SUNNY_VEGAS / SUNNY_COUNTRYSIDE / SUNNY_DESERT)
  const [activeTimecycInfo, setActiveTimecycInfo] = useState<{
    zone: TimecycZone;
    weatherId: number;
    weatherName: string;
  }>({ zone: "LA", weatherId: 1, weatherName: "SUNNY_LA" });
  const [hideLods, setHideLods] = useState(true);
  const [wireframe, setWireframe] = useState(false);
  const [useModLoaderModels, setUseModLoaderModels] = useState(true);
  const useModLoaderModelsRef = useRef(true);
  useModLoaderModelsRef.current = useModLoaderModels;
  // Textures can come from ModLoader or from the original game independently of the models
  // (mods often conflict on terrain textures).
  const [useModLoaderTextures, setUseModLoaderTextures] = useState(true);
  const useModLoaderTexturesRef = useRef(true);
  useModLoaderTexturesRef.current = useModLoaderTextures;
  const wireframeRef = useRef(false);
  wireframeRef.current = wireframe;
  // "Posicionar com o mouse": model following the cursor over the map until a click places it.
  const [placingModel, setPlacingModel] = useState<CatalogModel | null>(null);
  const placingModelRef = useRef<CatalogModel | null>(null);
  placingModelRef.current = placingModel;
  // Semi-transparent preview shown while placing or using "Mover para o clique".
  const ghostRootRef = useRef<THREE.Group | null>(null);
  const ghostRef = useRef<THREE.Object3D | null>(null);
  const ghostMaterialsRef = useRef<THREE.Material[]>([]);
  /** Last surface placement computed under the cursor (GTA coordinates). */
  const ghostPlacementRef = useRef<{ pos: [number, number, number]; over: string | null } | null>(null);
  const [showCollisions, setShowCollisions] = useState(false);
  const [loadingCollisions, setLoadingCollisions] = useState(false);
  const [brushMode, setBrushMode] = useState(false);
  const [objectPickerTarget, setObjectPickerTarget] = useState<"add" | "brush">("add");
  const [brushSpec, setBrushSpec] = useState<BrushObjectSpec>(BRUSH_PRESETS[0]!);
  const [brushSpacing, setBrushSpacing] = useState<number>(6);
  const [brushRandomRot, setBrushRandomRot] = useState<boolean>(true);
  const [brushCount, setBrushCount] = useState<number>(0);
  const [meshProgress, setMeshProgress] = useState<{ loaded: number; total: number }>({
    loaded: 0,
    total: 0,
  });

  // IDE editor form state for selected instance
  const [ideForm, setIdeForm] = useState({
    txdName: "",
    drawDistance: "250",
    flags: "0",
    timeOn: "",
    timeOff: "",
  });

  // Three.js Refs
  const containerRef = useRef<HTMLDivElement | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const threeSceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const orbitRef = useRef<OrbitControls | null>(null);
  const transformRef = useRef<TransformControls | null>(null);
  const studioLightsRef = useRef<THREE.Group | null>(null);
  const mapRootRef = useRef<THREE.Group | null>(null);
  // ENEX layer: its marker group (raycast on click) and its click handler.
  const enexRootRef = useRef<THREE.Group | null>(null);
  const enexClickRef = useRef<EnexClickHandler | null>(null);
  const colOverlayGroupRef = useRef<THREE.Group | null>(null);
  const colModelCacheRef = useRef<Map<string, ColModel | null>>(new Map());
  const colDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const selectionBoxRef = useRef<THREE.BoxHelper | null>(null);

  const brushModeRef = useRef(false);
  const brushSpecRef = useRef<BrushObjectSpec>(BRUSH_PRESETS[0]!);
  const brushSpacingRef = useRef<number>(6);
  const brushRandomRotRef = useRef<boolean>(true);
  const activeTargetIplKeyRef = useRef<string>("");
  const brushPaintingRef = useRef<boolean>(false);
  const brushLastGtaPosRef = useRef<[number, number, number] | null>(null);
  const brushUndoSavedRef = useRef<boolean>(false);

  const instanceObjectsRef = useRef<Map<number, THREE.Group>>(new Map());
  const prototypeCacheRef = useRef<Map<string, THREE.Group>>(new Map());
  const prototypeDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const instancesRef = useRef<MapInstance[]>([]);
  const undoStackRef = useRef<MapInstance[][]>([]);
  const redoStackRef = useRef<MapInstance[][]>([]);
  const selectedUidRef = useRef<number | null>(null);
  const moveToClickModeRef = useRef(false);
  const notifyRef = useRef(notify);
  const showObjectPickerRef = useRef(false);
  const catalogByIdRef = useRef<Map<number, CatalogModel>>(new Map());
  const catalogByNameRef = useRef<Map<string, CatalogModel>>(new Map());

  useEffect(() => {
    const byId = new Map<number, CatalogModel>();
    const byName = new Map<string, CatalogModel>();
    if (catalog?.models) {
      for (const m of catalog.models) {
        byId.set(m.id, m);
        byName.set(m.model_name.toLowerCase(), m);
      }
    }
    catalogByIdRef.current = byId;
    catalogByNameRef.current = byName;
  }, [catalog]);
  const keysPressedRef = useRef<Set<string>>(new Set());
  const shiftHeldRef = useRef(false);
  const isActiveRef = useRef(isActive);
  const uidCounterRef = useRef(1_000_000);

  // Live TimeCyc refs for 60fps sky dome & camera-based regional weather switching
  const timecycDataRef = useRef<TimecycData | null>(null);
  const timeHoursRef = useRef<number>(6.0);
  const selectedWeatherIdRef = useRef<number | null>(null);
  const loadedZonesRef = useRef<TimecycZone[]>([]);
  const zoneBoundsRef = useRef<RegionBounds2D[]>([]);
  const timecycSnapRef = useRef<boolean>(true);

  instancesRef.current = instances;
  undoStackRef.current = undoStack;
  redoStackRef.current = redoStack;
  selectedUidRef.current = selectedUid;
  moveToClickModeRef.current = moveToClickMode;
  brushModeRef.current = brushMode;
  brushSpecRef.current = brushSpec;
  brushSpacingRef.current = brushSpacing;
  brushRandomRotRef.current = brushRandomRot;
  activeTargetIplKeyRef.current = activeTargetIplKey;
  notifyRef.current = notify;
  showObjectPickerRef.current = showObjectPicker;
  isActiveRef.current = isActive;
  timecycDataRef.current = timecycData;
  timeHoursRef.current = timeHours;
  selectedWeatherIdRef.current = selectedWeatherId;

  // Release any held fly keys when switching away from the Map Editor tab
  useEffect(() => {
    if (!isActive) {
      keysPressedRef.current.clear();
      shiftHeldRef.current = false;
      setShiftHeld(false);
      setMoveToClickMode(false);
    }
  }, [isActive]);

  // Cancel "Mover para o clique" automatically if selection is cleared
  useEffect(() => {
    if (selectedUid === null && moveToClickMode) {
      setMoveToClickMode(false);
    }
  }, [selectedUid, moveToClickMode]);

  // Fetch available IPL / IDE files + GTA timecyc.dat whenever the global GTA folder changes
  useEffect(() => {
    mapApi
      .listFiles()
      .then((res) => {
        setFilesCatalog(res);
      })
      .catch(() => setFilesCatalog(null));

    mapApi
      .getTimecyc()
      .then((tc) => {
        setTimecycData(tc);
        timecycSnapRef.current = true;
      })
      .catch(() => {});
  }, [catalog?.root_dir, catalog?.ide_files_loaded, catalog?.ipl_files_indexed]);

  // Keep loaded region 2D bounds updated for automatic camera-based TimeCyc region detection
  useEffect(() => {
    const { zones, bounds } = buildLoadedZoneBounds(loadedSources, instances);
    loadedZonesRef.current = zones;
    zoneBoundsRef.current = bounds;
    if (zones.length === 1) {
      timecycSnapRef.current = true;
    }
  }, [loadedSources, instances]);

  // Selected instance helper
  const selectedInstance = useMemo(
    () => instances.find((i) => i.uid === selectedUid) ?? null,
    [instances, selectedUid],
  );

  // Sync IDE edit form whenever selection changes
  useEffect(() => {
    if (!selectedInstance) return;
    setIdeForm({
      txdName: selectedInstance.txd_name || "",
      drawDistance: String(selectedInstance.draw_distance ?? 250),
      flags: String(selectedInstance.flags ?? 0),
      timeOn: selectedInstance.time_on !== null ? String(selectedInstance.time_on) : "",
      timeOff: selectedInstance.time_off !== null ? String(selectedInstance.time_off) : "",
    });
  }, [selectedInstance?.uid]);

  const cloneSnapshot = useCallback(
    (snapshot: MapInstance[]): MapInstance[] =>
      snapshot.map((it) => ({
        ...it,
        pos: [it.pos[0], it.pos[1], it.pos[2]] as [number, number, number],
        rot: [it.rot[0], it.rot[1], it.rot[2], it.rot[3]] as [
          number,
          number,
          number,
          number,
        ],
      })),
    [],
  );

  const pushUndo = useCallback(
    (snapshot: MapInstance[]) => {
      const cloned = cloneSnapshot(snapshot);
      setUndoStack((prev) => [...prev.slice(-49), cloned]);
      setRedoStack([]);
    },
    [cloneSnapshot],
  );

  const markDirty = useCallback((sourceKey: string) => {
    setDirtyIplKeys((prev) => new Set(prev).add(sourceKey));
  }, []);

  const markDiffSourcesDirty = useCallback(
    (before: MapInstance[], after: MapInstance[]) => {
      const changed = new Set<string>();
      const byUid = new Map<number, MapInstance>();
      for (const it of before) byUid.set(it.uid, it);
      for (const it of after) {
        const old = byUid.get(it.uid);
        if (
          !old ||
          old.pos[0] !== it.pos[0] ||
          old.pos[1] !== it.pos[1] ||
          old.pos[2] !== it.pos[2] ||
          old.rot[0] !== it.rot[0] ||
          old.rot[1] !== it.rot[1] ||
          old.rot[2] !== it.rot[2] ||
          old.rot[3] !== it.rot[3] ||
          old.interior !== it.interior ||
          old.lod !== it.lod
        ) {
          changed.add(it.source_key);
        }
        byUid.delete(it.uid);
      }
      for (const removed of byUid.values()) {
        changed.add(removed.source_key);
      }
      if (changed.size > 0) {
        setDirtyIplKeys((prev) => {
          const next = new Set(prev);
          for (const k of changed) next.add(k);
          return next;
        });
      }
    },
    [],
  );

  const handleUndo = useCallback(() => {
    const stack = undoStackRef.current;
    if (stack.length === 0) return;
    const prev = stack[stack.length - 1];
    const current = cloneSnapshot(instancesRef.current);
    const nextUndo = stack.slice(0, -1);
    const nextRedo = [...redoStackRef.current.slice(-49), current];
    undoStackRef.current = nextUndo;
    redoStackRef.current = nextRedo;
    setUndoStack(nextUndo);
    setRedoStack(nextRedo);
    setInstances(prev);
    markDiffSourcesDirty(current, prev);
    if (
      selectedUidRef.current !== null &&
      !prev.some((i) => i.uid === selectedUidRef.current)
    ) {
      setSelectedUid(null);
    }
  }, [cloneSnapshot, markDiffSourcesDirty]);

  const handleRedo = useCallback(() => {
    const stack = redoStackRef.current;
    if (stack.length === 0) return;
    const next = stack[stack.length - 1];
    const current = cloneSnapshot(instancesRef.current);
    const nextRedo = stack.slice(0, -1);
    const nextUndo = [...undoStackRef.current.slice(-49), current];
    redoStackRef.current = nextRedo;
    undoStackRef.current = nextUndo;
    setRedoStack(nextRedo);
    setUndoStack(nextUndo);
    setInstances(next);
    markDiffSourcesDirty(current, next);
    if (
      selectedUidRef.current !== null &&
      !next.some((i) => i.uid === selectedUidRef.current)
    ) {
      setSelectedUid(null);
    }
  }, [cloneSnapshot, markDiffSourcesDirty]);

  // Fly camera to a specific GTA position
  const focusCameraOnGtaPos = useCallback((pos: [number, number, number], dist = 35) => {
    const cam = cameraRef.current;
    const orbit = orbitRef.current;
    if (!cam || !orbit) return;
    // GTA (x, y, z) -> Three.js Y-up (x, z, -y)
    const target = new THREE.Vector3(pos[0], pos[2], -pos[1]);
    orbit.target.copy(target);
    cam.position.set(target.x + dist * 0.75, target.y + dist * 0.55, target.z + dist * 0.75);
    orbit.update();
  }, []);

  // Sync TransformControls gizmo & BoxHelper with currently selected object
  const attachGizmoToSelection = useCallback((uid: number | null) => {
    const tc = transformRef.current;
    const box = selectionBoxRef.current;
    if (!tc) return;
    if (uid === null) {
      tc.detach();
      if (box) box.visible = false;
      return;
    }
    const obj = instanceObjectsRef.current.get(uid);
    if (obj) {
      tc.attach(obj);
      if (box) {
        box.setFromObject(obj);
        box.visible = true;
      }
    } else {
      tc.detach();
      if (box) box.visible = false;
    }
  }, []);

  // Initialize Three.js WebGL2 engine + OrbitControls + TransformControls + Raycaster + WASD Fly-Cam
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      powerPreference: "high-performance",
    });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(el.clientWidth || 800, el.clientHeight || 600);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    el.innerHTML = "";
    el.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const scene = new THREE.Scene();
    const initialSky = new THREE.Color().setRGB(156 / 255, 202 / 255, 236 / 255, THREE.SRGBColorSpace);
    scene.background = initialSky.clone();
    const fog = new THREE.Fog(initialSky.clone(), 280, 1400);
    scene.fog = fog;
    threeSceneRef.current = scene;

    // Authentic GTA TimeCyc Sky Dome (SkyTop -> SkyBottom gradient + Sun Core/Corona)
    const skyDome = createGtaSkyDome();
    scene.add(skyDome.mesh);

    const camera = new THREE.PerspectiveCamera(
      55,
      (el.clientWidth || 800) / Math.max(1, el.clientHeight || 600),
      0.5,
      3500,
    );
    camera.position.set(120, 80, 120);
    cameraRef.current = camera;

    const orbit = new OrbitControls(camera, renderer.domElement);
    orbit.enableDamping = true;
    orbit.dampingFactor = 0.08;
    orbit.maxDistance = 2000;
    orbitRef.current = orbit;

    const tc = new TransformControls(camera, renderer.domElement);
    tc.setSize(0.85);
    tc.addEventListener("dragging-changed", (ev) => {
      orbit.enabled = !ev.value;
      if (ev.value) {
        // Snapshot for Undo when user starts dragging the gizmo
        pushUndo(instancesRef.current);
      }
    });
    tc.addEventListener("objectChange", () => {
      const uid = selectedUidRef.current;
      if (uid === null) return;
      const obj = instanceObjectsRef.current.get(uid);
      if (!obj) return;
      if (tc.getMode() === "rotate" && shiftHeldRef.current) {
        const euler = new THREE.Euler().setFromQuaternion(obj.quaternion, "XYZ");
        const snapRad = (rad: number) =>
          THREE.MathUtils.degToRad(Math.round(THREE.MathUtils.radToDeg(rad) / 15) * 15);
        euler.set(snapRad(euler.x), snapRad(euler.y), snapRad(euler.z), "XYZ");
        obj.quaternion.setFromEuler(euler).normalize();
      }
      if (selectionBoxRef.current) {
        selectionBoxRef.current.setFromObject(obj);
      }
      const nextPos: [number, number, number] = [
        obj.position.x,
        obj.position.y,
        obj.position.z,
      ];
      const nextRot = threeQuatToIpl(obj.quaternion);
      setInstances((prev) =>
        prev.map((it) => {
          if (it.uid !== uid) return it;
          markDirty(it.source_key);
          return { ...it, pos: nextPos, rot: nextRot };
        }),
      );
    });
    scene.add(tc.getHelper());
    transformRef.current = tc;

    // Lighting rig
    const lights = new THREE.Group();
    const hemi = new THREE.HemisphereLight(0xdbeafe, 0x3f3f46, 1.0);
    const sun = new THREE.DirectionalLight(0xfffbeb, 1.35);
    sun.position.set(250, 400, 200);
    const fill = new THREE.DirectionalLight(0x93c5fd, 0.45);
    fill.position.set(-200, 150, -180);
    lights.add(hemi, sun, fill);
    scene.add(lights);
    studioLightsRef.current = lights;

    // GTA Z-up -> Three.js Y-up root
    const mapRoot = new THREE.Group();
    mapRoot.rotation.x = -Math.PI / 2;
    scene.add(mapRoot);
    mapRootRef.current = mapRoot;
    // Same GTA Z-up frame as mapRoot, but outside it so raycasts never hit the placement preview.
    const ghostRoot = new THREE.Group();
    ghostRoot.rotation.x = -Math.PI / 2;
    scene.add(ghostRoot);
    ghostRootRef.current = ghostRoot;

    // Dedicated .col collision wireframe overlay (same GTA Z-up transform, outside mapRoot so raycaster ignores it)
    const colOverlay = new THREE.Group();
    colOverlay.rotation.x = -Math.PI / 2;
    colOverlay.visible = false;
    scene.add(colOverlay);
    colOverlayGroupRef.current = colOverlay;

    // Selection bounding box helper
    const selBox = new THREE.BoxHelper(new THREE.Object3D(), 0xf59e0b);
    selBox.visible = false;
    scene.add(selBox);
    selectionBoxRef.current = selBox;

    // Raycasting selection on short left-click
    const raycaster = new THREE.Raycaster();
    let downX = 0;
    let downY = 0;
    // Track Shift reliably across pointer & keyboard events (for 15° rotation snap + turbo fly)
    const updateShift = (held: boolean) => {
      if (shiftHeldRef.current !== held) {
        shiftHeldRef.current = held;
        setShiftHeld(held);
      }
    };

    const tryPaintBrushAt = (clientX: number, clientY: number) => {
      const targetKey =
        activeTargetIplKeyRef.current ||
        instancesRef.current[0]?.source_key ||
        "";
      if (!targetKey) {
        notifyRef.current("err", "Carregue pelo menos um arquivo .ipl antes de usar o Pincel de Objetos.");
        return;
      }
      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(
        ((clientX - rect.left) / rect.width) * 2 - 1,
        -((clientY - rect.top) / rect.height) * 2 + 1,
      );
      raycaster.setFromCamera(ndc, camera);
      const hits = raycaster.intersectObjects(mapRoot.children, true);
      if (hits.length === 0) return;
      const topHit = hits[0]!;
      const gx = topHit.point.x;
      const gy = -topHit.point.z;
      const gz = topHit.point.y;

      // Enforce minimum spacing while dragging
      const last = brushLastGtaPosRef.current;
      if (last) {
        const dist = Math.hypot(gx - last[0], gy - last[1], gz - last[2]);
        if (dist < brushSpacingRef.current) return;
      }

      if (!brushUndoSavedRef.current) {
        pushUndo(instancesRef.current);
        brushUndoSavedRef.current = true;
      }
      brushLastGtaPosRef.current = [gx, gy, gz];

      const spec = brushSpecRef.current;
      const ideEntry =
        catalogByIdRef.current.get(spec.id) ??
        catalogByNameRef.current.get(spec.name.toLowerCase()) ??
        null;
      const resolvedTxd = spec.txdName || ideEntry?.txd_name || spec.name;
      const yaw = brushRandomRotRef.current ? Math.random() * Math.PI * 2 : 0;
      const q = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), yaw);
      const rot = threeQuatToIpl(q);
      const newUid = uidCounterRef.current++;
      const newInst: MapInstance = {
        uid: newUid,
        source_key: targetKey,
        id: ideEntry?.id ?? spec.id,
        model_name: ideEntry?.model_name ?? spec.name,
        txd_name: resolvedTxd,
        interior: 0,
        pos: [gx, gy, gz],
        rot,
        lod: -1,
        source_ide: spec.sourceIde ?? ideEntry?.source_ide ?? null,
        draw_distance: spec.drawDistance ?? ideEntry?.draw_distance ?? 250,
        flags: spec.flags ?? ideEntry?.flags ?? 0,
        time_on: spec.timeOn ?? ideEntry?.time_on ?? null,
        time_off: spec.timeOff ?? ideEntry?.time_off ?? null,
      };
      markDirty(targetKey);
      setInstances((prev) => [...prev, newInst]);
      setBrushCount((c) => c + 1);
    };

    // Move the placement preview to the map surface under the cursor; the object's bottom rests on
    // the hit point and its pivot keeps the same offset as on the real object.
    const shownChain = (o: THREE.Object3D | null): boolean => !o || (o.visible && shownChain(o.parent));
    const placeGhostAt = (clientX: number, clientY: number) => {
      const ghost = ghostRef.current;
      const ghostRoot = ghostRootRef.current;
      if (!ghost || !ghostRoot) {
        ghostPlacementRef.current = null;
        return;
      }
      const rect = renderer.domElement.getBoundingClientRect();
      raycaster.setFromCamera(
        new THREE.Vector2(((clientX - rect.left) / rect.width) * 2 - 1, -((clientY - rect.top) / rect.height) * 2 + 1),
        camera,
      );
      const movingObj =
        moveToClickModeRef.current && selectedUidRef.current !== null
          ? instanceObjectsRef.current.get(selectedUidRef.current)
          : undefined;
      const targets = mapRoot.children.filter((c) => c !== movingObj && c.visible);
      const hit = raycaster.intersectObjects(targets, true).find((h) => shownChain(h.object));
      if (!hit) {
        ghost.visible = false;
        ghostPlacementRef.current = null;
        return;
      }
      let owner: THREE.Object3D | null = hit.object;
      while (owner && owner.parent !== mapRoot) owner = owner.parent;
      const over = (owner?.userData?.modelName as string | undefined) ?? null;
      ghost.visible = true;
      ghost.position.set(hit.point.x, -hit.point.z, hit.point.y);
      const box = meshBounds(ghost);
      let pos: [number, number, number] = [hit.point.x, -hit.point.z, hit.point.y];
      if (!box.isEmpty()) {
        const pivot = ghost.getWorldPosition(new THREE.Vector3());
        const center = box.getCenter(new THREE.Vector3());
        pos = [
          hit.point.x + (pivot.x - center.x),
          -(hit.point.z + (pivot.z - center.z)),
          hit.point.y + (pivot.y - box.min.y),
        ];
      }
      ghost.position.set(pos[0], pos[1], pos[2]);
      ghostPlacementRef.current = { pos, over };
    };
    let lastGhostTs = 0;

    const onPointerDown = (e: PointerEvent) => {
      updateShift(e.shiftKey);
      if (e.button === 0) {
        downX = e.clientX;
        downY = e.clientY;
        if (brushModeRef.current && !tc.dragging) {
          brushPaintingRef.current = true;
          brushLastGtaPosRef.current = null;
          brushUndoSavedRef.current = false;
          tryPaintBrushAt(e.clientX, e.clientY);
        }
      }
    };
    const onPointerMove = (e: PointerEvent) => {
      updateShift(e.shiftKey);
      if (brushModeRef.current && brushPaintingRef.current) {
        tryPaintBrushAt(e.clientX, e.clientY);
      }
      if ((placingModelRef.current || moveToClickModeRef.current) && e.buttons === 0) {
        const now = performance.now();
        if (now - lastGhostTs > 30) {
          lastGhostTs = now;
          placeGhostAt(e.clientX, e.clientY);
        }
      }
    };
    const onPointerUp = (e: PointerEvent) => {
      updateShift(e.shiftKey);
      if (brushPaintingRef.current) {
        brushPaintingRef.current = false;
        brushLastGtaPosRef.current = null;
        brushUndoSavedRef.current = false;
        return;
      }
      if (e.button !== 0 || tc.dragging) return;
      if (Math.hypot(e.clientX - downX, e.clientY - downY) > 5) return;
      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1,
      );
      raycaster.setFromCamera(ndc, camera);

      // ENEX markers and ENEX click actions (place / create) come first.
      const enexClick = enexClickRef.current;
      if (enexClick && !placingModelRef.current && !moveToClickModeRef.current) {
        const enexRoot = enexRootRef.current;
        const enexHit =
          enexRoot && enexRoot.visible
            ? raycaster.intersectObjects(enexRoot.children, true).find((h) => typeof h.object.userData?.enexUid === "number")
            : undefined;
        const surf = raycaster
          .intersectObjects(mapRoot.children.filter((c) => c.visible), true)
          .find((h) => shownChain(h.object));
        const point: [number, number, number] | null = surf ? [surf.point.x, -surf.point.z, surf.point.y] : null;
        // Interior of the clicked map object (from its IPL line).
        let owner: THREE.Object3D | null = surf?.object ?? null;
        while (owner && owner.parent !== mapRoot) owner = owner.parent;
        const ownerUid = owner?.userData?.uid as number | undefined;
        const surfInterior =
          ownerUid !== undefined ? (instancesRef.current.find((i) => i.uid === ownerUid)?.interior ?? null) : null;
        if (
          enexClick(
            point,
            enexHit ? (enexHit.object.userData.enexUid as number) : null,
            surfInterior,
            enexHit?.object.userData.enexPart as "enter" | "exit" | undefined,
          )
        )
          return;
      }

      // "Posicionar com o mouse": drop the new object where the preview is.
      if (placingModelRef.current) {
        placeGhostAt(e.clientX, e.clientY);
        const pl = ghostPlacementRef.current;
        if (!pl) {
          notifyRef.current("err", "Clique sobre uma superfície ou objeto do mapa para colocar.");
          return;
        }
        placeModelAtRef.current(pl.pos, pl.over, e.shiftKey);
        return;
      }

      // "Mover para o clique": move selected object to clicked surface point & snap Z bottom onto it
      if (moveToClickModeRef.current && selectedUidRef.current !== null) {
        const uid = selectedUidRef.current;
        const inst = instancesRef.current.find((i) => i.uid === uid);
        const selectedObj = instanceObjectsRef.current.get(uid);
        if (!inst) {
          setMoveToClickMode(false);
          return;
        }
        // Same placement the preview showed under the cursor.
        placeGhostAt(e.clientX, e.clientY);
        const shown = ghostRef.current ? ghostPlacementRef.current : null;
        if (shown) {
          pushUndo(instancesRef.current);
          markDirty(inst.source_key);
          setInstances((prev) => prev.map((it) => (it.uid === uid ? { ...it, pos: shown.pos } : it)));
          setMoveToClickMode(false);
          notifyRef.current(
            "ok",
            `Movido para o clique (${shown.pos[0].toFixed(2)}, ${shown.pos[1].toFixed(2)}, Z = ${shown.pos[2].toFixed(3)}${shown.over ? ` sobre ${shown.over}` : ""})`,
          );
          return;
        }
        raycaster.setFromCamera(ndc, camera);
        const targets: THREE.Object3D[] = [];
        for (const child of mapRoot.children) {
          if (child !== selectedObj && child.visible) {
            targets.push(child);
          }
        }
        const hits = raycaster.intersectObjects(targets, true);
        if (hits.length === 0) {
          notifyRef.current(
            "err",
            "Clique sobre uma superfície ou objeto do mapa para posicionar.",
          );
          return;
        }
        const topHit = hits[0];
        let hitCur: THREE.Object3D | null = topHit.object;
        while (hitCur && hitCur.parent !== mapRoot) hitCur = hitCur.parent;
        const hitModelName = (hitCur?.userData?.modelName as string) ?? null;

        let newX = topHit.point.x;
        let newY = -topHit.point.z;
        let newZ = topHit.point.y;
        if (selectedObj) {
          const objBox = meshBounds(selectedObj);
          if (!objBox.isEmpty()) {
            const worldPivot = new THREE.Vector3();
            selectedObj.getWorldPosition(worldPivot);
            const center = objBox.getCenter(new THREE.Vector3());
            const pivotOffsetX = worldPivot.x - center.x;
            const pivotOffsetZ = worldPivot.z - center.z;
            const pivotAboveBottom = worldPivot.y - objBox.min.y;
            newX = topHit.point.x + pivotOffsetX;
            newY = -(topHit.point.z + pivotOffsetZ);
            newZ = topHit.point.y + pivotAboveBottom;
          }
        }

        pushUndo(instancesRef.current);
        markDirty(inst.source_key);
        setInstances((prev) =>
          prev.map((it) =>
            it.uid === uid ? { ...it, pos: [newX, newY, newZ] } : it,
          ),
        );
        setMoveToClickMode(false);
        notifyRef.current(
          "ok",
          `Movido para o clique (${newX.toFixed(2)}, ${newY.toFixed(2)}, Z = ${newZ.toFixed(3)}${hitModelName ? ` sobre ${hitModelName}` : ""})`,
        );
        return;
      }

      const hits = raycaster.intersectObjects(mapRoot.children, true);
      for (const h of hits) {
        let cur: THREE.Object3D | null = h.object;
        while (cur && cur.parent !== mapRoot) {
          cur = cur.parent;
        }
        if (cur && typeof cur.userData?.uid === "number") {
          setSelectedUid(cur.userData.uid as number);
          return;
        }
      }
    };
    renderer.domElement.addEventListener("pointerdown", onPointerDown);
    renderer.domElement.addEventListener("pointermove", onPointerMove);
    renderer.domElement.addEventListener("pointerup", onPointerUp);

    // WASD Fly-Cam, Gizmo & Undo/Redo keyboard listener
    const onKeyDown = (e: KeyboardEvent) => {
      if (!isActiveRef.current) return;
      if (e.key === "Escape" && placingModelRef.current) {
        e.preventDefault();
        setPlacingModel(null);
        notifyRef.current("ok", "Posicionamento cancelado.");
        return;
      }
      if (e.key === "Escape" && (moveToClickModeRef.current || brushModeRef.current)) {
        e.preventDefault();
        if (moveToClickModeRef.current) {
          setMoveToClickMode(false);
          notifyRef.current("ok", 'Modo "Mover para o clique" cancelado.');
        }
        if (brushModeRef.current) {
          setBrushMode(false);
          notifyRef.current("ok", 'Modo "Pincel de Objetos" desativado.');
        }
        return;
      }
      if (e.key === "Shift" || e.shiftKey) updateShift(true);
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (showObjectPickerRef.current) return;

      const k = e.key.toLowerCase();
      if (e.ctrlKey || e.metaKey) {
        if (!e.shiftKey && k === "z") {
          e.preventDefault();
          handleUndo();
          return;
        }
        if (k === "y" || (e.shiftKey && k === "z")) {
          e.preventDefault();
          handleRedo();
          return;
        }
        return;
      }

      keysPressedRef.current.add(k);
      if (k === "g") setGizmoMode("translate");
      else if (k === "r") setGizmoMode("rotate");
      else if (k === "f" && selectedUidRef.current !== null) {
        const found = instancesRef.current.find(
          (i) => i.uid === selectedUidRef.current,
        );
        if (found) focusCameraOnGtaPos(found.pos, 32);
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.key === "Shift" || !e.shiftKey) updateShift(e.shiftKey);
      keysPressedRef.current.delete(e.key.toLowerCase());
    };
    const onBlur = () => {
      keysPressedRef.current.clear();
      updateShift(false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);

    // Animation, Fly-Cam & Live TimeCyc Sky/Region loop
    const fwd = new THREE.Vector3();
    const right = new THREE.Vector3();
    const moveDelta = new THREE.Vector3();
    const curSkyTop = new THREE.Color().setRGB(52 / 255, 108 / 255, 192 / 255, THREE.SRGBColorSpace);
    const curSkyBot = new THREE.Color().setRGB(198 / 255, 178 / 255, 162 / 255, THREE.SRGBColorSpace);
    const curAmbient = new THREE.Color().setRGB(72 / 255, 68 / 255, 76 / 255, THREE.SRGBColorSpace);
    const curDirect = new THREE.Color().setRGB(190 / 255, 165 / 255, 140 / 255, THREE.SRGBColorSpace);
    const curSunCore = new THREE.Color().setRGB(255 / 255, 225 / 255, 165 / 255, THREE.SRGBColorSpace);
    const curSunCorona = new THREE.Color().setRGB(255 / 255, 170 / 255, 95 / 255, THREE.SRGBColorSpace);
    const curSunDir = new THREE.Vector3(0.8, 0.2, -0.35).normalize();
    // Studio base lighting colors (keep objects crisp & clearly visible even at 00:00 while tinting with TimeCyc)
    const studioSkyBase = new THREE.Color(0xdce8ff);
    const studioGroundBase = new THREE.Color(0x6e7688);
    const studioSunBase = new THREE.Color(0xfff6e5);
    const studioMoonBase = new THREE.Color(0xb8d0ff);
    const studioFillBase = new THREE.Color(0x9ec5fe);
    const tmpTint = new THREE.Color();
    let curSunVis = 1.0;
    let curFogNear = 280;
    let curFogFar = 1400;
    let lastZone: TimecycZone | null = null;
    let lastWeatherName = "";
    let lastTs = performance.now();
    let rafId = 0;

    const animate = (now: number) => {
      rafId = requestAnimationFrame(animate);
      if (!isActiveRef.current) {
        lastTs = now;
        return;
      }
      const dt = Math.min(0.08, (now - lastTs) / 1000);
      lastTs = now;

      const keys = keysPressedRef.current;
      if (
        keys.has("w") ||
        keys.has("s") ||
        keys.has("a") ||
        keys.has("d") ||
        keys.has("q") ||
        keys.has("e")
      ) {
        const speed = keys.has("shift") ? 180 : 55;
        camera.getWorldDirection(fwd);
        right.crossVectors(fwd, camera.up).normalize();
        moveDelta.set(0, 0, 0);
        if (keys.has("w")) moveDelta.add(fwd);
        if (keys.has("s")) moveDelta.sub(fwd);
        if (keys.has("d")) moveDelta.add(right);
        if (keys.has("a")) moveDelta.sub(right);
        if (keys.has("e")) moveDelta.y += 1;
        if (keys.has("q")) moveDelta.y -= 1;
        if (moveDelta.lengthSq() > 0) {
          moveDelta.normalize().multiplyScalar(speed * dt);
          camera.position.add(moveDelta);
          orbit.target.add(moveDelta);
        }
      }

      orbit.update();

      // Keep GTA TimeCyc Sky Dome centered on the camera & evaluate active region/hour
      skyDome.mesh.position.copy(camera.position);
      const tcData = timecycDataRef.current;
      if (tcData && tcData.weathers.length > 0) {
        // Camera GTA (x, y) from Three.js (x, y, z) -> GTA (x, -z)
        const camGtaX = camera.position.x;
        const camGtaY = -camera.position.z;
        const activeZone = resolveActiveTimecycZone(
          camGtaX,
          camGtaY,
          loadedZonesRef.current,
          zoneBoundsRef.current,
        );
        const weather = pickTimecycWeather(
          tcData,
          activeZone,
          "sunny",
          selectedWeatherIdRef.current,
        );
        const target = evaluateTimecyc(tcData, weather, timeHoursRef.current);

        // Snap immediately when user scrubs time/weather or first loads; smoothly cross-fade when flying between regions
        const blend = timecycSnapRef.current ? 1.0 : Math.min(1.0, dt * 4.5);
        timecycSnapRef.current = false;

        curSkyTop.lerp(target.skyTop, blend);
        curSkyBot.lerp(target.skyBottom, blend);
        curAmbient.lerp(target.ambient, blend);
        curDirect.lerp(target.directLight, blend);
        curSunCore.lerp(target.sunCore, blend);
        curSunCorona.lerp(target.sunCorona, blend);
        curSunDir.lerp(target.sunDirection, blend).normalize();
        curSunVis += (target.sunVisibility - curSunVis) * blend;
        curFogNear += (target.fogNear - curFogNear) * blend;
        curFogFar += (target.fogFar - curFogFar) * blend;

        skyDome.uniforms.uSkyTop.value.copy(curSkyTop);
        skyDome.uniforms.uSkyBottom.value.copy(curSkyBot);
        skyDome.uniforms.uSunCore.value.copy(curSunCore);
        skyDome.uniforms.uSunCorona.value.copy(curSunCorona);
        skyDome.uniforms.uSunDir.value.copy(curSunDir);
        skyDome.uniforms.uSunVis.value = curSunVis;

        if (scene.background instanceof THREE.Color) {
          scene.background.copy(curSkyBot);
        }
        fog.color.copy(curSkyBot);
        fog.near = curFogNear;
        fog.far = curFogFar;

        // Drive Studio lights with TimeCyc mood while keeping a comfortable brightness floor at night
        tmpTint.copy(curSkyTop).lerp(curSkyBot, 0.45);
        hemi.color.copy(studioSkyBase).lerp(tmpTint, 0.35);
        hemi.groundColor.copy(studioGroundBase).lerp(curAmbient, 0.35);
        hemi.intensity = 1.15 + curSunVis * 0.25;

        tmpTint.copy(curDirect).lerp(curSunCore, 0.3);
        sun.color
          .copy(studioMoonBase)
          .lerp(studioSunBase, curSunVis)
          .lerp(tmpTint, 0.28 * curSunVis + 0.12);
        sun.intensity = 0.95 + curSunVis * 0.55 * Math.min(1.3, target.dirMult);
        sun.position.set(
          camera.position.x + curSunDir.x * 500,
          camera.position.y + Math.max(160, curSunDir.y * 500),
          camera.position.z + curSunDir.z * 500,
        );

        fill.color.copy(studioFillBase).lerp(curSkyBot, 0.25);
        fill.intensity = 0.55;

        if (activeZone !== lastZone || weather.name !== lastWeatherName) {
          lastZone = activeZone;
          lastWeatherName = weather.name;
          setActiveTimecycInfo({
            zone: activeZone,
            weatherId: weather.id,
            weatherName: weather.name,
          });
        }
      }

      renderer.render(scene, camera);
    };
    rafId = requestAnimationFrame(animate);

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
      renderer.domElement.removeEventListener("pointerdown", onPointerDown);
      renderer.domElement.removeEventListener("pointermove", onPointerMove);
      renderer.domElement.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
      skyDome.dispose();
      tc.dispose();
      orbit.dispose();
      renderer.dispose();
      for (const d of prototypeDisposablesRef.current) d.dispose();
      prototypeDisposablesRef.current = [];
      prototypeCacheRef.current.clear();
    };
  }, [focusCameraOnGtaPos, handleRedo, handleUndo, markDirty, pushUndo]);

  // Update Gizmo mode & Lighting sky
  useEffect(() => {
    if (transformRef.current) {
      transformRef.current.setMode(gizmoMode);
    }
  }, [gizmoMode]);

  useEffect(() => {
    if (studioLightsRef.current) {
      studioLightsRef.current.visible = lightingMode === "studio";
    }
  }, [lightingMode]);

  // Attach Gizmo when selectedUid changes
  useEffect(() => {
    attachGizmoToSelection(selectedUid);
  }, [selectedUid, attachGizmoToSelection]);

  // Temporarily disable & hide the 3D Gizmo while "Mover para o clique" or "Pincel de Objetos" is active
  useEffect(() => {
    const tc = transformRef.current;
    if (tc) {
      const blocked = moveToClickMode || brushMode || placingModel !== null;
      tc.enabled = !blocked;
      tc.getHelper().visible = !blocked;
    }
    const orbit = orbitRef.current;
    if (orbit) {
      // In Brush mode, left-drag paints objects; right-drag / scroll still pan & zoom
      orbit.enableRotate = !brushMode;
    }
  }, [moveToClickMode, brushMode, placingModel]);

  // Load & render .col collision wireframe overlay over visible map instances when toggled ON
  useEffect(() => {
    const colGroup = colOverlayGroupRef.current;
    if (!colGroup) return;
    colGroup.visible = showCollisions;
    if (!showCollisions || instances.length === 0) return;

    let cancelled = false;

    const syncCollisions = async () => {
      const visibleInsts = instances.filter(
        (inst) => !hideLods || !inst.model_name.toLowerCase().startsWith("lod")
      );
      const missingNames = Array.from(
        new Set(
          visibleInsts
            .map((i) => i.model_name.toLowerCase())
            .filter((n) => !colModelCacheRef.current.has(n))
        )
      );

      if (missingNames.length > 0) {
        setLoadingCollisions(true);
        try {
          const fetched = await mapApi.getModelCollisions(missingNames);
          if (cancelled) return;
          for (const n of missingNames) {
            colModelCacheRef.current.set(n, fetched[n] ?? null);
          }
        } catch (e) {
          if (!cancelled) notifyRef.current("err", `Falha ao carregar colisões .col: ${e}`);
          return;
        } finally {
          if (!cancelled) setLoadingCollisions(false);
        }
      }

      if (cancelled || !colOverlayGroupRef.current) return;
      const grp = colOverlayGroupRef.current;
      while (grp.children.length > 0) {
        grp.remove(grp.children[0]!);
      }
      for (const d of colDisposablesRef.current) d.dispose();
      colDisposablesRef.current = [];

      // Cap rendered collision meshes to keep 60fps smooth on huge multi-IPL regions
      let builtCount = 0;
      for (const inst of visibleInsts) {
        if (builtCount >= 600) break;
        const col = colModelCacheRef.current.get(inst.model_name.toLowerCase());
        if (!col) continue;
        const { group: colNode, disposables } = buildColSceneGraph(col, {
          showMesh: true,
          showShadowMesh: false,
          showSpheres: true,
          showBoxes: true,
          showBounds: false,
          opacity: 0.42,
        });
        colDisposablesRef.current.push(...disposables);
        colNode.position.set(inst.pos[0], inst.pos[1], inst.pos[2]);
        colNode.quaternion.copy(iplQuatToThree(inst.rot));
        grp.add(colNode);
        builtCount++;
      }
    };

    void syncCollisions();
    return () => {
      cancelled = true;
    };
  }, [showCollisions, instances, hideLods]);

  // Helper: populate a map instance container Group with its cached 3D prototype (or lightweight placeholder)
  const placeholderGeomRef = useRef<THREE.BoxGeometry | null>(null);
  const placeholderMatRef = useRef<THREE.MeshBasicMaterial | null>(null);

  const resolveProtoKey = useCallback((modelName: string, txdName?: string | null, modelId?: number) => {
    const mLow = modelName.toLowerCase();
    const ideFallback =
      (modelId !== undefined ? catalogByIdRef.current.get(modelId) : undefined) ??
      catalogByNameRef.current.get(mLow);
    const tLow = (txdName || ideFallback?.txd_name || modelName).toLowerCase();
    return { protoKey: `${mLow}|${tLow}`, modelKey: mLow, txdKey: tLow };
  }, []);

  /**
   * DFF + textures of a model the way the game would load it: with "Modelos"/"Texturas" set to
   * ModLoader, a ModLoader .dff/.txd (loose or inside a mod .img) replaces the IMG one, and models
   * that exist only in ModLoader are found there.
   */
  const loadModelBundle = useCallback(async (modelKey: string, txdKey: string) => {
    const mlModels = useModLoaderModelsRef.current;
    const mlTextures = useModLoaderTexturesRef.current;
    if (mlModels || mlTextures) {
      const overrides = await regionApi.listModLoaderOverrides(modelKey, txdKey).catch(() => []);
      // The .dff and the .txd may come from different mods (each list is winner-first by priority):
      // pick each independently, like the game does, and only for the sources the user chose.
      const dffPath = mlModels ? (overrides.find((o) => o.dff_path)?.dff_path ?? null) : null;
      const txdPath = mlTextures ? (overrides.find((o) => o.txd_path)?.txd_path ?? null) : null;
      if (dffPath || txdPath) {
        return regionApi.getModelPreviewHd({
          modelName: modelKey,
          txdName: txdKey,
          dffFilePath: dffPath,
          txdFilePath: txdPath,
        });
      }
    }
    try {
      return await regionApi.getModelPreview(modelKey, txdKey);
    } catch (imgErr) {
      // Model missing from the game IMGs: it only exists in ModLoader.
      if (!mlModels) throw imgErr;
      return regionApi.getModelPreviewHd({ modelName: modelKey, txdName: txdKey, assetSource: "modloader" });
    }
  }, []);

  /** Build (or reuse) the cached prototype of a model; null when its DFF cannot be found. */
  const ensurePrototype = useCallback(
    async (protoKey: string, modelKey: string, txdKey: string): Promise<THREE.Group | null> => {
      const cached = prototypeCacheRef.current.get(protoKey);
      if (cached) return cached;
      try {
        const bundle = await loadModelBundle(modelKey, txdKey);
        const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
          lightingMode: lightingModeRef.current,
          nightBlend: 0.88,
          wireframe: wireframeRef.current,
          backfaceCulling: false,
          show2dfx: lightingModeRef.current === "gta_night",
          hiddenAtomics: new Set(),
        });
        prototypeCacheRef.current.set(protoKey, built.root);
        prototypeDisposablesRef.current.push(...built.disposables);
        return built.root;
      } catch {
        return null;
      }
    },
    [loadModelBundle]
  );

  const applyPrototypeToGroup = useCallback(
    (holder: THREE.Group, protoKey: string) => {
      while (holder.children.length > 0) {
        holder.remove(holder.children[0]);
      }
      const proto = prototypeCacheRef.current.get(protoKey);
      if (proto) {
        holder.add(proto.clone(true));
      } else {
        if (!placeholderGeomRef.current) {
          placeholderGeomRef.current = new THREE.BoxGeometry(2.5, 2.5, 2.5);
        }
        if (!placeholderMatRef.current) {
          placeholderMatRef.current = new THREE.MeshBasicMaterial({
            color: 0xf59e0b,
            wireframe: true,
            transparent: true,
            opacity: 0.45,
          });
        }
        holder.add(
          new THREE.Mesh(placeholderGeomRef.current, placeholderMatRef.current),
        );
      }
    },
    [],
  );

  // Placement preview: a semi-transparent copy of the object being placed (new object) or moved
  // ("Mover para o clique"), hidden until the cursor is over the map.
  useEffect(() => {
    const root = ghostRootRef.current;
    if (!root) return;
    let cancelled = false;
    const clear = () => {
      ghostRef.current?.traverse((o) => {
        if (o.userData?.ghostOutline) (o as THREE.LineSegments).geometry.dispose();
      });
      if (ghostRef.current) root.remove(ghostRef.current);
      ghostRef.current = null;
      ghostPlacementRef.current = null;
      for (const m of ghostMaterialsRef.current) m.dispose();
      ghostMaterialsRef.current = [];
    };
    const show = (source: THREE.Object3D) => {
      const wasVisible = ghostRef.current?.visible ?? false;
      const wasPos = ghostRef.current?.position.clone();
      clear();
      const ghost = source.clone(true);
      ghost.userData = {};
      ghost.traverse((o) => {
        const mesh = o as THREE.Mesh;
        if (!mesh.isMesh) return;
        const make = (m: THREE.Material) => {
          const c = m.clone();
          c.transparent = true;
          c.opacity = Math.min(c.opacity, 1) * 0.5;
          c.depthWrite = false;
          // Light blue tint so the preview reads as a preview even on dark models.
          if (c instanceof THREE.MeshStandardMaterial) {
            c.emissive = new THREE.Color(0x38bdf8);
            c.emissiveIntensity = 0.45;
          } else if (c instanceof THREE.MeshBasicMaterial) {
            c.color = c.color.clone().lerp(new THREE.Color(0x7dd3fc), 0.45);
          }
          c.needsUpdate = true;
          ghostMaterialsRef.current.push(c);
          return c;
        };
        mesh.material = Array.isArray(mesh.material) ? mesh.material.map(make) : make(mesh.material);
        mesh.renderOrder = 10;
      });
      // Outline of the preview's bounds, measured in the object's own frame.
      const keepPos = ghost.position.clone();
      const keepQuat = ghost.quaternion.clone();
      const keepScale = ghost.scale.clone();
      ghost.position.set(0, 0, 0);
      ghost.quaternion.identity();
      ghost.scale.set(1, 1, 1);
      const local = meshBounds(ghost);
      ghost.position.copy(keepPos);
      ghost.quaternion.copy(keepQuat);
      ghost.scale.copy(keepScale);
      if (!local.isEmpty()) {
        const size = local.getSize(new THREE.Vector3());
        const center = local.getCenter(new THREE.Vector3());
        const edgesMat = new THREE.LineBasicMaterial({ color: 0x38bdf8, transparent: true, opacity: 0.9, depthTest: false });
        ghostMaterialsRef.current.push(edgesMat);
        const edges = new THREE.LineSegments(
          new THREE.EdgesGeometry(new THREE.BoxGeometry(size.x, size.y, size.z)),
          edgesMat,
        );
        edges.position.copy(center);
        edges.renderOrder = 11;
        edges.userData.ghostOutline = true;
        ghost.add(edges);
      }
      ghost.visible = wasVisible;
      if (wasPos) ghost.position.copy(wasPos);
      root.add(ghost);
      ghostRef.current = ghost;
    };

    if (placingModel) {
      const { protoKey, modelKey, txdKey } = resolveProtoKey(
        placingModel.model_name,
        placingModel.txd_name,
        placingModel.id,
      );
      const holder = new THREE.Group();
      applyPrototypeToGroup(holder, protoKey); // real model if cached, wire box otherwise
      show(holder);
      if (!prototypeCacheRef.current.has(protoKey)) {
        void ensurePrototype(protoKey, modelKey, txdKey).then((proto) => {
          if (cancelled || !proto) return;
          const real = new THREE.Group();
          real.add(proto.clone(true));
          show(real);
        });
      }
    } else if (moveToClickMode && selectedUid !== null) {
      const obj = instanceObjectsRef.current.get(selectedUid);
      if (obj) show(obj);
    } else {
      clear();
    }
    return () => {
      cancelled = true;
      clear();
    };
  }, [placingModel, moveToClickMode, selectedUid, resolveProtoKey, applyPrototypeToGroup, ensurePrototype]);

  // Sync instances array -> Three.js mapRoot objects + trigger progressive prototype loading
  useEffect(() => {
    const mapRoot = mapRootRef.current;
    if (!mapRoot) return;

    const existing = instanceObjectsRef.current;
    const wantedUids = new Set(instances.map((i) => i.uid));

    // Remove deleted instances
    for (const [uid, obj] of existing.entries()) {
      if (!wantedUids.has(uid)) {
        if (selectedUidRef.current === uid) {
          transformRef.current?.detach();
          if (selectionBoxRef.current) selectionBoxRef.current.visible = false;
        }
        mapRoot.remove(obj);
        existing.delete(uid);
      }
    }

    // Add or update active instances
    const uniqueNeeded = new Map<string, { modelKey: string; txdKey: string }>(); // protoKey -> {modelKey, txdKey}
    for (const inst of instances) {
      const isLodObj = inst.model_name.toLowerCase().startsWith("lod");
      const { protoKey, modelKey, txdKey } = resolveProtoKey(inst.model_name, inst.txd_name, inst.id);
      let obj = existing.get(inst.uid);
      if (!obj) {
        obj = new THREE.Group();
        obj.userData = { uid: inst.uid, modelName: inst.model_name, protoKey };
        applyPrototypeToGroup(obj, protoKey);
        mapRoot.add(obj);
        existing.set(inst.uid, obj);
      } else if (obj.userData?.protoKey !== protoKey) {
        obj.userData.protoKey = protoKey;
        obj.userData.modelName = inst.model_name;
        applyPrototypeToGroup(obj, protoKey);
      }
      obj.visible = !(hideLods && isLodObj);
      obj.position.set(inst.pos[0], inst.pos[1], inst.pos[2]);
      obj.quaternion.copy(iplQuatToThree(inst.rot));

      if (!(hideLods && isLodObj)) {
        if (!prototypeCacheRef.current.has(protoKey) && !uniqueNeeded.has(protoKey)) {
          uniqueNeeded.set(protoKey, { modelKey, txdKey });
        }
      }
    }

    // Re-sync gizmo & selection box
    if (selectedUidRef.current !== null) {
      attachGizmoToSelection(selectedUidRef.current);
    }

    // Progressively fetch & build missing unique DFF+TXD prototypes (4 concurrent workers)
    if (uniqueNeeded.size === 0) return;
    let cancelled = false;
    const jobs = Array.from(uniqueNeeded.entries());
    const total = jobs.length;
    let done = 0;
    setMeshProgress({ loaded: 0, total });

    let cursor = 0;
    const worker = async () => {
      while (!cancelled && cursor < jobs.length) {
        const idx = cursor++;
        const [protoKey, { modelKey, txdKey }] = jobs[idx]!;
        try {
          const bundle = await loadModelBundle(modelKey, txdKey);
          if (cancelled) return;
          const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
            lightingMode,
            nightBlend: 0.88,
            wireframe,
            backfaceCulling: false,
            show2dfx: lightingMode === "gta_night",
            hiddenAtomics: new Set(),
          });
          prototypeCacheRef.current.set(protoKey, built.root);
          prototypeDisposablesRef.current.push(...built.disposables);

          // Upgrade every map instance using this exact model+txd prototype immediately
          for (const obj of instanceObjectsRef.current.values()) {
            if (obj.userData?.protoKey === protoKey) {
              applyPrototypeToGroup(obj, protoKey);
            }
          }
          if (selectedUidRef.current !== null) {
            attachGizmoToSelection(selectedUidRef.current);
          }
        } catch {
          // Keep placeholder if DFF isn't in IMGs
        } finally {
          done++;
          if (!cancelled) setMeshProgress({ loaded: done, total });
        }
      }
    };

    Promise.all([worker(), worker(), worker(), worker()]).catch(() => {});

    return () => {
      cancelled = true;
    };
  }, [
    instances,
    hideLods,
    lightingMode,
    wireframe,
    resolveProtoKey,
    applyPrototypeToGroup,
    attachGizmoToSelection,
    loadModelBundle,
  ]);

  // Rebuild prototypes cleanly when lightingMode or wireframe changes
  const renderStyleKey = `${lightingMode}|${wireframe}|${useModLoaderModels}|${useModLoaderTextures}`;
  const prevStyleRef = useRef(renderStyleKey);
  useEffect(() => {
    if (prevStyleRef.current === renderStyleKey) return;
    prevStyleRef.current = renderStyleKey;
    for (const d of prototypeDisposablesRef.current) d.dispose();
    prototypeDisposablesRef.current = [];
    prototypeCacheRef.current.clear();
    // Force re-trigger of prototype loader on existing instances
    setInstances((prev) => [...prev]);
  }, [renderStyleKey]);

  // Group actual timecyc.dat weathers by region for the Weather dropdown
  const weathersByZone = useMemo(() => {
    const order = ["LA", "SF", "LV", "Country", "Desert", "Other"] as const;
    const labels: Record<string, string> = {
      LA: "Los Santos (LA)",
      SF: "San Fierro (SF)",
      LV: "Las Venturas (LV)",
      Country: "Countryside",
      Desert: "Deserto",
      Other: "Outros / Especiais",
    };
    const grouped: Array<{ zone: string; label: string; items: Array<{ id: number; name: string }> }> = [];
    const list = timecycData?.weathers ?? [];
    for (const z of order) {
      const items = list.filter((w) => w.zone === z).map((w) => ({ id: w.id, name: w.name }));
      if (items.length > 0) {
        grouped.push({ zone: z, label: labels[z] ?? z, items });
      }
    }
    const extra = list
      .filter((w) => !(order as readonly string[]).includes(w.zone))
      .map((w) => ({ id: w.id, name: w.name }));
    if (extra.length > 0) {
      grouped.push({ zone: "Custom", label: "Extras", items: extra });
    }
    return grouped;
  }, [timecycData]);

  // Group available IPL files by Macro Zone -> Region
  const iplsByRegion = useMemo(() => {
    const map = new Map<string, { macroZone: string; sources: MapIplSource[] }>();
    if (!filesCatalog) return map;
    const q = fileQuery.trim().toLowerCase();
    for (const src of filesCatalog.ipl_sources) {
      if (
        q &&
        !src.region.toLowerCase().includes(q) &&
        !src.label.toLowerCase().includes(q) &&
        !src.macro_zone.toLowerCase().includes(q)
      ) {
        continue;
      }
      const existing = map.get(src.region);
      if (existing) {
        existing.sources.push(src);
      } else {
        map.set(src.region, { macroZone: src.macro_zone, sources: [src] });
      }
    }
    return map;
  }, [filesCatalog, fileQuery]);

  // Unload the entire map scene, clear selection/history, free 3D GPU prototypes, and return to IPL/IDE list
  const handleUnloadMap = () => {
    if (
      dirtyIplKeys.size > 0 &&
      !window.confirm(
        `Existem ${dirtyIplKeys.size} arquivo(s) .ipl com alterações não salvas. Deseja descarregar o mapa e descartar essas alterações?`,
      )
    ) {
      return;
    }
    transformRef.current?.detach();
    if (selectionBoxRef.current) selectionBoxRef.current.visible = false;
    setLoadedSources([]);
    setCheckedIplKeys(new Set());
    setActiveTargetIplKey("");
    setInstances([]);
    setUndoStack([]);
    setRedoStack([]);
    setDirtyIplKeys(new Set());
    setSelectedUid(null);
    setMeshProgress({ loaded: 0, total: 0 });
    setLeftTab("files");
    for (const d of prototypeDisposablesRef.current) d.dispose();
    prototypeDisposablesRef.current = [];
    prototypeCacheRef.current.clear();
    timecycSnapRef.current = true;
    notify("ok", "Mapa descarregado (cena 3D limpa e memória liberada).");
  };

  // Load checked IPLs into the 3D Map Editor
  /** Add a ModLoader .ipl to what is already loaded and reload the scene. */
  const handleLoadModLoaderIpl = (file: ModLoaderAssetFile) => {
    const src: MapIplSource = {
      key: `FILE::${file.abs_path}`,
      label: `modloader/${file.rel_path}`,
      region: "ModLoader",
      macro_zone: "ModLoader",
      is_binary: false,
      file_path: file.abs_path,
      img_path: null,
      entry_name: null,
    };
    const merged = [...loadedSources.filter((s) => s.key !== src.key), src];
    void handleLoadSelectedIpls(undefined, merged);
  };

  const handleLoadSelectedIpls = async (
    overrideKeys?: Set<string>,
    explicitSources?: MapIplSource[]
  ) => {
    if (!filesCatalog && !explicitSources) return;
    const keys = overrideKeys ?? checkedIplKeys;
    const selectedSources =
      explicitSources ?? (filesCatalog?.ipl_sources ?? []).filter((s) => keys.has(s.key));
    if (selectedSources.length === 0) {
      notify("err", "Marque pelo menos um arquivo .ipl para carregar no mapa.");
      return;
    }
    setLoadingIpls(true);
    try {
      const loaded = await mapApi.loadIpls(selectedSources);
      setLoadedSources(selectedSources);
      setActiveTargetIplKey(selectedSources[0].key);
      setInstances(loaded);
      setUndoStack([]);
      setRedoStack([]);
      setDirtyIplKeys(new Set());
      setSelectedUid(null);
      setLeftTab("instances");

      // Center camera on the centroid of loaded non-LOD instances
      const nonLod = loaded.filter((m) => !m.model_name.toLowerCase().startsWith("lod"));
      const pool = nonLod.length > 0 ? nonLod : loaded;
      if (pool.length > 0) {
        let sx = 0,
          sy = 0,
          sz = 0;
        for (const m of pool) {
          sx += m.pos[0];
          sy += m.pos[1];
          sz += m.pos[2];
        }
        focusCameraOnGtaPos([sx / pool.length, sy / pool.length, sz / pool.length], 110);
      }

      notify(
        "ok",
        `Carregado(s) ${selectedSources.length} IPL(s): ${loaded.length.toLocaleString()} objetos na cena 3D`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingIpls(false);
    }
  };

  // Add a picked object from the Regiões 3D Picker right in front of the camera (or select it for the Object Brush!)
  /** New map instance of `model` at a GTA position (shared by both add modes). */
  const addInstanceAt = (model: CatalogModel, targetKey: string, pos: [number, number, number]) => {
    uidCounterRef.current += 1;
    const newInst: MapInstance = {
      uid: uidCounterRef.current,
      source_key: targetKey,
      id: model.id,
      model_name: model.model_name,
      txd_name: model.txd_name,
      interior: 0,
      pos,
      rot: [0, 0, 0, 1],
      lod: -1,
      source_ide: model.source_ide,
      draw_distance: model.draw_distance,
      flags: model.flags,
      time_on: model.time_on,
      time_off: model.time_off,
    };
    pushUndo(instancesRef.current);
    setInstances((prev) => [...prev, newInst]);
    markDirty(targetKey);
    setSelectedUid(newInst.uid);
    setGizmoMode("translate");
    return newInst;
  };

  // Called from the 3D click handler (inside the Three.js effect) with the latest state.
  const placeModelAtRef = useRef<(pos: [number, number, number], over: string | null, keepPlacing: boolean) => void>(
    () => {}
  );
  placeModelAtRef.current = (pos, over, keepPlacing) => {
    const model = placingModelRef.current;
    const targetKey = activeTargetIplKey || loadedSources[0]?.key;
    if (!model || !targetKey) {
      setPlacingModel(null);
      return;
    }
    addInstanceAt(model, targetKey, pos);
    if (!keepPlacing) setPlacingModel(null);
    notify(
      "ok",
      `Colocado #${model.id} (${model.model_name})${over ? ` sobre ${over}` : ""} em (${pos[0].toFixed(2)}, ${pos[1].toFixed(2)}, Z = ${pos[2].toFixed(3)})${keepPlacing ? " — Shift: continue clicando para colocar mais" : ""}`,
    );
  };

  const handleAddPickedObject = (model: CatalogModel, placement: "camera" | "mouse" = "camera") => {
    setShowObjectPicker(false);
    if (placement === "mouse" && objectPickerTarget === "add") {
      if (!(activeTargetIplKey || loadedSources[0]?.key)) {
        notify("err", "Carregue primeiro pelo menos um arquivo .ipl para receber o novo objeto.");
        return;
      }
      setMoveToClickMode(false);
      setBrushMode(false);
      setPlacingModel(model);
      notify(
        "ok",
        `Mova o mouse sobre o mapa: #${model.id} (${model.model_name}) segue o cursor encostando no objeto embaixo dele. Clique para colocar (Shift+clique coloca vários, ESC cancela).`,
      );
      return;
    }
    if (objectPickerTarget === "brush") {
      setBrushSpec({
        id: model.id,
        name: model.model_name,
        label: `📦 ${model.model_name}`,
        txdName: model.txd_name,
        sourceIde: model.source_ide,
        drawDistance: model.draw_distance,
        flags: model.flags,
        timeOn: model.time_on,
        timeOff: model.time_off,
      });
      setBrushMode(true);
      notify(
        "ok",
        `Pincel configurado para #${model.id} (${model.model_name} · TXD: ${model.txd_name})! Clique/arraste no chão para pintar.`,
      );
      return;
    }

    const targetKey = activeTargetIplKey || loadedSources[0]?.key;
    if (!targetKey) {
      notify(
        "err",
        "Carregue primeiro pelo menos um arquivo .ipl na aba Arquivos para receber o novo objeto.",
      );
      return;
    }

    // Place object 18 meters in front of the current camera in GTA Z-up coordinates
    let pos: [number, number, number] = [0, 0, 15];
    if (cameraRef.current) {
      const dir = new THREE.Vector3();
      cameraRef.current.getWorldDirection(dir);
      const pThree = cameraRef.current.position.clone().addScaledVector(dir, 18);
      // Three.js (x, y, z) -> GTA (x, -z, y)
      pos = [pThree.x, -pThree.z, pThree.y];
    }

    addInstanceAt(model, targetKey, pos);
    notify(
      "ok",
      `Adicionado #${model.id} (${model.model_name}) na frente da câmera — arraste no Gizmo e clique em Salvar IPL!`,
    );
  };

  const handleDuplicateSelected = () => {
    if (!selectedInstance) return;
    uidCounterRef.current += 1;
    const copy: MapInstance = {
      ...selectedInstance,
      uid: uidCounterRef.current,
      pos: [
        selectedInstance.pos[0] + 2.0,
        selectedInstance.pos[1],
        selectedInstance.pos[2],
      ],
    };
    pushUndo(instances);
    setInstances((prev) => [...prev, copy]);
    markDirty(copy.source_key);
    setSelectedUid(copy.uid);
    notify("ok", `Duplicado ${copy.model_name}`);
  };

  const handleDeleteSelected = () => {
    if (!selectedInstance) return;
    pushUndo(instances);
    markDirty(selectedInstance.source_key);
    setInstances((prev) => prev.filter((i) => i.uid !== selectedInstance.uid));
    setSelectedUid(null);
    notify("ok", `Removido ${selectedInstance.model_name} do IPL`);
  };

  // Save all modified IPLs back to disk / IMG
  const handleSaveDirtyIpls = async () => {
    if (dirtyIplKeys.size === 0) return;
    setSavingIpls(true);
    try {
      const msgs: string[] = [];
      for (const key of dirtyIplKeys) {
        const src = loadedSources.find((s) => s.key === key);
        if (!src) continue;
        const subset = instances.filter((i) => i.source_key === key);
        const msg = await mapApi.saveIpl(src, subset);
        msgs.push(msg);
      }
      setDirtyIplKeys(new Set());
      notify("ok", msgs.join(" · "));
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingIpls(false);
    }
  };

  // Save dirty (or all loaded) IPLs into modloader/gta-studio/... without editing original game files
  const handleSaveIplsToModLoader = async () => {
    const keysToSave =
      dirtyIplKeys.size > 0
        ? Array.from(dirtyIplKeys)
        : loadedSources.map((s) => s.key);
    if (keysToSave.length === 0) return;
    setSavingIpls(true);
    try {
      const savedFiles: string[] = [];
      let lastResult: ModLoaderSaveResult | null = null;
      for (const key of keysToSave) {
        const src = loadedSources.find((s) => s.key === key);
        if (!src) continue;
        const subset = instances.filter((i) => i.source_key === key);
        const res = await modloaderApi.saveMapIpl(src, subset);
        savedFiles.push(...res.saved_files);
        lastResult = res;
      }
      if (lastResult) {
        setDirtyIplKeys(new Set());
        onModLoaderSaved({
          ...lastResult,
          saved_files: savedFiles,
          summary:
            savedFiles.length === 1
              ? lastResult.summary
              : `${savedFiles.length} arquivo(s) IPL salvos no ModLoader (modloader/gta-studio/)`,
        });
      }
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingIpls(false);
    }
  };

  // Save edited IDE definition for the selected model
  const handleSaveIdeDefinition = async () => {
    if (!selectedInstance || !selectedInstance.source_ide) {
      notify("err", "Este objeto não possui arquivo .ide de origem identificado.");
      return;
    }
    setSavingIde(true);
    try {
      const dd = Number(ideForm.drawDistance) || 250;
      const fl = Number(ideForm.flags) || 0;
      const tOn = ideForm.timeOn.trim() ? Number(ideForm.timeOn) : null;
      const tOff = ideForm.timeOff.trim() ? Number(ideForm.timeOff) : null;
      const updatedCat = await mapApi.updateIdeModel({
        ideRelPath: selectedInstance.source_ide,
        modelId: selectedInstance.id,
        modelName: selectedInstance.model_name,
        txdName: ideForm.txdName.trim() || selectedInstance.txd_name,
        drawDistance: dd,
        flags: fl,
        timeOn: tOn,
        timeOff: tOff,
      });
      onCatalogChange(updatedCat);
      setInstances((prev) =>
        prev.map((m) =>
          m.id === selectedInstance.id
            ? {
                ...m,
                txd_name: ideForm.txdName.trim() || m.txd_name,
                draw_distance: dd,
                flags: fl,
                time_on: tOn,
                time_off: tOff,
              }
            : m,
        ),
      );
      notify(
        "ok",
        `Definição #${selectedInstance.id} salva em ${selectedInstance.source_ide} (backup .bak garantido)!`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingIde(false);
    }
  };

  // Save edited IDE definition into modloader/gta-studio/<ideRelPath> without touching original game IDE
  const handleSaveIdeToModLoader = async () => {
    if (!selectedInstance || !selectedInstance.source_ide) {
      notify("err", "Este objeto não possui arquivo .ide de origem identificado.");
      return;
    }
    setSavingIde(true);
    try {
      const dd = Number(ideForm.drawDistance) || 250;
      const fl = Number(ideForm.flags) || 0;
      const tOn = ideForm.timeOn.trim() ? Number(ideForm.timeOn) : null;
      const tOff = ideForm.timeOff.trim() ? Number(ideForm.timeOff) : null;
      const res = await modloaderApi.saveMapIde({
        ideRelPath: selectedInstance.source_ide,
        modelId: selectedInstance.id,
        modelName: selectedInstance.model_name,
        txdName: ideForm.txdName.trim() || selectedInstance.txd_name,
        drawDistance: dd,
        flags: fl,
        timeOn: tOn,
        timeOff: tOff,
      });
      setInstances((prev) =>
        prev.map((m) =>
          m.id === selectedInstance.id
            ? {
                ...m,
                txd_name: ideForm.txdName.trim() || m.txd_name,
                draw_distance: dd,
                flags: fl,
                time_on: tOn,
                time_off: tOff,
              }
            : m,
        ),
      );
      onModLoaderSaved(res);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingIde(false);
    }
  };

  // Update selected instance position/rotation/interior numerically
  const updateSelectedField = (patch: Partial<MapInstance>) => {
    if (!selectedInstance) return;
    pushUndo(instancesRef.current);
    markDirty(selectedInstance.source_key);
    setInstances((prev) =>
      prev.map((it) =>
        it.uid === selectedInstance.uid ? { ...it, ...patch } : it,
      ),
    );
  };

  // Snap selected object straight down in Z onto the top surface of the object/ground directly beneath it
  const handleSnapSelectedToGround = useCallback(() => {
    const inst = selectedInstance;
    const mapRoot = mapRootRef.current;
    if (!inst || !mapRoot) return;
    const obj = instanceObjectsRef.current.get(inst.uid);
    if (!obj) return;

    mapRoot.updateMatrixWorld(true);
    const objBox = new THREE.Box3().setFromObject(obj);
    if (objBox.isEmpty()) {
      notify("err", "Aguarde o modelo 3D carregar para alinhar ao chão.");
      return;
    }

    const worldPivot = new THREE.Vector3();
    obj.getWorldPosition(worldPivot);
    const pivotAboveBottom = worldPivot.y - objBox.min.y;

    const center = objBox.getCenter(new THREE.Vector3());
    const size = objBox.getSize(new THREE.Vector3());
    const rayStartY = objBox.min.y + Math.min(0.4, Math.max(0.05, size.y * 0.25));

    const targets: THREE.Object3D[] = [];
    for (const child of mapRoot.children) {
      if (child !== obj && child.visible) {
        targets.push(child);
      }
    }
    if (targets.length === 0) {
      notify("err", "Nenhum outro objeto visível na cena abaixo deste objeto.");
      return;
    }

    const sampleOffsets: Array<[number, number]> = [[0, 0]];
    const rx = Math.min(size.x * 0.35, 1.5);
    const rz = Math.min(size.z * 0.35, 1.5);
    if (rx > 0.1 || rz > 0.1) {
      sampleOffsets.push([-rx, -rz], [rx, -rz], [-rx, rz], [rx, rz]);
    }

    const raycaster = new THREE.Raycaster();
    const down = new THREE.Vector3(0, -1, 0);
    let bestGroundY: number | null = null;
    let hitModelName: string | null = null;

    for (const [ox, oz] of sampleOffsets) {
      raycaster.set(new THREE.Vector3(center.x + ox, rayStartY, center.z + oz), down);
      const hits = raycaster.intersectObjects(targets, true);
      if (hits.length > 0) {
        const topHit = hits[0];
        if (bestGroundY === null || topHit.point.y > bestGroundY) {
          bestGroundY = topHit.point.y;
          let cur: THREE.Object3D | null = topHit.object;
          while (cur && cur.parent !== mapRoot) cur = cur.parent;
          hitModelName = (cur?.userData?.modelName as string) ?? null;
        }
      }
    }

    if (bestGroundY === null) {
      notify("err", "Nenhum objeto ou chão encontrado diretamente abaixo deste objeto.");
      return;
    }

    const newZ = bestGroundY + pivotAboveBottom;
    pushUndo(instancesRef.current);
    markDirty(inst.source_key);
    setInstances((prev) =>
      prev.map((it) =>
        it.uid === inst.uid ? { ...it, pos: [it.pos[0], it.pos[1], newZ] } : it,
      ),
    );
    notify(
      "ok",
      `Encostado no chão (Z = ${newZ.toFixed(3)}${hitModelName ? ` sobre ${hitModelName}` : ""})`,
    );
  }, [selectedInstance, markDirty, pushUndo, notify]);

  const selectedEulerDeg = useMemo(() => {
    if (!selectedInstance) return [0, 0, 0] as [number, number, number];
    const q = iplQuatToThree(selectedInstance.rot);
    const e = new THREE.Euler().setFromQuaternion(q, "XYZ");
    return [
      THREE.MathUtils.radToDeg(e.x),
      THREE.MathUtils.radToDeg(e.y),
      THREE.MathUtils.radToDeg(e.z),
    ] as [number, number, number];
  }, [selectedInstance]);

  const setSelectedEulerDeg = (axis: 0 | 1 | 2, deg: number) => {
    const next = [...selectedEulerDeg] as [number, number, number];
    next[axis] = deg;
    const e = new THREE.Euler(
      THREE.MathUtils.degToRad(next[0]),
      THREE.MathUtils.degToRad(next[1]),
      THREE.MathUtils.degToRad(next[2]),
      "XYZ",
    );
    const q = new THREE.Quaternion().setFromEuler(e);
    updateSelectedField({ rot: threeQuatToIpl(q) });
  };

  /** Interior ids (other than 0, the open world) of the loaded objects, with object counts. */
  const sceneInteriors = useMemo(() => {
    const m = new Map<number, number>();
    for (const i of instances) if (i.interior !== 0) m.set(i.interior, (m.get(i.interior) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => a[0] - b[0]);
  }, [instances]);

  const filteredInstances = useMemo(() => {
    const q = instQuery.trim().toLowerCase();
    return instances
      .filter((i) => !(hideLods && i.model_name.toLowerCase().startsWith("lod")))
      .filter(
        (i) =>
          !q ||
          String(i.id).includes(q) ||
          i.model_name.toLowerCase().includes(q) ||
          i.txd_name.toLowerCase().includes(q),
      );
  }, [instances, instQuery, hideLods]);

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950">
      {/* Top Map Editor Ribbon */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/65 px-3 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-1.5">
          {!catalog?.root_dir ? (
            <button
              disabled={loadingGtaFolder}
              onClick={onPickGlobalGtaFolder}
              className="flex items-center gap-1.5 rounded-md bg-amber-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
            >
              <FolderSearch className="h-3.5 w-3.5" />
              Selecionar Pasta do GTA para Editar Mapa
            </button>
          ) : (
            <>
              <button
                onClick={() => {
                  setObjectPickerTarget("add");
                  setShowObjectPicker(true);
                }}
                disabled={loadedSources.length === 0}
                title="Abre o catálogo visual de Regiões 3D com miniaturas isométricas para adicionar um objeto ao mapa"
                className="flex items-center gap-1.5 rounded-md bg-emerald-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-emerald-400 disabled:opacity-35"
              >
                <Plus className="h-3.5 w-3.5" />
                Adicionar Objeto (Regiões 3D)
              </button>

              {loadedSources.length > 1 && (
                <select
                  value={activeTargetIplKey}
                  onChange={(e) => setActiveTargetIplKey(e.target.value)}
                  title="IPL de destino para novos objetos adicionados"
                  className="max-w-48 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1 text-[11px] font-mono text-emerald-300 outline-none focus:border-emerald-500"
                >
                  {loadedSources.map((s) => (
                    <option key={s.key} value={s.key}>
                      Destino: {s.label}
                    </option>
                  ))}
                </select>
              )}

              <button
                onClick={handleSaveDirtyIpls}
                disabled={dirtyIplKeys.size === 0 || savingIpls}
                className="flex items-center gap-1.5 rounded-md bg-amber-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-35"
              >
                <Save className="h-3.5 w-3.5" />
                {savingIpls
                  ? "Salvando..."
                  : `Salvar IPL${dirtyIplKeys.size > 0 ? ` (${dirtyIplKeys.size})*` : ""}`}
              </button>

              <button
                onClick={handleSaveIplsToModLoader}
                disabled={loadedSources.length === 0 || savingIpls}
                title="Salvar IPL(s) em modloader/gta-studio/ sem alterar arquivos originais do jogo (texto em data/maps/... e binário stream em maps-stream/)"
                className="flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-3 py-1.5 font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950 disabled:opacity-35"
              >
                <Package className="h-3.5 w-3.5" />
                {savingIpls
                  ? "Salvando..."
                  : `IPL → ModLoader${dirtyIplKeys.size > 0 ? ` (${dirtyIplKeys.size})*` : ""}`}
              </button>

              <button
                onClick={handleUndo}
                disabled={undoStack.length === 0}
                title="Desfazer (Ctrl+Z)"
                className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
              >
                <Undo2 className="h-3.5 w-3.5" />
                {undoStack.length > 0 && (
                  <span className="font-mono text-[10px] text-zinc-400">
                    {undoStack.length}
                  </span>
                )}
              </button>

              <button
                onClick={handleRedo}
                disabled={redoStack.length === 0}
                title="Refazer (Ctrl+Y ou Ctrl+Shift+Z)"
                className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
              >
                <Redo2 className="h-3.5 w-3.5" />
                {redoStack.length > 0 && (
                  <span className="font-mono text-[10px] text-zinc-400">
                    {redoStack.length}
                  </span>
                )}
              </button>

              {(loadedSources.length > 0 || instances.length > 0) && (
                <button
                  onClick={handleUnloadMap}
                  title="Descarregar o mapa atual, limpar a cena 3D e liberar memória"
                  className="flex items-center gap-1 rounded-md border border-rose-500/40 bg-rose-500/15 px-2.5 py-1.5 font-medium text-rose-200 hover:bg-rose-500 hover:text-zinc-950"
                >
                  <X className="h-3.5 w-3.5" />
                  Descarregar Mapa
                </button>
              )}
            </>
          )}
        </div>

        {/* Gizmo, LOD & Lighting Controls */}
        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5">
            <button
              onClick={() => setGizmoMode("translate")}
              title="Mover objeto no Gizmo 3D (Tecla G)"
              className={`flex items-center gap-1 rounded px-2 py-1 font-medium ${
                gizmoMode === "translate"
                  ? "bg-amber-500 text-zinc-950"
                  : "text-zinc-400 hover:text-zinc-100"
              }`}
            >
              <Move className="h-3 w-3" />
              Mover (G)
            </button>
            <button
              onClick={() => setGizmoMode("rotate")}
              title="Rotacionar objeto no Gizmo 3D (Tecla R — segure Shift para travar de 15° em 15°)"
              className={`flex items-center gap-1 rounded px-2 py-1 font-medium ${
                gizmoMode === "rotate"
                  ? "bg-amber-500 text-zinc-950"
                  : "text-zinc-400 hover:text-zinc-100"
              }`}
            >
              <RotateCw className="h-3 w-3" />
              Girar (R)
            </button>
          </div>

          {selectedInstance && (
            <button
              onClick={() => {
                setBrushMode(false);
                setMoveToClickMode((v) => !v);
              }}
              title="Clique em qualquer ponto do mapa para mover o objeto selecionado e grudar sua base (Z) em cima da superfície clicada (ESC para cancelar)"
              className={`flex items-center gap-1 rounded-md border px-2.5 py-1 font-semibold transition ${
                moveToClickMode
                  ? "border-emerald-400 bg-emerald-500 text-zinc-950 shadow-sm"
                  : "border-emerald-500/40 bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500 hover:text-zinc-950"
              }`}
            >
              <MousePointerClick className="h-3.5 w-3.5" />
              {moveToClickMode ? "Clique no mapa... (ESC)" : "Mover para o clique"}
            </button>
          )}

          <button
            onClick={() => {
              setMoveToClickMode(false);
              setBrushMode((v) => !v);
            }}
            disabled={instances.length === 0}
            title="Pincel de Objetos: clique ou arraste no chão do mapa para plantar árvores, postes, cones ou barreiras automaticamente (ESC para sair)"
            className={`flex items-center gap-1 rounded-md border px-2.5 py-1 font-semibold transition disabled:opacity-40 ${
              brushMode
                ? "border-purple-400 bg-purple-500 text-zinc-950 shadow-sm"
                : "border-purple-500/40 bg-purple-500/15 text-purple-300 hover:bg-purple-500 hover:text-zinc-950"
            }`}
          >
            <Paintbrush className="h-3.5 w-3.5" />
            {brushMode ? "Pincel Ativo (ESC)" : "Pincel de Objetos"}
          </button>

          {/* GTA TimeCyc Time-of-Day & Regional Weather Controls (default 06:00) */}
          <div className="flex items-center gap-1.5 rounded-md border border-sky-500/35 bg-sky-950/35 px-2 py-0.5">
            <Clock className="h-3.5 w-3.5 shrink-0 text-sky-400" />
            <span className="w-10 font-mono text-[11px] font-bold text-sky-200">
              {formatGtaTime(timeHours)}
            </span>
            <input
              type="range"
              min={0}
              max={23.75}
              step={0.25}
              value={timeHours}
              onChange={(e) => {
                timecycSnapRef.current = true;
                setTimeHours(parseFloat(e.target.value));
              }}
              title="Horário do TimeCyc (00:00 – 23:45)"
              className="w-56 cursor-pointer accent-sky-400"
            />
            <div className="flex items-center gap-0.5 text-[10px]">
              {([6, 12, 18, 0] as const).map((h) => (
                <button
                  key={h}
                  onClick={() => {
                    timecycSnapRef.current = true;
                    setTimeHours(h);
                  }}
                  title={`Definir horário para ${String(h).padStart(2, "0")}:00`}
                  className={`rounded px-1 py-0.5 font-mono transition ${
                    Math.abs(timeHours - h) < 0.2
                      ? "bg-sky-400 font-bold text-zinc-950"
                      : "text-sky-300/80 hover:bg-sky-500/20 hover:text-sky-100"
                  }`}
                >
                  {String(h).padStart(2, "0")}h
                </button>
              ))}
            </div>
            <div className="mx-0.5 h-3.5 w-px bg-sky-500/30" />
            <CloudSun className="h-3.5 w-3.5 shrink-0 text-amber-300" />
            <select
              value={selectedWeatherId === null ? "auto" : String(selectedWeatherId)}
              onChange={(e) => {
                timecycSnapRef.current = true;
                const val = e.target.value;
                setSelectedWeatherId(val === "auto" ? null : Number(val));
              }}
              title="Seletor de Weather do timecyc.dat (Auto usa o clima Sunny padrão de cada região: SUNNY_LA, SUNNY_SF, SUNNY_VEGAS, SUNNY_COUNTRYSIDE, SUNNY_DESERT)"
              className="max-w-52 rounded border border-sky-500/30 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-sky-100 outline-none focus:border-sky-400"
            >
              <option value="auto">
                Auto: {activeTimecycInfo.weatherName} ({activeTimecycInfo.zone})
              </option>
              {weathersByZone.map((grp) => (
                <optgroup key={grp.zone} label={grp.label}>
                  {grp.items.map((w) => (
                    <option key={w.id} value={String(w.id)}>
                      #{w.id} {w.name}
                    </option>
                  ))}
                </optgroup>
              ))}
            </select>
          </div>

          <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5">
            {(
              [
                ["studio", "Estúdio", Lightbulb],
                ["gta_day", "Dia", Sun],
                ["gta_night", "Noite", Moon],
              ] as const
            ).map(([m, label, Icon]) => (
              <button
                key={m}
                onClick={() => setLightingMode(m)}
                className={`flex items-center gap-1 rounded px-2 py-1 font-medium ${
                  lightingMode === m
                    ? "bg-amber-500 text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-100"
                }`}
              >
                <Icon className="h-3 w-3" />
                {label}
              </button>
            ))}
          </div>

          {/* Source of models / textures in the 3D scene: original game or ModLoader */}
          {(
            [
              ["Modelos", useModLoaderModels, setUseModLoaderModels, "DFF"],
              ["Texturas", useModLoaderTextures, setUseModLoaderTextures, "TXD"],
            ] as const
          ).map(([label, on, set, kind]) => (
            <div
              key={label}
              title={`${label} (${kind}) da cena 3D: do jogo original ou do ModLoader (respeita prioridades e mods ignorados do modloader.ini)`}
              className="flex items-center overflow-hidden rounded-md border border-zinc-800 text-[10px]"
            >
              <span className="bg-zinc-900 px-1.5 py-1 text-zinc-500">{label}</span>
              <button
                onClick={() => set(false)}
                className={`px-1.5 py-1 font-semibold ${!on ? "bg-amber-500 text-zinc-950" : "bg-zinc-900 text-zinc-400 hover:text-zinc-200"}`}
              >
                Jogo
              </button>
              <button
                onClick={() => set(true)}
                className={`px-1.5 py-1 font-semibold ${on ? "bg-amber-500 text-zinc-950" : "bg-zinc-900 text-zinc-400 hover:text-zinc-200"}`}
              >
                ModLoader
              </button>
            </div>
          ))}

          <button
            onClick={() => setHideLods((v) => !v)}
            title="Oculta objetos de baixa resolução (LOD*) para edição limpa"
            className={`flex items-center gap-1 rounded-md border px-2 py-1 font-medium ${
              hideLods
                ? "border-emerald-500/40 bg-emerald-500/15 text-emerald-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            {hideLods ? <EyeOff className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
            Ocultar LOD
          </button>

          <button
            onClick={() => setShowCollisions((v) => !v)}
            disabled={instances.length === 0}
            title="Exibe a malha de colisão (.col) real em wireframe verde sobreposta aos prédios e objetos do mapa"
            className={`flex items-center gap-1 rounded-md border px-2 py-1 font-medium transition disabled:opacity-40 ${
              showCollisions
                ? "border-emerald-400 bg-emerald-500/20 text-emerald-200"
                : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
            }`}
          >
            {loadingCollisions ? (
              <Loader2 className="h-3 w-3 animate-spin" />
            ) : (
              <Shield className="h-3 w-3" />
            )}
            Colisões .col
          </button>

          <button
            onClick={() => setWireframe((v) => !v)}
            className={`rounded-md border px-2 py-1 font-medium ${
              wireframe
                ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            Wire
          </button>
        </div>
      </div>

      {/* Main 3-Column Body */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left Sidebar: IPL/IDE Loader (MEd style) + Loaded Instances List */}
        <aside className="flex w-80 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/70">
          <div className="grid grid-cols-3 border-b border-zinc-800 text-[11px] font-semibold">
            <button
              onClick={() => setLeftTab("files")}
              className={`flex items-center justify-center gap-1 border-b-2 py-2 ${
                leftTab === "files"
                  ? "border-amber-500 text-amber-400"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
              title={`IPL / IDE do jogo (${filesCatalog?.ipl_sources.length ?? 0})`}
            >
              <FileCode2 className="h-3.5 w-3.5" />
              Jogo ({filesCatalog?.ipl_sources.length ?? 0})
            </button>
            <button
              onClick={() => setLeftTab("modloader")}
              className={`flex items-center justify-center gap-1 border-b-2 py-2 ${
                leftTab === "modloader"
                  ? "border-amber-500 text-amber-400"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
              title="TXD, DFF, IDE, IPL e COL das pastas do ModLoader"
            >
              <Package className="h-3.5 w-3.5" />
              ModLoader
            </button>
            <button
              onClick={() => setLeftTab("instances")}
              className={`flex items-center justify-center gap-1 border-b-2 py-2 ${
                leftTab === "instances"
                  ? "border-amber-500 text-amber-400"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Layers className="h-3.5 w-3.5" />
              Cena ({filteredInstances.length})
            </button>
          </div>

          {leftTab === "modloader" ? (
            <>
              <div className="border-b border-zinc-800 px-2.5 py-1.5 text-[10px] text-zinc-500">
                Cena 3D: modelos do {useModLoaderModels ? "ModLoader" : "jogo"}, texturas do{" "}
                {useModLoaderTextures ? "ModLoader" : "jogo"} — troque em "Modelos" / "Texturas" na barra
                acima.
              </div>
              <ModLoaderAssetBrowser
                rootDir={catalog?.root_dir ?? null}
                onLoadIpl={handleLoadModLoaderIpl}
                onOpenFile={onOpenModLoaderFile}
                notify={notify}
              />
            </>
          ) : leftTab === "files" ? (
            <>
              <div className="border-b border-zinc-800 p-2.5 space-y-2">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                  <input
                    value={fileQuery}
                    onChange={(e) => setFileQuery(e.target.value)}
                    placeholder="Filtrar região ou IPL (ex.: LAn, LAe, SFn)..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
                  />
                </div>
                <button
                  disabled={checkedIplKeys.size === 0 || loadingIpls}
                  onClick={() => handleLoadSelectedIpls()}
                  className="flex w-full items-center justify-center gap-1.5 rounded-md bg-amber-500 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-35"
                >
                  {loadingIpls ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <CheckSquare className="h-3.5 w-3.5" />
                  )}
                  Carregar {checkedIplKeys.size} IPL(s) na Cena 3D
                </button>
              </div>

              <div className="flex-1 overflow-y-auto p-2 space-y-1.5 text-xs">
                {!catalog?.root_dir ? (
                  <div className="p-4 text-center text-zinc-500 space-y-2">
                    <MapIcon className="mx-auto h-8 w-8 text-zinc-700" />
                    <p>
                      Selecione a <strong>Pasta do GTA</strong> no topo para listar todos os{" "}
                      <code>.ipl</code> (texto e binários <code>*_stream*.ipl</code>) e{" "}
                      <code>.ide</code> do jogo.
                    </p>
                  </div>
                ) : (
                  Array.from(iplsByRegion.entries()).map(([region, group]) => {
                    const total = group.sources.length;
                    const checkedCount = group.sources.filter((s) =>
                      checkedIplKeys.has(s.key),
                    ).length;
                    const allChecked = total > 0 && checkedCount === total;
                    const someChecked = checkedCount > 0 && !allChecked;
                    const expanded = expandedRegions.has(region) || fileQuery.trim() !== "";
                    const toggleExpanded = () =>
                      setExpandedRegions((prev) => {
                        const n = new Set(prev);
                        if (n.has(region)) n.delete(region);
                        else n.add(region);
                        return n;
                      });
                    return (
                    <div
                      key={region}
                      className="rounded-lg border border-zinc-800/80 bg-zinc-950/60 p-1.5 space-y-1"
                    >
                      <div className="flex items-center justify-between gap-1">
                        <div className="flex min-w-0 flex-1 items-center gap-1.5">
                          <input
                            type="checkbox"
                            checked={allChecked}
                            ref={(el) => {
                              if (el) el.indeterminate = someChecked;
                            }}
                            onChange={(e) => {
                              const on = e.target.checked;
                              setCheckedIplKeys((prev) => {
                                const n = new Set(prev);
                                for (const s of group.sources) {
                                  if (on) n.add(s.key);
                                  else n.delete(s.key);
                                }
                                return n;
                              });
                            }}
                            title={`Marcar/desmarcar todos os ${total} IPLs de ${region}`}
                            className="accent-amber-500"
                          />
                          <button
                            onClick={toggleExpanded}
                            title={expanded ? "Recolher arquivos" : "Ver arquivos da região"}
                            className="flex min-w-0 flex-1 items-center gap-1 rounded px-0.5 text-left hover:bg-zinc-900"
                          >
                            {expanded ? (
                              <ChevronDown className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                            ) : (
                              <ChevronRight className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                            )}
                            <span className="font-mono text-xs font-bold text-amber-400">
                              {region}
                            </span>
                            <span className="truncate text-[10px] text-zinc-500">
                              {group.macroZone}
                            </span>
                            <span className="ml-auto shrink-0 text-[10px] text-zinc-500">
                              {checkedCount > 0 ? `${checkedCount}/${total}` : total}
                            </span>
                          </button>
                        </div>
                        <button
                          onClick={() => {
                            const next = new Set(checkedIplKeys);
                            for (const s of group.sources) next.add(s.key);
                            setCheckedIplKeys(next);
                            void handleLoadSelectedIpls(next);
                          }}
                          title={`Carregar todos os IPLs da região ${region} de uma vez`}
                          className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300 hover:bg-amber-500 hover:text-zinc-950"
                        >
                          Carregar
                        </button>
                      </div>
                      {expanded && group.sources.map((src) => {
                        const checked = checkedIplKeys.has(src.key);
                        const isDirty = dirtyIplKeys.has(src.key);
                        return (
                          <label
                            key={src.key}
                            className="flex cursor-pointer items-center justify-between gap-1.5 rounded px-1.5 py-1 text-[11px] hover:bg-zinc-900"
                          >
                            <span className="flex min-w-0 items-center gap-1.5">
                              <input
                                type="checkbox"
                                checked={checked}
                                onChange={(e) => {
                                  setCheckedIplKeys((prev) => {
                                    const n = new Set(prev);
                                    if (e.target.checked) n.add(src.key);
                                    else n.delete(src.key);
                                    return n;
                                  });
                                }}
                                className="accent-amber-500"
                              />
                              <span className="truncate font-mono text-zinc-200">
                                {src.label.split("/").pop()}
                                {isDirty ? " *" : ""}
                              </span>
                            </span>
                            <span
                              className={`shrink-0 rounded px-1 text-[9px] font-semibold ${
                                src.is_binary
                                  ? "bg-purple-500/20 text-purple-300"
                                  : "bg-sky-500/15 text-sky-300"
                              }`}
                            >
                              {src.is_binary ? "BNRY" : "TXT"}
                            </span>
                          </label>
                        );
                      })}
                    </div>
                    );
                  })
                )}
              </div>
            </>
          ) : (
            <>
              <div className="border-b border-zinc-800 p-2.5">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                  <input
                    value={instQuery}
                    onChange={(e) => setInstQuery(e.target.value)}
                    placeholder="Buscar objeto na cena (ID, DFF, TXD)..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
                  />
                </div>
              </div>
              <div className="flex-1 overflow-y-auto p-1.5 space-y-1 text-xs">
                {filteredInstances.slice(0, 300).map((inst) => {
                  const isSel = inst.uid === selectedUid;
                  return (
                    <button
                      key={inst.uid}
                      onClick={() => setSelectedUid(inst.uid)}
                      onDoubleClick={() => {
                        setSelectedUid(inst.uid);
                        focusCameraOnGtaPos(inst.pos, 32);
                      }}
                      className={`flex w-full items-center justify-between rounded border px-2 py-1.5 text-left transition ${
                        isSel
                          ? "border-amber-500/70 bg-amber-500/15 text-amber-200"
                          : "border-transparent bg-zinc-950/55 text-zinc-200 hover:border-zinc-800 hover:bg-zinc-900"
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="truncate font-mono text-[11px] font-medium">
                          <span className="text-amber-400">#{inst.id}</span> {inst.model_name}
                        </div>
                        <div className="truncate font-mono text-[10px] text-zinc-500">
                          {inst.pos[0].toFixed(1)}, {inst.pos[1].toFixed(1)}, {inst.pos[2].toFixed(1)}
                        </div>
                      </div>
                      <Crosshair className="ml-1 h-3 w-3 shrink-0 text-zinc-500" />
                    </button>
                  );
                })}
                {filteredInstances.length > 300 && (
                  <div className="p-2 text-center text-[10px] text-zinc-500">
                    Mostrando 300 de {filteredInstances.length} — use a busca acima para filtrar.
                  </div>
                )}
              </div>
            </>
          )}
        </aside>

        {/* Center: Interactive 3D Map Viewport */}
        <div
          className={`relative flex-1 overflow-hidden bg-zinc-950 ${
            moveToClickMode || brushMode || placingModel ? "cursor-crosshair" : ""
          }`}
        >
          <div ref={containerRef} className="h-full w-full" />

          <EnexLayer
            isActive={isActive}
            sceneRef={threeSceneRef}
            cameraRef={cameraRef}
            rendererRef={rendererRef}
            orbitRef={orbitRef}
            rootRef={enexRootRef}
            clickRef={enexClickRef}
            focus={focusCameraOnGtaPos}
            notify={notify}
          />

          {/* HUD Top-Left */}
          <div className="pointer-events-none absolute left-3 top-3 flex flex-col gap-1 rounded-lg border border-zinc-800/80 bg-zinc-950/75 px-3 py-2 text-[11px] backdrop-blur">
            <div className="flex flex-wrap items-center gap-2 font-semibold text-zinc-100">
              <span>
                Editor de Mapa 3D (MEd) · {instances.length.toLocaleString()} instâncias
              </span>
              <span className="inline-flex items-center gap-1 rounded bg-sky-500/20 px-1.5 py-0.5 font-mono text-[10px] font-medium text-sky-200">
                <CloudSun className="h-3 w-3 text-sky-300" />
                {TIMECYC_ZONE_LABELS[activeTimecycInfo.zone]} · #{activeTimecycInfo.weatherId}{" "}
                {activeTimecycInfo.weatherName}
                {selectedWeatherId === null ? " (Auto)" : " (Manual)"} · {formatGtaTime(timeHours)}
                {timecycData && !timecycData.is_fallback ? " · timecyc.dat" : ""}
              </span>
            </div>
            {sceneInteriors.length > 0 && (
              <div className="flex flex-wrap items-center gap-1 text-[10px] text-zinc-300">
                <span>Interiores na cena:</span>
                {sceneInteriors.map(([id, n]) => (
                  <span key={id} className="rounded bg-violet-500/20 px-1.5 py-0.5 font-mono text-violet-200">
                    {`ID ${id} · ${n} obj.`}
                  </span>
                ))}
              </div>
            )}
            <div className="text-[10px] text-zinc-400">
              <strong>WASD / Q / E</strong> voar (+ <strong>Shift</strong> turbo) ·{" "}
              <strong>Clique</strong> selecionar · <strong>G</strong> mover · <strong>R</strong>{" "}
              girar (+ <strong>Shift</strong> 15°) · <strong>F</strong> focar ·{" "}
              <strong>Ctrl+Z / Ctrl+Y</strong> desfazer/refazer
            </div>
            {moveToClickMode && selectedInstance && (
              <div className="inline-flex w-fit items-center gap-1.5 rounded border border-emerald-400/50 bg-emerald-500/20 px-2 py-0.5 text-[10px] font-semibold text-emerald-200">
                <MousePointerClick className="h-3 w-3" />
                Modo "Mover para o clique" ativo para #{selectedInstance.id} (
                {selectedInstance.model_name}) — a prévia transparente segue o mouse; clique para
                mover (ESC para cancelar)
              </div>
            )}
            {placingModel && (
              <div className="inline-flex w-fit items-center gap-1.5 rounded border border-sky-400/50 bg-sky-500/20 px-2 py-0.5 text-[10px] font-semibold text-sky-200">
                <MousePointerClick className="h-3 w-3" />
                Posicionando #{placingModel.id} ({placingModel.model_name}) — clique para colocar ·
                Shift+clique coloca vários · ESC cancela
              </div>
            )}
            {gizmoMode === "rotate" && shiftHeld && (
              <div className="inline-flex w-fit items-center gap-1 rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                <RotateCw className="h-3 w-3" />
                Snap de Rotação 15° ativo (0°, 15°, 30°, 45°, 90°...)
              </div>
            )}
            {meshProgress.total > 0 && meshProgress.loaded < meshProgress.total && (
              <div className="flex items-center gap-1.5 text-amber-400">
                <Loader2 className="h-3 w-3 animate-spin" />
                Carregando modelos 3D: {meshProgress.loaded} / {meshProgress.total}
              </div>
            )}
          </div>

          {/* Floating Object Brush Control Panel */}
          {brushMode && (
            <div className="absolute right-3 top-3 z-20 w-72 rounded-xl border border-purple-500/50 bg-zinc-950/90 p-3 text-xs shadow-2xl backdrop-blur space-y-2.5">
              <div className="flex items-center justify-between border-b border-zinc-800 pb-2">
                <span className="flex items-center gap-1.5 font-bold text-purple-300">
                  <Paintbrush className="h-3.5 w-3.5" />
                  Pincel de Objetos
                </span>
                <div className="flex items-center gap-1.5">
                  {brushCount > 0 && (
                    <span className="rounded bg-purple-500/20 px-1.5 py-0.5 font-mono text-[10px] text-purple-200">
                      +{brushCount}
                    </span>
                  )}
                  <button
                    onClick={() => setBrushMode(false)}
                    className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                    title="Fechar pincel (ESC)"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>

              <div className="space-y-1.5">
                <div className="text-[10px] font-semibold uppercase text-zinc-400">
                  Objeto do Pincel: <span className="font-mono text-amber-300">{brushSpec.name} (#{brushSpec.id})</span>
                </div>
                <button
                  onClick={() => {
                    setObjectPickerTarget("brush");
                    setShowObjectPicker(true);
                  }}
                  className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1.5 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500/25 transition"
                >
                  <Search className="h-3.5 w-3.5" />
                  Escolher da Lista Completa (Regiões 3D)
                </button>
                <div className="flex flex-wrap gap-1">
                  {BRUSH_PRESETS.map((p) => (
                    <button
                      key={p.id}
                      onClick={() => setBrushSpec(p)}
                      className={`rounded border px-2 py-1 text-[11px] transition ${
                        brushSpec.id === p.id
                          ? "border-purple-400 bg-purple-500/25 text-purple-100 font-semibold"
                          : "border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-zinc-600"
                      }`}
                    >
                      {p.label}
                    </button>
                  ))}
                  {selectedInstance && (
                    <button
                      onClick={() =>
                        setBrushSpec({
                          id: selectedInstance.id,
                          name: selectedInstance.model_name,
                          label: `🎯 ${selectedInstance.model_name}`,
                          txdName: selectedInstance.txd_name,
                          sourceIde: selectedInstance.source_ide,
                          drawDistance: selectedInstance.draw_distance,
                          flags: selectedInstance.flags,
                          timeOn: selectedInstance.time_on,
                          timeOff: selectedInstance.time_off,
                        })
                      }
                      className="rounded border border-amber-500/40 bg-amber-500/15 px-2 py-1 text-[11px] text-amber-200 hover:bg-amber-500/25"
                    >
                      🎯 Usar Selecionado ({selectedInstance.model_name})
                    </button>
                  )}
                </div>
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-zinc-400">Espaçamento ao arrastar:</span>
                  <span className="font-mono font-semibold text-purple-300">{brushSpacing} m</span>
                </div>
                <div className="flex gap-1">
                  {[3, 6, 10, 18].map((sp) => (
                    <button
                      key={sp}
                      onClick={() => setBrushSpacing(sp)}
                      className={`flex-1 rounded border py-0.5 font-mono text-[10px] ${
                        brushSpacing === sp
                          ? "border-purple-400 bg-purple-500/25 text-purple-200 font-bold"
                          : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      {sp}m
                    </button>
                  ))}
                </div>
              </div>

              <label className="flex items-center gap-2 text-[11px] text-zinc-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={brushRandomRot}
                  onChange={(e) => setBrushRandomRot(e.target.checked)}
                  className="accent-purple-400"
                />
                <span>Rotação Z aleatória (0°–360°)</span>
              </label>

              <p className="text-[10px] leading-snug text-zinc-500">
                Clique ou <strong>arraste com o botão esquerdo</strong> no chão para plantar objetos.{" "}
                <strong>Ctrl+Z</strong> desfaz o traço inteiro.
              </p>
            </div>
          )}

          {/* Empty Map State Overlay */}
          {instances.length === 0 && (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center p-6">
              <div className="pointer-events-auto max-w-md rounded-2xl border border-dashed border-zinc-700 bg-zinc-900/90 p-7 text-center shadow-2xl backdrop-blur">
                <MapIcon className="mx-auto mb-3 h-10 w-10 text-amber-400" />
                <h2 className="text-sm font-semibold text-zinc-100">
                  Editor de Mapa 3D (IPL + IDE)
                </h2>
                <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                  Escolha na barra lateral esquerda qualquer região ou arquivo{" "}
                  <code className="text-amber-400">.ipl</code> (ex.: clique em{" "}
                  <strong>Carregar LAn</strong>) para visualizar o mapa em 3D com texturas,
                  mover/rotacionar objetos no Gizmo 3D, adicionar novos objetos pela tela{" "}
                  <strong>Regiões 3D</strong> e salvar direto nos arquivos <code>.ipl</code> e{" "}
                  <code>.ide</code> com backup automático <code>.bak</code>.
                </p>
              </div>
            </div>
          )}
        </div>

        {/* Right Inspector: Selected Instance (IPL) & Model Definition (IDE) */}
        <aside className="flex w-80 shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/75 text-xs">
          <div className="grid grid-cols-2 border-b border-zinc-800 text-[11px] font-semibold">
            <button
              onClick={() => setRightTab("inst")}
              className={`border-b-2 py-2.5 ${
                rightTab === "inst"
                  ? "border-amber-500 text-amber-400"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Instância (.ipl)
            </button>
            <button
              onClick={() => setRightTab("ide")}
              className={`border-b-2 py-2.5 ${
                rightTab === "ide"
                  ? "border-sky-400 text-sky-300"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Definição (.ide)
            </button>
          </div>

          <div className="flex-1 overflow-y-auto p-3.5 space-y-3">
            {!selectedInstance ? (
              <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-zinc-500">
                Clique em qualquer objeto na cena 3D ou na aba <strong>Cena</strong> para editar
                sua posição, rotação, interior, LOD ou definição no <code>.ide</code>.
              </div>
            ) : rightTab === "inst" ? (
              <>
                <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-1">
                  <div className="flex items-center justify-between">
                    <span className="font-mono text-sm font-bold text-amber-400">
                      #{selectedInstance.id}
                    </span>
                    <button
                      onClick={() => focusCameraOnGtaPos(selectedInstance.pos, 32)}
                      className="flex items-center gap-1 rounded bg-zinc-800 px-2 py-0.5 text-[10px] text-zinc-200 hover:bg-zinc-700"
                    >
                      <Crosshair className="h-3 w-3" />
                      Focar (F)
                    </button>
                  </div>
                  <div className="truncate font-mono font-semibold text-zinc-100">
                    {selectedInstance.model_name}.dff
                  </div>
                  <div className="truncate font-mono text-[10px] text-sky-400">
                    {selectedInstance.txd_name || "—"}.txd
                  </div>
                  {onOpenModelInViewport && (
                    <button
                      onClick={() =>
                        onOpenModelInViewport(
                          selectedInstance.model_name,
                          selectedInstance.txd_name ||
                            resolveProtoKey(selectedInstance.model_name, null, selectedInstance.id).txdKey,
                          useModLoaderModels || useModLoaderTextures,
                        )
                      }
                      title={
                        useModLoaderModels
                          ? "Abre este modelo no Viewport 3D completo (usa o DFF/TXD do ModLoader quando houver, como na cena)"
                          : "Abre este modelo no Viewport 3D completo"
                      }
                      className="mt-1.5 flex w-full items-center justify-center gap-1.5 rounded-md bg-sky-500/20 py-1.5 text-[11px] font-semibold text-sky-200 hover:bg-sky-500/30"
                    >
                      <Box className="h-3.5 w-3.5" />
                      Ver no Viewport 3D
                    </button>
                  )}
                </div>

                {/* Position X Y Z */}
                <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-2">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-zinc-400">
                    Posição no Mapa (X, Y, Z)
                  </div>
                  {(["X", "Y", "Z"] as const).map((axis, idx) => (
                    <div key={axis} className="flex items-center gap-2">
                      <span className="w-4 font-mono font-bold text-amber-400">{axis}</span>
                      <input
                        type="number"
                        step="0.25"
                        value={Number(selectedInstance.pos[idx].toFixed(3))}
                        onChange={(e) => {
                          const v = parseFloat(e.target.value);
                          if (Number.isNaN(v)) return;
                          const next = [...selectedInstance.pos] as [number, number, number];
                          next[idx] = v;
                          updateSelectedField({ pos: next });
                        }}
                        className="flex-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100 outline-none focus:border-amber-500"
                      />
                      {axis === "Z" && (
                        <button
                          onClick={handleSnapSelectedToGround}
                          title="Levar ao chão (desce em Z até encostar no objeto abaixo)"
                          className="shrink-0 rounded border border-emerald-500/40 bg-emerald-500/15 p-1.5 text-emerald-300 transition hover:bg-emerald-500 hover:text-zinc-950"
                        >
                          <ArrowDownToLine className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  ))}
                  <button
                    onClick={() => setMoveToClickMode((v) => !v)}
                    title="Ativa o modo de clique no mapa: clique em qualquer superfície ou objeto para mover o item selecionado e apoiar sua base (Z) em cima do ponto clicado"
                    className={`flex w-full items-center justify-center gap-1.5 rounded-md border py-1.5 font-semibold transition ${
                      moveToClickMode
                        ? "border-emerald-400 bg-emerald-500 text-zinc-950 shadow-sm"
                        : "border-emerald-500/40 bg-emerald-500/15 text-emerald-300 hover:bg-emerald-500 hover:text-zinc-950"
                    }`}
                  >
                    <MousePointerClick className="h-3.5 w-3.5" />
                    {moveToClickMode
                      ? "Clique no mapa... (Cancelar)"
                      : "Mover para o clique"}
                  </button>
                </div>

                {/* Rotation Euler Degrees */}
                <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-zinc-400">
                      Rotação (Graus)
                    </span>
                    <button
                      onClick={() => updateSelectedField({ rot: [0, 0, 0, 1] })}
                      className="flex items-center gap-1 text-[10px] text-zinc-400 hover:text-amber-300"
                    >
                      <RotateCcw className="h-3 w-3" />
                      Zerar
                    </button>
                  </div>
                  {(["Pitch X", "Roll Y", "Yaw Z"] as const).map((label, idx) => (
                    <div key={label} className="flex items-center gap-2">
                      <span className="w-12 text-[10px] text-zinc-400">{label}</span>
                      <input
                        type="number"
                        step={shiftHeld ? 15 : 1}
                        value={Number(selectedEulerDeg[idx].toFixed(1))}
                        onChange={(e) => {
                          const v = parseFloat(e.target.value);
                          if (!Number.isNaN(v)) {
                            const finalDeg = shiftHeld ? Math.round(v / 15) * 15 : v;
                            setSelectedEulerDeg(idx as 0 | 1 | 2, finalDeg);
                          }
                        }}
                        className="flex-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100 outline-none focus:border-amber-500"
                      />
                    </div>
                  ))}
                </div>

                {/* Interior & LOD */}
                <div className="grid grid-cols-2 gap-2 rounded-lg border border-zinc-800 bg-zinc-950 p-3">
                  <div>
                    <label className="text-[10px] text-zinc-400">Interior</label>
                    <input
                      type="number"
                      value={selectedInstance.interior}
                      onChange={(e) =>
                        updateSelectedField({
                          interior: parseInt(e.target.value, 10) || 0,
                        })
                      }
                      className="mt-1 w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100 outline-none focus:border-amber-500"
                    />
                  </div>
                  <div>
                    <label className="text-[10px] text-zinc-400">LOD Index</label>
                    <input
                      type="number"
                      value={selectedInstance.lod}
                      onChange={(e) =>
                        updateSelectedField({
                          lod: parseInt(e.target.value, 10) || -1,
                        })
                      }
                      className="mt-1 w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100 outline-none focus:border-amber-500"
                    />
                  </div>
                </div>

                {/* Quick Instance Actions */}
                <div className="grid grid-cols-2 gap-2">
                  <button
                    onClick={handleDuplicateSelected}
                    className="flex items-center justify-center gap-1 rounded-lg border border-zinc-700 bg-zinc-800 py-2 font-medium text-zinc-100 hover:bg-zinc-700"
                  >
                    <Copy className="h-3.5 w-3.5" />
                    Duplicar
                  </button>
                  <button
                    onClick={handleDeleteSelected}
                    className="flex items-center justify-center gap-1 rounded-lg border border-rose-500/40 bg-rose-500/15 py-2 font-medium text-rose-300 hover:bg-rose-500/25"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    Remover
                  </button>
                </div>
              </>
            ) : (
              /* IDE Definition Editor Tab */
              <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-3">
                <div className="flex items-center gap-1.5 text-[11px] font-semibold text-sky-300">
                  <Box className="h-3.5 w-3.5" />
                  Editar Definição no .ide
                </div>
                <div className="font-mono text-[10px] text-zinc-400">
                  Arquivo: {selectedInstance.source_ide ?? "Não mapeado"}
                </div>

                <div className="space-y-2">
                  <div>
                    <label className="text-[10px] text-zinc-400">Dicionário TXD</label>
                    <input
                      value={ideForm.txdName}
                      onChange={(e) =>
                        setIdeForm({ ...ideForm, txdName: e.target.value })
                      }
                      className="mt-1 w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100 outline-none focus:border-sky-500"
                    />
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <div>
                      <label className="text-[10px] text-zinc-400">Draw Distance (m)</label>
                      <input
                        type="number"
                        value={ideForm.drawDistance}
                        onChange={(e) =>
                          setIdeForm({ ...ideForm, drawDistance: e.target.value })
                        }
                        className="mt-1 w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100 outline-none focus:border-sky-500"
                      />
                    </div>
                    <div>
                      <label className="text-[10px] text-zinc-400">Flags IDE</label>
                      <input
                        type="number"
                        value={ideForm.flags}
                        onChange={(e) =>
                          setIdeForm({ ...ideForm, flags: e.target.value })
                        }
                        className="mt-1 w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100 outline-none focus:border-sky-500"
                      />
                    </div>
                  </div>
                  {(selectedInstance.time_on !== null ||
                    selectedInstance.time_off !== null) && (
                    <div className="grid grid-cols-2 gap-2">
                      <div>
                        <label className="text-[10px] text-zinc-400">Time On (h)</label>
                        <input
                          type="number"
                          min={0}
                          max={23}
                          value={ideForm.timeOn}
                          onChange={(e) =>
                            setIdeForm({ ...ideForm, timeOn: e.target.value })
                          }
                          className="mt-1 w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100"
                        />
                      </div>
                      <div>
                        <label className="text-[10px] text-zinc-400">Time Off (h)</label>
                        <input
                          type="number"
                          min={0}
                          max={23}
                          value={ideForm.timeOff}
                          onChange={(e) =>
                            setIdeForm({ ...ideForm, timeOff: e.target.value })
                          }
                          className="mt-1 w-full rounded border border-zinc-800 bg-zinc-900 px-2 py-1 font-mono text-zinc-100"
                        />
                      </div>
                    </div>
                  )}
                </div>

                <button
                  disabled={!selectedInstance.source_ide || savingIde}
                  onClick={handleSaveIdeDefinition}
                  className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-sky-500 py-2 font-semibold text-zinc-950 hover:bg-sky-400 disabled:opacity-35"
                >
                  <Save className="h-3.5 w-3.5" />
                  {savingIde ? "Salvando .ide..." : "Salvar Alterações no .ide"}
                </button>
                <button
                  disabled={!selectedInstance.source_ide || savingIde}
                  onClick={handleSaveIdeToModLoader}
                  title="Salva o arquivo .ide editado em modloader/gta-studio/ preservando o original"
                  className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/15 py-2 font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950 disabled:opacity-35"
                >
                  <Package className="h-3.5 w-3.5" />
                  {savingIde ? "Salvando..." : "Salvar IDE no ModLoader"}
                </button>
              </div>
            )}
          </div>
        </aside>
      </div>

      {/* Full-Screen Modal Object Picker — exact same "Regiões 3D" browser with isometric thumbnails, filters & area sort! */}
      {showObjectPicker && (
        <div className="fixed inset-0 z-50 flex flex-col bg-zinc-950/95 p-3 backdrop-blur">
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-zinc-700 bg-zinc-950 shadow-2xl">
            <RegionCatalogView
              catalog={catalog}
              img={img}
              tolerantMode={tolerantMode}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={onPickGlobalGtaFolder}
              onOpenImgFile={() => {}}
              onOpenInViewport3D={() => {}}
              onOpenTxdInEditor={() => {}}
              notify={notify}
              pickerMode={{
                onPickModel: handleAddPickedObject,
                onCancel: () => setShowObjectPicker(false),
                allowMousePlacement: objectPickerTarget === "add",
              }}
            />
          </div>
        </div>
      )}
    </div>
  );
}
