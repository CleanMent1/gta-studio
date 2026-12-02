import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import {
  AlertTriangle,
  Car,
  Copy,
  Loader2,
  Package,
  Plus,
  RefreshCw,
  Save,
  Search,
  Undo2,
  User,
  X,
} from "lucide-react";
import {
  dataApi,
  type DataGroupFile,
  type DataGroupKind,
  type DataGroupRow,
} from "../api/dataApi";
import type { ModLoaderSaveResult } from "../api/modloaderApi";
import type { CatalogModel, GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import {
  adaptiveThumbBgClass,
  isometricThumbRenderer,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

interface DataGroupTierEditorProps {
  kind: DataGroupKind;
  catalog: GameCatalog | null;
  img: ImgState | null;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type DragPayload =
  | {
      source: "group";
      groupIndex: number;
      memberIndex: number;
      name: string;
    }
  | {
      source: "palette";
      name: string;
    };

type GroupCategoryFilter = "all" | "popcycle" | "gang" | "special" | "cheat" | "overflow";

const TIER_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

function tierHeaderColor(row: DataGroupRow, isOverflow: boolean): string {
  if (isOverflow) {
    return "border-rose-500/50 bg-gradient-to-b from-rose-950/75 to-zinc-950/90";
  }
  switch (row.category) {
    case "gang":
      return "border-purple-500/40 bg-gradient-to-b from-purple-950/55 to-zinc-950/90";
    case "cheat":
      return "border-amber-500/40 bg-gradient-to-b from-amber-950/50 to-zinc-950/90";
    case "special":
      return "border-sky-500/40 bg-gradient-to-b from-sky-950/50 to-zinc-950/90";
    default:
      return "border-emerald-500/30 bg-gradient-to-b from-emerald-950/35 to-zinc-950/90";
  }
}

interface ModelMiniThumbProps {
  modelName: string;
  txdName: string;
  kind: DataGroupKind;
  canRender3D: boolean;
  cacheEpoch: number;
  sizeClass: string;
}

function ModelMiniThumb({
  modelName,
  txdName,
  kind,
  canRender3D,
  cacheEpoch,
  sizeClass,
}: ModelMiniThumbProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);

  const key = isometricThumbRenderer.makeKey(
    modelName,
    txdName,
    TIER_THUMB_OPTS,
    cacheEpoch,
  );
  const cachedInit = canRender3D ? isometricThumbRenderer.getCachedResult(key) ?? null : null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle",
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
      { rootMargin: "220px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
    if (!canRender3D) {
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
      .requestThumbnailWithContrast(modelName, txdName, TIER_THUMB_OPTS, cacheEpoch)
      .then((res) => {
        if (cancelled) return;
        setThumb(res);
        setStatus("ready");
      })
      .catch(() => {
        if (cancelled) return;
        setStatus("missing");
      });

    return () => {
      cancelled = true;
      isometricThumbRenderer.cancelQueued(key);
    };
  }, [canRender3D, inView, key, modelName, txdName, cacheEpoch]);

  const bgCls =
    status === "ready" && thumb
      ? adaptiveThumbBgClass(thumb.bgTone)
      : "border-zinc-800 bg-zinc-900";
  const dropShadow =
    thumb?.bgTone === "light"
      ? "drop-shadow-[0_1px_2px_rgba(0,0,0,0.45)]"
      : "drop-shadow-[0_1px_2px_rgba(255,255,255,0.14)]";

  return (
    <div
      ref={wrapRef}
      className={`relative flex shrink-0 items-center justify-center overflow-hidden rounded-md border pointer-events-none select-none ${sizeClass} ${bgCls}`}
    >
      {status === "ready" && thumb ? (
        <img
          src={thumb.dataUrl}
          alt={modelName}
          draggable={false}
          className={`h-full w-full object-contain p-0.5 ${dropShadow}`}
        />
      ) : status === "loading" ? (
        <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-400/70" />
      ) : kind === "cargrp" ? (
        <Car className="h-4 w-4 text-zinc-600" />
      ) : (
        <User className="h-4 w-4 text-zinc-600" />
      )}
    </div>
  );
}

export function DataGroupTierEditor({
  kind,
  catalog,
  img,
  onModLoaderSaved,
  notify,
}: DataGroupTierEditorProps) {
  const [file, setFile] = useState<DataGroupFile | null>(null);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [preferModloader, setPreferModloader] = useState(true);
  const [undoStack, setUndoStack] = useState<DataGroupRow[][]>([]);

  // Limit threshold (starts at GTA SA vanilla limit: 23 for cargrp, 21 for pedgrp)
  const [limitValue, setLimitValue] = useState<number>(kind === "cargrp" ? 23 : 21);

  // Filters & search
  const [groupFilter, setGroupFilter] = useState<GroupCategoryFilter>("all");
  const [groupSearch, setGroupSearch] = useState("");
  const [paletteSearch, setPaletteSearch] = useState("");
  const [paletteFilter, setPaletteFilter] = useState<"all" | "unused">("all");
  const [focusedGroupIdx, setFocusedGroupIdx] = useState<number>(0);

  // Drag & Drop highlight states
  const [dragPayload, setDragPayload] = useState<DragPayload | null>(null);
  const dragPayloadRef = useRef<DragPayload | null>(null);
  const setDrag = useCallback((p: DragPayload | null) => {
    dragPayloadRef.current = p;
    setDragPayload(p);
  }, []);
  const [dragOverGroupIdx, setDragOverGroupIdx] = useState<number | null>(null);
  const [dragOverSlot, setDragOverSlot] = useState<{
    groupIndex: number;
    memberIndex: number;
  } | null>(null);

  const [cacheEpoch, setCacheEpoch] = useState(0);
  const canRender3D = Boolean(img || (catalog && catalog.img_paths.length > 0));

  useEffect(() => {
    setCacheEpoch((e) => e + 1);
  }, [catalog?.root_dir, img?.img_path]);

  const loadFile = useCallback(
    async (useModloader: boolean) => {
      setLoading(true);
      try {
        const loaded = await dataApi.loadGroupFile(kind, useModloader);
        setFile(loaded);
        setLimitValue(loaded.vanilla_limit);
        setDirty(false);
        setUndoStack([]);
        setFocusedGroupIdx(0);
      } catch (e) {
        notify("err", String(e));
        setFile(null);
      } finally {
        setLoading(false);
      }
    },
    [kind, notify],
  );

  useEffect(() => {
    setGroupFilter("all");
    setGroupSearch("");
    setPaletteSearch("");
    loadFile(preferModloader);
  }, [kind, catalog?.root_dir, preferModloader, loadFile]);

  // Build fast lookup map of all catalog vehicles or peds
  const catalogItems = useMemo(() => {
    if (!catalog) return [] as CatalogModel[];
    const targetCat = kind === "cargrp" ? "Vehicle" : "Ped";
    return catalog.models
      .filter((m) => m.category === targetCat)
      .sort((a, b) => a.id - b.id);
  }, [catalog, kind]);

  const modelLookup = useMemo(() => {
    const map = new Map<string, CatalogModel>();
    if (!catalog) return map;
    for (const m of catalog.models) {
      map.set(m.model_name.toLowerCase(), m);
    }
    return map;
  }, [catalog]);

  // Usage counts per model across all groups (to highlight unused vehicles/peds!)
  const usageCounts = useMemo(() => {
    const map = new Map<string, number>();
    if (!file) return map;
    for (const g of file.groups) {
      for (const name of g.members) {
        const k = name.toLowerCase();
        map.set(k, (map.get(k) ?? 0) + 1);
      }
    }
    return map;
  }, [file]);

  const overflowStats = useMemo(() => {
    if (!file) return { groupsOver: 0, itemsOver: 0 };
    let groupsOver = 0;
    let itemsOver = 0;
    for (const g of file.groups) {
      if (g.members.length > limitValue) {
        groupsOver += 1;
        itemsOver += g.members.length - limitValue;
      }
    }
    return { groupsOver, itemsOver };
  }, [file, limitValue]);

  const mutateGroups = useCallback(
    (mutator: (groups: DataGroupRow[]) => DataGroupRow[]) => {
      setFile((prev) => {
        if (!prev) return prev;
        setUndoStack((u) => [...u.slice(-29), prev.groups.map((g) => ({ ...g, members: [...g.members] }))]);
        const nextGroups = mutator(
          prev.groups.map((g) => ({ ...g, members: [...g.members] })),
        );
        return { ...prev, groups: nextGroups };
      });
      setDirty(true);
    },
    [],
  );

  const handleUndo = useCallback(() => {
    setUndoStack((prev) => {
      if (prev.length === 0) return prev;
      const last = prev[prev.length - 1];
      setFile((f) => (f ? { ...f, groups: last } : f));
      setDirty(true);
      return prev.slice(0, -1);
    });
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "z") {
        if (undoStack.length > 0) {
          e.preventDefault();
          handleUndo();
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [undoStack.length, handleUndo]);

  const handleDropOnGroup = (
    targetGroupIdx: number,
    insertAtIdx: number | null,
    copyMode: boolean,
    rawPayload: DragPayload | null,
  ) => {
    if (!rawPayload || !file) return;
    if (kind === "pedgrp" && rawPayload.name.toLowerCase() === "male01") {
      notify(
        "err",
        "Aviso oficial da Rockstar no pedgrp.dat: evite usar 'male01' nos grupos de pedestres!",
      );
    }

    mutateGroups((groups) => {
      const targetGroup =
        groups.find((g) => g.index === targetGroupIdx) ?? groups[targetGroupIdx];
      if (!targetGroup) return groups;

      if (rawPayload.source === "palette") {
        const pos =
          insertAtIdx === null
            ? targetGroup.members.length
            : Math.max(0, Math.min(targetGroup.members.length, insertAtIdx));
        targetGroup.members.splice(pos, 0, rawPayload.name);
        return groups;
      }

      // Dragged from another group or reordered within the same group
      const srcGroup =
        groups.find((g) => g.index === rawPayload.groupIndex) ??
        groups[rawPayload.groupIndex];
      if (!srcGroup) return groups;

      if (rawPayload.groupIndex === targetGroupIdx) {
        if (copyMode) {
          const pos =
            insertAtIdx === null ? targetGroup.members.length : insertAtIdx;
          targetGroup.members.splice(pos, 0, rawPayload.name);
        } else {
          const [moved] = srcGroup.members.splice(rawPayload.memberIndex, 1);
          if (!moved) return groups;
          let pos =
            insertAtIdx === null ? targetGroup.members.length : insertAtIdx;
          if (insertAtIdx !== null && rawPayload.memberIndex < insertAtIdx) {
            pos = Math.max(0, pos - 1);
          }
          targetGroup.members.splice(pos, 0, moved);
        }
      } else {
        if (!copyMode) {
          srcGroup.members.splice(rawPayload.memberIndex, 1);
        }
        const pos =
          insertAtIdx === null
            ? targetGroup.members.length
            : Math.max(0, Math.min(targetGroup.members.length, insertAtIdx));
        targetGroup.members.splice(pos, 0, rawPayload.name);
      }
      return groups;
    });

    setFocusedGroupIdx(targetGroupIdx);
    setDrag(null);
    setDragOverGroupIdx(null);
    setDragOverSlot(null);
  };

  const handleRemoveMember = (groupIndex: number, memberIndex: number) => {
    mutateGroups((groups) => {
      groups[groupIndex]?.members.splice(memberIndex, 1);
      return groups;
    });
  };

  const handleDuplicateMember = (groupIndex: number, memberIndex: number) => {
    mutateGroups((groups) => {
      const g = groups[groupIndex];
      if (!g) return groups;
      const item = g.members[memberIndex];
      if (item) g.members.splice(memberIndex + 1, 0, item);
      return groups;
    });
  };

  const handleAddFromPaletteClick = (modelName: string) => {
    if (!file || !file.groups[focusedGroupIdx]) return;
    if (kind === "pedgrp" && modelName.toLowerCase() === "male01") {
      notify(
        "err",
        "Aviso oficial da Rockstar no pedgrp.dat: evite usar 'male01' nos grupos de pedestres!",
      );
    }
    mutateGroups((groups) => {
      groups[focusedGroupIdx]?.members.push(modelName);
      return groups;
    });
    notify(
      "ok",
      `Adicionado '${modelName}' ao grupo #${focusedGroupIdx + 1} (${file.groups[focusedGroupIdx].label_pt})`,
    );
  };

  const handleSaveDirect = async () => {
    if (!file) return;
    if (!(await confirmGameWrite("data/ (grupos)"))) return;
    setSaving(true);
    try {
      const msg = await dataApi.saveGroupFileDirect(file);
      setDirty(false);
      notify("ok", msg);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleSaveModLoader = async () => {
    if (!file) return;
    setSaving(true);
    try {
      const res = await dataApi.saveGroupFileModLoader(file);
      setDirty(false);
      setFile((f) =>
        f
          ? {
              ...f,
              loaded_from_modloader: true,
              modloader_path: res.saved_files[0] ?? f.modloader_path,
            }
          : f,
      );
      onModLoaderSaved(res);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSaving(false);
    }
  };

  const filteredGroups = useMemo(() => {
    if (!file) return [] as DataGroupRow[];
    const q = groupSearch.trim().toLowerCase();
    return file.groups.filter((g) => {
      if (groupFilter === "overflow" && g.members.length <= limitValue) return false;
      if (
        groupFilter !== "all" &&
        groupFilter !== "overflow" &&
        g.category !== groupFilter
      ) {
        return false;
      }
      if (!q) return true;
      if (g.label_pt.toLowerCase().includes(q)) return true;
      if (g.comment.toLowerCase().includes(q)) return true;
      return g.members.some((m) => {
        if (m.toLowerCase().includes(q)) return true;
        const meta = modelLookup.get(m.toLowerCase());
        return meta?.game_display_name?.toLowerCase().includes(q) ?? false;
      });
    });
  }, [file, groupFilter, groupSearch, limitValue, modelLookup]);

  const filteredPalette = useMemo(() => {
    const q = paletteSearch.trim().toLowerCase();
    return catalogItems.filter((m) => {
      const used = usageCounts.get(m.model_name.toLowerCase()) ?? 0;
      if (paletteFilter === "unused" && used > 0) return false;
      if (!q) return true;
      return (
        String(m.id).includes(q) ||
        m.model_name.toLowerCase().includes(q) ||
        (m.game_display_name?.toLowerCase().includes(q) ?? false) ||
        (m.veh_class?.toLowerCase().includes(q) ?? false) ||
        (m.ped_type?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [catalogItems, paletteSearch, paletteFilter, usageCounts]);

  if (loading && !file) {
    return (
      <div className="flex flex-1 items-center justify-center gap-2 text-xs text-zinc-400">
        <Loader2 className="h-4 w-4 animate-spin text-amber-400" />
        Carregando {kind}.dat...
      </div>
    );
  }

  if (!file) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-2 p-6 text-center text-zinc-500">
        <AlertTriangle className="h-8 w-8 text-amber-500/70" />
        <div className="text-sm font-semibold text-zinc-300">
          Não foi possível abrir <code>data/{kind}.dat</code>
        </div>
        <button
          onClick={() => loadFile(preferModloader)}
          className="rounded-md border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs text-zinc-200 hover:bg-zinc-800"
        >
          Tentar novamente
        </button>
      </div>
    );
  }

  const focusedGroup = file.groups[focusedGroupIdx];

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden bg-zinc-950">
      {/* Top Tier Editor Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/70 px-4 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-2">
          <span className="flex items-center gap-1.5 font-mono text-sm font-bold text-amber-300">
            {kind === "cargrp" ? (
              <Car className="h-4 w-4 text-amber-400" />
            ) : (
              <User className="h-4 w-4 text-purple-400" />
            )}
            {file.file_name}
          </span>

          <span className="rounded-full border border-zinc-700 bg-zinc-800 px-2 py-0.5 font-mono text-[10px] text-zinc-300">
            {file.groups.length} grupos
          </span>

          {overflowStats.groupsOver > 0 ? (
            <button
              onClick={() =>
                setGroupFilter((f) => (f === "overflow" ? "all" : "overflow"))
              }
              title="Estes grupos possuem itens além do limite do jogo — itens excedentes ficam opacos e não spawnam no GTA vanilla"
              className="flex items-center gap-1 rounded-full border border-rose-500/50 bg-rose-500/20 px-2.5 py-0.5 font-mono text-[10px] font-bold text-rose-200 hover:bg-rose-500/30"
            >
              <AlertTriangle className="h-3 w-3 text-rose-400" />
              {overflowStats.groupsOver} grupo(s) acima do limite ({overflowStats.itemsOver}{" "}
              item(ns) não spawnam)
            </button>
          ) : (
            <span className="rounded-full border border-emerald-500/35 bg-emerald-500/10 px-2 py-0.5 font-mono text-[10px] text-emerald-300">
              Todos dentro do limite ({limitValue})
            </span>
          )}

          {file.modloader_path && (
            <div className="flex items-center rounded-md border border-zinc-700 bg-zinc-950 p-0.5 text-[10px]">
              <button
                onClick={() => setPreferModloader(false)}
                className={`rounded px-1.5 py-0.5 font-medium ${
                  !file.loaded_from_modloader
                    ? "bg-amber-500 text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                Original (data/)
              </button>
              <button
                onClick={() => setPreferModloader(true)}
                className={`rounded px-1.5 py-0.5 font-medium ${
                  file.loaded_from_modloader
                    ? "bg-emerald-500 text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-200"
                }`}
              >
                ModLoader
              </button>
            </div>
          )}
        </div>

        {/* Limit control + Undo + Save actions */}
        <div className="flex flex-wrap items-center gap-1.5">
          <div
            title={`Limite máximo carregado por grupo no GTA SA vanilla: ${file.vanilla_limit}. Aumente apenas se usar Fastman92 Limit Adjuster / OLA.`}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1 text-[11px]"
          >
            <span className="text-zinc-400">Limite/grupo:</span>
            <input
              type="number"
              min={1}
              max={200}
              value={limitValue}
              onChange={(e) =>
                setLimitValue(
                  Math.max(1, Math.min(200, parseInt(e.target.value, 10) || file.vanilla_limit)),
                )
              }
              className="w-10 bg-transparent text-center font-mono font-bold text-amber-300 outline-none"
            />
            {limitValue !== file.vanilla_limit && (
              <button
                onClick={() => setLimitValue(file.vanilla_limit)}
                title={`Restaurar limite vanilla (${file.vanilla_limit})`}
                className="text-[10px] text-zinc-400 hover:text-amber-300"
              >
                (vanilla {file.vanilla_limit})
              </button>
            )}
          </div>

          <button
            disabled={undoStack.length === 0}
            onClick={handleUndo}
            title="Desfazer (Ctrl+Z)"
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2 py-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
          >
            <Undo2 className="h-3.5 w-3.5" />
            {undoStack.length > 0 && (
              <span className="font-mono text-[10px]">{undoStack.length}</span>
            )}
          </button>

          <button
            disabled={saving}
            onClick={handleSaveModLoader}
            title={`Salvar em modloader/gta-studio/data/${file.file_name} sem modificar o arquivo original do jogo`}
            className="flex items-center gap-1 rounded-md bg-emerald-500 px-2.5 py-1.5 font-semibold text-zinc-950 hover:bg-emerald-400 disabled:opacity-40"
          >
            <Package className="h-3.5 w-3.5" />
            {saving ? "Salvando..." : `Salvar no ModLoader${dirty ? " *" : ""}`}
          </button>

          <button
            disabled={saving}
            onClick={handleSaveDirect}
            title={`Salvar diretamente em data/${file.file_name} (cria backup .bak automático)`}
            className="flex items-center gap-1 rounded-md border border-amber-500/40 bg-amber-500/15 px-2.5 py-1.5 font-semibold text-amber-200 hover:bg-amber-500 hover:text-zinc-950 disabled:opacity-40"
          >
            <Save className="h-3.5 w-3.5" />
            Salvar no Jogo (.bak)
          </button>

          <button
            onClick={() => loadFile(preferModloader)}
            title="Recarregar do disco"
            className="rounded-md border border-zinc-700 bg-zinc-900 p-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      {/* Filter & Search Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/80 bg-zinc-900/30 px-4 py-1.5 text-[11px]">
        <div className="flex flex-wrap items-center gap-1">
          {(
            [
              ["all", "Todos", "Exibir todos os grupos cadastrados no arquivo"],
              ["popcycle", "População", "Grupos vinculados às rotinas normais de pedestres e tráfego de popcycle.dat"],
              ["gang", "Gangues", "Grupos utilizados pelas 10 facções e gangues de rua"],
              ["special", "Especiais", "Grupos de missões especiais, viaturas de serviço e veículos raros"],
              ...(kind === "cargrp" ? ([["cheat", "Cheats", "Grupos ativados por códigos de trapaça (cheats)"]] as const) : []),
              ["overflow", `Acima do Limite (${overflowStats.groupsOver})`, "Filtrar apenas grupos que possuem mais modelos do que o limite do jogo"],
            ] as const
          ).map(([id, label, hint]) => (
            <button
              key={id}
              onClick={() => setGroupFilter(id)}
              title={hint}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                groupFilter === id
                  ? id === "overflow"
                    ? "bg-rose-500 text-zinc-950"
                    : "bg-amber-500 text-zinc-950"
                  : "border border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-2">
          <span className="hidden text-[10px] text-zinc-500 xl:inline">
            Arraste cards para mover/reordenar · Segure <kbd className="rounded bg-zinc-800 px-1 text-zinc-300">Ctrl</kbd> ao soltar para copiar
          </span>
          <div className="relative w-64">
            <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
            <input
              value={groupSearch}
              onChange={(e) => setGroupSearch(e.target.value)}
              placeholder={
                kind === "cargrp"
                  ? "Buscar grupo ou carro (ex.: euros, infernus)..."
                  : "Buscar grupo ou ped (ex.: BALLAS1, BMYRI)..."
              }
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500"
            />
          </div>
        </div>
      </div>

      {/* Main Split: Tier List (Center) + Draggable Catalog Palette (Right) */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* TIER LIST AREA */}
        <div className="min-h-0 flex-1 overflow-y-auto p-3 space-y-2.5">
          {filteredGroups.length === 0 ? (
            <div className="flex h-full items-center justify-center text-xs text-zinc-500">
              Nenhum grupo corresponde ao filtro atual.
            </div>
          ) : (
            filteredGroups.map((row) => {
              const isOverflow = row.members.length > limitValue;
              const isFocused = focusedGroupIdx === row.index;
              const isDragTarget = dragOverGroupIdx === row.index;
              const qLow = groupSearch.trim().toLowerCase();

              return (
                <div
                  key={row.index}
                  onClick={() => setFocusedGroupIdx(row.index)}
                  onDragOver={(e) => {
                    e.preventDefault();
                    e.dataTransfer.dropEffect = e.ctrlKey ? "copy" : "move";
                    if (dragOverGroupIdx !== row.index) {
                      setDragOverGroupIdx(row.index);
                    }
                  }}
                  onDragLeave={(e) => {
                    if (!e.currentTarget.contains(e.relatedTarget as Node)) {
                      if (dragOverGroupIdx === row.index) setDragOverGroupIdx(null);
                    }
                  }}
                  onDrop={(e) => {
                    e.preventDefault();
                    let payload = dragPayloadRef.current ?? dragPayload;
                    if (!payload) {
                      try {
                        const raw =
                          e.dataTransfer.getData("application/json") ||
                          e.dataTransfer.getData("text/plain");
                        if (raw) payload = JSON.parse(raw);
                      } catch {
                        return;
                      }
                    }
                    if (payload) {
                      handleDropOnGroup(row.index, null, e.ctrlKey, payload);
                    }
                  }}
                  className={`flex overflow-hidden rounded-xl border transition ${
                    isDragTarget
                      ? "border-emerald-400 bg-emerald-500/10 ring-2 ring-emerald-400/40"
                      : isFocused
                        ? "border-amber-500/50 bg-zinc-900/60"
                        : "border-zinc-800/90 bg-zinc-900/35"
                  }`}
                >
                  {/* Left Tier Header Column */}
                  <div
                    className={`flex w-52 shrink-0 flex-col justify-between border-r p-2.5 ${tierHeaderColor(row, isOverflow)}`}
                  >
                    <div>
                      <div className="flex items-center justify-between gap-1">
                        <span className="font-mono text-[10px] font-bold text-zinc-400">
                          #{String(row.index + 1).padStart(2, "0")}
                        </span>
                        <div className="flex items-center gap-1">
                          {row.city && (
                            <span className="rounded bg-zinc-950/80 px-1.5 py-0.2 font-mono text-[9px] font-bold text-sky-300">
                              {row.city}
                            </span>
                          )}
                          <span
                            className={`rounded px-1.5 py-0.5 font-mono text-[10px] font-bold ${
                              isOverflow
                                ? "bg-rose-500 text-zinc-950"
                                : row.members.length === limitValue
                                  ? "bg-amber-500/25 text-amber-200"
                                  : "bg-zinc-950/80 text-emerald-300"
                            }`}
                          >
                            {row.members.length}/{limitValue}
                          </span>
                        </div>
                      </div>

                      <div className="mt-1 text-xs font-bold leading-snug text-zinc-100">
                        {row.label_pt}
                      </div>
                      {row.comment && (
                        <div className="mt-0.5 break-all font-mono text-[9px] text-zinc-400/90">
                          {row.comment}
                        </div>
                      )}
                    </div>

                    {isOverflow && (
                      <div className="mt-2 flex items-center gap-1 rounded bg-rose-500/20 px-1.5 py-1 text-[10px] font-semibold text-rose-200">
                        <AlertTriangle className="h-3 w-3 shrink-0 text-rose-400" />
                        <span>
                          +{row.members.length - limitValue} excedente(s) opaco(s)
                        </span>
                      </div>
                    )}
                  </div>

                  {/* Right Tier Cards Container */}
                  <div
                    onDragOver={(e) => {
                      e.preventDefault();
                      e.dataTransfer.dropEffect = e.ctrlKey ? "copy" : "move";
                      if (dragOverGroupIdx !== row.index) {
                        setDragOverGroupIdx(row.index);
                      }
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      let payload = dragPayloadRef.current ?? dragPayload;
                      if (!payload) {
                        try {
                          const raw =
                            e.dataTransfer.getData("application/json") ||
                            e.dataTransfer.getData("text/plain");
                          if (raw) payload = JSON.parse(raw);
                        } catch {
                          return;
                        }
                      }
                      if (payload) {
                        handleDropOnGroup(row.index, null, e.ctrlKey, payload);
                      }
                    }}
                    className="flex min-h-[104px] flex-1 flex-wrap content-start items-stretch gap-1.5 p-2"
                  >
                    {row.members.length === 0 ? (
                      <div className="flex w-full items-center justify-center rounded-lg border border-dashed border-zinc-800 py-6 text-[11px] text-zinc-500">
                        Arraste {kind === "cargrp" ? "veículos" : "pedestres"} aqui...
                      </div>
                    ) : (
                      row.members.map((memberName, mIdx) => {
                        const meta = modelLookup.get(memberName.toLowerCase());
                        const txdName = meta?.txd_name ?? memberName;
                        const displayName = meta?.game_display_name;
                        const isOver = mIdx >= limitValue;
                        const isSearchHit =
                          qLow.length > 0 &&
                          (memberName.toLowerCase().includes(qLow) ||
                            (displayName?.toLowerCase().includes(qLow) ?? false));
                        const isSlotHover =
                          dragOverSlot?.groupIndex === row.index &&
                          dragOverSlot?.memberIndex === mIdx;

                        return (
                          <div key={`${row.index}-${mIdx}-${memberName}`} className="flex items-stretch">
                            {/* Visual Limit Divider right before the first overflowing item! */}
                            {mIdx === limitValue && (
                              <div
                                title={`Limite vanilla de ${limitValue} itens por grupo atingido! Tudo à direita fica opaco e é ignorado pelo GTA SA sem Limit Adjuster.`}
                                className="mr-1.5 flex flex-col items-center justify-center rounded-md border border-dashed border-rose-500/70 bg-rose-950/40 px-1.5 py-1 text-center"
                              >
                                <AlertTriangle className="h-3.5 w-3.5 text-rose-400" />
                                <span className="mt-0.5 font-mono text-[8px] font-black uppercase leading-tight text-rose-300">
                                  LIMITE
                                  <br />
                                  {limitValue}
                                </span>
                                <span className="mt-0.5 text-[7px] text-rose-300/80">
                                  NÃO SPAWNA
                                </span>
                              </div>
                            )}

                            {/* Draggable Model Card */}
                            <div
                              draggable
                              onDragStart={(e) => {
                                const payload: DragPayload = {
                                  source: "group",
                                  groupIndex: row.index,
                                  memberIndex: mIdx,
                                  name: memberName,
                                };
                                setDrag(payload);
                                e.dataTransfer.effectAllowed = "all";
                                e.dataTransfer.setData(
                                  "application/json",
                                  JSON.stringify(payload),
                                );
                                e.dataTransfer.setData(
                                  "text/plain",
                                  JSON.stringify(payload),
                                );
                              }}
                              onDragOver={(e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                e.dataTransfer.dropEffect = e.ctrlKey ? "copy" : "move";
                                setDragOverGroupIdx(row.index);
                                setDragOverSlot({
                                  groupIndex: row.index,
                                  memberIndex: mIdx,
                                });
                              }}
                              onDrop={(e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                let payload = dragPayloadRef.current ?? dragPayload;
                                if (!payload) {
                                  try {
                                    const raw =
                                      e.dataTransfer.getData("application/json") ||
                                      e.dataTransfer.getData("text/plain");
                                    if (raw) payload = JSON.parse(raw);
                                  } catch {
                                    return;
                                  }
                                }
                                if (payload) {
                                  handleDropOnGroup(
                                    row.index,
                                    mIdx,
                                    e.ctrlKey,
                                    payload,
                                  );
                                }
                              }}
                              onDragEnd={() => {
                                setDrag(null);
                                setDragOverGroupIdx(null);
                                setDragOverSlot(null);
                              }}
                              title={
                                isOver
                                  ? `${memberName}${displayName ? ` (${displayName})` : ""} — Posição #${mIdx + 1} EXCEDE o limite de ${limitValue}! Não spawna no GTA SA vanilla. Arraste para antes da linha limite.`
                                  : `${memberName}${displayName ? ` (${displayName})` : ""} — Posição #${mIdx + 1}${meta ? ` (ID ${meta.id})` : ""}. Arraste para reordenar ou mover (Ctrl para copiar).`
                              }
                              className={`group/card relative flex w-[88px] cursor-grab flex-col items-center rounded-lg border p-1 transition active:cursor-grabbing ${
                                isSlotHover
                                  ? "border-l-4 border-l-amber-400 border-amber-400/70 bg-amber-500/15"
                                  : isSearchHit
                                    ? "border-amber-400 bg-amber-500/20 ring-2 ring-amber-400/50"
                                    : isOver
                                      ? "border-dashed border-rose-500/60 bg-zinc-950/60 opacity-45 saturate-50 hover:opacity-85"
                                      : "border-zinc-800 bg-zinc-950/90 hover:border-zinc-600"
                              }`}
                            >
                              {/* Position badge top-left */}
                              <span
                                className={`absolute left-1 top-1 z-10 rounded px-1 py-0.2 font-mono text-[8px] font-bold ${
                                  isOver
                                    ? "bg-rose-600/90 text-white"
                                    : "bg-zinc-950/85 text-zinc-300"
                                }`}
                              >
                                #{mIdx + 1}
                              </span>

                              {/* Hover duplicate & remove buttons */}
                              <div className="absolute right-0.5 top-0.5 z-10 flex items-center gap-0.5 opacity-0 transition group-hover/card:opacity-100">
                                <button
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    handleDuplicateMember(row.index, mIdx);
                                  }}
                                  title="Duplicar neste grupo (aumenta chance de spawn)"
                                  className="rounded bg-zinc-900/90 p-0.5 text-zinc-300 hover:bg-emerald-500 hover:text-zinc-950"
                                >
                                  <Copy className="h-2.5 w-2.5" />
                                </button>
                                <button
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    handleRemoveMember(row.index, mIdx);
                                  }}
                                  title="Remover deste grupo"
                                  className="rounded bg-zinc-900/90 p-0.5 text-zinc-300 hover:bg-rose-500 hover:text-zinc-950"
                                >
                                  <X className="h-2.5 w-2.5" />
                                </button>
                              </div>

                              {/* 3D Adaptive Thumbnail */}
                              <ModelMiniThumb
                                modelName={meta?.model_name ?? memberName}
                                txdName={txdName}
                                kind={kind}
                                canRender3D={canRender3D}
                                cacheEpoch={cacheEpoch}
                                sizeClass="h-14 w-full"
                              />

                              {/* Name + Optional Game Name */}
                              <div className="mt-1 w-full truncate text-center font-mono text-[10px] font-bold text-zinc-100">
                                {memberName}
                              </div>
                              <div className="w-full truncate text-center text-[9px] text-zinc-400">
                                {isOver
                                  ? "Fora do limite"
                                  : displayName ?? (meta ? `#${meta.id}` : "Não no IDE")}
                              </div>
                            </div>
                          </div>
                        );
                      })
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* RIGHT PALETTE: Draggable Catalog of All Vehicles / Pedestrians */}
        <aside className="flex w-72 shrink-0 flex-col border-l border-zinc-800 bg-zinc-950">
          <div className="space-y-2 border-b border-zinc-800 bg-zinc-900/45 p-2.5">
            <div className="flex items-center justify-between text-xs font-bold text-zinc-100">
              <span>
                Catálogo ({kind === "cargrp" ? "Veículos" : "Pedestres"})
              </span>
              <span className="font-mono text-[10px] text-zinc-400">
                {filteredPalette.length}
              </span>
            </div>
            <div className="text-[10px] text-zinc-400">
              Arraste para qualquer grupo ou clique <strong>+</strong> para inserir em{" "}
              <span className="font-semibold text-amber-300">
                #{focusedGroupIdx + 1} {focusedGroup?.label_pt ?? ""}
              </span>
            </div>

            <div className="relative">
              <Search className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-zinc-500" />
              <input
                value={paletteSearch}
                onChange={(e) => setPaletteSearch(e.target.value)}
                placeholder={
                  kind === "cargrp"
                    ? "Buscar ID ou carro..."
                    : "Buscar ID ou pedestre..."
                }
                className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-6 pr-2 text-[11px] text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500"
              />
            </div>

            <div className="flex gap-1 text-[10px]">
              <button
                onClick={() => setPaletteFilter("all")}
                className={`flex-1 rounded py-1 font-medium ${
                  paletteFilter === "all"
                    ? "bg-amber-500 text-zinc-950"
                    : "border border-zinc-800 bg-zinc-900 text-zinc-400"
                }`}
              >
                Todos ({catalogItems.length})
              </button>
              <button
                onClick={() => setPaletteFilter("unused")}
                className={`flex-1 rounded py-1 font-medium ${
                  paletteFilter === "unused"
                    ? "bg-amber-500 text-zinc-950"
                    : "border border-zinc-800 bg-zinc-900 text-zinc-400"
                }`}
              >
                Fora dos grupos
              </button>
            </div>
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto p-2 space-y-1">
            {filteredPalette.map((m) => {
              const usedCount = usageCounts.get(m.model_name.toLowerCase()) ?? 0;
              return (
                <div
                  key={`${m.id}-${m.model_name}`}
                  draggable
                  onDragStart={(e) => {
                    const payload: DragPayload = {
                      source: "palette",
                      name: m.model_name,
                    };
                    setDrag(payload);
                    e.dataTransfer.effectAllowed = "all";
                    e.dataTransfer.setData(
                      "application/json",
                      JSON.stringify(payload),
                    );
                    e.dataTransfer.setData(
                      "text/plain",
                      JSON.stringify(payload),
                    );
                  }}
                  onDragEnd={() => {
                    setDrag(null);
                    setDragOverGroupIdx(null);
                    setDragOverSlot(null);
                  }}
                  className="group flex cursor-grab select-none items-center gap-2 rounded-lg border border-zinc-800/80 bg-zinc-900/50 p-1.5 transition hover:border-amber-500/50 hover:bg-zinc-900 active:cursor-grabbing"
                >
                  <ModelMiniThumb
                    modelName={m.model_name}
                    txdName={m.txd_name}
                    kind={kind}
                    canRender3D={canRender3D}
                    cacheEpoch={cacheEpoch}
                    sizeClass="h-10 w-10"
                  />
                  <div className="min-w-0 flex-1 pointer-events-none select-none">
                    <div className="flex items-center gap-1">
                      <span className="truncate font-mono text-[11px] font-bold text-zinc-100">
                        {m.model_name}
                      </span>
                      <span className="font-mono text-[9px] text-amber-400">
                        #{m.id}
                      </span>
                    </div>
                    <div className="flex items-center gap-1.5 truncate text-[10px] text-zinc-400">
                      <span className="truncate">
                        {m.game_display_name ?? m.veh_class ?? m.ped_type ?? m.txd_name}
                      </span>
                      {usedCount > 0 ? (
                        <span className="shrink-0 rounded bg-emerald-500/15 px-1 font-mono text-[9px] text-emerald-300">
                          ×{usedCount}
                        </span>
                      ) : (
                        <span className="shrink-0 rounded bg-zinc-800 px-1 font-mono text-[9px] text-zinc-500">
                          0
                        </span>
                      )}
                    </div>
                  </div>
                  <button
                    onClick={() => handleAddFromPaletteClick(m.model_name)}
                    title={`Adicionar '${m.model_name}' ao grupo #${focusedGroupIdx + 1}`}
                    className="rounded-md border border-zinc-700 bg-zinc-950 p-1 text-zinc-300 hover:border-emerald-500 hover:bg-emerald-500 hover:text-zinc-950"
                  >
                    <Plus className="h-3.5 w-3.5" />
                  </button>
                </div>
              );
            })}
          </div>
        </aside>
      </div>
    </div>
  );
}
