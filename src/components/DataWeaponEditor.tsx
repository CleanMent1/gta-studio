import { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import * as THREE from "three";
import {
  Crosshair,
  Search,
  Save,
  RefreshCw,
  Check,
  Zap,
  Target,
  Swords,
  Flame,
  Award,
} from "lucide-react";
import {
  dataApi,
  WeaponDatFile,
  MeleeDatFile,
  GunWeaponEntry,
  MeleeAttackMove,
} from "../api/dataApi";
import { regionApi } from "../api/regionApi";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import type { GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import {
  isometricThumbRenderer,
  adaptiveThumbBgClass,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";
import {
  getWeaponMeta,
  WEAPON_FLAGS,
} from "../utils/weaponModelMap";
import { hideWeaponMuzzleFlash } from "../utils/weaponMuzzle";

interface DataWeaponEditorProps {
  initialFile?: "weapon_dat" | "melee_dat";
  catalog: GameCatalog | null;
  img?: ImgState | null;
  onNotify?: (message: string, type: "success" | "error" | "info") => void;
}

interface WeaponMiniThumbProps {
  dffName: string;
  txdName: string;
  canRender3D: boolean;
}

const WEAPON_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

function WeaponMiniThumb({ dffName, txdName, canRender3D }: WeaponMiniThumbProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);

  const key = dffName
    ? isometricThumbRenderer.makeKey(dffName, txdName || dffName, WEAPON_THUMB_OPTS, 0)
    : "";
  const cachedInit = canRender3D && key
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
    if (!canRender3D || !dffName || !key) {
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
      .requestThumbnailWithContrast(dffName, txdName || dffName, WEAPON_THUMB_OPTS, 0)
      .then((res: ThumbResult | null) => {
        if (cancelled) return;
        if (res) {
          setThumb(res);
          setStatus("ready");
        } else {
          setThumb(null);
          setStatus("missing");
        }
      })
      .catch(() => {
        if (cancelled) return;
        setThumb(null);
        setStatus("missing");
      });

    return () => {
      cancelled = true;
      isometricThumbRenderer.cancelQueued(key);
    };
  }, [canRender3D, dffName, txdName, inView, key]);

  if (!dffName) {
    return (
      <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border border-zinc-800 bg-zinc-950 text-zinc-600">
        <Crosshair className="h-4 w-4" />
      </div>
    );
  }

  return (
    <div
      ref={wrapRef}
      className={`relative flex h-11 w-11 shrink-0 items-center justify-center overflow-hidden rounded-lg border transition ${
        thumb ? adaptiveThumbBgClass(thumb.bgTone) : "border-zinc-800 bg-zinc-950"
      }`}
    >
      {status === "ready" && thumb ? (
        <img
          src={thumb.dataUrl}
          alt={dffName}
          className="h-full w-full object-contain pointer-events-none drop-shadow"
          loading="lazy"
        />
      ) : status === "loading" ? (
        <RefreshCw className="h-3.5 w-3.5 animate-spin text-zinc-500" />
      ) : (
        <Crosshair className="h-4 w-4 text-zinc-600" />
      )}
    </div>
  );
}

export function DataWeaponEditor({
  initialFile = "weapon_dat",
  catalog,
  onNotify,
}: DataWeaponEditorProps) {
  const [activeFile, setActiveFile] = useState<"weapon_dat" | "melee_dat">(initialFile);

  // weapon.dat state
  const [weaponFile, setWeaponFile] = useState<WeaponDatFile | null>(null);
  const [selectedWeaponType, setSelectedWeaponType] = useState<string>("PISTOL");
  const [selectedSkillLevel, setSelectedSkillLevel] = useState<number>(1);
  const [weaponSearch, setWeaponSearch] = useState("");
  const [slotFilter, setSlotFilter] = useState<number | "all">("all");

  // melee.dat state
  const [meleeFile, setMeleeFile] = useState<MeleeDatFile | null>(null);
  const [selectedComboName, setSelectedComboName] = useState<string>("UNARMED_1");
  const [meleeSearch, setMeleeSearch] = useState("");

  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [wireframe, setWireframe] = useState(false);

  // 3D Canvas
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const groupRef = useRef<THREE.Group | null>(null);
  const animFrameRef = useRef<number | null>(null);

  // O modelo vem do catálogo do jogo conectado (como no handling); não depende de um IMG aberto no IMG Explorer.
  const canRender3D = Boolean(catalog);

  // Load files
  const loadWeaponData = useCallback(async () => {
    setLoading(true);
    try {
      const data = await dataApi.loadWeaponDat(true);
      setWeaponFile(data);
    } catch (err) {
      onNotify?.(`Erro ao carregar weapon.dat: ${err}`, "error");
    } finally {
      setLoading(false);
    }
  }, [onNotify]);

  const loadMeleeData = useCallback(async () => {
    setLoading(true);
    try {
      const data = await dataApi.loadMeleeDat(true);
      setMeleeFile(data);
    } catch (err) {
      onNotify?.(`Erro ao carregar melee.dat: ${err}`, "error");
    } finally {
      setLoading(false);
    }
  }, [onNotify]);

  useEffect(() => {
    if (activeFile === "weapon_dat") {
      if (!weaponFile) loadWeaponData();
    } else {
      if (!meleeFile) loadMeleeData();
    }
  }, [activeFile, weaponFile, meleeFile, loadWeaponData, loadMeleeData]);

  // Distinct weapon types in weapon.dat
  const weaponGroups = useMemo(() => {
    if (!weaponFile) return [];
    const map = new Map<string, GunWeaponEntry[]>();
    for (const g of weaponFile.gun_weapons) {
      const arr = map.get(g.weapon_type) ?? [];
      arr.push(g);
      map.set(g.weapon_type, arr);
    }
    return Array.from(map.entries());
  }, [weaponFile]);

  // Filtered weapon types
  const filteredWeaponTypes = useMemo(() => {
    const q = weaponSearch.trim().toLowerCase();
    return weaponGroups.filter(([wtype, entries]) => {
      const meta = getWeaponMeta(wtype, entries[0]?.model_id1);
      if (slotFilter !== "all" && meta.slot !== slotFilter) {
        return false;
      }
      if (!q) return true;
      return (
        wtype.toLowerCase().includes(q) ||
        meta.displayName.toLowerCase().includes(q) ||
        meta.slotLabel.toLowerCase().includes(q) ||
        meta.dffName.toLowerCase().includes(q)
      );
    });
  }, [weaponGroups, weaponSearch, slotFilter]);

  // Current selected gun entries across skill levels
  const currentGunEntries = useMemo(() => {
    if (!weaponFile) return [];
    return weaponFile.gun_weapons.filter((g) => g.weapon_type === selectedWeaponType);
  }, [weaponFile, selectedWeaponType]);

  // Current entry for active skill level
  const activeGunEntry = useMemo(() => {
    if (currentGunEntries.length === 0) return null;
    const match = currentGunEntries.find((g) => g.skill_level === selectedSkillLevel);
    return match ?? currentGunEntries[0] ?? null;
  }, [currentGunEntries, selectedSkillLevel]);

  const activeWeaponMeta = useMemo(() => {
    if (!activeGunEntry) return null;
    return getWeaponMeta(activeGunEntry.weapon_type, activeGunEntry.model_id1);
  }, [activeGunEntry]);

  // Melee Combos filter
  const filteredCombos = useMemo(() => {
    if (!meleeFile) return [];
    const q = meleeSearch.trim().toLowerCase();
    return meleeFile.combos.filter((c) => {
      if (!q) return true;
      return (
        c.name.toLowerCase().includes(q) ||
        c.anim_group.toLowerCase().includes(q)
      );
    });
  }, [meleeFile, meleeSearch]);

  const activeCombo = useMemo(() => {
    if (!meleeFile) return null;
    return meleeFile.combos.find((c) => c.name === selectedComboName) ?? meleeFile.combos[0] ?? null;
  }, [meleeFile, selectedComboName]);

  // The viewport canvas only exists once a weapon entry is shown (after weapon.dat loads), so the scene is
  // (re)created when it appears; `viewportReady` lets the model effect run after the scene exists.
  const hasViewport = Boolean(activeGunEntry);
  const [viewportReady, setViewportReady] = useState(false);

  // 3D Scene Initialization
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const width = canvas.clientWidth || 300;
    const height = canvas.clientHeight || 200;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x0e0e11);
    sceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(40, width / height, 0.05, 100);
    camera.position.set(0.6, 0.4, 0.8);
    camera.lookAt(0, 0, 0);
    cameraRef.current = camera;

    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    renderer.setSize(width, height);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    rendererRef.current = renderer;

    const ambientLight = new THREE.AmbientLight(0xffffff, 0.9);
    scene.add(ambientLight);

    const dirLight1 = new THREE.DirectionalLight(0xfff5ea, 1.4);
    dirLight1.position.set(2, 4, 3);
    scene.add(dirLight1);

    const dirLight2 = new THREE.DirectionalLight(0xd4e4ff, 0.8);
    dirLight2.position.set(-2, -1, -2);
    scene.add(dirLight2);

    const group = new THREE.Group();
    scene.add(group);
    groupRef.current = group;

    // Interactive mouse drag to orbit
    let isDragging = false;
    let prevMouseX = 0;
    let prevMouseY = 0;

    const onMouseDown = (e: MouseEvent) => {
      isDragging = true;
      prevMouseX = e.clientX;
      prevMouseY = e.clientY;
    };

    const onMouseMove = (e: MouseEvent) => {
      if (!isDragging || !groupRef.current) return;
      const deltaX = e.clientX - prevMouseX;
      const deltaY = e.clientY - prevMouseY;
      prevMouseX = e.clientX;
      prevMouseY = e.clientY;

      groupRef.current.rotation.y += deltaX * 0.015;
      groupRef.current.rotation.x += deltaY * 0.015;
    };

    const onMouseUp = () => {
      isDragging = false;
    };

    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      if (!cameraRef.current) return;
      cameraRef.current.position.z = THREE.MathUtils.clamp(
        cameraRef.current.position.z + e.deltaY * 0.0015,
        0.2,
        3.0
      );
    };

    canvas.addEventListener("mousedown", onMouseDown);
    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
    canvas.addEventListener("wheel", onWheel, { passive: false });

    const animate = () => {
      animFrameRef.current = requestAnimationFrame(animate);
      if (groupRef.current && !isDragging) {
        groupRef.current.rotation.y += 0.006;
      }
      renderer.render(scene, camera);
    };
    animate();
    setViewportReady(true);

    return () => {
      setViewportReady(false);
      groupRef.current = null;
      if (animFrameRef.current) cancelAnimationFrame(animFrameRef.current);
      canvas.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
      canvas.removeEventListener("wheel", onWheel);
      renderer.dispose();
    };
  }, [hasViewport]);

  // Update 3D model when active weapon changes
  useEffect(() => {
    const group = groupRef.current;
    if (!group) return;

    while (group.children.length > 0) {
      const child = group.children[0];
      if (child) group.remove(child);
    }

    if (!canRender3D || !activeWeaponMeta?.dffName) return;

    let cancelled = false;
    const dffName = activeWeaponMeta.dffName;
    const txdName = activeWeaponMeta.txdName || dffName;

    regionApi
      .getModelPreview(dffName, txdName)
      .then((bundle) => {
        if (cancelled || !groupRef.current || !bundle?.clump) return;

        const built = buildDffSceneGraph(bundle.clump, bundle.textures ?? null, {
          lightingMode: "studio",
          nightBlend: 0.88,
          wireframe,
          backfaceCulling: false,
          show2dfx: false,
          hiddenAtomics: new Set<number>(),
        });

        if (built?.root) {
          hideWeaponMuzzleFlash(built.root);
          // GTA usa Z para cima; a cena do three.js usa Y. Sem isso a arma aparece deitada.
          const upright = new THREE.Group();
          upright.rotation.x = -Math.PI / 2;
          upright.add(built.root);
          upright.updateMatrixWorld(true);
          const bbox = new THREE.Box3().setFromObject(upright);
          const center = bbox.getCenter(new THREE.Vector3());
          const size = bbox.getSize(new THREE.Vector3());
          const maxDim = Math.max(size.x, size.y, size.z, 0.01);
          const scale = 0.55 / maxDim;

          upright.position.sub(center.multiplyScalar(scale));
          upright.scale.setScalar(scale);

          groupRef.current.add(upright);
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
    };
  }, [activeWeaponMeta, canRender3D, wireframe, viewportReady]);

  // Update gun field
  const updateGunField = <K extends keyof GunWeaponEntry>(
    field: K,
    val: GunWeaponEntry[K]
  ) => {
    if (!weaponFile || !activeGunEntry) return;
    setWeaponFile((prev) => {
      if (!prev) return prev;
      return {
        ...prev,
        gun_weapons: prev.gun_weapons.map((g) => {
          if (
            g.weapon_type === activeGunEntry.weapon_type &&
            g.skill_level === activeGunEntry.skill_level
          ) {
            return { ...g, [field]: val };
          }
          return g;
        }),
      };
    });
  };

  // Toggle weapon flag
  const toggleWeaponFlag = (bit: number) => {
    if (!activeGunEntry) return;
    const currentHex = parseInt(activeGunEntry.flags, 16) || 0;
    const newHex = currentHex ^ bit;
    updateGunField("flags", newHex.toString(16).toUpperCase());
  };

  // Update melee attack field
  const updateMeleeAttack = (
    index: number,
    field: keyof MeleeAttackMove,
    val: unknown
  ) => {
    if (!meleeFile || !activeCombo) return;
    setMeleeFile((prev) => {
      if (!prev) return prev;
      return {
        ...prev,
        combos: prev.combos.map((c) => {
          if (c.name === activeCombo.name) {
            const nextAttacks = [...c.attacks];
            const target = nextAttacks[index];
            if (target) {
              nextAttacks[index] = { ...target, [field]: val };
            }
            return { ...c, attacks: nextAttacks };
          }
          return c;
        }),
      };
    });
  };

  // Save Weapon Dat Direct
  const handleSaveWeaponDirect = async () => {
    if (!weaponFile) return;
    setSaving(true);
    try {
      const msg = await dataApi.saveWeaponDatDirect(weaponFile);
      onNotify?.(msg, "success");
    } catch (err) {
      onNotify?.(`Falha ao salvar weapon.dat: ${err}`, "error");
    } finally {
      setSaving(false);
    }
  };

  // Save Weapon Dat ModLoader
  const handleSaveWeaponModLoader = async () => {
    if (!weaponFile) return;
    setSaving(true);
    try {
      const res = await dataApi.saveWeaponDatModLoader(weaponFile);
      onNotify?.(res.summary, "success");
    } catch (err) {
      onNotify?.(`Falha ao salvar weapon.dat no ModLoader: ${err}`, "error");
    } finally {
      setSaving(false);
    }
  };

  // Save Melee Dat Direct
  const handleSaveMeleeDirect = async () => {
    if (!meleeFile) return;
    setSaving(true);
    try {
      const msg = await dataApi.saveMeleeDatDirect(meleeFile);
      onNotify?.(msg, "success");
    } catch (err) {
      onNotify?.(`Falha ao salvar melee.dat: ${err}`, "error");
    } finally {
      setSaving(false);
    }
  };

  // Save Melee Dat ModLoader
  const handleSaveMeleeModLoader = async () => {
    if (!meleeFile) return;
    setSaving(true);
    try {
      const res = await dataApi.saveMeleeDatModLoader(meleeFile);
      onNotify?.(res.summary, "success");
    } catch (err) {
      onNotify?.(`Falha ao salvar melee.dat no ModLoader: ${err}`, "error");
    } finally {
      setSaving(false);
    }
  };

  const currentFlagsNum = useMemo(() => {
    if (!activeGunEntry) return 0;
    return parseInt(activeGunEntry.flags, 16) || 0;
  }, [activeGunEntry]);

  const hasDualWield = (currentFlagsNum & 0x800) !== 0;

  return (
    <div className="flex h-full flex-1 flex-col overflow-hidden bg-zinc-950 text-zinc-100">
      {/* Top Header & Sub-Tabs */}
      <div className="flex shrink-0 items-center justify-between border-b border-zinc-800 bg-zinc-900/60 px-4 py-2.5">
        <div className="flex items-center gap-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-red-500/40 bg-red-500/15 text-red-400">
            {loading ? (
              <RefreshCw className="h-4 w-4 animate-spin text-red-400" />
            ) : (
              <Crosshair className="h-4 w-4" />
            )}
          </div>
          <div>
            <h1 className="text-sm font-bold text-zinc-100 flex items-center gap-2">
              Arsenal & Combate do GTA San Andreas
              <span className="rounded bg-red-500/20 px-1.5 py-0.5 text-[10px] font-bold text-red-300">
                Armas & Lutas
              </span>
            </h1>
            <p className="text-[11px] text-zinc-400">
              Gerencie danos, alcance, mira, empunhadura dupla (dual wield), animações e estilos de luta corpo a corpo das academias.
            </p>
          </div>
        </div>

        {/* Sub-Tab Switcher & Save Buttons */}
        <div className="flex items-center gap-2">
          <div className="flex rounded-lg border border-zinc-800 bg-zinc-950 p-0.5">
            <button
              onClick={() => setActiveFile("weapon_dat")}
              title="Configurações balísticas de armas de fogo, arremesso e artilharia pesada (dano, alcance, munição, precisão, flags de tiro e akimbo) em data/weapon.dat"
              className={`flex items-center gap-1.5 rounded-md px-3 py-1 text-xs font-semibold transition ${
                activeFile === "weapon_dat"
                  ? "bg-red-500/20 text-red-200 border border-red-500/40 shadow-sm"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Crosshair className="h-3.5 w-3.5 text-red-400" />
              weapon.dat
            </button>
            <button
              onClick={() => setActiveFile("melee_dat")}
              title="Estilos de artes marciais, socos, chutes e combos aprendidos nas academias e armas brancas (boxe, kung-fu, kickboxing, facas, tacos) em data/melee.dat"
              className={`flex items-center gap-1.5 rounded-md px-3 py-1 text-xs font-semibold transition ${
                activeFile === "melee_dat"
                  ? "bg-red-500/20 text-red-200 border border-red-500/40 shadow-sm"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Swords className="h-3.5 w-3.5 text-red-400" />
              melee.dat (Lutas)
            </button>
          </div>

          {activeFile === "weapon_dat" ? (
            <div className="flex items-center gap-1.5">
              <button
                disabled={saving || !weaponFile}
                onClick={handleSaveWeaponModLoader}
                title="Salva com segurança no ModLoader (modloader/gta-studio/data/weapon.dat)"
                className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-3 py-1 text-xs font-semibold text-emerald-300 hover:bg-emerald-500/25 disabled:opacity-40 transition"
              >
                <Save className="h-3.5 w-3.5" />
                Salvar no ModLoader
              </button>
              <button
                disabled={saving || !weaponFile}
                onClick={async () => { if (await confirmGameWrite("data/weapon.dat")) void handleSaveWeaponDirect(); }}
                title="Sobrescreve diretamente no jogo com backup .bak automático"
                className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1 text-xs font-semibold text-zinc-200 hover:bg-zinc-700 disabled:opacity-40 transition"
              >
                <Save className="h-3.5 w-3.5" />
                Salvar no jogo
              </button>
            </div>
          ) : (
            <div className="flex items-center gap-1.5">
              <button
                disabled={saving || !meleeFile}
                onClick={handleSaveMeleeModLoader}
                title="Salva no ModLoader (modloader/gta-studio/data/melee.dat)"
                className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-3 py-1 text-xs font-semibold text-emerald-300 hover:bg-emerald-500/25 disabled:opacity-40 transition"
              >
                <Save className="h-3.5 w-3.5" />
                Salvar no ModLoader
              </button>
              <button
                disabled={saving || !meleeFile}
                onClick={async () => { if (await confirmGameWrite("data/melee.dat")) void handleSaveMeleeDirect(); }}
                title="Sobrescreve melee.dat diretamente com backup .bak"
                className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1 text-xs font-semibold text-zinc-200 hover:bg-zinc-700 disabled:opacity-40 transition"
              >
                <Save className="h-3.5 w-3.5" />
                Salvar no jogo
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Main Content Area */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {activeFile === "weapon_dat" ? (
          /* ======================================================== */
          /* WEAPON.DAT VIEW                                          */
          /* ======================================================== */
          <div className="flex h-full flex-1 overflow-hidden">
            {/* Left Weapon List */}
            <div className="flex w-80 shrink-0 flex-col border-r border-zinc-800 bg-zinc-950/70">
              <div className="p-2.5 border-b border-zinc-800/80 space-y-2">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
                  <input
                    value={weaponSearch}
                    onChange={(e) => setWeaponSearch(e.target.value)}
                    placeholder="Buscar arma, slot, modelo..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-900 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-red-500"
                  />
                </div>

                {/* Slot Filter Pills */}
                <div className="flex flex-wrap gap-1">
                  {[
                    { id: "all", label: "Todas", hint: "Exibir todas as armas cadastradas em weapon.dat" },
                    { id: 2, label: "Pistolas", hint: "Slot 2: 9mm, Silenciada, Desert Eagle" },
                    { id: 3, label: "Shotguns", hint: "Slot 3: Escopeta comum (Shotgun), Sawed-Off (Cano serrado), Combat Shotgun (SPAS-12)" },
                    { id: 4, label: "SMGs", hint: "Slot 4: Tec-9, Micro-SMG (Uzi/Mac-10), MP5" },
                    { id: 5, label: "Fuzis", hint: "Slot 5: AK-47, M4" },
                    { id: 6, label: "Snipers", hint: "Slot 6: Rifle do interior (Country Rifle), Sniper Rifle" },
                    { id: 7, label: "Pesadas", hint: "Slot 7: Lança-chamas, Minigun giratória, RPG (Bazuca), Lança-mísseis guiado" },
                    { id: 8, label: "Arremesso", hint: "Slot 8: Granadas explosivas, Coquetel Molotov, Gás lacrimogêneo, C4 com detonador" },
                  ].map((btn) => (
                    <button
                      key={btn.id}
                      onClick={() => setSlotFilter(btn.id as number | "all")}
                      title={btn.hint}
                      className={`rounded px-1.5 py-0.5 text-[10px] font-semibold transition ${
                        slotFilter === btn.id
                          ? "bg-red-500/25 text-red-200 border border-red-500/40"
                          : "bg-zinc-900 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200 border border-zinc-800"
                      }`}
                    >
                      {btn.label}
                    </button>
                  ))}
                </div>
              </div>

              {/* Weapon Scrollable List */}
              <div className="min-h-0 flex-1 overflow-y-auto p-1.5 space-y-1">
                {filteredWeaponTypes.map(([wtype, entries]) => {
                  const meta = getWeaponMeta(wtype, entries[0]?.model_id1);
                  const isSelected = selectedWeaponType === wtype;
                  const baseDamage = entries[0]?.damage ?? 0;
                  const clip = entries[0]?.ammo_clip ?? 0;
                  const hasAkimbo = entries.some((e) => (parseInt(e.flags, 16) & 0x800) !== 0);

                  return (
                    <button
                      key={wtype}
                      onClick={() => {
                        setSelectedWeaponType(wtype);
                        setSelectedSkillLevel(entries[0]?.skill_level ?? 1);
                      }}
                      className={`flex w-full items-center gap-2.5 rounded-lg border p-2 text-left transition ${
                        isSelected
                          ? "border-red-500/50 bg-red-500/15 text-red-100"
                          : "border-zinc-800/80 bg-zinc-900/40 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                      }`}
                    >
                      <WeaponMiniThumb
                        dffName={meta.dffName}
                        txdName={meta.txdName}
                        canRender3D={canRender3D}
                      />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between">
                          <span className="truncate text-xs font-bold text-zinc-100">
                            {meta.displayName}
                          </span>
                          {hasAkimbo && (
                            <span
                              title="Suporta Empunhadura Dupla (Akimbo) no nível Hitman"
                              className="rounded bg-amber-500/20 px-1 text-[9px] font-bold text-amber-300"
                            >
                              2x Akimbo
                            </span>
                          )}
                        </div>
                        <div className="flex items-center gap-2 text-[10px] text-zinc-400 mt-0.5">
                          <span className="font-mono text-zinc-500">{wtype}</span>
                          <span>·</span>
                          <span className="text-zinc-400">Dano: {baseDamage}</span>
                          <span>·</span>
                          <span className="text-zinc-500">{clip > 1 ? `${clip} tiros` : "1 tiro"}</span>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Right Weapon Details & Viewport */}
            {activeGunEntry && (
              <div className="min-h-0 flex-1 overflow-y-auto p-4 space-y-4">
                {/* 3D Model Viewport & Overview Card */}
                <div className="grid grid-cols-1 md:grid-cols-12 gap-4 rounded-xl border border-zinc-800 bg-zinc-900/50 p-3">
                  {/* Left: 3D WebGL Canvas */}
                  <div className="relative md:col-span-5 h-48 rounded-lg overflow-hidden border border-zinc-800 bg-zinc-950 flex items-center justify-center">
                    <canvas ref={canvasRef} className="h-full w-full cursor-grab active:cursor-grabbing" />
                    <div className="absolute left-2 top-2 flex items-center gap-1.5">
                      <span className="rounded bg-black/70 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-zinc-300 backdrop-blur">
                        {activeWeaponMeta?.dffName || activeGunEntry.weapon_type}.dff
                      </span>
                    </div>
                    <button
                      onClick={() => setWireframe((v) => !v)}
                      className={`absolute right-2 top-2 rounded px-1.5 py-0.5 text-[10px] font-semibold backdrop-blur transition ${
                        wireframe
                          ? "bg-red-500/80 text-white"
                          : "bg-black/60 text-zinc-300 hover:bg-black/80"
                      }`}
                    >
                      Wireframe
                    </button>
                    <div className="pointer-events-none absolute bottom-1.5 text-center text-[9px] text-zinc-500">
                      Arraste para rotacionar · Scroll para zoom
                    </div>
                  </div>

                  {/* Right: Quick Stats & Identification */}
                  <div className="md:col-span-7 flex flex-col justify-between space-y-3">
                    <div>
                      <div className="flex items-center justify-between">
                        <div>
                          <span className="text-xs font-semibold text-red-400 uppercase tracking-wider">
                            {activeWeaponMeta?.slotLabel}
                          </span>
                          <h2 className="text-lg font-bold text-zinc-100 flex items-center gap-2">
                            {activeWeaponMeta?.displayName}
                            <span className="font-mono text-xs text-zinc-400 font-normal">
                              ({activeGunEntry.weapon_type})
                            </span>
                          </h2>
                        </div>
                        {hasDualWield && (
                          <div className="flex items-center gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/15 px-2.5 py-1 text-xs font-bold text-amber-300">
                            <Zap className="h-4 w-4" />
                            Duas Armas Simultâneas (Dual Wield)
                          </div>
                        )}
                      </div>

                      {/* Stat summary pills */}
                      <div className="mt-3 grid grid-cols-4 gap-2 text-center">
                        <div
                          title="Dano por disparo: quantidade de pontos de vida subtraídos do alvo a cada tiro acertado (CJ possui 100 HP padrão)."
                          className="rounded-lg border border-zinc-800 bg-zinc-950/80 p-2 cursor-help"
                        >
                          <span className="text-[10px] text-zinc-500 block">DANO / TIRO</span>
                          <span className="text-sm font-bold text-red-400 font-mono">
                            {activeGunEntry.damage}
                          </span>
                        </div>
                        <div
                          title="Capacidade do pente: quantidade de tiros que podem ser disparados antes de recarregar a arma."
                          className="rounded-lg border border-zinc-800 bg-zinc-950/80 p-2 cursor-help"
                        >
                          <span className="text-[10px] text-zinc-500 block">PENTE / BALAS</span>
                          <span className="text-sm font-bold text-zinc-100 font-mono">
                            {activeGunEntry.ammo_clip}
                          </span>
                        </div>
                        <div
                          title="Alcance do tiro: distância máxima em metros que o projétil viaja causando dano no cenário."
                          className="rounded-lg border border-zinc-800 bg-zinc-950/80 p-2 cursor-help"
                        >
                          <span className="text-[10px] text-zinc-500 block">ALCANCE TIRO</span>
                          <span className="text-sm font-bold text-zinc-100 font-mono">
                            {activeGunEntry.weapon_range}m
                          </span>
                        </div>
                        <div
                          title="Multiplicador de precisão: valores maiores fecham o cone de dispersão, tornando os disparos mais certeiros."
                          className="rounded-lg border border-zinc-800 bg-zinc-950/80 p-2 cursor-help"
                        >
                          <span className="text-[10px] text-zinc-500 block">PRECISÃO</span>
                          <span className="text-sm font-bold text-emerald-400 font-mono">
                            {activeGunEntry.accuracy}x
                          </span>
                        </div>
                      </div>
                    </div>

                    {/* Skill Level Selector Bar */}
                    <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-2">
                      <div className="flex items-center justify-between text-xs font-semibold text-zinc-300 mb-1.5">
                        <span className="flex items-center gap-1.5">
                          <Award className="h-3.5 w-3.5 text-amber-400" />
                          Nível de Habilidade do Jogador (CJ Weapon Skill)
                        </span>
                        <span className="text-[11px] font-mono text-zinc-500">
                          {currentGunEntries.length} nível(is) configurado(s)
                        </span>
                      </div>
                      <div className="grid grid-cols-4 gap-1.5">
                        {[
                          { level: 0, label: "0: Iniciante (Poor)", hint: "Nível 0 (Iniciante): Precisão básica, recarga mais lenta e impossibilidade de mover-se atirando." },
                          { level: 1, label: "1: Padrão (Gangster)", hint: "Nível 1 (Gangster): Precisão e velocidade de recarga intermediárias para armas convencionais." },
                          { level: 2, label: "2: Pro / Hitman", hint: "Nível 2 (Hitman): Precisão cirúrgica, recarga rápida, mira em movimento e empunhadura dupla (Akimbo)." },
                          { level: 3, label: "3: Especial / Cop", hint: "Nível 3 (Especial): Perfil utilizado por policiais e forças especiais da SWAT/Exército." },
                        ].map((btn) => {
                          const exists = currentGunEntries.some((g) => g.skill_level === btn.level);
                          const isSel = selectedSkillLevel === btn.level;
                          return (
                            <button
                              key={btn.level}
                              disabled={!exists}
                              onClick={() => setSelectedSkillLevel(btn.level)}
                              title={btn.hint}
                              className={`rounded py-1 text-center text-xs font-semibold transition ${
                                isSel
                                  ? "bg-red-500 text-white shadow-sm"
                                  : exists
                                  ? "bg-zinc-900 text-zinc-300 hover:bg-zinc-800 border border-zinc-800"
                                  : "bg-zinc-900/30 text-zinc-600 cursor-not-allowed border border-transparent"
                              }`}
                            >
                              {btn.label}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  </div>
                </div>

                {/* Primary Parameters Section */}
                <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                  <div
                    title="Pontos de vida subtraídos do alvo a cada disparo acertado. O CJ possui 100 HP base (até 200 HP treinando academia)."
                    className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2"
                  >
                    <label className="text-xs font-bold text-zinc-200 block">
                      Dano por Disparo (Damage)
                    </label>
                    <input
                      type="number"
                      value={activeGunEntry.damage}
                      onChange={(e) => updateGunField("damage", parseInt(e.target.value, 10) || 0)}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs font-mono text-zinc-100 outline-none focus:border-red-500"
                    />
                    <p className="text-[10px] text-zinc-500">
                      Pontos de vida subtraídos do alvo a cada tiro acertado. (CJ tem 100 HP base).
                    </p>
                  </div>

                  <div
                    title="Capacidade máxima de munição por pente antes de exigir a animação de recarregamento."
                    className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2"
                  >
                    <label className="text-xs font-bold text-zinc-200 block">
                      Capacidade do Pente (Ammo Clip)
                    </label>
                    <input
                      type="number"
                      value={activeGunEntry.ammo_clip}
                      onChange={(e) => updateGunField("ammo_clip", parseInt(e.target.value, 10) || 1)}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs font-mono text-zinc-100 outline-none focus:border-red-500"
                    />
                    <p className="text-[10px] text-zinc-500">
                      Quantidade de tiros disparados antes de forçar a animação de recarga.
                    </p>
                  </div>

                  <div
                    title="Mecânica física de disparo: INSTANT_HIT (tiro imediato sem tempo de voo), PROJECTILE (projétil físico com gravidade), AREA_EFFECT (cone contínuo como lança-chamas)."
                    className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2"
                  >
                    <label className="text-xs font-bold text-zinc-200 block">
                      Tipo de Disparo (Fire Type)
                    </label>
                    <select
                      value={activeGunEntry.fire_type}
                      onChange={(e) => updateGunField("fire_type", e.target.value)}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs font-semibold text-zinc-100 outline-none focus:border-red-500"
                    >
                      <option value="INSTANT_HIT">INSTANT_HIT (Tiro imediato/Hitscan)</option>
                      <option value="PROJECTILE">PROJECTILE (Projétil físico com gravidade)</option>
                      <option value="AREA_EFFECT">AREA_EFFECT (Efeito contínuo em cone/área)</option>
                      <option value="CAMERA">CAMERA (Câmera fotográfica)</option>
                      <option value="USE">USE (Equipamento / Óculos / Detonador)</option>
                    </select>
                    <p className="text-[10px] text-zinc-500">
                      Determina o motor de física usado para calcular o impacto do ataque.
                    </p>
                  </div>

                  <div
                    title="Distância máxima em metros que o projétil viaja causando dano e colisão no mundo do jogo."
                    className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2"
                  >
                    <label className="text-xs font-bold text-zinc-200 block">
                      Alcance da Bala (Weapon Range)
                    </label>
                    <input
                      type="number"
                      step="0.5"
                      value={activeGunEntry.weapon_range}
                      onChange={(e) => updateGunField("weapon_range", parseFloat(e.target.value) || 1)}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs font-mono text-zinc-100 outline-none focus:border-red-500"
                    />
                    <p className="text-[10px] text-zinc-500">
                      Distância máxima em metros em que a bala mantém impacto e causa dano.
                    </p>
                  </div>

                  <div
                    title="Distância máxima em metros para engajar a mira automática do alvo com trava (auto-aim nos consoles e controles)."
                    className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2"
                  >
                    <label className="text-xs font-bold text-zinc-200 block">
                      Alcance da Mira Automática (Target Range)
                    </label>
                    <input
                      type="number"
                      step="0.5"
                      value={activeGunEntry.target_range}
                      onChange={(e) => updateGunField("target_range", parseFloat(e.target.value) || 1)}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs font-mono text-zinc-100 outline-none focus:border-red-500"
                    />
                    <p className="text-[10px] text-zinc-500">
                      Distância máxima em metros para travar mira automática em alvos.
                    </p>
                  </div>

                  <div
                    title="Multiplicador do cone de dispersão dos disparos. Valores mais altos (ex: 1.2 a 2.0) tornam os tiros mais concentrados e precisos."
                    className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2"
                  >
                    <label className="text-xs font-bold text-zinc-200 block">
                      Multiplicador de Precisão (Accuracy)
                    </label>
                    <input
                      type="number"
                      step="0.05"
                      value={activeGunEntry.accuracy}
                      onChange={(e) => updateGunField("accuracy", parseFloat(e.target.value) || 1)}
                      className="w-full rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-xs font-mono text-zinc-100 outline-none focus:border-red-500"
                    />
                    <p className="text-[10px] text-zinc-500">
                      Dispersão do retículo. Valores maiores (1.2 a 2.0) tornam os disparos certeiros.
                    </p>
                  </div>
                </div>

                {/* Akimbo / Twin Pistol Special Feature Card */}
                <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-4">
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-2.5">
                      <Zap className="h-5 w-5 text-amber-400" />
                      <div>
                        <h3 className="text-sm font-bold text-zinc-100">
                          Empunhadura Dupla (Twin Pistols / Dual Wield)
                        </h3>
                        <p className="text-xs text-zinc-300">
                          Permite que o CJ segure e atire com DUAS armas simultâneas (uma em cada mão) neste nível de habilidade.
                        </p>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => toggleWeaponFlag(0x800)}
                      className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-colors duration-200 ease-in-out focus:outline-none ${
                        hasDualWield ? "bg-amber-500" : "bg-zinc-700"
                      }`}
                    >
                      <span
                        className={`pointer-events-none inline-block h-5 w-5 transform rounded-full bg-white shadow ring-0 transition duration-200 ease-in-out ${
                          hasDualWield ? "translate-x-5" : "translate-x-0"
                        }`}
                      />
                    </button>
                  </div>
                </div>

                {/* Flags Grid with Interactive Checkboxes and Explanations */}
                <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-4">
                  <div className="flex items-center justify-between mb-3">
                    <div className="flex items-center gap-2">
                      <Target className="h-4 w-4 text-red-400" />
                      <h3 className="text-xs font-bold text-zinc-200">
                        Flags de Comportamento & Recursos (Hex: {activeGunEntry.flags})
                      </h3>
                    </div>
                    <span className="text-[10px] text-zinc-400">
                      Marque ou desmarque para alterar o comportamento em tempo real
                    </span>
                  </div>

                  <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-2.5">
                    {WEAPON_FLAGS.map((flag) => {
                      const isChecked = (currentFlagsNum & flag.bit) !== 0;
                      return (
                        <button
                          key={flag.id}
                          type="button"
                          onClick={() => toggleWeaponFlag(flag.bit)}
                          className={`flex items-start gap-2.5 rounded-lg border p-2 text-left transition ${
                            isChecked
                              ? "border-red-500/50 bg-red-500/15 text-red-100"
                              : "border-zinc-800/80 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-300"
                          }`}
                        >
                          <div
                            className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border transition ${
                              isChecked
                                ? "border-red-500 bg-red-500 text-white"
                                : "border-zinc-700 bg-zinc-900"
                            }`}
                          >
                            {isChecked && <Check className="h-3 w-3 stroke-[3]" />}
                          </div>
                          <div className="min-w-0 flex-1">
                            <span className="text-xs font-bold block">{flag.label}</span>
                            <p className="text-[10px] text-zinc-500 leading-snug mt-0.5">{flag.desc}</p>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Projectile & Area Settings (if present) */}
                {activeGunEntry.projectile && (
                  <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 space-y-3">
                    <div className="flex items-center gap-2 text-xs font-bold text-zinc-200">
                      <Flame className="h-4 w-4 text-amber-400" />
                      Parâmetros Especiais de Balística & Explosão (Projectile Data)
                    </div>
                    <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
                      <div title="Velocidade em m/s do deslocamento do projétil pelo ar (ex: foguetes de RPG e granadas).">
                        <label className="text-[11px] font-semibold text-zinc-400 block mb-1">
                          Velocidade (Speed)
                        </label>
                        <input
                          type="number"
                          step="0.05"
                          value={activeGunEntry.projectile.speed}
                          onChange={(e) => {
                            const val = parseFloat(e.target.value) || 0;
                            updateGunField("projectile", {
                              ...activeGunEntry.projectile!,
                              speed: val,
                            });
                          }}
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-zinc-100 outline-none"
                        />
                      </div>
                      <div title="Raio esférico da explosão e área de dano por estilhaços em metros ao detonar.">
                        <label className="text-[11px] font-semibold text-zinc-400 block mb-1">
                          Raio da Explosão (Radius)
                        </label>
                        <input
                          type="number"
                          step="0.1"
                          value={activeGunEntry.projectile.radius}
                          onChange={(e) => {
                            const val = parseFloat(e.target.value) || 0;
                            updateGunField("projectile", {
                              ...activeGunEntry.projectile!,
                              radius: val,
                            });
                          }}
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-zinc-100 outline-none"
                        />
                      </div>
                      <div title="Tempo máximo de vida do projétil em milissegundos antes de explodir espontaneamente ou sumir.">
                        <label className="text-[11px] font-semibold text-zinc-400 block mb-1">
                          Tempo de Vida em ms (Lifespan)
                        </label>
                        <input
                          type="number"
                          value={activeGunEntry.projectile.lifespan}
                          onChange={(e) => {
                            const val = parseFloat(e.target.value) || 0;
                            updateGunField("projectile", {
                              ...activeGunEntry.projectile!,
                              lifespan: val,
                            });
                          }}
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-zinc-100 outline-none"
                        />
                      </div>
                      <div title="Ângulo de dispersão cônica e espalhamento ao disparar o projétil.">
                        <label className="text-[11px] font-semibold text-zinc-400 block mb-1">
                          Dispersão do Cone (Spread)
                        </label>
                        <input
                          type="number"
                          step="0.05"
                          value={activeGunEntry.projectile.spread}
                          onChange={(e) => {
                            const val = parseFloat(e.target.value) || 0;
                            updateGunField("projectile", {
                              ...activeGunEntry.projectile!,
                              spread: val,
                            });
                          }}
                          className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-zinc-100 outline-none"
                        />
                      </div>
                    </div>
                  </div>
                )}
              </div>
            )}
          </div>
        ) : (
          /* ======================================================== */
          /* MELEE.DAT (COMBATE CORPO A CORPO & GOLPES)               */
          /* ======================================================== */
          <div className="flex h-full flex-1 overflow-hidden">
            {/* Left Combo List */}
            <div className="flex w-72 shrink-0 flex-col border-r border-zinc-800 bg-zinc-950/70">
              <div className="p-2.5 border-b border-zinc-800/80">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
                  <input
                    value={meleeSearch}
                    onChange={(e) => setMeleeSearch(e.target.value)}
                    placeholder="Buscar estilo de luta..."
                    className="w-full rounded-md border border-zinc-800 bg-zinc-900 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-red-500"
                  />
                </div>
              </div>

              <div className="min-h-0 flex-1 overflow-y-auto p-1.5 space-y-1">
                {filteredCombos.map((combo) => {
                  const isSel = activeCombo?.name === combo.name;
                  const label =
                    combo.name === "UNARMED_1"
                      ? "👊 Luta de Rua Padrão (CJ Inicial)"
                      : combo.name === "UNARMED_2"
                      ? "🥊 Boxe (Los Santos Gym)"
                      : combo.name === "UNARMED_3"
                      ? "🥋 Kung-Fu / Karatê (San Fierro Cobra Gym)"
                      : combo.name === "UNARMED_4"
                      ? "🦵 Kickboxing / Valentão (Las Venturas Gym)"
                      : combo.name === "BBALLBAT"
                      ? "🏏 Taco de Beisebol / Pá"
                      : combo.name === "KNIFE"
                      ? "🔪 Faca de Caça"
                      : combo.name === "GOLFCLUB"
                      ? "⛳ Taco de Golfe"
                      : combo.name === "SWORD"
                      ? "⚔️ Katana / Bengala"
                      : combo.name === "CHAINSAW"
                      ? "🪚 Motosserra"
                      : combo.name === "DILDO"
                      ? "🍆 Consolador & Vibradores"
                      : combo.name === "FLOWERS"
                      ? "💐 Buquê de Flores"
                      : combo.name === "KICK_STD"
                      ? "🦶 Chute Padrão"
                      : combo.name === "PISTOL_WHIP"
                      ? "🔫 Coronhada com Pistola"
                      : combo.name;

                  return (
                    <button
                      key={combo.name}
                      onClick={() => setSelectedComboName(combo.name)}
                      className={`flex w-full items-center justify-between rounded-lg border p-2 text-left transition ${
                        isSel
                          ? "border-red-500/50 bg-red-500/15 text-red-100"
                          : "border-zinc-800/80 bg-zinc-900/40 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                      }`}
                    >
                      <div className="min-w-0 flex-1">
                        <span className="block truncate text-xs font-bold text-zinc-100">
                          {label}
                        </span>
                        <div className="flex items-center gap-2 text-[10px] text-zinc-400 mt-0.5">
                          <span className="font-mono text-zinc-500">{combo.name}</span>
                          <span>·</span>
                          <span>{combo.attacks.length} golpes</span>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Right Combo Attacks Editor */}
            {activeCombo && (
              <div className="min-h-0 flex-1 overflow-y-auto p-4 space-y-4">
                {/* Header info */}
                <div className="rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 flex items-center justify-between">
                  <div>
                    <span className="text-xs font-semibold text-red-400 uppercase tracking-wider">
                      Estilo de Luta & Artes Marciais
                    </span>
                    <h2 className="text-base font-bold text-zinc-100">
                      {activeCombo.name}
                    </h2>
                    <p className="text-xs text-zinc-400 mt-0.5">
                      Animações vinculadas: <code className="text-zinc-200">{activeCombo.anim_group}</code> · Alcance: {activeCombo.ranges}m · Flags: {activeCombo.flags}
                    </p>
                  </div>
                </div>

                {/* Attacks Cards */}
                <div className="space-y-3">
                  <h3 className="text-xs font-bold text-zinc-300 uppercase tracking-wider">
                    Golpes do Combo & Animações
                  </h3>

                  <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                    {activeCombo.attacks.map((atk, idx) => (
                      <div
                        key={idx}
                        className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3"
                      >
                        <div className="flex items-center justify-between border-b border-zinc-800/80 pb-2">
                          <span className="text-xs font-bold text-red-400 font-mono">
                            {atk.move_type}
                          </span>
                          <span className="text-[11px] font-semibold text-zinc-400">
                            Nível de Altura: {atk.hit_level}
                          </span>
                        </div>

                        <div className="grid grid-cols-3 gap-2.5">
                          <div title="Pontos de vida retirados do oponente por este golpe específico.">
                            <label className="text-[10px] font-semibold text-zinc-500 block mb-1">
                              DANO
                            </label>
                            <input
                              type="number"
                              value={atk.damage}
                              onChange={(e) =>
                                updateMeleeAttack(idx, "damage", parseInt(e.target.value, 10) || 0)
                              }
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-red-300 outline-none"
                            />
                          </div>
                          <div title="Frame da animação onde a colisão física é ativada e o dano é infligido.">
                            <label className="text-[10px] font-semibold text-zinc-500 block mb-1">
                              FRAME DE ACERTO
                            </label>
                            <input
                              type="number"
                              step="0.5"
                              value={atk.hit_frame}
                              onChange={(e) =>
                                updateMeleeAttack(idx, "hit_frame", parseFloat(e.target.value) || 0)
                              }
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-zinc-100 outline-none"
                            />
                          </div>
                          <div title="Frame da animação a partir do qual um novo comando de ataque engatilha o próximo golpe da sequência de combo.">
                            <label className="text-[10px] font-semibold text-zinc-500 block mb-1">
                              FRAME DE ENCADEAR
                            </label>
                            <input
                              type="number"
                              step="0.5"
                              value={atk.chain_frame}
                              onChange={(e) =>
                                updateMeleeAttack(idx, "chain_frame", parseFloat(e.target.value) || 0)
                              }
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-zinc-100 outline-none"
                            />
                          </div>
                        </div>

                        <div className="grid grid-cols-2 gap-2.5">
                          <div title="Raio esférico da caixa de colisão da mão, pé ou arma branca para registrar impacto no alvo.">
                            <label className="text-[10px] font-semibold text-zinc-500 block mb-1">
                              RAIO DE IMPACTO
                            </label>
                            <input
                              type="number"
                              step="0.05"
                              value={atk.radius}
                              onChange={(e) =>
                                updateMeleeAttack(idx, "radius", parseFloat(e.target.value) || 0.4)
                              }
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-mono text-zinc-100 outline-none"
                            />
                          </div>
                          <div title="Nível de altura e ponto corporal atingido pelo golpe: H (Cabeça/Alto), L (Tronco/Médio), G (Chão/Alvo caído).">
                            <label className="text-[10px] font-semibold text-zinc-500 block mb-1">
                              ALTURA (HITLEVEL)
                            </label>
                            <select
                              value={atk.hit_level}
                              onChange={(e) => updateMeleeAttack(idx, "hit_level", e.target.value)}
                              className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs font-semibold text-zinc-100 outline-none"
                            >
                              <option value="H">H (Alta / Cabeça)</option>
                              <option value="L">L (Média / Tronco)</option>
                              <option value="G">G (Chão / Alvo Caído)</option>
                              <option value="HL">HL (Alta-Média)</option>
                              <option value="LL">LL (Média-Baixa)</option>
                              <option value="GL">GL (Chão-Baixa)</option>
                            </select>
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
