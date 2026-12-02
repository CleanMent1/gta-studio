import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { open, save } from "../i18n/dialog";
import {
  AlertTriangle,
  Bone,
  Box,
  CheckCircle2,
  Download,
  Eye,
  FileUp,
  FolderOpen,
  Layers,
  Paintbrush,
  Play,
  Plus,
  Redo2,
  RefreshCw,
  Save,
  Search,
  ShieldCheck,
  Sliders,
  Sparkles,
  Square,
  Undo2,
  UserPlus,
  Wand2,
  X,
} from "lucide-react";
import {
  rigApi,
  type RigStudioDto,
  type MeshSculptOp,
  type SkinWeightOp,
} from "../api/rigApi";
import { ConvertSkeletonModal, OverlaySkinModal } from "./RigCharacterModals";
import { ifpApi } from "../api/ifpApi";
import type { GameCatalog } from "../types/catalog";
import type { DecodedRgbaTexture, DffClump } from "../types/viewport";
import type { IfpAnimation } from "../types/ifp";
import {
  buildColSceneGraph,
  buildDffSceneGraph,
} from "../utils/threeBuilders";
import {
  applyIfpPose,
  buildPedRig,
  resetRigPose,
  updateSkeletonOverlay,
  type PedRigInstance,
} from "../utils/skinningEngine";

interface RiggingStudioViewProps {
  catalog: GameCatalog | null;
  onToast: (kind: "ok" | "err", text: string) => void;
}

type StudioPanelTab = "skeleton" | "weights" | "sculpt" | "collision";
type SculptToolMode = "inflate" | "deflate" | "grab" | "smooth";

const QUICK_MODELS = [
  { label: "Big Smoke (Ped)", name: "smoke", kind: "ped" },
  { label: "Sweet (Ped)", name: "sweet", kind: "ped" },
  { label: "Ryder (Ped)", name: "ryder", kind: "ped" },
  { label: "Grove Fam1 (Ped)", name: "fam1", kind: "ped" },
  { label: "Ballas1 (Ped)", name: "ballas1", kind: "ped" },
  { label: "Infernus (Carro)", name: "infernus", kind: "vehicle" },
  { label: "Elegy (Carro)", name: "elegy", kind: "vehicle" },
  { label: "Barril (Objeto)", name: "barrel4", kind: "object" },
];

const VEHICLE_DUMMY_PRESETS = [
  { name: "headlights", pos: [0.65, 2.1, 0.35] as [number, number, number] },
  { name: "taillights", pos: [0.65, -2.1, 0.4] as [number, number, number] },
  { name: "exhaust", pos: [-0.45, -2.15, 0.15] as [number, number, number] },
  { name: "wheel_rf_dummy", pos: [0.85, 1.35, 0.35] as [number, number, number] },
  { name: "wheel_lf_dummy", pos: [-0.85, 1.35, 0.35] as [number, number, number] },
  { name: "ped_frontseat", pos: [-0.4, -0.1, 0.45] as [number, number, number] },
];

const TEST_IFP_PRESETS = [
  { label: "Caminhar (WALK_civi)", ifp: "ped.ifp", anim: "WALK_civi" },
  { label: "Correr (RUN_civi)", ifp: "ped.ifp", anim: "RUN_civi" },
  { label: "Parado (IDLE_stance)", ifp: "ped.ifp", anim: "IDLE_stance" },
  { label: "Luta (FIGHTA_1)", ifp: "ped.ifp", anim: "FIGHTA_1" },
  { label: "Conversar (IDLE_chat)", ifp: "ped.ifp", anim: "IDLE_chat" },
];

const COL_SURFACE_MATERIALS = [
  { id: 0, label: "0 — Padrão / Neutro" },
  { id: 1, label: "1 — Asfalto / Concreto" },
  { id: 4, label: "4 — Metal / Lataria" },
  { id: 9, label: "9 — Madeira" },
  { id: 22, label: "22 — Terra / Areia" },
  { id: 45, label: "45 — Vidro" },
];

/** Map skin weight 0..1 to a vivid Blue -> Cyan -> Green -> Yellow -> Red heatmap color. */
function weightToHeatmapRgb(w: number): [number, number, number] {
  const t = Math.max(0, Math.min(1, w));
  if (t <= 0.001) return [0.12, 0.16, 0.28];
  if (t < 0.25) {
    const k = t / 0.25;
    return [0.05, 0.2 + 0.65 * k, 0.75 + 0.25 * k];
  }
  if (t < 0.5) {
    const k = (t - 0.25) / 0.25;
    return [0.05 + 0.1 * k, 0.85, 1.0 - 0.75 * k];
  }
  if (t < 0.75) {
    const k = (t - 0.5) / 0.25;
    return [0.15 + 0.85 * k, 0.85 + 0.1 * k, 0.1];
  }
  const k = (t - 0.75) / 0.25;
  return [1.0, 0.95 - 0.8 * k, 0.1];
}

/** Build a heatmap BufferGeometry mesh showing vertex skin weights for a specific bone index. */
function buildWeightHeatmapGroup(
  clump: DffClump,
  selectedBoneIndex: number,
): { group: THREE.Group; disposables: Array<{ dispose: () => void }> } {
  const group = new THREE.Group();
  group.name = "weight_heatmap_group";
  const disposables: Array<{ dispose: () => void }> = [];

  for (const g of clump.geometries) {
    if (!g.skin || g.vertex_count === 0) continue;
    const indices: number[] = [];
    for (const sp of g.splits) {
      for (const idx of sp.indices) indices.push(idx);
    }
    if (indices.length === 0) continue;

    const geom = new THREE.BufferGeometry();
    geom.setAttribute("position", new THREE.Float32BufferAttribute(g.positions, 3));
    if (g.normals.length === g.positions.length) {
      geom.setAttribute("normal", new THREE.Float32BufferAttribute(g.normals, 3));
    }
    const colors = new Float32Array(g.vertex_count * 3);
    for (let v = 0; v < g.vertex_count; v++) {
      let wSum = 0;
      for (let k = 0; k < 4; k++) {
        if ((g.skin.bone_indices[v * 4 + k] ?? 255) === selectedBoneIndex) {
          wSum += g.skin.bone_weights[v * 4 + k] ?? 0;
        }
      }
      const [r, gr, b] = weightToHeatmapRgb(wSum);
      colors[v * 3] = r;
      colors[v * 3 + 1] = gr;
      colors[v * 3 + 2] = b;
    }
    geom.setAttribute("color", new THREE.BufferAttribute(colors, 3));
    geom.setIndex(indices);
    if (g.normals.length !== g.positions.length) geom.computeVertexNormals();

    const mat = new THREE.MeshLambertMaterial({
      vertexColors: true,
      side: THREE.DoubleSide,
    });
    const mesh = new THREE.Mesh(geom, mat);
    group.add(mesh);
    disposables.push(geom, mat);
  }
  return { group, disposables };
}

export function RiggingStudioView({ catalog, onToast }: RiggingStudioViewProps) {
  const [dto, setDto] = useState<RigStudioDto | null>(null);
  const [busy, setBusy] = useState(false);
  const [panelTab, setPanelTab] = useState<StudioPanelTab>("skeleton");

  // Loader bar
  const [searchQuery, setSearchQuery] = useState("smoke");
  const [preferModloader, setPreferModloader] = useState(true);

  // Viewport toggles
  const [showSkeleton, setShowSkeleton] = useState(true);
  const [showCollision, setShowCollision] = useState(true);
  const [wireframe, setWireframe] = useState(false);
  const [showWeightHeatmap, setShowWeightHeatmap] = useState(false);
  const [interactiveBrushEnabled, setInteractiveBrushEnabled] = useState(false);

  // Skeleton editing state
  const [boneFilter, setBoneFilter] = useState("");
  const [selectedBoneIdx, setSelectedBoneIdx] = useState<number>(0);
  const [selectedFrameIdx, setSelectedFrameIdx] = useState<number>(0);
  const [deltaPos, setDeltaPos] = useState<[number, number, number]>([0, 0, 0]);
  const [deltaRot, setDeltaRot] = useState<[number, number, number]>([0, 0, 0]);
  const [deltaScale, setDeltaScale] = useState<[number, number, number]>([1, 1, 1]);
  const [syncSkinBind, setSyncSkinBind] = useState(true);
  const [deformMeshWithBone, setDeformMeshWithBone] = useState(true);
  const [newDummyName, setNewDummyName] = useState("custom_dummy");
  const [newDummyPos, setNewDummyPos] = useState<[number, number, number]>([0, 0, 0.5]);

  // Weight painting state
  const [paintRadius, setPaintRadius] = useState(0.22);
  const [paintWeight, setPaintWeight] = useState(1.0);
  const [paintStrength, setPaintStrength] = useState(0.75);
  const [autoRigSharpness, setAutoRigSharpness] = useState(5.5);
  const [remapTargetBone, setRemapTargetBone] = useState<number>(1);

  // Sculpt & modeling state
  const [sculptMode, setSculptMode] = useState<SculptToolMode>("inflate");
  const [sculptRadius, setSculptRadius] = useState(0.18);
  const [sculptStrength, setSculptStrength] = useState(0.035);
  const [sculptSymmetryX, setSculptSymmetryX] = useState(true);
  const [grabAxis, setGrabAxis] = useState<[number, number, number]>([0, 0, 0.05]);
  const [propScale, setPropScale] = useState(1.15);

  // Collision & ModLoader Save state
  const [colSurfaceMat, setColSurfaceMat] = useState(0);
  const [saveModFolder, setSaveModFolder] = useState("meu-mod-3d");
  const [saveFileStem, setSaveFileStem] = useState("");
  const [alsoSaveCol, setAlsoSaveCol] = useState(false);
  const [alsoSaveTxd, setAlsoSaveTxd] = useState(false);

  // External Character Skeleton Converter & Skin Overlay Modals
  const [showConvertModal, setShowConvertModal] = useState(false);
  const [showOverlayModal, setShowOverlayModal] = useState(false);

  // OBJ Import Modal state
  const [showObjModal, setShowObjModal] = useState(false);
  const [objPath, setObjPath] = useState("");
  const [objModelName, setObjModelName] = useState("custom_ped");
  const [objKind, setObjKind] = useState<"ped" | "vehicle" | "object">("ped");
  const [objUpAxis, setObjUpAxis] = useState<"y" | "z">("y");
  const [objDonorPed, setObjDonorPed] = useState("smoke");
  const [objDefaultTex, setObjDefaultTex] = useState("");
  const [objScale, setObjScale] = useState(1.0);
  const [objFitSkeleton, setObjFitSkeleton] = useState(true);
  const [objEmbedCol, setObjEmbedCol] = useState(false);

  // Live IFP animation tester
  const [testAnim, setTestAnim] = useState<IfpAnimation | null>(null);
  const [testAnimLabel, setTestAnimLabel] = useState<string>("");
  const [animPlaying, setAnimPlaying] = useState(false);
  const animTimeRef = useRef(0);

  // Three.js refs
  const canvasHostRef = useRef<HTMLDivElement | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const modelRootRef = useRef<THREE.Group | null>(null);
  const colRootRef = useRef<THREE.Group | null>(null);
  const jointRootRef = useRef<THREE.Group | null>(null);
  const brushPreviewRef = useRef<THREE.Mesh | null>(null);
  const pedRigRef = useRef<PedRigInstance | null>(null);
  const disposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const hasFramedRef = useRef(false);

  // Keep latest state accessible to Three.js pointer event handlers without recreating WebGL context
  const interactionRef = useRef({
    panelTab,
    interactiveBrushEnabled,
    sculptMode,
    sculptRadius,
    sculptStrength,
    sculptSymmetryX,
    grabAxis,
    paintRadius,
    paintWeight,
    paintStrength,
    selectedBoneIdx,
    busy,
  });
  useEffect(() => {
    interactionRef.current = {
      panelTab,
      interactiveBrushEnabled,
      sculptMode,
      sculptRadius,
      sculptStrength,
      sculptSymmetryX,
      grabAxis,
      paintRadius,
      paintWeight,
      paintStrength,
      selectedBoneIdx,
      busy,
    };
  }, [
    panelTab,
    interactiveBrushEnabled,
    sculptMode,
    sculptRadius,
    sculptStrength,
    sculptSymmetryX,
    grabAxis,
    paintRadius,
    paintWeight,
    paintStrength,
    selectedBoneIdx,
    busy,
  ]);

  const animPlayingRef = useRef(animPlaying);
  const testAnimRef = useRef(testAnim);
  useEffect(() => {
    animPlayingRef.current = animPlaying;
    testAnimRef.current = testAnim;
  }, [animPlaying, testAnim]);

  const applyDto = useCallback((next: RigStudioDto) => {
    setDto(next);
    if (next.model_name) {
      setSaveFileStem(next.model_name);
    }
    const isSkinned = next.inspection?.is_skinned ?? false;
    setAlsoSaveCol(!isSkinned);
  }, []);

  // Load initial state if session already exists
  useEffect(() => {
    rigApi
      .getState()
      .then((st) => {
        if (st.clump) applyDto(st);
      })
      .catch(() => {});
  }, [applyDto]);

  // Auto-enable heatmap when entering Weights tab
  useEffect(() => {
    if (panelTab === "weights") {
      setShowWeightHeatmap(true);
    } else if (panelTab === "skeleton") {
      setShowWeightHeatmap(false);
    }
  }, [panelTab]);

  // Model search suggestions from catalog
  const modelSuggestions = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!catalog || q.length < 2) return [];
    return catalog.models
      .filter((m) => m.model_name.toLowerCase().includes(q))
      .slice(0, 8);
  }, [catalog, searchQuery]);

  const handleLoadModel = useCallback(
    async (source: string, kind = "auto") => {
      if (!source.trim()) return;
      setBusy(true);
      setAnimPlaying(false);
      setTestAnim(null);
      hasFramedRef.current = false;
      try {
        const res = await rigApi.loadModel(source.trim(), kind, preferModloader);
        applyDto(res);
        setSelectedBoneIdx(0);
        setSelectedFrameIdx(0);
        onToast("ok", `Modelo '${res.model_name}' carregado no Estúdio de Rigging & 3D.`);
      } catch (err) {
        onToast("err", String(err));
      } finally {
        setBusy(false);
      }
    },
    [preferModloader, applyDto, onToast],
  );

  const handleOpenDffDisk = useCallback(async () => {
    const picked = await open({
      title: "Abrir arquivo .DFF no Estúdio de Rigging & 3D",
      filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
    });
    if (typeof picked === "string" && picked) {
      await handleLoadModel(picked, "auto");
    }
  }, [handleLoadModel]);

  const handleBrowseObj = useCallback(async () => {
    const picked = await open({
      title: "Selecionar modelo 3D Wavefront (.OBJ)",
      filters: [{ name: "Wavefront OBJ", extensions: ["obj"] }],
    });
    if (typeof picked === "string" && picked) {
      setObjPath(picked);
      const base = picked.split(/[\\/]/).pop()?.replace(/\.obj$/i, "") ?? "custom_model";
      setObjModelName(base.toLowerCase().replace(/[^a-z0-9_]/g, "_").slice(0, 20));
    }
  }, []);

  const handleCompileObj = useCallback(async () => {
    if (!objPath.trim() || !objModelName.trim()) {
      onToast("err", "Selecione um arquivo .OBJ e informe o nome do modelo.");
      return;
    }
    setBusy(true);
    setAnimPlaying(false);
    hasFramedRef.current = false;
    try {
      const res = await rigApi.importObj({
        objPath: objPath.trim(),
        modelName: objModelName.trim(),
        targetKind: objKind,
        inputUpAxis: objUpAxis,
        donorPedDff: objKind === "ped" ? objDonorPed.trim() || null : null,
        defaultTexture: objDefaultTex.trim() || null,
        scale: objScale,
        fitToDonorSkeleton: objFitSkeleton,
        centerBaseAtOrigin: objKind !== "ped",
        embedCol3: objKind === "vehicle" || objEmbedCol,
      });
      applyDto(res);
      setShowObjModal(false);
      onToast(
        "ok",
        `OBJ compilado em RenderWare 3.6 (0x1803FFFF) — ${res.inspection?.validation.game_ready ? "100% Pronto p/ o Jogo!" : "Verifique alertas na aba Colisão & Jogo."}`,
      );
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [
    objPath,
    objModelName,
    objKind,
    objUpAxis,
    objDonorPed,
    objDefaultTex,
    objScale,
    objFitSkeleton,
    objEmbedCol,
    applyDto,
    onToast,
  ]);

  const runWeightOps = useCallback(
    async (ops: SkinWeightOp[], okMsg: string) => {
      setBusy(true);
      try {
        const res = await rigApi.editWeights({ geometryIndex: 0, ops });
        applyDto(res);
        onToast("ok", okMsg);
      } catch (err) {
        onToast("err", String(err));
      } finally {
        setBusy(false);
      }
    },
    [applyDto, onToast],
  );

  const runSculptOps = useCallback(
    async (ops: MeshSculptOp[], okMsg: string) => {
      setBusy(true);
      try {
        const res = await rigApi.sculptMesh({
          geometryIndex: 0,
          ops,
          recomputeNormals: true,
        });
        applyDto(res);
        onToast("ok", okMsg);
      } catch (err) {
        onToast("err", String(err));
      } finally {
        setBusy(false);
      }
    },
    [applyDto, onToast],
  );

  const runBrushHitRef = useRef<(pt: THREE.Vector3) => void>(() => {});
  useEffect(() => {
    runBrushHitRef.current = (pt: THREE.Vector3) => {
      const st = interactionRef.current;
      if (st.busy || !st.interactiveBrushEnabled) return;
      const center: [number, number, number] = [pt.x, pt.y, pt.z];
      if (st.panelTab === "weights") {
        void runWeightOps(
          [
            {
              op: "paint_sphere",
              bone_index: st.selectedBoneIdx,
              center,
              radius: st.paintRadius,
              weight: st.paintWeight,
              strength: st.paintStrength,
            },
          ],
          `Peso pintado no bone #${st.selectedBoneIdx} em (${pt.x.toFixed(2)}, ${pt.y.toFixed(2)}, ${pt.z.toFixed(2)}).`,
        );
      } else if (st.panelTab === "sculpt") {
        let op: MeshSculptOp;
        if (st.sculptMode === "inflate") {
          op = {
            op: "inflate_sphere",
            center,
            radius: st.sculptRadius,
            amount: st.sculptStrength,
            symmetry_x: st.sculptSymmetryX,
          };
        } else if (st.sculptMode === "deflate") {
          op = {
            op: "inflate_sphere",
            center,
            radius: st.sculptRadius,
            amount: -st.sculptStrength,
            symmetry_x: st.sculptSymmetryX,
          };
        } else if (st.sculptMode === "smooth") {
          op = {
            op: "smooth_sphere",
            center,
            radius: st.sculptRadius,
            strength: Math.min(0.85, st.sculptStrength * 10),
            iterations: 2,
          };
        } else {
          op = {
            op: "grab_sphere",
            center,
            radius: st.sculptRadius,
            delta: st.grabAxis,
            symmetry_x: st.sculptSymmetryX,
          };
        }
        void runSculptOps([op], `Sculpt (${st.sculptMode}) aplicado na malha 3D.`);
      }
    };
  }, [runWeightOps, runSculptOps]);

  // Initialize Three.js WebGL Viewport once
  useEffect(() => {
    const host = canvasHostRef.current;
    if (!host) return;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x0b0f17);
    sceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(
      42,
      Math.max(1, host.clientWidth) / Math.max(1, host.clientHeight),
      0.02,
      500,
    );
    camera.up.set(0, 0, 1); // GTA San Andreas Z-Up!
    camera.position.set(1.6, -2.5, 0.9);
    cameraRef.current = camera;

    const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(host.clientWidth, host.clientHeight);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    host.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.08;
    controls.target.set(0, 0, 0);
    controlsRef.current = controls;

    // Studio Lighting (3-point)
    scene.add(new THREE.HemisphereLight(0xdbeafe, 0x1e293b, 1.05));
    const keyLight = new THREE.DirectionalLight(0xffffff, 1.25);
    keyLight.position.set(4, -5, 6);
    scene.add(keyLight);
    const rimLight = new THREE.DirectionalLight(0x38bdf8, 0.65);
    rimLight.position.set(-4, 5, 3);
    scene.add(rimLight);

    // Z-Up Ground Grid (rotated from Three.js XZ plane to XY plane)
    const grid = new THREE.GridHelper(10, 20, 0x334155, 0x1e293b);
    grid.rotation.x = Math.PI / 2;
    grid.position.z = -1.0;
    scene.add(grid);
    const axes = new THREE.AxesHelper(0.6);
    scene.add(axes);

    const modelRoot = new THREE.Group();
    const colRoot = new THREE.Group();
    const jointRoot = new THREE.Group();
    scene.add(modelRoot, colRoot, jointRoot);
    modelRootRef.current = modelRoot;
    colRootRef.current = colRoot;
    jointRootRef.current = jointRoot;

    // 3D Brush sphere preview
    const brushGeo = new THREE.SphereGeometry(1, 18, 12);
    const brushMat = new THREE.MeshBasicMaterial({
      color: 0xf43f5e,
      wireframe: true,
      transparent: true,
      opacity: 0.65,
    });
    const brushMesh = new THREE.Mesh(brushGeo, brushMat);
    brushMesh.visible = false;
    scene.add(brushMesh);
    brushPreviewRef.current = brushMesh;

    // Raycaster for 3D bone picking + 3D brush sculpting/weight-painting
    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2();
    let downX = 0;
    let downY = 0;

    const getPointerHit = (ev: PointerEvent, objects: THREE.Object3D[]) => {
      const rect = renderer.domElement.getBoundingClientRect();
      pointer.x = ((ev.clientX - rect.left) / rect.width) * 2 - 1;
      pointer.y = -((ev.clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(pointer, camera);
      return raycaster.intersectObjects(objects, true);
    };

    const onPointerMove = (ev: PointerEvent) => {
      const st = interactionRef.current;
      if (
        !st.interactiveBrushEnabled ||
        (st.panelTab !== "sculpt" && st.panelTab !== "weights")
      ) {
        brushMesh.visible = false;
        return;
      }
      const hits = getPointerHit(ev, modelRoot.children);
      if (hits.length > 0 && hits[0]) {
        const r = st.panelTab === "weights" ? st.paintRadius : st.sculptRadius;
        brushMesh.position.copy(hits[0].point);
        brushMesh.scale.setScalar(Math.max(0.02, r));
        (brushMesh.material as THREE.MeshBasicMaterial).color.setHex(
          st.panelTab === "weights" ? 0x22d3ee : 0xf43f5e,
        );
        brushMesh.visible = true;
      } else {
        brushMesh.visible = false;
      }
    };

    const onPointerDown = (ev: PointerEvent) => {
      downX = ev.clientX;
      downY = ev.clientY;
    };

    const onPointerUp = (ev: PointerEvent) => {
      if (ev.button !== 0) return;
      if (Math.hypot(ev.clientX - downX, ev.clientY - downY) > 6) return;

      const st = interactionRef.current;
      // 1. If interactive brush is ON in weights/sculpt tab, apply brush on mesh hit
      if (
        st.interactiveBrushEnabled &&
        (st.panelTab === "sculpt" || st.panelTab === "weights")
      ) {
        const meshHits = getPointerHit(ev, modelRoot.children);
        if (meshHits.length > 0 && meshHits[0]) {
          runBrushHitRef.current(meshHits[0].point);
          return;
        }
      }
      // 2. Otherwise check bone joint spheres to select a bone directly in 3D!
      const jointHits = getPointerHit(ev, jointRoot.children);
      if (jointHits.length > 0 && jointHits[0]) {
        const ud = jointHits[0].object.userData as {
          boneIndex?: number;
          frameIndex?: number;
        };
        if (typeof ud.boneIndex === "number") {
          setSelectedBoneIdx(ud.boneIndex);
        }
        if (typeof ud.frameIndex === "number") {
          setSelectedFrameIdx(ud.frameIndex);
        }
      }
    };

    renderer.domElement.addEventListener("pointermove", onPointerMove);
    renderer.domElement.addEventListener("pointerdown", onPointerDown);
    renderer.domElement.addEventListener("pointerup", onPointerUp);

    const ro = new ResizeObserver(() => {
      const w = Math.max(1, host.clientWidth);
      const h = Math.max(1, host.clientHeight);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h);
    });
    ro.observe(host);

    let rafId = 0;
    let lastTs = performance.now();
    const tick = (now: number) => {
      rafId = requestAnimationFrame(tick);
      const dt = Math.min(0.05, (now - lastTs) / 1000);
      lastTs = now;

      if (animPlayingRef.current && testAnimRef.current && pedRigRef.current) {
        let maxT = 0.1;
        for (const tr of testAnimRef.current.tracks) {
          const last = tr.frames[tr.frames.length - 1];
          if (last && last.time > maxT) maxT = last.time;
        }
        animTimeRef.current = (animTimeRef.current + dt) % maxT;
        applyIfpPose(pedRigRef.current, testAnimRef.current, animTimeRef.current, false);
        updateSkeletonOverlay(pedRigRef.current);
      }

      controls.update();
      renderer.render(scene, camera);
    };
    rafId = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      renderer.domElement.removeEventListener("pointermove", onPointerMove);
      renderer.domElement.removeEventListener("pointerdown", onPointerDown);
      renderer.domElement.removeEventListener("pointerup", onPointerUp);
      brushGeo.dispose();
      brushMat.dispose();
      controls.dispose();
      renderer.dispose();
      if (renderer.domElement.parentElement === host) {
        host.removeChild(renderer.domElement);
      }
    };
  }, []);

  // Rebuild 3D Model, Skeleton Joints, Weight Heatmap & Collision Overlay whenever DTO or visual options change
  useEffect(() => {
    const modelRoot = modelRootRef.current;
    const colRoot = colRootRef.current;
    const jointRoot = jointRootRef.current;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (!modelRoot || !colRoot || !jointRoot) return;

    let cancelled = false;

    const rebuild = async () => {
      // Cleanup old objects
      modelRoot.clear();
      colRoot.clear();
      jointRoot.clear();
      pedRigRef.current = null;
      for (const d of disposablesRef.current) {
        try {
          d.dispose();
        } catch {
          // ignore
        }
      }
      disposablesRef.current = [];

      if (!dto?.clump) return;

      // Fetch cached RGBA textures
      const texMap = new Map<string, DecodedRgbaTexture>();
      for (const tm of dto.textures) {
        try {
          const rgba = await rigApi.getTextureRgba(tm.name);
          if (cancelled) return;
          texMap.set(tm.name.toLowerCase(), {
            width: tm.width,
            height: tm.height,
            hasAlpha: tm.has_alpha,
            rgba,
          });
        } catch {
          // fallback solid material
        }
      }
      if (cancelled) return;

      const clump = dto.clump;
      const isSkinned = dto.inspection?.is_skinned ?? false;

      if (showWeightHeatmap && isSkinned) {
        const hm = buildWeightHeatmapGroup(clump, selectedBoneIdx);
        modelRoot.add(hm.group);
        disposablesRef.current.push(...hm.disposables);
      } else if (isSkinned) {
        const rig = buildPedRig(clump, texMap, wireframe);
        rig.skeletonLines.visible = showSkeleton;
        modelRoot.add(rig.root);
        pedRigRef.current = rig;
        disposablesRef.current.push(...rig.disposables);
        if (testAnim && animPlaying) {
          applyIfpPose(rig, testAnim, animTimeRef.current, false);
          updateSkeletonOverlay(rig);
        }
      } else {
        const built = buildDffSceneGraph(clump, texMap, {
          lightingMode: "studio",
          nightBlend: 0,
          wireframe,
          backfaceCulling: false,
          show2dfx: true,
          hiddenAtomics: new Set(),
        });
        modelRoot.add(built.root);
        disposablesRef.current.push(...built.disposables);
      }

      // Clickable 3D Joint / Frame Spheres Overlay
      if (showSkeleton && dto.inspection) {
        const jointGeo = new THREE.SphereGeometry(0.024, 12, 10);
        const normalMat = new THREE.MeshBasicMaterial({
          color: 0x22d3ee,
          depthTest: false,
        });
        const selectedMat = new THREE.MeshBasicMaterial({
          color: 0xfacc15,
          depthTest: false,
        });
        disposablesRef.current.push(jointGeo, normalMat, selectedMat);

        if (dto.inspection.bones.length > 0) {
          for (const b of dto.inspection.bones) {
            const isSel = b.bone_index === selectedBoneIdx;
            const sph = new THREE.Mesh(jointGeo, isSel ? selectedMat : normalMat);
            sph.position.set(
              b.world_position[0],
              b.world_position[1],
              b.world_position[2],
            );
            sph.scale.setScalar(isSel ? 1.65 : 1.0);
            sph.renderOrder = 999;
            sph.userData = {
              boneIndex: b.bone_index,
              frameIndex: b.frame_index ?? 0,
            };
            jointRoot.add(sph);
          }
        } else {
          for (const f of dto.inspection.frames) {
            const isSel = f.index === selectedFrameIdx;
            const sph = new THREE.Mesh(jointGeo, isSel ? selectedMat : normalMat);
            sph.position.set(
              f.world_position[0],
              f.world_position[1],
              f.world_position[2],
            );
            sph.scale.setScalar(isSel ? 1.7 : 1.0);
            sph.renderOrder = 999;
            sph.userData = { frameIndex: f.index };
            jointRoot.add(sph);
          }
        }
      }

      // Collision COL3 Overlay
      if (showCollision && dto.col_models.length > 0) {
        for (const cm of dto.col_models) {
          const builtCol = buildColSceneGraph(cm, {
            showMesh: true,
            showShadowMesh: false,
            showSpheres: true,
            showBoxes: true,
            showBounds: true,
            opacity: 0.45,
          });
          colRoot.add(builtCol.group);
          disposablesRef.current.push(...builtCol.disposables);
        }
      }

      // Auto-frame camera on first load of a model
      if (!hasFramedRef.current && camera && controls && dto.inspection) {
        const mn = dto.inspection.bounds_min;
        const mx = dto.inspection.bounds_max;
        const cx = (mn[0] + mx[0]) * 0.5;
        const cy = (mn[1] + mx[1]) * 0.5;
        const cz = (mn[2] + mx[2]) * 0.5;
        const span = Math.max(
          0.5,
          mx[0] - mn[0],
          mx[1] - mn[1],
          mx[2] - mn[2],
        );
        controls.target.set(cx, cy, cz);
        camera.position.set(cx + span * 1.15, cy - span * 1.65, cz + span * 0.45);
        controls.update();
        hasFramedRef.current = true;
      }
    };

    void rebuild();
    return () => {
      cancelled = true;
    };
  }, [
    dto,
    showSkeleton,
    showCollision,
    wireframe,
    showWeightHeatmap,
    selectedBoneIdx,
    selectedFrameIdx,
    testAnim,
    animPlaying,
  ]);

  const handleApplyBoneTransform = useCallback(async () => {
    if (!dto?.inspection) return;
    const isSkinned = dto.inspection.bones.length > 0;
    const bone = dto.inspection.bones.find((b) => b.bone_index === selectedBoneIdx);
    const frame = dto.inspection.frames.find((f) => f.index === selectedFrameIdx);

    const patch: Record<string, unknown> = {};
    if (isSkinned && bone) {
      patch.bone_id = bone.bone_id;
    } else if (frame) {
      patch.frame_index = frame.index;
    } else {
      return;
    }

    if (deltaPos[0] !== 0 || deltaPos[1] !== 0 || deltaPos[2] !== 0) {
      patch.translate = deltaPos;
    }
    if (deltaRot[0] !== 0 || deltaRot[1] !== 0 || deltaRot[2] !== 0) {
      patch.rotate_deg = deltaRot;
    }
    if (deltaScale[0] !== 1 || deltaScale[1] !== 1 || deltaScale[2] !== 1) {
      patch.scale = deltaScale;
    }

    setBusy(true);
    try {
      const res = await rigApi.editSkeleton({
        patches: [patch],
        syncSkinBindPose: syncSkinBind,
        deformMesh: deformMeshWithBone,
      });
      applyDto(res);
      setDeltaPos([0, 0, 0]);
      setDeltaRot([0, 0, 0]);
      setDeltaScale([1, 1, 1]);
      onToast(
        "ok",
        `Esqueleto atualizado (${isSkinned && bone ? bone.frame_name : frame?.name}) com SkinPLG sincronizado!`,
      );
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [
    dto,
    selectedBoneIdx,
    selectedFrameIdx,
    deltaPos,
    deltaRot,
    deltaScale,
    syncSkinBind,
    deformMeshWithBone,
    applyDto,
    onToast,
  ]);

  const handleAddDummy = useCallback(
    async (name: string, pos: [number, number, number]) => {
      if (!name.trim()) return;
      setBusy(true);
      try {
        const res = await rigApi.editSkeleton({
          patches: [],
          addFrames: [
            {
              name: name.trim(),
              parent_index: selectedFrameIdx,
              position: pos,
              rotate_deg: [0, 0, 0],
            },
          ],
          syncSkinBindPose: false,
          deformMesh: false,
        });
        applyDto(res);
        onToast("ok", `Dummy/Frame '${name.trim()}' adicionado à hierarquia.`);
      } catch (err) {
        onToast("err", String(err));
      } finally {
        setBusy(false);
      }
    },
    [selectedFrameIdx, applyDto, onToast],
  );

  const handleGenerateCol = useCallback(async () => {
    setBusy(true);
    try {
      const res = await rigApi.generateEmbedCol(colSurfaceMat);
      applyDto(res);
      setShowCollision(true);
      onToast("ok", "Colisão COL3 gerada e embutida no chunk 0x0253F2FA do DFF!");
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [colSurfaceMat, applyDto, onToast]);

  const handleUndo = useCallback(async () => {
    setBusy(true);
    try {
      const res = await rigApi.undo();
      applyDto(res);
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [applyDto, onToast]);

  const handleRedo = useCallback(async () => {
    setBusy(true);
    try {
      const res = await rigApi.redo();
      applyDto(res);
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [applyDto, onToast]);

  const handleSaveModloader = useCallback(async () => {
    setBusy(true);
    try {
      const res = await rigApi.saveToModloader({
        modFolder: saveModFolder.trim() || "meu-mod-3d",
        fileStemOverride: saveFileStem.trim() || dto?.model_name || "custom_model",
        alsoSaveStandaloneCol: alsoSaveCol,
        alsoSaveTxd,
      });
      onToast(
        "ok",
        `Instalado no ModLoader: ${res.dff_path}${res.txd_path ? ` + ${res.txd_path}` : ""}${res.col_path ? ` + ${res.col_path}` : ""}`,
      );
      const refreshed = await rigApi.getState();
      applyDto(refreshed);
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [saveModFolder, saveFileStem, alsoSaveCol, alsoSaveTxd, dto, applyDto, onToast]);

  const handleSaveDisk = useCallback(async () => {
    const dest = await save({
      title: "Salvar .DFF padrão RenderWare 3.6 GTA SA",
      defaultPath: `${saveFileStem || dto?.model_name || "model"}.dff`,
      filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
    });
    if (!dest) return;
    setBusy(true);
    try {
      const res = await rigApi.saveToDisk({
        outputPath: dest,
        alsoSaveStandaloneCol: alsoSaveCol,
        alsoSaveTxd,
      });
      onToast(
        "ok",
        `Salvo em disco: ${res.dff_path}${res.txd_path ? " + .txd" : ""}${res.col_path ? " + .col" : ""}`,
      );
      const refreshed = await rigApi.getState();
      applyDto(refreshed);
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [saveFileStem, dto, alsoSaveCol, alsoSaveTxd, applyDto, onToast]);

  const handleExportObj = useCallback(async () => {
    const dest = await save({
      title: "Exportar malha 3D como Wavefront .OBJ",
      defaultPath: `${dto?.model_name || "model"}.obj`,
      filters: [{ name: "Wavefront OBJ", extensions: ["obj"] }],
    });
    if (!dest) return;
    setBusy(true);
    try {
      const path = await rigApi.exportObj(dest);
      onToast("ok", `Exportado para OBJ: ${path}`);
    } catch (err) {
      onToast("err", String(err));
    } finally {
      setBusy(false);
    }
  }, [dto, onToast]);

  const handleTestIfpAnim = useCallback(
    async (ifpName: string, animName: string, label: string) => {
      if (!dto?.inspection?.is_skinned) {
        onToast("err", "Carregue um personagem com SkinPLG para testar animações .IFP.");
        return;
      }
      try {
        const root = catalog?.root_dir;
        const filePath =
          ifpName.toLowerCase() === "ped.ifp" && root
            ? `${root}\\anim\\ped.ifp`
            : null;
        const imgPath =
          !filePath && root ? `${root}\\models\\gta3.img` : null;
        const anim = await ifpApi.readAnimation({
          filePath,
          imgPath,
          entryName: filePath ? null : ifpName,
          animName,
        });
        setTestAnim(anim);
        setTestAnimLabel(label);
        animTimeRef.current = 0;
        setAnimPlaying(true);
        setShowWeightHeatmap(false);
        onToast("ok", `Testando animação ${animName} ao vivo no esqueleto!`);
      } catch (err) {
        onToast("err", `Não foi possível ler ${ifpName}/${animName}: ${String(err)}`);
      }
    },
    [dto, onToast],
  );

  const handleStopAnim = useCallback(() => {
    setAnimPlaying(false);
    if (pedRigRef.current) {
      resetRigPose(pedRigRef.current);
      updateSkeletonOverlay(pedRigRef.current);
    }
  }, []);

  const inspection = dto?.inspection ?? null;
  const validation = inspection?.validation ?? null;
  const filteredBones = useMemo(() => {
    if (!inspection) return [];
    const q = boneFilter.trim().toLowerCase();
    return inspection.bones.filter(
      (b) =>
        !q ||
        b.frame_name.toLowerCase().includes(q) ||
        (b.canonical_name?.toLowerCase().includes(q) ?? false) ||
        String(b.bone_id) === q,
    );
  }, [inspection, boneFilter]);

  const selectedBone = inspection?.bones.find((b) => b.bone_index === selectedBoneIdx) ?? null;

  return (
    <div className="flex h-full flex-col bg-[#0b0f17] text-slate-200 select-none">
      {/* Top Toolbar */}
      <div className="flex flex-wrap items-center gap-2 border-b border-slate-800 bg-[#111722] px-3 py-2">
        <div className="flex items-center gap-2 pr-2 border-r border-slate-800">
          <Bone className="h-4 w-4 text-cyan-400" />
          <span className="text-xs font-bold tracking-wide text-white">
            RIGGING, ESQUELETOS & MODELAGEM 3D
          </span>
        </div>

        {/* Model Search */}
        <div className="relative flex items-center gap-1">
          <Search className="h-3.5 w-3.5 text-slate-400 absolute left-2 pointer-events-none" />
          <input
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void handleLoadModel(searchQuery);
            }}
            placeholder="Nome do modelo (ex: smoke, fam1, infernus)..."
            className="w-52 rounded border border-slate-700 bg-slate-900 pl-7 pr-2 py-1 text-xs text-slate-100 focus:border-cyan-500 focus:outline-none"
          />
          <button
            onClick={() => void handleLoadModel(searchQuery)}
            disabled={busy}
            className="rounded bg-cyan-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-cyan-500 disabled:opacity-50"
          >
            Carregar
          </button>
          {modelSuggestions.length > 0 && document.activeElement?.tagName === "INPUT" && (
            <div className="absolute left-0 top-8 z-30 w-64 rounded border border-slate-700 bg-slate-900 shadow-xl">
              {modelSuggestions.map((m) => (
                <button
                  key={`${m.id}-${m.model_name}`}
                  onMouseDown={() => {
                    setSearchQuery(m.model_name);
                    void handleLoadModel(m.model_name);
                  }}
                  className="flex w-full items-center justify-between px-2.5 py-1.5 text-left text-xs hover:bg-slate-800"
                >
                  <span className="font-mono text-cyan-300">{m.model_name}</span>
                  <span className="text-[10px] text-slate-400">ID {m.id}</span>
                </button>
              ))}
            </div>
          )}
        </div>

        <label className="flex items-center gap-1 text-[11px] text-slate-400 cursor-pointer">
          <input
            type="checkbox"
            checked={preferModloader}
            onChange={(e) => setPreferModloader(e.target.checked)}
            className="accent-cyan-500"
          />
          Priorizar ModLoader
        </label>

        <button
          onClick={() => void handleOpenDffDisk()}
          disabled={busy}
          className="flex items-center gap-1 rounded border border-slate-700 bg-slate-800/80 px-2.5 py-1 text-xs hover:bg-slate-700"
        >
          <FolderOpen className="h-3.5 w-3.5 text-amber-400" />
          Abrir .DFF
        </button>

        <button
          onClick={() => setShowConvertModal(true)}
          disabled={busy}
          title="Importar personagem 3D (.GLB/.GLTF/.OBJ/.DFF — Mixamo, Blender, Unreal, Unity, VRM) e converter o esqueleto para o padrão de 32 bones do GTA SA"
          className="flex items-center gap-1 rounded border border-cyan-500/50 bg-cyan-600/25 px-2.5 py-1 text-xs font-semibold text-cyan-200 hover:bg-cyan-600/40"
        >
          <Sparkles className="h-3.5 w-3.5 text-cyan-300" />
          Converter Personagem 3D
        </button>

        <button
          onClick={() => setShowOverlayModal(true)}
          disabled={busy || !inspection?.is_skinned}
          title="Sobrepor a skin de outro personagem (do GTA ou .GLB/.OBJ/.DFF) por cima dos ossos originais do personagem carregado"
          className="flex items-center gap-1 rounded border border-emerald-500/50 bg-emerald-600/20 px-2.5 py-1 text-xs font-semibold text-emerald-200 hover:bg-emerald-600/35 disabled:opacity-35"
        >
          <UserPlus className="h-3.5 w-3.5 text-emerald-300" />
          Sobrepor Skin nos Ossos
        </button>

        <button
          onClick={() => setShowObjModal(true)}
          disabled={busy}
          className="flex items-center gap-1 rounded border border-violet-500/40 bg-violet-600/20 px-2.5 py-1 text-xs font-medium text-violet-200 hover:bg-violet-600/35"
        >
          <FileUp className="h-3.5 w-3.5 text-violet-300" />
          OBJ → Prop/Carro
        </button>

        <div className="ml-auto flex items-center gap-1.5">
          <button
            onClick={() => void handleUndo()}
            disabled={busy || !dto?.can_undo}
            title="Desfazer"
            className="rounded border border-slate-700 bg-slate-800 p-1.5 text-slate-200 hover:bg-slate-700 disabled:opacity-35"
          >
            <Undo2 className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => void handleRedo()}
            disabled={busy || !dto?.can_redo}
            title="Refazer"
            className="rounded border border-slate-700 bg-slate-800 p-1.5 text-slate-200 hover:bg-slate-700 disabled:opacity-35"
          >
            <Redo2 className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => void handleExportObj()}
            disabled={busy || !dto?.clump}
            className="flex items-center gap-1 rounded border border-slate-700 bg-slate-800 px-2 py-1 text-xs hover:bg-slate-700 disabled:opacity-40"
          >
            <Download className="h-3.5 w-3.5" />
            Exportar .OBJ
          </button>
          <button
            onClick={() => void handleSaveDisk()}
            disabled={busy || !dto?.clump}
            className="flex items-center gap-1 rounded border border-slate-700 bg-slate-800 px-2.5 py-1 text-xs hover:bg-slate-700 disabled:opacity-40"
          >
            <Save className="h-3.5 w-3.5 text-sky-400" />
            Salvar .DFF
          </button>
          <button
            onClick={() => void handleSaveModloader()}
            disabled={busy || !dto?.clump}
            className="flex items-center gap-1 rounded bg-emerald-600 px-3 py-1 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-40"
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            Instalar no ModLoader
          </button>
        </div>
      </div>

      {/* Main Split Workspace */}
      <div className="flex flex-1 min-h-0">
        {/* Left: Interactive 3D Viewport */}
        <div className="relative flex-1 flex flex-col min-w-0 bg-[#080c12]">
          {/* Viewport Overlay Controls */}
          <div className="flex flex-wrap items-center gap-2 border-b border-slate-800/80 bg-[#0d121c] px-3 py-1.5 text-[11px]">
            <button
              onClick={() => setShowSkeleton((v) => !v)}
              className={`flex items-center gap-1 rounded px-2 py-0.5 border ${
                showSkeleton
                  ? "border-cyan-500/50 bg-cyan-500/20 text-cyan-200"
                  : "border-slate-700 bg-slate-900 text-slate-400"
              }`}
            >
              <Bone className="h-3 w-3" /> Esqueleto
            </button>
            <button
              onClick={() => setShowWeightHeatmap((v) => !v)}
              disabled={!inspection?.is_skinned}
              className={`flex items-center gap-1 rounded px-2 py-0.5 border disabled:opacity-35 ${
                showWeightHeatmap
                  ? "border-amber-500/50 bg-amber-500/20 text-amber-200"
                  : "border-slate-700 bg-slate-900 text-slate-400"
              }`}
            >
              <Paintbrush className="h-3 w-3" /> Heatmap Pesos
            </button>
            <button
              onClick={() => setShowCollision((v) => !v)}
              className={`flex items-center gap-1 rounded px-2 py-0.5 border ${
                showCollision
                  ? "border-emerald-500/50 bg-emerald-500/20 text-emerald-200"
                  : "border-slate-700 bg-slate-900 text-slate-400"
              }`}
            >
              <Box className="h-3 w-3" /> Colisão COL3
            </button>
            <button
              onClick={() => setWireframe((v) => !v)}
              className={`flex items-center gap-1 rounded px-2 py-0.5 border ${
                wireframe
                  ? "border-sky-500/50 bg-sky-500/20 text-sky-200"
                  : "border-slate-700 bg-slate-900 text-slate-400"
              }`}
            >
              <Layers className="h-3 w-3" /> Wireframe
            </button>

            {(panelTab === "sculpt" || panelTab === "weights") && (
              <button
                onClick={() => setInteractiveBrushEnabled((v) => !v)}
                className={`flex items-center gap-1 rounded px-2.5 py-0.5 border font-semibold ${
                  interactiveBrushEnabled
                    ? "border-rose-500 bg-rose-600 text-white"
                    : "border-rose-500/40 bg-rose-500/10 text-rose-300"
                }`}
              >
                <Wand2 className="h-3 w-3" />
                {interactiveBrushEnabled
                  ? "Pincel 3D ATIVO (Clique na malha)"
                  : "Ativar Pincel 3D no Viewport"}
              </button>
            )}

            {/* Live IFP Animation Test Bar */}
            {inspection?.is_skinned && (
              <div className="ml-auto flex items-center gap-1">
                <span className="text-[10px] text-slate-400">Testar Rig (.IFP):</span>
                {TEST_IFP_PRESETS.slice(0, 3).map((p) => (
                  <button
                    key={p.anim}
                    onClick={() => void handleTestIfpAnim(p.ifp, p.anim, p.label)}
                    className="flex items-center gap-0.5 rounded border border-slate-700 bg-slate-800 px-1.5 py-0.5 text-[10px] hover:border-cyan-500 hover:text-cyan-200"
                  >
                    <Play className="h-2.5 w-2.5 text-emerald-400" />
                    {p.anim}
                  </button>
                ))}
                {animPlaying && (
                  <button
                    onClick={handleStopAnim}
                    className="flex items-center gap-0.5 rounded bg-rose-600 px-2 py-0.5 text-[10px] text-white"
                  >
                    <Square className="h-2.5 w-2.5" /> Parar ({testAnimLabel})
                  </button>
                )}
              </div>
            )}
          </div>

          {/* 3D Canvas Container */}
          <div ref={canvasHostRef} className="relative flex-1 min-h-0">
            {!dto?.clump && (
              <div className="absolute inset-0 flex flex-col items-center justify-center gap-4 p-6 text-center pointer-events-auto">
                <Bone className="h-12 w-12 text-cyan-400/80" />
                <div>
                  <h2 className="text-base font-bold text-white">
                    Estúdio de Rigging, Esqueletos & Modelagem 3D (GTA San Andreas)
                  </h2>
                  <p className="mt-1 max-w-lg text-xs text-slate-400">
                    Edite esqueletos HAnimPLG (32 bones), pinte pesos SkinPLG, esculpa malhas 3D,
                    importe modelos <code className="text-violet-300">.OBJ</code> com Auto-Rig
                    automático e gere colisões <code className="text-emerald-300">COL3</code> — tudo
                    salvo no padrão binário RenderWare 3.6 (<code className="text-cyan-300">0x1803FFFF</code>)
                    pronto para rodar no jogo!
                  </p>
                </div>
                <div className="flex flex-wrap justify-center gap-2 max-w-xl">
                  {QUICK_MODELS.map((qm) => (
                    <button
                      key={qm.name}
                      onClick={() => void handleLoadModel(qm.name, qm.kind)}
                      className="rounded-lg border border-slate-700 bg-slate-900/90 px-3 py-1.5 text-xs text-slate-200 hover:border-cyan-500 hover:bg-slate-800"
                    >
                      {qm.label}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {/* Floating HUD Badge */}
            {inspection && validation && (
              <div className="pointer-events-none absolute bottom-3 left-3 flex flex-wrap items-center gap-2 rounded-lg border border-slate-800 bg-slate-950/85 px-3 py-1.5 text-[11px] backdrop-blur">
                <span className="font-mono font-bold text-cyan-300">
                  {dto?.model_name}.dff
                </span>
                <span className="text-slate-400">
                  {inspection.total_vertices.toLocaleString()} verts ·{" "}
                  {inspection.total_triangles.toLocaleString()} tris ·{" "}
                  {inspection.bones.length} bones · {inspection.frames.length} frames
                </span>
                <span className="rounded bg-slate-800 px-1.5 py-0.5 font-mono text-[10px] text-sky-300">
                  {inspection.rw_version_hex}
                </span>
                <span
                  className={`flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold ${
                    validation.game_ready
                      ? "bg-emerald-500/20 text-emerald-300"
                      : "bg-rose-500/20 text-rose-300"
                  }`}
                >
                  {validation.game_ready ? (
                    <CheckCircle2 className="h-3 w-3" />
                  ) : (
                    <AlertTriangle className="h-3 w-3" />
                  )}
                  {validation.game_ready
                    ? `Pronto p/ Jogo (${validation.score}/100)`
                    : `${validation.errors.length} erro(s)`}
                </span>
              </div>
            )}
          </div>
        </div>

        {/* Right: 4-Tab Tool Inspector */}
        <div className="flex w-[390px] shrink-0 flex-col border-l border-slate-800 bg-[#101622]">
          {/* Sub-Tabs */}
          <div className="grid grid-cols-4 border-b border-slate-800 bg-[#0d121c] text-[11px] font-medium">
            {(
              [
                { id: "skeleton", label: "Esqueleto", icon: Bone },
                { id: "weights", label: "Pesos", icon: Paintbrush },
                { id: "sculpt", label: "Modelagem", icon: Sliders },
                { id: "collision", label: "COL & Jogo", icon: ShieldCheck },
              ] as const
            ).map((t) => {
              const Icon = t.icon;
              const active = panelTab === t.id;
              return (
                <button
                  key={t.id}
                  onClick={() => setPanelTab(t.id)}
                  className={`flex flex-col items-center gap-1 py-2 border-b-2 transition-colors ${
                    active
                      ? "border-cyan-400 bg-cyan-500/10 text-cyan-200"
                      : "border-transparent text-slate-400 hover:text-slate-200"
                  }`}
                >
                  <Icon className="h-3.5 w-3.5" />
                  <span>{t.label}</span>
                </button>
              );
            })}
          </div>

          <div className="flex-1 overflow-y-auto p-3 space-y-3 text-xs">
            {/* ==================== TAB 1: SKELETON & BONES ==================== */}
            {panelTab === "skeleton" && (
              <>
                <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-2.5 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="font-semibold text-cyan-300">
                      {inspection?.bones.length
                        ? `Hierarquia de Bones HAnimPLG (${inspection.bones.length})`
                        : `Hierarquia FrameList (${inspection?.frames.length ?? 0})`}
                    </span>
                    <input
                      value={boneFilter}
                      onChange={(e) => setBoneFilter(e.target.value)}
                      placeholder="Filtrar bone..."
                      className="w-28 rounded border border-slate-700 bg-slate-950 px-2 py-0.5 text-[11px]"
                    />
                  </div>
                  <div className="max-h-48 overflow-y-auto divide-y divide-slate-800/70 rounded border border-slate-800 bg-slate-950/70">
                    {inspection && inspection.bones.length > 0 ? (
                      filteredBones.map((b) => (
                        <button
                          key={b.bone_index}
                          onClick={() => {
                            setSelectedBoneIdx(b.bone_index);
                            if (b.frame_index !== null) setSelectedFrameIdx(b.frame_index);
                          }}
                          className={`flex w-full items-center justify-between px-2 py-1.5 text-left text-[11px] hover:bg-slate-800/70 ${
                            selectedBoneIdx === b.bone_index
                              ? "bg-cyan-500/20 text-cyan-200 font-semibold"
                              : "text-slate-300"
                          }`}
                        >
                          <span className="truncate">
                            <span className="font-mono text-slate-500 mr-1.5">
                              [{b.bone_id}]
                            </span>
                            {b.frame_name}
                          </span>
                          <span className="text-[10px] text-slate-400">
                            {b.weighted_vertex_count}v
                          </span>
                        </button>
                      ))
                    ) : inspection && inspection.frames.length > 0 ? (
                      inspection.frames.map((f) => (
                        <button
                          key={f.index}
                          onClick={() => setSelectedFrameIdx(f.index)}
                          className={`flex w-full items-center justify-between px-2 py-1.5 text-left text-[11px] hover:bg-slate-800/70 ${
                            selectedFrameIdx === f.index
                              ? "bg-cyan-500/20 text-cyan-200 font-semibold"
                              : "text-slate-300"
                          }`}
                        >
                          <span className="truncate">
                            #{f.index} {f.name}
                          </span>
                          <span className="text-[10px] text-slate-500">
                            pai {f.parent_index}
                          </span>
                        </button>
                      ))
                    ) : (
                      <div className="p-3 text-center text-[11px] text-slate-500">
                        Carregue um modelo DFF para inspecionar o esqueleto.
                      </div>
                    )}
                  </div>
                </div>

                {/* Transform Selected Bone / Frame */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-2.5 space-y-2.5">
                  <div className="font-semibold text-white">
                    Transformar{" "}
                    <span className="text-amber-300">
                      {selectedBone
                        ? `${selectedBone.frame_name} (ID ${selectedBone.bone_id})`
                        : `Frame #${selectedFrameIdx}`}
                    </span>
                  </div>

                  <div>
                    <div className="text-[10px] text-slate-400 mb-1">
                      Translação Local ΔX / ΔY / ΔZ (metros)
                    </div>
                    <div className="grid grid-cols-3 gap-1.5">
                      {(["X", "Y", "Z"] as const).map((axis, i) => (
                        <label key={axis} className="flex flex-col gap-0.5 text-[10px]">
                          <span className="text-slate-400">{axis}</span>
                          <input
                            type="number"
                            step="0.02"
                            value={deltaPos[i]}
                            onChange={(e) => {
                              const next: [number, number, number] = [...deltaPos];
                              next[i] = parseFloat(e.target.value) || 0;
                              setDeltaPos(next);
                            }}
                            className="rounded border border-slate-700 bg-slate-950 px-1.5 py-1 text-xs font-mono"
                          />
                        </label>
                      ))}
                    </div>
                  </div>

                  <div>
                    <div className="text-[10px] text-slate-400 mb-1">
                      Rotação Local RX / RY / RZ (graus)
                    </div>
                    <div className="grid grid-cols-3 gap-1.5">
                      {(["RX", "RY", "RZ"] as const).map((axis, i) => (
                        <label key={axis} className="flex flex-col gap-0.5 text-[10px]">
                          <span className="text-slate-400">{axis}</span>
                          <input
                            type="number"
                            step="5"
                            value={deltaRot[i]}
                            onChange={(e) => {
                              const next: [number, number, number] = [...deltaRot];
                              next[i] = parseFloat(e.target.value) || 0;
                              setDeltaRot(next);
                            }}
                            className="rounded border border-slate-700 bg-slate-950 px-1.5 py-1 text-xs font-mono"
                          />
                        </label>
                      ))}
                    </div>
                  </div>

                  <div>
                    <div className="text-[10px] text-slate-400 mb-1">
                      Escala do Osso SX / SY / SZ
                    </div>
                    <div className="grid grid-cols-3 gap-1.5">
                      {(["SX", "SY", "SZ"] as const).map((axis, i) => (
                        <label key={axis} className="flex flex-col gap-0.5 text-[10px]">
                          <span className="text-slate-400">{axis}</span>
                          <input
                            type="number"
                            step="0.05"
                            value={deltaScale[i]}
                            onChange={(e) => {
                              const next: [number, number, number] = [...deltaScale];
                              next[i] = parseFloat(e.target.value) || 1;
                              setDeltaScale(next);
                            }}
                            className="rounded border border-slate-700 bg-slate-950 px-1.5 py-1 text-xs font-mono"
                          />
                        </label>
                      ))}
                    </div>
                  </div>

                  <div className="space-y-1 pt-1">
                    <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={syncSkinBind}
                        onChange={(e) => setSyncSkinBind(e.target.checked)}
                        className="accent-cyan-500"
                      />
                      Sincronizar SkinPLG (recalcular inverse_bind_matrices)
                    </label>
                    <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={deformMeshWithBone}
                        onChange={(e) => setDeformMeshWithBone(e.target.checked)}
                        className="accent-cyan-500"
                      />
                      Deformar malha 3D junto com o osso
                    </label>
                  </div>

                  <button
                    onClick={() => void handleApplyBoneTransform()}
                    disabled={busy || !dto?.clump}
                    className="w-full rounded bg-cyan-600 py-1.5 text-xs font-semibold text-white hover:bg-cyan-500 disabled:opacity-40"
                  >
                    Aplicar Transformação no Esqueleto
                  </button>
                </div>

                {/* Add Dummy / Accessory Frame */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-2.5 space-y-2">
                  <div className="flex items-center gap-1 font-semibold text-slate-200">
                    <Plus className="h-3.5 w-3.5 text-emerald-400" />
                    Adicionar Dummy / Frame (Acessório ou Veículo)
                  </div>
                  <div className="flex gap-1.5">
                    <input
                      value={newDummyName}
                      onChange={(e) => setNewDummyName(e.target.value)}
                      placeholder="Nome (ex: headlights, hat_dummy)"
                      className="flex-1 rounded border border-slate-700 bg-slate-950 px-2 py-1 text-xs font-mono"
                    />
                    <button
                      onClick={() => void handleAddDummy(newDummyName, newDummyPos)}
                      disabled={busy || !dto?.clump}
                      className="rounded bg-emerald-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-40"
                    >
                      Adicionar
                    </button>
                  </div>
                  <div className="grid grid-cols-3 gap-1">
                    {([0, 1, 2] as const).map((i) => (
                      <input
                        key={i}
                        type="number"
                        step="0.1"
                        value={newDummyPos[i]}
                        onChange={(e) => {
                          const next: [number, number, number] = [...newDummyPos];
                          next[i] = parseFloat(e.target.value) || 0;
                          setNewDummyPos(next);
                        }}
                        className="rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 text-[11px] font-mono"
                      />
                    ))}
                  </div>
                  <div className="flex flex-wrap gap-1 pt-1">
                    {VEHICLE_DUMMY_PRESETS.map((dp) => (
                      <button
                        key={dp.name}
                        onClick={() => void handleAddDummy(dp.name, dp.pos)}
                        disabled={busy || !dto?.clump}
                        className="rounded border border-slate-700 bg-slate-800/80 px-1.5 py-0.5 text-[10px] font-mono text-slate-300 hover:border-emerald-500"
                      >
                        +{dp.name}
                      </button>
                    ))}
                  </div>
                </div>
              </>
            )}

            {/* ==================== TAB 2: SKIN WEIGHTS (SKIN_PLG) ==================== */}
            {panelTab === "weights" && (
              <>
                <div className="rounded-lg border border-amber-500/30 bg-amber-500/5 p-2.5 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="font-semibold text-amber-300">
                      Pintura de Pesos SkinPLG (0x0116)
                    </span>
                    <button
                      onClick={() => setShowWeightHeatmap((v) => !v)}
                      className="flex items-center gap-1 rounded border border-amber-500/40 px-2 py-0.5 text-[10px] text-amber-200"
                    >
                      <Eye className="h-3 w-3" /> {showWeightHeatmap ? "Ocultar" : "Mostrar"} Heatmap
                    </button>
                  </div>
                  <div className="text-[11px] text-slate-400">
                    Bone ativo:{" "}
                    <strong className="text-cyan-300">
                      {selectedBone
                        ? `#${selectedBone.bone_index} ${selectedBone.frame_name} (ID ${selectedBone.bone_id})`
                        : `#${selectedBoneIdx}`}
                    </strong>
                  </div>
                  {inspection && inspection.bones.length > 0 && (
                    <select
                      value={selectedBoneIdx}
                      onChange={(e) => setSelectedBoneIdx(Number(e.target.value))}
                      className="w-full rounded border border-slate-700 bg-slate-950 px-2 py-1 text-xs"
                    >
                      {inspection.bones.map((b) => (
                        <option key={b.bone_index} value={b.bone_index}>
                          #{b.bone_index} [{b.bone_id}] {b.frame_name} ({b.weighted_vertex_count} verts)
                        </option>
                      ))}
                    </select>
                  )}

                  <div className="space-y-1.5 pt-1">
                    <label className="block text-[11px]">
                      Raio do Pincel: <span className="font-mono text-cyan-300">{paintRadius.toFixed(2)}m</span>
                      <input
                        type="range"
                        min={0.04}
                        max={0.8}
                        step={0.02}
                        value={paintRadius}
                        onChange={(e) => setPaintRadius(parseFloat(e.target.value))}
                        className="w-full accent-cyan-400"
                      />
                    </label>
                    <label className="block text-[11px]">
                      Peso Alvo: <span className="font-mono text-amber-300">{Math.round(paintWeight * 100)}%</span>
                      <input
                        type="range"
                        min={0}
                        max={1}
                        step={0.05}
                        value={paintWeight}
                        onChange={(e) => setPaintWeight(parseFloat(e.target.value))}
                        className="w-full accent-amber-400"
                      />
                    </label>
                    <label className="block text-[11px]">
                      Força da Mistura: <span className="font-mono text-emerald-300">{Math.round(paintStrength * 100)}%</span>
                      <input
                        type="range"
                        min={0.1}
                        max={1}
                        step={0.05}
                        value={paintStrength}
                        onChange={(e) => setPaintStrength(parseFloat(e.target.value))}
                        className="w-full accent-emerald-400"
                      />
                    </label>
                  </div>

                  <button
                    onClick={() => setInteractiveBrushEnabled((v) => !v)}
                    disabled={!dto?.clump}
                    className={`w-full rounded py-1.5 text-xs font-semibold ${
                      interactiveBrushEnabled
                        ? "bg-rose-600 text-white"
                        : "bg-cyan-600 text-white hover:bg-cyan-500"
                    }`}
                  >
                    {interactiveBrushEnabled
                      ? "Clique na Malha 3D para Pintar Pesos (Ativo)"
                      : "Ativar Pincel de Pesos no Viewport 3D"}
                  </button>
                </div>

                {/* One-click Rigging Operations */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-2.5 space-y-2">
                  <div className="font-semibold text-white flex items-center gap-1.5">
                    <Sparkles className="h-3.5 w-3.5 text-violet-400" />
                    Ferramentas Automáticas de Rigging
                  </div>
                  <label className="block text-[11px] text-slate-300">
                    Nitidez do Auto-Rig: <span className="font-mono text-violet-300">{autoRigSharpness.toFixed(1)}</span>
                    <input
                      type="range"
                      min={2.0}
                      max={10.0}
                      step={0.5}
                      value={autoRigSharpness}
                      onChange={(e) => setAutoRigSharpness(parseFloat(e.target.value))}
                      className="w-full accent-violet-400"
                    />
                  </label>
                  <button
                    onClick={() =>
                      void runWeightOps(
                        [
                          {
                            op: "auto_rig_proximity",
                            sharpness: autoRigSharpness,
                            max_influences: 4,
                          },
                        ],
                        "Auto-Rig completo recalculado em todos os ossos do esqueleto!",
                      )
                    }
                    disabled={busy || !dto?.clump}
                    className="w-full rounded bg-violet-600 py-1.5 text-xs font-semibold text-white hover:bg-violet-500 disabled:opacity-40"
                  >
                    Auto-Rig Completo (Pesos por Proximidade)
                  </button>
                  <div className="grid grid-cols-2 gap-1.5">
                    <button
                      onClick={() =>
                        void runWeightOps(
                          [{ op: "smooth_weights", iterations: 2, factor: 0.45 }],
                          "Pesos suavizados nas articulações (Laplaciano).",
                        )
                      }
                      disabled={busy || !dto?.clump}
                      className="rounded border border-slate-700 bg-slate-800 py-1.5 text-[11px] hover:bg-slate-700 disabled:opacity-40"
                    >
                      Suavizar Juntas
                    </button>
                    <button
                      onClick={() =>
                        void runWeightOps(
                          [{ op: "normalize_all" }],
                          "Todos os vértices normalizados estritamente para soma = 1.0!",
                        )
                      }
                      disabled={busy || !dto?.clump}
                      className="rounded border border-emerald-500/40 bg-emerald-600/20 py-1.5 text-[11px] text-emerald-200 hover:bg-emerald-600/35 disabled:opacity-40"
                    >
                      Normalizar (= 1.0)
                    </button>
                  </div>

                  {/* Remap Bone A -> B */}
                  {inspection && inspection.bones.length > 1 && (
                    <div className="pt-2 border-t border-slate-800 space-y-1.5">
                      <div className="text-[11px] text-slate-400">
                        Transferir pesos do bone #{selectedBoneIdx} para:
                      </div>
                      <div className="flex gap-1.5">
                        <select
                          value={remapTargetBone}
                          onChange={(e) => setRemapTargetBone(Number(e.target.value))}
                          className="flex-1 rounded border border-slate-700 bg-slate-950 px-2 py-1 text-[11px]"
                        >
                          {inspection.bones.map((b) => (
                            <option key={b.bone_index} value={b.bone_index}>
                              #{b.bone_index} {b.frame_name}
                            </option>
                          ))}
                        </select>
                        <button
                          onClick={() =>
                            void runWeightOps(
                              [
                                {
                                  op: "remap_bone",
                                  from_bone_index: selectedBoneIdx,
                                  to_bone_index: remapTargetBone,
                                },
                              ],
                              `Pesos remapeados do bone #${selectedBoneIdx} → #${remapTargetBone}.`,
                            )
                          }
                          disabled={busy}
                          className="rounded bg-slate-700 px-2.5 py-1 text-[11px] hover:bg-slate-600"
                        >
                          Remapear
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              </>
            )}

            {/* ==================== TAB 3: 3D MODELING & SCULPT ==================== */}
            {panelTab === "sculpt" && (
              <>
                <div className="rounded-lg border border-rose-500/30 bg-rose-500/5 p-2.5 space-y-2">
                  <div className="font-semibold text-rose-300">
                    Sculpt 3D Direto na Malha (Preserva SkinPLG & UVs)
                  </div>
                  <div className="grid grid-cols-2 gap-1.5">
                    {(
                      [
                        { id: "inflate", label: "Inflar (+)" },
                        { id: "deflate", label: "Afinar (-)" },
                        { id: "grab", label: "Puxar / Mover" },
                        { id: "smooth", label: "Suavizar Malha" },
                      ] as const
                    ).map((m) => (
                      <button
                        key={m.id}
                        onClick={() => setSculptMode(m.id)}
                        className={`rounded py-1.5 text-[11px] font-medium border ${
                          sculptMode === m.id
                            ? "border-rose-400 bg-rose-500/25 text-white"
                            : "border-slate-700 bg-slate-900 text-slate-300"
                        }`}
                      >
                        {m.label}
                      </button>
                    ))}
                  </div>

                  <label className="block text-[11px]">
                    Raio do Pincel: <span className="font-mono text-rose-300">{sculptRadius.toFixed(2)}m</span>
                    <input
                      type="range"
                      min={0.04}
                      max={0.8}
                      step={0.02}
                      value={sculptRadius}
                      onChange={(e) => setSculptRadius(parseFloat(e.target.value))}
                      className="w-full accent-rose-500"
                    />
                  </label>
                  <label className="block text-[11px]">
                    Intensidade: <span className="font-mono text-rose-300">{sculptStrength.toFixed(3)}m</span>
                    <input
                      type="range"
                      min={0.005}
                      max={0.12}
                      step={0.005}
                      value={sculptStrength}
                      onChange={(e) => setSculptStrength(parseFloat(e.target.value))}
                      className="w-full accent-rose-500"
                    />
                  </label>

                  {sculptMode === "grab" && (
                    <div className="grid grid-cols-3 gap-1">
                      {(["ΔX", "ΔY", "ΔZ"] as const).map((lbl, i) => (
                        <label key={lbl} className="text-[10px] text-slate-400">
                          {lbl}
                          <input
                            type="number"
                            step="0.02"
                            value={grabAxis[i]}
                            onChange={(e) => {
                              const next: [number, number, number] = [...grabAxis];
                              next[i] = parseFloat(e.target.value) || 0;
                              setGrabAxis(next);
                            }}
                            className="w-full rounded border border-slate-700 bg-slate-950 px-1.5 py-0.5 text-xs font-mono text-white"
                          />
                        </label>
                      ))}
                    </div>
                  )}

                  <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={sculptSymmetryX}
                      onChange={(e) => setSculptSymmetryX(e.target.checked)}
                      className="accent-rose-500"
                    />
                    Simetria Espelhada no Eixo X (Esq/Dir)
                  </label>

                  <button
                    onClick={() => setInteractiveBrushEnabled((v) => !v)}
                    disabled={!dto?.clump}
                    className={`w-full rounded py-1.5 text-xs font-semibold ${
                      interactiveBrushEnabled
                        ? "bg-rose-600 text-white"
                        : "bg-slate-800 border border-rose-500/40 text-rose-200 hover:bg-rose-600/30"
                    }`}
                  >
                    {interactiveBrushEnabled
                      ? "Pincel Sculpt ATIVO — Clique na malha 3D"
                      : "Ativar Pincel Sculpt no Viewport"}
                  </button>
                </div>

                {/* Body Proportions by Bone (Ped Sculpt Presets) */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-2.5 space-y-2">
                  <div className="font-semibold text-cyan-300">
                    Proporções Corporais por Osso (SkinPLG)
                  </div>
                  <label className="block text-[11px]">
                    Fator de Escala:{" "}
                    <span className="font-mono text-cyan-300">{propScale.toFixed(2)}x</span>
                    <input
                      type="range"
                      min={0.6}
                      max={1.6}
                      step={0.05}
                      value={propScale}
                      onChange={(e) => setPropScale(parseFloat(e.target.value))}
                      className="w-full accent-cyan-400"
                    />
                  </label>
                  <div className="grid grid-cols-2 gap-1.5">
                    {[
                      { label: "Cabeça (ID 5)", ids: [5] },
                      { label: "Torso / Peito (ID 3)", ids: [3] },
                      { label: "Braços (22/32)", ids: [22, 23, 32, 33] },
                      { label: "Pernas (41/51)", ids: [41, 42, 51, 52] },
                    ].map((preset) => (
                      <button
                        key={preset.label}
                        disabled={busy || !inspection?.is_skinned}
                        onClick={() =>
                          void runSculptOps(
                            preset.ids.map((id) => ({
                              op: "scale_bone_region",
                              bone_id: id,
                              scale: [propScale, propScale, propScale],
                            })),
                            `Proporção '${preset.label}' ajustada (${propScale.toFixed(2)}x)!`,
                          )
                        }
                        className="rounded border border-slate-700 bg-slate-800 px-2 py-1.5 text-[11px] hover:border-cyan-500 disabled:opacity-35"
                      >
                        {preset.label}
                      </button>
                    ))}
                  </div>
                  <div className="grid grid-cols-2 gap-1.5 pt-1">
                    <button
                      disabled={busy || !dto?.clump}
                      onClick={() =>
                        void runSculptOps(
                          [
                            {
                              op: "smooth_sphere",
                              center: [0, 0, 0],
                              radius: 0,
                              strength: 0.35,
                              iterations: 1,
                            },
                          ],
                          "Suavização global aplicada à malha!",
                        )
                      }
                      className="rounded border border-slate-700 bg-slate-800 py-1.5 text-[11px] hover:bg-slate-700 disabled:opacity-35"
                    >
                      Suavizar Malha Inteira
                    </button>
                    <button
                      disabled={busy || !dto?.clump}
                      onClick={() =>
                        void runSculptOps(
                          [{ op: "mirror_x" }],
                          "Malha espelhada no eixo X!",
                        )
                      }
                      className="rounded border border-slate-700 bg-slate-800 py-1.5 text-[11px] hover:bg-slate-700 disabled:opacity-35"
                    >
                      Espelhar X
                    </button>
                  </div>
                </div>
              </>
            )}

            {/* ==================== TAB 4: COLLISION COL3 & GAME VALIDATOR ==================== */}
            {panelTab === "collision" && (
              <>
                {/* Game-Readiness Validator Card */}
                {validation && (
                  <div
                    className={`rounded-lg border p-3 space-y-2 ${
                      validation.game_ready
                        ? "border-emerald-500/40 bg-emerald-500/10"
                        : "border-rose-500/40 bg-rose-500/10"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-1.5 font-bold text-sm">
                        {validation.game_ready ? (
                          <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                        ) : (
                          <AlertTriangle className="h-4 w-4 text-rose-400" />
                        )}
                        <span>
                          {validation.game_ready
                            ? "Pronto p/ Instalar no GTA SA!"
                            : "Correções Necessárias"}
                        </span>
                      </div>
                      <span className="font-mono text-xs font-bold">
                        {validation.score}/100
                      </span>
                    </div>
                    <div className="grid grid-cols-2 gap-1 text-[11px] text-slate-300">
                      <div>Tipo: <strong>{validation.target_kind}</strong></div>
                      <div>RW: <strong className="font-mono">{validation.rw_version_hex}</strong></div>
                      <div>SkinPLG: <strong>{validation.is_skinned ? "Sim" : "Não"}</strong></div>
                      <div>COL3 Embutida: <strong>{validation.has_embedded_col ? "Sim" : "Não"}</strong></div>
                    </div>
                    {validation.errors.length > 0 && (
                      <ul className="space-y-1 text-[11px] text-rose-200 list-disc pl-4">
                        {validation.errors.map((e, i) => (
                          <li key={i}>{e}</li>
                        ))}
                      </ul>
                    )}
                    {validation.warnings.length > 0 && (
                      <ul className="space-y-1 text-[11px] text-amber-200 list-disc pl-4">
                        {validation.warnings.map((w, i) => (
                          <li key={i}>{w}</li>
                        ))}
                      </ul>
                    )}
                  </div>
                )}

                {/* COL3 Generator & Embed */}
                <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-2.5 space-y-2">
                  <div className="font-semibold text-emerald-300 flex items-center gap-1.5">
                    <Box className="h-3.5 w-3.5" />
                    Colisão COL3 (Embutida 0x0253F2FA & Standalone)
                  </div>
                  <label className="block text-[11px] text-slate-300">
                    Material de Superfície COL3:
                    <select
                      value={colSurfaceMat}
                      onChange={(e) => setColSurfaceMat(Number(e.target.value))}
                      className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1 text-xs"
                    >
                      {COL_SURFACE_MATERIALS.map((m) => (
                        <option key={m.id} value={m.id}>
                          {m.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <button
                    onClick={() => void handleGenerateCol()}
                    disabled={busy || !dto?.clump}
                    className="flex w-full items-center justify-center gap-1.5 rounded bg-emerald-600/80 py-1.5 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-40"
                  >
                    <RefreshCw className="h-3.5 w-3.5" />
                    Gerar & Embutir COL3 no DFF
                  </button>
                </div>

                {/* Direct ModLoader Installation */}
                <div className="rounded-lg border border-cyan-500/30 bg-cyan-500/5 p-2.5 space-y-2">
                  <div className="font-semibold text-cyan-300">
                    Instalar no GTA San Andreas (ModLoader)
                  </div>
                  <label className="block text-[11px] text-slate-300">
                    Pasta do Mod no ModLoader:
                    <input
                      value={saveModFolder}
                      onChange={(e) => setSaveModFolder(e.target.value)}
                      className="mt-0.5 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1 text-xs font-mono"
                    />
                  </label>
                  <label className="block text-[11px] text-slate-300">
                    Nome do Modelo (sem .dff):
                    <input
                      value={saveFileStem}
                      onChange={(e) => setSaveFileStem(e.target.value)}
                      className="mt-0.5 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1 text-xs font-mono"
                    />
                  </label>
                  <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={alsoSaveCol}
                      onChange={(e) => setAlsoSaveCol(e.target.checked)}
                      className="accent-emerald-500"
                    />
                    Gerar e salvar também <code>.col</code> standalone (objetos/mapa)
                  </label>
                  <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={alsoSaveTxd}
                      onChange={(e) => setAlsoSaveTxd(e.target.checked)}
                      className="accent-cyan-500"
                    />
                    Gerar e salvar também <code>.txd</code> ({dto?.textures.length ?? 0} textura(s) em cache)
                  </label>
                  <button
                    onClick={() => void handleSaveModloader()}
                    disabled={busy || !dto?.clump}
                    className="w-full rounded bg-emerald-600 py-2 text-xs font-bold text-white hover:bg-emerald-500 disabled:opacity-40"
                  >
                    Instalar DFF{alsoSaveTxd ? " + TXD" : ""}{alsoSaveCol ? " + COL3" : ""} no ModLoader
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      </div>

      {/* Modal: Import .OBJ -> Game-Ready GTA SA .DFF */}
      {showObjModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
          <div className="w-full max-w-lg rounded-xl border border-slate-700 bg-[#111827] shadow-2xl">
            <div className="flex items-center justify-between border-b border-slate-800 px-4 py-3">
              <div className="flex items-center gap-2">
                <FileUp className="h-4 w-4 text-violet-400" />
                <span className="text-sm font-bold text-white">
                  Compilar .OBJ → .DFF GTA San Andreas (RW 3.6 + Auto-Rig + COL3)
                </span>
              </div>
              <button
                onClick={() => setShowObjModal(false)}
                className="rounded p-1 text-slate-400 hover:bg-slate-800 hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="p-4 space-y-3 text-xs">
              <div>
                <label className="text-slate-300 font-medium">Arquivo Wavefront .OBJ</label>
                <div className="mt-1 flex gap-1.5">
                  <input
                    value={objPath}
                    onChange={(e) => setObjPath(e.target.value)}
                    placeholder="C:\modelos\meu_personagem.obj"
                    className="flex-1 rounded border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono text-xs"
                  />
                  <button
                    onClick={() => void handleBrowseObj()}
                    className="rounded border border-slate-700 bg-slate-800 px-3 py-1.5 hover:bg-slate-700"
                  >
                    Procurar...
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <label className="block">
                  <span className="text-slate-300 font-medium">Nome do Modelo (ex: smoke)</span>
                  <input
                    value={objModelName}
                    onChange={(e) => setObjModelName(e.target.value)}
                    className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono"
                  />
                </label>
                <label className="block">
                  <span className="text-slate-300 font-medium">Tipo no GTA SA</span>
                  <select
                    value={objKind}
                    onChange={(e) =>
                      setObjKind(e.target.value as "ped" | "vehicle" | "object")
                    }
                    className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5"
                  >
                    <option value="ped">Personagem / Ped (Auto-Rig 32 Bones)</option>
                    <option value="vehicle">Veículo (Chassis + COL3 Embutida)</option>
                    <option value="object">Objeto / Prop de Mapa (Prelight + COL3)</option>
                  </select>
                </label>
              </div>

              <div className="grid grid-cols-3 gap-3">
                <label className="block">
                  <span className="text-slate-300">Eixo Superior</span>
                  <select
                    value={objUpAxis}
                    onChange={(e) => setObjUpAxis(e.target.value as "y" | "z")}
                    className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5"
                  >
                    <option value="y">Y-Up (Blender / Mixamo)</option>
                    <option value="z">Z-Up (GTA SA nativo)</option>
                  </select>
                </label>
                <label className="block">
                  <span className="text-slate-300">Escala</span>
                  <input
                    type="number"
                    step="0.1"
                    value={objScale}
                    onChange={(e) => setObjScale(parseFloat(e.target.value) || 1)}
                    className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5 font-mono"
                  />
                </label>
                <label className="block">
                  <span className="text-slate-300">Textura Padrão</span>
                  <input
                    value={objDefaultTex}
                    onChange={(e) => setObjDefaultTex(e.target.value)}
                    placeholder="(opcional)"
                    className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2 py-1.5 font-mono"
                  />
                </label>
              </div>

              {objKind === "ped" && (
                <div className="rounded border border-cyan-500/30 bg-cyan-500/5 p-2.5 space-y-2">
                  <label className="block">
                    <span className="text-cyan-300 font-medium">
                      Ped Doador de Esqueleto HAnimPLG (32 Bones)
                    </span>
                    <input
                      value={objDonorPed}
                      onChange={(e) => setObjDonorPed(e.target.value)}
                      placeholder="smoke, male01, fam1 ou caminho .dff"
                      className="mt-1 w-full rounded border border-slate-700 bg-slate-950 px-2.5 py-1 font-mono"
                    />
                  </label>
                  <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={objFitSkeleton}
                      onChange={(e) => setObjFitSkeleton(e.target.checked)}
                      className="accent-cyan-500"
                    />
                    Auto-alinhar altura e centro do OBJ ao esqueleto doador antes do Auto-Rig
                  </label>
                </div>
              )}

              {objKind !== "ped" && (
                <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={objKind === "vehicle" || objEmbedCol}
                    onChange={(e) => setObjEmbedCol(e.target.checked)}
                    className="accent-emerald-500"
                  />
                  Embutir colisão COL3 no chunk 0x0253F2FA dentro do DFF
                </label>
              )}
            </div>

            <div className="flex justify-end gap-2 border-t border-slate-800 px-4 py-3">
              <button
                onClick={() => setShowObjModal(false)}
                className="rounded border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs hover:bg-slate-700"
              >
                Cancelar
              </button>
              <button
                onClick={() => void handleCompileObj()}
                disabled={busy}
                className="rounded bg-violet-600 px-4 py-1.5 text-xs font-bold text-white hover:bg-violet-500 disabled:opacity-40"
              >
                {busy ? "Compilando..." : "Compilar & Abrir no Estúdio"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Modal: Convert External 3D Character (.GLB/.GLTF/.OBJ/.DFF) Skeleton -> GTA SA 32 Bones */}
      {showConvertModal && (
        <ConvertSkeletonModal
          onClose={() => setShowConvertModal(false)}
          onToast={onToast}
          onSuccess={(outcome) => {
            hasFramedRef.current = false;
            setAnimPlaying(false);
            applyDto(outcome.state);
            if (outcome.report.extracted_textures.length > 0) {
              setAlsoSaveTxd(true);
            }
            setShowConvertModal(false);
            onToast(
              "ok",
              `Esqueleto convertido (${outcome.report.detected_convention} → GTA SA 32 bones, modo ${outcome.report.transfer_mode_used}, nota ${outcome.report.validation.score}/100)!`,
            );
          }}
        />
      )}

      {/* Modal: Overlay Another Character's Skin onto Current Original GTA Ped Bones */}
      {showOverlayModal && dto?.model_name && (
        <OverlaySkinModal
          baseModelName={dto.model_name}
          catalog={catalog}
          preferModloader={preferModloader}
          onClose={() => setShowOverlayModal(false)}
          onToast={onToast}
          onSuccess={(outcome) => {
            setAnimPlaying(false);
            applyDto(outcome.state);
            if (outcome.state.textures.length > 0) {
              setAlsoSaveTxd(true);
            }
            setShowOverlayModal(false);
            onToast(
              "ok",
              `Skin sobreposta nos ossos originais de ${dto.model_name} (modo ${outcome.report.transfer_mode_used}, ${outcome.report.vertices} verts, pronto p/ o jogo)!`,
            );
          }}
        />
      )}
    </div>
  );
}
