import { useCallback, useEffect, useMemo, useState } from "react";
import { uiLocale } from "../i18n";
import { HistoryCalendar, dayKey } from "./HistoryCalendar";
import {
  Archive,
  Box,
  Clock,
  ExternalLink,
  FileCode2,
  FileText,
  FolderOpen,
  Globe,
  Headphones,
  History,
  Image as ImageIcon,
  Layers,
  Package,
  Paintbrush,
  PersonStanding,
  RefreshCw,
  Search,
  CalendarDays,
  Trash2,
  AlertCircle,
  Undo2,
  RotateCcw,
  ShieldCheck,
} from "lucide-react";
import {
  historyApi,
  type ChangeLogEntry,
  type ChangeLogTarget,
  type HistorySnapshot,
  type OriginalsSnapshot,
} from "../api/historyApi";

interface HistoryViewProps {
  isActive?: boolean;
  gtaRootDir: string | null;
  onOpenTargetInStudio: (target: ChangeLogTarget) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type CategoryFilter =
  | "all"
  | "modloader_only"
  | "txd"
  | "img"
  | "map_ipl"
  | "map_ide"
  | "ifp"
  | "dff"
  | "audio"
  | "data"
  | "artcraft"
  | "batch";

const CATEGORY_META: Record<
  string,
  { label: string; badgeClass: string; Icon: typeof FileText }
> = {
  txd: {
    label: "TXD",
    badgeClass: "border-amber-500/40 bg-amber-500/15 text-amber-300",
    Icon: ImageIcon,
  },
  img: {
    label: "IMG",
    badgeClass: "border-sky-500/40 bg-sky-500/15 text-sky-300",
    Icon: Archive,
  },
  map_ipl: {
    label: "Mapa IPL",
    badgeClass: "border-indigo-500/40 bg-indigo-500/15 text-indigo-300",
    Icon: Globe,
  },
  map_ide: {
    label: "Mapa IDE",
    badgeClass: "border-cyan-500/40 bg-cyan-500/15 text-cyan-300",
    Icon: FileCode2,
  },
  ifp: {
    label: "IFP",
    badgeClass: "border-fuchsia-500/40 bg-fuchsia-500/15 text-fuchsia-300",
    Icon: PersonStanding,
  },
  dff: {
    label: "DFF 3D",
    badgeClass: "border-violet-500/40 bg-violet-500/15 text-violet-300",
    Icon: Box,
  },
  audio: {
    label: "Áudio",
    badgeClass: "border-teal-500/40 bg-teal-500/15 text-teal-300",
    Icon: Headphones,
  },
  data: {
    label: "Pasta Data",
    badgeClass: "border-lime-500/40 bg-lime-500/15 text-lime-300",
    Icon: FileCode2,
  },
  modloader: {
    label: "ModLoader",
    badgeClass: "border-emerald-500/40 bg-emerald-500/15 text-emerald-300",
    Icon: Package,
  },
  artcraft: {
    label: "ArtCraft",
    badgeClass: "border-pink-500/40 bg-pink-500/15 text-pink-300",
    Icon: Paintbrush,
  },
  batch: {
    label: "Em Massa",
    badgeClass: "border-orange-500/40 bg-orange-500/15 text-orange-300",
    Icon: Layers,
  },
  other: {
    label: "Arquivo",
    badgeClass: "border-zinc-700 bg-zinc-800 text-zinc-300",
    Icon: FileText,
  },
};

function formatDateTime(ms: number): string {
  try {
    return new Date(ms).toLocaleString(uiLocale(), {
      day: "2-digit",
      month: "2-digit",
      year: "numeric",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });
  } catch {
    return String(ms);
  }
}

function formatRelative(ms: number): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - ms) / 1000));
  if (diffSec < 10) return "agora";
  if (diffSec < 60) return `há ${diffSec}s`;
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `há ${diffMin} min`;
  const diffH = Math.floor(diffMin / 60);
  if (diffH < 24) return `há ${diffH}h`;
  const diffD = Math.floor(diffH / 24);
  return `há ${diffD}d`;
}

function studioShortcutLabel(t: ChangeLogTarget): string {
  switch (t.kind) {
    case "txd":
      return "Abrir no Editor TXD";
    case "img":
      return "Abrir no IMG Explorer";
    case "dff":
    case "col":
      return "Abrir no Viewport 3D";
    case "ifp":
      return "Abrir em Animações IFP";
    case "ipl":
      return "Visualizar IPL";
    case "ide":
    case "txt":
      return "Abrir Arquivo";
    case "audio":
      return "Reproduzir Áudio";
    case "dir":
      return "Abrir Pasta";
    default:
      return "Abrir no Explorer";
  }
}

export function HistoryView({
  isActive = true,
  gtaRootDir,
  onOpenTargetInStudio,
  notify,
}: HistoryViewProps) {
  const [snapshot, setSnapshot] = useState<HistorySnapshot | null>(null);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<CategoryFilter>("all");
  /** Local day (`YYYY-MM-DD`) picked in the calendar; `null` = every day. */
  const [selectedDay, setSelectedDay] = useState<string | null>(null);
  const [showCalendar, setShowCalendar] = useState(() => {
    try {
      return localStorage.getItem("history_show_calendar") !== "0";
    } catch {
      return true;
    }
  });
  const toggleCalendar = () => {
    const next = !showCalendar;
    setShowCalendar(next);
    if (!next) setSelectedDay(null);
    try {
      localStorage.setItem("history_show_calendar", next ? "1" : "0");
    } catch {
      /* per-viewer convenience only */
    }
  };
  const [confirmClear, setConfirmClear] = useState(false);
  const [view, setView] = useState<"log" | "originals">("log");
  const [originals, setOriginals] = useState<OriginalsSnapshot | null>(null);
  /** Key of the action waiting for a second click ("revert:<id>" / "orig:<path>|<entry>"). */
  const [confirmKey, setConfirmKey] = useState<string | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const entries = snapshot?.entries ?? [];

  const loadHistory = useCallback(async () => {
    setLoading(true);
    try {
      const data = await historyApi.list();
      setSnapshot(data);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoading(false);
    }
    try {
      setOriginals(await historyApi.listOriginals());
    } catch {
      setOriginals(null);
    }
  }, [notify]);

  const runConfirmed = async (key: string, action: () => Promise<string>) => {
    if (confirmKey !== key) {
      setConfirmKey(key);
      return;
    }
    setConfirmKey(null);
    setBusyKey(key);
    try {
      notify("ok", await action());
      await loadHistory();
    } catch (e) {
      notify("err", String(e));
    } finally {
      setBusyKey(null);
    }
  };

  const revertEntry = (entry: ChangeLogEntry) =>
    runConfirmed(`revert:${entry.id}`, async () => (await historyApi.revert(entry.id)).message);

  const lastChangeFor = (filePath: string, imgEntry: string | null) =>
    entries.find(
      (e) =>
        !e.reverted_by &&
        (e.backups ?? []).some(
          (b) =>
            b.file_path.toLowerCase() === filePath.toLowerCase() &&
            (b.img_entry ?? "").toLowerCase() === (imgEntry ?? "").toLowerCase(),
        ),
    ) ?? null;

  const handleManualBackup = async () => {
    setBusyKey("backup");
    try {
      notify("ok", await historyApi.manualBackup());
      await loadHistory();
    } catch (e) {
      notify("err", String(e));
    } finally {
      setBusyKey(null);
    }
  };

  const restoreOriginal = (filePath: string, imgEntry: string | null) =>
    runConfirmed(`orig:${filePath}|${imgEntry ?? ""}`, () =>
      historyApi.restoreOriginal(filePath, imgEntry),
    );

  const originalFor = useCallback(
    (filePath: string, imgEntry: string | null) =>
      originals?.items.find(
        (o) =>
          o.file_path.toLowerCase() === filePath.toLowerCase() &&
          (o.img_entry ?? "").toLowerCase() === (imgEntry ?? "").toLowerCase(),
      ) ?? null,
    [originals],
  );

  const modifiedOriginals = useMemo(
    () => (originals?.items ?? []).filter((o) => o.modified),
    [originals],
  );

  useEffect(() => {
    if (isActive) {
      loadHistory();
    }
  }, [isActive, gtaRootDir, loadHistory]);


  const counts = useMemo(() => {
    let modloader = 0;
    let direct = 0;
    for (const e of entries) {
      if (e.via_modloader) modloader += 1;
      else direct += 1;
    }
    return { total: entries.length, modloader, direct };
  }, [entries]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return entries.filter((e: ChangeLogEntry) => {
      if (selectedDay && dayKey(e.timestamp_ms) !== selectedDay) return false;
      if (filter === "modloader_only" && !e.via_modloader) return false;
      if (
        filter !== "all" &&
        filter !== "modloader_only" &&
        e.category !== filter
      ) {
        return false;
      }
      if (!q) return true;
      if (e.action.toLowerCase().includes(q)) return true;
      if (e.summary.toLowerCase().includes(q)) return true;
      if (e.details && e.details.toLowerCase().includes(q)) return true;
      return e.targets.some(
        (t) =>
          t.label.toLowerCase().includes(q) ||
          t.file_path.toLowerCase().includes(q) ||
          (t.img_entry && t.img_entry.toLowerCase().includes(q)),
      );
    });
  }, [entries, filter, query, selectedDay]);

  const handleClear = async () => {
    try {
      const next = await historyApi.clear();
      setSnapshot(next);
      setConfirmClear(false);
      notify("ok", "Histórico e arquivo .log limpos.");
    } catch (e) {
      notify("err", String(e));
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950 text-zinc-100">
      {/* Top Ribbon */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/70 px-4 py-2.5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-amber-500/35 bg-amber-500/15 text-amber-300">
            <History className="h-4 w-4" />
          </div>
          <div>
            <div className="flex items-center gap-2 text-sm font-bold text-zinc-100">
              Histórico de Alterações &amp; Log
              <span className="rounded-full border border-zinc-700 bg-zinc-800 px-2 py-0.5 font-mono text-[10px] font-medium text-zinc-300">
                {counts.total} registro(s)
              </span>
              {counts.modloader > 0 && (
                <span className="rounded-full border border-emerald-500/35 bg-emerald-500/10 px-2 py-0.5 font-mono text-[10px] font-medium text-emerald-300">
                  {counts.modloader} ModLoader
                </span>
              )}
              {counts.direct > 0 && (
                <span className="rounded-full border border-amber-500/35 bg-amber-500/10 px-2 py-0.5 font-mono text-[10px] font-medium text-amber-300">
                  {counts.direct} Direto
                </span>
              )}
            </div>
            <div className="font-mono text-[10px] text-zinc-400">
              Arquivo de log:{" "}
              <span className="text-zinc-300">
                {snapshot?.log_file_path ?? "Carregando..."}
              </span>
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          <button
            onClick={() => setView(view === "log" ? "originals" : "log")}
            title="Arquivos do jogo alterados diretamente pelo GTA Studio, com o original guardado em gta-studio-backups"
            className={`flex items-center gap-1 rounded-md border px-2.5 py-1.5 font-medium ${
              view === "originals"
                ? "border-amber-500 bg-amber-500 text-zinc-950"
                : "border-amber-500/40 bg-amber-500/10 text-amber-200 hover:bg-amber-500/20"
            }`}
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            {view === "originals" ? "Voltar ao histórico" : `Arquivos modificados (${modifiedOriginals.length})`}
          </button>

          <button
            onClick={() => void handleManualBackup()}
            disabled={busyKey !== null}
            title="Guarda agora como estão todos os arquivos do jogo que o GTA Studio alterou e a pasta modloader/gta-studio. Restaure depois pelo botão Restaurar backup no histórico."
            className="flex items-center gap-1 rounded-md bg-emerald-600 px-2.5 py-1.5 font-semibold text-white hover:bg-emerald-500 disabled:opacity-40"
          >
            <Archive className={`h-3.5 w-3.5 ${busyKey === "backup" ? "animate-pulse" : ""}`} />
            Fazer backup agora
          </button>

          <button
            onClick={loadHistory}
            disabled={loading}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-zinc-200 hover:bg-zinc-800 disabled:opacity-40"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Atualizar
          </button>

          <button
            disabled={!snapshot?.log_file_path}
            onClick={() =>
              snapshot?.log_file_path &&
              historyApi
                .openExternal(snapshot.log_file_path)
                .catch((e) => notify("err", String(e)))
            }
            title="Abrir o arquivo gta-studio-changes.log no editor de texto padrão"
            className="flex items-center gap-1 rounded-md border border-sky-500/40 bg-sky-500/15 px-2.5 py-1.5 font-medium text-sky-200 hover:bg-sky-500 hover:text-zinc-950 disabled:opacity-40"
          >
            <FileText className="h-3.5 w-3.5" />
            Abrir .log
          </button>

          <button
            disabled={!snapshot?.log_file_path}
            onClick={() =>
              snapshot?.log_file_path &&
              historyApi
                .revealInExplorer(snapshot.log_file_path)
                .catch((e) => notify("err", String(e)))
            }
            title="Mostrar o arquivo de log na pasta do Windows Explorer"
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-zinc-200 hover:bg-zinc-800 disabled:opacity-40"
          >
            <FolderOpen className="h-3.5 w-3.5" />
            Pasta do Log
          </button>

          {entries.length > 0 && !confirmClear && (
            <button
              onClick={() => setConfirmClear(true)}
              className="flex items-center gap-1 rounded-md border border-rose-500/35 bg-rose-500/10 px-2.5 py-1.5 text-rose-300 hover:bg-rose-500/20"
            >
              <Trash2 className="h-3.5 w-3.5" />
              Limpar
            </button>
          )}
          {confirmClear && (
            <div className="flex items-center gap-1 rounded-md border border-rose-500/50 bg-rose-950/60 px-2 py-1">
              <span className="text-[11px] text-rose-200">Limpar todo o log?</span>
              <button
                onClick={handleClear}
                className="rounded bg-rose-500 px-2 py-0.5 text-[11px] font-bold text-zinc-950 hover:bg-rose-400"
              >
                Confirmar
              </button>
              <button
                onClick={() => setConfirmClear(false)}
                className="rounded border border-zinc-700 px-1.5 py-0.5 text-[11px] text-zinc-300 hover:bg-zinc-800"
              >
                Cancelar
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Filter & Search Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/80 bg-zinc-900/35 px-4 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-1">
          {(
            [
              ["all", "Todas"],
              ["modloader_only", "ModLoader"],
              ["txd", "TXD"],
              ["img", "IMG"],
              ["map_ipl", "Mapa IPL"],
              ["map_ide", "Mapa IDE"],
              ["ifp", "IFP"],
              ["dff", "DFF"],
              ["audio", "Áudio"],
              ["data", "Pasta Data"],
              ["artcraft", "ArtCraft"],
              ["batch", "Em Massa"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              onClick={() => setFilter(id)}
              className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition ${
                filter === id
                  ? id === "modloader_only"
                    ? "bg-emerald-500 text-zinc-950"
                    : "bg-amber-500 text-zinc-950"
                  : "border border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-2">
        <button
          onClick={toggleCalendar}
          title={showCalendar ? "Ocultar o calendário e ver todas as alterações" : "Mostrar o calendário para ver as alterações por dia"}
          className={`flex items-center gap-1 rounded-md px-2.5 py-1 text-[11px] font-medium ${
            showCalendar
              ? "bg-amber-500 text-zinc-950"
              : "border border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
          }`}
        >
          <CalendarDays className="h-3.5 w-3.5" />
          Calendário
        </button>
        <div className="relative w-72 max-w-full">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Buscar arquivo, ação, TXD, IPL, pasta..."
            className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-3 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500"
          />
        </div>
        </div>
      </div>

      {/* Timeline Feed, with the day calendar beside it */}
      <div className="flex min-h-0 flex-1 gap-3 px-4 py-3">
      {view === "log" && showCalendar && entries.length > 0 && (
        <div className="hidden overflow-y-auto md:block">
          <HistoryCalendar
            timestamps={entries.map((e) => e.timestamp_ms)}
            selected={selectedDay}
            onSelect={setSelectedDay}
          />
        </div>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {view === "originals" ? (
          <div className="mx-auto max-w-5xl space-y-2">
            <div className="rounded-xl border border-amber-500/30 bg-amber-500/5 p-3 text-xs text-zinc-300">
              <div className="flex items-center gap-1.5 font-semibold text-amber-200">
                <ShieldCheck className="h-4 w-4" />
                Originais guardados do jogo
              </div>
              <p className="mt-1 text-zinc-400">
                Antes de alterar um arquivo direto no jogo (sem ModLoader), o GTA Studio guarda a versão
                original e o estado antes de cada alteração em{" "}
                <code className="text-zinc-200">{originals?.store_path ?? "gta-studio-backups"}</code>.
                Essa pasta fica fora do <code className="text-zinc-200">modloader/</code>, então o jogo
                nunca a carrega.
              </p>
            </div>
            {(originals?.items.length ?? 0) === 0 ? (
              <div className="py-10 text-center text-xs text-zinc-500">
                Nenhum arquivo do jogo foi alterado diretamente pelo GTA Studio desde que o backup foi ativado.
              </div>
            ) : (
              (originals?.items ?? []).map((o) => {
                const key = `orig:${o.file_path}|${o.img_entry ?? ""}`;
                const meta = CATEGORY_META[o.kind] ?? CATEGORY_META.other;
                return (
                  <div
                    key={key}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-zinc-800 bg-zinc-900/55 px-3 py-2"
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className={`rounded-md border px-1.5 py-0.5 text-[10px] font-semibold ${meta.badgeClass}`}>
                          {meta.label}
                        </span>
                        <span className="truncate font-mono text-xs text-zinc-100">{o.label}</span>
                        {o.modified ? (
                          <span className="rounded border border-amber-500/40 bg-amber-500/10 px-1.5 py-0.5 text-[10px] text-amber-300">
                            {o.created ? "Criado pelo GTA Studio" : "Modificado"}
                          </span>
                        ) : (
                          <span className="rounded border border-emerald-500/40 bg-emerald-500/10 px-1.5 py-0.5 text-[10px] text-emerald-300">
                            Igual ao original
                          </span>
                        )}
                      </div>
                      <div className="mt-0.5 truncate font-mono text-[10px] text-zinc-500">
                        {o.file_path}
                        {o.img_entry ? ` → ${o.img_entry}` : ""}
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5">
                    {(() => {
                      const last = lastChangeFor(o.file_path, o.img_entry);
                      if (!last) return null;
                      const k = `revert:${last.id}`;
                      return (
                        <button
                          onClick={() => revertEntry(last)}
                          disabled={busyKey !== null}
                          title={`Desfazer a última alteração deste arquivo: "${last.action}" de ${formatDateTime(last.timestamp_ms)} (vira uma nova entrada no histórico)`}
                          className={`flex items-center gap-1 rounded-md border px-2.5 py-1 text-[11px] font-semibold disabled:opacity-40 ${
                            confirmKey === k
                              ? "border-rose-400 bg-rose-500 text-zinc-950"
                              : "border-sky-500/40 bg-sky-500/10 text-sky-200 hover:bg-sky-500/25"
                          }`}
                        >
                          <Undo2 className={`h-3.5 w-3.5 ${busyKey === k ? "animate-spin" : ""}`} />
                          {confirmKey === k ? "Confirmar reversão" : "Desfazer última alteração"}
                        </button>
                      );
                    })()}
                    {o.modified && (
                      <button
                        onClick={() => restoreOriginal(o.file_path, o.img_entry)}
                        disabled={busyKey !== null}
                        className={`flex items-center gap-1 rounded-md border px-2.5 py-1 text-[11px] font-semibold disabled:opacity-40 ${
                          confirmKey === key
                            ? "border-rose-400 bg-rose-500 text-zinc-950"
                            : "border-amber-500/40 bg-amber-500/10 text-amber-200 hover:bg-amber-500/20"
                        }`}
                      >
                        <RotateCcw className={`h-3.5 w-3.5 ${busyKey === key ? "animate-spin" : ""}`} />
                        {confirmKey === key ? "Confirmar" : o.created ? "Remover (não é do jogo)" : "Restaurar original"}
                      </button>
                    )}
                    </div>
                  </div>
                );
              })
            )}
          </div>
        ) : filtered.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-zinc-500">
            <History className="h-10 w-10 text-zinc-700" />
            <div className="text-sm font-semibold text-zinc-300">
              {entries.length === 0
                ? "Nenhuma alteração registrada ainda"
                : "Nenhum registro corresponde ao filtro atual"}
            </div>
            <p className="max-w-md text-xs text-zinc-500">
              Toda alteração salva no GTA Studio (TXD, IMG, Mapa IPL/IDE, IFP, DFF,
              ArtCraft, Em Massa e ModLoader) é gravada automaticamente no arquivo{" "}
              <code className="text-zinc-300">gta-studio-changes.log</code> e aparece
              aqui com atalhos diretos para os arquivos.
            </p>
          </div>
        ) : (
          <div className="mx-auto max-w-5xl space-y-2.5">
            {filtered.map((entry) => {
              const meta = CATEGORY_META[entry.category] ?? CATEGORY_META.other;
              const CatIcon = meta.Icon;
              return (
                <div
                  key={entry.id}
                  className="rounded-xl border border-zinc-800/90 bg-zinc-900/55 p-3 transition hover:border-zinc-700"
                >
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-2">
                      <span
                        className={`inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[10px] font-semibold ${meta.badgeClass}`}
                      >
                        <CatIcon className="h-3 w-3" />
                        {meta.label}
                      </span>
                      {entry.via_modloader ? (
                        <span className="inline-flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-300">
                          <Package className="h-3 w-3" />
                          ModLoader
                        </span>
                      ) : (
                        <span className="inline-flex items-center rounded-md border border-zinc-700 bg-zinc-800/80 px-2 py-0.5 text-[10px] font-medium text-zinc-300">
                          Direto
                        </span>
                      )}
                      {entry.source === "mcp" && (
                        <span
                          className="inline-flex items-center rounded-md border border-violet-500/40 bg-violet-500/15 px-2 py-0.5 text-[10px] font-semibold text-violet-300"
                          title="Alteração feita por um agente de IA pelo servidor MCP"
                        >
                          IA (MCP)
                        </span>
                      )}
                      <span className="text-xs font-bold text-zinc-100">
                        {entry.action}
                      </span>
                      {entry.reverted_by && (
                        <span className="inline-flex items-center gap-1 rounded-md border border-zinc-600 bg-zinc-800 px-2 py-0.5 text-[10px] font-semibold text-zinc-400">
                          <Undo2 className="h-3 w-3" />
                          Revertido
                        </span>
                      )}
                      {!entry.reverted_by && (() => {
                        const n = (entry.backups?.length ?? 0) + (entry.after?.length ?? 0);
                        const isBackup = entry.action === "Backup manual";
                        return (
                        <button
                          onClick={() => revertEntry(entry)}
                          disabled={busyKey !== null || n === 0}
                          title={
                            n === 0
                              ? "Sem cópia do estado anterior: esta alteração foi feita antes do sistema de backup"
                              : isBackup
                                ? `Voltar ${n} arquivo(s) para como estavam neste backup (vira uma nova entrada no histórico, que também pode ser revertida)`
                                : `Voltar ${n} arquivo(s) para como estavam antes desta alteração (a reversão vira uma nova entrada no histórico)`
                          }
                          className={`inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[10px] font-semibold transition disabled:opacity-40 ${
                            confirmKey === `revert:${entry.id}`
                              ? "border-rose-400 bg-rose-500 text-zinc-950"
                              : "border-sky-500/40 bg-sky-500/10 text-sky-200 hover:bg-sky-500/25"
                          }`}
                        >
                          <Undo2 className={`h-3 w-3 ${busyKey === `revert:${entry.id}` ? "animate-spin" : ""}`} />
                          {confirmKey === `revert:${entry.id}`
                            ? isBackup ? "Confirmar restauração" : "Confirmar reversão"
                            : isBackup ? "Restaurar backup" : "Reverter"}
                        </button>
                        );
                      })()}
                    </div>

                    <div
                      title={entry.timestamp_iso}
                      className="flex items-center gap-1.5 font-mono text-[10px] text-zinc-400"
                    >
                      <Clock className="h-3 w-3 text-zinc-500" />
                      <span>{formatDateTime(entry.timestamp_ms)}</span>
                      <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[9px] text-zinc-400">
                        {formatRelative(entry.timestamp_ms)}
                      </span>
                    </div>
                  </div>

                  <div className="mt-1.5 text-xs text-zinc-200">{entry.summary}</div>
                  {entry.details && (
                    <div className="mt-0.5 font-mono text-[11px] text-zinc-400">
                      {entry.details}
                    </div>
                  )}

                  {/* Clickable File Shortcuts */}
                  {entry.targets.length > 0 && (
                    <div className="mt-2.5 flex flex-wrap gap-1.5">
                      {entry.targets.map((target, idx) => (
                        <div
                          key={`${entry.id}-${idx}`}
                          className={`inline-flex max-w-full items-center overflow-hidden rounded-lg border text-[11px] ${
                            target.exists
                              ? "border-zinc-700/90 bg-zinc-950/90"
                              : "border-rose-500/35 bg-rose-950/20"
                          }`}
                        >
                          <button
                            onClick={() => onOpenTargetInStudio(target)}
                            title={`${studioShortcutLabel(target)}\n${target.file_path}${target.img_entry ? ` → ${target.img_entry}` : ""}`}
                            className="flex min-w-0 items-center gap-1.5 px-2.5 py-1 font-mono text-amber-300 hover:bg-amber-500/15 hover:text-amber-200"
                          >
                            {!target.exists && (
                              <AlertCircle className="h-3 w-3 shrink-0 text-rose-400" />
                            )}
                            <span className="max-w-72 truncate">{target.label}</span>
                            <span className="shrink-0 rounded bg-zinc-800 px-1.5 py-0.5 font-sans text-[9px] font-medium text-zinc-300">
                              {studioShortcutLabel(target)}
                            </span>
                          </button>

                          <button
                            onClick={() =>
                              historyApi
                                .revealInExplorer(target.file_path)
                                .catch((e) => notify("err", String(e)))
                            }
                            title={`Mostrar na pasta (Explorer): ${target.file_path}`}
                            className="border-l border-zinc-800 px-2 py-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                          >
                            <FolderOpen className="h-3 w-3" />
                          </button>

                          {target.exists && target.kind !== "dir" && (
                            <button
                              onClick={() =>
                                historyApi
                                  .openExternal(target.file_path)
                                  .catch((e) => notify("err", String(e)))
                              }
                              title="Abrir no programa padrão do Windows"
                              className="border-l border-zinc-800 px-2 py-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                            >
                              <ExternalLink className="h-3 w-3" />
                            </button>
                          )}

                          {(() => {
                            const orig = originalFor(target.file_path, target.img_entry);
                            if (!orig?.modified) return null;
                            const key = `orig:${orig.file_path}|${orig.img_entry ?? ""}`;
                            return (
                              <button
                                onClick={() => restoreOriginal(orig.file_path, orig.img_entry)}
                                disabled={busyKey !== null}
                                title={
                                  orig.created
                                    ? "Não existia no jogo original: remover"
                                    : "Restaurar a versão original do jogo (antes de qualquer alteração do GTA Studio)"
                                }
                                className={`flex items-center gap-1 border-l border-zinc-800 px-2 py-1 font-sans text-[10px] font-semibold disabled:opacity-40 ${
                                  confirmKey === key
                                    ? "bg-rose-500 text-zinc-950"
                                    : "text-amber-300 hover:bg-amber-500/15"
                                }`}
                              >
                                <RotateCcw className="h-3 w-3" />
                                {confirmKey === key ? "Confirmar" : "Original"}
                              </button>
                            );
                          })()}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
      </div>
    </div>
  );
}
