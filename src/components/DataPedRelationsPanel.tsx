import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeftRight,
  Eraser,
  Flame,
  Grid3X3,
  Heart,
  HeartHandshake,
  LayoutList,
  Minus,
  Plus,
  Search,
  Shield,
  ShieldAlert,
  Siren,
  Skull,
  Sparkles,
  Swords,
  ThumbsDown,
  Trash2,
} from "lucide-react";
import type { PedRelationGroup, PedRelationsFile } from "../api/dataApi";

export type RelationLevel = "respect" | "like" | "neutral" | "dislike" | "hate";

interface PedTypeMeta {
  id: string;
  shortLabel: string;
  label: string;
  group: "civ" | "emg" | "gang" | "special";
}

export const ALL_RELATION_PED_TYPES: PedTypeMeta[] = [
  { id: "CIVMALE", shortLabel: "CIVM", label: "Civis (Homens)", group: "civ" },
  { id: "CIVFEMALE", shortLabel: "CIVF", label: "Civis (Mulheres)", group: "civ" },
  { id: "COP", shortLabel: "COP", label: "Polícia", group: "emg" },
  { id: "MEDIC", shortLabel: "MED", label: "Médicos", group: "emg" },
  { id: "FIREMAN", shortLabel: "FIRE", label: "Bombeiros", group: "emg" },
  { id: "CRIMINAL", shortLabel: "CRIM", label: "Criminosos", group: "civ" },
  { id: "DEALER", shortLabel: "DEAL", label: "Traficantes", group: "civ" },
  { id: "PROSTITUTE", shortLabel: "PROS", label: "Prostitutas", group: "civ" },
  { id: "BUM", shortLabel: "BUM", label: "Moradores de Rua", group: "civ" },
  { id: "GANG1", shortLabel: "G1", label: "Gang 1 — Ballas", group: "gang" },
  { id: "GANG2", shortLabel: "G2", label: "Gang 2 — Grove Street", group: "gang" },
  { id: "GANG3", shortLabel: "G3", label: "Gang 3 — Los Santos Vagos", group: "gang" },
  { id: "GANG4", shortLabel: "G4", label: "Gang 4 — San Fierro Rifa", group: "gang" },
  { id: "GANG5", shortLabel: "G5", label: "Gang 5 — Da Nang Boys", group: "gang" },
  { id: "GANG6", shortLabel: "G6", label: "Gang 6 — Máfia", group: "gang" },
  { id: "GANG7", shortLabel: "G7", label: "Gang 7 — Tríades", group: "gang" },
  { id: "GANG8", shortLabel: "G8", label: "Gang 8 — Varrios Los Aztecas", group: "gang" },
  { id: "GANG9", shortLabel: "G9", label: "Gang 9 (Extra)", group: "gang" },
  { id: "GANG10", shortLabel: "G10", label: "Gang 10 (Extra)", group: "gang" },
  { id: "PLAYER1", shortLabel: "CJ", label: "Jogador (PLAYER1)", group: "special" },
  { id: "SPECIAL", shortLabel: "SPC", label: "Especiais (SPECIAL)", group: "special" },
  { id: "MISSION1", shortLabel: "M1", label: "Missão 1 (MISSION1)", group: "special" },
  { id: "MISSION2", shortLabel: "M2", label: "Missão 2 (MISSION2)", group: "special" },
];

const GANG_IDS = [
  "GANG1",
  "GANG2",
  "GANG3",
  "GANG4",
  "GANG5",
  "GANG6",
  "GANG7",
  "GANG8",
  "GANG9",
  "GANG10",
];

const CYCLE_ORDER: RelationLevel[] = [
  "neutral",
  "respect",
  "like",
  "dislike",
  "hate",
];

function relationMeta(lvl: RelationLevel): {
  label: string;
  shortLabel: string;
  chipClass: string;
  cellClass: string;
} {
  switch (lvl) {
    case "respect":
      return {
        label: "Respeita (Aliado)",
        shortLabel: "Respeita",
        chipClass: "border-emerald-500/50 bg-emerald-500/15 text-emerald-200",
        cellClass:
          "border-emerald-500/50 bg-emerald-500/25 text-emerald-200 hover:bg-emerald-500/40",
      };
    case "like":
      return {
        label: "Gosta (Amigável)",
        shortLabel: "Gosta",
        chipClass: "border-sky-500/50 bg-sky-500/15 text-sky-200",
        cellClass:
          "border-sky-500/50 bg-sky-500/25 text-sky-200 hover:bg-sky-500/40",
      };
    case "dislike":
      return {
        label: "Desgosta (Atrito)",
        shortLabel: "Desgosta",
        chipClass: "border-amber-500/50 bg-amber-500/15 text-amber-200",
        cellClass:
          "border-amber-500/50 bg-amber-500/25 text-amber-200 hover:bg-amber-500/40",
      };
    case "hate":
      return {
        label: "Odeia (Ataca à vista!)",
        shortLabel: "Odeia",
        chipClass: "border-rose-500/55 bg-rose-500/20 text-rose-200",
        cellClass:
          "border-rose-500/60 bg-rose-500/30 text-rose-100 hover:bg-rose-500/45",
      };
    default:
      return {
        label: "Neutro",
        shortLabel: "Neutro",
        chipClass: "border-zinc-700 bg-zinc-900 text-zinc-400",
        cellClass:
          "border-zinc-800/80 bg-zinc-950/60 text-zinc-600 hover:border-zinc-700 hover:text-zinc-300",
      };
  }
}

function RelationIcon({
  level,
  className = "h-3.5 w-3.5",
}: {
  level: RelationLevel;
  className?: string;
}) {
  switch (level) {
    case "respect":
      return <Shield className={className} />;
    case "like":
      return <Heart className={className} />;
    case "dislike":
      return <ThumbsDown className={className} />;
    case "hate":
      return <Skull className={className} />;
    default:
      return <Minus className={className} />;
  }
}

function getRel(
  file: PedRelationsFile,
  fromType: string,
  toType: string,
): RelationLevel {
  const fromU = fromType.trim().toUpperCase();
  const toU = toType.trim().toUpperCase();
  const g = file.groups.find((x) => x.ped_type.toUpperCase() === fromU);
  if (!g) return "neutral";
  if (g.respect.some((x) => x.toUpperCase() === toU)) return "respect";
  if (g.like.some((x) => x.toUpperCase() === toU)) return "like";
  if (g.dislike.some((x) => x.toUpperCase() === toU)) return "dislike";
  if (g.hate.some((x) => x.toUpperCase() === toU)) return "hate";
  return "neutral";
}

function applyRelationMutation(
  file: PedRelationsFile,
  fromType: string,
  toType: string,
  level: RelationLevel,
  mutual = false,
): PedRelationsFile {
  const applyOne = (
    groups: PedRelationGroup[],
    src: string,
    dst: string,
    lvl: RelationLevel,
  ): PedRelationGroup[] => {
    const srcU = src.trim().toUpperCase();
    const dstU = dst.trim().toUpperCase();
    const next = groups.slice();
    const idx = next.findIndex((g) => g.ped_type.toUpperCase() === srcU);
    const base: PedRelationGroup =
      idx >= 0
        ? {
            ped_type: next[idx].ped_type,
            respect: next[idx].respect.filter((x) => x.toUpperCase() !== dstU),
            like: next[idx].like.filter((x) => x.toUpperCase() !== dstU),
            dislike: next[idx].dislike.filter((x) => x.toUpperCase() !== dstU),
            hate: next[idx].hate.filter((x) => x.toUpperCase() !== dstU),
          }
        : {
            ped_type: srcU,
            respect: [],
            like: [],
            dislike: [],
            hate: [],
          };

    if (lvl === "respect") base.respect.push(dstU);
    else if (lvl === "like") base.like.push(dstU);
    else if (lvl === "dislike") base.dislike.push(dstU);
    else if (lvl === "hate") base.hate.push(dstU);

    if (idx >= 0) next[idx] = base;
    else next.push(base);
    return next;
  };

  let groups = applyOne(file.groups, fromType, toType, level);
  if (mutual && fromType.toUpperCase() !== toType.toUpperCase()) {
    groups = applyOne(groups, toType, fromType, level);
  }
  return { ...file, groups };
}

interface DataPedRelationsPanelProps {
  selectedPedType: string;
  pedRelations: PedRelationsFile;
  onChangeRelations: (updater: (prev: PedRelationsFile) => PedRelationsFile) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type ViewMode = "faction" | "matrix";
type TargetFilter =
  | "all"
  | "gang"
  | "emg"
  | "civ"
  | "hostile"
  | "friendly"
  | "asymmetric";
type MatrixScope = "core" | "gangs" | "all";
type MatrixBrush = "cycle" | RelationLevel;

export function DataPedRelationsPanel({
  selectedPedType,
  pedRelations,
  onChangeRelations,
  notify,
}: DataPedRelationsPanelProps) {
  const [viewMode, setViewMode] = useState<ViewMode>("faction");
  const [activeClass, setActiveClass] = useState<string>(
    selectedPedType.trim().toUpperCase() || "CIVMALE",
  );
  const [targetSearch, setTargetSearch] = useState("");
  const [targetFilter, setTargetFilter] = useState<TargetFilter>("all");
  const [mutualMode, setMutualMode] = useState(false);

  // Matrix view state
  const [matrixScope, setMatrixScope] = useState<MatrixScope>("core");
  const [matrixBrush, setMatrixBrush] = useState<MatrixBrush>("cycle");
  const [hoverCell, setHoverCell] = useState<{ r: string; c: string } | null>(
    null,
  );

  // Add custom class modal/inline input
  const [newClassInput, setNewClassInput] = useState("");

  // Sync active class when user clicks another pedestrian in the left list
  useEffect(() => {
    const u = selectedPedType.trim().toUpperCase();
    if (u) setActiveClass(u);
  }, [selectedPedType]);

  // All known PedTypes (standard list + any custom ones in ped.dat)
  const allTypes = useMemo(() => {
    const map = new Map<string, PedTypeMeta>();
    for (const item of ALL_RELATION_PED_TYPES) {
      map.set(item.id, item);
    }
    for (const g of pedRelations.groups) {
      const u = g.ped_type.toUpperCase();
      if (!map.has(u)) {
        map.set(u, {
          id: u,
          shortLabel: u.slice(0, 4),
          label: `${u} (Custom)`,
          group: "special",
        });
      }
    }
    const selU = selectedPedType.trim().toUpperCase();
    if (selU && !map.has(selU)) {
      map.set(selU, {
        id: selU,
        shortLabel: selU.slice(0, 4),
        label: selU,
        group: "special",
      });
    }
    return Array.from(map.values());
  }, [pedRelations.groups, selectedPedType]);

  const activeGroup: PedRelationGroup = useMemo(() => {
    return (
      pedRelations.groups.find(
        (g) => g.ped_type.toUpperCase() === activeClass.toUpperCase(),
      ) ?? {
        ped_type: activeClass,
        respect: [],
        like: [],
        dislike: [],
        hate: [],
      }
    );
  }, [pedRelations.groups, activeClass]);

  const asymmetricTargets = useMemo(() => {
    const list: { target: string; forward: RelationLevel; backward: RelationLevel }[] = [];
    for (const t of allTypes) {
      if (t.id === activeClass) continue;
      const fwd = getRel(pedRelations, activeClass, t.id);
      const bwd = getRel(pedRelations, t.id, activeClass);
      if (fwd !== bwd) {
        list.push({ target: t.id, forward: fwd, backward: bwd });
      }
    }
    return list;
  }, [allTypes, pedRelations, activeClass]);

  const filteredTargets = useMemo(() => {
    const q = targetSearch.trim().toLowerCase();
    return allTypes.filter((t) => {
      const fwd = getRel(pedRelations, activeClass, t.id);
      const bwd = getRel(pedRelations, t.id, activeClass);
      if (targetFilter === "gang" && t.group !== "gang") return false;
      if (targetFilter === "emg" && t.group !== "emg") return false;
      if (targetFilter === "civ" && t.group !== "civ") return false;
      if (targetFilter === "hostile" && fwd !== "hate" && fwd !== "dislike") {
        return false;
      }
      if (targetFilter === "friendly" && fwd !== "respect" && fwd !== "like") {
        return false;
      }
      if (targetFilter === "asymmetric" && (t.id === activeClass || fwd === bwd)) {
        return false;
      }
      if (!q) return true;
      return (
        t.id.toLowerCase().includes(q) || t.label.toLowerCase().includes(q)
      );
    });
  }, [allTypes, pedRelations, activeClass, targetSearch, targetFilter]);

  const matrixTypes = useMemo(() => {
    if (matrixScope === "gangs") {
      return allTypes.filter((t) => t.group === "gang");
    }
    if (matrixScope === "core") {
      return allTypes.filter((t) => t.group !== "special");
    }
    return allTypes;
  }, [allTypes, matrixScope]);

  // Global diplomacy presets
  const applyPreset = (
    preset:
      | "vanilla_gangs"
      | "gang_peace"
      | "zero_tolerance"
      | "urban_chaos"
      | "civil_alliance",
  ) => {
    onChangeRelations((prev) => {
      let next = {
        ...prev,
        groups: prev.groups.map((g) => ({
          ped_type: g.ped_type,
          respect: [...g.respect],
          like: [...g.like],
          dislike: [...g.dislike],
          hate: [...g.hate],
        })),
      };

      if (preset === "vanilla_gangs") {
        for (const g1 of GANG_IDS) {
          for (const g2 of GANG_IDS) {
            next = applyRelationMutation(
              next,
              g1,
              g2,
              g1 === g2 ? "respect" : "hate",
              false,
            );
          }
        }
        notify("ok", "Guerra Vanilla entre as 10 gangues restaurada no ped.dat.");
      } else if (preset === "gang_peace") {
        for (const g1 of GANG_IDS) {
          for (const g2 of GANG_IDS) {
            next = applyRelationMutation(
              next,
              g1,
              g2,
              g1 === g2 ? "respect" : "neutral",
              false,
            );
          }
        }
        notify("ok", "Trégua geral aplicada: todas as 10 gangues agora convivem em paz.");
      } else if (preset === "zero_tolerance") {
        for (const target of ["CRIMINAL", "DEALER", ...GANG_IDS]) {
          next = applyRelationMutation(next, "COP", target, "hate", false);
          next = applyRelationMutation(next, target, "COP", "hate", false);
        }
        for (const ally of ["COP", "MEDIC", "FIREMAN"]) {
          next = applyRelationMutation(next, "COP", ally, "respect", false);
        }
        notify(
          "ok",
          "Tolerância Zero aplicada: Polícia agora combate todas as gangues, criminosos e traficantes.",
        );
      } else if (preset === "urban_chaos") {
        const coreIds = allTypes
          .filter((t) => t.group !== "special")
          .map((t) => t.id);
        for (const a of coreIds) {
          for (const b of coreIds) {
            next = applyRelationMutation(
              next,
              a,
              b,
              a === b ? "respect" : "hate",
              false,
            );
          }
        }
        notify("ok", "Caos Urbano ativado: todas as facções agora se odeiam mutuamente!");
      } else if (preset === "civil_alliance") {
        const allies = ["CIVMALE", "CIVFEMALE", "COP", "MEDIC", "FIREMAN"];
        for (const a of allies) {
          for (const b of allies) {
            next = applyRelationMutation(next, a, b, "respect", false);
          }
        }
        notify(
          "ok",
          "Aliança Civil aplicada: civis, polícia, médicos e bombeiros se respeitam.",
        );
      }
      return next;
    });
  };

  const handleSyncAllMutualForActive = () => {
    onChangeRelations((prev) => {
      let next = prev;
      for (const t of allTypes) {
        if (t.id === activeClass) continue;
        const fwd = getRel(next, activeClass, t.id);
        next = applyRelationMutation(next, t.id, activeClass, fwd, false);
      }
      return next;
    });
    notify(
      "ok",
      `Todas as relações de ${activeClass} agora são recíprocas nos dois sentidos.`,
    );
  };

  const handleClearActiveClass = () => {
    onChangeRelations((prev) => ({
      ...prev,
      groups: prev.groups.map((g) =>
        g.ped_type.toUpperCase() === activeClass.toUpperCase()
          ? { ped_type: g.ped_type, respect: [], like: [], dislike: [], hate: [] }
          : g,
      ),
    }));
    notify("ok", `Todas as atitudes de ${activeClass} foram limpas para Neutro.`);
  };

  const handleRemoveActiveClass = () => {
    onChangeRelations((prev) => ({
      ...prev,
      groups: prev.groups.filter(
        (g) => g.ped_type.toUpperCase() !== activeClass.toUpperCase(),
      ),
    }));
    notify("ok", `Bloco ${activeClass} removido de ped.dat.`);
  };

  const handleAddClass = () => {
    const clean = newClassInput.trim().toUpperCase().replace(/[^A-Z0-9_]/g, "");
    if (!clean) return;
    onChangeRelations((prev) => {
      if (prev.groups.some((g) => g.ped_type.toUpperCase() === clean)) {
        return prev;
      }
      return {
        ...prev,
        groups: [
          ...prev.groups,
          { ped_type: clean, respect: [], like: [], dislike: [], hate: [] },
        ],
      };
    });
    setActiveClass(clean);
    setNewClassInput("");
    notify("ok", `Classe ${clean} selecionada/adicionada em ped.dat.`);
  };

  const handleMatrixCellClick = (rowType: string, colType: string) => {
    const current = getRel(pedRelations, rowType, colType);
    const nextLvl: RelationLevel =
      matrixBrush === "cycle"
        ? CYCLE_ORDER[(CYCLE_ORDER.indexOf(current) + 1) % CYCLE_ORDER.length]
        : matrixBrush;
    onChangeRelations((prev) =>
      applyRelationMutation(prev, rowType, colType, nextLvl, mutualMode),
    );
  };

  const activeExistsInFile = pedRelations.groups.some(
    (g) => g.ped_type.toUpperCase() === activeClass.toUpperCase(),
  );

  return (
    <div className="space-y-4">
      {/* Top Bar: Mode Switch + Diplomacy Presets */}
      <section className="rounded-xl border border-purple-500/35 bg-gradient-to-b from-purple-950/25 to-zinc-900/50 p-3.5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h4 className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-purple-300">
              <HeartHandshake className="h-4 w-4" />
              Editor Avançado de Diplomacia &amp; Relações (data/ped.dat)
            </h4>
            <p className="mt-0.5 text-[11px] text-zinc-400">
              Controle quem respeita, simpatiza, desgosta ou ataca à vista em todo o
              estado de San Andreas.
            </p>
          </div>

          <div className="flex items-center gap-2">
            <label
              title="Quando ativo, alterar A -> B também aplica a mesma atitude em B -> A"
              className={`flex cursor-pointer items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-semibold transition ${
                mutualMode
                  ? "border-purple-400/70 bg-purple-500/25 text-purple-100"
                  : "border-zinc-700 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <input
                type="checkbox"
                checked={mutualMode}
                onChange={(e) => setMutualMode(e.target.checked)}
                className="accent-purple-500"
              />
              <ArrowLeftRight className="h-3.5 w-3.5" />
              Mútuo (2 vias)
            </label>

            <div className="flex overflow-hidden rounded-lg border border-zinc-700 text-[11px]">
              <button
                onClick={() => setViewMode("faction")}
                title="Modo detalhado: inspecione e edite a diplomacia de uma classe específica com todas as outras"
                className={`flex items-center gap-1.5 px-2.5 py-1 font-bold transition ${
                  viewMode === "faction"
                    ? "bg-purple-500 text-zinc-950"
                    : "bg-zinc-900 text-zinc-300 hover:bg-zinc-800"
                }`}
              >
                <LayoutList className="h-3.5 w-3.5" />
                Por Classe
              </button>
              <button
                onClick={() => setViewMode("matrix")}
                title="Modo tabela 2D: visualize e altere com cliques rápidos toda a matriz global de relações cruzadas"
                className={`flex items-center gap-1.5 px-2.5 py-1 font-bold transition ${
                  viewMode === "matrix"
                    ? "bg-purple-500 text-zinc-950"
                    : "bg-zinc-900 text-zinc-300 hover:bg-zinc-800"
                }`}
              >
                <Grid3X3 className="h-3.5 w-3.5" />
                Matriz 2D
              </button>
            </div>
          </div>
        </div>

        {/* Diplomacy Presets */}
        <div className="space-y-1.5 border-t border-zinc-800/80 pt-2.5">
          <div className="text-[10px] font-bold uppercase tracking-wider text-zinc-400">
            Cenários &amp; Predefinições de Diplomacia (1 Clique):
          </div>
          <div className="flex flex-wrap gap-1.5">
            <button
              onClick={() => applyPreset("vanilla_gangs")}
              title="Restaura os conflitos originais de GTA San Andreas: guerras entre Ballas, Grove Street, Vagos e outras facções rivais"
              className="flex items-center gap-1.5 rounded-lg border border-purple-500/40 bg-purple-500/12 px-2.5 py-1 text-[11px] font-bold text-purple-200 hover:bg-purple-500/25"
            >
              <Swords className="h-3.5 w-3.5" />
              Guerra Vanilla (10 Gangues)
            </button>
            <button
              onClick={() => applyPreset("gang_peace")}
              title="Aplica trégua geral: todas as 10 gangues passam a se respeitar mutuamente, sem tiroteios espontâneos nas ruas"
              className="flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/12 px-2.5 py-1 text-[11px] font-bold text-emerald-200 hover:bg-emerald-500/25"
            >
              <Sparkles className="h-3.5 w-3.5" />
              Trégua entre Gangues
            </button>
            <button
              onClick={() => applyPreset("zero_tolerance")}
              title="Polícia linha dura: viaturas e policiais a pé atacam à vista criminosos, traficantes e membros de gangues"
              className="flex items-center gap-1.5 rounded-lg border border-sky-500/40 bg-sky-500/12 px-2.5 py-1 text-[11px] font-bold text-sky-200 hover:bg-sky-500/25"
            >
              <Siren className="h-3.5 w-3.5" />
              Polícia Tolerância Zero
            </button>
            <button
              onClick={() => applyPreset("urban_chaos")}
              title="Caos generalizado: todas as classes e gangues de San Andreas odeiam-se mutuamente em combate de rua constante"
              className="flex items-center gap-1.5 rounded-lg border border-rose-500/45 bg-rose-500/12 px-2.5 py-1 text-[11px] font-bold text-rose-200 hover:bg-rose-500/25"
            >
              <Flame className="h-3.5 w-3.5" />
              Caos Urbano (Todos vs Todos)
            </button>
            <button
              onClick={() => applyPreset("civil_alliance")}
              title="Harmonia social: civis, polícia, paramédicos e bombeiros estabelecem respeito e cooperação mútua"
              className="flex items-center gap-1.5 rounded-lg border border-teal-500/40 bg-teal-500/12 px-2.5 py-1 text-[11px] font-bold text-teal-200 hover:bg-teal-500/25"
            >
              <Shield className="h-3.5 w-3.5" />
              Aliança Civil &amp; Serviços
            </button>
          </div>
        </div>
      </section>

      {/* VIEW 1: PER-FACTION DETAILED INSPECTOR */}
      {viewMode === "faction" && (
        <>
          {/* Active Faction Selector + Actions */}
          <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[11px] font-bold text-zinc-300">
                  Editando Classe:
                </span>
                <select
                  value={activeClass}
                  onChange={(e) => setActiveClass(e.target.value)}
                  className="rounded border border-purple-500/50 bg-zinc-950 px-2.5 py-1 font-mono text-xs font-bold text-purple-200 outline-none focus:border-purple-400"
                >
                  {allTypes.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.id} — {t.label}
                    </option>
                  ))}
                </select>
                {activeClass !== selectedPedType.trim().toUpperCase() && (
                  <button
                    onClick={() =>
                      setActiveClass(selectedPedType.trim().toUpperCase())
                    }
                    className="rounded border border-amber-500/40 bg-amber-500/15 px-2 py-1 text-[10px] font-bold text-amber-200 hover:bg-amber-500/25"
                  >
                    Voltar para {selectedPedType.toUpperCase()} (pedestre atual)
                  </button>
                )}
              </div>

              <div className="flex flex-wrap items-center gap-1.5">
                <div className="flex items-center gap-1">
                  <input
                    value={newClassInput}
                    onChange={(e) => setNewClassInput(e.target.value)}
                    onKeyDown={(e) => e.key === "Enter" && handleAddClass()}
                    placeholder="Nova classe (ex: DEALER)"
                    className="w-36 rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-100 placeholder-zinc-500 outline-none focus:border-purple-500"
                  />
                  <button
                    onClick={handleAddClass}
                    disabled={!newClassInput.trim()}
                    title="Adicionar nova classe ao ped.dat"
                    className="flex items-center gap-1 rounded border border-purple-500/40 bg-purple-500/20 px-2 py-1 text-[11px] font-bold text-purple-200 hover:bg-purple-500/30 disabled:opacity-40"
                  >
                    <Plus className="h-3.5 w-3.5" />
                    Add
                  </button>
                </div>

                <button
                  onClick={handleClearActiveClass}
                  title="Limpar todas as relações desta classe para Neutro"
                  className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[11px] font-semibold text-zinc-300 hover:bg-zinc-800"
                >
                  <Eraser className="h-3.5 w-3.5" />
                  Limpar
                </button>

                {activeExistsInFile && (
                  <button
                    onClick={handleRemoveActiveClass}
                    title="Remover bloco desta classe do arquivo ped.dat"
                    className="flex items-center gap-1 rounded border border-rose-500/40 bg-rose-500/10 px-2 py-1 text-[11px] font-semibold text-rose-300 hover:bg-rose-500/20"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    Remover
                  </button>
                )}
              </div>
            </div>

            {/* 4 Attitude Summary Buckets */}
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4">
              {(
                [
                  {
                    lvl: "respect" as const,
                    title: "Respeita (Aliados)",
                    items: activeGroup.respect,
                    boxCls: "border-emerald-500/35 bg-emerald-950/20",
                    headCls: "text-emerald-300",
                  },
                  {
                    lvl: "like" as const,
                    title: "Gosta (Amigáveis)",
                    items: activeGroup.like,
                    boxCls: "border-sky-500/35 bg-sky-950/20",
                    headCls: "text-sky-300",
                  },
                  {
                    lvl: "dislike" as const,
                    title: "Desgosta (Atrito)",
                    items: activeGroup.dislike,
                    boxCls: "border-amber-500/35 bg-amber-950/20",
                    headCls: "text-amber-300",
                  },
                  {
                    lvl: "hate" as const,
                    title: "Odeia (Ataca à vista)",
                    items: activeGroup.hate,
                    boxCls: "border-rose-500/40 bg-rose-950/25",
                    headCls: "text-rose-300",
                  },
                ]
              ).map((bucket) => (
                <div
                  key={bucket.lvl}
                  className={`rounded-lg border p-2.5 space-y-1.5 ${bucket.boxCls}`}
                >
                  <div
                    className={`flex items-center justify-between text-[11px] font-bold ${bucket.headCls}`}
                  >
                    <span className="flex items-center gap-1.5">
                      <RelationIcon level={bucket.lvl} className="h-3.5 w-3.5" />
                      {bucket.title}
                    </span>
                    <span className="font-mono text-[10px]">
                      {bucket.items.length}
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-1">
                    {bucket.items.length === 0 ? (
                      <span className="text-[10px] italic text-zinc-500">
                        Nenhuma classe
                      </span>
                    ) : (
                      bucket.items.map((name) => (
                        <button
                          key={name}
                          onClick={() =>
                            onChangeRelations((prev) =>
                              applyRelationMutation(
                                prev,
                                activeClass,
                                name,
                                "neutral",
                                mutualMode,
                              ),
                            )
                          }
                          title={`Clique para remover ${name} de ${bucket.title}`}
                          className={`flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono text-[10px] font-bold hover:opacity-80 ${
                            relationMeta(bucket.lvl).chipClass
                          }`}
                        >
                          {name}
                          <span className="opacity-60">×</span>
                        </button>
                      ))
                    )}
                  </div>
                </div>
              ))}
            </div>

            {/* Reciprocity Banner */}
            {asymmetricTargets.length > 0 && (
              <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
                <div className="flex items-center gap-2">
                  <ShieldAlert className="h-4 w-4 shrink-0 text-amber-400" />
                  <span>
                    <strong>{asymmetricTargets.length}</strong> relação(ões) de{" "}
                    <code className="font-bold">{activeClass}</code> não são
                    recíprocas (o outro lado sente diferente).
                  </span>
                </div>
                <button
                  onClick={handleSyncAllMutualForActive}
                  className="flex items-center gap-1 rounded bg-amber-500 px-2.5 py-1 text-[10px] font-bold text-zinc-950 hover:bg-amber-400"
                >
                  <ArrowLeftRight className="h-3 w-3" />
                  Tornar Todas Mútuas
                </button>
              </div>
            )}

            {/* Target Filters & Search */}
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <div className="relative min-w-[180px] flex-1">
                <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
                <input
                  value={targetSearch}
                  onChange={(e) => setTargetSearch(e.target.value)}
                  placeholder="Filtrar classe alvo (ex: GANG, COP, Ballas)..."
                  className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-purple-500"
                />
              </div>
              <div className="flex flex-wrap gap-1 text-[10px]">
                {(
                  [
                    ["all", "Todas", "Exibir todas as classes disponíveis de San Andreas"],
                    ["gang", "Gangues", "Filtrar apenas as 10 gangues de rua do estado"],
                    ["emg", "Emerg.", "Filtrar forças de segurança e serviços (Polícia, Médicos, Bombeiros)"],
                    ["civ", "Civis", "Filtrar pedestres civis comuns, criminosos e traficantes"],
                    ["hostile", "Conflitos", "Exibir apenas classes com relação de atrito ou ódio mortal"],
                    ["friendly", "Aliados", "Exibir apenas classes com relação amigável ou respeito"],
                    ["asymmetric", `Unilaterais (${asymmetricTargets.length})`, "Exibir relações onde a atitude não é mútua nos dois sentidos"],
                  ] as [TargetFilter, string, string][]
                ).map(([fk, lbl, hint]) => (
                  <button
                    key={fk}
                    onClick={() => setTargetFilter(fk)}
                    title={hint}
                    className={`rounded border px-2 py-0.5 font-semibold transition ${
                      targetFilter === fk
                        ? "border-purple-500/60 bg-purple-500/20 text-purple-200"
                        : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    {lbl}
                  </button>
                ))}
              </div>
            </div>

            {/* Interactive Target Cards with Bidirectional Indicator */}
            <div className="grid grid-cols-1 gap-2 lg:grid-cols-2">
              {filteredTargets.map((target) => {
                const fwd = getRel(pedRelations, activeClass, target.id);
                const bwd = getRel(pedRelations, target.id, activeClass);
                const isAsym = target.id !== activeClass && fwd !== bwd;
                const bwdMeta = relationMeta(bwd);

                return (
                  <div
                    key={target.id}
                    className={`flex items-center justify-between gap-2 rounded-lg border px-2.5 py-2 transition ${
                      isAsym
                        ? "border-amber-500/35 bg-zinc-950/90"
                        : "border-zinc-800 bg-zinc-950/80"
                    }`}
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        <span className="truncate font-mono text-xs font-bold text-zinc-100">
                          {target.id}
                        </span>
                        {target.id === activeClass && (
                          <span className="rounded bg-zinc-800 px-1 text-[9px] text-zinc-400">
                            própria classe
                          </span>
                        )}
                      </div>
                      <div className="truncate text-[10px] text-zinc-400">
                        {target.label}
                      </div>
                      {target.id !== activeClass && (
                        <div className="mt-1 flex items-center gap-1.5 text-[9px]">
                          <span className="text-zinc-500">Retorno ({target.id} →):</span>
                          <span
                            className={`flex items-center gap-0.5 rounded border px-1 py-px font-semibold ${bwdMeta.chipClass}`}
                          >
                            <RelationIcon level={bwd} className="h-2.5 w-2.5" />
                            {bwdMeta.shortLabel}
                          </span>
                          {isAsym && (
                            <button
                              onClick={() =>
                                onChangeRelations((prev) =>
                                  applyRelationMutation(
                                    prev,
                                    target.id,
                                    activeClass,
                                    fwd,
                                    false,
                                  ),
                                )
                              }
                              title={`Fazer ${target.id} também sentir "${relationMeta(fwd).shortLabel}" por ${activeClass}`}
                              className="flex items-center gap-0.5 rounded border border-amber-500/40 bg-amber-500/15 px-1 py-px font-bold text-amber-200 hover:bg-amber-500 hover:text-zinc-950"
                            >
                              <ArrowLeftRight className="h-2.5 w-2.5" />
                              Igualar
                            </button>
                          )}
                        </div>
                      )}
                    </div>

                    <div className="flex shrink-0 items-center gap-1">
                      {(
                        [
                          {
                            lvl: "respect" as const,
                            activeCls:
                              "border-emerald-400 bg-emerald-500 text-zinc-950",
                          },
                          {
                            lvl: "like" as const,
                            activeCls: "border-sky-400 bg-sky-500 text-zinc-950",
                          },
                          {
                            lvl: "neutral" as const,
                            activeCls: "border-zinc-500 bg-zinc-700 text-zinc-100",
                          },
                          {
                            lvl: "dislike" as const,
                            activeCls: "border-amber-400 bg-amber-500 text-zinc-950",
                          },
                          {
                            lvl: "hate" as const,
                            activeCls: "border-rose-400 bg-rose-500 text-zinc-950",
                          },
                        ]
                      ).map((btn) => (
                        <button
                          key={btn.lvl}
                          onClick={() =>
                            onChangeRelations((prev) =>
                              applyRelationMutation(
                                prev,
                                activeClass,
                                target.id,
                                btn.lvl,
                                mutualMode,
                              ),
                            )
                          }
                          title={relationMeta(btn.lvl).label}
                          className={`flex h-7 w-7 items-center justify-center rounded-md border transition ${
                            fwd === btn.lvl
                              ? btn.activeCls
                              : "border-zinc-800 bg-zinc-900 text-zinc-500 hover:border-zinc-700 hover:text-zinc-200"
                          }`}
                        >
                          <RelationIcon level={btn.lvl} className="h-3.5 w-3.5" />
                        </button>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        </>
      )}

      {/* VIEW 2: FULL INTERACTIVE 2D ACQUAINTANCE MATRIX */}
      {viewMode === "matrix" && (
        <section className="rounded-xl border border-zinc-800 bg-zinc-900/40 p-3.5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-1.5 text-[10px]">
              <span className="font-bold uppercase tracking-wider text-zinc-400">
                Pincel ao Clicar:
              </span>
              {(
                [
                  ["cycle", "Ciclar"],
                  ["respect", "Respeita"],
                  ["like", "Gosta"],
                  ["neutral", "Neutro"],
                  ["dislike", "Desgosta"],
                  ["hate", "Odeia"],
                ] as [MatrixBrush, string][]
              ).map(([bKey, bLabel]) => (
                <button
                  key={bKey}
                  onClick={() => setMatrixBrush(bKey)}
                  className={`flex items-center gap-1 rounded border px-2 py-1 font-bold transition ${
                    matrixBrush === bKey
                      ? bKey === "cycle"
                        ? "border-purple-400 bg-purple-500/25 text-purple-100"
                        : relationMeta(bKey).chipClass
                      : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {bKey !== "cycle" && (
                    <RelationIcon level={bKey} className="h-3 w-3" />
                  )}
                  {bLabel}
                </button>
              ))}
            </div>

            <div className="flex items-center gap-1 text-[10px]">
              {(
                [
                  ["core", "Principais (19×19)"],
                  ["gangs", "Só Gangues (10×10)"],
                  ["all", `Todas (${allTypes.length}×${allTypes.length})`],
                ] as [MatrixScope, string][]
              ).map(([sk, sl]) => (
                <button
                  key={sk}
                  onClick={() => setMatrixScope(sk)}
                  className={`rounded border px-2 py-1 font-semibold transition ${
                    matrixScope === sk
                      ? "border-amber-500/60 bg-amber-500/20 text-amber-200"
                      : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {sl}
                </button>
              ))}
            </div>
          </div>

          {hoverCell && (
            <div className="flex items-center gap-2 rounded border border-zinc-800 bg-zinc-950 px-2.5 py-1 text-[11px] text-zinc-300">
              <strong className="font-mono text-purple-300">{hoverCell.r}</strong>
              <span>em relação a</span>
              <strong className="font-mono text-amber-300">{hoverCell.c}</strong>
              <span>=</span>
              <span
                className={`flex items-center gap-1 rounded border px-1.5 py-px text-[10px] font-bold ${
                  relationMeta(getRel(pedRelations, hoverCell.r, hoverCell.c))
                    .chipClass
                }`}
              >
                <RelationIcon
                  level={getRel(pedRelations, hoverCell.r, hoverCell.c)}
                  className="h-3 w-3"
                />
                {relationMeta(getRel(pedRelations, hoverCell.r, hoverCell.c)).label}
              </span>
            </div>
          )}

          <div className="max-h-[460px] overflow-auto rounded-lg border border-zinc-800 bg-zinc-950">
            <table className="border-collapse text-[10px]">
              <thead className="sticky top-0 z-20 bg-zinc-900">
                <tr>
                  <th className="sticky left-0 z-30 border-b border-r border-zinc-800 bg-zinc-900 px-2 py-1.5 text-left font-mono text-[9px] text-zinc-400">
                    Origem \ Alvo
                  </th>
                  {matrixTypes.map((col) => (
                    <th
                      key={col.id}
                      title={`${col.id} — ${col.label}`}
                      className={`border-b border-zinc-800 px-1 py-1.5 text-center font-mono text-[9px] transition ${
                        hoverCell?.c === col.id
                          ? "bg-amber-500/20 text-amber-200"
                          : "text-zinc-400"
                      }`}
                    >
                      {col.shortLabel}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {matrixTypes.map((row) => (
                  <tr key={row.id}>
                    <td
                      title={`${row.id} — ${row.label}`}
                      className={`sticky left-0 z-10 border-b border-r border-zinc-800 px-2 py-1 font-mono text-[10px] font-bold whitespace-nowrap transition ${
                        hoverCell?.r === row.id
                          ? "bg-purple-500/20 text-purple-200"
                          : row.id === activeClass
                            ? "bg-zinc-900 text-amber-300"
                            : "bg-zinc-950 text-zinc-300"
                      }`}
                    >
                      {row.id}
                    </td>
                    {matrixTypes.map((col) => {
                      const lvl = getRel(pedRelations, row.id, col.id);
                      const meta = relationMeta(lvl);
                      const isCross =
                        hoverCell?.r === row.id || hoverCell?.c === col.id;
                      return (
                        <td
                          key={col.id}
                          onMouseEnter={() =>
                            setHoverCell({ r: row.id, c: col.id })
                          }
                          onMouseLeave={() => setHoverCell(null)}
                          className={`border-b border-r border-zinc-900 p-0.5 text-center ${
                            isCross ? "bg-zinc-900/60" : ""
                          }`}
                        >
                          <button
                            onClick={() => handleMatrixCellClick(row.id, col.id)}
                            title={`${row.id} → ${col.id}: ${meta.label} (clique para alterar)`}
                            className={`flex h-6 w-6 items-center justify-center rounded border transition ${meta.cellClass}`}
                          >
                            <RelationIcon level={lvl} className="h-3 w-3" />
                          </button>
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}
