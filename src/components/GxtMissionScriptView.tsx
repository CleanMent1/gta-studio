import { useMemo, useState } from "react";
import {
  AlertTriangle,
  Car,
  ChevronDown,
  ChevronRight,
  Clapperboard,
  Download,
  Film,
  Info,
  Lightbulb,
  Loader2,
  MessageSquare,
  Mic,
  Play,
  Search,
  Sparkles,
  Square,
  Target,
  User,
  Volume2,
} from "lucide-react";
import type { GxtEntry, GxtFile, GxtTable } from "../api/gxtApi";
import type { ModLoaderSaveResult } from "../api/modloaderApi";
import type {
  GxtAudioEntry,
  GxtAudioMap,
  GxtCatalogMission,
  GxtCatalogOrder,
  GxtLineContext,
  GxtOrderedEntry,
  GxtSpeakerInfo,
} from "../types/gxtCatalog";
import gxtAudioMapRaw from "../data/gxtAudioMap.json";
import { useGxtVoicePlayer } from "../hooks/useGxtVoicePlayer";
import { GxtSpeakerAvatar } from "./GxtSpeakerAvatar";

const GXT_AUDIO_MAP = gxtAudioMapRaw as unknown as GxtAudioMap;

function formatMs(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

interface GxtMissionScriptViewProps {
  gxtFile: GxtFile;
  catalogOrder: GxtCatalogOrder;
  selectedTableName: string;
  selectedEntryHash: number | null;
  canRender3D: boolean;
  onSelectTable: (tableName: string) => void;
  onSelectEntry: (tableName: string, entry: GxtEntry) => void;
  notify: (kind: "ok" | "err", msg: string) => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
}

interface ResolvedScriptLine {
  entry: GxtEntry;
  order: number;
  context: GxtLineContext;
  speaker: GxtSpeakerInfo | null;
  rawSpeakerName?: string;
  scene?: string;
  isWikiAligned: boolean;
  variationTag?: string;
  audio?: GxtAudioEntry;
}

const CONTEXT_META: Record<
  GxtLineContext,
  {
    label: string;
    shortLabel: string;
    badgeClass: string;
    cardClass: string;
  }
> = {
  cutscene: {
    label: "Cutscene",
    shortLabel: "Cutscene",
    badgeClass:
      "bg-purple-500/20 text-purple-300 border-purple-500/40",
    cardClass:
      "border-purple-500/25 bg-purple-950/15 hover:border-purple-400/50",
  },
  ingame: {
    label: "Diálogo In-Game",
    shortLabel: "In-Game",
    badgeClass:
      "bg-emerald-500/20 text-emerald-300 border-emerald-500/40",
    cardClass:
      "border-zinc-800 bg-zinc-900/60 hover:border-emerald-500/40",
  },
  objective: {
    label: "Objetivo (HUD)",
    shortLabel: "Objetivo",
    badgeClass:
      "bg-amber-500/20 text-amber-300 border-amber-500/40",
    cardClass:
      "border-amber-500/25 bg-amber-950/15 hover:border-amber-400/50",
  },
  tip: {
    label: "Tip / Tutorial",
    shortLabel: "Tip",
    badgeClass:
      "bg-sky-500/20 text-sky-300 border-sky-500/40",
    cardClass:
      "border-sky-500/25 bg-sky-950/15 hover:border-sky-400/50",
  },
  fail: {
    label: "Falha / Alerta",
    shortLabel: "Falha",
    badgeClass:
      "bg-red-500/20 text-red-300 border-red-500/40",
    cardClass:
      "border-red-500/25 bg-red-950/15 hover:border-red-400/50",
  },
  ui: {
    label: "Interface / Sistema",
    shortLabel: "UI",
    badgeClass:
      "bg-zinc-700/40 text-zinc-300 border-zinc-600/40",
    cardClass:
      "border-zinc-800/80 bg-zinc-900/40 hover:border-zinc-600",
  },
};

function classifyFallbackContext(text: string): GxtLineContext {
  const t = text.trim();
  if (t.includes("~z~")) return "ingame";
  if (t.includes("~k~~")) return "tip";
  if (t.startsWith("~r~")) return "fail";
  if (t.startsWith("~s~") || /~[ybg]~/.test(t)) return "objective";
  return "ui";
}

function renderGxtRichText(text: string) {
  const segments: Array<{ text: string; color: string; isVar?: boolean }> = [];
  let currentColor = "#F4F4F5";
  const regex = /(~[a-zA-Z0-9_]+~(~[a-zA-Z0-9_]+~)?)/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;

  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      segments.push({
        text: text.substring(lastIndex, match.index),
        color: currentColor,
      });
    }
    const token = match[0].toLowerCase();
    if (token === "~z~" || token === "~s~" || token === "~w~" || token === "~h~") {
      currentColor = "#F4F4F5";
    } else if (token === "~r~") {
      currentColor = "#F87171";
    } else if (token === "~g~") {
      currentColor = "#4ADE80";
    } else if (token === "~b~") {
      currentColor = "#60A5FA";
    } else if (token === "~y~") {
      currentColor = "#FACC15";
    } else if (token === "~p~") {
      currentColor = "#C084FC";
    } else if (token === "~n~") {
      segments.push({ text: "\n", color: currentColor });
    } else {
      segments.push({ text: match[0], color: "#38BDF8", isVar: true });
    }
    lastIndex = regex.lastIndex;
  }

  if (lastIndex < text.length) {
    segments.push({
      text: text.substring(lastIndex),
      color: currentColor,
    });
  }

  return segments.map((seg, i) =>
    seg.isVar ? (
      <span
        key={i}
        className="mx-0.5 inline-block rounded bg-sky-500/20 px-1 py-0.2 font-mono text-[11px] text-sky-300 border border-sky-500/30"
      >
        {seg.text}
      </span>
    ) : (
      <span key={i} style={{ color: seg.color }}>
        {seg.text}
      </span>
    )
  );
}

function ContextIcon({ context }: { context: GxtLineContext }) {
  switch (context) {
    case "cutscene":
      return <Clapperboard className="h-3 w-3" />;
    case "ingame":
      return <Car className="h-3 w-3" />;
    case "objective":
      return <Target className="h-3 w-3" />;
    case "tip":
      return <Lightbulb className="h-3 w-3" />;
    case "fail":
      return <AlertTriangle className="h-3 w-3" />;
    default:
      return <Info className="h-3 w-3" />;
  }
}

function resolveNpcFallbackSpeaker(rawName: string | undefined): GxtSpeakerInfo | null {
  if (!rawName) return null;
  const low = rawName.toLowerCase();
  const makeNpc = (id: string, model: string, color: string): GxtSpeakerInfo => ({
    id,
    name: rawName,
    short_name: rawName,
    model,
    txd: model,
    fallback_model: model,
    fallback_txd: model,
    color,
  });

  if (low.includes("pizza")) return makeNpc("npc_pizza", "wmypizz", "#f97316");
  if (low.includes("cluckin") || low.includes("voice comm") || low.includes("drive-thru"))
    return makeNpc("npc_cluckin", "wmybell", "#facc15");
  if (low.includes("balla")) return makeNpc("npc_ballas", "ballas1", "#a855f7");
  if (low.includes("vagos") || low.includes("vago")) return makeNpc("npc_vagos", "lsv1", "#eab308");
  if (low.includes("azteca") || low.includes("jose") || low.includes("josé") || low.includes("gal") || low.includes("sunny") || low.includes("hazer"))
    return makeNpc("npc_azteca", "vla1", "#06b6d4");
  if (low.includes("grove") || low.includes("fam") || low.includes("homie"))
    return makeNpc("npc_grove", "fam1", "#22c55e");
  if (low.includes("crack") || low.includes("dealer"))
    return makeNpc("npc_dealer", "bmydrug", "#ef4444");
  if (low.includes("triad")) return makeNpc("npc_triad", "triada", "#dc2626");
  if (low.includes("da nang")) return makeNpc("npc_danang", "dnb1", "#f87171");
  if (low.includes("mafia") || low.includes("leone") || low.includes("sindacco") || low.includes("forelli") || low.includes("mob"))
    return makeNpc("npc_mafia", "maffa", "#94a3b8");
  if (low.includes("sfpd")) return makeNpc("npc_sfpd", "sfpd1", "#3b82f6");
  if (low.includes("lvpd")) return makeNpc("npc_lvpd", "lvpd1", "#3b82f6");
  if (low.includes("fbi") || low.includes("agent")) return makeNpc("npc_fbi", "fbi", "#64748b");
  if (low.includes("cop") || low.includes("police") || low.includes("officer") || low.includes("swat"))
    return makeNpc("npc_cop", "lapd1", "#3b82f6");
  if (low.includes("army") || low.includes("soldier") || low.includes("colonel") || low.includes("military"))
    return makeNpc("npc_army", "army", "#65a30d");
  if (low.includes("russian")) return makeNpc("npc_russian", "wmyva", "#94a3b8");
  if (low.includes("bouncer") || low.includes("guard") || low.includes("security"))
    return makeNpc("npc_guard", "bmyboun", "#71717a");
  if (low.includes("mechanic") || low.includes("loco owner") || low.includes("garage"))
    return makeNpc("npc_mech", "wmymech", "#38bdf8");
  if (low.includes("barber")) return makeNpc("npc_barber", "bmobar", "#a16207");
  if (low.includes("pimp")) return makeNpc("npc_pimp", "bmypimp", "#d946ef");
  if (low.includes("prostitute") || low.includes("girl") || low.includes("woman") || low.includes("lady") || low.includes("hooker"))
    return makeNpc("npc_woman", "hfyst", "#f472b6");
  if (low.includes("dj")) return makeNpc("npc_dj", "bmybe", "#c084fc");
  if (low.includes("clerk") || low.includes("cashier") || low.includes("manager") || low.includes("employee") || low.includes("teller"))
    return makeNpc("npc_clerk", "wmyclot", "#a1a1aa");
  if (low.includes("pilot")) return makeNpc("npc_pilot", "wmyplt", "#38bdf8");
  if (low.includes("farmer") || low.includes("redneck") || low.includes("hillbilly"))
    return makeNpc("npc_redneck", "cwmyhb1", "#ca8a04");

  return null;
}

function resolveGiverSpeaker(
  giver: string | undefined,
  speakers: Record<string, GxtSpeakerInfo>
): GxtSpeakerInfo | null {
  if (!giver) return null;
  const g = giver.toLowerCase();
  if (g.includes("sweet")) return speakers.sweet ?? null;
  if (g.includes("smoke") || g.includes("prólogo")) return speakers.smoke ?? null;
  if (g.includes("ryder")) return speakers.ryder ?? null;
  if (g.includes("c.r.a.s.h") || g.includes("tenpenny")) return speakers.tenpenny ?? null;
  if (g.includes("cesar")) return speakers.cesar ?? null;
  if (g.includes("og loc")) return speakers.ogloc ?? null;
  if (g.includes("catalina")) return speakers.catalina ?? null;
  if (g.includes("truth")) return speakers.truth ?? null;
  if (g.includes("woozie") || g.includes("four dragons") || g.includes("tríades"))
    return speakers.woozie ?? null;
  if (g.includes("zero")) return speakers.zero ?? null;
  if (g.includes("jizzy")) return speakers.jizzy ?? null;
  if (g.includes("toreno")) return speakers.toreno ?? null;
  if (g.includes("madd dogg")) return speakers.madddogg ?? null;
  if (g.includes("salvatore")) return speakers.salvatore ?? null;
  if (g.includes("caligula") || g.includes("assalto")) return speakers.rosenberg ?? null;
  if (g.includes("kent paul")) return speakers.kentpaul ?? null;
  return speakers.cj ?? null;
}

const CONTEXT_SORT_RANK: Record<GxtLineContext, number> = {
  cutscene: 0,
  ingame: 1,
  objective: 2,
  tip: 3,
  fail: 4,
  ui: 5,
};

export function GxtMissionScriptView({
  gxtFile,
  catalogOrder,
  selectedTableName,
  selectedEntryHash,
  canRender3D,
  onSelectTable,
  onSelectEntry,
  notify,
  onModLoaderSaved,
}: GxtMissionScriptViewProps) {
  const [missionSearch, setMissionSearch] = useState("");
  const [lineSearch, setLineSearch] = useState("");
  const [contextFilter, setContextFilter] = useState<GxtLineContext | "all">("all");
  const [onlyWithAudio, setOnlyWithAudio] = useState(false);
  const [selectedMainSubgroup, setSelectedMainSubgroup] = useState<string>("all");

  const voicePlayer = useGxtVoicePlayer({ notify, onModLoaderSaved });
  const [expandedGroups, setExpandedGroups] = useState<Record<string, boolean>>(() => {
    const init: Record<string, boolean> = {};
    for (const g of catalogOrder.groups) {
      init[g.id] = g.id === "act1_los_santos_intro" || g.id === "global_main";
    }
    return init;
  });

  // Map GXT tables by name for O(1) lookup
  const gxtTableMap = useMemo(() => {
    const m = new Map<string, GxtTable>();
    for (const t of gxtFile.tables) {
      m.set(t.name.toUpperCase(), t);
    }
    return m;
  }, [gxtFile]);

  // Find metadata for selected mission
  const activeMissionMeta = useMemo<GxtCatalogMission | null>(() => {
    const up = selectedTableName.toUpperCase();
    for (const g of catalogOrder.groups) {
      const found = g.tables.find((t) => t.table.toUpperCase() === up);
      if (found) return found;
    }
    return null;
  }, [catalogOrder, selectedTableName]);

  const activeGxtTable = gxtTableMap.get(selectedTableName.toUpperCase()) ?? null;

  // Filter groups & missions in sidebar
  const filteredGroups = useMemo(() => {
    const q = missionSearch.trim().toLowerCase();
    return catalogOrder.groups
      .map((grp) => {
        const matchingTables = grp.tables.filter((t) => {
          if (!gxtTableMap.has(t.table.toUpperCase())) return false;
          if (!q) return true;
          return (
            t.title.toLowerCase().includes(q) ||
            t.table.toLowerCase().includes(q) ||
            t.giver.toLowerCase().includes(q)
          );
        });
        return { ...grp, tables: matchingTables };
      })
      .filter((g) => g.tables.length > 0);
  }, [catalogOrder.groups, gxtTableMap, missionSearch]);

  // Build ordered, speaker-attributed script lines for the active table
  const scriptLines = useMemo<ResolvedScriptLine[]>(() => {
    if (!activeGxtTable) return [];

    // Special subgroup filtering for MAIN table
    let entries = activeGxtTable.entries;
    if (activeGxtTable.name === "MAIN" && selectedMainSubgroup !== "all") {
      const sub = catalogOrder.main_subgroups.find((s) => s.id === selectedMainSubgroup);
      if (sub && sub.key_prefixes.length > 0) {
        entries = entries.filter((e) => {
          const k = (e.key_name || "").toUpperCase();
          return sub.key_prefixes.some((p) => k.startsWith(p.toUpperCase()));
        });
      }
    }

    // Build hash -> ordered metadata map from catalog
    const orderMap = new Map<number, GxtOrderedEntry>();
    if (activeMissionMeta?.ordered_entries) {
      for (const oe of activeMissionMeta.ordered_entries) {
        orderMap.set(oe.h, oe);
      }
    }

    const lines: ResolvedScriptLine[] = entries.map((entry, idx) => {
      const meta = orderMap.get(entry.hash);
      const context: GxtLineContext = meta?.c ?? classifyFallbackContext(entry.value);
      const speaker =
        meta?.s && catalogOrder.speakers[meta.s]
          ? catalogOrder.speakers[meta.s] ?? null
          : resolveNpcFallbackSpeaker(meta?.sn);
      const audio = GXT_AUDIO_MAP.by_hash[String(entry.hash)];
      return {
        entry,
        order: meta?.o ?? 100000 + idx,
        context,
        speaker,
        rawSpeakerName: meta?.sn,
        scene: meta?.sc,
        isWikiAligned: Boolean(meta?.s || meta?.sn || meta?.sc),
        audio,
      };
    });

    lines.sort((a, b) => {
      if (a.order !== b.order && (a.order < 100000 || b.order < 100000)) {
        return a.order - b.order;
      }
      const rankDiff = CONTEXT_SORT_RANK[a.context] - CONTEXT_SORT_RANK[b.context];
      if (rankDiff !== 0) return rankDiff;
      const ka = a.entry.key_name || a.entry.hash_hex;
      const kb = b.entry.key_name || b.entry.hash_hex;
      return ka.localeCompare(kb, undefined, { numeric: true, sensitivity: "base" });
    });

    // Detect consecutive variation groups (same key stem e.g. SW1_A1 / SW1_A2)
    const stemCounts = new Map<string, number>();
    const stems = lines.map((l) => {
      const k = l.entry.key_name;
      if (!k) return null;
      const m = k.match(/^([A-Z0-9]+_[A-Z]+?)(\d+)$/);
      if (!m) return null;
      const stem = m[1] ?? null;
      if (stem) stemCounts.set(stem, (stemCounts.get(stem) ?? 0) + 1);
      return stem;
    });

    for (let i = 0; i < lines.length; i++) {
      const st = stems[i];
      const line = lines[i];
      if (st && line && (stemCounts.get(st) ?? 0) >= 2 && (line.context === "ingame" || line.context === "cutscene")) {
        line.variationTag = st;
      }
    }

    return lines;
  }, [activeGxtTable, activeMissionMeta, catalogOrder, selectedMainSubgroup]);

  // Context counts + audio stats + distinct cutscene tracks for this mission
  const { contextCounts, audioLinesCount, missionCutscenes } = useMemo(() => {
    const counts: Record<GxtLineContext, number> = {
      cutscene: 0,
      ingame: 0,
      objective: 0,
      tip: 0,
      fail: 0,
      ui: 0,
    };
    let withAudio = 0;
    const cutMap = new Map<number, { track: number; name: string; lines: number }>();
    for (const l of scriptLines) {
      counts[l.context]++;
      if (l.audio) {
        withAudio++;
        if (l.audio.t === "cut") {
          const prev = cutMap.get(l.audio.tr);
          if (prev) prev.lines++;
          else cutMap.set(l.audio.tr, { track: l.audio.tr, name: l.audio.cn, lines: 1 });
        }
      }
    }
    return {
      contextCounts: counts,
      audioLinesCount: withAudio,
      missionCutscenes: Array.from(cutMap.values()),
    };
  }, [scriptLines]);

  // Filtered script lines
  const visibleLines = useMemo(() => {
    let list = scriptLines;
    if (contextFilter !== "all") {
      list = list.filter((l) => l.context === contextFilter);
    }
    if (onlyWithAudio) {
      list = list.filter((l) => Boolean(l.audio));
    }
    if (lineSearch.trim()) {
      const q = lineSearch.trim().toLowerCase();
      list = list.filter(
        (l) =>
          l.entry.value.toLowerCase().includes(q) ||
          (l.entry.key_name && l.entry.key_name.toLowerCase().includes(q)) ||
          (l.speaker && l.speaker.name.toLowerCase().includes(q)) ||
          (l.rawSpeakerName && l.rawSpeakerName.toLowerCase().includes(q)) ||
          (l.scene && l.scene.toLowerCase().includes(q))
      );
    }
    // Cap initial MAIN render to avoid DOM freeze when viewing all 11k MAIN entries unfiltered
    if (activeGxtTable?.name === "MAIN" && list.length > 500) {
      return list.slice(0, 500);
    }
    return list;
  }, [scriptLines, contextFilter, lineSearch, activeGxtTable?.name]);

  const toggleGroup = (id: string) => {
    setExpandedGroups((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  return (
    <div className="flex min-h-0 flex-1">
      {/* LEFT SIDEBAR: Story Acts & Missions Hierarchy */}
      <div className="flex w-72 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/40">
        <div className="border-b border-zinc-800 p-2.5">
          <div className="flex items-center justify-between mb-2">
            <span className="text-xs font-semibold uppercase tracking-wider text-amber-400 flex items-center gap-1.5">
              <Film className="h-3.5 w-3.5" />
              Atos & Missões
            </span>
            <span className="text-[10px] font-mono text-zinc-500">
              {catalogOrder.stats?.wiki_scripts_found ?? 0} roteiros
            </span>
          </div>
          <div className="relative">
            <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
            <input
              type="text"
              placeholder="Buscar missão, personagem..."
              value={missionSearch}
              onChange={(e) => setMissionSearch(e.target.value)}
              className="w-full rounded border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2 text-xs text-zinc-200 placeholder-zinc-500 focus:border-amber-500 focus:outline-none"
            />
          </div>
        </div>

        <div className="flex-1 overflow-y-auto py-1">
          {filteredGroups.map((grp) => {
            const isOpen = missionSearch.trim().length > 0 || Boolean(expandedGroups[grp.id]);
            return (
              <div key={grp.id} className="border-b border-zinc-800/40 last:border-b-0">
                <button
                  onClick={() => toggleGroup(grp.id)}
                  className="flex w-full items-center justify-between px-2.5 py-2 text-left text-xs font-semibold text-zinc-300 hover:bg-zinc-800/50 transition"
                >
                  <span className="flex items-center gap-1.5 truncate">
                    {isOpen ? (
                      <ChevronDown className="h-3.5 w-3.5 shrink-0 text-amber-400" />
                    ) : (
                      <ChevronRight className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                    )}
                    <span className="truncate">{grp.title}</span>
                  </span>
                  <span className="ml-1 rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
                    {grp.tables.length}
                  </span>
                </button>

                {isOpen && (
                  <div className="pb-1">
                    {grp.tables.map((m) => {
                      const isSel = m.table.toUpperCase() === selectedTableName.toUpperCase();
                      const liveTbl = gxtTableMap.get(m.table.toUpperCase());
                      const hasWiki = (m.wiki_matched ?? 0) > 0;
                      return (
                        <button
                          key={m.table}
                          onClick={() => {
                            onSelectTable(m.table);
                            setContextFilter("all");
                            setLineSearch("");
                            if (m.table !== "MAIN") {
                              setSelectedMainSubgroup("all");
                            }
                          }}
                          className={`flex w-full flex-col gap-0.5 px-3 py-1.5 pl-6 text-left transition ${
                            isSel
                              ? "bg-amber-500/15 border-l-2 border-amber-400 text-amber-200"
                              : "text-zinc-300 hover:bg-zinc-800/40"
                          }`}
                        >
                          <div className="flex items-center justify-between gap-1.5">
                            <span className="truncate text-xs font-medium">{m.title}</span>
                            <span className="shrink-0 font-mono text-[10px] text-zinc-500">
                              {liveTbl?.entries_count ?? m.total_entries ?? 0}
                            </span>
                          </div>
                          <div className="flex items-center justify-between gap-1 text-[10px]">
                            <span className="truncate text-zinc-500">
                              {m.giver} · <span className="font-mono text-zinc-600">{m.table}</span>
                            </span>
                            {hasWiki && (
                              <span
                                title={`${m.wiki_matched} falas sincronizadas com roteiro oficial`}
                                className="inline-flex items-center gap-0.5 rounded bg-purple-500/15 px-1 text-[9px] text-purple-300 border border-purple-500/30"
                              >
                                <Sparkles className="h-2.5 w-2.5" />
                                Script
                              </span>
                            )}
                          </div>
                        </button>
                      );
                    })}

                    {/* Subgroups for MAIN */}
                    {grp.id === "global_main" && selectedTableName.toUpperCase() === "MAIN" && (
                      <div className="mt-1 ml-6 mr-2 rounded border border-zinc-800/80 bg-zinc-950/60 p-1 space-y-0.5">
                        <button
                          onClick={() => setSelectedMainSubgroup("all")}
                          className={`w-full rounded px-2 py-1 text-left text-[11px] transition ${
                            selectedMainSubgroup === "all"
                              ? "bg-amber-500/20 text-amber-300 font-semibold"
                              : "text-zinc-400 hover:bg-zinc-800/60 hover:text-zinc-200"
                          }`}
                        >
                          Todos os textos MAIN
                        </button>
                        {catalogOrder.main_subgroups.map((sub) => (
                          <button
                            key={sub.id}
                            onClick={() => setSelectedMainSubgroup(sub.id)}
                            className={`w-full rounded px-2 py-1 text-left text-[11px] transition ${
                              selectedMainSubgroup === sub.id
                                ? "bg-amber-500/20 text-amber-300 font-semibold"
                                : "text-zinc-400 hover:bg-zinc-800/60 hover:text-zinc-200"
                            }`}
                          >
                            {sub.title}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>

      {/* CENTER PANEL: Conversation / Script Feed */}
      <div className="flex min-w-0 flex-1 flex-col border-r border-zinc-800 bg-zinc-950">
        {/* Mission Banner & Filters */}
        <div className="border-b border-zinc-800 bg-zinc-900/50 px-4 py-3 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-3 min-w-0">
              {activeMissionMeta && activeGxtTable?.name !== "MAIN" && (
                <GxtSpeakerAvatar
                  speaker={resolveGiverSpeaker(activeMissionMeta.giver, catalogOrder.speakers)}
                  fallbackName={activeMissionMeta.giver}
                  size={44}
                  canRender3D={canRender3D}
                />
              )}
              <div className="min-w-0">
                <div className="flex items-center gap-2 flex-wrap">
                  <h2 className="text-sm font-bold text-zinc-100 truncate">
                    {activeMissionMeta?.title ?? selectedTableName}
                  </h2>
                  <span className="rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[10px] text-amber-300 border border-zinc-700">
                    {selectedTableName}
                  </span>
                  {activeMissionMeta?.giver && (
                    <span className="text-xs text-zinc-400">
                      · {activeMissionMeta.giver}
                    </span>
                  )}
                </div>
                <p className="text-[11px] text-zinc-500 mt-0.5">
                  {scriptLines.length} entradas
                  {activeMissionMeta?.wiki_matched
                    ? ` · ${activeMissionMeta.wiki_matched} falas em ordem cronológica com personagem identificado`
                    : " · Ordenado por contexto e sequência de chaves"}
                </p>
              </div>
            </div>

            <div className="relative w-56">
              <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
              <input
                type="text"
                placeholder="Filtrar falas ou personagem..."
                value={lineSearch}
                onChange={(e) => setLineSearch(e.target.value)}
                className="w-full rounded border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2 text-xs text-zinc-200 placeholder-zinc-500 focus:border-amber-500 focus:outline-none"
              />
            </div>
          </div>

          {/* Context Filter Pills */}
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              onClick={() => setContextFilter("all")}
              className={`rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition ${
                contextFilter === "all"
                  ? "border-amber-400 bg-amber-500/20 text-amber-200"
                  : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
              }`}
            >
              Todos ({scriptLines.length})
            </button>
            {(
              [
                "cutscene",
                "ingame",
                "objective",
                "tip",
                "fail",
                "ui",
              ] as GxtLineContext[]
            ).map((ctx) => {
              const count = contextCounts[ctx];
              if (count === 0) return null;
              const meta = CONTEXT_META[ctx];
              const isAct = contextFilter === ctx;
              return (
                <button
                  key={ctx}
                  onClick={() => setContextFilter(isAct ? "all" : ctx)}
                  className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition ${
                    isAct
                      ? meta.badgeClass
                      : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  <ContextIcon context={ctx} />
                  {meta.shortLabel} ({count})
                </button>
              );
            })}

            {audioLinesCount > 0 && (
              <button
                onClick={() => setOnlyWithAudio((v) => !v)}
                className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition ${
                  onlyWithAudio
                    ? "border-emerald-400 bg-emerald-500/20 text-emerald-200"
                    : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-emerald-300"
                }`}
              >
                <Volume2 className="h-3 w-3" />
                Com Voz ({audioLinesCount})
              </button>
            )}
          </div>

          {/* Cutscene Full-Track Audio Bar (when mission has mapped CUTSCENE tracks) */}
          {canRender3D && missionCutscenes.length > 0 && (
            <div className="flex flex-wrap items-center gap-2 pt-1 border-t border-zinc-800/70">
              <span className="text-[10px] font-semibold uppercase tracking-wider text-purple-300 flex items-center gap-1">
                <Clapperboard className="h-3 w-3" />
                Faixas de Cutscene:
              </span>
              {missionCutscenes.map((cs) => {
                const fullId = `fullcut:${cs.track}`;
                const isPlaying = voicePlayer.playingId === fullId;
                const isLoading = voicePlayer.loadingId === fullId;
                const cutEntry: GxtAudioEntry = {
                  t: "cut",
                  tr: cs.track,
                  cn: cs.name,
                  ms: 0,
                  dur: 0,
                };
                const isBusyImport = voicePlayer.busyImportId === `imp-cut:${cs.track}`;
                const dubbed = voicePlayer.isDubbed(cutEntry);
                return (
                  <div
                    key={cs.track}
                    className="inline-flex items-center gap-1 rounded-md border border-purple-500/30 bg-purple-950/25 px-2 py-0.5 text-[11px]"
                  >
                    <button
                      onClick={() => void voicePlayer.playFullCutscene(cs.track, cs.name)}
                      title={`Ouvir faixa inteira da cutscene ${cs.name} (CUTSCENE Track #${cs.track})`}
                      className="inline-flex items-center gap-1 font-medium text-purple-200 hover:text-white"
                    >
                      {isLoading ? (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      ) : isPlaying ? (
                        <Square className="h-3 w-3 fill-current text-amber-300" />
                      ) : (
                        <Play className="h-3 w-3 fill-current text-purple-300" />
                      )}
                      <span className="font-mono text-[10px]">{cs.name}</span>
                      <span className="text-[10px] text-zinc-400">(#{cs.track})</span>
                    </button>
                    <span className="text-zinc-700">|</span>
                    <button
                      onClick={() => void voicePlayer.exportVoice(cutEntry, cs.name)}
                      title={`Exportar áudio completo da cutscene ${cs.name} (.ogg)`}
                      className="text-zinc-400 hover:text-sky-300 p-0.5"
                    >
                      <Download className="h-3 w-3" />
                    </button>
                    <button
                      disabled={isBusyImport}
                      onClick={() =>
                        void voicePlayer.importVoiceToModLoader(
                          `imp-cut:${cs.track}`,
                          cutEntry,
                          cs.name
                        )
                      }
                      title={`Importar áudio dublado para a cutscene ${cs.name} (salva no ModLoader)`}
                      className="text-zinc-400 hover:text-emerald-300 p-0.5 disabled:opacity-50"
                    >
                      {isBusyImport ? (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      ) : (
                        <Mic className="h-3 w-3" />
                      )}
                    </button>
                    {dubbed && (
                      <span className="rounded bg-emerald-500/20 px-1 text-[9px] font-semibold text-emerald-300">
                        Dublado
                      </span>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Script Feed */}
        <div className="flex-1 overflow-y-auto px-4 py-3 space-y-2.5">
          {visibleLines.length === 0 ? (
            <div className="flex h-48 flex-col items-center justify-center text-zinc-500 gap-2">
              <MessageSquare className="h-8 w-8 opacity-30" />
              <p className="text-xs">Nenhuma fala encontrada para este filtro.</p>
            </div>
          ) : (
            visibleLines.map((line, idx) => {
              const prevScene = idx > 0 ? visibleLines[idx - 1]?.scene : undefined;
              const showSceneHeader = Boolean(line.scene && line.scene !== prevScene);
              const isSelected = selectedEntryHash === line.entry.hash;
              const isDialogue =
                line.context === "cutscene" || line.context === "ingame";
              const ctxMeta = CONTEXT_META[line.context];
              const speakerDisplay =
                line.speaker?.short_name ?? line.rawSpeakerName ?? null;

              return (
                <div key={line.entry.hash}>
                  {/* Scene Section Divider */}
                  {showSceneHeader && (
                    <div className="my-3 flex items-center gap-3">
                      <div className="h-px flex-1 bg-zinc-800" />
                      <span className="inline-flex items-center gap-1.5 rounded-full border border-zinc-700/80 bg-zinc-900 px-3 py-0.5 text-[11px] font-semibold text-zinc-300">
                        <Clapperboard className="h-3 w-3 text-purple-400" />
                        {line.scene}
                      </span>
                      <div className="h-px flex-1 bg-zinc-800" />
                    </div>
                  )}

                  {isDialogue ? (
                    /* Conversation Bubble with 3D Close-Up Face Avatar */
                    <div
                      onClick={() => onSelectEntry(selectedTableName, line.entry)}
                      className={`group flex items-start gap-3 rounded-xl border p-3 cursor-pointer transition ${
                        isSelected
                          ? "border-amber-400 bg-amber-500/10 ring-1 ring-amber-400/40"
                          : ctxMeta.cardClass
                      }`}
                    >
                      <GxtSpeakerAvatar
                        speaker={line.speaker}
                        fallbackName={line.rawSpeakerName}
                        size={46}
                        canRender3D={canRender3D}
                      />

                      <div className="min-w-0 flex-1 space-y-1">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="flex items-center gap-2 min-w-0">
                            <span
                              style={{
                                color: line.speaker?.color ?? "#e4e4e7",
                              }}
                              className="text-xs font-bold truncate"
                            >
                              {speakerDisplay ?? (
                                <span className="inline-flex items-center gap-1 text-zinc-400 font-medium">
                                  <User className="h-3 w-3" /> Personagem / Voz
                                </span>
                              )}
                            </span>

                            <span
                              className={`inline-flex items-center gap-1 rounded border px-1.5 py-0.2 text-[10px] font-medium ${ctxMeta.badgeClass}`}
                            >
                              <ContextIcon context={line.context} />
                              {ctxMeta.shortLabel}
                            </span>

                            {line.variationTag && (
                              <span
                                title={`Variação do grupo ${line.variationTag}`}
                                className="rounded bg-zinc-800 px-1.5 py-0.2 font-mono text-[9px] text-zinc-400 border border-zinc-700"
                              >
                                Variação
                              </span>
                            )}
                          </div>

                          <span className="font-mono text-[10px] text-zinc-500 shrink-0">
                            #{idx + 1} · {line.entry.key_name || line.entry.hash_hex}
                          </span>
                        </div>

                        <p className="text-[13px] leading-relaxed whitespace-pre-wrap break-words">
                          {renderGxtRichText(line.entry.value)}
                        </p>

                        {/* Voice Player + Export + Dubbing Bar */}
                        {canRender3D && line.audio && (() => {
                          const audio = line.audio;
                          const playId = `line:${line.entry.hash}`;
                          const importId = `imp:${line.entry.hash}`;
                          const isPlaying = voicePlayer.playingId === playId;
                          const isLoading = voicePlayer.loadingId === playId;
                          const isImporting = voicePlayer.busyImportId === importId;
                          const dubbed = voicePlayer.isDubbed(audio);
                          const keyLabel = `${line.entry.key_name || line.entry.hash_hex}${
                            speakerDisplay ? `_${speakerDisplay}` : ""
                          }`;

                          return (
                            <div
                              onClick={(e) => e.stopPropagation()}
                              className="flex flex-wrap items-center gap-1.5 pt-1.5 mt-1 border-t border-zinc-800/70"
                            >
                              <button
                                onClick={() => void voicePlayer.playLine(playId, audio)}
                                title={
                                  audio.t === "sfx"
                                    ? `Ouvir voz original (SCRIPT Bank ${audio.b}, Sound ${audio.s})`
                                    : `Ouvir trecho exato da cutscene ${audio.cn} (${formatMs(audio.ms)}–${formatMs(audio.ms + audio.dur)})`
                                }
                                className={`inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 text-[11px] font-medium transition ${
                                  isPlaying
                                    ? "border-amber-400 bg-amber-500/20 text-amber-200"
                                    : audio.t === "cut"
                                      ? "border-purple-500/40 bg-purple-500/15 text-purple-200 hover:bg-purple-500/25"
                                      : "border-emerald-500/40 bg-emerald-500/15 text-emerald-200 hover:bg-emerald-500/25"
                                }`}
                              >
                                {isLoading ? (
                                  <Loader2 className="h-3 w-3 animate-spin" />
                                ) : isPlaying ? (
                                  <Square className="h-3 w-3 fill-current" />
                                ) : (
                                  <Play className="h-3 w-3 fill-current" />
                                )}
                                <span>{isPlaying ? "Parar" : "Ouvir"}</span>
                                <span className="font-mono text-[10px] opacity-75">
                                  {audio.t === "sfx"
                                    ? `SCRIPT B${audio.b}·S${audio.s}`
                                    : `${audio.cn} ${formatMs(audio.ms)}–${formatMs(audio.ms + audio.dur)}`}
                                </span>
                              </button>

                              <button
                                onClick={() => void voicePlayer.exportVoice(audio, keyLabel)}
                                title={
                                  audio.t === "sfx"
                                    ? "Exportar áudio original desta fala (.wav)"
                                    : `Exportar áudio completo da cutscene ${audio.cn} (.ogg)`
                                }
                                className="inline-flex items-center gap-1 rounded-md border border-zinc-700/80 bg-zinc-900 px-2 py-0.5 text-[11px] text-zinc-300 hover:border-sky-500/50 hover:text-sky-200 transition"
                              >
                                <Download className="h-3 w-3" />
                                <span>{audio.t === "sfx" ? "Exportar .wav" : "Exportar .ogg"}</span>
                              </button>

                              <button
                                disabled={isImporting}
                                onClick={() =>
                                  void voicePlayer.importVoiceToModLoader(
                                    importId,
                                    audio,
                                    line.entry.key_name || line.entry.hash_hex
                                  )
                                }
                                title={
                                  audio.t === "sfx"
                                    ? "Importar nova dublagem (.wav/.mp3/.ogg) direto no ModLoader"
                                    : `Importar áudio dublado da cutscene ${audio.cn} (.ogg/.wav/.mp3) direto no ModLoader`
                                }
                                className="inline-flex items-center gap-1 rounded-md border border-zinc-700/80 bg-zinc-900 px-2 py-0.5 text-[11px] text-zinc-300 hover:border-emerald-500/50 hover:text-emerald-200 transition disabled:opacity-50"
                              >
                                {isImporting ? (
                                  <Loader2 className="h-3 w-3 animate-spin" />
                                ) : (
                                  <Mic className="h-3 w-3" />
                                )}
                                <span>{audio.t === "sfx" ? "Importar Dublagem" : "Importar Cutscene"}</span>
                              </button>

                              {dubbed && (
                                <span className="inline-flex items-center gap-1 rounded bg-emerald-500/20 border border-emerald-500/40 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-300">
                                  🎙️ Dublado (ModLoader)
                                </span>
                              )}
                            </div>
                          );
                        })()}
                      </div>
                    </div>
                  ) : (
                    /* Compact System / Objective / Tip / Fail Card */
                    <div
                      onClick={() => onSelectEntry(selectedTableName, line.entry)}
                      className={`flex items-start gap-2.5 rounded-lg border px-3 py-2 cursor-pointer transition ${
                        isSelected
                          ? "border-amber-400 bg-amber-500/10 ring-1 ring-amber-400/40"
                          : ctxMeta.cardClass
                      }`}
                    >
                      <span
                        className={`mt-0.5 inline-flex shrink-0 items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] font-semibold ${ctxMeta.badgeClass}`}
                      >
                        <ContextIcon context={line.context} />
                        {ctxMeta.shortLabel}
                      </span>

                      <div className="min-w-0 flex-1">
                        <p className="text-xs leading-relaxed whitespace-pre-wrap break-words">
                          {renderGxtRichText(line.entry.value)}
                        </p>
                      </div>

                      <span className="font-mono text-[10px] text-zinc-500 shrink-0 mt-0.5">
                        {line.entry.key_name || line.entry.hash_hex}
                      </span>
                    </div>
                  )}
                </div>
              );
            })
          )}

          {activeGxtTable?.name === "MAIN" && scriptLines.length > 500 && (
            <div className="rounded border border-zinc-800 bg-zinc-900/50 p-3 text-center text-xs text-zinc-400">
              Exibindo os primeiros 500 itens de MAIN. Selecione um subgrupo à esquerda ou use o filtro de busca acima.
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
