import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Circle,
  Compass,
  Eye,
  EyeOff,
  Loader2,
  Map as MapIcon,
  MapPin,
  Minus,
  Plus,
  RotateCcw,
  Search,
  Trophy,
} from "lucide-react";
import {
  loadHudIconsMap,
  loadRadarMapUrl,
  savegameApi,
  type RadarSourcesInfo,
  type SaveGameData,
  type SavePickupCollectible,
} from "../api/savegameApi";
import {
  COMPLETION_CATEGORIES,
  HORSESHOES,
  OYSTERS,
  PHOTOS,
  TAGS,
  type CollectiblePoint,
} from "../data/completion100Data";

interface SaveCompletionGuideViewProps {
  data: SaveGameData;
  onTeleportCj: (x: number, y: number, z?: number) => void;
  onToggleTag: (block20Index: number) => void;
  onTogglePickup: (pickupIndex: number) => void;
}

type MapMarkerKind = "tag" | "photo" | "horseshoe" | "oyster" | "property";

interface ResolvedMarker {
  key: string;
  kind: MapMarkerKind;
  id: number;
  label: string;
  x: number;
  y: number;
  z?: number;
  collected: boolean;
  color: string;
  hudIcon?: string;
  block20Index?: number;
  pickupIndex?: number;
}

/** Converts GTA SA world coordinates (-3000..+3000) to normalized [0..1] radar map position. */
function worldToMapUv(x: number, y: number): { u: number; v: number } {
  return {
    u: Math.max(0, Math.min(1, (x + 3000) / 6000)),
    v: Math.max(0, Math.min(1, (3000 - y) / 6000)),
  };
}

function matchPickupCollected(
  pt: CollectiblePoint,
  pickups: SavePickupCollectible[]
): { collected: boolean; z?: number; pickupIndex?: number } {
  let bestDist = 45;
  let best: SavePickupCollectible | null = null;
  for (const p of pickups) {
    const d = Math.hypot(p.x - pt.x, p.y - pt.y);
    if (d < bestDist) {
      bestDist = d;
      best = p;
    }
  }
  if (!best) return { collected: false };
  return { collected: best.collected, z: best.z, pickupIndex: best.index };
}

export const SaveCompletionGuideView: React.FC<SaveCompletionGuideViewProps> = ({
  data,
  onTeleportCj,
  onToggleTag,
  onTogglePickup,
}) => {
  const [subMode, setSubMode] = useState<"checklist" | "map">("checklist");
  const [hudIcons, setHudIcons] = useState<Record<string, string>>({});
  const [radarSources, setRadarSources] = useState<RadarSourcesInfo | null>(null);
  const [radarSourceMode, setRadarSourceMode] = useState<"modloader" | "official">("modloader");
  const [radarUrl, setRadarUrl] = useState<string | null>(null);
  const [radarLoading, setRadarLoading] = useState(false);
  const [radarError, setRadarError] = useState<string | null>(null);

  // Checklist UI state
  const [search, setSearch] = useState("");
  const [filterMode, setFilterMode] = useState<"all" | "pending" | "done">("all");
  const [openCats, setOpenCats] = useState<Record<string, boolean>>({
    story: true,
    collectibles: true,
    vehicleMissions: true,
    schools: true,
  });
  const [manualChecks, setManualChecks] = useState<Record<string, boolean>>(() => {
    try {
      const raw = localStorage.getItem(`gtaStudio_100manual_${data.file_name}`);
      return raw ? JSON.parse(raw) : {};
    } catch {
      return {};
    }
  });

  // Reload manual checks when switching save file
  useEffect(() => {
    try {
      const raw = localStorage.getItem(`gtaStudio_100manual_${data.file_name}`);
      setManualChecks(raw ? JSON.parse(raw) : {});
    } catch {
      setManualChecks({});
    }
  }, [data.file_name]);

  const toggleManualCheck = (taskId: string) => {
    setManualChecks((prev) => {
      const next = { ...prev, [taskId]: !prev[taskId] };
      try {
        localStorage.setItem(`gtaStudio_100manual_${data.file_name}`, JSON.stringify(next));
      } catch {
        // ignore storage quota
      }
      return next;
    });
  };

  // Load HUD icons from models/hud.txd once
  useEffect(() => {
    let alive = true;
    loadHudIconsMap()
      .then((m) => {
        if (alive) setHudIcons(m);
      })
      .catch(() => {
        // GTA folder might not be open yet — fallback badges handle it gracefully
      });
    return () => {
      alive = false;
    };
  }, []);

  // Check whether ModLoader has radar tiles when opening the map tab
  useEffect(() => {
    if (subMode !== "map" || radarSources !== null) return;
    let alive = true;
    savegameApi
      .getRadarSources()
      .then((info) => {
        if (!alive) return;
        setRadarSources(info);
        if (!info.has_modloader_radar) {
          setRadarSourceMode("official");
        }
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [subMode, radarSources]);

  // Load stitched 12x12 radar map when opening the map tab or switching source (ModLoader vs Official)
  useEffect(() => {
    if (subMode !== "map") return;
    let alive = true;
    setRadarLoading(true);
    setRadarError(null);
    loadRadarMapUrl(radarSourceMode === "modloader")
      .then((url) => {
        if (alive) {
          setRadarUrl(url);
          setRadarLoading(false);
        }
      })
      .catch((e) => {
        if (alive) {
          setRadarError(String(e));
          setRadarLoading(false);
        }
      });
    return () => {
      alive = false;
    };
  }, [subMode, radarSourceMode]);

  // Interactive Radar Map state
  const [zoom, setZoom] = useState(1.25);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const dragStartRef = useRef<{ mx: number; my: number; px: number; py: number } | null>(null);
  const mapBoxRef = useRef<HTMLDivElement | null>(null);
  const mapImgWrapRef = useRef<HTMLDivElement | null>(null);

  const [showTags, setShowTags] = useState(true);
  const [showPhotos, setShowPhotos] = useState(true);
  const [showHorseshoes, setShowHorseshoes] = useState(true);
  const [showOysters, setShowOysters] = useState(true);
  const [showProperties, setShowProperties] = useState(true);
  const [hideCollected, setHideCollected] = useState(false);
  const [teleportMode, setTeleportMode] = useState(false);
  const [teleportPin, setTeleportPin] = useState<{ x: number; y: number } | null>(null);

  // Build resolved collectible markers synced with savegame Block 20 & Block 6
  const { markers, counts } = useMemo(() => {
    const pickups = data.completion?.collectibles ?? [];
    const tagsSprayed = data.completion?.tags_sprayed ?? [];
    const hsPickups = pickups.filter((p) => p.kind === "horseshoe");
    const oyPickups = pickups.filter((p) => p.kind === "oyster");
    const phPickups = pickups.filter((p) => p.kind === "snapshot");
    const propPickups = pickups.filter((p) => p.kind === "property");

    const all: ResolvedMarker[] = [];

    let tagsDone = 0;
    for (const t of TAGS) {
      const sprayed = t.block20Index !== undefined ? Boolean(tagsSprayed[t.block20Index]) : false;
      if (sprayed) tagsDone++;
      all.push({
        key: `tag_${t.id}`,
        kind: "tag",
        id: t.id,
        label: `Gang Tag #${t.id}`,
        x: t.x,
        y: t.y,
        collected: sprayed,
        color: t.color ?? "#a855f7",
        block20Index: t.block20Index,
      });
    }

    let photosDone = 0;
    for (const p of PHOTOS) {
      const m = matchPickupCollected(p, phPickups);
      if (m.collected) photosDone++;
      all.push({
        key: `photo_${p.id}`,
        kind: "photo",
        id: p.id,
        label: `Snapshot #${p.id}`,
        x: p.x,
        y: p.y,
        z: m.z,
        collected: m.collected,
        color: "#38bdf8",
        pickupIndex: m.pickupIndex,
      });
    }

    let horseshoesDone = 0;
    for (const h of HORSESHOES) {
      const m = matchPickupCollected(h, hsPickups);
      if (m.collected) horseshoesDone++;
      all.push({
        key: `hs_${h.id}`,
        kind: "horseshoe",
        id: h.id,
        label: `Ferradura #${h.id}`,
        x: h.x,
        y: h.y,
        z: m.z,
        collected: m.collected,
        color: "#facc15",
        pickupIndex: m.pickupIndex,
      });
    }

    let oystersDone = 0;
    for (const o of OYSTERS) {
      const m = matchPickupCollected(o, oyPickups);
      if (m.collected) oystersDone++;
      all.push({
        key: `oy_${o.id}`,
        kind: "oyster",
        id: o.id,
        label: `Ostra #${o.id}`,
        x: o.x,
        y: o.y,
        z: m.z,
        collected: m.collected,
        color: "#f472b6",
        pickupIndex: m.pickupIndex,
      });
    }

    let propsOwned = 0;
    propPickups.forEach((p, idx) => {
      if (p.collected) propsOwned++;
      all.push({
        key: `prop_${p.index}`,
        kind: "property",
        id: idx + 1,
        label: p.collected ? `Casa Comprada #${idx + 1}` : `Casa à Venda #${idx + 1}`,
        x: p.x,
        y: p.y,
        z: p.z,
        collected: p.collected,
        color: p.collected ? "#22c55e" : "#ef4444",
        hudIcon: p.collected ? "radar_propertyg" : "radar_propertyr",
        pickupIndex: p.index,
      });
    });

    return {
      markers: all,
      counts: {
        tagsDone: Math.max(tagsDone, data.completion?.tags_count ?? 0),
        photosDone,
        horseshoesDone,
        oystersDone,
        propsOwned,
        propsTotal: propPickups.length,
      },
    };
  }, [data]);

  const visibleMarkers = useMemo(() => {
    return markers.filter((m) => {
      if (hideCollected && m.collected) return false;
      if (m.kind === "tag" && !showTags) return false;
      if (m.kind === "photo" && !showPhotos) return false;
      if (m.kind === "horseshoe" && !showHorseshoes) return false;
      if (m.kind === "oyster" && !showOysters) return false;
      if (m.kind === "property" && !showProperties) return false;
      return true;
    });
  }, [markers, hideCollected, showTags, showPhotos, showHorseshoes, showOysters, showProperties]);

  const totalProgress = Math.max(1, Math.round(data.stats.total_progress || 187));
  const progressMade = Math.round(data.stats.progress_made || 0);
  const progressPct = Math.min(100, Math.max(0, (progressMade / totalProgress) * 100));

  // Render an official hud.txd icon if loaded, otherwise a clean monogram pill
  const renderHudIcon = (iconKey: string, size = 20) => {
    const src = hudIcons[iconKey.toLowerCase()];
    if (src) {
      return (
        <img
          src={src}
          alt={iconKey}
          width={size}
          height={size}
          className="shrink-0 object-contain drop-shadow-[0_1px_2px_rgba(0,0,0,0.85)]"
          style={{ width: size, height: size, imageRendering: "auto" }}
          draggable={false}
        />
      );
    }
    return (
      <span
        className="shrink-0 rounded-full bg-zinc-800 border border-zinc-700 text-[9px] font-bold text-zinc-400 flex items-center justify-center uppercase"
        style={{ width: size, height: size }}
      >
        {iconKey.replace("radar_", "").slice(0, 2)}
      </span>
    );
  };

  // Use a native non-passive wheel listener so preventDefault() actually blocks page scrolling during zoom
  useEffect(() => {
    if (subMode !== "map") return;
    const el = mapBoxRef.current;
    if (!el) return;
    const onNativeWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
      setZoom((z) => Math.max(1, Math.min(8, z * factor)));
    };
    el.addEventListener("wheel", onNativeWheel, { passive: false });
    return () => {
      el.removeEventListener("wheel", onNativeWheel);
    };
  }, [subMode]);

  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    setDragging(true);
    dragStartRef.current = { mx: e.clientX, my: e.clientY, px: pan.x, py: pan.y };
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (!dragging || !dragStartRef.current) return;
    const dx = e.clientX - dragStartRef.current.mx;
    const dy = e.clientY - dragStartRef.current.my;
    setPan({ x: dragStartRef.current.px + dx, y: dragStartRef.current.py + dy });
  };

  const handleMouseUp = () => {
    setDragging(false);
    dragStartRef.current = null;
  };

  const centerOnCj = () => {
    const box = mapBoxRef.current;
    if (!box) return;
    const uv = worldToMapUv(data.pos_x, data.pos_y);
    const mapSize = Math.min(box.clientWidth, box.clientHeight);
    const targetZoom = Math.max(zoom, 2.5);
    setZoom(targetZoom);
    setPan({
      x: (0.5 - uv.u) * mapSize * targetZoom,
      y: (0.5 - uv.v) * mapSize * targetZoom,
    });
  };

  const cjUv = worldToMapUv(data.pos_x, data.pos_y);

  return (
    <div className="space-y-4">
      {/* Top Hero: 100% Progress Bar + Collectibles Summary + Mode Toggle */}
      <div className="bg-zinc-900/90 border border-zinc-800 rounded-xl p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-xl bg-amber-500/15 border border-amber-500/30 flex items-center justify-center text-amber-400">
              <Trophy className="w-5 h-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h3 className="text-sm font-bold text-zinc-100">
                  Guia de Completação 100% — GTA San Andreas
                </h3>
                <span className="text-[11px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                  {progressMade} / {totalProgress} ({progressPct.toFixed(1)}%)
                </span>
              </div>
              <p className="text-[11px] text-zinc-400">
                Sincronizado em tempo real com <span className="text-zinc-200 font-medium">{data.file_name}</span> ({data.save_name}) · Ícones oficiais de <code className="text-amber-300/90">models/hud.txd</code>
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1.5 bg-zinc-950 p-1 rounded-lg border border-zinc-800">
            <button
              onClick={() => setSubMode("checklist")}
              className={`px-3 py-1.5 rounded-md text-xs font-semibold flex items-center gap-1.5 transition ${
                subMode === "checklist"
                  ? "bg-amber-600 text-white shadow"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Trophy className="w-3.5 h-3.5" /> Checklist 100%
            </button>
            <button
              onClick={() => setSubMode("map")}
              className={`px-3 py-1.5 rounded-md text-xs font-semibold flex items-center gap-1.5 transition ${
                subMode === "map"
                  ? "bg-emerald-600 text-white shadow"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <MapIcon className="w-3.5 h-3.5" /> Mapa de Coletáveis (Radar Real)
            </button>
          </div>
        </div>

        {/* Main Progress Bar */}
        <div className="w-full h-3 bg-zinc-950 rounded-full overflow-hidden border border-zinc-800">
          <div
            className="h-full bg-gradient-to-r from-amber-500 via-emerald-500 to-cyan-400 transition-all duration-500"
            style={{ width: `${progressPct}%` }}
          />
        </div>

        {/* Quick Collectibles Counters */}
        <div className="grid grid-cols-2 sm:grid-cols-5 gap-2">
          <div className="bg-zinc-950/80 border border-zinc-800/80 rounded-lg px-3 py-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              {renderHudIcon("radar_spray", 18)}
              <span className="text-[11px] text-zinc-400">Gang Tags</span>
            </div>
            <span className={`text-xs font-mono font-bold ${counts.tagsDone >= 100 ? "text-emerald-400" : "text-purple-300"}`}>
              {counts.tagsDone}/100
            </span>
          </div>
          <div className="bg-zinc-950/80 border border-zinc-800/80 rounded-lg px-3 py-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              {renderHudIcon("radar_light", 18)}
              <span className="text-[11px] text-zinc-400">Snapshots</span>
            </div>
            <span className={`text-xs font-mono font-bold ${counts.photosDone >= 50 ? "text-emerald-400" : "text-sky-300"}`}>
              {counts.photosDone}/50
            </span>
          </div>
          <div className="bg-zinc-950/80 border border-zinc-800/80 rounded-lg px-3 py-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              {renderHudIcon("radar_cash", 18)}
              <span className="text-[11px] text-zinc-400">Ferraduras</span>
            </div>
            <span className={`text-xs font-mono font-bold ${counts.horseshoesDone >= 50 ? "text-emerald-400" : "text-amber-300"}`}>
              {counts.horseshoesDone}/50
            </span>
          </div>
          <div className="bg-zinc-950/80 border border-zinc-800/80 rounded-lg px-3 py-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              {renderHudIcon("radar_boatyard", 18)}
              <span className="text-[11px] text-zinc-400">Ostras</span>
            </div>
            <span className={`text-xs font-mono font-bold ${counts.oystersDone >= 50 ? "text-emerald-400" : "text-pink-300"}`}>
              {counts.oystersDone}/50
            </span>
          </div>
          <div className="bg-zinc-950/80 border border-zinc-800/80 rounded-lg px-3 py-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              {renderHudIcon("radar_propertyg", 18)}
              <span className="text-[11px] text-zinc-400">Propriedades</span>
            </div>
            <span className="text-xs font-mono font-bold text-emerald-300">
              {counts.propsOwned}/{counts.propsTotal}
            </span>
          </div>
        </div>
      </div>

      {/* MODE 1: CHECKLIST 100% */}
      {subMode === "checklist" && (
        <div className="space-y-3">
          {/* Filter Bar */}
          <div className="flex flex-wrap items-center gap-2 bg-zinc-900/70 border border-zinc-800 rounded-xl px-3 py-2">
            <div className="relative flex-1 min-w-[200px]">
              <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Filtrar missão, escola, corrida ou casa..."
                className="w-full bg-zinc-950 border border-zinc-800 rounded-lg pl-8 pr-3 py-1.5 text-xs text-zinc-200 focus:outline-none focus:border-amber-500/60"
              />
            </div>
            <div className="flex items-center gap-1">
              {(["all", "pending", "done"] as const).map((m) => (
                <button
                  key={m}
                  onClick={() => setFilterMode(m)}
                  className={`px-2.5 py-1 rounded-md text-[11px] font-medium transition ${
                    filterMode === m
                      ? "bg-amber-600/25 text-amber-300 border border-amber-500/40"
                      : "bg-zinc-950 text-zinc-400 border border-zinc-800 hover:text-zinc-200"
                  }`}
                >
                  {m === "all" ? "Todos" : m === "pending" ? "Pendentes" : "Concluídos"}
                </button>
              ))}
            </div>
            <button
              onClick={() => {
                const anyClosed = COMPLETION_CATEGORIES.some((c) => !openCats[c.id]);
                const next: Record<string, boolean> = {};
                COMPLETION_CATEGORIES.forEach((c) => (next[c.id] = anyClosed));
                setOpenCats(next);
              }}
              className="px-2.5 py-1 rounded-md text-[11px] bg-zinc-950 border border-zinc-800 text-zinc-400 hover:text-zinc-200"
            >
              {COMPLETION_CATEGORIES.some((c) => !openCats[c.id]) ? "Expandir tudo" : "Recolher tudo"}
            </button>
          </div>

          {/* Categories */}
          <div className="space-y-2.5">
            {COMPLETION_CATEGORIES.map((cat) => {
              const q = search.trim().toLowerCase();
              const evaluated = cat.items.map((item) => {
                const auto = item.check(data);
                const done = auto === null ? Boolean(manualChecks[item.id]) : auto;
                return { item, auto, done };
              });
              const catDoneCount = evaluated.filter((x) => x.done).length;
              const filtered = evaluated.filter(({ item, done }) => {
                if (filterMode === "done" && !done) return false;
                if (filterMode === "pending" && done) return false;
                if (q && !item.title.toLowerCase().includes(q) && !(item.giver ?? "").toLowerCase().includes(q)) {
                  return false;
                }
                return true;
              });
              if (q && filtered.length === 0) return null;

              const isOpen = q ? true : Boolean(openCats[cat.id]);
              const pct = cat.items.length > 0 ? (catDoneCount / cat.items.length) * 100 : 0;

              return (
                <div
                  key={cat.id}
                  className="bg-zinc-900/80 border border-zinc-800 rounded-xl overflow-hidden"
                >
                  <button
                    onClick={() => setOpenCats((p) => ({ ...p, [cat.id]: !p[cat.id] }))}
                    className="w-full px-3.5 py-2.5 flex items-center justify-between gap-3 hover:bg-zinc-800/40 transition"
                  >
                    <div className="flex items-center gap-2.5">
                      {isOpen ? (
                        <ChevronDown className="w-4 h-4 text-zinc-400" />
                      ) : (
                        <ChevronRight className="w-4 h-4 text-zinc-400" />
                      )}
                      {renderHudIcon(cat.icon, 22)}
                      <span className="text-xs font-bold text-zinc-100">{cat.title}</span>
                    </div>
                    <div className="flex items-center gap-3">
                      <div className="w-24 h-1.5 bg-zinc-950 rounded-full overflow-hidden hidden sm:block">
                        <div
                          className={`h-full transition-all ${
                            pct >= 100 ? "bg-emerald-400" : "bg-amber-500"
                          }`}
                          style={{ width: `${pct}%` }}
                        />
                      </div>
                      <span
                        className={`text-[11px] font-mono font-semibold px-2 py-0.5 rounded-full ${
                          catDoneCount === cat.items.length
                            ? "bg-emerald-500/20 text-emerald-300"
                            : "bg-zinc-950 text-zinc-400"
                        }`}
                      >
                        {catDoneCount} / {cat.items.length}
                      </span>
                    </div>
                  </button>

                  {isOpen && (
                    <div className="border-t border-zinc-800/80 grid grid-cols-1 md:grid-cols-2 gap-1.5 p-2.5 bg-zinc-950/40">
                      {filtered.map(({ item, auto, done }) => (
                        <div
                          key={item.id}
                          onClick={() => {
                            if (auto === null) toggleManualCheck(item.id);
                          }}
                          className={`flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg border transition ${
                            done
                              ? "bg-emerald-950/25 border-emerald-800/40 text-zinc-200"
                              : "bg-zinc-900/60 border-zinc-800/70 text-zinc-300"
                          } ${auto === null ? "cursor-pointer hover:border-amber-500/40" : ""}`}
                          title={
                            auto === null
                              ? "Clique para marcar/desmarcar manualmente (flag não exposta no bloco padrão)"
                              : "Detectado automaticamente no savegame"
                          }
                        >
                          {done ? (
                            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                          ) : (
                            <Circle className="w-4 h-4 text-zinc-600 shrink-0" />
                          )}
                          {renderHudIcon(item.icon, 20)}
                          <div className="min-w-0 flex-1">
                            <div
                              className={`text-xs font-medium truncate ${
                                done ? "line-through text-zinc-400" : "text-zinc-100"
                              }`}
                            >
                              {item.title}
                            </div>
                            {item.giver && (
                              <div className="text-[10px] text-zinc-500 truncate">{item.giver}</div>
                            )}
                          </div>
                          {auto === null && (
                            <span className="text-[9px] uppercase tracking-wider px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-400">
                              Manual
                            </span>
                          )}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* MODE 2: INTERACTIVE COLLECTIBLES RADAR MAP (radar00..radar143 chunks!) */}
      {subMode === "map" && (
        <div className="bg-zinc-900/90 border border-zinc-800 rounded-xl overflow-hidden flex flex-col">
          {/* Map Controls Toolbar */}
          <div className="p-2.5 border-b border-zinc-800 flex flex-wrap items-center justify-between gap-2 bg-zinc-950/60">
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                onClick={() => setShowTags((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1.5 ${
                  showTags
                    ? "bg-purple-500/20 border-purple-500/50 text-purple-200"
                    : "bg-zinc-900 border-zinc-800 text-zinc-500"
                }`}
              >
                <span className="w-2.5 h-2.5 rounded-full bg-purple-400" />
                Tags ({counts.tagsDone}/100)
              </button>
              <button
                onClick={() => setShowPhotos((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1.5 ${
                  showPhotos
                    ? "bg-sky-500/20 border-sky-500/50 text-sky-200"
                    : "bg-zinc-900 border-zinc-800 text-zinc-500"
                }`}
              >
                <span className="w-2.5 h-2.5 rounded-full bg-sky-400" />
                Fotos ({counts.photosDone}/50)
              </button>
              <button
                onClick={() => setShowHorseshoes((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1.5 ${
                  showHorseshoes
                    ? "bg-amber-500/20 border-amber-500/50 text-amber-200"
                    : "bg-zinc-900 border-zinc-800 text-zinc-500"
                }`}
              >
                <span className="w-2.5 h-2.5 rounded-full bg-amber-400" />
                Ferraduras ({counts.horseshoesDone}/50)
              </button>
              <button
                onClick={() => setShowOysters((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1.5 ${
                  showOysters
                    ? "bg-pink-500/20 border-pink-500/50 text-pink-200"
                    : "bg-zinc-900 border-zinc-800 text-zinc-500"
                }`}
              >
                <span className="w-2.5 h-2.5 rounded-full bg-pink-400" />
                Ostras ({counts.oystersDone}/50)
              </button>
              <button
                onClick={() => setShowProperties((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1.5 ${
                  showProperties
                    ? "bg-emerald-500/20 border-emerald-500/50 text-emerald-200"
                    : "bg-zinc-900 border-zinc-800 text-zinc-500"
                }`}
              >
                {renderHudIcon("radar_propertyg", 14)}
                Casas ({counts.propsOwned}/{counts.propsTotal})
              </button>
              <button
                onClick={() => setHideCollected((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1.5 ${
                  hideCollected
                    ? "bg-amber-600 text-white border-amber-500"
                    : "bg-zinc-900 border-zinc-800 text-zinc-300 hover:border-zinc-700"
                }`}
              >
                {hideCollected ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                {hideCollected ? "Mostrando só pendentes" : "Ocultar coletados"}
              </button>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              {/* Radar Source Switcher: Official gta3.img vs ModLoader */}
              <div className="flex items-center rounded-lg border border-zinc-800 bg-zinc-900 p-0.5 text-[11px]">
                <button
                  type="button"
                  onClick={() => setRadarSourceMode("official")}
                  className={`px-2 py-0.5 rounded-md font-semibold transition ${
                    radarSourceMode === "official"
                      ? "bg-amber-500 text-zinc-950"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                  title="Usar os 144 chunks oficiais do radar direto de models/gta3.img"
                >
                  Radar Oficial
                </button>
                <button
                  type="button"
                  disabled={!radarSources?.has_modloader_radar}
                  onClick={() => setRadarSourceMode("modloader")}
                  className={`px-2 py-0.5 rounded-md font-semibold transition disabled:opacity-40 disabled:cursor-not-allowed ${
                    radarSourceMode === "modloader"
                      ? "bg-purple-500 text-white"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                  title={
                    radarSources?.has_modloader_radar
                      ? `Usar mapa do ModLoader (${radarSources.modloader_tile_count} chunks encontrados)`
                      : "Nenhum chunk radar*.txd encontrado na pasta modloader/"
                  }
                >
                  ModLoader{radarSources?.has_modloader_radar ? ` (${radarSources.modloader_tile_count})` : ""}
                </button>
              </div>

              <button
                onClick={() => setTeleportMode((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1.5 ${
                  teleportMode
                    ? "bg-red-600 text-white border-red-400 shadow"
                    : "bg-zinc-900 border-zinc-700 text-zinc-200 hover:bg-zinc-800"
                }`}
                title="Ativar modo teleporte: clique em qualquer lugar do mapa para colocar a bolinha vermelha e mover o CJ"
              >
                <MapPin className="w-3.5 h-3.5" />
                {teleportMode ? "Clique no mapa p/ Teleportar..." : "Teleportar CJ"}
              </button>
              <button
                onClick={centerOnCj}
                className="px-2.5 py-1 rounded-lg text-[11px] bg-zinc-900 border border-zinc-700 text-zinc-200 hover:bg-zinc-800 flex items-center gap-1"
                title="Centralizar mapa na posição atual do CJ"
              >
                <Compass className="w-3.5 h-3.5 text-amber-400" /> CJ
              </button>
              <button
                onClick={() => setZoom((z) => Math.max(1, z / 1.3))}
                className="p-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-zinc-300 hover:bg-zinc-800"
                title="Diminuir zoom"
              >
                <Minus className="w-3.5 h-3.5" />
              </button>
              <span className="text-[11px] font-mono text-zinc-400 w-11 text-center">
                {Math.round(zoom * 100)}%
              </span>
              <button
                onClick={() => setZoom((z) => Math.min(8, z * 1.3))}
                className="p-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-zinc-300 hover:bg-zinc-800"
                title="Aumentar zoom"
              >
                <Plus className="w-3.5 h-3.5" />
              </button>
              <button
                onClick={() => {
                  setZoom(1.25);
                  setPan({ x: 0, y: 0 });
                }}
                className="p-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-zinc-300 hover:bg-zinc-800"
                title="Resetar visualização"
              >
                <RotateCcw className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          {/* Interactive Map Canvas Viewport */}
          <div
            ref={mapBoxRef}
            onMouseDown={(e) => {
              if (teleportMode) return;
              handleMouseDown(e);
            }}
            onMouseMove={handleMouseMove}
            onMouseUp={handleMouseUp}
            onMouseLeave={handleMouseUp}
            className={`relative h-[620px] bg-[#46688a] overflow-hidden overscroll-contain select-none flex items-center justify-center ${
              teleportMode ? "cursor-crosshair" : dragging ? "cursor-grabbing" : "cursor-grab"
            }`}
          >
            {radarLoading && (
              <div className="flex flex-col items-center gap-2 text-white/90 bg-zinc-950/80 px-5 py-4 rounded-xl border border-zinc-700 z-20">
                <Loader2 className="w-6 h-6 animate-spin text-amber-400" />
                <div className="text-xs font-semibold">
                  Montando 144 chunks do radar (radar00..radar143.txd)...
                </div>
              </div>
            )}

            {radarError && (
              <div className="max-w-md text-center bg-zinc-950/90 border border-red-500/40 rounded-xl p-4 z-20 space-y-1.5">
                <div className="text-xs font-bold text-red-400">
                  Não foi possível carregar os chunks de radar do jogo
                </div>
                <div className="text-[11px] text-zinc-400">{radarError}</div>
                <div className="text-[11px] text-zinc-500">
                  Abra a pasta do GTA San Andreas no topo do GTA Studio para montar o mapa oficial de <code className="text-zinc-300">models/gta3.img</code>.
                </div>
              </div>
            )}

            {radarUrl && (
              <div
                ref={mapImgWrapRef}
                onClick={(e) => {
                  if (!teleportMode || !mapImgWrapRef.current) return;
                  const rect = mapImgWrapRef.current.getBoundingClientRect();
                  const u = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
                  const v = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
                  const gx = Number((u * 6000 - 3000).toFixed(1));
                  const gy = Number((3000 - v * 6000).toFixed(1));
                  setTeleportPin({ x: gx, y: gy });
                  onTeleportCj(gx, gy);
                  setTeleportMode(false);
                }}
                className="relative"
                style={{
                  width: 600,
                  height: 600,
                  transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                  transformOrigin: "center center",
                }}
              >
                <img
                  src={radarUrl}
                  alt="Mapa Oficial do Radar GTA SA (12x12 chunks)"
                  className="w-full h-full object-contain pointer-events-none select-none shadow-2xl"
                  draggable={false}
                />

                {/* Collectible & Property Markers — click directly to toggle collected/owned (dimmed when collected, just like gta-sa-100-tracker!) */}
                {visibleMarkers.map((m) => {
                  const uv = worldToMapUv(m.x, m.y);
                  const invScale = 1 / Math.sqrt(zoom);
                  return (
                    <button
                      key={m.key}
                      type="button"
                      onClick={(e) => {
                        if (teleportMode) return;
                        e.stopPropagation();
                        if (m.kind === "tag" && m.block20Index !== undefined) {
                          onToggleTag(m.block20Index);
                        } else if (m.pickupIndex !== undefined) {
                          onTogglePickup(m.pickupIndex);
                        }
                      }}
                      title={
                        m.kind === "property"
                          ? `${m.label} — Clique para alternar Comprada / À Venda (X:${m.x.toFixed(0)} Y:${m.y.toFixed(0)})`
                          : `${m.label} (${m.collected ? "Coletado" : "Pendente"}) — Clique para marcar/desmarcar (X:${m.x.toFixed(0)} Y:${m.y.toFixed(0)})`
                      }
                      className={`absolute -translate-x-1/2 -translate-y-1/2 transition-all focus:outline-none ${
                        teleportMode ? "pointer-events-none" : "hover:scale-125 cursor-pointer"
                      }`}
                      style={{
                        left: `${uv.u * 100}%`,
                        top: `${uv.v * 100}%`,
                        transform: `translate(-50%, -50%) scale(${invScale})`,
                        zIndex: m.collected ? 5 : 18,
                      }}
                    >
                      {m.hudIcon && hudIcons[m.hudIcon] ? (
                        <img
                          src={hudIcons[m.hudIcon]}
                          alt={m.label}
                          className={`w-4 h-4 object-contain drop-shadow transition-opacity ${
                            m.collected ? "opacity-100" : "opacity-75 hover:opacity-100"
                          }`}
                          draggable={false}
                        />
                      ) : (
                        <span
                          className={`block rounded-full border shadow-sm transition-all ${
                            m.collected
                              ? "w-2 h-2 border-white/40 opacity-30 grayscale"
                              : "w-3 h-3 border-black/90 ring-1 ring-white/50 opacity-100"
                          }`}
                          style={{
                            backgroundColor: m.color,
                          }}
                        />
                      )}
                    </button>
                  );
                })}

                {/* Teleport Red Target Pin (official radar_waypoint from hud.txd!) */}
                {teleportPin && (() => {
                  const pUv = worldToMapUv(teleportPin.x, teleportPin.y);
                  return (
                    <div
                      className="absolute -translate-x-1/2 -translate-y-1/2 pointer-events-none"
                      style={{
                        left: `${pUv.u * 100}%`,
                        top: `${pUv.v * 100}%`,
                        transform: `translate(-50%, -50%) scale(${1 / Math.sqrt(zoom)})`,
                        zIndex: 45,
                      }}
                      title={`Destino do Teleporte: X=${teleportPin.x}, Y=${teleportPin.y}`}
                    >
                      {hudIcons["radar_waypoint"] ? (
                        <img
                          src={hudIcons["radar_waypoint"]}
                          alt="Destino Teleporte"
                          className="w-6 h-6 object-contain drop-shadow-[0_0_6px_rgba(239,68,68,0.95)]"
                          draggable={false}
                        />
                      ) : (
                        <span className="w-4 h-4 rounded-full bg-red-600 border-2 border-white block shadow-lg" />
                      )}
                    </div>
                  );
                })()}

                {/* CJ Current Position Marker */}
                <div
                  className="absolute -translate-x-1/2 -translate-y-1/2 pointer-events-none"
                  style={{
                    left: `${cjUv.u * 100}%`,
                    top: `${cjUv.v * 100}%`,
                    transform: `translate(-50%, -50%) scale(${1 / Math.sqrt(zoom)})`,
                    zIndex: 40,
                  }}
                  title={`CJ está aqui: X=${data.pos_x.toFixed(1)}, Y=${data.pos_y.toFixed(1)}`}
                >
                  {hudIcons["radar_cj"] ? (
                    <img
                      src={hudIcons["radar_cj"]}
                      alt="CJ"
                      className="w-6 h-6 object-contain drop-shadow-[0_0_6px_rgba(255,255,255,0.9)]"
                      draggable={false}
                    />
                  ) : (
                    <span className="w-4 h-4 rounded-full bg-amber-400 border-2 border-black block" />
                  )}
                </div>
              </div>
            )}

            {/* Legend Badge */}
            <div className="absolute top-3 right-3 z-30 bg-zinc-950/85 border border-zinc-800 rounded-lg px-2.5 py-1.5 text-[10px] text-zinc-400">
              {teleportMode
                ? "🎯 Clique em qualquer ponto do mapa para colocar a bolinha vermelha e teleportar o CJ"
                : "Clique em coletáveis/casas p/ marcar · Role p/ zoom · Arraste p/ mover"}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
