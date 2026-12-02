import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Crosshair,
  Eye,
  EyeOff,
  Loader2,
  Minus,
  Paintbrush,
  Plus,
  RotateCcw,
  Search,
  SquarePlus,
  Swords,
  Trash2,
} from "lucide-react";
import {
  loadRadarMapUrl,
  savegameApi,
  type RadarSourcesInfo,
  type SaveGameData,
  type SaveGangZone,
} from "../api/savegameApi";

interface SaveGangZonesViewProps {
  data: SaveGameData;
  onUpdateZones: (nextZones: SaveGangZone[]) => void;
  notify: (kind: "ok" | "err", msg: string) => void;
}

export interface GangDef {
  id: number;
  name: string;
  shortName: string;
  color: string;
  bgClass: string;
}

export const GANG_DEFS: GangDef[] = [
  { id: 1, name: "Grove Street Families", shortName: "Grove", color: "#22c55e", bgClass: "bg-emerald-500" },
  { id: 0, name: "Ballas", shortName: "Ballas", color: "#a855f7", bgClass: "bg-purple-500" },
  { id: 2, name: "Los Santos Vagos", shortName: "Vagos", color: "#eab308", bgClass: "bg-yellow-500" },
  { id: 7, name: "Varrios Los Aztecas", shortName: "Aztecas", color: "#38bdf8", bgClass: "bg-sky-400" },
  { id: 3, name: "San Fierro Rifa", shortName: "SF Rifa", color: "#06b6d4", bgClass: "bg-cyan-500" },
  { id: 6, name: "Mountain Cloud Triads", shortName: "Triads", color: "#ef4444", bgClass: "bg-red-500" },
  { id: 4, name: "Da Nang Boys", shortName: "Da Nang", color: "#94a3b8", bgClass: "bg-slate-400" },
  { id: 5, name: "Mafia (Leone)", shortName: "Mafia", color: "#64748b", bgClass: "bg-slate-600" },
  { id: 8, name: "Gang 9 (Extra)", shortName: "Gang 9", color: "#f97316", bgClass: "bg-orange-500" },
  { id: 9, name: "Gang 10 (Extra)", shortName: "Gang 10", color: "#ec4899", bgClass: "bg-pink-500" },
];

const GANG_BY_ID = new Map<number, GangDef>(GANG_DEFS.map((g) => [g.id, g]));

function getDominantGang(dens: number[]): { gangId: number | null; strength: number; total: number } {
  let bestId: number | null = null;
  let bestVal = 0;
  let total = 0;
  for (let i = 0; i < 10; i++) {
    const v = dens[i] ?? 0;
    total += v;
    if (v > bestVal) {
      bestVal = v;
      bestId = i;
    }
  }
  return { gangId: bestId, strength: bestVal, total };
}

function worldToMapPct(x: number, y: number): { left: number; top: number } {
  return {
    left: Math.max(0, Math.min(100, ((x + 3000) / 6000) * 100)),
    top: Math.max(0, Math.min(100, ((3000 - y) / 6000) * 100)),
  };
}

export const SaveGangZonesView: React.FC<SaveGangZonesViewProps> = ({
  data,
  onUpdateZones,
  notify,
}) => {
  const zones = data.gang_zones ?? [];

  // Radar map state
  const [radarSources, setRadarSources] = useState<RadarSourcesInfo | null>(null);
  const [radarSourceMode, setRadarSourceMode] = useState<"modloader" | "official">("modloader");
  const [radarUrl, setRadarUrl] = useState<string | null>(null);
  const [radarLoading, setRadarLoading] = useState(false);

  // Map pan/zoom (default centered on Los Santos!)
  const [zoom, setZoom] = useState(2.35);
  const [pan, setPan] = useState({ x: -380, y: -330 });
  const [dragging, setDragging] = useState(false);
  const dragStartRef = useRef<{ mx: number; my: number; px: number; py: number } | null>(null);
  const mapBoxRef = useRef<HTMLDivElement | null>(null);
  const mapCanvasRef = useRef<HTMLDivElement | null>(null);

  // Interaction mode: Paint existing, Draw/Create new territory anywhere, or Inspect/Edit sliders
  const [toolMode, setToolMode] = useState<"paint" | "create" | "inspect">("paint");
  const [brushGangId, setBrushGangId] = useState<number>(1); // 1 = Grove Street, -1 = Clear/Neutral
  const [brushStrength, setBrushStrength] = useState<number>(40);
  const [showAllZones, setShowAllZones] = useState<boolean>(true);
  const [selectedZoneIdx, setSelectedZoneIdx] = useState<number | null>(null);
  const [zoneSearch, setZoneSearch] = useState("");
  const [drawDraft, setDrawDraft] = useState<{
    x1: number;
    y1: number;
    x2: number;
    y2: number;
  } | null>(null);
  const drawOriginRef = useRef<{ x: number; y: number } | null>(null);

  useEffect(() => {
    let alive = true;
    savegameApi
      .getRadarSources()
      .then((info) => {
        if (!alive) return;
        setRadarSources(info);
        if (!info.has_modloader_radar) setRadarSourceMode("official");
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    let alive = true;
    setRadarLoading(true);
    loadRadarMapUrl(radarSourceMode === "modloader")
      .then((url) => {
        if (alive) {
          setRadarUrl(url);
          setRadarLoading(false);
        }
      })
      .catch(() => {
        if (alive) setRadarLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [radarSourceMode]);

  // Native non-passive wheel zoom (blocks page scroll!)
  useEffect(() => {
    const el = mapBoxRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
      setZoom((z) => Math.max(1, Math.min(8, z * factor)));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  // Scoreboard per gang
  const gangCounts = useMemo(() => {
    const counts = new Map<number, number>();
    for (const z of zones) {
      const dom = getDominantGang(z.gang_density);
      if (dom.gangId !== null && dom.strength > 0) {
        counts.set(dom.gangId, (counts.get(dom.gangId) ?? 0) + 1);
      }
    }
    return counts;
  }, [zones]);

  const visibleZones = useMemo(() => {
    return zones.filter((z) => {
      if (showAllZones) return true;
      const dom = getDominantGang(z.gang_density);
      return dom.total > 0 || z.zone_index === selectedZoneIdx;
    });
  }, [zones, showAllZones, selectedZoneIdx]);

  const filteredListZones = useMemo(() => {
    const q = zoneSearch.trim().toLowerCase();
    return zones.filter((z) => {
      if (!showAllZones && !q) {
        if (getDominantGang(z.gang_density).total === 0) return false;
      }
      if (!q) return true;
      return z.name.toLowerCase().includes(q) || z.label.toLowerCase().includes(q);
    });
  }, [zones, zoneSearch, showAllZones]);

  const selectedZone = useMemo(
    () => zones.find((z) => z.zone_index === selectedZoneIdx) ?? null,
    [zones, selectedZoneIdx]
  );

  const clientToWorld = (clientX: number, clientY: number): { x: number; y: number } | null => {
    const el = mapCanvasRef.current;
    if (!el) return null;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const pctX = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    const pctY = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
    return {
      x: Math.max(-3000, Math.min(3000, Math.round(pctX * 6000 - 3000))),
      y: Math.max(-3000, Math.min(3000, Math.round(3000 - pctY * 6000))),
    };
  };

  const paintZone = (zone: SaveGangZone, gangId: number, strength: number) => {
    const nextDens = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    const hasGang = gangId >= 0 && gangId < 10 && strength > 0;
    if (hasGang) {
      nextDens[gangId] = Math.max(0, Math.min(255, strength));
    }
    // Note: multiple sub-zones can share the same `info_index`, so update by info_index!
    // Bit 0x20 enables colored gang territory display on the in-game GTA SA radar.
    const next = zones.map((z) =>
      z.info_index === zone.info_index
        ? { ...z, gang_density: nextDens, flags: hasGang ? z.flags | 0x20 : z.flags & ~0x20 }
        : z
    );
    onUpdateZones(next);
  };

  const createTerritoryAtRect = (rawX1: number, rawY1: number, rawX2: number, rawY2: number) => {
    let x1 = Math.min(rawX1, rawX2);
    let x2 = Math.max(rawX1, rawX2);
    let y1 = Math.min(rawY1, rawY2);
    let y2 = Math.max(rawY1, rawY2);
    if (x2 - x1 < 25 || y2 - y1 < 25) {
      const cx = Math.round((x1 + x2) / 2);
      const cy = Math.round((y1 + y2) / 2);
      x1 = Math.max(-3000, cx - 100);
      x2 = Math.min(3000, cx + 100);
      y1 = Math.max(-3000, cy - 100);
      y2 = Math.min(3000, cy + 100);
    }

    // Count how many zones share each info_index so we pick a unique neutral slot
    const infoUsage = new Map<number, number>();
    for (const z of zones) {
      infoUsage.set(z.info_index, (infoUsage.get(z.info_index) ?? 0) + 1);
    }

    const neutralCandidates = zones
      .filter((z) => getDominantGang(z.gang_density).total === 0)
      .sort((a, b) => {
        const ua = (infoUsage.get(a.info_index) ?? 99) === 1 ? 0 : 1;
        const ub = (infoUsage.get(b.info_index) ?? 99) === 1 ? 0 : 1;
        if (ua !== ub) return ua - ub;
        const areaA = Math.abs((a.x2 - a.x1) * (a.y2 - a.y1));
        const areaB = Math.abs((b.x2 - b.x1) * (b.y2 - b.y1));
        return areaA - areaB;
      });

    const slot = neutralCandidates[0];
    if (!slot) {
      notify(
        "err",
        "Todas as 378 zonas do Bloco 10 já possuem gangues! Limpe uma zona neutra primeiro (Borracha)."
      );
      return;
    }

    const targetGang = brushGangId >= 0 && brushGangId < 10 ? brushGangId : 1;
    const nextDens = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    nextDens[targetGang] = Math.max(5, Math.min(255, brushStrength));

    const existingCustomCount = zones.filter((z) => z.name.startsWith("CUST")).length;
    const newName = `CUST${String(existingCustomCount + 1).padStart(2, "0")}`;

    const next = zones.map((z) =>
      z.zone_index === slot.zone_index
        ? {
            ...z,
            name: newName,
            label: newName,
            x1,
            y1,
            x2,
            y2,
            gang_density: nextDens,
            flags: (z.flags & 0x1f) | 0x20,
          }
        : z
    );

    onUpdateZones(next);
    setSelectedZoneIdx(slot.zone_index);
    const gangName = GANG_BY_ID.get(targetGang)?.shortName ?? "Gangue";
    notify(
      "ok",
      `Novo território "${newName}" (${gangName}, força ${brushStrength}) criado em (${x1}, ${y1}) → (${x2}, ${y2})! Clique em "Salvar Savegame" para gravar.`
    );
  };

  const updateZoneMeta = (
    zone: SaveGangZone,
    patch: Partial<
      Pick<SaveGangZone, "name" | "label" | "x1" | "y1" | "x2" | "y2" | "flags" | "drug_dealer_counter">
    >
  ) => {
    const next = zones.map((z) => {
      if (z.zone_index === zone.zone_index) {
        return { ...z, ...patch };
      }
      if (z.info_index === zone.info_index) {
        const shared: Partial<SaveGangZone> = {};
        if (patch.flags !== undefined) shared.flags = patch.flags;
        if (patch.drug_dealer_counter !== undefined)
          shared.drug_dealer_counter = patch.drug_dealer_counter;
        if (Object.keys(shared).length > 0) return { ...z, ...shared };
      }
      return z;
    });
    onUpdateZones(next);
  };

  const updateSingleGangDensity = (zone: SaveGangZone, gangId: number, val: number) => {
    const clamped = Math.max(0, Math.min(255, val));
    const next = zones.map((z) => {
      if (z.info_index !== zone.info_index) return z;
      const nextDens = [...z.gang_density];
      while (nextDens.length < 10) nextDens.push(0);
      nextDens[gangId] = clamped;
      const hasAny = nextDens.some((d) => d > 0);
      return { ...z, gang_density: nextDens, flags: hasAny ? z.flags | 0x20 : z.flags & ~0x20 };
    });
    onUpdateZones(next);
  };

  const conquerAllLosSantosForGrove = () => {
    let changed = 0;
    const next = zones.map((z) => {
      const dom = getDominantGang(z.gang_density);
      // Los Santos gang war zones: Ballas (0), Grove (1), Vagos (2)
      const isLsGangZone =
        dom.gangId === 0 || dom.gangId === 1 || dom.gangId === 2;
      if (!isLsGangZone) return z;
      changed++;
      const nextDens = [0, 40, 0, 0, 0, 0, 0, 0, 0, 0];
      return { ...z, gang_density: nextDens };
    });
    onUpdateZones(next);
    notify(
      "ok",
      `${changed} territórios de Los Santos conquistados pela Grove Street (força 40)! Clique em "Salvar Savegame" para gravar.`
    );
  };

  const focusLosSantos = () => {
    setZoom(2.35);
    setPan({ x: -380, y: -330 });
  };

  const focusFullMap = () => {
    setZoom(1.1);
    setPan({ x: 0, y: 0 });
  };

  if (zones.length === 0) {
    return (
      <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-6 text-center text-xs text-zinc-400">
        Nenhuma zona de território encontrada no Bloco 10 deste savegame.
      </div>
    );
  }

  return (
    <div className="space-y-3">
      {/* Top Scoreboard + Quick Actions */}
      <div className="rounded-xl border border-zinc-800 bg-zinc-900/80 p-3.5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2.5">
            <div className="w-9 h-9 rounded-lg bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center text-emerald-400">
              <Swords className="w-4 h-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-zinc-100">
                Guerras de Gangues & Territórios (Bloco 10 — TheZones)
              </h3>
              <p className="text-[11px] text-zinc-400">
                {zones.length} zonas carregadas do save · Clique nos territórios no mapa para pintar ou ajustar a força/densidade de cada gangue
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={conquerAllLosSantosForGrove}
              className="px-3 py-1.5 rounded-lg bg-emerald-600/20 border border-emerald-500/40 text-emerald-200 hover:bg-emerald-600/30 text-xs font-semibold transition"
            >
              🟢 Conquistar 100% Los Santos (Grove)
            </button>
            <button
              type="button"
              onClick={() => {
                onUpdateZones(zones.map((z) => ({ ...z, flags: z.flags | 0x40 })));
                notify("ok", "Flag Sem Polícia (bNoCops) ativada em todas as zonas de San Andreas!");
              }}
              className="px-2.5 py-1.5 rounded-lg bg-sky-600/20 border border-sky-500/40 text-sky-200 hover:bg-sky-600/30 text-xs font-semibold transition"
            >
              🚫 Sem Polícia (Todo Mapa)
            </button>
          </div>
        </div>

        {/* Live Gang Territory Scoreboard */}
        <div className="flex flex-wrap gap-1.5">
          {GANG_DEFS.slice(0, 8).map((g) => {
            const count = gangCounts.get(g.id) ?? 0;
            return (
              <div
                key={g.id}
                className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950/80 px-2.5 py-1 text-[11px]"
              >
                <span
                  className="w-2.5 h-2.5 rounded-sm shrink-0"
                  style={{ backgroundColor: g.color }}
                />
                <span className="text-zinc-300 font-medium">{g.shortName}</span>
                <span className="font-mono font-bold text-zinc-100">{count}</span>
              </div>
            );
          })}
        </div>
      </div>

      {/* Main Split: Interactive Map (Left) + Brush / Zone Inspector (Right) */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-3">
        {/* LEFT: Interactive Territory Map */}
        <div className="xl:col-span-8 rounded-xl border border-zinc-800 bg-zinc-900/90 overflow-hidden flex flex-col">
          {/* Map Toolbar */}
          <div className="p-2 border-b border-zinc-800 bg-zinc-950/70 flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-1.5">
              {/* Mode Switcher */}
              <div className="flex items-center rounded-lg border border-zinc-800 bg-zinc-900 p-0.5 text-[11px]">
                <button
                  type="button"
                  onClick={() => setToolMode("paint")}
                  className={`px-2.5 py-1 rounded-md font-semibold flex items-center gap-1 transition ${
                    toolMode === "paint"
                      ? "bg-amber-500 text-zinc-950"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  <Paintbrush className="w-3 h-3" /> Pintar Gangue
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setToolMode("create");
                    setShowAllZones(true);
                  }}
                  className={`px-2.5 py-1 rounded-md font-semibold flex items-center gap-1 transition ${
                    toolMode === "create"
                      ? "bg-emerald-500 text-zinc-950"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  <SquarePlus className="w-3 h-3" /> Criar Território
                </button>
                <button
                  type="button"
                  onClick={() => setToolMode("inspect")}
                  className={`px-2.5 py-1 rounded-md font-semibold flex items-center gap-1 transition ${
                    toolMode === "inspect"
                      ? "bg-sky-500 text-zinc-950"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  <Crosshair className="w-3 h-3" /> Inspecionar
                </button>
              </div>

              <button
                type="button"
                onClick={() => setShowAllZones((v) => !v)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1 ${
                  showAllZones
                    ? "bg-purple-500/20 border-purple-500/50 text-purple-200"
                    : "bg-zinc-900 border-zinc-800 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {showAllZones ? <Eye className="w-3.5 h-3.5" /> : <EyeOff className="w-3.5 h-3.5" />}
                {showAllZones ? `Todas (${zones.length})` : "Só c/ Gangues"}
              </button>

              {/* Radar Official vs ModLoader */}
              <div className="flex items-center rounded-lg border border-zinc-800 bg-zinc-900 p-0.5 text-[10px]">
                <button
                  type="button"
                  onClick={() => setRadarSourceMode("official")}
                  className={`px-2 py-0.5 rounded font-semibold ${
                    radarSourceMode === "official"
                      ? "bg-amber-500 text-zinc-950"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  Oficial
                </button>
                <button
                  type="button"
                  disabled={!radarSources?.has_modloader_radar}
                  onClick={() => setRadarSourceMode("modloader")}
                  className={`px-2 py-0.5 rounded font-semibold disabled:opacity-40 ${
                    radarSourceMode === "modloader"
                      ? "bg-purple-500 text-white"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  ModLoader
                </button>
              </div>
            </div>

            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={focusLosSantos}
                className="px-2 py-1 rounded bg-zinc-900 border border-zinc-700 text-[10px] font-semibold text-amber-300 hover:bg-zinc-800"
              >
                Los Santos
              </button>
              <button
                type="button"
                onClick={focusFullMap}
                className="px-2 py-1 rounded bg-zinc-900 border border-zinc-800 text-[10px] text-zinc-300 hover:bg-zinc-800"
              >
                Mapa Todo
              </button>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.max(1, z / 1.25))}
                className="p-1 rounded bg-zinc-900 border border-zinc-800 text-zinc-300 hover:bg-zinc-800"
              >
                <Minus className="w-3.5 h-3.5" />
              </button>
              <span className="text-[10px] font-mono text-zinc-400 w-10 text-center">
                {Math.round(zoom * 100)}%
              </span>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.min(8, z * 1.25))}
                className="p-1 rounded bg-zinc-900 border border-zinc-800 text-zinc-300 hover:bg-zinc-800"
              >
                <Plus className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={focusLosSantos}
                className="p-1 rounded bg-zinc-900 border border-zinc-800 text-zinc-300 hover:bg-zinc-800"
                title="Resetar câmera"
              >
                <RotateCcw className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          {/* Interactive Map Viewport */}
          <div
            ref={mapBoxRef}
            onMouseDown={(e) => {
              if (e.button !== 0) return;
              if (toolMode === "create") {
                const pt = clientToWorld(e.clientX, e.clientY);
                if (pt) {
                  drawOriginRef.current = pt;
                  setDrawDraft({ x1: pt.x, y1: pt.y, x2: pt.x, y2: pt.y });
                }
                return;
              }
              setDragging(true);
              dragStartRef.current = { mx: e.clientX, my: e.clientY, px: pan.x, py: pan.y };
            }}
            onMouseMove={(e) => {
              if (toolMode === "create" && drawOriginRef.current) {
                const pt = clientToWorld(e.clientX, e.clientY);
                if (pt) {
                  setDrawDraft({
                    x1: drawOriginRef.current.x,
                    y1: drawOriginRef.current.y,
                    x2: pt.x,
                    y2: pt.y,
                  });
                }
                return;
              }
              if (!dragging || !dragStartRef.current) return;
              setPan({
                x: dragStartRef.current.px + (e.clientX - dragStartRef.current.mx),
                y: dragStartRef.current.py + (e.clientY - dragStartRef.current.my),
              });
            }}
            onMouseUp={() => {
              if (toolMode === "create" && drawOriginRef.current && drawDraft) {
                createTerritoryAtRect(drawDraft.x1, drawDraft.y1, drawDraft.x2, drawDraft.y2);
                drawOriginRef.current = null;
                setDrawDraft(null);
                return;
              }
              setDragging(false);
              dragStartRef.current = null;
            }}
            onMouseLeave={() => {
              drawOriginRef.current = null;
              setDrawDraft(null);
              setDragging(false);
              dragStartRef.current = null;
            }}
            className={`relative h-[580px] bg-[#46688a] overflow-hidden overscroll-contain select-none flex items-center justify-center ${
              toolMode === "create"
                ? "cursor-crosshair"
                : dragging
                  ? "cursor-grabbing"
                  : "cursor-grab"
            }`}
          >
            {radarLoading && (
              <div className="absolute z-20 flex items-center gap-2 rounded-xl border border-zinc-700 bg-zinc-950/85 px-4 py-2.5 text-xs text-zinc-200">
                <Loader2 className="w-4 h-4 animate-spin text-amber-400" />
                Carregando mapa radar...
              </div>
            )}

            <div
              ref={mapCanvasRef}
              className="relative"
              style={{
                width: 600,
                height: 600,
                transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                transformOrigin: "center center",
              }}
            >
              {radarUrl && (
                <img
                  src={radarUrl}
                  alt="Mapa Radar de Territórios"
                  className="w-full h-full object-contain pointer-events-none select-none shadow-2xl"
                  draggable={false}
                />
              )}

              {/* Gang Territory Rectangles from Block 10 */}
              {visibleZones.map((z) => {
                const p1 = worldToMapPct(Math.min(z.x1, z.x2), Math.max(z.y1, z.y2));
                const p2 = worldToMapPct(Math.max(z.x1, z.x2), Math.min(z.y1, z.y2));
                const w = Math.max(0.3, p2.left - p1.left);
                const h = Math.max(0.3, p2.top - p1.top);
                const dom = getDominantGang(z.gang_density);
                const gang = dom.gangId !== null ? GANG_BY_ID.get(dom.gangId) : null;
                const isSel = z.zone_index === selectedZoneIdx;
                const alpha =
                  dom.strength > 0 ? Math.min(0.68, 0.22 + (dom.strength / 60) * 0.45) : 0.1;

                return (
                  <div
                    key={z.zone_index}
                    onClick={(e) => {
                      if (toolMode === "create") return;
                      e.stopPropagation();
                      setSelectedZoneIdx(z.zone_index);
                      if (toolMode === "paint") {
                        paintZone(z, brushGangId, brushStrength);
                      }
                    }}
                    title={`${z.name} (${z.label}) — ${
                      gang ? `${gang.name} (Força: ${dom.strength})` : "Sem gangue (Neutro)"
                    }`}
                    className={`absolute transition-colors ${
                      toolMode === "create" ? "pointer-events-none" : "cursor-pointer"
                    } ${
                      isSel
                        ? "ring-2 ring-white z-20"
                        : "hover:ring-1 hover:ring-white/90 z-10"
                    }`}
                    style={{
                      left: `${p1.left}%`,
                      top: `${p1.top}%`,
                      width: `${w}%`,
                      height: `${h}%`,
                      backgroundColor: gang ? gang.color : "rgba(255,255,255,0.12)",
                      opacity: isSel ? Math.max(alpha, 0.72) : alpha,
                      border: gang
                        ? `1px solid ${gang.color}`
                        : "1px dashed rgba(255,255,255,0.35)",
                    }}
                  />
                );
              })}

              {/* Live preview rectangle while drawing a new custom territory */}
              {drawDraft && (() => {
                const dp1 = worldToMapPct(
                  Math.min(drawDraft.x1, drawDraft.x2),
                  Math.max(drawDraft.y1, drawDraft.y2)
                );
                const dp2 = worldToMapPct(
                  Math.max(drawDraft.x1, drawDraft.x2),
                  Math.min(drawDraft.y1, drawDraft.y2)
                );
                const previewGang = GANG_BY_ID.get(brushGangId >= 0 ? brushGangId : 1);
                return (
                  <div
                    className="absolute z-30 pointer-events-none border-2 border-dashed border-white"
                    style={{
                      left: `${dp1.left}%`,
                      top: `${dp1.top}%`,
                      width: `${Math.max(0.5, dp2.left - dp1.left)}%`,
                      height: `${Math.max(0.5, dp2.top - dp1.top)}%`,
                      backgroundColor: previewGang?.color ?? "#22c55e",
                      opacity: 0.55,
                    }}
                  />
                );
              })()}
            </div>

            <div className="absolute bottom-2.5 left-2.5 z-30 rounded-lg bg-zinc-950/85 border border-zinc-800 px-2.5 py-1 text-[10px] text-zinc-300">
              {toolMode === "create"
                ? `➕ Modo Criar Território: clique ou arraste um retângulo em qualquer lugar do mapa para criar um território de ${
                    GANG_BY_ID.get(brushGangId >= 0 ? brushGangId : 1)?.shortName ?? "Grove"
                  } (Força ${brushStrength})`
                : toolMode === "paint"
                  ? `🎨 Modo Pintar: clique em qualquer bairro (inclusive neutros em SF/LV/Deserto) p/ atribuir a ${
                      brushGangId === -1
                        ? "Neutro (Limpar)"
                        : `${GANG_BY_ID.get(brushGangId)?.shortName ?? "Gang"} (Força ${brushStrength})`
                    }`
                  : "🔍 Modo Inspecionar: clique em um território para editar força, nome e coordenadas X1/Y1/X2/Y2"}
            </div>
          </div>
        </div>

        {/* RIGHT: Brush Palette + Zone Inspector / Sliders */}
        <div className="xl:col-span-4 space-y-3 flex flex-col">
          {/* Paint Brush Selector */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/70 p-3 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold text-amber-300 flex items-center gap-1.5">
                <Paintbrush className="w-3.5 h-3.5" /> Pincel de Território
              </span>
              <span className="text-[10px] font-mono text-zinc-400">
                Força: {brushStrength}
              </span>
            </div>

            <div className="grid grid-cols-2 gap-1.5">
              {GANG_DEFS.slice(0, 8).map((g) => (
                <button
                  key={g.id}
                  type="button"
                  onClick={() => {
                    setBrushGangId(g.id);
                    if (toolMode === "inspect") setToolMode("paint");
                  }}
                  className={`flex items-center gap-2 rounded-lg border px-2.5 py-1.5 text-left text-[11px] font-semibold transition ${
                    brushGangId === g.id && (toolMode === "paint" || toolMode === "create")
                      ? "border-white bg-zinc-800 text-white shadow"
                      : "border-zinc-800 bg-zinc-950/70 text-zinc-300 hover:border-zinc-700"
                  }`}
                >
                  <span
                    className="w-3 h-3 rounded-sm shrink-0"
                    style={{ backgroundColor: g.color }}
                  />
                  <span className="truncate">{g.shortName}</span>
                </button>
              ))}
              <button
                type="button"
                onClick={() => {
                  setBrushGangId(-1);
                  setToolMode("paint");
                }}
                className={`col-span-2 flex items-center justify-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-[11px] font-semibold transition ${
                  brushGangId === -1 && toolMode === "paint"
                    ? "border-red-400 bg-red-500/20 text-red-200"
                    : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <Trash2 className="w-3.5 h-3.5" /> Borracha (Tornar Território Neutro)
              </button>
            </div>

            <div className="space-y-1">
              <div className="flex justify-between text-[10px] text-zinc-400">
                <span>Força / Densidade ao pintar:</span>
                <span className="font-mono text-amber-300">{brushStrength} (padrão GTA: 20–40)</span>
              </div>
              <input
                type="range"
                min={5}
                max={100}
                step={5}
                value={brushStrength}
                onChange={(e) => setBrushStrength(Number(e.target.value))}
                className="w-full accent-amber-400"
              />
            </div>
          </div>

          {/* Selected Zone Detailed Sliders */}
          <div className="rounded-xl border border-zinc-800 bg-zinc-900/70 p-3 space-y-2.5 flex-1">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-bold text-sky-300">
                {selectedZone ? `Zona: ${selectedZone.name} (${selectedZone.label})` : "Detalhes da Zona"}
              </span>
              {selectedZone && (
                <span className="font-mono text-[10px] text-zinc-500">
                  Info #{selectedZone.info_index}
                </span>
              )}
            </div>

            {selectedZone ? (
              <div className="space-y-2">
                <div className="grid grid-cols-5 gap-1 items-end">
                  <div>
                    <label className="block text-[9px] text-zinc-500">Nome</label>
                    <input
                      type="text"
                      maxLength={7}
                      value={selectedZone.name}
                      onChange={(e) => {
                        const v = e.target.value.toUpperCase();
                        updateZoneMeta(selectedZone, { name: v, label: v });
                      }}
                      className="w-full rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-amber-200"
                    />
                  </div>
                  {(
                    [
                      ["x1", "X1"],
                      ["y1", "Y1"],
                      ["x2", "X2"],
                      ["y2", "Y2"],
                    ] as const
                  ).map(([field, lbl]) => (
                    <div key={field}>
                      <label className="block text-[9px] text-zinc-500">{lbl}</label>
                      <input
                        type="number"
                        min={-3000}
                        max={3000}
                        value={selectedZone[field]}
                        onChange={(e) =>
                          updateZoneMeta(selectedZone, {
                            [field]: Math.max(-3000, Math.min(3000, Math.round(Number(e.target.value) || 0))),
                          })
                        }
                        className="w-full rounded border border-zinc-800 bg-zinc-950 px-1 py-0.5 font-mono text-[10px] text-zinc-200"
                      />
                    </div>
                  ))}
                </div>
                <label className="flex items-center gap-2 text-[10px] text-zinc-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={(selectedZone.flags & 0x20) !== 0}
                    onChange={(e) =>
                      updateZoneMeta(selectedZone, {
                        flags: e.target.checked
                          ? selectedZone.flags | 0x20
                          : selectedZone.flags & ~0x20,
                      })
                    }
                    className="accent-emerald-400"
                  />
                  Mostrar cor da gangue no Radar do jogo (flag 0x20)
                </label>
                <label className="flex items-center gap-2 text-[10px] text-zinc-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={(selectedZone.flags & 0x40) !== 0}
                    onChange={(e) =>
                      updateZoneMeta(selectedZone, {
                        flags: e.target.checked
                          ? selectedZone.flags | 0x40
                          : selectedZone.flags & ~0x40,
                      })
                    }
                    className="accent-sky-400"
                  />
                  Sem Polícia neste bairro (bNoCops — flag 0x40)
                </label>
                <div className="flex items-center gap-2 text-[10px] text-zinc-300">
                  <span className="w-24 shrink-0 text-zinc-400">💰 Traficantes:</span>
                  <input
                    type="range"
                    min={0}
                    max={255}
                    value={selectedZone.drug_dealer_counter}
                    onChange={(e) =>
                      updateZoneMeta(selectedZone, {
                        drug_dealer_counter: Number(e.target.value),
                      })
                    }
                    className="flex-1 accent-emerald-400"
                  />
                  <span className="w-7 text-right font-mono text-emerald-300">
                    {selectedZone.drug_dealer_counter}
                  </span>
                </div>
                <div className="space-y-1.5 max-h-56 overflow-y-auto pr-1">
                  {GANG_DEFS.slice(0, 8).map((g) => {
                    const val = selectedZone.gang_density[g.id] ?? 0;
                    return (
                      <div key={g.id} className="flex items-center gap-2 text-[11px]">
                        <span
                          className="w-2.5 h-2.5 rounded-sm shrink-0"
                          style={{ backgroundColor: g.color }}
                        />
                        <span className="w-20 truncate text-zinc-300">{g.shortName}</span>
                        <input
                          type="range"
                          min={0}
                          max={100}
                          value={Math.min(100, val)}
                          onChange={(e) =>
                            updateSingleGangDensity(selectedZone, g.id, Number(e.target.value))
                          }
                          className="flex-1 accent-amber-400"
                        />
                        <span className="w-7 text-right font-mono text-zinc-200">{val}</span>
                      </div>
                    );
                  })}
                </div>
              </div>
            ) : (
              <p className="text-[11px] text-zinc-500">
                Clique em qualquer território no mapa ou selecione na lista abaixo para ajustar a densidade individual de cada gangue.
              </p>
            )}

            {/* Quick Zone Search List */}
            <div className="pt-2 border-t border-zinc-800 space-y-1.5">
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  value={zoneSearch}
                  onChange={(e) => setZoneSearch(e.target.value)}
                  placeholder="Buscar zona (GAN1, IDLE, CHINA, ELCO)..."
                  className="w-full rounded-lg border border-zinc-800 bg-zinc-950 pl-8 pr-2.5 py-1 text-[11px] text-zinc-200 focus:outline-none focus:border-amber-500/60"
                />
              </div>
              <div className="max-h-36 overflow-y-auto space-y-1 pr-1">
                {filteredListZones.slice(0, 60).map((z) => {
                  const dom = getDominantGang(z.gang_density);
                  const gang = dom.gangId !== null ? GANG_BY_ID.get(dom.gangId) : null;
                  return (
                    <button
                      key={z.zone_index}
                      type="button"
                      onClick={() => setSelectedZoneIdx(z.zone_index)}
                      className={`w-full flex items-center justify-between rounded px-2 py-1 text-left text-[11px] transition ${
                        z.zone_index === selectedZoneIdx
                          ? "bg-amber-500/20 text-amber-200 border border-amber-500/40"
                          : "bg-zinc-950/60 text-zinc-300 hover:bg-zinc-800/60"
                      }`}
                    >
                      <span className="font-mono truncate">
                        {z.name} <span className="text-zinc-500">({z.label})</span>
                      </span>
                      <span className="flex items-center gap-1.5 shrink-0 text-[10px]">
                        {gang ? (
                          <>
                            <span
                              className="w-2 h-2 rounded-full"
                              style={{ backgroundColor: gang.color }}
                            />
                            <span>{gang.shortName} ({dom.strength})</span>
                          </>
                        ) : (
                          <span className="text-zinc-500">Neutro</span>
                        )}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
