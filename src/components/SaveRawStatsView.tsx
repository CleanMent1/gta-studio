import React, { useMemo, useState } from "react";
import { BarChart3, Filter, RotateCcw, Search } from "lucide-react";
import type { SaveGameData, SavePlayerStats } from "../api/savegameApi";
import rawStatDefsJson from "../data/statNames.json";

interface RawStatDef {
  id: number;
  kind: "float" | "int";
  name: string;
  cat: string;
}

const STAT_DEFS = rawStatDefsJson as RawStatDef[];

/** Bidirectional map between raw stat IDs and the named fields on `SavePlayerStats` so both views stay in sync! */
const NAMED_FLOAT_MAP: Record<number, keyof SavePlayerStats> = {
  0: "progress_made",
  1: "total_progress",
  21: "fat",
  22: "stamina",
  23: "muscle",
  24: "max_health_stat",
  25: "sex_appeal",
  68: "respect",
  69: "weapon_pistol",
  70: "weapon_silenced",
  71: "weapon_deagle",
  72: "weapon_shotgun",
  73: "weapon_sawnoff",
  74: "weapon_spas12",
  75: "weapon_uzi",
  76: "weapon_mp5",
  77: "weapon_ak47",
  78: "weapon_m4",
  79: "weapon_rifle",
};

const NAMED_INT_MAP: Record<number, keyof SavePlayerStats> = {
  160: "driving_skill",
  223: "flying_skill",
  225: "lung_capacity",
  229: "bike_skill",
  230: "cycling_skill",
  231: "luck",
  252: "gf_denise",
  253: "gf_michelle",
  254: "gf_helena",
  255: "gf_barbara",
  256: "gf_katie",
  257: "gf_millie",
};

interface SaveRawStatsViewProps {
  data: SaveGameData;
  initialData: SaveGameData | null;
  onChangeRawStat: (
    kind: "float" | "int",
    statId: number,
    value: number,
    namedKey?: keyof SavePlayerStats
  ) => void;
}

export const SaveRawStatsView: React.FC<SaveRawStatsViewProps> = ({
  data,
  initialData,
  onChangeRawStat,
}) => {
  const [search, setSearch] = useState("");
  const [catFilter, setCatFilter] = useState<string>("all");
  const [kindFilter, setKindFilter] = useState<"all" | "float" | "int">("all");
  const [onlyNonZero, setOnlyNonZero] = useState(false);
  const [onlyModified, setOnlyModified] = useState(false);

  const floats = data.raw_float_stats ?? [];
  const ints = data.raw_int_stats ?? [];
  const initFloats = initialData?.raw_float_stats ?? [];
  const initInts = initialData?.raw_int_stats ?? [];

  const categories = useMemo(
    () => Array.from(new Set(STAT_DEFS.map((s) => s.cat))),
    []
  );

  const getValue = (def: RawStatDef, srcFloats: number[], srcInts: number[]): number => {
    if (def.kind === "float") return srcFloats[def.id] ?? 0;
    return srcInts[def.id - 120] ?? 0;
  };

  const rows = useMemo(() => {
    const q = search.trim().toLowerCase();
    return STAT_DEFS.filter((def) => {
      if (catFilter !== "all" && def.cat !== catFilter) return false;
      if (kindFilter !== "all" && def.kind !== kindFilter) return false;
      const val = getValue(def, floats, ints);
      const orig = getValue(def, initFloats, initInts);
      const modified = Math.abs(val - orig) > 1e-4;
      if (onlyNonZero && Math.abs(val) < 1e-6) return false;
      if (onlyModified && !modified) return false;
      if (q) {
        if (!def.name.toLowerCase().includes(q) && !String(def.id).includes(q) && !def.cat.toLowerCase().includes(q)) {
          return false;
        }
      }
      return true;
    });
  }, [search, catFilter, kindFilter, onlyNonZero, onlyModified, floats, ints, initFloats, initInts]);

  const modifiedCount = useMemo(() => {
    let c = 0;
    for (const def of STAT_DEFS) {
      const val = getValue(def, floats, ints);
      const orig = getValue(def, initFloats, initInts);
      if (Math.abs(val - orig) > 1e-4) c++;
    }
    return c;
  }, [floats, ints, initFloats, initInts]);

  return (
    <div className="space-y-3">
      {/* Filter Toolbar */}
      <div className="rounded-xl border border-zinc-800 bg-zinc-900/70 p-3 space-y-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <BarChart3 className="w-4 h-4 text-amber-400" />
            <span className="text-xs font-bold text-zinc-100">
              Tabela Completa de Stats Brutos (Block 16 — {STAT_DEFS.length} stats oficiais de stats.dat)
            </span>
          </div>
          <div className="flex items-center gap-2 text-[11px] font-mono">
            <span className="text-zinc-400">Exibindo: {rows.length}</span>
            {modifiedCount > 0 && (
              <span className="rounded bg-amber-500/20 border border-amber-500/40 px-2 py-0.5 text-amber-300 font-semibold">
                {modifiedCount} modificado(s)
              </span>
            )}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative flex-1 min-w-[200px]">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Buscar por nome ou ID (ex.: Jump, Gambling, Wasted, 160, Distance)..."
              className="w-full rounded-lg border border-zinc-800 bg-zinc-950 pl-8 pr-3 py-1.5 text-xs text-zinc-200 focus:outline-none focus:border-amber-500/60"
            />
          </div>

          <select
            value={catFilter}
            onChange={(e) => setCatFilter(e.target.value)}
            className="rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200"
          >
            <option value="all">Todas as categorias</option>
            {categories.map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </select>

          <select
            value={kindFilter}
            onChange={(e) => setKindFilter(e.target.value as "all" | "float" | "int")}
            className="rounded-lg border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-200"
          >
            <option value="all">Float + Int</option>
            <option value="float">Float (0–81)</option>
            <option value="int">Int (120–337)</option>
          </select>

          <button
            type="button"
            onClick={() => setOnlyNonZero((v) => !v)}
            className={`px-2.5 py-1.5 rounded-lg text-[11px] font-semibold border transition flex items-center gap-1 ${
              onlyNonZero
                ? "border-sky-400 bg-sky-500/20 text-sky-200"
                : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Filter className="w-3 h-3" /> Só ≠ 0
          </button>

          <button
            type="button"
            onClick={() => setOnlyModified((v) => !v)}
            className={`px-2.5 py-1.5 rounded-lg text-[11px] font-semibold border transition ${
              onlyModified
                ? "border-amber-400 bg-amber-500/20 text-amber-200"
                : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
            }`}
          >
            Modificados ({modifiedCount})
          </button>
        </div>
      </div>

      {/* Table */}
      <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 overflow-hidden">
        <div className="max-h-[540px] overflow-y-auto divide-y divide-zinc-800/60">
          <div className="sticky top-0 z-10 grid grid-cols-12 gap-2 bg-zinc-950 px-3 py-2 text-[10px] font-bold uppercase tracking-wider text-zinc-500 border-b border-zinc-800">
            <div className="col-span-1">ID</div>
            <div className="col-span-1">Tipo</div>
            <div className="col-span-5">Stat (stats.dat)</div>
            <div className="col-span-2">Categoria</div>
            <div className="col-span-3 text-right">Valor</div>
          </div>

          {rows.map((def) => {
            const val = getValue(def, floats, ints);
            const orig = getValue(def, initFloats, initInts);
            const modified = Math.abs(val - orig) > 1e-4;
            const namedKey =
              def.kind === "float" ? NAMED_FLOAT_MAP[def.id] : NAMED_INT_MAP[def.id];

            return (
              <div
                key={def.id}
                className={`grid grid-cols-12 gap-2 items-center px-3 py-1.5 text-xs transition ${
                  modified ? "bg-amber-500/10" : "hover:bg-zinc-800/30"
                }`}
              >
                <div className="col-span-1 font-mono text-[11px] text-zinc-500">
                  #{def.id}
                </div>
                <div className="col-span-1">
                  <span
                    className={`rounded px-1.5 py-0.5 font-mono text-[9px] font-bold uppercase ${
                      def.kind === "float"
                        ? "bg-sky-500/15 text-sky-300"
                        : "bg-purple-500/15 text-purple-300"
                    }`}
                  >
                    {def.kind}
                  </span>
                </div>
                <div className="col-span-5 text-zinc-200 truncate" title={def.name}>
                  {def.name}
                </div>
                <div className="col-span-2 text-[10px] text-zinc-500 truncate">
                  {def.cat}
                </div>
                <div className="col-span-3 flex items-center justify-end gap-1.5">
                  <input
                    type="number"
                    step={def.kind === "float" ? "any" : 1}
                    value={
                      def.kind === "float"
                        ? Number.isFinite(val)
                          ? Number(val.toFixed(3))
                          : 0
                        : Math.trunc(val)
                    }
                    onChange={(e) => {
                      const parsed =
                        def.kind === "float"
                          ? parseFloat(e.target.value)
                          : parseInt(e.target.value, 10);
                      onChangeRawStat(
                        def.kind,
                        def.id,
                        Number.isFinite(parsed) ? parsed : 0,
                        namedKey
                      );
                    }}
                    className={`w-32 rounded border px-2 py-1 text-right font-mono text-xs focus:outline-none ${
                      modified
                        ? "border-amber-400 bg-zinc-950 text-amber-200"
                        : "border-zinc-800 bg-zinc-950 text-zinc-100 focus:border-amber-500/60"
                    }`}
                  />
                  {modified && (
                    <button
                      type="button"
                      onClick={() => onChangeRawStat(def.kind, def.id, orig, namedKey)}
                      className="p-1 rounded text-zinc-400 hover:bg-zinc-800 hover:text-amber-300"
                      title={`Reverter para ${orig}`}
                    >
                      <RotateCcw className="w-3 h-3" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}

          {rows.length === 0 && (
            <div className="p-6 text-center text-xs text-zinc-500">
              Nenhum stat encontrado para os filtros aplicados.
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
