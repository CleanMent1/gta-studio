import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Building2,
  Car,
  Crosshair,
  ExternalLink,
  FileCode2,
  FolderOpen,
  FolderSearch,
  Gauge,
  Package,
  Palette,
  RefreshCw,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Store,
  Swords,
  User,
  Users,
} from "lucide-react";
import {
  dataApi,
  type DataFileInfo,
  type DataFolderCatalog,
  type DataGroupKind,
} from "../api/dataApi";
import { historyApi } from "../api/historyApi";
import type { ModLoaderSaveResult } from "../api/modloaderApi";
import type { GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import { DataGroupTierEditor } from "./DataGroupTierEditor";
import {
  DataPedStudioEditor,
  type PedStudioSubTab,
} from "./DataPedStudioEditor";
import { DataPopCycleEditor } from "./DataPopCycleEditor";
import { DataCarColsEditor } from "./DataCarColsEditor";
import { DataHandlingEditor } from "./DataHandlingEditor";
import { DataVehiclesIdeEditor } from "./DataVehiclesIdeEditor";
import { DataWeaponEditor } from "./DataWeaponEditor";
import { DataShoppingEditor } from "./DataShoppingEditor";

interface DataEditorViewProps {
  isActive?: boolean;
  catalog: GameCatalog | null;
  img: ImgState | null;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  onOpenIntegrity?: (cat: "data" | "models_txd" | "audio" | "all") => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type ActiveDataPane =
  | "ped_studio"
  | "popcycle"
  | "carcols"
  | "handling"
  | "vehicles_ide"
  | "weapon_dat"
  | "melee_dat"
  | "shopping_dat"
  | DataGroupKind;

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  return `${(bytes / 1024).toFixed(1)} KB`;
}

export function DataEditorView({
  isActive = true,
  catalog,
  img,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  onModLoaderSaved,
  onOpenIntegrity,
  notify,
}: DataEditorViewProps) {
  const [dataCatalog, setDataCatalog] = useState<DataFolderCatalog | null>(null);
  const [loadingList, setLoadingList] = useState(false);
  const [activePane, setActivePane] = useState<ActiveDataPane>("ped_studio");
  const [pedStudioSubTab, setPedStudioSubTab] =
    useState<PedStudioSubTab>("general");
  const [fileSearch, setFileSearch] = useState("");

  const loadDataList = useCallback(async () => {
    setLoadingList(true);
    try {
      const res = await dataApi.listFiles();
      setDataCatalog(res);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingList(false);
    }
  }, [notify]);

  useEffect(() => {
    if (isActive && catalog?.root_dir) {
      loadDataList();
    }
  }, [isActive, catalog?.root_dir, loadDataList]);

  const {
    pedStudioHasMl,
    popcycleHasMl,
    carcolsHasMl,
    handlingHasMl,
    vehiclesIdeHasMl,
    weaponDatHasMl,
    meleeDatHasMl,
    shoppingDatHasMl,
    vehicleFiles,
    groupFiles,
    otherByCategory,
  } = useMemo(() => {
    const files = dataCatalog?.files ?? [];
    const q = fileSearch.trim().toLowerCase();
    const matched = q
      ? files.filter(
          (f) =>
            f.file_name.toLowerCase().includes(q) ||
            f.description.toLowerCase().includes(q) ||
            f.category.toLowerCase().includes(q),
        )
      : files;

    const pedKinds = new Set(["peds_ide", "ped_stats", "ped_relations"]);
    const hasMl = files.some(
      (f) =>
        f.editor_kind &&
        pedKinds.has(f.editor_kind) &&
        Boolean(f.modloader_override_path),
    );

    const popcycle = matched.find(
      (f) => f.editor_kind === "popcycle" || f.file_name.toLowerCase() === "popcycle.dat",
    ) ?? null;
    const popcycleMl = Boolean(popcycle?.modloader_override_path);

    const carcols = matched.find(
      (f) => f.editor_kind === "carcols" || f.file_name.toLowerCase() === "carcols.dat",
    ) ?? null;
    const carcolsMl = Boolean(carcols?.modloader_override_path);

    const handling = matched.find(
      (f) => f.editor_kind === "handling" || f.file_name.toLowerCase() === "handling.cfg",
    ) ?? null;
    const handlingHasMl = Boolean(handling?.modloader_override_path);

    const vehiclesIde = matched.find(
      (f) => f.editor_kind === "vehicles_ide" || f.file_name.toLowerCase() === "vehicles.ide",
    ) ?? null;
    const vehiclesIdeHasMl = Boolean(vehiclesIde?.modloader_override_path);

    const weaponDat = matched.find(
      (f) => f.editor_kind === "weapon_dat" || f.file_name.toLowerCase() === "weapon.dat",
    ) ?? null;
    const weaponDatHasMl = Boolean(weaponDat?.modloader_override_path);

    const meleeDat = matched.find(
      (f) => f.editor_kind === "melee_dat" || f.file_name.toLowerCase() === "melee.dat",
    ) ?? null;
    const meleeDatHasMl = Boolean(meleeDat?.modloader_override_path);

    const shoppingDat = matched.find(
      (f) => f.editor_kind === "shopping_dat" || f.file_name.toLowerCase() === "shopping.dat",
    ) ?? null;
    const shoppingDatHasMl = Boolean(shoppingDat?.modloader_override_path);

    const vehicles = matched.filter(
      (f) =>
        (f.category === "Veículos" || f.category === "Veículos & Física") &&
        f.file_name.toLowerCase() !== "carcols.dat" &&
        f.file_name.toLowerCase() !== "handling.cfg" &&
        f.file_name.toLowerCase() !== "vehicles.ide",
    );

    const groups = matched.filter(
      (f) => f.editor_kind === "cargrp" || f.editor_kind === "pedgrp",
    );

    const map = new Map<string, DataFileInfo[]>();
    for (const f of matched) {
      if (
        f.editor_kind === "peds_ide" ||
        f.editor_kind === "ped_stats" ||
        f.editor_kind === "ped_relations" ||
        f.editor_kind === "cargrp" ||
        f.editor_kind === "pedgrp" ||
        f.editor_kind === "popcycle" ||
        f.editor_kind === "carcols" ||
        f.editor_kind === "handling" ||
        f.editor_kind === "vehicles_ide" ||
        f.editor_kind === "weapon_dat" ||
        f.editor_kind === "melee_dat" ||
        f.editor_kind === "shopping_dat" ||
        f.file_name.toLowerCase() === "popcycle.dat" ||
        f.file_name.toLowerCase() === "carcols.dat" ||
        f.file_name.toLowerCase() === "handling.cfg" ||
        f.file_name.toLowerCase() === "vehicles.ide" ||
        f.file_name.toLowerCase() === "weapon.dat" ||
        f.file_name.toLowerCase() === "melee.dat" ||
        f.file_name.toLowerCase() === "shopping.dat" ||
        f.category === "Veículos" ||
        f.category === "Veículos & Física" ||
        f.category === "Armas"
      ) {
        continue;
      }
      const arr = map.get(f.category) ?? [];
      arr.push(f);
      map.set(f.category, arr);
    }
    return {
      pedStudioHasMl: hasMl,
      popcycleHasMl: popcycleMl,
      carcolsHasMl: carcolsMl,
      handlingHasMl,
      vehiclesIdeHasMl,
      weaponDatHasMl,
      meleeDatHasMl,
      shoppingDatHasMl,
      vehicleFiles: vehicles,
      groupFiles: groups,
      otherByCategory: Array.from(map.entries()),
    };
  }, [dataCatalog, fileSearch]);

  if (!catalog?.root_dir) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-3 bg-zinc-950 p-6 text-center">
        <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-amber-500/40 bg-amber-500/15 text-amber-300">
          <SlidersHorizontal className="h-6 w-6" />
        </div>
        <h2 className="text-base font-bold text-zinc-100">
          Editor da Pasta Data (Pedestres Unificado, cargrp, pedgrp e configs do GTA)
        </h2>
        <p className="max-w-md text-xs text-zinc-400">
          Selecione primeiro a <strong>Pasta do GTA</strong> no topo para usar o{" "}
          <strong>Editor Unificado de Pedestres</strong> (<code>peds.ide</code> +{" "}
          <code>pedstats.dat</code> + <code>ped.dat</code> com miniaturas 3D, ícones de
          personalidade e prévia de vozes) e os editores Tier List de{" "}
          <code>cargrp.dat</code> e <code>pedgrp.dat</code>.
        </p>
        <button
          disabled={loadingGtaFolder}
          onClick={onPickGlobalGtaFolder}
          className="mt-1 flex items-center gap-1.5 rounded-lg bg-amber-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-amber-400 disabled:opacity-40"
        >
          <FolderSearch className="h-4 w-4" />
          {loadingGtaFolder ? "Indexando..." : "Selecionar Pasta do GTA"}
        </button>
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 overflow-hidden bg-zinc-950 text-zinc-100">
      {/* Left Sidebar: Unified Studios + World Group Editors + Extensible data/ File Browser */}
      <aside className="flex w-64 shrink-0 flex-col border-r border-zinc-800 bg-zinc-950">
        <div className="space-y-2 border-b border-zinc-800 bg-zinc-900/60 p-2.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-1.5 text-xs font-bold text-zinc-100">
              <SlidersHorizontal className="h-3.5 w-3.5 text-amber-400" />
              Pasta data/
            </div>
            <div className="flex items-center gap-1">
              {dataCatalog?.data_dir && (
                <button
                  onClick={() =>
                    historyApi
                      .revealInExplorer(dataCatalog.data_dir!)
                      .catch((e) => notify("err", String(e)))
                  }
                  title="Abrir pasta data/ no Explorer"
                  className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                </button>
              )}
              {onOpenIntegrity && (
                <button
                  onClick={() => onOpenIntegrity("data")}
                  title="Comparar arquivos de data/ com a instalação original limpa (Integridade)"
                  className="flex items-center gap-1 rounded border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 text-[11px] font-semibold text-emerald-300 hover:bg-emerald-500/20"
                >
                  <ShieldCheck className="h-3 w-3" />
                  Integridade
                </button>
              )}
              <button
                onClick={loadDataList}
                disabled={loadingList}
                title="Atualizar lista de arquivos data/"
                className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${loadingList ? "animate-spin" : ""}`}
                />
              </button>
            </div>
          </div>

          <div className="relative">
            <Search className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-zinc-500" />
            <input
              value={fileSearch}
              onChange={(e) => setFileSearch(e.target.value)}
              placeholder="Filtrar arquivos data/..."
              className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-6 pr-2 text-[11px] text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500"
            />
          </div>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto p-2 space-y-3 text-xs">
          {/* Section 1: Veículos (carcols.dat, handling.cfg, carmods.dat, vehicles.ide) */}
          <div>
            <div className="mb-1 px-1 text-[10px] font-bold uppercase tracking-wider text-amber-400">
              Veículos
            </div>
            <div className="space-y-1">
              {/* carcols.dat */}
              <button
                onClick={() => setActivePane("carcols")}
                className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                  activePane === "carcols"
                    ? "border-amber-500/55 bg-amber-500/15 text-amber-200"
                    : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <Palette className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-xs font-bold">carcols.dat</span>
                    {carcolsHasMl && (
                      <span
                        title="Versão editada presente no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Cores & Pintura 3D · 128+ Paleta RGB
                  </div>
                </div>
              </button>

              {/* handling.cfg */}
              <button
                onClick={() => setActivePane("handling")}
                className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                  activePane === "handling"
                    ? "border-amber-500/55 bg-amber-500/15 text-amber-200"
                    : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <Gauge className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-xs font-bold">handling.cfg</span>
                    {handlingHasMl && (
                      <span
                        title="Versão editada presente no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Física, Velocidade, Suspensão & Flags
                  </div>
                </div>
              </button>

              {/* vehicles.ide */}
              <button
                onClick={() => setActivePane("vehicles_ide")}
                className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                  activePane === "vehicles_ide"
                    ? "border-amber-500/55 bg-amber-500/15 text-amber-200"
                    : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <Car className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-xs font-bold">vehicles.ide</span>
                    {vehiclesIdeHasMl && (
                      <span
                        title="Versão editada presente no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Modelos, IDs, Classes, Rodas & Tuning
                  </div>
                </div>
              </button>

              {/* Other vehicle files (carmods.dat, etc.) */}
              {vehicleFiles.map((f) => (
                <div
                  key={f.file_name}
                  title={f.description}
                  className="group flex items-center justify-between gap-1 rounded-lg border border-zinc-800/80 bg-zinc-900/30 p-1.5 px-2 hover:bg-zinc-900 transition"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1">
                      <Car className="h-3 w-3 shrink-0 text-amber-500/70" />
                      <span className="truncate font-mono text-[11px] font-semibold text-zinc-200">
                        {f.file_name}
                      </span>
                      {f.modloader_override_path && (
                        <Package className="h-3 w-3 shrink-0 text-emerald-400" />
                      )}
                    </div>
                    <div className="truncate text-[9px] text-zinc-400">
                      {f.file_name === "handling.cfg"
                        ? "Física, massa, tração e freios"
                        : f.description}
                    </div>
                  </div>
                  <button
                    onClick={() =>
                      historyApi
                        .openExternal(f.abs_path)
                        .catch((e) => notify("err", String(e)))
                    }
                    title={`Abrir ${f.file_name} no editor de texto`}
                    className="rounded p-1 text-zinc-500 hover:bg-zinc-800 hover:text-zinc-200"
                  >
                    <ExternalLink className="h-3 w-3" />
                  </button>
                </div>
              ))}
            </div>
          </div>

          {/* Section: Armas (weapon.dat & melee.dat) */}
          <div>
            <div className="mb-1 px-1 text-[10px] font-bold uppercase tracking-wider text-red-400">
              Armas & Combate
            </div>
            <div className="space-y-1">
              {/* weapon.dat */}
              <button
                onClick={() => setActivePane("weapon_dat")}
                className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                  activePane === "weapon_dat"
                    ? "border-red-500/55 bg-red-500/15 text-red-200"
                    : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <Crosshair className="mt-0.5 h-4 w-4 shrink-0 text-red-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-xs font-bold">weapon.dat</span>
                    {weaponDatHasMl && (
                      <span
                        title="Versão editada presente no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Danos, Alcance, Akimbo 2x & Balística
                  </div>
                </div>
              </button>

              {/* melee.dat */}
              <button
                onClick={() => setActivePane("melee_dat")}
                className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                  activePane === "melee_dat"
                    ? "border-red-500/55 bg-red-500/15 text-red-200"
                    : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <Swords className="mt-0.5 h-4 w-4 shrink-0 text-red-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-xs font-bold">melee.dat</span>
                    {meleeDatHasMl && (
                      <span
                        title="Versão editada presente no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Lutas das Academias, Combos & Golpes
                  </div>
                </div>
              </button>
            </div>
          </div>

          {/* Section 2: Cidade (popcycle.dat, cargrp.dat, pedgrp.dat) */}
          <div>
            <div className="mb-1 px-1 text-[10px] font-bold uppercase tracking-wider text-amber-400">
              Cidade & População
            </div>
            <div className="space-y-1">
              {/* popcycle.dat */}
              <button
                onClick={() => setActivePane("popcycle")}
                className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                  activePane === "popcycle"
                    ? "border-amber-500/55 bg-amber-500/15 text-amber-200"
                    : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <Building2 className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-xs font-bold">popcycle.dat</span>
                    {popcycleHasMl && (
                      <span
                        title="Versão editada presente no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Ciclo 24h · 20 Zonas · Tráfego & Peds
                  </div>
                </div>
              </button>

              {/* cargrp.dat and pedgrp.dat */}
              {(groupFiles.length > 0
                ? groupFiles
                : [
                    {
                      file_name: "cargrp.dat",
                      abs_path: "",
                      size_bytes: 0,
                      category: "Cidade",
                      description: "Grupos de veículos (limite 23)",
                      editor_kind: "cargrp" as const,
                      modloader_override_path: null,
                    },
                    {
                      file_name: "pedgrp.dat",
                      abs_path: "",
                      size_bytes: 0,
                      category: "Cidade",
                      description: "Grupos de pedestres (limite 21)",
                      editor_kind: "pedgrp" as const,
                      modloader_override_path: null,
                    },
                  ]
              ).map((f) => {
                const kind = f.editor_kind as DataGroupKind;
                const isSel = activePane === kind;
                return (
                  <button
                    key={f.file_name}
                    onClick={() => setActivePane(kind)}
                    className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                      isSel
                        ? "border-amber-500/55 bg-amber-500/15 text-amber-200"
                        : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                    }`}
                  >
                    {kind === "cargrp" ? (
                      <Car className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                    ) : (
                      <User className="mt-0.5 h-4 w-4 shrink-0 text-purple-400" />
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        <span className="font-mono text-xs font-bold">
                          {f.file_name}
                        </span>
                        {f.modloader_override_path && (
                          <span
                            title="Versão editada presente no ModLoader"
                            className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                          >
                            ML
                          </span>
                        )}
                      </div>
                      <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                        {kind === "cargrp"
                          ? "Grupos de Carros · Limite 23"
                          : "Grupos de Pedestres · Limite 21"}
                      </div>
                    </div>
                  </button>
                );
              })}

              {/* shopping.dat */}
              <button
                onClick={() => setActivePane("shopping_dat")}
                className={`flex w-full items-start gap-2 rounded-lg border p-2 text-left transition ${
                  activePane === "shopping_dat"
                    ? "border-amber-500/55 bg-amber-500/15 text-amber-200"
                    : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
                }`}
              >
                <Store className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="font-mono text-xs font-bold">shopping.dat</span>
                    {shoppingDatHasMl && (
                      <span
                        title="Versão editada presente no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Lojas, Roupas, Tatuagens, Lanches & Tuning
                  </div>
                </div>
              </button>
            </div>
          </div>

          {/* Section 2: Unified Individual Pedestrian Studio */}
          <div>
            <div className="mb-1 px-1 text-[10px] font-bold uppercase tracking-wider text-purple-400">
              Pedestres (Unificado)
            </div>
            <div
              className={`rounded-lg border p-2 transition ${
                activePane === "ped_studio"
                  ? "border-purple-500/60 bg-purple-500/15 text-purple-100"
                  : "border-zinc-800 bg-zinc-900/50 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-900"
              }`}
            >
              <button
                onClick={() => setActivePane("ped_studio")}
                className="flex w-full items-start gap-2 text-left"
              >
                <Users className="mt-0.5 h-4 w-4 shrink-0 text-purple-400" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="text-xs font-bold">
                      Estúdio de Pedestres
                    </span>
                    {pedStudioHasMl && (
                      <span
                        title="Um ou mais arquivos de pedestres estão ativos no ModLoader"
                        className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300"
                      >
                        ML
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] leading-snug text-zinc-400">
                    Modelos, personalidade, vozes e relações em um só lugar
                  </div>
                </div>
              </button>

              {/* Quick file jump pills inside the Unified Pedestrian Studio */}
              <div className="mt-2 flex flex-wrap gap-1 border-t border-zinc-800/70 pt-1.5">
                {(
                  [
                    ["general", "peds.ide"],
                    ["stats", "pedstats.dat"],
                    ["voices", "Vozes SFX"],
                    ["relations", "ped.dat"],
                  ] as [PedStudioSubTab, string][]
                ).map(([tabKey, label]) => (
                  <button
                    key={tabKey}
                    onClick={() => {
                      setActivePane("ped_studio");
                      setPedStudioSubTab(tabKey);
                    }}
                    className={`rounded border px-1.5 py-0.5 font-mono text-[9px] font-semibold transition ${
                      activePane === "ped_studio" && pedStudioSubTab === tabKey
                        ? "border-purple-400/70 bg-purple-500/30 text-purple-100"
                        : "border-zinc-800 bg-zinc-950/70 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* Section 3: Remaining data/ files (ready for future editors + external quick open) */}
          {otherByCategory.map(([catName, list]) => (
            <div key={catName}>
              <div className="mb-1 px-1 text-[10px] font-semibold uppercase tracking-wider text-zinc-500">
                {catName}
              </div>
              <div className="space-y-0.5">
                {list.map((f) => (
                  <div
                    key={f.file_name}
                    title={f.description}
                    className="group flex items-center justify-between gap-1 rounded px-2 py-1 hover:bg-zinc-900"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1">
                        <FileCode2 className="h-3 w-3 shrink-0 text-zinc-500" />
                        <span className="truncate font-mono text-[11px] text-zinc-300">
                          {f.file_name}
                        </span>
                        {f.modloader_override_path && (
                          <Package className="h-3 w-3 shrink-0 text-emerald-400" />
                        )}
                      </div>
                      <div className="truncate text-[9px] text-zinc-500">
                        {formatBytes(f.size_bytes)} · {f.description}
                      </div>
                    </div>
                    <button
                      onClick={() =>
                        historyApi
                          .openExternal(f.abs_path)
                          .catch((e) => notify("err", String(e)))
                      }
                      title={`Abrir ${f.file_name} no editor de texto`}
                      className="rounded p-1 text-zinc-500 opacity-0 hover:bg-zinc-800 hover:text-zinc-200 group-hover:opacity-100"
                    >
                      <ExternalLink className="h-3 w-3" />
                    </button>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>
      </aside>

      {/* Main Editor Pane */}
      {activePane === "ped_studio" ? (
        <DataPedStudioEditor
          initialSubTab={pedStudioSubTab}
          catalog={catalog}
          img={img}
          onModLoaderSaved={(res) => {
            onModLoaderSaved(res);
            loadDataList();
          }}
          notify={notify}
        />
      ) : activePane === "popcycle" ? (
        <DataPopCycleEditor
          onNotify={(msg, type) =>
            notify(type === "error" ? "err" : "ok", msg)
          }
        />
      ) : activePane === "carcols" ? (
        <DataCarColsEditor
          catalog={catalog}
          img={img}
          onNotify={(msg, type) =>
            notify(type === "error" ? "err" : "ok", msg)
          }
        />
      ) : activePane === "handling" ? (
        <DataHandlingEditor
          catalog={catalog}
          img={img}
          onNotify={(msg, type) =>
            notify(type === "error" ? "err" : "ok", msg)
          }
        />
      ) : activePane === "vehicles_ide" ? (
        <DataVehiclesIdeEditor
          catalog={catalog}
          img={img}
          onNotify={(msg, type) =>
            notify(type === "error" ? "err" : "ok", msg)
          }
        />
      ) : activePane === "weapon_dat" || activePane === "melee_dat" ? (
        <DataWeaponEditor
          initialFile={activePane}
          catalog={catalog}
          img={img}
          onNotify={(msg, type) =>
            notify(type === "error" ? "err" : "ok", msg)
          }
        />
      ) : activePane === "shopping_dat" ? (
        <DataShoppingEditor />
      ) : (
        <DataGroupTierEditor
          kind={activePane}
          catalog={catalog}
          img={img}
          onModLoaderSaved={(res) => {
            onModLoaderSaved(res);
            loadDataList();
          }}
          notify={notify}
        />
      )}
    </div>
  );
}
