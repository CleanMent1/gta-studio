import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { open, save } from "../i18n/dialog";
import {
  Archive,
  Bone,
  Copy,
  Crosshair,
  Download,
  FolderOpen,
  GitMerge,
  Grid3x3,
  Package,
  Pause,
  Pencil,
  PersonStanding,
  Play,
  Repeat,
  RotateCcw,
  Save,
  Scissors,
  Search,
  SkipBack,
  SkipForward,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { ifpApi } from "../api/ifpApi";
import {
  modloaderApi,
  type ModLoaderSaveResult,
} from "../api/modloaderApi";
import { regionApi } from "../api/regionApi";
import { viewportApi } from "../api/viewportApi";
import type {
  CatalogModel,
  GameCatalog,
  GameIfpEntry,
} from "../types/catalog";
import type {
  IfpAnimation,
  IfpState,
  IfpVersion,
  WeaponScene,
} from "../types/ifp";
import type { ImgState } from "../types/img";
import type { DecodedRgbaTexture, ViewportScene } from "../types/viewport";
import {
  applyIfpPose,
  buildPedRig,
  type PedRigInstance,
  resetRigPose,
} from "../utils/skinningEngine";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import { hideWeaponMuzzleFlash } from "../utils/weaponMuzzle";

interface IfpStudioViewProps {
  isActive?: boolean;
  ifp: IfpState | null;
  catalog: GameCatalog | null;
  scene: ViewportScene | null;
  img: ImgState | null;
  txdRevision: number;
  onIfpChange: (next: IfpState | null) => void;
  onSceneChange: (next: ViewportScene) => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

export function IfpStudioView({
  isActive = true,
  ifp,
  catalog,
  scene,
  img,
  txdRevision,
  onIfpChange,
  onSceneChange,
  onModLoaderSaved,
  notify,
}: IfpStudioViewProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const gtaRootRef = useRef<THREE.Group | null>(null);
  const gridRef = useRef<THREE.GridHelper | null>(null);
  const rigRef = useRef<PedRigInstance | null>(null);
  const weaponDisposablesRef = useRef<Array<{ dispose: () => void }>>([]);

  // Animation playback & sidebar browser state
  const [sidebarTab, setSidebarTab] = useState<"anims" | "ifps" | "peds">("anims");
  const [pedQuery, setPedQuery] = useState("");
  const [ifpFileQuery, setIfpFileQuery] = useState("");
  const [loadingPed, setLoadingPed] = useState(false);
  const [selectedAnimIdx, setSelectedAnimIdx] = useState<number | null>(null);
  const [activeAnim, setActiveAnim] = useState<IfpAnimation | null>(null);
  const [query, setQuery] = useState("");
  const [playing, setPlaying] = useState(true);
  const [loop, setLoop] = useState(true);
  const [speed, setSpeed] = useState(1.0);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);

  // Refs synced for 60fps requestAnimationFrame loop without React re-renders
  const animRef = useRef<IfpAnimation | null>(null);
  const playingRef = useRef(true);
  const loopRef = useRef(true);
  const speedRef = useRef(1.0);
  const timeRef = useRef(0);
  const durationRef = useRef(0);
  const rootLockRef = useRef(true);
  const isActiveRef = useRef(isActive);
  isActiveRef.current = isActive;

  // Visual toggles
  const [showPed, setShowPed] = useState(true);
  const [showBones, setShowBones] = useState(true);
  const [rootLock, setRootLock] = useState(true);
  const [wireframe, setWireframe] = useState(false);
  const [showGrid, setShowGrid] = useState(true);

  // Weapon attachment
  const [weapon, setWeapon] = useState<WeaponScene | null>(null);
  const [weaponTexVersion, setWeaponTexVersion] = useState(0);
  const weaponTexMapRef = useRef<Map<string, DecodedRgbaTexture>>(new Map());
  const [showImgWeaponPicker, setShowImgWeaponPicker] = useState(false);
  const [weaponQuery, setWeaponQuery] = useState("");

  // Ped textures
  const [pedTexVersion, setPedTexVersion] = useState(0);
  const pedTexMapRef = useRef<Map<string, DecodedRgbaTexture>>(new Map());

  // Rename / Duplicate modal
  const [nameModal, setNameModal] = useState<{
    mode: "rename" | "duplicate";
    index: number;
    value: string;
  } | null>(null);

  useEffect(() => {
    playingRef.current = playing;
  }, [playing]);
  useEffect(() => {
    loopRef.current = loop;
  }, [loop]);
  useEffect(() => {
    speedRef.current = speed;
  }, [speed]);
  useEffect(() => {
    rootLockRef.current = rootLock;
  }, [rootLock]);

  // Load initial weapon state
  useEffect(() => {
    ifpApi
      .getWeapon()
      .then((w) => setWeapon(w))
      .catch(() => {});
  }, []);

  // Load full keyframe data when selected animation changes
  useEffect(() => {
    if (!ifp || selectedAnimIdx === null) {
      setActiveAnim(null);
      animRef.current = null;
      setDuration(0);
      durationRef.current = 0;
      timeRef.current = 0;
      setCurrentTime(0);
      if (rigRef.current) resetRigPose(rigRef.current);
      return;
    }
    let cancelled = false;
    ifpApi
      .getAnimation(selectedAnimIdx)
      .then((anim) => {
        if (cancelled) return;
        const dur = anim.tracks.reduce((mx, tr) => {
          const last = tr.frames[tr.frames.length - 1]?.time ?? 0;
          return Math.max(mx, last);
        }, 0);
        setActiveAnim(anim);
        animRef.current = anim;
        setDuration(dur);
        durationRef.current = dur;
        timeRef.current = 0;
        setCurrentTime(0);
        if (rigRef.current) {
          applyIfpPose(rigRef.current, anim, 0, rootLockRef.current);
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [ifp, selectedAnimIdx]);

  // Auto-select first animation when a new IFP is opened
  useEffect(() => {
    if (!ifp || ifp.animations.length === 0) {
      setSelectedAnimIdx(null);
      return;
    }
    setSelectedAnimIdx((prev) =>
      prev !== null && prev < ifp.animations.length ? prev : 0,
    );
  }, [ifp?.file_name, ifp?.animations.length]);

  // Fetch ped RGBA textures
  useEffect(() => {
    let cancelled = false;
    const found = (scene?.textures ?? []).filter((t) => t.found);
    if (found.length === 0) {
      pedTexMapRef.current.clear();
      setPedTexVersion((v) => v + 1);
      return;
    }
    Promise.all(
      found.map(async (b) => {
        try {
          const dec = await viewportApi.getTextureRgba(b.name);
          return [b.name.toLowerCase(), dec] as const;
        } catch {
          return null;
        }
      }),
    ).then((res) => {
      if (cancelled) return;
      const map = new Map<string, DecodedRgbaTexture>();
      for (const item of res) {
        if (item) map.set(item[0], item[1]);
      }
      pedTexMapRef.current = map;
      setPedTexVersion((v) => v + 1);
    });
    return () => {
      cancelled = true;
    };
  }, [scene?.textures, txdRevision]);

  // Fetch weapon RGBA textures
  useEffect(() => {
    let cancelled = false;
    if (!weapon || weapon.found_textures.length === 0) {
      weaponTexMapRef.current.clear();
      setWeaponTexVersion((v) => v + 1);
      return;
    }
    Promise.all(
      weapon.found_textures.map(async (name) => {
        try {
          const dec = await ifpApi.getWeaponTextureRgba(name);
          return [name.toLowerCase(), dec] as const;
        } catch {
          return null;
        }
      }),
    ).then((res) => {
      if (cancelled) return;
      const map = new Map<string, DecodedRgbaTexture>();
      for (const item of res) {
        if (item) map.set(item[0], item[1]);
      }
      weaponTexMapRef.current = map;
      setWeaponTexVersion((v) => v + 1);
    });
    return () => {
      cancelled = true;
    };
  }, [weapon]);

  // Fit camera to pedestrian rig
  const fitCamera = useCallback(() => {
    const cam = cameraRef.current;
    const controls = controlsRef.current;
    const root = gtaRootRef.current;
    if (!cam || !controls || !root) return;

    root.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(root);
    if (box.isEmpty()) {
      cam.position.set(2.2, 1.4, 2.8);
      controls.target.set(0, 0.9, 0);
      controls.update();
      return;
    }
    const center = box.getCenter(new THREE.Vector3());
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    const radius = Math.max(sphere.radius, 0.7);
    const dist = radius * 2.8;
    cam.position.set(center.x + dist * 0.65, center.y + dist * 0.25, center.z + dist * 0.85);
    controls.target.copy(center);
    controls.update();
  }, []);

  // Initialize Three.js WebGL2 engine + 60fps SLERP animation loop
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      powerPreference: "high-performance",
    });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(el.clientWidth || 640, el.clientHeight || 480);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    el.innerHTML = "";
    el.appendChild(renderer.domElement);
    rendererRef.current = renderer;

    const threeScene = new THREE.Scene();
    threeScene.background = new THREE.Color(0x111216);

    const camera = new THREE.PerspectiveCamera(
      45,
      (el.clientWidth || 640) / Math.max(1, el.clientHeight || 480),
      0.05,
      500,
    );
    camera.position.set(2.2, 1.4, 2.8);
    cameraRef.current = camera;

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.08;
    controls.target.set(0, 0.9, 0);
    controlsRef.current = controls;

    // 3-Point Studio Lighting
    const hemi = new THREE.HemisphereLight(0xe0f2fe, 0x27272a, 1.0);
    const key = new THREE.DirectionalLight(0xfffbeb, 1.4);
    key.position.set(6, 10, 8);
    const fill = new THREE.DirectionalLight(0x93c5fd, 0.55);
    fill.position.set(-8, 6, -6);
    threeScene.add(hemi, key, fill);

    const grid = new THREE.GridHelper(10, 20, 0x3f3f46, 0x27272a);
    threeScene.add(grid);
    gridRef.current = grid;

    // GTA Z-up -> Three.js Y-up
    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2;
    threeScene.add(gtaRoot);
    gtaRootRef.current = gtaRoot;

    let rafId = 0;
    let lastTs = performance.now();
    let uiSyncAcc = 0;

    const tick = (now: number) => {
      rafId = requestAnimationFrame(tick);
      if (!isActiveRef.current) {
        lastTs = now;
        return;
      }
      const dt = Math.min(0.1, (now - lastTs) / 1000);
      lastTs = now;

      const anim = animRef.current;
      const rig = rigRef.current;
      const dur = durationRef.current;

      if (anim && rig && playingRef.current && dur > 0) {
        let nextT = timeRef.current + dt * speedRef.current;
        if (nextT >= dur) {
          if (loopRef.current) {
            nextT = nextT % dur;
          } else {
            nextT = dur;
            playingRef.current = false;
            setPlaying(false);
          }
        }
        timeRef.current = nextT;
        applyIfpPose(rig, anim, nextT, rootLockRef.current);

        uiSyncAcc += dt;
        if (uiSyncAcc >= 0.05) {
          uiSyncAcc = 0;
          setCurrentTime(nextT);
        }
      }

      controls.update();
      renderer.render(threeScene, camera);
    };
    rafId = requestAnimationFrame(tick);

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
      if (rigRef.current) {
        for (const d of rigRef.current.disposables) d.dispose();
        rigRef.current = null;
      }
      for (const d of weaponDisposablesRef.current) d.dispose();
    };
  }, []);

  // Rebuild Pedestrian SkinnedMesh rig when DFF or textures change
  useEffect(() => {
    const gtaRoot = gtaRootRef.current;
    if (!gtaRoot) return;

    while (gtaRoot.children.length > 0) {
      gtaRoot.remove(gtaRoot.children[0]);
    }
    if (rigRef.current) {
      for (const d of rigRef.current.disposables) d.dispose();
      rigRef.current = null;
    }

    if (!scene?.clump) return;

    const rig = buildPedRig(scene.clump, pedTexMapRef.current, wireframe);
    rig.meshGroup.visible = showPed;
    rig.skeletonLines.visible = showBones;
    gtaRoot.add(rig.root);
    rigRef.current = rig;

    if (animRef.current) {
      applyIfpPose(rig, animRef.current, timeRef.current, rootLockRef.current);
    }
    setTimeout(() => fitCamera(), 30);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scene?.clump, pedTexVersion, wireframe]);

  // Attach / update Arm Weapon on right-hand bone slot
  useEffect(() => {
    const rig = rigRef.current;
    if (!rig) return;

    while (rig.weaponSlot.children.length > 0) {
      rig.weaponSlot.remove(rig.weaponSlot.children[0]);
    }
    for (const d of weaponDisposablesRef.current) d.dispose();
    weaponDisposablesRef.current = [];

    if (!weapon) return;

    const built = buildDffSceneGraph(weapon.clump, weaponTexMapRef.current, {
      lightingMode: "studio",
      nightBlend: 0,
      wireframe,
      backfaceCulling: false,
      show2dfx: false,
      hiddenAtomics: new Set(),
    });
    // Arma na mão sem atirar: o flash do cano fica escondido
    hideWeaponMuzzleFlash(built.root);
    rig.weaponSlot.add(built.root);
    weaponDisposablesRef.current = built.disposables;
  }, [weapon, weaponTexVersion, scene?.clump, pedTexVersion, wireframe]);

  // Visibility toggles
  useEffect(() => {
    if (rigRef.current) {
      rigRef.current.meshGroup.visible = showPed;
      rigRef.current.skeletonLines.visible = showBones;
    }
    if (gridRef.current) gridRef.current.visible = showGrid;
  }, [showPed, showBones, showGrid]);

  // File / IFP actions
  const handleOpenIfp = async () => {
    const picked = await open({
      title: "Abrir arquivo de animações GTA (.ifp)",
      filters: [{ name: "GTA Animation Archive", extensions: ["ifp"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const next = await ifpApi.openFile(picked);
      onIfpChange(next);
      notify("ok", `IFP aberto: ${next.file_name} (${next.animations.length} animações)`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleOpenPedDff = async () => {
    const picked = await open({
      title: "Abrir pedestre (.dff com SkinPLG/HAnimPLG)",
      filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const next = await viewportApi.loadDffFile(picked);
      onSceneChange(next);
      notify(
        "ok",
        `Pedestre carregado: ${next.dff_name} (${next.clump?.bone_hierarchy.length ?? 0} ossos)`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleSaveIfp = async () => {
    if (!ifp) return;
    if (!ifp.file_path && !ifp.img_origin) {
      await handleSaveIfpAs();
      return;
    }
    try {
      const next = await ifpApi.save();
      onIfpChange(next);
      notify(
        "ok",
        next.img_origin
          ? `Salvo diretamente no IMG: ${next.img_origin.img_name} → ${next.img_origin.entry_name}`
          : `IFP salvo: ${next.file_name}`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleSaveIfpAs = async () => {
    if (!ifp) return;
    const dest = await save({
      title: "Salvar IFP como...",
      defaultPath: ifp.file_name,
      filters: [{ name: "GTA Animation Archive", extensions: ["ifp"] }],
    });
    if (!dest) return;
    try {
      const next = await ifpApi.saveAs(dest);
      onIfpChange(next);
      notify("ok", `IFP salvo em ${next.file_name}`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleMergeIfp = async (replaceExisting: boolean) => {
    if (!ifp) return;
    const picked = await open({
      title: replaceExisting
        ? "Mesclar IFP (Modo Replace — substitui nomes iguais + adiciona novos)"
        : "Mesclar IFP (Modo Append — adiciona apenas animações novas)",
      filters: [{ name: "GTA Animation Archive", extensions: ["ifp"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const res = await ifpApi.mergeFile(picked, replaceExisting);
      onIfpChange(res.state);
      notify(
        "ok",
        `Merge concluído: +${res.added} adicionada(s), ${res.replaced} substituída(s)`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleArmWeaponDisk = async () => {
    const picked = await open({
      title: "Equipar Arma (.dff) na mão direita do pedestre",
      filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const w = await ifpApi.loadWeaponFile(picked);
      setWeapon(w);
      notify("ok", `Arma equipada na mão direita: ${w.name}`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const filteredAnims = useMemo(() => {
    if (!ifp) return [];
    const q = query.trim().toLowerCase();
    return ifp.animations.filter(
      (a) => !q || a.name.toLowerCase().includes(q),
    );
  }, [ifp, query]);

  const gamePeds = useMemo(() => {
    if (!catalog) return [] as CatalogModel[];
    const q = pedQuery.trim().toLowerCase();
    return catalog.models
      .filter((m) => m.category === "Ped")
      .filter(
        (m) =>
          !q ||
          String(m.id).includes(q) ||
          m.model_name.toLowerCase().includes(q) ||
          (m.anim_group?.toLowerCase().includes(q) ?? false) ||
          (m.ped_type?.toLowerCase().includes(q) ?? false),
      );
  }, [catalog, pedQuery]);

  const gameWeapons = useMemo(() => {
    if (!catalog) return [] as CatalogModel[];
    const q = weaponQuery.trim().toLowerCase();
    return catalog.models
      .filter((m) => m.category === "Weapon")
      .filter(
        (m) =>
          !q ||
          String(m.id).includes(q) ||
          m.model_name.toLowerCase().includes(q) ||
          m.txd_name.toLowerCase().includes(q),
      );
  }, [catalog, weaponQuery]);

  const gameIfps = useMemo(() => {
    const list = catalog?.ifp_entries ?? [];
    const q = ifpFileQuery.trim().toLowerCase();
    return list.filter(
      (f) =>
        !q ||
        f.name.toLowerCase().includes(q) ||
        f.source_label.toLowerCase().includes(q),
    );
  }, [catalog?.ifp_entries, ifpFileQuery]);

  const handleSelectGamePed = async (ped: CatalogModel) => {
    setLoadingPed(true);
    try {
      const next = await regionApi.openModelInViewport(ped.model_name, ped.txd_name);
      onSceneChange(next);
      notify(
        "ok",
        `Pedestre #${ped.id} (${ped.model_name}.dff) carregado (${next.clump?.bone_hierarchy.length ?? 0} ossos)`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingPed(false);
    }
  };

  const handleOpenGameIfp = async (entry: GameIfpEntry) => {
    try {
      const next = entry.file_path
        ? await ifpApi.openFile(entry.file_path)
        : entry.img_path && entry.entry_name
          ? await ifpApi.openFromImgPath(entry.img_path, entry.entry_name)
          : null;
      if (!next) return;
      onIfpChange(next);
      setSidebarTab("anims");
      notify(
        "ok",
        `IFP aberto: ${next.file_name} (${next.animations.length} animações)`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const imgDffEntries = useMemo(() => {
    if (!img) return [];
    const q = weaponQuery.trim().toLowerCase();
    return img.entries
      .filter((e) => e.ext === "dff")
      .filter((e) => !q || e.name.toLowerCase().includes(q))
      .slice(0, 120);
  }, [img, weaponQuery]);

  const seekTo = (t: number) => {
    const clamped = Math.max(0, Math.min(durationRef.current, t));
    timeRef.current = clamped;
    setCurrentTime(clamped);
    if (rigRef.current && animRef.current) {
      applyIfpPose(rigRef.current, animRef.current, clamped, rootLockRef.current);
    }
  };

  const boneCount = scene?.clump?.bone_hierarchy.length ?? 0;
  const hasSkin = scene?.clump?.geometries.some((g) => g.skin !== null) ?? false;

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950">
      {/* Top IFP Studio Ribbon */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/60 px-3 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            onClick={handleOpenIfp}
            className="flex items-center gap-1.5 rounded-md bg-amber-500 px-2.5 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
          >
            <FolderOpen className="h-3.5 w-3.5" />
            Abrir IFP
          </button>
          <button
            onClick={handleOpenPedDff}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-zinc-200 hover:border-sky-500/60 hover:text-sky-300"
          >
            <PersonStanding className="h-3.5 w-3.5 text-sky-400" />
            Abrir Pedestre (.dff)
          </button>

          {ifp && (
            <>
              <div className="mx-0.5 h-4 w-px bg-zinc-800" />
              <button
                onClick={async () => { if (!ifp.img_origin || (await confirmGameWrite(`${ifp.img_origin.img_name} → ${ifp.img_origin.entry_name}`))) void handleSaveIfp(); }}
                className="flex items-center gap-1 rounded-md border border-amber-500/40 bg-amber-500/15 px-2.5 py-1.5 font-semibold text-amber-300 hover:bg-amber-500/25"
              >
                <Save className="h-3.5 w-3.5" />
                {ifp.img_origin ? "Salvar no IMG" : "Salvar IFP"}
                {ifp.dirty ? "*" : ""}
              </button>
              <button
                onClick={handleSaveIfpAs}
                className="rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-300 hover:bg-zinc-800"
              >
                Salvar Como...
              </button>
              <button
                onClick={() => {
                  modloaderApi
                    .saveIfp()
                    .then((res) => {
                      ifpApi.getState().then((s) => s && onIfpChange(s)).catch(() => {});
                      onModLoaderSaved(res);
                    })
                    .catch((e) => notify("err", String(e)));
                }}
                title="Salvar este arquivo .ifp em modloader/gta-studio/ sem alterar os arquivos originais do jogo"
                className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1.5 font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
              >
                <Package className="h-3.5 w-3.5" />
                Salvar no ModLoader
              </button>
              <button
                onClick={() => handleMergeIfp(false)}
                title="Adicionar animações novas de outro arquivo .ifp"
                className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-300 hover:bg-zinc-800"
              >
                <GitMerge className="h-3.5 w-3.5 text-emerald-400" />
                Append IFP
              </button>
              <button
                onClick={() => handleMergeIfp(true)}
                title="Substituir animações de mesmo nome e adicionar novas de outro .ifp"
                className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-300 hover:bg-zinc-800"
              >
                <GitMerge className="h-3.5 w-3.5 text-amber-400" />
                Replace IFP
              </button>
              <select
                value={ifp.version}
                onChange={(e) => {
                  const target = e.target.value as IfpVersion;
                  ifpApi
                    .convertVersion(target)
                    .then((s) => {
                      onIfpChange(s);
                      notify("ok", `Versão IFP alterada para ${s.version_label}`);
                    })
                    .catch((err) => notify("err", String(err)));
                }}
                title="Converter formato de salvamento ANP3 (SA) ↔ ANPK (III/VC)"
                className="rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-[11px] text-amber-300 outline-none focus:border-amber-500"
              >
                <option value="Anp3">ANP3 (GTA SA)</option>
                <option value="Anpk">ANPK (GTA III/VC)</option>
              </select>

              <button
                disabled={selectedAnimIdx === null}
                onClick={async () => {
                  if (selectedAnimIdx === null) return;
                  const animName = ifp.animations[selectedAnimIdx]?.name ?? "anim";
                  const dest = await save({
                    title: `Exportar '${animName}' para BVH (Blender/Mixamo) ou JSON`,
                    defaultPath: `${animName}.bvh`,
                    filters: [
                      { name: "BVH Motion Capture (Blender / Mixamo)", extensions: ["bvh"] },
                      { name: "GTA Studio Anim JSON (Lossless)", extensions: ["json"] },
                    ],
                  });
                  if (!dest) return;
                  const fmt = dest.toLowerCase().endsWith(".json") ? "json" : "bvh";
                  try {
                    const msg = await ifpApi.exportAnim(selectedAnimIdx, fmt, dest, 30);
                    notify("ok", msg);
                  } catch (err) {
                    notify("err", String(err));
                  }
                }}
                title="Converter e exportar a animação selecionada do .ifp para .bvh (Blender/Mixamo) ou .json"
                className="flex items-center gap-1 rounded-md border border-sky-500/40 bg-sky-500/15 px-2 py-1.5 text-sky-200 hover:bg-sky-500 hover:text-zinc-950 disabled:opacity-35"
              >
                <Download className="h-3.5 w-3.5" />
                IFP → BVH/JSON
              </button>
            </>
          )}

          <button
            onClick={async () => {
              const picked = await open({
                title: "Importar Animação (.bvh / .json) e Converter para IFP",
                multiple: false,
                filters: [
                  { name: "Animações (BVH / JSON)", extensions: ["bvh", "json"] },
                ],
              });
              if (!picked || typeof picked !== "string") return;
              try {
                const nextState = await ifpApi.importAnim(picked, null, false);
                onIfpChange(nextState);
                if (nextState.animations.length > 0) {
                  setSelectedAnimIdx(nextState.animations.length - 1);
                }
                notify(
                  "ok",
                  `Animação convertida e importada para IFP (${nextState.animations.length} animações no pacote)!`
                );
              } catch (err) {
                notify("err", String(err));
              }
            }}
            title="Converter arquivo .bvh (Blender/Mixamo) ou .json diretamente para .ifp (adiciona ao IFP aberto ou cria um novo ANP3)"
            className="flex items-center gap-1 rounded-md border border-purple-500/40 bg-purple-500/15 px-2.5 py-1.5 font-semibold text-purple-200 hover:bg-purple-500 hover:text-white"
          >
            <Upload className="h-3.5 w-3.5" />
            BVH/JSON → IFP
          </button>
        </div>

        {/* Arm Weapon & Rig Display Controls */}
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            onClick={handleArmWeaponDisk}
            className="flex items-center gap-1 rounded-md border border-rose-500/40 bg-rose-500/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 hover:bg-rose-500/20"
          >
            <Crosshair className="h-3.5 w-3.5" />
            Equipar Arma (Disco)
          </button>
          {(img || (catalog && catalog.img_paths.length > 0)) && (
            <button
              onClick={() => setShowImgWeaponPicker(true)}
              className="flex items-center gap-1 rounded-md border border-rose-500/30 bg-zinc-900 px-2 py-1 text-[11px] text-rose-200 hover:bg-zinc-800"
            >
              <Archive className="h-3 w-3 text-rose-400" />
              Armas do Jogo
            </button>
          )}
          {weapon && (
            <button
              onClick={() => {
                ifpApi.clearWeapon().catch(() => {});
                setWeapon(null);
              }}
              title={`Desequipar ${weapon.name}`}
              className="flex items-center gap-1 rounded-md bg-zinc-800 px-2 py-1 font-mono text-[11px] text-rose-300 hover:bg-zinc-700"
            >
              {weapon.name}
              <X className="h-3 w-3" />
            </button>
          )}

          <div className="mx-0.5 h-4 w-px bg-zinc-800" />

          <button
            onClick={() => setShowBones((v) => !v)}
            className={`flex items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-medium ${
              showBones
                ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            <Bone className="h-3.5 w-3.5" />
            Ossos
          </button>
          <button
            onClick={() => setRootLock((v) => !v)}
            title="Mantém o pedestre no centro (bloqueia deslocamento horizontal X/Y da raiz)"
            className={`rounded-md border px-2 py-1 text-[11px] font-medium ${
              rootLock
                ? "border-emerald-500/50 bg-emerald-500/15 text-emerald-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            Root Lock
          </button>
          <button
            onClick={() => setShowPed((v) => !v)}
            className={`rounded-md border px-2 py-1 text-[11px] font-medium ${
              showPed
                ? "border-zinc-700 bg-zinc-800 text-zinc-200"
                : "border-zinc-800 bg-zinc-900 text-zinc-500"
            }`}
          >
            Malha
          </button>
          <button
            onClick={() => setWireframe((v) => !v)}
            className={`rounded-md border px-2 py-1 text-[11px] font-medium ${
              wireframe
                ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            Wire
          </button>
          <button
            onClick={() => setShowGrid((v) => !v)}
            className={`rounded-md border p-1.5 ${
              showGrid
                ? "border-zinc-700 bg-zinc-800 text-zinc-200"
                : "border-zinc-800 bg-zinc-900 text-zinc-500"
            }`}
          >
            <Grid3x3 className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Main Split: Animation List (Left) + 3D Skinned Viewport + Timeline (Right) */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left: 3-Tab Browser (Animations / Game IFP Files / Game Pedestrians) */}
        <aside className="flex w-80 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/70">
          <div className="grid grid-cols-3 border-b border-zinc-800 text-[11px] font-semibold">
            <button
              onClick={() => setSidebarTab("anims")}
              className={`border-b-2 py-2 transition ${
                sidebarTab === "anims"
                  ? "border-amber-500 text-amber-400"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Anims ({ifp?.animations.length ?? 0})
            </button>
            <button
              onClick={() => setSidebarTab("ifps")}
              className={`border-b-2 py-2 transition ${
                sidebarTab === "ifps"
                  ? "border-purple-400 text-purple-300"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              IFPs ({catalog?.ifp_entries.length ?? 0})
            </button>
            <button
              onClick={() => setSidebarTab("peds")}
              className={`border-b-2 py-2 transition ${
                sidebarTab === "peds"
                  ? "border-sky-400 text-sky-300"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Peds ({gamePeds.length})
            </button>
          </div>

          {sidebarTab === "peds" ? (
            <>
              <div className="border-b border-zinc-800 p-2.5">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                  <input
                    value={pedQuery}
                    onChange={(e) => setPedQuery(e.target.value)}
                    placeholder="Buscar pedestre (ex.: fam1, cj, army, 280)..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-sky-500/70"
                  />
                </div>
              </div>
              <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
                {gamePeds.length === 0 ? (
                  <div className="p-4 text-center text-xs text-zinc-500">
                    Nenhum pedestre encontrado.
                  </div>
                ) : (
                  gamePeds.map((ped) => {
                    const isCurrent =
                      scene?.dff_name?.toLowerCase() ===
                      `${ped.model_name.toLowerCase()}.dff`;
                    return (
                      <button
                        key={`${ped.id}-${ped.model_name}`}
                        disabled={loadingPed}
                        onClick={() => handleSelectGamePed(ped)}
                        className={`flex w-full items-center justify-between rounded-md border px-2.5 py-1.5 text-left text-xs transition ${
                          isCurrent
                            ? "border-sky-500/70 bg-sky-500/15 text-sky-200"
                            : "border-transparent bg-zinc-950/60 text-zinc-200 hover:border-zinc-700 hover:bg-zinc-900"
                        }`}
                      >
                        <div className="min-w-0">
                          <div className="truncate font-mono font-medium">
                            <span className="text-amber-400">#{ped.id}</span>{" "}
                            {ped.model_name}
                          </div>
                          <div className="truncate text-[10px] text-zinc-400">
                            {ped.ped_type ?? "PED"}
                            {ped.anim_group ? ` · ${ped.anim_group}` : ""}
                          </div>
                        </div>
                        <span className="ml-2 shrink-0 text-[10px] text-sky-400">
                          Carregar →
                        </span>
                      </button>
                    );
                  })
                )}
              </div>
            </>
          ) : sidebarTab === "ifps" ? (
            <>
              <div className="border-b border-zinc-800 p-2.5">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                  <input
                    value={ifpFileQuery}
                    onChange={(e) => setIfpFileQuery(e.target.value)}
                    placeholder="Buscar IFP (ex.: ped, dance, gangs, colt45)..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-purple-500/70"
                  />
                </div>
              </div>
              <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
                {gameIfps.length === 0 ? (
                  <div className="p-4 text-center text-xs text-zinc-500 space-y-2">
                    <p>
                      Selecione a <strong>Pasta do GTA</strong> no topo para listar
                      automaticamente <code>anim/ped.ifp</code> e todos os <code>.ifp</code>{" "}
                      dentro de <code>anim/anim.img</code> e <code>gta3.img</code>.
                    </p>
                    <button
                      onClick={handleOpenIfp}
                      className="rounded-md bg-amber-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
                    >
                      Abrir .ifp do disco
                    </button>
                  </div>
                ) : (
                  gameIfps.map((entry) => {
                    const isCurrent =
                      ifp?.file_name.toLowerCase() === entry.name.toLowerCase();
                    return (
                      <button
                        key={`${entry.source_label}-${entry.name}`}
                        onClick={() => handleOpenGameIfp(entry)}
                        className={`flex w-full flex-col rounded-md border px-2.5 py-1.5 text-left text-xs transition ${
                          isCurrent
                            ? "border-purple-500/70 bg-purple-500/15 text-purple-200"
                            : "border-transparent bg-zinc-950/60 text-zinc-200 hover:border-zinc-700 hover:bg-zinc-900"
                        }`}
                      >
                        <div className="flex w-full items-center justify-between">
                          <span className="truncate font-mono font-semibold">
                            {entry.name}
                          </span>
                          <span className="ml-1 shrink-0 text-[10px] text-zinc-500">
                            {(entry.size_bytes / 1024).toFixed(0)} KB
                          </span>
                        </div>
                        <span className="truncate font-mono text-[10px] text-zinc-500">
                          {entry.source_label}
                        </span>
                      </button>
                    );
                  })
                )}
              </div>
            </>
          ) : (
            <>
              <div className="border-b border-zinc-800 p-2.5 space-y-2">
                <div className="flex items-center justify-between text-xs">
                  <span className="truncate font-mono font-semibold text-zinc-100">
                    {ifp ? ifp.file_name : "Nenhum IFP aberto"}
                  </span>
                  {ifp && (
                    <span className="rounded bg-purple-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-purple-300">
                      {ifp.animations.length} anims
                    </span>
                  )}
                </div>
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                  <input
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    placeholder="Filtrar animação (ex.: WALK, IDLE, GUN)..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
                  />
                </div>
              </div>

              <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
                {!ifp ? (
                  <div className="p-4 text-center text-xs text-zinc-500 space-y-2">
                    <p>
                      Escolha um <code>.ifp</code> na aba <strong>IFPs</strong> acima (ex.:{" "}
                      <code>ped.ifp</code>, <code>dance.ifp</code>) ou abra um arquivo do disco.
                    </p>
                    <div className="flex justify-center gap-1.5">
                      {(catalog?.ifp_entries.length ?? 0) > 0 && (
                        <button
                          onClick={() => setSidebarTab("ifps")}
                          className="rounded-md bg-purple-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-purple-400"
                        >
                          Ver IFPs do Jogo ({catalog?.ifp_entries.length})
                        </button>
                      )}
                      <button
                        onClick={handleOpenIfp}
                        className="rounded-md bg-amber-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
                      >
                        Abrir .ifp
                      </button>
                    </div>
                  </div>
                ) : filteredAnims.length === 0 ? (
                  <div className="p-4 text-center text-xs text-zinc-500">
                    Nenhuma animação encontrada para &ldquo;{query}&rdquo;.
                  </div>
                ) : (
                  filteredAnims.map((anim) => {
                    const isSel = selectedAnimIdx === anim.index;
                    return (
                      <div
                        key={`${anim.index}-${anim.name}`}
                        onClick={() => setSelectedAnimIdx(anim.index)}
                        className={`group flex cursor-pointer items-center justify-between rounded-md border px-2.5 py-1.5 text-xs transition ${
                          isSel
                            ? "border-amber-500/60 bg-amber-500/15 text-amber-200"
                            : "border-transparent bg-zinc-950/60 text-zinc-200 hover:border-zinc-800 hover:bg-zinc-900"
                        }`}
                      >
                        <div className="min-w-0">
                          <div className="truncate font-mono font-medium">{anim.name}</div>
                          <div className="flex items-center gap-1.5 text-[10px] text-zinc-400">
                            <span>{anim.duration.toFixed(2)}s</span>
                            <span>· {anim.track_count} ossos</span>
                            {anim.has_translation && (
                              <span className="rounded bg-emerald-500/15 px-1 text-[9px] text-emerald-300">
                                KRT0
                              </span>
                            )}
                          </div>
                        </div>

                        <div
                          className="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100"
                          onClick={(e) => e.stopPropagation()}
                        >
                          {anim.has_translation && (
                            <button
                              onClick={() =>
                                ifpApi
                                  .removeTransKeys(anim.index)
                                  .then(([next, stripped]) => {
                                    onIfpChange(next);
                                    notify(
                                      "ok",
                                      `Remove Trans Key: ${stripped} faixa(s) convertida(s) para KR00`,
                                    );
                                  })
                                  .catch((err) => notify("err", String(err)))
                              }
                              title="Remove Trans Key (converte KRT0 → KR00)"
                              className="rounded p-1 text-emerald-400 hover:bg-emerald-500/20"
                            >
                              <Scissors className="h-3 w-3" />
                            </button>
                          )}
                          <button
                            onClick={() =>
                              setNameModal({
                                mode: "rename",
                                index: anim.index,
                                value: anim.name,
                              })
                            }
                            title="Renomear animação"
                            className="rounded p-1 text-zinc-300 hover:bg-zinc-800"
                          >
                            <Pencil className="h-3 w-3" />
                          </button>
                          <button
                            onClick={() =>
                              setNameModal({
                                mode: "duplicate",
                                index: anim.index,
                                value: `${anim.name.slice(0, 18)}_copy`,
                              })
                            }
                            title="Duplicar animação"
                            className="rounded p-1 text-zinc-300 hover:bg-zinc-800"
                          >
                            <Copy className="h-3 w-3" />
                          </button>
                          <button
                            onClick={() =>
                              ifpApi
                                .deleteAnimation(anim.index)
                                .then((next) => {
                                  onIfpChange(next);
                                  notify("ok", `Animação "${anim.name}" removida`);
                                })
                                .catch((err) => notify("err", String(err)))
                            }
                            title="Excluir animação"
                            className="rounded p-1 text-rose-400 hover:bg-rose-500/20"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </>
          )}
        </aside>

        {/* Right: 3D Skinned Viewport + Playback Timeline */}
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="relative flex-1 overflow-hidden bg-zinc-950">
            <div ref={containerRef} className="h-full w-full" />

            {/* HUD info */}
            <div className="pointer-events-none absolute left-3 top-3 flex flex-col gap-1 rounded-lg border border-zinc-800/80 bg-zinc-950/80 px-3 py-2 text-[11px] backdrop-blur">
              <div className="flex items-center gap-2">
                <span className="font-mono font-semibold text-sky-300">
                  {scene?.dff_name ?? "Nenhum pedestre (.dff) carregado"}
                </span>
                {scene?.clump && (
                  <span
                    className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                      hasSkin
                        ? "bg-emerald-500/15 text-emerald-300"
                        : "bg-amber-500/15 text-amber-300"
                    }`}
                  >
                    {hasSkin ? `SkinPLG · ${boneCount} ossos` : "Sem SkinPLG (Rígido)"}
                  </span>
                )}
              </div>
              {activeAnim && (
                <div className="text-zinc-300">
                  Animação: <span className="font-mono text-amber-400">{activeAnim.name}</span> ·{" "}
                  {activeAnim.tracks.length} faixas · {duration.toFixed(2)}s
                </div>
              )}
              {weapon && (
                <div className="text-rose-300">
                  Arma (Mão Direita): <span className="font-mono">{weapon.name}</span>
                </div>
              )}
            </div>

            {/* Empty ped overlay */}
            {!scene?.clump && (
              <div className="pointer-events-none absolute inset-0 flex items-center justify-center p-6">
                <div className="pointer-events-auto max-w-md rounded-2xl border border-dashed border-zinc-700 bg-zinc-900/90 p-6 text-center shadow-2xl backdrop-blur">
                  <PersonStanding className="mx-auto mb-2.5 h-10 w-10 text-sky-400" />
                  <h3 className="text-sm font-semibold text-zinc-100">
                    Carregue um Pedestre (.dff) para animar
                  </h3>
                  <p className="mt-1.5 text-xs text-zinc-400">
                    Abra um modelo de pedestre (ex.: <code>fam1.dff</code>, <code>ballas1.dff</code>,{" "}
                    <code>army.dff</code>) do disco, do <strong>IMG Explorer</strong> ou do{" "}
                    <strong>Catálogo de IDs</strong>, e selecione uma animação no arquivo{" "}
                    <code>.ifp</code> ao lado.
                  </p>
                  <button
                    onClick={handleOpenPedDff}
                    className="mt-4 rounded-lg bg-sky-500 px-4 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-sky-400"
                  >
                    Abrir Pedestre (.dff)
                  </button>
                </div>
              </div>
            )}
          </div>

          {/* Bottom Animation Playback Timeline */}
          <div className="flex flex-wrap items-center gap-3 border-t border-zinc-800 bg-zinc-900/80 px-4 py-2.5 text-xs">
            <div className="flex items-center gap-1">
              <button
                onClick={() => {
                  setPlaying(false);
                  seekTo(currentTime - 1 / 30);
                }}
                disabled={!activeAnim}
                title="Voltar 1 frame (1/30s)"
                className="rounded p-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
              >
                <SkipBack className="h-3.5 w-3.5" />
              </button>
              <button
                onClick={() => setPlaying((p) => !p)}
                disabled={!activeAnim}
                className="flex h-8 w-8 items-center justify-center rounded-full bg-amber-500 text-zinc-950 hover:bg-amber-400 disabled:opacity-35"
              >
                {playing ? (
                  <Pause className="h-4 w-4" />
                ) : (
                  <Play className="h-4 w-4 translate-x-0.5" />
                )}
              </button>
              <button
                onClick={() => {
                  setPlaying(false);
                  seekTo(currentTime + 1 / 30);
                }}
                disabled={!activeAnim}
                title="Avançar 1 frame (1/30s)"
                className="rounded p-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
              >
                <SkipForward className="h-3.5 w-3.5" />
              </button>
              <button
                onClick={() => {
                  setPlaying(false);
                  timeRef.current = 0;
                  setCurrentTime(0);
                  if (rigRef.current) resetRigPose(rigRef.current);
                }}
                title="Resetar para Pose Neutra (T-Pose / Bind Pose)"
                className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
              >
                <RotateCcw className="h-3.5 w-3.5" />
              </button>
            </div>

            <div className="flex min-w-0 flex-1 items-center gap-3">
              <span className="w-12 text-right font-mono text-[11px] tabular-nums text-amber-400">
                {currentTime.toFixed(2)}s
              </span>
              <input
                type="range"
                min={0}
                max={Math.max(0.01, duration)}
                step={0.01}
                value={Math.min(currentTime, duration)}
                disabled={!activeAnim || duration <= 0}
                onChange={(e) => {
                  setPlaying(false);
                  seekTo(Number(e.target.value));
                }}
                className="flex-1 accent-amber-500"
              />
              <span className="w-12 font-mono text-[11px] tabular-nums text-zinc-400">
                {duration.toFixed(2)}s
              </span>
            </div>

            <div className="flex items-center gap-1.5">
              <button
                onClick={() => setLoop((v) => !v)}
                title="Repetir animação (Loop)"
                className={`flex items-center gap-1 rounded border px-2 py-1 text-[11px] ${
                  loop
                    ? "border-amber-500/50 bg-amber-500/15 text-amber-300"
                    : "border-zinc-800 bg-zinc-950 text-zinc-500"
                }`}
              >
                <Repeat className="h-3 w-3" />
                Loop
              </button>
              <select
                value={speed}
                onChange={(e) => setSpeed(Number(e.target.value))}
                className="rounded border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-200 outline-none focus:border-amber-500"
              >
                <option value={0.25}>0.25x</option>
                <option value={0.5}>0.5x</option>
                <option value={1}>1.0x</option>
                <option value={1.5}>1.5x</option>
                <option value={2}>2.0x</option>
              </select>
            </div>
          </div>
        </div>
      </div>

      {/* Rename / Duplicate Animation Modal */}
      {nameModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
          <div className="w-full max-w-sm rounded-xl border border-zinc-800 bg-zinc-900 p-4 text-xs shadow-2xl">
            <h3 className="mb-2 text-sm font-semibold text-zinc-100">
              {nameModal.mode === "rename"
                ? "Renomear Animação (máx. 23 chars)"
                : "Duplicar Animação como..."}
            </h3>
            <input
              autoFocus
              maxLength={23}
              value={nameModal.value}
              onChange={(e) =>
                setNameModal({ ...nameModal, value: e.target.value })
              }
              className="w-full rounded-md border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-100 outline-none focus:border-amber-500"
            />
            <div className="mt-3 flex justify-end gap-2">
              <button
                onClick={() => setNameModal(null)}
                className="rounded-lg border border-zinc-700 px-3 py-1.5 text-zinc-300 hover:bg-zinc-800"
              >
                Cancelar
              </button>
              <button
                onClick={async () => {
                  try {
                    const next =
                      nameModal.mode === "rename"
                        ? await ifpApi.renameAnimation(
                            nameModal.index,
                            nameModal.value,
                          )
                        : await ifpApi.duplicateAnimation(
                            nameModal.index,
                            nameModal.value,
                          );
                    onIfpChange(next);
                    setNameModal(null);
                    notify(
                      "ok",
                      nameModal.mode === "rename"
                        ? "Animação renomeada"
                        : "Animação duplicada",
                    );
                  } catch (e) {
                    notify("err", String(e));
                  }
                }}
                className="rounded-lg bg-amber-500 px-4 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
              >
                Confirmar
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Pick Weapon DFF from Game Catalog or Open IMG Modal */}
      {showImgWeaponPicker && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4">
          <div className="flex max-h-[75vh] w-full max-w-md flex-col rounded-xl border border-zinc-800 bg-zinc-900 p-4 text-xs shadow-2xl">
            <div className="mb-2 flex items-center justify-between">
              <h3 className="text-sm font-semibold text-zinc-100">
                Equipar Arma (.dff) na Mão Direita
              </h3>
              <button
                onClick={() => setShowImgWeaponPicker(false)}
                className="rounded p-1 text-zinc-400 hover:bg-zinc-800"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <input
              autoFocus
              value={weaponQuery}
              onChange={(e) => setWeaponQuery(e.target.value)}
              placeholder="Buscar arma (ex.: ak47, m4, colt45, katana, chromegun)..."
              className="mb-2 w-full rounded-md border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 outline-none focus:border-rose-500"
            />
            <div className="flex-1 overflow-y-auto space-y-1">
              {gameWeapons.length > 0 ? (
                gameWeapons.map((wModel) => (
                  <button
                    key={`${wModel.id}-${wModel.model_name}`}
                    onClick={() => {
                      ifpApi
                        .loadWeaponByModel(wModel.model_name, wModel.txd_name)
                        .then((w) => {
                          setWeapon(w);
                          setShowImgWeaponPicker(false);
                          notify("ok", `Arma equipada na mão direita: ${w.name}`);
                        })
                        .catch((err) => notify("err", String(err)));
                    }}
                    className="flex w-full items-center justify-between rounded border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-left font-mono text-zinc-200 hover:border-rose-500/60 hover:text-rose-200"
                  >
                    <span>
                      <span className="text-amber-400">#{wModel.id}</span>{" "}
                      {wModel.model_name}.dff
                    </span>
                    <span className="text-[10px] text-rose-400">Equipar →</span>
                  </button>
                ))
              ) : (
                imgDffEntries.map((e) => (
                  <button
                    key={e.index}
                    onClick={() => {
                      ifpApi
                        .loadWeaponFromImg(e.index)
                        .then((w) => {
                          setWeapon(w);
                          setShowImgWeaponPicker(false);
                          notify("ok", `Arma equipada na mão direita: ${w.name}`);
                        })
                        .catch((err) => notify("err", String(err)));
                    }}
                    className="flex w-full items-center justify-between rounded border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-left font-mono text-zinc-200 hover:border-rose-500/60 hover:text-rose-200"
                  >
                    <span>{e.name}</span>
                    <span className="text-[10px] text-rose-400">Equipar →</span>
                  </button>
                ))
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
