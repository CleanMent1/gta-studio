import React, { useState, useEffect, useMemo, useCallback } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import {
  Building2,
  Users,
  Car,
  Clock,
  Sun,
  Moon,
  Search,
  Save,
  RotateCcw,
  Sparkles,
  AlertTriangle,
  CheckCircle2,
  Copy,
  Sliders,
  ShieldAlert,
  Flame,
  TrendingUp,
  RefreshCw,
  FolderSync,
} from "lucide-react";
import {
  dataApi,
  PopCycleFile,
  PopCycleTimeRow,
} from "../api/dataApi";

interface DataPopCycleEditorProps {
  onNotify?: (message: string, type: "success" | "error" | "info") => void;
}

// Canonical demographic metadata with Portuguese names, icons & descriptions
interface DemographicMeta {
  key: keyof Omit<
    PopCycleTimeRow,
    | "slot_index"
    | "time_label"
    | "max_peds"
    | "max_cars"
    | "dealers_pct"
    | "gang_pct"
    | "cops_pct"
    | "other_pct"
  >;
  labelPt: string;
  descPt: string;
  color: string;
}

const DEMOGRAPHICS: DemographicMeta[] = [
  {
    key: "workers",
    labelPt: "Trabalhadores",
    descPt: "Operários de construção, mecânicos e frentistas",
    color: "text-amber-400 border-amber-500/30 bg-amber-500/10",
  },
  {
    key: "business",
    labelPt: "Executivos",
    descPt: "Empresários de terno, secretárias e advogados",
    color: "text-blue-400 border-blue-500/30 bg-blue-500/10",
  },
  {
    key: "clubbers",
    labelPt: "Baladeiros",
    descPt: "Jovens festeiros, frequentadores de boates e bares",
    color: "text-pink-400 border-pink-500/30 bg-pink-500/10",
  },
  {
    key: "farmers",
    labelPt: "Fazendeiros",
    descPt: "Agricultores, caipiras e moradores do interior",
    color: "text-lime-400 border-lime-500/30 bg-lime-500/10",
  },
  {
    key: "beachfolk",
    labelPt: "Banhistas",
    descPt: "Pessoas de trajes de banho, patinadores e surfistas",
    color: "text-cyan-400 border-cyan-500/30 bg-cyan-500/10",
  },
  {
    key: "parkfolk",
    labelPt: "Parques & Lazer",
    descPt: "Pedestres caminhando, esportistas e corredores",
    color: "text-emerald-400 border-emerald-500/30 bg-emerald-500/10",
  },
  {
    key: "casual_rich",
    labelPt: "Classe Alta",
    descPt: "Residentes nobres, roupas caras e grifes",
    color: "text-yellow-400 border-yellow-500/30 bg-yellow-500/10",
  },
  {
    key: "casual_average",
    labelPt: "Classe Média",
    descPt: "Cidadãos comuns e pedestres de padrão urbano regular",
    color: "text-sky-400 border-sky-500/30 bg-sky-500/10",
  },
  {
    key: "casual_poor",
    labelPt: "Classe Baixa",
    descPt: "Moradores de bairros periféricos e habitações populares",
    color: "text-orange-400 border-orange-500/30 bg-orange-500/10",
  },
  {
    key: "prozzies",
    labelPt: "Profissionais Noturnas",
    descPt: "Mulheres da noite presentes em áreas específicas",
    color: "text-rose-400 border-rose-500/30 bg-rose-500/10",
  },
  {
    key: "criminals",
    labelPt: "Criminosos Comuns",
    descPt: "Ladrões, batedores de carteira e foragidos",
    color: "text-red-400 border-red-500/30 bg-red-500/10",
  },
  {
    key: "golfers",
    labelPt: "Golfistas",
    descPt: "Jogadores em clubes e campos de golfe",
    color: "text-teal-400 border-teal-500/30 bg-teal-500/10",
  },
  {
    key: "servants",
    labelPt: "Serventes / Empregados",
    descPt: "Mordomos, motoristas e ajudantes de mansões",
    color: "text-purple-400 border-purple-500/30 bg-purple-500/10",
  },
  {
    key: "aircrew",
    labelPt: "Tripulação Aérea",
    descPt: "Pilotos de avião e aeromoças em trânsito",
    color: "text-indigo-400 border-indigo-500/30 bg-indigo-500/10",
  },
  {
    key: "entertainers",
    labelPt: "Artistas / Turistas",
    descPt: "Atores, músicos, ilusionistas e turistas de cassino",
    color: "text-fuchsia-400 border-fuchsia-500/30 bg-fuchsia-500/10",
  },
  {
    key: "oot_fact",
    labelPt: "Operários Rurais",
    descPt: "Trabalhadores de indústrias e fábricas fora da cidade",
    color: "text-stone-400 border-stone-500/30 bg-stone-500/10",
  },
  {
    key: "desertfolk",
    labelPt: "Povo do Deserto",
    descPt: "Mochileiros, nômades e moradores do deserto",
    color: "text-amber-300 border-amber-400/30 bg-amber-400/10",
  },
  {
    key: "aircrew_runway",
    labelPt: "Pessoal de Pista",
    descPt: "Técnicos de solo e mecânicos de aeronaves na pista",
    color: "text-blue-300 border-blue-400/30 bg-blue-400/10",
  },
];

export const DataPopCycleEditor: React.FC<DataPopCycleEditorProps> = ({
  onNotify,
}) => {
  const [fileData, setFileData] = useState<PopCycleFile | null>(null);
  const [initialData, setInitialData] = useState<PopCycleFile | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [saving, setSaving] = useState<boolean>(false);
  const [preferModLoader, setPreferModLoader] = useState<boolean>(true);

  // Navigation states
  const [selectedZoneKey, setSelectedZoneKey] = useState<string>("BUSINESS");
  const [selectedSchedule, setSelectedSchedule] = useState<"Weekday" | "Weekend">("Weekday");
  const [selectedSlotIndex, setSelectedSlotIndex] = useState<number>(6); // Noon (12:00) default
  const [searchZone, setSearchZone] = useState<string>("");
  const [showActiveOnly, setShowActiveOnly] = useState<boolean>(false);

  // Load file on mount or when preferModLoader changes
  const loadData = useCallback(
    async (fromModLoader: boolean) => {
      setLoading(true);
      try {
        const res = await dataApi.loadPopCycle(fromModLoader);
        setFileData(res);
        setInitialData(JSON.parse(JSON.stringify(res)));
        if (res.zones.length > 0 && !res.zones.some((z) => z.zone_key === selectedZoneKey)) {
          setSelectedZoneKey(res.zones[0].zone_key);
        }
      } catch (err) {
        console.error("Erro ao carregar popcycle.dat:", err);
        onNotify?.(`Erro ao carregar popcycle.dat: ${String(err)}`, "error");
      } finally {
        setLoading(false);
      }
    },
    [onNotify, selectedZoneKey]
  );

  useEffect(() => {
    loadData(preferModLoader);
  }, [loadData, preferModLoader]);

  // Active zone
  const activeZone = useMemo(() => {
    if (!fileData) return null;
    return fileData.zones.find((z) => z.zone_key === selectedZoneKey) ?? fileData.zones[0] ?? null;
  }, [fileData, selectedZoneKey]);

  // Active schedule rows (12 items)
  const activeRows = useMemo(() => {
    if (!activeZone) return [];
    return selectedSchedule === "Weekend"
      ? activeZone.weekend.rows
      : activeZone.weekday.rows;
  }, [activeZone, selectedSchedule]);

  // Active row (selected time slot)
  const activeRow = useMemo(() => {
    return activeRows[selectedSlotIndex] ?? activeRows[0] ?? null;
  }, [activeRows, selectedSlotIndex]);

  // Calculate civilian sum for active row
  const activeCivilianSum = useMemo(() => {
    if (!activeRow) return 0;
    return DEMOGRAPHICS.reduce((acc, d) => acc + (activeRow[d.key] as number || 0), 0);
  }, [activeRow]);

  // Filtered zones list for sidebar
  const filteredZones = useMemo(() => {
    if (!fileData) return [];
    const query = searchZone.trim().toLowerCase();
    if (!query) return fileData.zones;
    return fileData.zones.filter(
      (z) =>
        z.zone_key.toLowerCase().includes(query) ||
        z.label_pt.toLowerCase().includes(query) ||
        z.description_pt.toLowerCase().includes(query)
    );
  }, [fileData, searchZone]);

  // Mutate current row field
  const updateActiveRow = useCallback(
    (field: keyof PopCycleTimeRow, value: number) => {
      if (!fileData || !activeZone) return;
      const safeVal = Math.max(0, Math.round(value));
      setFileData((prev) => {
        if (!prev) return null;
        const newZones = prev.zones.map((z) => {
          if (z.zone_key !== activeZone.zone_key) return z;
          const targetSched = selectedSchedule === "Weekend" ? z.weekend : z.weekday;
          const newRows = targetSched.rows.map((r, idx) => {
            if (idx !== selectedSlotIndex) return r;
            return { ...r, [field]: safeVal };
          });
          return selectedSchedule === "Weekend"
            ? { ...z, weekend: { ...z.weekend, rows: newRows } }
            : { ...z, weekday: { ...z.weekday, rows: newRows } };
        });
        return { ...prev, zones: newZones };
      });
    },
    [fileData, activeZone, selectedSchedule, selectedSlotIndex]
  );

  // Normalize civilian demographic percentages to 100%
  const normalizeCivilians = useCallback(() => {
    if (!activeRow || activeCivilianSum === 0 || activeCivilianSum === 100) return;
    const scale = 100 / activeCivilianSum;

    if (!fileData || !activeZone) return;
    setFileData((prev) => {
      if (!prev) return null;
      const newZones = prev.zones.map((z) => {
        if (z.zone_key !== activeZone.zone_key) return z;
        const targetSched = selectedSchedule === "Weekend" ? z.weekend : z.weekday;
        const newRows = targetSched.rows.map((r, idx) => {
          if (idx !== selectedSlotIndex) return r;
          const updated: PopCycleTimeRow = { ...r };
          let sum = 0;
          for (const d of DEMOGRAPHICS) {
            const rawVal = r[d.key] as number;
            const scaled = Math.round(rawVal * scale);
            (updated as unknown as Record<string, number>)[d.key] = scaled;
            sum += scaled;
          }
          const diff = 100 - sum;
          if (diff !== 0) {
            // Adjust largest category or casual_average
            updated.casual_average = Math.max(0, updated.casual_average + diff);
          }
          return updated;
        });
        return selectedSchedule === "Weekend"
          ? { ...z, weekend: { ...z.weekend, rows: newRows } }
          : { ...z, weekday: { ...z.weekday, rows: newRows } };
      });
      return { ...prev, zones: newZones };
    });
    onNotify?.("Valores demográficos normalizados para somar exatamente 100%!", "success");
  }, [activeRow, activeCivilianSum, fileData, activeZone, selectedSchedule, selectedSlotIndex, onNotify]);

  // Copy current time slot configuration to ALL 12 slots in the active zone
  const copySlotToAll = useCallback(() => {
    if (!activeRow || !fileData || !activeZone) return;
    setFileData((prev) => {
      if (!prev) return null;
      const newZones = prev.zones.map((z) => {
        if (z.zone_key !== activeZone.zone_key) return z;
        const targetSched = selectedSchedule === "Weekend" ? z.weekend : z.weekday;
        const newRows = targetSched.rows.map((r, idx) => ({
          ...activeRow,
          slot_index: idx,
          time_label: r.time_label,
        }));
        return selectedSchedule === "Weekend"
          ? { ...z, weekend: { ...z.weekend, rows: newRows } }
          : { ...z, weekday: { ...z.weekday, rows: newRows } };
      });
      return { ...prev, zones: newZones };
    });
    onNotify?.(`Configuração do horário ${activeRow.time_label} replicada para todos os 12 horários da zona!`, "info");
  }, [activeRow, fileData, activeZone, selectedSchedule, onNotify]);

  // Copy Weekday schedule to Weekend schedule (or vice versa)
  const copySchedule = useCallback(
    (direction: "weekday_to_weekend" | "weekend_to_weekday") => {
      if (!fileData || !activeZone) return;
      setFileData((prev) => {
        if (!prev) return null;
        const newZones = prev.zones.map((z) => {
          if (z.zone_key !== activeZone.zone_key) return z;
          if (direction === "weekday_to_weekend") {
            return {
              ...z,
              weekend: {
                ...z.weekend,
                rows: z.weekday.rows.map((r) => ({ ...r })),
              },
            };
          } else {
            return {
              ...z,
              weekday: {
                ...z.weekday,
                rows: z.weekend.rows.map((r) => ({ ...r })),
              },
            };
          }
        });
        return { ...prev, zones: newZones };
      });
      onNotify?.(
        direction === "weekday_to_weekend"
          ? "Programação de Dias Úteis copiada para Fim de Semana!"
          : "Programação de Fim de Semana copiada para Dias Úteis!",
        "info"
      );
    },
    [fileData, activeZone, onNotify]
  );

  // Apply quick presets to active zone
  const applyPreset = useCallback(
    (presetName: "rush_hour" | "high_police" | "gang_war" | "ghost_town" | "nightlife") => {
      if (!fileData || !activeZone) return;
      setFileData((prev) => {
        if (!prev) return null;
        const newZones = prev.zones.map((z) => {
          if (z.zone_key !== activeZone.zone_key) return z;
          const targetSched = selectedSchedule === "Weekend" ? z.weekend : z.weekday;
          const newRows = targetSched.rows.map((r) => {
            const row = { ...r };
            if (presetName === "rush_hour") {
              row.max_peds = Math.min(45, Math.round(row.max_peds * 1.5) || 25);
              row.max_cars = Math.min(35, Math.round(row.max_cars * 1.5) || 22);
              row.other_pct = 90;
            } else if (presetName === "high_police") {
              row.cops_pct = 85;
              row.dealers_pct = 0;
              row.gang_pct = 0;
            } else if (presetName === "gang_war") {
              row.gang_pct = 95;
              row.dealers_pct = 60;
              row.cops_pct = 5;
              row.criminals = Math.min(100, row.criminals + 40);
            } else if (presetName === "ghost_town") {
              row.max_peds = 1;
              row.max_cars = 1;
              row.cops_pct = 0;
              row.dealers_pct = 0;
              row.gang_pct = 0;
            } else if (presetName === "nightlife") {
              if (row.slot_index >= 9 || row.slot_index <= 2) {
                row.max_peds = 30;
                row.max_cars = 25;
                row.clubbers = 50;
                row.prozzies = 30;
                row.dealers_pct = 35;
              }
            }
            return row;
          });
          return selectedSchedule === "Weekend"
            ? { ...z, weekend: { ...z.weekend, rows: newRows } }
            : { ...z, weekday: { ...z.weekday, rows: newRows } };
        });
        return { ...prev, zones: newZones };
      });
      onNotify?.(`Preset "${presetName}" aplicado com sucesso à zona atual!`, "success");
    },
    [fileData, activeZone, selectedSchedule, onNotify]
  );

  // Undo changes
  const handleUndo = useCallback(() => {
    if (!initialData) return;
    setFileData(JSON.parse(JSON.stringify(initialData)));
    onNotify?.("Alterações revertidas para o estado original carregado.", "info");
  }, [initialData, onNotify]);

  // Save to ModLoader
  const handleSaveModLoader = useCallback(async () => {
    if (!fileData) return;
    setSaving(true);
    try {
      const res = await dataApi.savePopCycleModLoader(fileData);
      const savedPath = res.saved_files[0] ?? "modloader/gta-studio/data/popcycle.dat";
      setFileData((prev) =>
        prev
          ? {
              ...prev,
              modloader_path: savedPath,
              loaded_from_modloader: true,
            }
          : null
      );
      setInitialData(JSON.parse(JSON.stringify(fileData)));
      onNotify?.(
        `popcycle.dat salvo com sucesso no ModLoader! (${savedPath})`,
        "success"
      );
    } catch (err) {
      console.error("Erro ao salvar no ModLoader:", err);
      onNotify?.(`Erro ao salvar no ModLoader: ${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  }, [fileData, onNotify]);

  // Save Direct (.bak)
  const handleSaveDirect = useCallback(async () => {
    if (!fileData) return;
    if (!(await confirmGameWrite("data/popcycle.dat"))) return;
    setSaving(true);
    try {
      const backupPath = await dataApi.savePopCycleDirect(fileData);
      setInitialData(JSON.parse(JSON.stringify(fileData)));
      onNotify?.(
        `popcycle.dat salvo diretamente em data/! Backup criado em: ${backupPath}`,
        "success"
      );
    } catch (err) {
      console.error("Erro ao salvar direto:", err);
      onNotify?.(`Erro ao salvar direto: ${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  }, [fileData, onNotify]);

  // Has unsaved changes
  const hasChanges = useMemo(() => {
    if (!fileData || !initialData) return false;
    return JSON.stringify(fileData) !== JSON.stringify(initialData);
  }, [fileData, initialData]);

  if (loading) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-12 text-slate-400">
        <RefreshCw className="w-8 h-8 animate-spin text-purple-400 mb-4" />
        <p className="text-sm font-medium">Carregando ciclo populacional (popcycle.dat)...</p>
      </div>
    );
  }

  if (!fileData || !activeZone || !activeRow) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-12 text-slate-400">
        <AlertTriangle className="w-10 h-10 text-amber-400 mb-3" />
        <p className="text-sm">Arquivo popcycle.dat não encontrado ou vazio.</p>
      </div>
    );
  }

  return (
    <div className="flex-1 flex flex-col h-full bg-slate-950 text-slate-100 overflow-hidden select-none">
      {/* Top Application Bar */}
      <div className="h-14 border-b border-slate-800 bg-slate-900/80 px-4 flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-9 h-9 rounded-lg bg-gradient-to-br from-purple-500/20 to-indigo-600/30 border border-purple-500/30 flex items-center justify-center text-purple-400 shrink-0">
            <Building2 className="w-5 h-5" />
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="font-semibold text-sm text-slate-100 truncate">
                Ciclo de População & Tráfego
              </h2>
              <span className="text-xs px-2 py-0.5 rounded font-mono bg-purple-500/10 text-purple-300 border border-purple-500/20">
                popcycle.dat
              </span>
              <button
                onClick={() => setPreferModLoader((prev) => !prev)}
                title="Alternar entre carregar versão do ModLoader ou original de data/"
                className={`text-xs px-2 py-0.5 rounded font-medium flex items-center gap-1 transition ${
                  fileData.loaded_from_modloader
                    ? "bg-emerald-500/10 text-emerald-300 border border-emerald-500/20 hover:bg-emerald-500/20"
                    : "bg-slate-800 text-slate-400 border border-slate-700 hover:text-slate-200"
                }`}
              >
                <FolderSync className="w-3 h-3" />
                {fileData.loaded_from_modloader ? "ModLoader Ativo" : "data/ original"}
              </button>
            </div>
            <p className="text-xs text-slate-400 truncate">
              {fileData.zones.length} Zonas Urbanas • 480 Linhas de Horário • 24 Colunas Exatas
            </p>
          </div>
        </div>

        {/* Global Action Buttons */}
        <div className="flex items-center gap-2 shrink-0">
          {/* Schedule Toggle */}
          <div className="flex items-center bg-slate-950 p-1 rounded-lg border border-slate-800">
            <button
              onClick={() => setSelectedSchedule("Weekday")}
              title="Cronograma de tráfego e pedestres de segunda a sexta-feira para esta zona urbana (popcycle.dat)"
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                selectedSchedule === "Weekday"
                  ? "bg-purple-600 text-white shadow-sm"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Sun className="w-3.5 h-3.5" />
              Dia Útil (Seg–Sex)
            </button>
            <button
              onClick={() => setSelectedSchedule("Weekend")}
              title="Cronograma diferenciado para sábados e domingos com maior fluxo de lazer, baladas e turismo (popcycle.dat)"
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                selectedSchedule === "Weekend"
                  ? "bg-indigo-600 text-white shadow-sm"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Moon className="w-3.5 h-3.5" />
              Fim de Semana (Sáb–Dom)
            </button>
          </div>

          <div className="h-5 w-px bg-slate-800" />

          {/* Undo */}
          <button
            onClick={handleUndo}
            disabled={!hasChanges}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-slate-800 bg-slate-900 hover:bg-slate-800 text-slate-300 disabled:opacity-40 text-xs transition"
            title="Desfazer alterações não salvas"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            Desfazer
          </button>

          {/* Save Direct */}
          <button
            onClick={handleSaveDirect}
            disabled={saving || !hasChanges}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-amber-600/40 bg-amber-500/10 hover:bg-amber-500/20 text-amber-300 disabled:opacity-40 text-xs font-medium transition"
            title="Salvar diretamente em data/ com backup .bak automático"
          >
            <Save className="w-3.5 h-3.5" />
            Salvar no jogo
          </button>

          {/* Save ModLoader */}
          <button
            onClick={handleSaveModLoader}
            disabled={saving || !hasChanges}
            className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white shadow-sm disabled:opacity-40 text-xs font-medium transition"
            title="Salvar isolado e seguro no ModLoader (gta-studio/data/popcycle.dat)"
          >
            <FolderSync className="w-3.5 h-3.5" />
            Salvar no ModLoader
          </button>
        </div>
      </div>

      {/* Main Workspace Body */}
      <div className="flex-1 flex overflow-hidden">
        {/* Left Sidebar: 20 City Zones */}
        <div className="w-72 border-r border-slate-800 bg-slate-900/40 flex flex-col shrink-0">
          {/* Search Box */}
          <div className="p-3 border-b border-slate-800/80">
            <div className="relative">
              <Search className="w-4 h-4 text-slate-500 absolute left-2.5 top-2.5" />
              <input
                type="text"
                placeholder="Buscar zonas (ex: Gangland, Praia)..."
                value={searchZone}
                onChange={(e) => setSearchZone(e.target.value)}
                className="w-full bg-slate-950 border border-slate-800 rounded-lg pl-8 pr-3 py-1.5 text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-purple-500 transition"
              />
            </div>
          </div>

          {/* Zones List */}
          <div className="flex-1 overflow-y-auto p-2 space-y-1">
            {filteredZones.map((z) => {
              const isSelected = z.zone_key === selectedZoneKey;
              // Compute avg peds and cars for quick badge preview
              const sched = selectedSchedule === "Weekend" ? z.weekend : z.weekday;
              const avgPeds = Math.round(
                sched.rows.reduce((acc, r) => acc + r.max_peds, 0) / (sched.rows.length || 1)
              );
              const avgCars = Math.round(
                sched.rows.reduce((acc, r) => acc + r.max_cars, 0) / (sched.rows.length || 1)
              );

              return (
                <button
                  key={z.zone_key}
                  onClick={() => setSelectedZoneKey(z.zone_key)}
                  className={`w-full text-left p-2.5 rounded-lg border transition-all flex flex-col gap-1 ${
                    isSelected
                      ? "bg-purple-950/40 border-purple-500/50 text-purple-100 shadow-sm"
                      : "bg-slate-900/30 border-slate-800/60 hover:bg-slate-800/50 text-slate-300"
                  }`}
                >
                  <div className="flex items-center justify-between">
                    <span className="font-semibold text-xs truncate">{z.label_pt}</span>
                    <span className="font-mono text-[10px] text-slate-500">{z.zone_key}</span>
                  </div>
                  <p className="text-[11px] text-slate-400 line-clamp-1">{z.description_pt}</p>
                  <div className="flex items-center gap-2 mt-1 text-[10px] text-slate-400">
                    <span className="flex items-center gap-1 bg-purple-500/10 px-1.5 py-0.5 rounded text-purple-300 border border-purple-500/20">
                      <Users className="w-2.5 h-2.5" /> Peds méd: {avgPeds}
                    </span>
                    <span className="flex items-center gap-1 bg-amber-500/10 px-1.5 py-0.5 rounded text-amber-300 border border-amber-500/20">
                      <Car className="w-2.5 h-2.5" /> Carros méd: {avgCars}
                    </span>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        {/* Right Content: Zone & Slot Workspace */}
        <div className="flex-1 flex flex-col overflow-y-auto">
          {/* Zone Header Banner & Presets */}
          <div className="p-4 bg-slate-900/50 border-b border-slate-800 flex items-start justify-between gap-4">
            <div>
              <div className="flex items-center gap-2">
                <h1 className="text-lg font-bold text-slate-100">{activeZone.label_pt}</h1>
                <span className="text-xs font-mono px-2 py-0.5 bg-slate-800 rounded text-slate-400 border border-slate-700">
                  {activeZone.zone_key}
                </span>
              </div>
              <p className="text-xs text-slate-400 mt-1 max-w-2xl">{activeZone.description_pt}</p>
            </div>

            {/* Quick Zone Presets */}
            <div className="flex items-center gap-1.5 shrink-0 flex-wrap justify-end">
              <span className="text-xs text-slate-400 mr-1 flex items-center gap-1">
                <Sparkles className="w-3.5 h-3.5 text-purple-400" /> Presets:
              </span>
              <button
                onClick={() => applyPreset("rush_hour")}
                className="px-2.5 py-1 text-xs rounded bg-purple-500/10 hover:bg-purple-500/20 text-purple-300 border border-purple-500/30 transition flex items-center gap-1"
                title="Aumenta densidade de pedestres (+50%) e carros (+50%)"
              >
                <TrendingUp className="w-3 h-3" /> Metrópole Movimentada
              </button>
              <button
                onClick={() => applyPreset("high_police")}
                className="px-2.5 py-1 text-xs rounded bg-blue-500/10 hover:bg-blue-500/20 text-blue-300 border border-blue-500/30 transition flex items-center gap-1"
                title="85% Polícia, 0% Gangues e 0% Traficantes"
              >
                <ShieldAlert className="w-3 h-3" /> Policiamento Máximo
              </button>
              <button
                onClick={() => applyPreset("gang_war")}
                className="px-2.5 py-1 text-xs rounded bg-red-500/10 hover:bg-red-500/20 text-red-300 border border-red-500/30 transition flex items-center gap-1"
                title="95% Gangue, 60% Traficantes e presença mínima da polícia"
              >
                <Flame className="w-3 h-3" /> Guerra de Gangues
              </button>
              <button
                onClick={() => applyPreset("nightlife")}
                className="px-2.5 py-1 text-xs rounded bg-pink-500/10 hover:bg-pink-500/20 text-pink-300 border border-pink-500/30 transition flex items-center gap-1"
                title="Alta concentração de baladeiros e vida noturna na madrugada"
              >
                <Moon className="w-3 h-3" /> Vida Noturna
              </button>
            </div>
          </div>

          {/* Interactive 24-Hour Timeline Density Chart */}
          <div className="p-4 bg-slate-900/30 border-b border-slate-800">
            <div className="flex items-center justify-between mb-2">
              <div className="flex items-center gap-2">
                <Clock className="w-4 h-4 text-purple-400" />
                <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-300">
                  Cronograma de 24 Horas ({selectedSchedule === "Weekday" ? "Dia Útil" : "Fim de Semana"})
                </h3>
                <span className="text-xs text-slate-500">
                  (Clique em qualquer horário para editar seus parâmetros)
                </span>
              </div>

              {/* Batch sync tools */}
              <div className="flex items-center gap-2 text-xs">
                <button
                  onClick={copySlotToAll}
                  className="flex items-center gap-1 text-slate-400 hover:text-purple-300 transition"
                  title="Aplica todos os valores do horário selecionado para as 24h inteiras da zona"
                >
                  <Copy className="w-3 h-3" /> Replicar Horário Selecionado p/ 24h
                </button>
                <span className="text-slate-700">|</span>
                <button
                  onClick={() =>
                    copySchedule(
                      selectedSchedule === "Weekday"
                        ? "weekday_to_weekend"
                        : "weekend_to_weekday"
                    )
                  }
                  className="flex items-center gap-1 text-slate-400 hover:text-indigo-300 transition"
                  title="Copia todo o cronograma entre dias úteis e finais de semana"
                >
                  <FolderSync className="w-3 h-3" /> Copiar {selectedSchedule === "Weekday" ? "Dia Útil ➔ Fim de Semana" : "Fim de Semana ➔ Dia Útil"}
                </button>
              </div>
            </div>

            {/* Density Bars Grid */}
            <div className="grid grid-cols-12 gap-1.5 pt-2">
              {activeRows.map((r, idx) => {
                const isSelected = idx === selectedSlotIndex;
                const pedsHeight = Math.min(100, (r.max_peds / 40) * 100);
                const carsHeight = Math.min(100, (r.max_cars / 30) * 100);

                return (
                  <button
                    key={idx}
                    onClick={() => setSelectedSlotIndex(idx)}
                    className={`relative p-2 rounded-lg border transition-all flex flex-col items-center group ${
                      isSelected
                        ? "bg-purple-950/60 border-purple-500 ring-2 ring-purple-500/20 shadow-md"
                        : "bg-slate-950/60 border-slate-800 hover:border-slate-700 hover:bg-slate-900/60"
                    }`}
                  >
                    {/* Time Label */}
                    <span className="text-[11px] font-mono font-bold text-slate-300 group-hover:text-purple-300">
                      {r.time_label.split(" ")[0]}
                    </span>
                    <span className="text-[9px] text-slate-500 truncate w-full text-center">
                      {idx * 2}h
                    </span>

                    {/* Dual Mini Bar Visualizer */}
                    <div className="w-full h-20 bg-slate-900/80 rounded my-2 flex items-end justify-center gap-1.5 p-1 overflow-hidden border border-slate-800/80">
                      {/* Peds bar */}
                      <div
                        style={{ height: `${Math.max(8, pedsHeight)}%` }}
                        className="w-2.5 bg-gradient-to-t from-purple-700 to-purple-400 rounded-t transition-all"
                        title={`Peds: ${r.max_peds}`}
                      />
                      {/* Cars bar */}
                      <div
                        style={{ height: `${Math.max(8, carsHeight)}%` }}
                        className="w-2.5 bg-gradient-to-t from-amber-700 to-amber-400 rounded-t transition-all"
                        title={`Carros: ${r.max_cars}`}
                      />
                    </div>

                    {/* Numeric Badges */}
                    <div className="flex items-center gap-1 text-[10px] font-mono">
                      <span className="text-purple-300 font-semibold">{r.max_peds}p</span>
                      <span className="text-amber-300 font-semibold">{r.max_cars}c</span>
                    </div>

                    {/* Indicator Triangle for selected */}
                    {isSelected && (
                      <div className="absolute -bottom-2 left-1/2 -translate-x-1/2 w-0 h-0 border-x-4 border-x-transparent border-t-4 border-t-purple-500" />
                    )}
                  </button>
                );
              })}
            </div>

            {/* Visual Legend */}
            <div className="flex items-center justify-center gap-6 mt-3 text-xs text-slate-400">
              <div className="flex items-center gap-1.5">
                <span className="w-3 h-3 rounded-sm bg-purple-500 inline-block" />
                <span>Densidade de Pedestres (#Peds)</span>
              </div>
              <div className="flex items-center gap-1.5">
                <span className="w-3 h-3 rounded-sm bg-amber-500 inline-block" />
                <span>Densidade de Veículos (#Cars)</span>
              </div>
            </div>
          </div>

          {/* Active Time Slot Detailed Controls */}
          <div className="p-4 space-y-6">
            {/* Slot Banner */}
            <div className="flex items-center justify-between border-b border-slate-800 pb-3">
              <div className="flex items-center gap-2">
                <div className="w-7 h-7 rounded-md bg-purple-500/20 text-purple-300 flex items-center justify-center font-bold text-xs">
                  {selectedSlotIndex * 2}h
                </div>
                <div>
                  <h4 className="text-sm font-semibold text-slate-100">
                    Configuração do Horário: {activeRow.time_label}
                  </h4>
                  <p className="text-xs text-slate-400">
                    Ajuste os tetos de população, proporções de autoridade e composição civil para esta faixa horária.
                  </p>
                </div>
              </div>
            </div>

            {/* Section 1: Core Densities (#Peds and #Cars) */}
            <div className="grid grid-cols-2 gap-4">
              {/* Max Peds */}
              <div
                title="Teto máximo de pedestres simultâneos mantidos pelo motor do jogo na área visível ao redor do jogador neste horário (popcycle.dat)."
                className="p-4 rounded-xl bg-slate-900/60 border border-slate-800 space-y-3"
              >
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <div className="w-7 h-7 rounded bg-purple-500/20 text-purple-400 flex items-center justify-center">
                      <Users className="w-4 h-4" />
                    </div>
                    <div>
                      <span className="text-xs font-semibold text-slate-200">Máximo de Pedestres (#Peds)</span>
                      <p className="text-[11px] text-slate-400">Limite de pedestres renderizados na tela</p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      type="number"
                      min={0}
                      max={100}
                      value={activeRow.max_peds}
                      onChange={(e) => updateActiveRow("max_peds", parseInt(e.target.value) || 0)}
                      className="w-16 bg-slate-950 border border-slate-800 rounded px-2 py-1 text-center font-mono font-bold text-purple-300 text-sm focus:outline-none focus:border-purple-500"
                    />
                  </div>
                </div>
                <input
                  type="range"
                  min={0}
                  max={50}
                  value={activeRow.max_peds}
                  onChange={(e) => updateActiveRow("max_peds", parseInt(e.target.value) || 0)}
                  className="w-full accent-purple-500 cursor-pointer"
                />
                <div className="flex items-center justify-between text-[11px] text-slate-500">
                  <span>0 (Vazio)</span>
                  <span>Vanilla: 15~20</span>
                  <span>50 (Denso)</span>
                </div>
                {activeRow.max_peds > 25 && (
                  <div className="flex items-center gap-1.5 text-[11px] text-purple-400 bg-purple-500/10 px-2 py-1 rounded border border-purple-500/20">
                    <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                    <span>Valores acima de 25 aumentam expressivamente a densidade urbana.</span>
                  </div>
                )}
              </div>

              {/* Max Cars */}
              <div
                title="Teto máximo de veículos ativos circulando no fluxo de tráfego ao redor do jogador. Acima de 25 simultâneos pode ocorrer sumiço de carros sem limit adjuster."
                className="p-4 rounded-xl bg-slate-900/60 border border-slate-800 space-y-3"
              >
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <div className="w-7 h-7 rounded bg-amber-500/20 text-amber-400 flex items-center justify-center">
                      <Car className="w-4 h-4" />
                    </div>
                    <div>
                      <span className="text-xs font-semibold text-slate-200">Máximo de Veículos (#Cars)</span>
                      <p className="text-[11px] text-slate-400">Limite de carros no trânsito ao redor do jogador</p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      type="number"
                      min={0}
                      max={80}
                      value={activeRow.max_cars}
                      onChange={(e) => updateActiveRow("max_cars", parseInt(e.target.value) || 0)}
                      className="w-16 bg-slate-950 border border-slate-800 rounded px-2 py-1 text-center font-mono font-bold text-amber-300 text-sm focus:outline-none focus:border-amber-500"
                    />
                  </div>
                </div>
                <input
                  type="range"
                  min={0}
                  max={40}
                  value={activeRow.max_cars}
                  onChange={(e) => updateActiveRow("max_cars", parseInt(e.target.value) || 0)}
                  className="w-full accent-amber-500 cursor-pointer"
                />
                <div className="flex items-center justify-between text-[11px] text-slate-500">
                  <span>0 (Sem tráfego)</span>
                  <span>Vanilla: 10~18</span>
                  <span>40 (Congestionamento)</span>
                </div>
                {activeRow.max_cars > 25 && (
                  <div className="flex items-center gap-1.5 text-[11px] text-amber-400 bg-amber-500/10 px-2 py-1 rounded border border-amber-500/20">
                    <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                    <span>Acima de 25 veículos simultâneos pode causar desaparecimento na engine sem streaming mod.</span>
                  </div>
                )}
              </div>
            </div>

            {/* Section 2: 4 Special Modifiers (Independent 0..100%) */}
            <div>
              <div className="flex items-center justify-between mb-2">
                <div className="flex items-center gap-2">
                  <ShieldAlert className="w-4 h-4 text-rose-400" />
                  <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-300">
                    Modificadores Especiais (Independentes 0 a 100%)
                  </h4>
                </div>
                <span className="text-[11px] text-slate-500">
                  Estes 4 multiplicadores operam separadamente e não precisam somar 100%.
                </span>
              </div>

              <div className="grid grid-cols-4 gap-3">
                {/* Dealers */}
                <div
                  title="Probabilidade (0 a 100%) de gerar traficantes (DEALER) parados nas esquinas vendendo drogas."
                  className="p-3 rounded-lg bg-slate-900/50 border border-emerald-500/20 space-y-2"
                >
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-emerald-300">Traficantes</span>
                    <span className="font-mono text-xs font-bold text-emerald-400">
                      {activeRow.dealers_pct}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={activeRow.dealers_pct}
                    onChange={(e) => updateActiveRow("dealers_pct", parseInt(e.target.value) || 0)}
                    className="w-full accent-emerald-500 cursor-pointer"
                  />
                  <p className="text-[10px] text-slate-500">Venda de drogas nas esquinas</p>
                </div>

                {/* Gang */}
                <div
                  title="Probabilidade (0 a 100%) de pedestres gerados serem membros das gangues dominantes deste território."
                  className="p-3 rounded-lg bg-slate-900/50 border border-red-500/20 space-y-2"
                >
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-red-300">Gangues Locais</span>
                    <span className="font-mono text-xs font-bold text-red-400">
                      {activeRow.gang_pct}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={activeRow.gang_pct}
                    onChange={(e) => updateActiveRow("gang_pct", parseInt(e.target.value) || 0)}
                    className="w-full accent-red-500 cursor-pointer"
                  />
                  <p className="text-[10px] text-slate-500">Membros de facção circulando</p>
                </div>

                {/* Cops */}
                <div
                  title="Probabilidade (0 a 100%) de viaturas policiais e guardas patrulhando a pé pelas ruas deste bairro."
                  className="p-3 rounded-lg bg-slate-900/50 border border-blue-500/20 space-y-2"
                >
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-blue-300">Viaturas & Polícia</span>
                    <span className="font-mono text-xs font-bold text-blue-400">
                      {activeRow.cops_pct}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={activeRow.cops_pct}
                    onChange={(e) => updateActiveRow("cops_pct", parseInt(e.target.value) || 0)}
                    className="w-full accent-blue-500 cursor-pointer"
                  />
                  <p className="text-[10px] text-slate-500">Rondas policiais e patrulhas</p>
                </div>

                {/* Other */}
                <div
                  title="Percentual de pedestres que serão compostos pela população civil normal configurada na grade demográfica abaixo."
                  className="p-3 rounded-lg bg-slate-900/50 border border-amber-500/20 space-y-2"
                >
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-amber-300">Outros Civis</span>
                    <span className="font-mono text-xs font-bold text-amber-400">
                      {activeRow.other_pct}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={activeRow.other_pct}
                    onChange={(e) => updateActiveRow("other_pct", parseInt(e.target.value) || 0)}
                    className="w-full accent-amber-500 cursor-pointer"
                  />
                  <p className="text-[10px] text-slate-500">Composição da demografia abaixo</p>
                </div>
              </div>
            </div>

            {/* Section 3: 18 Civilian Demographic Groups (Must sum to ~100%) */}
            <div className="space-y-3">
              <div className="flex items-center justify-between border-b border-slate-800 pb-2">
                <div className="flex items-center gap-2">
                  <Users className="w-4 h-4 text-purple-400" />
                  <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-300">
                    Demografia dos 18 Grupos Civis
                  </h4>
                </div>

                {/* 100% Sum Meter & Normalization Button */}
                <div className="flex items-center gap-3">
                  <div className="flex items-center gap-1.5">
                    {activeCivilianSum === 100 ? (
                      <span className="flex items-center gap-1 text-xs px-2.5 py-1 rounded bg-emerald-500/10 text-emerald-300 border border-emerald-500/30 font-semibold">
                        <CheckCircle2 className="w-3.5 h-3.5" /> Soma exata: 100%
                      </span>
                    ) : (
                      <span className="flex items-center gap-1 text-xs px-2.5 py-1 rounded bg-amber-500/10 text-amber-300 border border-amber-500/30 font-semibold">
                        <AlertTriangle className="w-3.5 h-3.5" /> Soma atual: {activeCivilianSum}%
                      </span>
                    )}
                  </div>

                  <button
                    onClick={normalizeCivilians}
                    disabled={activeCivilianSum === 100 || activeCivilianSum === 0}
                    className="flex items-center gap-1 px-3 py-1 rounded bg-purple-600 hover:bg-purple-500 text-white text-xs font-medium shadow-sm transition disabled:opacity-40"
                    title="Recalcula proporcionalmente todas as categorias para somar exatamente 100%"
                  >
                    <Sliders className="w-3.5 h-3.5" />
                    Normalizar p/ 100%
                  </button>

                  <div className="h-4 w-px bg-slate-800" />

                  {/* Filter active only */}
                  <button
                    onClick={() => setShowActiveOnly(!showActiveOnly)}
                    className={`text-xs px-2.5 py-1 rounded border transition ${
                      showActiveOnly
                        ? "bg-purple-950 border-purple-500 text-purple-200"
                        : "bg-slate-900 border-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {showActiveOnly ? "Mostrando Ativos (>0%)" : "Mostrar Todos (18)"}
                  </button>
                </div>
              </div>

              {/* Demographics Grid (3 columns) */}
              <div className="grid grid-cols-3 gap-3">
                {DEMOGRAPHICS.map((dem) => {
                  const val = (activeRow[dem.key] as number) || 0;
                  if (showActiveOnly && val === 0) return null;

                  return (
                    <div
                      key={dem.key}
                      title={`${dem.labelPt} (${dem.key}): ${dem.descPt} - Proporção de geração desta classe civil nas calçadas`}
                      className={`p-3 rounded-lg border transition-all ${
                        val > 0
                          ? "bg-slate-900/60 border-slate-700/80 shadow-sm"
                          : "bg-slate-950/40 border-slate-800/40 opacity-70"
                      }`}
                    >
                      <div className="flex items-center justify-between mb-1">
                        <div className="flex items-center gap-1.5 min-w-0">
                          <span
                            className={`text-[10px] font-mono px-1.5 py-0.5 rounded border ${dem.color}`}
                          >
                            {dem.key}
                          </span>
                          <span className="text-xs font-semibold text-slate-200 truncate">
                            {dem.labelPt}
                          </span>
                        </div>
                        <div className="flex items-center gap-1">
                          <input
                            type="number"
                            min={0}
                            max={100}
                            value={val}
                            onChange={(e) =>
                              updateActiveRow(
                                dem.key as keyof PopCycleTimeRow,
                                parseInt(e.target.value) || 0
                              )
                            }
                            className="w-12 bg-slate-950 border border-slate-800 rounded px-1.5 py-0.5 text-center font-mono font-bold text-xs text-slate-100 focus:outline-none focus:border-purple-500"
                          />
                          <span className="text-[11px] text-slate-500">%</span>
                        </div>
                      </div>

                      <p className="text-[10px] text-slate-400 mb-2 truncate">{dem.descPt}</p>

                      <input
                        type="range"
                        min={0}
                        max={100}
                        value={val}
                        onChange={(e) =>
                          updateActiveRow(
                            dem.key as keyof PopCycleTimeRow,
                            parseInt(e.target.value) || 0
                          )
                        }
                        className="w-full accent-purple-500 cursor-pointer"
                      />
                    </div>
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
