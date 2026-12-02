import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { uiLocale } from "../i18n";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { TransformControls } from "three/examples/jsm/controls/TransformControls.js";
import {
  Car,
  ChevronDown,
  ChevronRight,
  Crosshair,
  Footprints,
  Link2,
  Loader2,
  MousePointer2,
  Package,
  Play,
  Plus,
  Redo2,
  RefreshCw,
  Route,
  Save,
  Search,
  Square,
  Trash2,
  Undo2,
  Unlink,
} from "lucide-react";
import { ifpApi } from "../api/ifpApi";
import { mapApi } from "../api/mapApi";
import { pathEditorApi } from "../api/pathEditorApi";
import { regionApi } from "../api/regionApi";
import type { CatalogModel, GameCatalog } from "../types/catalog";
import type { MapFilesCatalog, MapIplSource } from "../types/map";
import type { IfpAnimation } from "../types/ifp";
import { FIRST_NEW_KEY, type EditNode, type PathAreaSource, type PathGraph } from "../types/paths";
import {
  addNode,
  deleteNode,
  findRoute,
  indexGraph,
  keyLabel,
  lanesToward,
  linkNodes,
  linkProblem,
  moveNode,
  navi,
  NODE_FLAGS,
  segmentPoints,
  unlinkNodes,
  updateNavi,
  updateNode,
  wanderNext,
} from "../utils/pathGraph";
import { applyIfpPose, buildPedRig, type PedRigInstance } from "../utils/skinningEngine";
import { buildDffSceneGraph } from "../utils/threeBuilders";

interface PathEditorViewProps {
  isActive: boolean;
  catalog: GameCatalog | null;
  notify: (kind: "ok" | "err", text: string) => void;
}

type Tool = "select" | "add" | "link" | "routeStart" | "routeEnd";

/** GTA Z-up (x east, y north, z up) → three.js world (Y-up), matching the map editor's root. */
const gtaToWorld = (p: [number, number, number]) => new THREE.Vector3(p[0], p[2], -p[1]);

const COLORS = {
  road: new THREE.Color(0xf59e0b),
  highway: new THREE.Color(0xf97316),
  emergency: new THREE.Color(0xef4444),
  boats: new THREE.Color(0x22d3ee),
  oneWay: new THREE.Color(0xa855f7),
  ped: new THREE.Color(0x4ade80),
};

const MAX_UNDO = 60;
const DEFAULT_TARGET: [number, number, number] = [2495, -1665, 13]; // Grove Street

/** Test actor walking/driving the edited network. */
interface ActorRun {
  holder: THREE.Group;
  rig: PedRigInstance | null;
  disposables: Array<{ dispose: () => void }>;
  /** Current segment polyline (GTA coords) and progress along it. */
  from: [number, number, number];
  to: [number, number, number];
  t: number;
  prevKey: number | null;
  curKey: number;
  nextKey: number | null;
  /** Remaining route (node keys) after `nextKey`, for route mode. */
  queue: number[];
  heading: number;
  baseZ: number;
}

export function PathEditorView({ isActive, catalog, notify }: PathEditorViewProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const orbitRef = useRef<OrbitControls | null>(null);
  const gizmoRef = useRef<TransformControls | null>(null);
  const proxyRef = useRef<THREE.Object3D | null>(null);
  const rootRef = useRef<THREE.Group | null>(null);
  const pathsGroupRef = useRef<THREE.Group | null>(null);
  const sceneryRef = useRef<THREE.Group | null>(null);
  const overlayRef = useRef<THREE.Group | null>(null);
  const actorRootRef = useRef<THREE.Group | null>(null);
  const pickablesRef = useRef<Array<{ points: THREE.Points; keys: number[] }>>([]);
  const isActiveRef = useRef(isActive);
  isActiveRef.current = isActive;
  const notifyRef = useRef(notify);
  notifyRef.current = notify;

  // Path network
  const [graph, setGraph] = useState<PathGraph | null>(null);
  const [savedGraph, setSavedGraph] = useState<PathGraph | null>(null);
  const [areas, setAreas] = useState<PathAreaSource[]>([]);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState<"img" | "modloader" | null>(null);
  const [undoStack, setUndoStack] = useState<PathGraph[]>([]);
  const [redoStack, setRedoStack] = useState<PathGraph[]>([]);
  const nextNodeKeyRef = useRef(FIRST_NEW_KEY);
  const nextNaviKeyRef = useRef(FIRST_NEW_KEY);
  const graphRef = useRef<PathGraph | null>(null);
  graphRef.current = graph;

  const index = useMemo(() => (graph ? indexGraph(graph) : null), [graph]);
  const indexRef = useRef(index);
  indexRef.current = index;

  // Editing UI
  const [tool, setTool] = useState<Tool>("select");
  const toolRef = useRef<Tool>("select");
  toolRef.current = tool;
  const [selectedKey, setSelectedKey] = useState<number | null>(null);
  const selectedKeyRef = useRef<number | null>(null);
  selectedKeyRef.current = selectedKey;
  const [linkFrom, setLinkFrom] = useState<number | null>(null);
  const linkFromRef = useRef<number | null>(null);
  linkFromRef.current = linkFrom;
  const [addKind, setAddKind] = useState<"vehicle" | "ped">("vehicle");
  const addKindRef = useRef(addKind);
  addKindRef.current = addKind;
  const [showVehicle, setShowVehicle] = useState(true);
  const [showPed, setShowPed] = useState(true);
  const [gotoX, setGotoX] = useState("");
  const [gotoY, setGotoY] = useState("");

  // Scenery
  const [filesCatalog, setFilesCatalog] = useState<MapFilesCatalog | null>(null);
  const [sceneryQuery, setSceneryQuery] = useState("");
  const [loadedRegions, setLoadedRegions] = useState<Set<string>>(new Set());
  const [loadingRegion, setLoadingRegion] = useState<string | null>(null);
  const [sceneryOpen, setSceneryOpen] = useState(true);
  const protoCacheRef = useRef<Map<string, THREE.Group | null>>(new Map());
  const protoPendingRef = useRef<Map<string, Promise<THREE.Group | null>>>(new Map());
  const sceneryDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const regionGroupsRef = useRef<Map<string, THREE.Group>>(new Map());

  // Test actor
  const [actorKind, setActorKind] = useState<"vehicle" | "ped">("vehicle");
  const [actorModel, setActorModel] = useState<string>("");
  const [actorQuery, setActorQuery] = useState("");
  const [testMode, setTestMode] = useState<"route" | "wander">("route");
  const [routeStart, setRouteStart] = useState<number | null>(null);
  const [routeEnd, setRouteEnd] = useState<number | null>(null);
  const [speed, setSpeed] = useState(14);
  const speedRef = useRef(speed);
  speedRef.current = speed;
  const [followCam, setFollowCam] = useState(true);
  const followCamRef = useRef(followCam);
  followCamRef.current = followCam;
  const [running, setRunning] = useState(false);
  const [actorLoading, setActorLoading] = useState(false);
  const runRef = useRef<ActorRun | null>(null);
  const walkAnimRef = useRef<IfpAnimation | null>(null);
  const animTimeRef = useRef(0);
  const testModeRef = useRef(testMode);
  testModeRef.current = testMode;

  const dirty = graph !== null && graph !== savedGraph;

  // ------------------------------------------------------------------ three.js setup
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: "high-performance" });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(el.clientWidth || 800, el.clientHeight || 600);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    el.innerHTML = "";
    el.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x0b1220);
    scene.fog = new THREE.Fog(0x0b1220, 900, 3000);

    const camera = new THREE.PerspectiveCamera(55, (el.clientWidth || 800) / Math.max(1, el.clientHeight || 600), 0.5, 6000);
    cameraRef.current = camera;
    const orbit = new OrbitControls(camera, renderer.domElement);
    orbit.enableDamping = true;
    orbit.dampingFactor = 0.1;
    orbit.maxDistance = 4000;
    orbit.screenSpacePanning = false;
    orbitRef.current = orbit;
    const target = gtaToWorld(DEFAULT_TARGET);
    orbit.target.copy(target);
    camera.position.copy(target).add(new THREE.Vector3(-120, 160, 120));
    orbit.update();

    scene.add(new THREE.HemisphereLight(0xdbeafe, 0x334155, 1.1));
    const sun = new THREE.DirectionalLight(0xfffbeb, 1.3);
    sun.position.set(300, 500, 200);
    scene.add(sun);

    const root = new THREE.Group();
    root.rotation.x = -Math.PI / 2;
    scene.add(root);
    rootRef.current = root;
    const scenery = new THREE.Group();
    root.add(scenery);
    sceneryRef.current = scenery;
    const paths = new THREE.Group();
    root.add(paths);
    pathsGroupRef.current = paths;
    const overlay = new THREE.Group();
    root.add(overlay);
    overlayRef.current = overlay;
    const actorRoot = new THREE.Group();
    root.add(actorRoot);
    actorRootRef.current = actorRoot;

    // Reference grid on the sea level plane (6000 × 6000 = the whole path grid).
    const grid = new THREE.GridHelper(6000, 8, 0x334155, 0x1e293b);
    scene.add(grid);

    const proxy = new THREE.Object3D();
    root.add(proxy);
    proxyRef.current = proxy;
    const gizmo = new TransformControls(camera, renderer.domElement);
    gizmo.setMode("translate");
    gizmo.setSize(0.8);
    let dragStart: PathGraph | null = null;
    gizmo.addEventListener("dragging-changed", (ev) => {
      orbit.enabled = !ev.value;
      if (ev.value) {
        dragStart = graphRef.current;
      } else if (dragStart && graphRef.current !== dragStart) {
        const snap = dragStart;
        setUndoStack((s) => [...s.slice(-MAX_UNDO + 1), snap]);
        setRedoStack([]);
        dragStart = null;
      }
    });
    gizmo.addEventListener("objectChange", () => {
      const key = selectedKeyRef.current;
      const g = graphRef.current;
      const idx = indexRef.current;
      if (key === null || !g || !idx) return;
      const p = proxy.position;
      const next = moveNode(g, idx, key, [round3(p.x), round3(p.y), round3(p.z)]);
      graphRef.current = next;
      setGraph(next);
    });
    scene.add(gizmo.getHelper());
    gizmoRef.current = gizmo;

    // Click picking (ignores drags).
    const raycaster = new THREE.Raycaster();
    let downX = 0;
    let downY = 0;
    const onDown = (e: PointerEvent) => {
      downX = e.clientX;
      downY = e.clientY;
    };
    const onUp = (e: PointerEvent) => {
      if (e.button !== 0 || Math.hypot(e.clientX - downX, e.clientY - downY) > 5) return;
      if (gizmo.dragging) return;
      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
      raycaster.setFromCamera(ndc, camera);
      // Pick tolerance grows with distance so far nodes stay clickable.
      const dist = camera.position.distanceTo(orbit.target);
      raycaster.params.Points = { threshold: Math.max(0.6, dist * 0.012) };
      let hitKey: number | null = null;
      let best = Infinity;
      for (const p of pickablesRef.current) {
        if (!p.points.visible) continue;
        for (const h of raycaster.intersectObject(p.points, false)) {
          const d = (h.distanceToRay ?? 0) * 4 + h.distance * 0.001;
          if (h.index !== undefined && d < best) {
            best = d;
            hitKey = p.keys[h.index] ?? null;
          }
        }
      }
      let ground: [number, number, number] | null = null;
      const sceneryHits = raycaster.intersectObject(scenery, true).filter((h) => h.object.visible);
      if (sceneryHits[0]) {
        const local = root.worldToLocal(sceneryHits[0].point.clone());
        ground = [local.x, local.y, local.z];
      } else {
        const refZ = (() => {
          const g = graphRef.current;
          const idx = indexRef.current;
          const k = selectedKeyRef.current;
          if (g && idx && k !== null) return g.nodes[idx.byKey.get(k) ?? -1]?.pos[2] ?? 0;
          return orbit.target.y;
        })();
        const plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -refZ);
        const hit = raycaster.ray.intersectPlane(plane, new THREE.Vector3());
        if (hit) {
          const local = root.worldToLocal(hit.clone());
          ground = [local.x, local.y, refZ];
        }
      }
      handleCanvasClickRef.current(hitKey, ground);
    };
    const onDbl = () => {
      const k = selectedKeyRef.current;
      const g = graphRef.current;
      const idx = indexRef.current;
      if (k === null || !g || !idx) return;
      const n = g.nodes[idx.byKey.get(k) ?? -1];
      if (n) focusOnRef.current(n.pos, 45);
    };
    renderer.domElement.addEventListener("pointerdown", onDown);
    renderer.domElement.addEventListener("pointerup", onUp);
    renderer.domElement.addEventListener("dblclick", onDbl);

    let raf = 0;
    let last = performance.now();
    const tmpV = new THREE.Vector3();
    const tick = (now: number) => {
      raf = requestAnimationFrame(tick);
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (!isActiveRef.current) return;
      stepActorRef.current(dt);
      orbit.update();
      for (const m of overlay.children) {
        if (!m.userData.screenSized) continue;
        const d = camera.position.distanceTo(m.getWorldPosition(tmpV));
        m.scale.setScalar(Math.max(0.05, d * 0.006));
      }
      renderer.render(scene, camera);
    };
    raf = requestAnimationFrame(tick);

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
      cancelAnimationFrame(raf);
      ro.disconnect();
      renderer.domElement.removeEventListener("pointerdown", onDown);
      renderer.domElement.removeEventListener("pointerup", onUp);
      renderer.domElement.removeEventListener("dblclick", onDbl);
      gizmo.dispose();
      orbit.dispose();
      renderer.dispose();
    };
  }, []);

  const focusOn = useCallback((p: [number, number, number], distance = 80) => {
    const cam = cameraRef.current;
    const orbit = orbitRef.current;
    if (!cam || !orbit) return;
    const t = gtaToWorld(p);
    const dir = cam.position.clone().sub(orbit.target).normalize();
    if (dir.lengthSq() < 0.5) dir.set(-0.5, 0.7, 0.5).normalize();
    orbit.target.copy(t);
    cam.position.copy(t).add(dir.multiplyScalar(distance));
    orbit.update();
  }, []);
  const focusOnRef = useRef(focusOn);
  focusOnRef.current = focusOn;

  // ------------------------------------------------------------------ load / save
  const applyLoaded = useCallback((g: PathGraph, a: PathAreaSource[]) => {
    setGraph(g);
    setSavedGraph(g);
    setAreas(a);
    setUndoStack([]);
    setRedoStack([]);
    setSelectedKey(null);
    setLinkFrom(null);
    setRouteStart(null);
    setRouteEnd(null);
    nextNodeKeyRef.current = FIRST_NEW_KEY;
    nextNaviKeyRef.current = FIRST_NEW_KEY;
  }, []);

  const handleLoad = useCallback(async () => {
    if (dirty && !window.confirm("Há alterações não salvas nos paths. Recarregar descarta essas alterações. Continuar?")) return;
    setLoading(true);
    try {
      const res = await pathEditorApi.load();
      applyLoaded(res.graph, res.areas);
      notify(
        "ok",
        `Paths carregados: ${res.vehicle_nodes.toLocaleString(uiLocale())} nós de veículo e ${res.ped_nodes.toLocaleString(uiLocale())} de pedestre.`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoading(false);
    }
  }, [applyLoaded, dirty, notify]);

  // Auto-load when the tab is first opened with a GTA folder connected.
  const autoLoadedRef = useRef(false);
  useEffect(() => {
    if (!isActive || autoLoadedRef.current || !catalog?.root_dir) return;
    autoLoadedRef.current = true;
    void handleLoad();
    mapApi.listFiles().then(setFilesCatalog).catch(() => {});
  }, [isActive, catalog?.root_dir, handleLoad]);

  const handleSave = async (target: "img" | "modloader") => {
    if (!graph) return;
    if (
      target === "img" &&
      !window.confirm(
        "Salvar no gta3.img substitui os nodes*.dat alterados dentro do arquivo do jogo (os originais vão para gta-studio-backups/paths/). Continuar?",
      )
    ) {
      return;
    }
    setSaving(target);
    try {
      const res = await pathEditorApi.save(graph, target);
      applyLoaded(res.reloaded.graph, res.reloaded.areas);
      notify("ok", res.summary + (res.warnings.length ? ` — ${res.warnings.join(" ")}` : ""));
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSaving(null);
    }
  };

  // ------------------------------------------------------------------ edit helpers
  const commit = useCallback((next: PathGraph) => {
    const prev = graphRef.current;
    if (!prev || next === prev) return;
    setUndoStack((s) => [...s.slice(-MAX_UNDO + 1), prev]);
    setRedoStack([]);
    graphRef.current = next;
    setGraph(next);
  }, []);

  const undo = useCallback(() => {
    setUndoStack((s) => {
      const prev = s[s.length - 1];
      const cur = graphRef.current;
      if (!prev || !cur) return s;
      setRedoStack((r) => [...r, cur]);
      graphRef.current = prev;
      setGraph(prev);
      return s.slice(0, -1);
    });
  }, []);
  const redo = useCallback(() => {
    setRedoStack((r) => {
      const next = r[r.length - 1];
      const cur = graphRef.current;
      if (!next || !cur) return r;
      setUndoStack((s) => [...s, cur]);
      graphRef.current = next;
      setGraph(next);
      return r.slice(0, -1);
    });
  }, []);

  const deleteSelected = useCallback(() => {
    const g = graphRef.current;
    const idx = indexRef.current;
    const k = selectedKeyRef.current;
    if (!g || !idx || k === null) return;
    commit(deleteNode(g, idx, k));
    setSelectedKey(null);
  }, [commit]);

  // Keyboard shortcuts while the tab is active.
  useEffect(() => {
    if (!isActive) return;
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT")) return;
      if (e.ctrlKey && e.key.toLowerCase() === "z") {
        e.preventDefault();
        undo();
      } else if (e.ctrlKey && e.key.toLowerCase() === "y") {
        e.preventDefault();
        redo();
      } else if (e.key === "Delete") {
        deleteSelected();
      } else if (e.key === "Escape") {
        setTool("select");
        setLinkFrom(null);
      } else if (e.key === "1") setTool("select");
      else if (e.key === "2") setTool("add");
      else if (e.key === "3") setTool("link");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isActive, undo, redo, deleteSelected]);

  const handleCanvasClick = useCallback(
    (hitKey: number | null, ground: [number, number, number] | null) => {
      const g = graphRef.current;
      const idx = indexRef.current;
      if (!g || !idx) return;
      const t = toolRef.current;
      if (t === "select") {
        setSelectedKey(hitKey);
        return;
      }
      if (t === "routeStart" || t === "routeEnd") {
        if (hitKey === null) return;
        if (t === "routeStart") setRouteStart(hitKey);
        else setRouteEnd(hitKey);
        setTool("select");
        return;
      }
      if (t === "link") {
        if (hitKey === null) return;
        const from = linkFromRef.current;
        if (from === null) {
          setLinkFrom(hitKey);
          setSelectedKey(hitKey);
          return;
        }
        const problem = linkProblem(g, idx, from, hitKey);
        if (problem) {
          notifyRef.current("err", problem);
          return;
        }
        commit(linkNodes(g, idx, from, hitKey, nextNaviKeyRef.current++));
        setLinkFrom(hitKey);
        setSelectedKey(hitKey);
        return;
      }
      // Add: click on an existing node links to it; elsewhere creates a node.
      const sel = selectedKeyRef.current;
      const selNode = sel !== null ? g.nodes[idx.byKey.get(sel) ?? -1] ?? null : null;
      if (hitKey !== null) {
        if (sel !== null && sel !== hitKey) {
          const problem = linkProblem(g, idx, sel, hitKey);
          if (!problem) commit(linkNodes(g, idx, sel, hitKey, nextNaviKeyRef.current++));
          else notifyRef.current("err", problem);
        }
        setSelectedKey(hitKey);
        return;
      }
      if (!ground) return;
      const isVehicle = selNode ? selNode.is_vehicle : addKindRef.current === "vehicle";
      const key = nextNodeKeyRef.current++;
      let next = addNode(g, key, [round3(ground[0]), round3(ground[1]), round3(ground[2])], isVehicle, selNode);
      if (selNode) {
        const nidx = indexGraph(next);
        next = linkNodes(next, nidx, selNode.key, key, nextNaviKeyRef.current++);
      }
      commit(next);
      setSelectedKey(key);
    },
    [commit],
  );
  const handleCanvasClickRef = useRef(handleCanvasClick);
  handleCanvasClickRef.current = handleCanvasClick;

  // ------------------------------------------------------------------ path rendering
  useEffect(() => {
    const group = pathsGroupRef.current;
    if (!group) return;
    for (const c of [...group.children]) {
      group.remove(c);
      const obj = c as THREE.LineSegments | THREE.Points;
      obj.geometry?.dispose();
      (obj.material as THREE.Material | undefined)?.dispose();
    }
    pickablesRef.current = [];
    if (!graph || !index) return;

    for (const vehicle of [true, false]) {
      const seg: number[] = [];
      const segCol: number[] = [];
      const pts: number[] = [];
      const ptCol: number[] = [];
      const keys: number[] = [];
      for (const n of graph.nodes) {
        if (n.is_vehicle !== vehicle) continue;
        const c = vehicle
          ? n.flags & NODE_FLAGS.boats
            ? COLORS.boats
            : n.flags & NODE_FLAGS.emergency
              ? COLORS.emergency
              : n.flags & NODE_FLAGS.highway
                ? COLORS.highway
                : COLORS.road
          : COLORS.ped;
        pts.push(n.pos[0], n.pos[1], n.pos[2] + 0.15);
        ptCol.push(c.r, c.g, c.b);
        keys.push(n.key);
        for (const l of n.links) {
          // Draw each undirected link once.
          if (l.to < n.key) {
            const back = graph.nodes[index.byKey.get(l.to) ?? -1];
            if (back?.links.some((r) => r.to === n.key)) continue;
          }
          const o = graph.nodes[index.byKey.get(l.to) ?? -1];
          if (!o) continue;
          let lc = c;
          if (vehicle && l.navi !== null) {
            const nv = graph.navis[index.naviByKey.get(l.navi) ?? -1];
            if (nv && (navi.left(nv.flags) === 0) !== (navi.right(nv.flags) === 0)) lc = COLORS.oneWay;
          }
          seg.push(n.pos[0], n.pos[1], n.pos[2] + 0.15, o.pos[0], o.pos[1], o.pos[2] + 0.15);
          segCol.push(lc.r, lc.g, lc.b, lc.r, lc.g, lc.b);
        }
      }
      const lg = new THREE.BufferGeometry();
      lg.setAttribute("position", new THREE.Float32BufferAttribute(seg, 3));
      lg.setAttribute("color", new THREE.Float32BufferAttribute(segCol, 3));
      const lines = new THREE.LineSegments(lg, new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.9 }));
      lines.visible = vehicle ? showVehicle : showPed;
      lines.renderOrder = 2;
      group.add(lines);

      const pg = new THREE.BufferGeometry();
      pg.setAttribute("position", new THREE.Float32BufferAttribute(pts, 3));
      pg.setAttribute("color", new THREE.Float32BufferAttribute(ptCol, 3));
      const points = new THREE.Points(pg, new THREE.PointsMaterial({ size: 5, sizeAttenuation: false, vertexColors: true }));
      points.visible = vehicle ? showVehicle : showPed;
      points.renderOrder = 3;
      group.add(points);
      pickablesRef.current.push({ points, keys });
    }
  }, [graph, index, showVehicle, showPed]);

  // Selection overlay + gizmo + route preview.
  const routeKeys = useMemo(() => {
    if (!graph || !index || routeStart === null || routeEnd === null) return null;
    return findRoute(graph, index, routeStart, routeEnd);
  }, [graph, index, routeStart, routeEnd]);

  useEffect(() => {
    const overlay = overlayRef.current;
    const gizmo = gizmoRef.current;
    const proxy = proxyRef.current;
    if (!overlay || !gizmo || !proxy) return;
    for (const c of [...overlay.children]) {
      overlay.remove(c);
      c.traverse((o) => {
        const m = o as THREE.Mesh;
        m.geometry?.dispose();
        (m.material as THREE.Material | undefined)?.dispose?.();
      });
    }
    const node = graph && index && selectedKey !== null ? graph.nodes[index.byKey.get(selectedKey) ?? -1] : undefined;
    if (node && tool === "select") {
      proxy.position.set(node.pos[0], node.pos[1], node.pos[2]);
      if (gizmo.object !== proxy) gizmo.attach(proxy);
    } else {
      gizmo.detach();
    }
    // Markers keep a constant on-screen size (scaled every frame by the render loop).
    const marker = (p: [number, number, number], color: number, r: number) => {
      const m = new THREE.Mesh(new THREE.SphereGeometry(r, 16, 12), new THREE.MeshBasicMaterial({ color, depthTest: false }));
      m.position.set(p[0], p[1], p[2] + 0.15);
      m.renderOrder = 6;
      m.userData.screenSized = true;
      overlay.add(m);
    };
    if (node && graph && index) {
      marker(node.pos, 0xffffff, 0.9);
      const seg: number[] = [];
      for (const l of node.links) {
        const o = graph.nodes[index.byKey.get(l.to) ?? -1];
        if (o) seg.push(node.pos[0], node.pos[1], node.pos[2] + 0.2, o.pos[0], o.pos[1], o.pos[2] + 0.2);
      }
      const g = new THREE.BufferGeometry();
      g.setAttribute("position", new THREE.Float32BufferAttribute(seg, 3));
      const lines = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color: 0xffffff, depthTest: false }));
      lines.renderOrder = 5;
      overlay.add(lines);
    }
    if (linkFrom !== null && graph && index) {
      const n = graph.nodes[index.byKey.get(linkFrom) ?? -1];
      if (n) marker(n.pos, 0x38bdf8, 1.1);
    }
    if (graph && index) {
      for (const [k, color] of [
        [routeStart, 0x22c55e],
        [routeEnd, 0xef4444],
      ] as const) {
        if (k === null) continue;
        const n = graph.nodes[index.byKey.get(k) ?? -1];
        if (n) marker(n.pos, color, 1.4);
      }
    }
    if (routeKeys && graph && index && routeKeys.length > 1) {
      const pts: number[] = [];
      for (let i = 0; i + 1 < routeKeys.length; i++) {
        for (const p of segmentPoints(graph, index, routeKeys[i]!, routeKeys[i + 1]!)) pts.push(p[0], p[1], p[2] + 0.4);
      }
      const g = new THREE.BufferGeometry();
      g.setAttribute("position", new THREE.Float32BufferAttribute(pts, 3));
      const line = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color: 0x38bdf8, depthTest: false }));
      line.renderOrder = 4;
      overlay.add(line);
      // Line width is fixed at 1px in WebGL, so also dot the route for visibility.
      const dots = new THREE.Points(
        g.clone(),
        new THREE.PointsMaterial({ color: 0x38bdf8, size: 7, sizeAttenuation: false, depthTest: false }),
      );
      dots.renderOrder = 4;
      overlay.add(dots);
    }
  }, [graph, index, selectedKey, linkFrom, routeStart, routeEnd, routeKeys, tool]);

  // ------------------------------------------------------------------ scenery (map IPLs)
  const regions = useMemo(() => {
    const map = new Map<string, { macroZone: string; sources: MapIplSource[] }>();
    const q = sceneryQuery.trim().toLowerCase();
    for (const src of filesCatalog?.ipl_sources ?? []) {
      // Only the original map (lighter): skip IPLs that live under modloader/.
      const where = `${src.file_path ?? ""}|${src.img_path ?? ""}`.replace(/\\/g, "/").toLowerCase();
      if (where.includes("/modloader/")) continue;
      if (q && !src.region.toLowerCase().includes(q) && !src.macro_zone.toLowerCase().includes(q)) continue;
      const e = map.get(src.region);
      if (e) e.sources.push(src);
      else map.set(src.region, { macroZone: src.macro_zone, sources: [src] });
    }
    return map;
  }, [filesCatalog, sceneryQuery]);

  const ensureProto = useCallback(async (model: string, txd: string): Promise<THREE.Group | null> => {
    const key = `${model}|${txd}`;
    if (protoCacheRef.current.has(key)) return protoCacheRef.current.get(key) ?? null;
    const pending = protoPendingRef.current.get(key);
    if (pending) return pending;
    const p = regionApi
      .getModelPreview(model, txd)
      .then((bundle) => {
        const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
          lightingMode: "studio",
          nightBlend: 0.85,
          wireframe: false,
          backfaceCulling: false,
          show2dfx: false,
          hiddenAtomics: new Set(),
        });
        sceneryDisposablesRef.current.push(...built.disposables);
        protoCacheRef.current.set(key, built.root);
        return built.root;
      })
      .catch(() => {
        protoCacheRef.current.set(key, null);
        return null;
      })
      .finally(() => protoPendingRef.current.delete(key));
    protoPendingRef.current.set(key, p);
    return p;
  }, []);

  const loadRegion = async (region: string, sources: MapIplSource[]) => {
    const scenery = sceneryRef.current;
    if (!scenery) return;
    setLoadingRegion(region);
    try {
      const instances = (await mapApi.loadIpls(sources)).filter((i) => !i.model_name.toLowerCase().startsWith("lod"));
      const group = new THREE.Group();
      group.name = `region:${region}`;
      scenery.add(group);
      regionGroupsRef.current.set(region, group);
      setLoadedRegions((s) => new Set(s).add(region));
      const catalogById = new Map((catalog?.models ?? []).map((m) => [m.id, m] as const));
      const byProto = new Map<string, typeof instances>();
      for (const inst of instances) {
        // Binary stream IPLs carry no TXD name: take it from the model's IDE entry.
        const txd = inst.txd_name || catalogById.get(inst.id)?.txd_name || inst.model_name;
        const key = `${inst.model_name.toLowerCase()}|${txd.toLowerCase()}`;
        const list = byProto.get(key);
        if (list) list.push(inst);
        else byProto.set(key, [inst]);
      }
      const jobs = [...byProto.entries()];
      let cursor = 0;
      const worker = async () => {
        while (cursor < jobs.length) {
          const [key, list] = jobs[cursor++]!;
          const [model, txd] = key.split("|") as [string, string];
          const proto = await ensureProto(model, txd);
          if (!proto || !regionGroupsRef.current.has(region)) continue;
          for (const inst of list) {
            const obj = proto.clone(true);
            obj.position.set(inst.pos[0], inst.pos[1], inst.pos[2]);
            obj.quaternion.set(-inst.rot[0], -inst.rot[1], -inst.rot[2], inst.rot[3]).normalize();
            group.add(obj);
          }
        }
      };
      await Promise.all([worker(), worker(), worker(), worker()]);
      // Centre the camera on the region if nothing else is selected.
      // Median position: a few far-away objects (interiors, LOD leftovers) must not skew the view.
      if (instances.length > 0 && selectedKeyRef.current === null) {
        const med = (vals: number[]) => vals.sort((a, b) => a - b)[Math.floor(vals.length / 2)] ?? 0;
        focusOn(
          [med(instances.map((i) => i.pos[0])), med(instances.map((i) => i.pos[1])), med(instances.map((i) => i.pos[2]))],
          260,
        );
      }
      notify("ok", `Cenário ${region}: ${instances.length.toLocaleString(uiLocale())} objetos.`);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingRegion(null);
    }
  };

  const unloadRegion = (region: string) => {
    const g = regionGroupsRef.current.get(region);
    if (g) sceneryRef.current?.remove(g);
    regionGroupsRef.current.delete(region);
    setLoadedRegions((s) => {
      const n = new Set(s);
      n.delete(region);
      return n;
    });
  };

  // ------------------------------------------------------------------ test actor
  const actorModels = useMemo(() => {
    const cat = actorKind === "vehicle" ? "Vehicle" : "Ped";
    const q = actorQuery.trim().toLowerCase();
    return (catalog?.models ?? [])
      // "null" is the placeholder ped slot (no DFF).
      .filter((m) => m.category === cat && m.model_name.toLowerCase() !== "null")
      .filter((m) => !q || m.model_name.toLowerCase().includes(q) || (m.game_display_name ?? "").toLowerCase().includes(q))
      .slice(0, 300);
  }, [catalog, actorKind, actorQuery]);
  // The list box shows its first row as selected when nothing is chosen, so treat it as chosen.
  const effectiveActor = actorModels.find((m) => m.model_name === actorModel) ?? actorModels[0];

  const stopActor = useCallback(() => {
    const run = runRef.current;
    if (run) {
      actorRootRef.current?.remove(run.holder);
      for (const d of run.disposables) d.dispose();
    }
    runRef.current = null;
    setRunning(false);
  }, []);

  useEffect(() => () => stopActor(), [stopActor]);

  const startActor = async () => {
    const g = graphRef.current;
    const idx = indexRef.current;
    const root = actorRootRef.current;
    if (!g || !idx || !root) return;
    const model: CatalogModel | undefined = effectiveActor;
    if (!model) {
      notify("err", `Escolha um ${actorKind === "vehicle" ? "carro" : "NPC"} na lista.`);
      return;
    }
    // Starting node and first leg.
    let route: number[] | null = null;
    let start: number | null = selectedKeyRef.current ?? routeStart;
    if (testMode === "route") {
      if (routeStart === null || routeEnd === null) {
        notify("err", "Defina o ponto de início e o destino (botões ao lado) para testar a rota.");
        return;
      }
      route = findRoute(g, idx, routeStart, routeEnd);
      if (!route || route.length < 2) {
        notify("err", "Não existe caminho entre o início e o destino (verifique ligações e mão única).");
        return;
      }
      start = route[0]!;
    }
    if (start === null) {
      notify("err", "Selecione um nó (ou defina o início) para o teste começar.");
      return;
    }
    const startNode = g.nodes[idx.byKey.get(start) ?? -1];
    if (!startNode) return;
    if (startNode.is_vehicle !== (actorKind === "vehicle")) {
      notify("err", actorKind === "vehicle" ? "Carros andam nas rotas de veículo: escolha um nó laranja." : "NPCs andam nas rotas de pedestre: escolha um nó verde.");
      return;
    }
    stopActor();
    setActorLoading(true);
    try {
      const bundle = await regionApi.getModelPreview(model.model_name.toLowerCase(), (model.txd_name || model.model_name).toLowerCase());
      const holder = new THREE.Group();
      const inner = new THREE.Group();
      holder.add(inner);
      const disposables: Array<{ dispose: () => void }> = [];
      let rig: PedRigInstance | null = null;
      if (actorKind === "ped") {
        rig = buildPedRig(bundle.clump, bundle.textures, false);
        rig.skeletonLines.visible = false;
        inner.add(rig.root);
        disposables.push(...rig.disposables);
        if (!walkAnimRef.current) {
          const pedIfp = catalog?.ifp_entries.find((e) => e.name.toLowerCase() === "ped.ifp");
          if (pedIfp) {
            for (const name of ["walk_civi", "walk_player"]) {
              try {
                walkAnimRef.current = await ifpApi.readAnimation({
                  filePath: pedIfp.file_path,
                  imgPath: pedIfp.img_path,
                  entryName: pedIfp.entry_name,
                  animName: name,
                });
                break;
              } catch {
                // try the next walk cycle
              }
            }
          }
        }
      } else {
        const hiddenAtomics = new Set<number>();
        for (const a of bundle.clump.atomics) {
          const fn = (bundle.clump.frames[a.frame_index]?.name ?? "").toLowerCase();
          if (fn.includes("_dam") || fn.includes("_vlo")) hiddenAtomics.add(a.index);
        }
        const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
          lightingMode: "studio",
          nightBlend: 0.85,
          wireframe: false,
          backfaceCulling: false,
          show2dfx: false,
          hiddenAtomics,
        });
        inner.add(built.root);
        disposables.push(...built.disposables);
      }
      // Stand the model on the path: its lowest point at the node height.
      if (rig && walkAnimRef.current) applyIfpPose(rig, walkAnimRef.current, 0, true);
      holder.updateMatrixWorld(true);
      const box = new THREE.Box3().setFromObject(inner);
      const baseZ = box.isEmpty() ? 0 : -box.min.z;
      root.add(holder);

      const queue = route ? route.slice(2) : [];
      const next = route ? route[1]! : wanderNext(g, idx, null, start);
      if (next === null) {
        root.remove(holder);
        notify("err", "Esse nó não tem ligações para seguir.");
        return;
      }
      const [from, to] = segmentPoints(g, idx, start, next) as [[number, number, number], [number, number, number]];
      runRef.current = { holder, rig, disposables, from, to, t: 0, prevKey: null, curKey: start, nextKey: next, queue, heading: Math.atan2(to[1] - from[1], to[0] - from[0]), baseZ };
      animTimeRef.current = 0;
      setRunning(true);
      if (followCamRef.current) focusOn(startNode.pos, actorKind === "ped" ? 14 : 30);
      if (actorKind === "ped" && !walkAnimRef.current) notify("ok", "Animação de caminhada não encontrada no ped.ifp: o NPC vai deslizar pela rota.");
    } catch (e) {
      notify("err", String(e));
    } finally {
      setActorLoading(false);
    }
  };

  const stepActor = useCallback((dt: number) => {
    const run = runRef.current;
    const g = graphRef.current;
    const idx = indexRef.current;
    if (!run || !g || !idx) return;
    const isPed = run.rig !== null;
    const v = isPed ? Math.min(speedRef.current, 6) : speedRef.current;
    let remaining = v * dt;
    for (let guard = 0; guard < 8 && remaining > 0; guard++) {
      const segLen = Math.max(0.01, Math.hypot(run.to[0] - run.from[0], run.to[1] - run.from[1], run.to[2] - run.from[2]));
      const left = segLen * (1 - run.t);
      if (remaining < left) {
        run.t += remaining / segLen;
        remaining = 0;
        break;
      }
      remaining -= left;
      // Arrived at nextKey: pick the following leg.
      const arrived = run.nextKey;
      if (arrived === null) break;
      let following: number | null;
      if (testModeRef.current === "route") following = run.queue.shift() ?? null;
      else following = wanderNext(g, idx, run.curKey, arrived);
      if (following === null) {
        run.t = 1;
        run.nextKey = null;
        break;
      }
      const pts = segmentPoints(g, idx, arrived, following);
      if (pts.length < 2) break;
      run.prevKey = run.curKey;
      run.curKey = arrived;
      run.nextKey = following;
      run.from = pts[0]!;
      run.to = pts[1]!;
      run.t = 0;
    }
    const p: [number, number, number] = [
      run.from[0] + (run.to[0] - run.from[0]) * run.t,
      run.from[1] + (run.to[1] - run.from[1]) * run.t,
      run.from[2] + (run.to[2] - run.from[2]) * run.t,
    ];
    const want = Math.atan2(run.to[1] - run.from[1], run.to[0] - run.from[0]);
    let d = want - run.heading;
    while (d > Math.PI) d -= 2 * Math.PI;
    while (d < -Math.PI) d += 2 * Math.PI;
    run.heading += d * Math.min(1, dt * (isPed ? 8 : 5));
    run.holder.position.set(p[0], p[1], p[2] + run.baseZ);
    // GTA models face +Y; heading is measured from +X.
    run.holder.rotation.set(0, 0, run.heading - Math.PI / 2);
    if (run.rig && walkAnimRef.current) {
      const anim = walkAnimRef.current;
      const dur = anim.tracks.reduce((mx, tr) => Math.max(mx, tr.frames[tr.frames.length - 1]?.time ?? 0), 0);
      if (dur > 0 && run.nextKey !== null) animTimeRef.current = (animTimeRef.current + dt * Math.max(0.4, v / 1.4)) % dur;
      applyIfpPose(run.rig, anim, animTimeRef.current, true);
    }
    if (followCamRef.current) {
      const cam = cameraRef.current;
      const orbit = orbitRef.current;
      if (cam && orbit) {
        const w = gtaToWorld(p);
        const delta = w.clone().sub(orbit.target);
        orbit.target.add(delta);
        cam.position.add(delta);
      }
    }
    if (run.nextKey === null && run.t >= 1) {
      setRunning(false);
    }
  }, []);
  const stepActorRef = useRef(stepActor);
  stepActorRef.current = stepActor;

  // ------------------------------------------------------------------ derived UI data
  const selectedNode: EditNode | null = graph && index && selectedKey !== null ? graph.nodes[index.byKey.get(selectedKey) ?? -1] ?? null : null;
  const changedAreas = useMemo(() => {
    if (!graph || !savedGraph || graph === savedGraph) return 0;
    return Math.max(1, undoStack.length);
  }, [graph, savedGraph, undoStack.length]);

  const editSelected = (patch: Partial<Omit<EditNode, "key" | "links">>) => {
    if (!graph || !index || selectedKey === null) return;
    commit(updateNode(graph, index, selectedKey, patch));
  };
  const setFlag = (bit: number, on: boolean) => {
    if (!selectedNode) return;
    editSelected({ flags: (on ? selectedNode.flags | bit : selectedNode.flags & ~bit) >>> 0 });
  };
  const setSelectedPos = (axis: 0 | 1 | 2, value: number) => {
    if (!graph || !index || !selectedNode || !Number.isFinite(value)) return;
    const pos = [...selectedNode.pos] as [number, number, number];
    pos[axis] = value;
    commit(moveNode(graph, index, selectedNode.key, pos));
  };

  const sourceSummary = useMemo(() => {
    const counts = { modloader: 0, img: 0, loose: 0, missing: 0 };
    for (const a of areas) counts[a.kind]++;
    return counts;
  }, [areas]);

  // ------------------------------------------------------------------ render
  return (
    <div className="flex h-full min-h-0 flex-col">
      {/* Toolbar */}
      <div className="flex shrink-0 flex-wrap items-center gap-1.5 border-b border-zinc-800 bg-zinc-900/80 px-3 py-1.5 text-xs">
        <Route className="h-4 w-4 text-amber-400" />
        <span className="mr-2 font-semibold text-zinc-100">Editor de Paths</span>
        {(
          [
            ["select", MousePointer2, "Selecionar / mover (1)"],
            ["add", Plus, "Adicionar nó (2): clique no mapa cria um nó ligado ao selecionado"],
            ["link", Link2, "Ligar nós (3): clique em dois nós"],
          ] as const
        ).map(([id, Icon, title]) => (
          <button
            key={id}
            onClick={() => {
              setTool(id);
              setLinkFrom(null);
            }}
            title={title}
            className={`flex items-center gap-1 rounded-md px-2 py-1 ${tool === id ? "bg-amber-500/20 text-amber-300" : "text-zinc-300 hover:bg-zinc-800"}`}
          >
            <Icon className="h-3.5 w-3.5" />
            {id === "select" ? "Selecionar" : id === "add" ? "Adicionar" : "Ligar"}
          </button>
        ))}
        {tool === "add" && !selectedNode && (
          <select
            value={addKind}
            onChange={(e) => setAddKind(e.target.value as "vehicle" | "ped")}
            className="rounded border border-zinc-700 bg-zinc-950 px-1.5 py-1 text-zinc-200"
            title="Tipo do nó novo quando nenhum nó está selecionado"
          >
            <option value="vehicle">Nó de veículo</option>
            <option value="ped">Nó de pedestre</option>
          </select>
        )}
        <div className="mx-1 h-4 w-px bg-zinc-800" />
        <button onClick={undo} disabled={undoStack.length === 0} title="Desfazer (Ctrl+Z)" className="rounded p-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30">
          <Undo2 className="h-3.5 w-3.5" />
        </button>
        <button onClick={redo} disabled={redoStack.length === 0} title="Refazer (Ctrl+Y)" className="rounded p-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30">
          <Redo2 className="h-3.5 w-3.5" />
        </button>
        <div className="ml-auto flex items-center gap-1.5">
          {dirty && <span className="text-[11px] text-amber-300">Alterações não salvas</span>}
          <button
            onClick={() => void handleLoad()}
            disabled={loading}
            title="Recarregar os nodes*.dat do jogo"
            className="flex items-center gap-1 rounded-md border border-zinc-700 px-2 py-1 text-zinc-200 hover:bg-zinc-800 disabled:opacity-40"
          >
            {loading ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <RefreshCw className="h-3.5 w-3.5" />}
            {graph ? "Recarregar" : "Carregar paths"}
          </button>
          <button
            onClick={() => void handleSave("img")}
            disabled={!dirty || saving !== null}
            title="Substituir os nodes*.dat alterados no models/gta3.img (com backup)"
            className="flex items-center gap-1 rounded-md bg-amber-500 px-2.5 py-1 font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-35"
          >
            {saving === "img" ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Save className="h-3.5 w-3.5" />}
            Salvar no gta3.img
          </button>
          <button
            onClick={() => void handleSave("modloader")}
            disabled={!dirty || saving !== null}
            title="Gravar os nodes*.dat alterados em modloader/gta-studio/gta3.img/"
            className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950 disabled:opacity-35"
          >
            {saving === "modloader" ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Package className="h-3.5 w-3.5" />}
            Salvar no ModLoader
          </button>
        </div>
      </div>

      <div className="flex min-h-0 flex-1">
        {/* Left: layers, scenery, test */}
        <aside className="flex w-72 shrink-0 flex-col overflow-y-auto border-r border-zinc-800 bg-zinc-900/60 p-2.5 text-xs">
          <section className="space-y-1.5">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">Rotas</h3>
            {!catalog?.root_dir ? (
              <p className="text-zinc-500">Selecione a pasta do GTA no topo para carregar os paths.</p>
            ) : graph ? (
              <p className="text-[11px] text-zinc-500">
                {graph.nodes.filter((n) => n.is_vehicle).length.toLocaleString(uiLocale())} nós de veículo ·{" "}
                {graph.nodes.filter((n) => !n.is_vehicle).length.toLocaleString(uiLocale())} de pedestre · fontes: {sourceSummary.img} gta3.img
                {sourceSummary.modloader ? `, ${sourceSummary.modloader} ModLoader` : ""}
                {sourceSummary.loose ? `, ${sourceSummary.loose} data/Paths` : ""}
              </p>
            ) : (
              <p className="text-zinc-500">{loading ? "Carregando…" : "Clique em Carregar paths."}</p>
            )}
            <label className="flex items-center gap-2 text-zinc-200">
              <input type="checkbox" checked={showVehicle} onChange={(e) => setShowVehicle(e.target.checked)} className="accent-amber-500" />
              <Car className="h-3.5 w-3.5 text-amber-400" /> Veículos
            </label>
            <label className="flex items-center gap-2 text-zinc-200">
              <input type="checkbox" checked={showPed} onChange={(e) => setShowPed(e.target.checked)} className="accent-amber-500" />
              <Footprints className="h-3.5 w-3.5 text-green-400" /> Pedestres
            </label>
            <div className="flex flex-wrap gap-x-2 gap-y-0.5 text-[10px] text-zinc-500">
              <Legend color="#f59e0b" label="rua" />
              <Legend color="#f97316" label="rodovia" />
              <Legend color="#a855f7" label="mão única" />
              <Legend color="#ef4444" label="emergência" />
              <Legend color="#22d3ee" label="barcos" />
              <Legend color="#4ade80" label="pedestres" />
            </div>
            <div className="flex items-center gap-1">
              <input value={gotoX} onChange={(e) => setGotoX(e.target.value)} placeholder="X" className="w-16 rounded border border-zinc-800 bg-zinc-950 px-1.5 py-1 text-zinc-100" />
              <input value={gotoY} onChange={(e) => setGotoY(e.target.value)} placeholder="Y" className="w-16 rounded border border-zinc-800 bg-zinc-950 px-1.5 py-1 text-zinc-100" />
              <button
                onClick={() => {
                  const x = Number(gotoX.replace(",", "."));
                  const y = Number(gotoY.replace(",", "."));
                  if (Number.isFinite(x) && Number.isFinite(y)) focusOn([x, y, 15], 220);
                }}
                className="flex items-center gap-1 rounded px-2 py-1 text-amber-400 hover:bg-amber-500/15"
              >
                <Crosshair className="h-3 w-3" /> Ir
              </button>
            </div>
          </section>

          <section className="mt-3 space-y-1.5 border-t border-zinc-800 pt-2.5">
            <button onClick={() => setSceneryOpen((v) => !v)} className="flex w-full items-center gap-1 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              {sceneryOpen ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
              Cenário do mapa ({loadedRegions.size})
            </button>
            {sceneryOpen && (
              <>
                <p className="text-[10px] text-zinc-500">Mapa original do jogo (sem ModLoader, mais leve). Carregue as regiões que quiser ver.</p>
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2 top-1.5 h-3.5 w-3.5 text-zinc-500" />
                  <input
                    value={sceneryQuery}
                    onChange={(e) => setSceneryQuery(e.target.value)}
                    placeholder="Filtrar região (LAe, SFn, country…)"
                    className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-zinc-100 placeholder-zinc-500"
                  />
                </div>
                <div className="max-h-56 space-y-0.5 overflow-y-auto">
                  {[...regions.entries()].map(([region, info]) => {
                    const loaded = loadedRegions.has(region);
                    return (
                      <div key={region} className="flex items-center justify-between rounded px-1.5 py-1 hover:bg-zinc-800/60">
                        <span className="min-w-0 truncate">
                          <span className="font-mono font-semibold text-amber-400">{region}</span>
                          <span className="ml-1 text-[10px] text-zinc-500">{info.macroZone}</span>
                        </span>
                        {loaded ? (
                          <button onClick={() => unloadRegion(region)} className="shrink-0 rounded px-1.5 text-[10px] text-rose-300 hover:bg-rose-500/15">
                            Remover
                          </button>
                        ) : (
                          <button
                            disabled={loadingRegion !== null}
                            onClick={() => void loadRegion(region, info.sources)}
                            className="shrink-0 rounded bg-amber-500/15 px-1.5 text-[10px] font-semibold text-amber-300 hover:bg-amber-500 hover:text-zinc-950 disabled:opacity-40"
                          >
                            {loadingRegion === region ? <Loader2 className="h-3 w-3 animate-spin" /> : "Carregar"}
                          </button>
                        )}
                      </div>
                    );
                  })}
                  {regions.size === 0 && <p className="text-zinc-500">{filesCatalog ? "Nenhuma região." : "Carregando lista de regiões…"}</p>}
                </div>
              </>
            )}
          </section>

          <section className="mt-3 space-y-2 border-t border-zinc-800 pt-2.5">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">Testar com carro ou NPC</h3>
            <div className="grid grid-cols-2 gap-1">
              {(["vehicle", "ped"] as const).map((k) => (
                <button
                  key={k}
                  onClick={() => {
                    setActorKind(k);
                    setActorModel("");
                  }}
                  className={`flex items-center justify-center gap-1 rounded-md py-1 ${actorKind === k ? "bg-amber-500/20 text-amber-300" : "bg-zinc-950 text-zinc-300 hover:bg-zinc-800"}`}
                >
                  {k === "vehicle" ? <Car className="h-3.5 w-3.5" /> : <Footprints className="h-3.5 w-3.5" />}
                  {k === "vehicle" ? "Carro" : "NPC"}
                </button>
              ))}
            </div>
            <input
              value={actorQuery}
              onChange={(e) => setActorQuery(e.target.value)}
              placeholder={actorKind === "vehicle" ? "Buscar carro (admiral, taxi…)" : "Buscar NPC (male01, bfyri…)"}
              className="w-full rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-100 placeholder-zinc-500"
            />
            <select
              value={effectiveActor?.model_name ?? ""}
              onChange={(e) => setActorModel(e.target.value)}
              size={5}
              className="w-full rounded border border-zinc-800 bg-zinc-950 px-1 py-1 font-mono text-[11px] text-zinc-200"
            >
              {actorModels.map((m) => (
                <option key={m.id} value={m.model_name}>
                  {m.model_name}
                  {m.game_display_name ? ` — ${m.game_display_name}` : ""}
                </option>
              ))}
            </select>
            <div className="grid grid-cols-2 gap-1">
              {(["route", "wander"] as const).map((m) => (
                <button
                  key={m}
                  onClick={() => setTestMode(m)}
                  className={`rounded-md py-1 ${testMode === m ? "bg-sky-500/20 text-sky-300" : "bg-zinc-950 text-zinc-300 hover:bg-zinc-800"}`}
                >
                  {m === "route" ? "Rota A → B" : "Passear"}
                </button>
              ))}
            </div>
            {testMode === "route" ? (
              <div className="space-y-1">
                <div className="flex items-center gap-1">
                  <button
                    onClick={() => setTool("routeStart")}
                    className={`flex-1 rounded px-2 py-1 text-left ${tool === "routeStart" ? "bg-green-500/25 text-green-200" : "bg-zinc-950 text-zinc-300 hover:bg-zinc-800"}`}
                  >
                    Início: {routeStart !== null ? keyLabel(routeStart) : "clique para escolher"}
                  </button>
                </div>
                <button
                  onClick={() => setTool("routeEnd")}
                  className={`w-full rounded px-2 py-1 text-left ${tool === "routeEnd" ? "bg-rose-500/25 text-rose-200" : "bg-zinc-950 text-zinc-300 hover:bg-zinc-800"}`}
                >
                  Destino: {routeEnd !== null ? keyLabel(routeEnd) : "clique para escolher"}
                </button>
                {routeStart !== null && routeEnd !== null && (
                  <p className={`text-[10px] ${routeKeys ? "text-sky-300" : "text-rose-300"}`}>
                    {routeKeys ? `Rota com ${routeKeys.length} nós (linha azul).` : "Sem caminho entre esses nós."}
                  </p>
                )}
              </div>
            ) : (
              <p className="text-[10px] text-zinc-500">Começa no nó selecionado e escolhe ligações aleatórias, como o tráfego do jogo.</p>
            )}
            <label className="block text-[11px] text-zinc-400">
              Velocidade: {speed} m/s {actorKind === "ped" && <span className="text-zinc-500">(NPC até 6)</span>}
              <input type="range" min={1} max={40} value={speed} onChange={(e) => setSpeed(Number(e.target.value))} className="w-full accent-amber-500" />
            </label>
            <label className="flex items-center gap-2 text-zinc-300">
              <input type="checkbox" checked={followCam} onChange={(e) => setFollowCam(e.target.checked)} className="accent-amber-500" />
              Câmera segue
            </label>
            {running ? (
              <button onClick={stopActor} className="flex w-full items-center justify-center gap-1 rounded-md bg-rose-500/80 py-1.5 font-semibold text-white hover:bg-rose-500">
                <Square className="h-3.5 w-3.5" /> Parar teste
              </button>
            ) : (
              <button
                onClick={() => void startActor()}
                disabled={!graph || actorLoading}
                className="flex w-full items-center justify-center gap-1 rounded-md bg-sky-500 py-1.5 font-semibold text-zinc-950 hover:bg-sky-400 disabled:opacity-40"
              >
                {actorLoading ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Play className="h-3.5 w-3.5" />}
                Iniciar teste
              </button>
            )}
          </section>
        </aside>

        {/* Viewport */}
        <div className="relative min-w-0 flex-1">
          <div ref={containerRef} className="absolute inset-0" />
          <div className="pointer-events-none absolute left-2 top-2 rounded bg-zinc-950/80 px-2 py-1 text-[11px] text-zinc-300">
            {tool === "select" && "Clique num nó para selecionar · arraste as setas para mover · duplo clique foca"}
            {tool === "add" && (selectedNode ? "Clique no mapa para criar um nó ligado ao selecionado (ou num nó para ligar)" : "Clique no mapa para criar um nó")}
            {tool === "link" && (linkFrom === null ? "Clique no primeiro nó" : `Ligar ${keyLabel(linkFrom)} a… (clique no próximo nó)`)}
            {tool === "routeStart" && "Clique no nó de início do teste"}
            {tool === "routeEnd" && "Clique no nó de destino do teste"}
          </div>
          {!graph && (
            <div className="absolute inset-0 flex items-center justify-center">
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/90 p-5 text-center text-xs text-zinc-400">
                {loading ? (
                  <span className="flex items-center gap-2">
                    <Loader2 className="h-4 w-4 animate-spin text-amber-400" /> Lendo os 64 arquivos nodes*.dat…
                  </span>
                ) : (
                  "Carregue os paths para ver e editar as rotas."
                )}
              </div>
            </div>
          )}
        </div>

        {/* Right: inspector */}
        <aside className="flex w-72 shrink-0 flex-col overflow-y-auto border-l border-zinc-800 bg-zinc-900/60 p-2.5 text-xs">
          {!selectedNode || !graph || !index ? (
            <div className="space-y-2 text-zinc-500">
              <p>Nenhum nó selecionado.</p>
              <ul className="list-disc space-y-1 pl-4 text-[11px]">
                <li><strong>Selecionar</strong>: clique num nó e arraste as setas para mover.</li>
                <li><strong>Adicionar</strong>: com um nó selecionado, cada clique no mapa cria um nó ligado a ele — dá para desenhar uma rua clicando em sequência.</li>
                <li><strong>Ligar</strong>: clique em dois nós para ligá-los.</li>
                <li><strong>Delete</strong> apaga o nó selecionado; <strong>Ctrl+Z</strong> desfaz.</li>
              </ul>
              {changedAreas > 0 && <p className="text-amber-300">Salve no gta3.img ou no ModLoader para o jogo usar as mudanças.</p>}
            </div>
          ) : (
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <div>
                  <div className="font-mono text-sm font-bold text-zinc-100">{keyLabel(selectedNode.key)}</div>
                  <div className={`text-[11px] ${selectedNode.is_vehicle ? "text-amber-300" : "text-green-300"}`}>
                    {selectedNode.is_vehicle ? "Nó de veículo" : "Nó de pedestre"} · rede {selectedNode.flood_fill}
                  </div>
                </div>
                <button onClick={deleteSelected} title="Excluir nó (Delete)" className="rounded p-1.5 text-rose-300 hover:bg-rose-500/15">
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>

              <div className="grid grid-cols-3 gap-1">
                {(["X", "Y", "Z"] as const).map((label, axis) => (
                  <label key={label} className="text-[10px] text-zinc-500">
                    {label}
                    <NumberField value={selectedNode.pos[axis]!} step={0.125} onCommit={(v) => setSelectedPos(axis as 0 | 1 | 2, v)} />
                  </label>
                ))}
              </div>
              <label className="block text-[10px] text-zinc-500">
                Largura do caminho (m)
                <NumberField value={selectedNode.width} step={0.125} onCommit={(v) => editSelected({ width: Math.max(0, Math.min(31.875, v)) })} />
              </label>

              {selectedNode.is_vehicle ? (
                <div className="space-y-1">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">Propriedades</div>
                  {(
                    [
                      [NODE_FLAGS.highway, "Rodovia"],
                      [NODE_FLAGS.emergency, "Só veículos de emergência"],
                      [NODE_FLAGS.boats, "Rota de barcos"],
                      [NODE_FLAGS.roadblock, "Bloqueio policial"],
                      [NODE_FLAGS.parking, "Estacionamento"],
                      [NODE_FLAGS.dontWander, "Tráfego não passeia por aqui"],
                    ] as const
                  ).map(([bit, label]) => (
                    <label key={bit} className="flex items-center gap-2 text-zinc-200">
                      <input type="checkbox" checked={(selectedNode.flags & bit) !== 0} onChange={(e) => setFlag(bit, e.target.checked)} className="accent-amber-500" />
                      {label}
                    </label>
                  ))}
                  <label className="block text-[10px] text-zinc-500">
                    Densidade de tráfego
                    <select
                      value={(selectedNode.flags >> 4) & 3}
                      onChange={(e) => editSelected({ flags: ((selectedNode.flags & ~(3 << 4)) | (Number(e.target.value) << 4)) >>> 0 })}
                      className="mt-0.5 w-full rounded border border-zinc-800 bg-zinc-950 px-1.5 py-1 text-zinc-100"
                    >
                      <option value={0}>Cheia</option>
                      <option value={1}>Alta</option>
                      <option value={2}>Média</option>
                      <option value={3}>Baixa</option>
                    </select>
                  </label>
                </div>
              ) : null}
              <label className="block text-[10px] text-zinc-500">
                Chance de spawn (0-15)
                <NumberField
                  value={(selectedNode.flags >> 16) & 15}
                  step={1}
                  onCommit={(v) => editSelected({ flags: ((selectedNode.flags & ~(15 << 16)) | ((Math.max(0, Math.min(15, Math.round(v))) & 15) << 16)) >>> 0 })}
                />
              </label>

              <div className="space-y-1">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">Ligações ({selectedNode.links.length}/15)</div>
                {selectedNode.links.length === 0 && <p className="text-zinc-500">Nenhuma. Use Ligar ou Adicionar.</p>}
                {selectedNode.links.map((l) => {
                  const other = graph.nodes[index.byKey.get(l.to) ?? -1];
                  const nv = l.navi !== null ? graph.navis[index.naviByKey.get(l.navi) ?? -1] : undefined;
                  const lanes = nv ? lanesToward(nv, l.to) : null;
                  const setLanes = (fwd: number, back: number) => {
                    if (!nv) return;
                    const along = nv.target === l.to ? fwd : back;
                    const against = nv.target === l.to ? back : fwd;
                    commit(updateNavi(graph, index, nv.key, navi.with(nv.flags, { right: along, left: against })));
                  };
                  return (
                    <div key={l.to} className="space-y-1 rounded border border-zinc-800 bg-zinc-950 p-1.5">
                      <div className="flex items-center justify-between">
                        <button onClick={() => other && setSelectedKey(other.key)} className="font-mono text-[11px] text-sky-300 hover:underline">
                          → {keyLabel(l.to)}
                        </button>
                        <span className="text-[10px] text-zinc-500">{l.length} m</span>
                        <button
                          onClick={() => commit(unlinkNodes(graph, index, selectedNode.key, l.to))}
                          title="Remover ligação"
                          className="rounded p-0.5 text-zinc-500 hover:bg-rose-500/15 hover:text-rose-300"
                        >
                          <Unlink className="h-3.5 w-3.5" />
                        </button>
                      </div>
                      {nv && lanes && (
                        <div className="grid grid-cols-3 gap-1 text-[10px] text-zinc-500">
                          <label>
                            Faixas →
                            <select value={lanes.fwd} onChange={(e) => setLanes(Number(e.target.value), lanes.back)} className="w-full rounded border border-zinc-800 bg-zinc-900 text-zinc-100">
                              {[0, 1, 2, 3, 4].map((n) => (
                                <option key={n} value={n}>{n}</option>
                              ))}
                            </select>
                          </label>
                          <label>
                            Faixas ←
                            <select value={lanes.back} onChange={(e) => setLanes(lanes.fwd, Number(e.target.value))} className="w-full rounded border border-zinc-800 bg-zinc-900 text-zinc-100">
                              {[0, 1, 2, 3, 4].map((n) => (
                                <option key={n} value={n}>{n}</option>
                              ))}
                            </select>
                          </label>
                          <label>
                            Semáforo
                            <select
                              value={navi.trafficLight(nv.flags)}
                              onChange={(e) => commit(updateNavi(graph, index, nv.key, navi.with(nv.flags, { trafficLight: Number(e.target.value) })))}
                              className="w-full rounded border border-zinc-800 bg-zinc-900 text-zinc-100"
                            >
                              <option value={0}>não</option>
                              <option value={1}>ciclo 1</option>
                              <option value={2}>ciclo 2</option>
                            </select>
                          </label>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
              <button
                onClick={() => focusOn(selectedNode.pos, 45)}
                className="flex w-full items-center justify-center gap-1 rounded-md border border-zinc-700 py-1 text-zinc-300 hover:bg-zinc-800"
              >
                <Crosshair className="h-3.5 w-3.5" /> Focar câmera
              </button>
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}

function round3(v: number): number {
  // Positions are stored ×8 in the file; keep the editor on that grid.
  return Math.round(v * 8) / 8;
}

function Legend({ color, label }: { color: string; label: string }) {
  return (
    <span className="flex items-center gap-1">
      <span className="h-2 w-2 rounded-full" style={{ backgroundColor: color }} />
      {label}
    </span>
  );
}

/** Number input that commits on blur/Enter so typing does not create an undo step per key. */
function NumberField({ value, step, onCommit }: { value: number; step: number; onCommit: (v: number) => void }) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = () => {
    const v = Number(text.replace(",", "."));
    if (Number.isFinite(v) && v !== value) onCommit(v);
    else setText(String(value));
  };
  return (
    <input
      value={text}
      step={step}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") (e.target as HTMLInputElement).blur();
      }}
      className="mt-0.5 w-full rounded border border-zinc-800 bg-zinc-950 px-1.5 py-1 font-mono text-zinc-100"
    />
  );
}
