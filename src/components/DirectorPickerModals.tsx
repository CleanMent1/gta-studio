import React, { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import {
  Car,
  Check,
  Film,
  Loader2,
  Pause,
  PersonStanding,
  Play,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import { ifpApi } from "../api/ifpApi";
import { regionApi } from "../api/regionApi";
import type { CatalogModel, GameIfpEntry } from "../types/catalog";
import type { DirectorIfpRef } from "../types/director";
import type { IfpAnimation, IfpAnimSummary } from "../types/ifp";
import {
  adaptiveThumbBgClass,
  isometricThumbRenderer,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";
import {
  applyIfpPose,
  buildPedRig,
  type PedRigInstance,
  resetRigPose,
} from "../utils/skinningEngine";

const CAST_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

const LazyModelThumb: React.FC<{ modelName: string; txdName: string; kind: "ped" | "vehicle" }> = ({
  modelName,
  txdName,
  kind,
}) => {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);
  const mLow = modelName.toLowerCase();
  const tLow = (txdName || modelName).toLowerCase();
  const key = isometricThumbRenderer.makeKey(mLow, tLow, CAST_THUMB_OPTS, 0);
  const cached = isometricThumbRenderer.getCachedResult(key) ?? null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cached);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cached ? "ready" : "idle"
  );

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          obs.disconnect();
        }
      },
      { rootMargin: "200px" }
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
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
      .requestThumbnailWithContrast(mLow, tLow, CAST_THUMB_OPTS, 0)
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
  }, [mLow, tLow, key, inView]);

  const bgClass = adaptiveThumbBgClass(thumb?.bgTone ?? "neutral");
  return (
    <div
      ref={wrapRef}
      className={`h-28 w-full rounded-lg border border-zinc-800 overflow-hidden flex items-center justify-center ${bgClass}`}
    >
      {thumb?.dataUrl ? (
        <img
          src={thumb.dataUrl}
          alt={modelName}
          className="h-full w-full object-contain"
          draggable={false}
        />
      ) : status === "loading" ? (
        <Loader2 className="h-5 w-5 animate-spin text-zinc-500" />
      ) : kind === "ped" ? (
        <PersonStanding className="h-7 w-7 text-zinc-600" />
      ) : (
        <Car className="h-7 w-7 text-zinc-600" />
      )}
    </div>
  );
};

// ============================================================================
// 1. VISUAL CAST PICKER MODAL (PEDS & VEHICLES WITH 3D ISOMETRIC THUMBNAILS)
// ============================================================================

interface DirectorCastPickerModalProps {
  initialKind: "ped" | "vehicle";
  models: CatalogModel[];
  onPick: (kind: "ped" | "vehicle", model: CatalogModel) => void;
  onClose: () => void;
}

export const DirectorCastPickerModal: React.FC<DirectorCastPickerModalProps> = ({
  initialKind,
  models,
  onPick,
  onClose,
}) => {
  const [kind, setKind] = useState<"ped" | "vehicle">(initialKind);
  const [query, setQuery] = useState("");
  const [subFilter, setSubFilter] = useState<string>("all");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const cjSynthetic: CatalogModel = {
      id: 0,
      model_name: "cj",
      txd_name: "vest",
      category: "Ped",
      region: "player.img",
      macro_zone: "Player",
      source_ide: "player.img",
      ipl_regions: [],
      ipl_instance_count: 0,
      game_display_name: "CJ (Carl Johnson — Guarda-Roupa)",
      ped_type: "PLAYER1",
      anim_file: "ped.ifp",
      anim_group: "player",
      veh_type: null,
      veh_class: null,
      handling_id: null,
      draw_distance: null,
      flags: null,
      time_on: null,
      time_off: null,
      wheel_scale: null,
    };
    const baseList =
      kind === "ped" && (subFilter === "all" || subFilter === "special" || subFilter === "gang")
        ? [cjSynthetic, ...models.filter((m) => m.category === "Ped")]
        : models.filter((m) => (kind === "ped" ? m.category === "Ped" : m.category === "Vehicle"));

    return baseList
      .filter((m) => {
        if (m.id === 0 && m.model_name === "cj") return true;
        if (subFilter === "all") return true;
        if (kind === "ped") {
          const pt = (m.ped_type ?? "").toUpperCase();
          if (subFilter === "gang") return pt.startsWith("GANG") || pt === "DEALER";
          if (subFilter === "service") return ["COP", "MEDIC", "FIREMAN", "SWAT", "ARMY"].some((k) => pt.includes(k));
          if (subFilter === "special") return pt.includes("SPECIAL") || m.id >= 265;
          if (subFilter === "civ") return pt.startsWith("CIV");
        } else {
          const vt = (m.veh_type ?? "").toLowerCase();
          if (subFilter === "car") return vt === "car" || vt === "mtruck";
          if (subFilter === "bike") return vt === "bike" || vt === "bmx" || vt === "quad";
          if (subFilter === "air") return vt === "plane" || vt === "heli";
          if (subFilter === "boat") return vt === "boat";
        }
        return true;
      })
      .filter((m) => {
        if (!q) return true;
        return (
          m.model_name.toLowerCase().includes(q) ||
          (m.game_display_name ?? "").toLowerCase().includes(q) ||
          String(m.id).includes(q) ||
          (m.ped_type ?? "").toLowerCase().includes(q) ||
          (m.veh_class ?? "").toLowerCase().includes(q)
        );
      });
  }, [models, kind, query, subFilter]);

  return (
    <div className="fixed inset-0 z-50 flex flex-col bg-zinc-950/90 p-4 backdrop-blur">
      <div className="mx-auto flex min-h-0 w-full max-w-6xl flex-1 flex-col overflow-hidden rounded-2xl border border-zinc-700 bg-zinc-950 shadow-2xl">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/80 px-4 py-3">
          <div className="flex items-center gap-3">
            <h2 className="text-sm font-bold text-amber-400">
              Catálogo Visual de Elenco & Veículos (3D)
            </h2>
            <div className="flex rounded-lg border border-zinc-800 bg-zinc-950 p-0.5 text-xs font-semibold">
              <button
                onClick={() => {
                  setKind("ped");
                  setSubFilter("all");
                }}
                className={`flex items-center gap-1.5 rounded-md px-3 py-1 ${
                  kind === "ped"
                    ? "bg-emerald-500 text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-100"
                }`}
              >
                <PersonStanding className="h-3.5 w-3.5" /> Personagens (Peds)
              </button>
              <button
                onClick={() => {
                  setKind("vehicle");
                  setSubFilter("all");
                }}
                className={`flex items-center gap-1.5 rounded-md px-3 py-1 ${
                  kind === "vehicle"
                    ? "bg-sky-500 text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-100"
                }`}
              >
                <Car className="h-3.5 w-3.5" /> Veículos
              </button>
            </div>
          </div>

          <button
            onClick={onClose}
            className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1 text-xs text-zinc-300 hover:bg-zinc-800"
          >
            <X className="h-3.5 w-3.5" /> Fechar
          </button>
        </div>

        {/* Search & Sub-filters */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/40 px-4 py-2.5">
          <div className="relative w-80">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
            <input
              autoFocus
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={
                kind === "ped"
                  ? "Buscar personagem (smoke, sweet, fam1, cop, 280)..."
                  : "Buscar veículo (infernus, savanna, hydra, 411)..."
              }
              className="w-full rounded-lg border border-zinc-700 bg-zinc-950 py-1.5 pl-8 pr-3 text-xs text-zinc-100 focus:border-amber-500 focus:outline-none"
            />
          </div>

          <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
            {(kind === "ped"
              ? ([
                  ["all", "Todos"],
                  ["gang", "Gangues"],
                  ["service", "Polícia / Serviços"],
                  ["special", "Especiais / História"],
                  ["civ", "Civis"],
                ] as const)
              : ([
                  ["all", "Todos"],
                  ["car", "Carros"],
                  ["bike", "Motos / Bikes"],
                  ["air", "Aviões / Helis"],
                  ["boat", "Barcos"],
                ] as const)
            ).map(([id, label]) => (
              <button
                key={id}
                onClick={() => setSubFilter(id)}
                className={`rounded-md border px-2.5 py-1 font-semibold ${
                  subFilter === id
                    ? "border-amber-400 bg-amber-500/20 text-amber-200"
                    : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {label}
              </button>
            ))}
            <span className="ml-2 font-mono text-[11px] text-zinc-500">
              {filtered.length} itens
            </span>
          </div>
        </div>

        {/* Thumbnail Grid */}
        <div className="flex-1 overflow-y-auto p-4">
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6">
            {filtered.map((m) => (
              <button
                key={`${m.id}_${m.model_name}`}
                onClick={() => onPick(kind, m)}
                className="group flex flex-col gap-1.5 rounded-xl border border-zinc-800 bg-zinc-900/60 p-2 text-left transition hover:border-amber-400 hover:bg-zinc-900"
              >
                <LazyModelThumb
                  modelName={m.model_name === "cj" ? "head" : m.model_name}
                  txdName={m.model_name === "cj" ? "player_face" : m.txd_name}
                  kind={kind}
                />
                <div className="min-w-0">
                  <div className="truncate text-xs font-bold text-zinc-100 group-hover:text-amber-300">
                    {m.game_display_name || m.model_name}
                  </div>
                  <div className="flex items-center justify-between text-[10px] text-zinc-500 font-mono">
                    <span className="truncate">{m.model_name}</span>
                    <span>#{m.id}</span>
                  </div>
                </div>
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
};

// ============================================================================
// 2. VISUAL IFP ANIMATION PICKER MODAL WITH LIVE 3D `male01` PREVIEW
// ============================================================================

interface DirectorAnimPickerModalProps {
  ifpEntries: GameIfpEntry[];
  currentIfpName?: string | null;
  currentAnimName?: string | null;
  onSelect: (ifpRef: DirectorIfpRef, animName: string) => void;
  onClose: () => void;
}

export const DirectorAnimPickerModal: React.FC<DirectorAnimPickerModalProps> = ({
  ifpEntries,
  currentIfpName,
  currentAnimName,
  onSelect,
  onClose,
}) => {
  const [groupQuery, setGroupQuery] = useState("");
  const [animQuery, setAnimQuery] = useState("");
  const [selectedEntry, setSelectedEntry] = useState<GameIfpEntry | null>(
    () =>
      ifpEntries.find((e) => e.name.toLowerCase() === (currentIfpName ?? "ped.ifp").toLowerCase()) ??
      ifpEntries[0] ??
      null
  );
  const [anims, setAnims] = useState<IfpAnimSummary[]>([]);
  const [loadingList, setLoadingList] = useState(false);
  const [selectedAnimName, setSelectedAnimName] = useState<string | null>(currentAnimName ?? null);
  const [activeAnim, setActiveAnim] = useState<IfpAnimation | null>(null);
  const [loadingAnim, setLoadingAnim] = useState(false);
  const [playing, setPlaying] = useState(true);
  const [speed, setSpeed] = useState(1.0);
  const [pedLoaded, setPedLoaded] = useState(false);

  const canvasHostRef = useRef<HTMLDivElement | null>(null);
  const rigRef = useRef<PedRigInstance | null>(null);
  const animRef = useRef<IfpAnimation | null>(null);
  const playingRef = useRef(true);
  const speedRef = useRef(1.0);
  const timeRef = useRef(0);

  playingRef.current = playing;
  speedRef.current = speed;
  animRef.current = activeAnim;

  const filteredGroups = useMemo(() => {
    const q = groupQuery.trim().toLowerCase();
    return ifpEntries.filter(
      (e) =>
        !q ||
        e.name.toLowerCase().includes(q) ||
        e.source_label.toLowerCase().includes(q)
    );
  }, [ifpEntries, groupQuery]);

  const filteredAnims = useMemo(() => {
    const q = animQuery.trim().toLowerCase();
    return q ? anims.filter((a) => a.name.toLowerCase().includes(q)) : anims;
  }, [anims, animQuery]);

  // Load animations list whenever selected IFP group changes
  useEffect(() => {
    if (!selectedEntry) return;
    let cancelled = false;
    setLoadingList(true);
    ifpApi
      .peekAnimations({
        filePath: selectedEntry.file_path,
        imgPath: selectedEntry.img_path,
        entryName: selectedEntry.entry_name,
      })
      .then((list) => {
        if (cancelled) return;
        setAnims(list);
        setLoadingList(false);
        if (
          !selectedAnimName ||
          !list.some((a) => a.name.toLowerCase() === selectedAnimName.toLowerCase())
        ) {
          setSelectedAnimName(list[0]?.name ?? null);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setAnims([]);
          setLoadingList(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [selectedEntry]);

  // Load full keyframes whenever selected animation changes
  useEffect(() => {
    if (!selectedEntry || !selectedAnimName) {
      setActiveAnim(null);
      return;
    }
    let cancelled = false;
    setLoadingAnim(true);
    ifpApi
      .readAnimation({
        filePath: selectedEntry.file_path,
        imgPath: selectedEntry.img_path,
        entryName: selectedEntry.entry_name,
        animName: selectedAnimName,
      })
      .then((anim) => {
        if (cancelled) return;
        timeRef.current = 0;
        setActiveAnim(anim);
        setLoadingAnim(false);
      })
      .catch(() => {
        if (!cancelled) setLoadingAnim(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedEntry, selectedAnimName]);

  // Live 3D `male01` Preview Viewport (60fps SkinnedMesh + IFP playback)
  useEffect(() => {
    const el = canvasHostRef.current;
    if (!el) return;

    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(el.clientWidth || 360, el.clientHeight || 420);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    el.innerHTML = "";
    el.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x101218);

    const camera = new THREE.PerspectiveCamera(
      40,
      (el.clientWidth || 360) / Math.max(1, el.clientHeight || 420),
      0.05,
      100
    );
    camera.position.set(1.8, 1.35, 2.35);

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.target.set(0, 0.95, 0);
    controls.update();

    scene.add(new THREE.HemisphereLight(0xf8fafc, 0x27272a, 1.25));
    const key = new THREE.DirectionalLight(0xfff5e0, 1.4);
    key.position.set(4, 6, 5);
    scene.add(key);
    const rim = new THREE.DirectionalLight(0x93c5fd, 0.7);
    rim.position.set(-4, 3, -4);
    scene.add(rim);

    const grid = new THREE.GridHelper(6, 12, 0x3f3f46, 0x27272a);
    scene.add(grid);

    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2;
    scene.add(gtaRoot);

    let cancelled = false;
    setPedLoaded(false);

    // Load `male01` (with fallback to `fam1` if modded out)
    regionApi
      .getModelPreview("male01", "male01")
      .catch(() => regionApi.getModelPreview("fam1", "fam1"))
      .then((bundle) => {
        if (cancelled || !bundle?.clump) return;
        const rig = buildPedRig(bundle.clump, bundle.textures, false);
        rig.skeletonLines.visible = false;
        gtaRoot.add(rig.root);
        rigRef.current = rig;
        gtaRoot.updateMatrixWorld(true);
        const box = new THREE.Box3().setFromObject(gtaRoot);
        if (!box.isEmpty()) {
          const center = box.getCenter(new THREE.Vector3());
          gtaRoot.position.set(-center.x, -box.min.y, -center.z);
        }
        setPedLoaded(true);
      })
      .catch(() => {});

    let rafId = 0;
    let lastTs = performance.now();
    const tick = (now: number) => {
      rafId = requestAnimationFrame(tick);
      const dt = Math.min(0.1, (now - lastTs) / 1000);
      lastTs = now;

      const rig = rigRef.current;
      const anim = animRef.current;
      if (rig && anim) {
        const dur = anim.tracks.reduce((mx, tr) => {
          const last = tr.frames[tr.frames.length - 1]?.time ?? 0;
          return Math.max(mx, last);
        }, 0);
        if (dur > 0) {
          if (playingRef.current) {
            timeRef.current = (timeRef.current + dt * speedRef.current) % dur;
          }
          applyIfpPose(rig, anim, timeRef.current, true);
        }
      } else if (rig) {
        resetRigPose(rig);
      }

      controls.update();
      renderer.render(scene, camera);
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
      cancelled = true;
      cancelAnimationFrame(rafId);
      ro.disconnect();
      controls.dispose();
      renderer.dispose();
      if (rigRef.current) {
        for (const d of rigRef.current.disposables) d.dispose();
        rigRef.current = null;
      }
    };
  }, []);

  const handleConfirm = () => {
    if (!selectedEntry || !selectedAnimName) return;
    onSelect(
      {
        name: selectedEntry.name,
        filePath: selectedEntry.file_path,
        imgPath: selectedEntry.img_path,
        entryName: selectedEntry.entry_name,
      },
      selectedAnimName
    );
  };

  return (
    <div className="fixed inset-0 z-50 flex flex-col bg-zinc-950/90 p-4 backdrop-blur">
      <div className="mx-auto flex min-h-0 w-full max-w-6xl flex-1 flex-col overflow-hidden rounded-2xl border border-zinc-700 bg-zinc-950 shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-zinc-800 bg-zinc-900/80 px-4 py-3">
          <div className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-emerald-400" />
            <h2 className="text-sm font-bold text-zinc-100">
              Seletor Visual de Animações (.IFP) — Preview 3D em{" "}
              <span className="font-mono text-amber-300">male01</span>
            </h2>
          </div>
          <button
            onClick={onClose}
            className="flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1 text-xs text-zinc-300 hover:bg-zinc-800"
          >
            <X className="h-3.5 w-3.5" /> Fechar
          </button>
        </div>

        {/* 3-Column Body: IFP Groups | Animations | Live 3D male01 Preview */}
        <div className="grid min-h-0 flex-1 grid-cols-12 overflow-hidden">
          {/* Col 1: Groups (.ifp files) */}
          <div className="col-span-3 flex min-h-0 flex-col border-r border-zinc-800 bg-zinc-900/50">
            <div className="border-b border-zinc-800 p-2.5">
              <div className="text-[10px] font-bold uppercase text-zinc-400 mb-1.5">
                Grupos (.IFP) — {filteredGroups.length}
              </div>
              <div className="relative">
                <Search className="pointer-events-none absolute left-2 top-2 h-3.5 w-3.5 text-zinc-500" />
                <input
                  value={groupQuery}
                  onChange={(e) => setGroupQuery(e.target.value)}
                  placeholder="Filtrar grupo (ped, gangs, dance)..."
                  className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-100 focus:border-emerald-500 focus:outline-none"
                />
              </div>
            </div>
            <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
              {filteredGroups.map((entry) => {
                const isSel = selectedEntry?.name === entry.name && selectedEntry?.source_label === entry.source_label;
                return (
                  <button
                    key={`${entry.source_label}_${entry.name}`}
                    onClick={() => setSelectedEntry(entry)}
                    className={`flex w-full items-center justify-between rounded-lg border px-2.5 py-1.5 text-left text-xs transition ${
                      isSel
                        ? "border-emerald-400 bg-emerald-500/20 font-bold text-emerald-200"
                        : "border-transparent bg-zinc-950/60 text-zinc-300 hover:border-zinc-700"
                    }`}
                  >
                    <span className="font-mono truncate">{entry.name}</span>
                    <span className="text-[9px] text-zinc-500 shrink-0 ml-1">
                      {entry.source_label}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Col 2: Animations inside Selected Group */}
          <div className="col-span-4 flex min-h-0 flex-col border-r border-zinc-800 bg-zinc-950">
            <div className="border-b border-zinc-800 p-2.5">
              <div className="text-[10px] font-bold uppercase text-amber-400 mb-1.5">
                Animações em {selectedEntry?.name ?? "..."} ({filteredAnims.length})
              </div>
              <div className="relative">
                <Search className="pointer-events-none absolute left-2 top-2 h-3.5 w-3.5 text-zinc-500" />
                <input
                  value={animQuery}
                  onChange={(e) => setAnimQuery(e.target.value)}
                  placeholder="Buscar animação (idle, walk, gun, chat)..."
                  className="w-full rounded border border-zinc-800 bg-zinc-900 py-1 pl-7 pr-2 text-xs text-zinc-100 focus:border-amber-500 focus:outline-none"
                />
              </div>
            </div>
            <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
              {loadingList ? (
                <div className="flex items-center justify-center gap-2 py-8 text-xs text-zinc-400">
                  <Loader2 className="h-4 w-4 animate-spin text-amber-400" /> Carregando grupo...
                </div>
              ) : filteredAnims.length === 0 ? (
                <div className="py-8 text-center text-xs text-zinc-500">
                  Nenhuma animação encontrada.
                </div>
              ) : (
                filteredAnims.map((a) => {
                  const isSel = selectedAnimName?.toLowerCase() === a.name.toLowerCase();
                  return (
                    <button
                      key={a.name}
                      onClick={() => setSelectedAnimName(a.name)}
                      className={`flex w-full items-center justify-between rounded-lg border px-2.5 py-1.5 text-left text-xs transition ${
                        isSel
                          ? "border-amber-400 bg-amber-500/20 font-bold text-amber-200"
                          : "border-transparent bg-zinc-900/50 text-zinc-300 hover:border-zinc-700"
                      }`}
                    >
                      <span className="font-mono truncate">{a.name}</span>
                      <span className="font-mono text-[10px] text-zinc-500 shrink-0 ml-2">
                        {a.duration.toFixed(2)}s · {a.track_count} ossos
                      </span>
                    </button>
                  );
                })
              )}
            </div>
          </div>

          {/* Col 3: Live 3D `male01` Preview + Apply */}
          <div className="col-span-5 flex min-h-0 flex-col bg-[#101218]">
            <div className="relative flex-1 min-h-0">
              <div ref={canvasHostRef} className="h-full w-full" />
              {(!pedLoaded || loadingAnim) && (
                <div className="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/30">
                  <div className="flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-950/90 px-3 py-1.5 text-xs text-zinc-200">
                    <Loader2 className="h-4 w-4 animate-spin text-amber-400" />
                    {!pedLoaded ? "Carregando male01..." : "Carregando keyframes..."}
                  </div>
                </div>
              )}
              <div className="pointer-events-none absolute left-3 top-3 rounded-md border border-zinc-800 bg-zinc-950/85 px-2.5 py-1 text-[11px] font-mono text-emerald-300">
                <Film className="mr-1.5 inline h-3.5 w-3.5" />
                {selectedEntry?.name} → {selectedAnimName ?? "(nenhuma)"}
              </div>
            </div>

            <div className="border-t border-zinc-800 bg-zinc-900/90 p-3 space-y-2.5">
              <div className="flex items-center justify-between gap-3">
                <button
                  onClick={() => setPlaying((p) => !p)}
                  className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-xs font-semibold text-zinc-200 hover:bg-zinc-800"
                >
                  {playing ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
                  {playing ? "Pausar" : "Play"}
                </button>
                <div className="flex flex-1 items-center gap-2 text-[11px] text-zinc-400">
                  <span>Velocidade:</span>
                  <input
                    type="range"
                    min={0.2}
                    max={2.0}
                    step={0.1}
                    value={speed}
                    onChange={(e) => setSpeed(Number(e.target.value))}
                    className="flex-1 accent-emerald-400"
                  />
                  <span className="font-mono text-emerald-300 w-9 text-right">
                    {speed.toFixed(1)}x
                  </span>
                </div>
              </div>

              <button
                disabled={!selectedEntry || !selectedAnimName}
                onClick={handleConfirm}
                className="flex w-full items-center justify-center gap-2 rounded-xl bg-emerald-500 py-2.5 text-xs font-bold text-zinc-950 hover:bg-emerald-400 disabled:opacity-40"
              >
                <Check className="h-4 w-4" />
                Aplicar &quot;{selectedAnimName ?? "..."}&quot; no Personagem
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
