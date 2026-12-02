import { useEffect, useMemo, useRef, useState } from "react";
import { open, save } from "../i18n/dialog";
import {
  AlertTriangle,
  Archive,
  ArrowLeft,
  Box,
  CheckCircle2,
  CheckSquare,
  ChevronDown,
  ChevronRight,
  Download,
  FileCode2,
  FilePlus2,
  Folder,
  FolderOpen,
  GitCompareArrows,
  Image as ImageIcon,
  Loader2,
  Package,
  Pencil,
  PersonStanding,
  Plus,
  RefreshCw,
  Save,
  Search,
  Shield,
  ShieldCheck,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { imgApi } from "../api/imgApi";
import {
  modloaderApi,
  type ModLoaderSaveResult,
} from "../api/modloaderApi";
import type { GameCatalog, GameFileEntry } from "../types/catalog";
import type {
  ImgEntry,
  ImgEntryDiffItem,
  ImgIntegrityReport,
  ImgState,
  ImgTxdInfo,
  ImgVanillaDiffReport,
  ImgVersion,
} from "../types/img";
import type { TextureMeta } from "../types/txd";
import { ImgInspectorPanel, type ImgSelection } from "./ImgInspectorPanel";

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 ** 3)).toFixed(2)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 ** 2)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

const ROW_HEIGHT = 36;
const OVERSCAN = 12;

interface ImgExplorerViewProps {
  img: ImgState | null;
  catalog: GameCatalog | null;
  tolerantMode: boolean;
  gameImgFiles: GameFileEntry[];
  gameRootDir: string | null;
  onImgChange: (next: ImgState | null) => void;
  onEditTxdFromImg: (entryIndex: number) => void;
  onViewDff3DFromImg: (entryIndex: number) => void;
  onViewCol3DFromImg: (entryIndex: number) => void;
  onOpenIfpFromImg: (entryIndex: number) => void;
  onCheckDffFromImg: (entryIndex: number) => void;
  onViewIplFromImg: (entryIndex: number, name: string) => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type TreeRow =
  | { kind: "entry"; key: string; entry: ImgEntry }
  | { kind: "loading"; key: string; parentEntry: ImgEntry }
  | { kind: "empty"; key: string; parentEntry: ImgEntry }
  | {
      kind: "texture";
      key: string;
      parentEntry: ImgEntry;
      txd: ImgTxdInfo;
      tex: TextureMeta;
    };

export function ImgExplorerView({
  img,
  catalog,
  tolerantMode,
  gameImgFiles,
  gameRootDir,
  onImgChange,
  onEditTxdFromImg,
  onViewDff3DFromImg,
  onViewCol3DFromImg,
  onOpenIfpFromImg,
  onCheckDffFromImg,
  onViewIplFromImg,
  onModLoaderSaved,
  notify,
}: ImgExplorerViewProps) {
  const [query, setQuery] = useState("");
  const [extFilter, setExtFilter] = useState<string>("all");
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [integrity, setIntegrity] = useState<ImgIntegrityReport | null>(null);
  const [vanillaDiff, setVanillaDiff] = useState<ImgVanillaDiffReport | null>(null);
  const [diffFilter, setDiffFilter] = useState<
    "all" | "changed" | "modified" | "added" | "intact"
  >("all");
  const [comparingVanilla, setComparingVanilla] = useState(false);
  const [showMissingList, setShowMissingList] = useState(false);
  const [busy, setBusy] = useState(false);
  const [renameTarget, setRenameTarget] = useState<{ index: number; name: string } | null>(
    null,
  );
  const [scrollTop, setScrollTop] = useState(0);
  const viewportRef = useRef<HTMLDivElement | null>(null);

  // Hierarchical TXD folder expansion + right inspector panel state
  const [expandedTxds, setExpandedTxds] = useState<Set<number>>(new Set());
  const [txdCache, setTxdCache] = useState<Map<number, ImgTxdInfo>>(new Map());
  const [loadingTxds, setLoadingTxds] = useState<Set<number>>(new Set());
  const [activeSelection, setActiveSelection] = useState<ImgSelection | null>(null);

  // Clear tree expansion & inspector cache when switching IMG archives
  useEffect(() => {
    setExpandedTxds(new Set());
    setTxdCache(new Map());
    setLoadingTxds(new Set());
    setActiveSelection(null);
    setVanillaDiff(null);
    setDiffFilter("all");
    setShowMissingList(false);
  }, [img?.img_path]);

  const diffByIndex = useMemo(() => {
    const map = new Map<number, ImgEntryDiffItem>();
    if (!vanillaDiff) return map;
    for (const item of vanillaDiff.items) {
      map.set(item.index, item);
    }
    return map;
  }, [vanillaDiff]);

  const ensureTxdLoaded = async (entryIndex: number): Promise<ImgTxdInfo | null> => {
    const cached = txdCache.get(entryIndex);
    if (cached) return cached;
    setLoadingTxds((prev) => new Set(prev).add(entryIndex));
    try {
      const info = await imgApi.inspectTxdEntry(entryIndex, tolerantMode);
      setTxdCache((prev) => {
        const next = new Map(prev);
        next.set(entryIndex, info);
        return next;
      });
      return info;
    } catch (e) {
      notify("err", String(e));
      return null;
    } finally {
      setLoadingTxds((prev) => {
        const next = new Set(prev);
        next.delete(entryIndex);
        return next;
      });
    }
  };

  const toggleExpandTxd = (entry: ImgEntry) => {
    setActiveSelection({ kind: "entry", entry });
    setExpandedTxds((prev) => {
      const next = new Set(prev);
      if (next.has(entry.index)) {
        next.delete(entry.index);
      } else {
        next.add(entry.index);
        void ensureTxdLoaded(entry.index);
      }
      return next;
    });
  };

  const counts = useMemo(() => {
    const map: Record<string, number> = { all: 0, txd: 0, dff: 0, col: 0, ifp: 0, ipl: 0, other: 0 };
    if (!img) return map;
    map.all = img.entries.length;
    for (const e of img.entries) {
      if (e.ext in map) map[e.ext]++;
      else map.other++;
    }
    return map;
  }, [img]);

  const filtered = useMemo(() => {
    if (!img) return [] as ImgEntry[];
    const q = query.trim().toLowerCase();
    return img.entries.filter((e) => {
      if (extFilter === "other") {
        if (["txd", "dff", "col", "ifp", "ipl"].includes(e.ext)) return false;
      } else if (extFilter !== "all" && e.ext !== extFilter) {
        return false;
      }
      if (vanillaDiff && diffFilter !== "all") {
        const d = diffByIndex.get(e.index);
        if (!d) return false;
        if (diffFilter === "changed" && d.status === "intact") return false;
        if (diffFilter === "modified" && d.status !== "modified") return false;
        if (diffFilter === "added" && d.status !== "added") return false;
        if (diffFilter === "intact" && d.status !== "intact") return false;
      }
      if (q && !e.name.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [img, query, extFilter, vanillaDiff, diffFilter, diffByIndex]);

  // Build flattened virtualized tree rows (entries + indented textures of expanded TXDs).
  // MUST stay above any early `return` to preserve React's Rules of Hooks!
  const treeRows = useMemo<TreeRow[]>(() => {
    const out: TreeRow[] = [];
    for (const entry of filtered) {
      out.push({ kind: "entry", key: `e-${entry.index}`, entry });
      if (entry.ext === "txd" && expandedTxds.has(entry.index)) {
        const info = txdCache.get(entry.index);
        if (!info && loadingTxds.has(entry.index)) {
          out.push({ kind: "loading", key: `l-${entry.index}`, parentEntry: entry });
        } else if (info && info.textures.length === 0) {
          out.push({ kind: "empty", key: `empty-${entry.index}`, parentEntry: entry });
        } else if (info) {
          for (const tex of info.textures) {
            out.push({
              kind: "texture",
              key: `t-${entry.index}-${tex.index}`,
              parentEntry: entry,
              txd: info,
              tex,
            });
          }
        }
      }
    }
    return out;
  }, [filtered, expandedTxds, txdCache, loadingTxds]);

  // Defensive deduplication for game IMG files by normalized path
  const uniqueGameImgFiles = useMemo(() => {
    const seen = new Set<string>();
    return gameImgFiles.filter((f) => {
      const key = f.abs_path.replace(/\\/g, "/").toLowerCase();
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    });
  }, [gameImgFiles]);

  const handleOpenImg = async () => {
    const picked = await open({
      title: "Abrir arquivo IMG / DIR do GTA",
      filters: [{ name: "GTA IMG Archive", extensions: ["img", "dir"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const next = await imgApi.openImg(picked);
      onImgChange(next);
      setSelected(new Set());
      setIntegrity(null);
      notify("ok", `Aberto ${next.img_name} (${next.version}, ${next.entry_count} arquivos)`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleCreateImg = async (version: ImgVersion) => {
    const dest = await save({
      title: `Criar novo IMG (${version === "V2" ? "GTA SA VER2" : "GTA III / VC DIR+IMG"})`,
      defaultPath: "custom.img",
      filters: [{ name: "GTA IMG Archive", extensions: ["img"] }],
    });
    if (!dest) return;
    try {
      const next = await imgApi.newImg(dest, version);
      onImgChange(next);
      setSelected(new Set());
      setIntegrity(null);
      notify("ok", `Novo IMG ${version} criado: ${next.img_name}`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleAddFiles = async () => {
    if (!img) return;
    const picked = await open({
      title: "Adicionar arquivos ao IMG (substitui nomes duplicados)",
      multiple: true,
      filters: [
        { name: "GTA Assets", extensions: ["txd", "dff", "col", "ifp", "ipl", "dat"] },
        { name: "Todos os arquivos", extensions: ["*"] },
      ],
    });
    const paths = Array.isArray(picked) ? picked : typeof picked === "string" ? [picked] : [];
    if (paths.length === 0) return;
    try {
      const next = await imgApi.addFiles(paths, true);
      onImgChange(next);
      setIntegrity(null);
      notify("ok", `${paths.length} arquivo(s) adicionado(s)/atualizado(s) no IMG`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleReplace = async (entry: ImgEntry) => {
    const picked = await open({
      title: `Substituir ${entry.name}`,
      filters: [{ name: "Todos os arquivos", extensions: ["*"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const next = await imgApi.replaceEntry(entry.index, picked);
      onImgChange(next);
      setIntegrity(null);
      notify("ok", `${entry.name} substituído`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleExtractOne = async (entry: ImgEntry) => {
    const dest = await save({
      title: `Extrair ${entry.name}`,
      defaultPath: entry.name,
    });
    if (!dest) return;
    try {
      await imgApi.extractEntry(entry.index, dest);
      notify("ok", `Extraído: ${entry.name}`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleExtractSelected = async () => {
    if (selected.size === 0) return;
    const dir = await open({
      title: `Escolha a pasta para extrair ${selected.size} arquivo(s)`,
      directory: true,
    });
    if (typeof dir !== "string") return;
    try {
      const n = await imgApi.extractEntries(Array.from(selected), dir);
      notify("ok", `${n} arquivo(s) extraído(s)`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleRemove = async (indices: number[]) => {
    if (indices.length === 0) return;
    try {
      const next = await imgApi.removeEntries(indices);
      onImgChange(next);
      setSelected(new Set());
      setIntegrity(null);
      notify("ok", `${indices.length} entrada(s) removida(s) — use Rebuild para compactar`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleSaveEntriesToModLoader = async (indices: number[]) => {
    if (indices.length === 0) return;
    try {
      const res = await modloaderApi.saveImgEntries(indices);
      onModLoaderSaved(res);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleSaveFullImgToModLoader = async () => {
    if (!img) return;
    setBusy(true);
    try {
      const res = await modloaderApi.saveFullImg();
      onModLoaderSaved(res);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleCheckIntegrity = async () => {
    if (!img) return;
    try {
      const rep = await imgApi.checkIntegrity();
      setIntegrity(rep);
      notify(
        rep.is_healthy ? "ok" : "err",
        rep.is_healthy
          ? `IMG íntegro (${rep.fragmentation_percent.toFixed(1)}% fragmentado)`
          : `Problemas detectados no IMG!`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleCompareVanilla = async (customManifestPath: string | null = null) => {
    if (!img) return;
    setComparingVanilla(true);
    try {
      const rep = await imgApi.compareWithVanilla(customManifestPath);
      setVanillaDiff(rep);
      setShowMissingList(false);
      setDiffFilter(
        rep.modified_count + rep.added_count > 0 ? "changed" : "all",
      );
      setScrollTop(0);
      if (viewportRef.current) viewportRef.current.scrollTop = 0;
      notify(
        "ok",
        rep.is_completely_vanilla
          ? `${rep.img_name}: 100% original (${rep.intact_count.toLocaleString()} arquivos intactos)!`
          : `${rep.img_name}: ${rep.modified_count} modificado(s), ${rep.added_count} adicionado(s), ${rep.removed_count} removido(s).`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setComparingVanilla(false);
    }
  };

  const handleCompareCustomSnapshot = async () => {
    const picked = await open({
      title: "Selecionar Snapshot de Referência (.tsv)",
      filters: [{ name: "Snapshot IMG (TSV)", extensions: ["tsv", "txt"] }],
    });
    if (typeof picked !== "string") return;
    await handleCompareVanilla(picked);
  };

  const handleCreateSnapshotFromCurrent = async () => {
    if (!img) return;
    const out = await save({
      title: "Salvar Snapshot de Referência (.tsv)",
      defaultPath: `${img.img_name.replace(/\.img$/i, "")}_snapshot.tsv`,
      filters: [{ name: "Snapshot IMG (TSV)", extensions: ["tsv"] }],
    });
    if (!out) return;
    setComparingVanilla(true);
    try {
      const msg = await imgApi.createReferenceSnapshot(img.img_path, out);
      notify("ok", msg);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setComparingVanilla(false);
    }
  };

  const handleRebuild = async () => {
    if (!img) return;
    setBusy(true);
    try {
      const [next, rep] = await imgApi.rebuild();
      onImgChange(next);
      setIntegrity(rep);
      setSelected(new Set());
      notify(
        "ok",
        `Rebuild concluído! Tamanho final: ${formatBytes(rep.file_size_bytes)} (0% desperdício)`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleOpenImgPath = async (absPath: string) => {
    try {
      const next = await imgApi.openImg(absPath);
      onImgChange(next);
      setSelected(new Set());
      setIntegrity(null);
      notify("ok", `Aberto ${next.img_name} (${next.version}, ${next.entry_count} arquivos)`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleBackToRoot = async () => {
    try {
      await imgApi.closeImg();
      onImgChange(null);
      setSelected(new Set());
      setIntegrity(null);
    } catch (e) {
      notify("err", String(e));
    }
  };

  if (!img) {
    return (
      <div className="flex flex-1 flex-col overflow-y-auto bg-zinc-950 p-6">
        <div className="mx-auto w-full max-w-4xl space-y-6">
          {/* Header & Actions */}
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-zinc-800 bg-zinc-900/50 p-5">
            <div className="flex items-center gap-3">
              <Archive className="h-9 w-9 shrink-0 text-amber-500/90" />
              <div>
                <h2 className="text-base font-semibold text-zinc-100">
                  IMG Explorer — Raiz de Arquivos IMG
                </h2>
                <p className="mt-0.5 text-xs text-zinc-400">
                  {gameRootDir
                    ? `Pasta do GTA conectada: ${gameRootDir}`
                    : "Selecione a Pasta do GTA no topo ou abra um .img diretamente."}
                </p>
              </div>
            </div>
            <div className="flex flex-wrap gap-2 text-xs">
              <button
                onClick={handleOpenImg}
                className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3.5 py-2 font-semibold text-zinc-950 hover:bg-amber-400"
              >
                <FolderOpen className="h-4 w-4" />
                Abrir IMG / DIR...
              </button>
              <button
                onClick={() => handleCreateImg("V2")}
                className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-zinc-200 hover:bg-zinc-800"
              >
                <FilePlus2 className="h-4 w-4 text-amber-400" />
                Novo IMG v2
              </button>
              <button
                onClick={() => handleCreateImg("V1")}
                className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-zinc-200 hover:bg-zinc-800"
              >
                <FilePlus2 className="h-4 w-4 text-zinc-400" />
                Novo IMG v1
              </button>
            </div>
          </div>

          {/* Game Folder IMG Root Directory Grid */}
          {uniqueGameImgFiles.length > 0 ? (
            <div className="space-y-3">
              <div className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                Arquivos IMG encontrados na Pasta do GTA ({uniqueGameImgFiles.length})
              </div>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                {uniqueGameImgFiles.map((f) => (
                  <button
                    key={f.abs_path}
                    onClick={() => handleOpenImgPath(f.abs_path)}
                    className="group flex items-start justify-between rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 text-left transition hover:border-amber-500/60 hover:bg-zinc-900"
                  >
                    <div className="min-w-0 pr-2">
                      <div className="flex items-center gap-2">
                        <Archive className="h-4 w-4 shrink-0 text-amber-400" />
                        <span className="truncate font-mono text-sm font-semibold text-zinc-100 group-hover:text-amber-300">
                          {f.name}
                        </span>
                      </div>
                      <div className="mt-1 truncate font-mono text-[11px] text-zinc-500">
                        {f.rel_path}
                      </div>
                    </div>
                    <span className="shrink-0 rounded-md bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-300">
                      {formatBytes(f.size_bytes)}
                    </span>
                  </button>
                ))}
              </div>
            </div>
          ) : (
            <div className="rounded-2xl border border-dashed border-zinc-800 bg-zinc-900/30 p-8 text-center text-xs text-zinc-400">
              Abra arquivos <code className="text-amber-400">.img</code> gigantes (como{" "}
              <code className="text-zinc-300">gta3.img</code> de 1 GB+) instantaneamente sem
              carregar tudo na RAM, edite <code className="text-amber-400">.txd</code> e{" "}
              <code className="text-purple-400">.ifp</code> diretamente dentro do IMG, ou selecione
              a <strong>Pasta do GTA</strong> no topo para listar todos os IMGs do jogo aqui.
            </div>
          )}
        </div>
      </div>
    );
  }

  const handleJumpToImgEntry = (entryName: string, expandIfTxd?: boolean) => {
    if (!img) return;
    const target = entryName.toLowerCase();
    const found = img.entries.find((e) => e.name.toLowerCase() === target);
    if (!found) {
      notify("err", `'${entryName}' não encontrado em ${img.img_name}`);
      return;
    }
    setQuery(found.name);
    setExtFilter("all");
    setScrollTop(0);
    if (viewportRef.current) viewportRef.current.scrollTop = 0;
    setActiveSelection({ kind: "entry", entry: found });
    if (expandIfTxd && found.ext === "txd") {
      setExpandedTxds((prev) => new Set(prev).add(found.index));
      void ensureTxdLoaded(found.index);
    }
  };

  // Virtualized slice computation for 60fps scrolling even with 16,000+ entries + expanded TXD trees
  const viewportHeight = viewportRef.current?.clientHeight ?? 600;
  const startIdx = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const visibleCount = Math.ceil(viewportHeight / ROW_HEIGHT) + OVERSCAN * 2;
  const endIdx = Math.min(treeRows.length, startIdx + visibleCount);
  const visibleRows = treeRows.slice(startIdx, endIdx);

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950">
      {/* IMG Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/50 px-3 py-2 text-xs">
        <div className="flex items-center gap-2">
          <button
            onClick={handleBackToRoot}
            title="Voltar para a raiz com a lista de todos os IMGs do jogo"
            className="flex items-center gap-1 rounded-md border border-amber-500/40 bg-amber-500/10 px-2.5 py-1 font-medium text-amber-300 hover:bg-amber-500/20"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Raiz ({uniqueGameImgFiles.length > 0 ? `${uniqueGameImgFiles.length} IMGs` : "IMGs"})
          </button>
          <button
            onClick={handleOpenImg}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 font-medium text-zinc-100 hover:border-amber-500/60"
          >
            <FolderOpen className="h-3.5 w-3.5 text-amber-400" />
            Abrir Outro
          </button>
          <span className="font-mono font-semibold text-zinc-100">{img.img_name}</span>
          <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-amber-400">
            {img.version === "V2" ? "VER2 (SA)" : "V1 (DIR+IMG)"}
          </span>
          <span className="text-zinc-400">
            {img.entry_count.toLocaleString()} arquivos · {formatBytes(img.file_size)}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            onClick={handleAddFiles}
            className="flex items-center gap-1 rounded-md bg-amber-500 px-2.5 py-1 font-semibold text-zinc-950 hover:bg-amber-400"
          >
            <Plus className="h-3.5 w-3.5" />
            Adicionar Arquivos
          </button>
          {selected.size > 0 && (
            <>
              <button
                onClick={handleExtractSelected}
                className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-zinc-200 hover:bg-zinc-700"
              >
                <Download className="h-3.5 w-3.5" />
                Extrair ({selected.size})
              </button>
              <button
                onClick={() => handleSaveEntriesToModLoader(Array.from(selected))}
                title="Salvar arquivos selecionados em modloader/gta-studio/ seguindo as regras do ModLoader"
                className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 font-medium text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
              >
                <Package className="h-3.5 w-3.5" />
                ModLoader ({selected.size})
              </button>
              <button
                onClick={() => handleRemove(Array.from(selected))}
                className="flex items-center gap-1 rounded-md border border-rose-500/30 bg-rose-500/10 px-2.5 py-1 text-rose-300 hover:bg-rose-500/20"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Remover ({selected.size})
              </button>
            </>
          )}
          <button
            disabled={busy}
            onClick={handleSaveFullImgToModLoader}
            title="Copiar este arquivo .img inteiro para modloader/gta-studio/img/"
            className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 font-medium text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950 disabled:opacity-40"
          >
            <Package className="h-3.5 w-3.5" />
            Salvar no ModLoader
          </button>
          <div className="mx-1 h-4 w-px bg-zinc-800" />
          <button
            disabled={comparingVanilla}
            onClick={() => handleCompareVanilla(null)}
            title="Comparar cada arquivo deste IMG por CRC32 + setores com o manifesto oficial embutido do GTA SA (gta3.img, gta_int.img, player.img, cutscene.img)"
            className="flex items-center gap-1 rounded-md border border-violet-500/40 bg-violet-500/15 px-2.5 py-1 font-medium text-violet-200 hover:bg-violet-500 hover:text-zinc-950 disabled:opacity-40"
          >
            {comparingVanilla ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <GitCompareArrows className="h-3.5 w-3.5" />
            )}
            {comparingVanilla ? "Comparando CRC32..." : "Comparar Original"}
          </button>
          <button
            onClick={handleCheckIntegrity}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-zinc-200 hover:border-sky-500/60 hover:text-sky-300"
          >
            <ShieldCheck className="h-3.5 w-3.5 text-sky-400" />
            Integridade
          </button>
          <button
            disabled={busy}
            onClick={handleRebuild}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-zinc-200 hover:border-emerald-500/60 hover:text-emerald-300 disabled:opacity-40"
          >
            <RefreshCw className={`h-3.5 w-3.5 text-emerald-400 ${busy ? "animate-spin" : ""}`} />
            {busy ? "Reconstruindo..." : "Rebuild / Defrag"}
          </button>
        </div>
      </div>

      {/* Integrity Report Banner (GArchVw Form3 upgraded!) */}
      {integrity && (
        <div
          className={`flex flex-wrap items-center justify-between gap-3 border-b px-4 py-2 text-xs ${
            integrity.is_healthy
              ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-200"
              : "border-rose-500/40 bg-rose-500/10 text-rose-200"
          }`}
        >
          <div className="flex flex-wrap items-center gap-3">
            {integrity.is_healthy ? (
              <CheckCircle2 className="h-4 w-4 text-emerald-400" />
            ) : (
              <AlertTriangle className="h-4 w-4 text-rose-400" />
            )}
            <span>
              <strong>{integrity.is_healthy ? "Arquivo íntegro" : "Problemas encontrados"}</strong>
            </span>
            <span>
              Fragmentação:{" "}
              <strong>
                {integrity.fragmentation_percent.toFixed(1)}% ({formatBytes(integrity.wasted_bytes)}{" "}
                livres)
              </strong>
            </span>
            <span>Sobreposições: {integrity.overlaps.length}</span>
            <span>Fora do limite: {integrity.out_of_bounds.length}</span>
            <span>Duplicados: {integrity.duplicate_names.length}</span>
            <span>Nomes inválidos: {integrity.invalid_names.length}</span>
          </div>
          {(integrity.unused_sectors > 0 || !integrity.is_healthy) && (
            <button
              disabled={busy}
              onClick={handleRebuild}
              className="rounded bg-amber-500 px-2.5 py-1 text-[11px] font-semibold text-zinc-950 hover:bg-amber-400"
            >
              Compactar & Corrigir Agora
            </button>
          )}
        </div>
      )}

      {/* Vanilla Comparison Report Banner (CRC32 + Sector verification) */}
      {vanillaDiff && (
        <div
          className={`border-b px-4 py-2 text-xs ${
            vanillaDiff.is_completely_vanilla
              ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-100"
              : "border-violet-500/40 bg-violet-950/30 text-zinc-100"
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              {vanillaDiff.is_completely_vanilla ? (
                <CheckCircle2 className="h-4 w-4 text-emerald-400" />
              ) : (
                <GitCompareArrows className="h-4 w-4 text-violet-300" />
              )}
              <span className="font-semibold">
                {vanillaDiff.is_completely_vanilla
                  ? `${vanillaDiff.img_name}: 100% Original`
                  : `Alterações detectadas em ${vanillaDiff.img_name}`}
              </span>
              <span className="font-mono text-[10px] text-zinc-400">
                ({vanillaDiff.reference_source})
              </span>

              <div className="flex flex-wrap items-center gap-1 text-[11px]">
                {(
                  [
                    ["all", `Todos (${vanillaDiff.total_current})`],
                    [
                      "changed",
                      `Alterados (${vanillaDiff.modified_count + vanillaDiff.added_count})`,
                    ],
                    ["modified", `Modificados (${vanillaDiff.modified_count})`],
                    ["added", `Adicionados (${vanillaDiff.added_count})`],
                    ["intact", `Intactos (${vanillaDiff.intact_count})`],
                  ] as const
                ).map(([k, label]) => (
                  <button
                    key={k}
                    onClick={() => {
                      setDiffFilter(k);
                      setScrollTop(0);
                      if (viewportRef.current) viewportRef.current.scrollTop = 0;
                    }}
                    className={`rounded px-2 py-0.5 font-medium transition ${
                      diffFilter === k
                        ? k === "modified"
                          ? "bg-amber-500 text-zinc-950"
                          : k === "added"
                            ? "bg-emerald-500 text-zinc-950"
                            : "bg-violet-500 text-zinc-950"
                        : "border border-zinc-700 bg-zinc-900/80 text-zinc-300 hover:bg-zinc-800"
                    }`}
                  >
                    {label}
                  </button>
                ))}
                {vanillaDiff.removed_count > 0 && (
                  <button
                    onClick={() => setShowMissingList((v) => !v)}
                    className={`rounded px-2 py-0.5 font-medium ${
                      showMissingList
                        ? "bg-rose-500 text-zinc-950"
                        : "border border-rose-500/40 bg-rose-500/15 text-rose-200 hover:bg-rose-500/25"
                    }`}
                  >
                    Removidos ({vanillaDiff.removed_count})
                  </button>
                )}
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
              {vanillaDiff.modified_count + vanillaDiff.added_count > 0 && (
                <button
                  onClick={() => {
                    const changedIds = vanillaDiff.items
                      .filter((i) => i.status !== "intact")
                      .map((i) => i.index);
                    setSelected(new Set(changedIds));
                    notify(
                      "ok",
                      `${changedIds.length} arquivo(s) modificado(s)/adicionado(s) selecionado(s) — agora você pode Extrair ou enviar direto pro ModLoader!`,
                    );
                  }}
                  title="Seleciona todos os arquivos Modificados e Adicionados para extrair ou migrar para o ModLoader em 1 clique"
                  className="rounded border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
                >
                  Selecionar Alterados (
                  {vanillaDiff.modified_count + vanillaDiff.added_count})
                </button>
              )}
              <button
                onClick={handleCompareCustomSnapshot}
                title="Comparar usando um arquivo .tsv de snapshot gerado anteriormente"
                className="rounded border border-zinc-700 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:bg-zinc-800"
              >
                Usar Snapshot...
              </button>
              <button
                onClick={handleCreateSnapshotFromCurrent}
                title="Salvar um novo snapshot CRC32 (.tsv) a partir deste arquivo IMG"
                className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:bg-zinc-800"
              >
                <Save className="h-3 w-3" />
                Gerar Snapshot
              </button>
              <button
                onClick={() => {
                  setVanillaDiff(null);
                  setDiffFilter("all");
                  setShowMissingList(false);
                }}
                title="Fechar comparação"
                className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>

          {/* Expandable Missing Vanilla Entries List */}
          {showMissingList && vanillaDiff.missing_entries.length > 0 && (
            <div className="mt-2 max-h-40 overflow-y-auto rounded-lg border border-rose-500/35 bg-zinc-950/90 p-2">
              <div className="mb-1 text-[11px] font-semibold text-rose-300">
                Arquivos originais ausentes neste IMG ({vanillaDiff.missing_entries.length}):
              </div>
              <div className="flex flex-wrap gap-1.5 font-mono text-[10px]">
                {vanillaDiff.missing_entries.map((m) => (
                  <span
                    key={m.name}
                    title={`Tamanho original: ${formatBytes(m.vanilla_bytes)} · CRC32: ${m.vanilla_crc32}`}
                    className="rounded border border-rose-500/30 bg-rose-500/10 px-2 py-0.5 text-rose-200"
                  >
                    {m.name} ({formatBytes(m.vanilla_bytes)})
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {/* Search & Extension Filter Pills */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/30 px-3 py-2">
        <div className="relative w-80">
          <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
          <input
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setScrollTop(0);
              if (viewportRef.current) viewportRef.current.scrollTop = 0;
            }}
            placeholder="Buscar em milhares de arquivos (ex.: infernus, cj, ped)..."
            className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
          />
        </div>

        <div className="flex items-center gap-1 text-[11px]">
          {(
            [
              ["all", "Todos"],
              ["txd", ".txd"],
              ["dff", ".dff"],
              ["col", ".col"],
              ["ifp", ".ifp"],
              ["ipl", ".ipl"],
              ["other", "Outros"],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              onClick={() => {
                setExtFilter(key);
                setScrollTop(0);
                if (viewportRef.current) viewportRef.current.scrollTop = 0;
              }}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                extFilter === key
                  ? "bg-amber-500 text-zinc-950"
                  : "bg-zinc-900 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
              }`}
            >
              {label} ({counts[key] ?? 0})
            </button>
          ))}
        </div>
      </div>

      {/* Main Split: Hierarchical Virtualized Tree List (Left) + Image/TXD/DFF Inspector (Right) */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        <div className="flex min-w-0 flex-1 flex-col">
          {/* Table Header */}
          <div className="grid grid-cols-[32px_54px_1fr_64px_86px_220px] items-center border-b border-zinc-800 bg-zinc-900/70 px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            <div />
            <div>#</div>
            <div>Arquivo / Texturas (Árvore TXD)</div>
            <div>Tipo</div>
            <div>Tamanho</div>
            <div className="text-right">Ações</div>
          </div>

          {/* Virtualized Scroll Viewport */}
          <div
            ref={viewportRef}
            onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
            className="relative flex-1 overflow-y-auto"
          >
            <div style={{ height: treeRows.length * ROW_HEIGHT, position: "relative" }}>
              <div
                style={{
                  position: "absolute",
                  top: startIdx * ROW_HEIGHT,
                  left: 0,
                  right: 0,
                }}
              >
                {visibleRows.map((row) => {
                  if (row.kind === "loading") {
                    return (
                      <div
                        key={row.key}
                        style={{ height: ROW_HEIGHT }}
                        className="flex items-center gap-2 border-b border-zinc-900/80 bg-zinc-950/70 pl-14 pr-3 text-[11px] text-zinc-400"
                      >
                        <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-400" />
                        Lendo texturas de {row.parentEntry.name}...
                      </div>
                    );
                  }

                  if (row.kind === "empty") {
                    return (
                      <div
                        key={row.key}
                        style={{ height: ROW_HEIGHT }}
                        className="flex items-center border-b border-zinc-900/80 bg-zinc-950/70 pl-14 pr-3 text-[11px] italic text-zinc-500"
                      >
                        (TXD sem texturas)
                      </div>
                    );
                  }

                  if (row.kind === "texture") {
                    const isTexSelected =
                      activeSelection?.kind === "texture" &&
                      activeSelection.entry.index === row.parentEntry.index &&
                      activeSelection.texture.index === row.tex.index;
                    const fmt =
                      row.tex.compression !== "None"
                        ? row.tex.compression.toUpperCase()
                        : row.tex.palette_type !== "None"
                          ? row.tex.palette_type.toUpperCase()
                          : row.tex.raster_format.replace(/^C/, "");
                    return (
                      <div
                        key={row.key}
                        style={{ height: ROW_HEIGHT }}
                        onClick={() =>
                          setActiveSelection({
                            kind: "texture",
                            entry: row.parentEntry,
                            txd: row.txd,
                            texture: row.tex,
                          })
                        }
                        className={`flex cursor-pointer items-center justify-between border-b border-zinc-900/70 pl-12 pr-3 text-xs transition ${
                          isTexSelected
                            ? "bg-amber-500/20 text-amber-200"
                            : "bg-zinc-950/55 text-zinc-300 hover:bg-zinc-900/80"
                        }`}
                      >
                        <div className="flex min-w-0 items-center gap-2 border-l border-amber-500/35 pl-3">
                          <ImageIcon className="h-3.5 w-3.5 shrink-0 text-amber-400/80" />
                          <span className="truncate font-mono text-[11px]">
                            {row.tex.name || `(sem nome #${row.tex.index})`}
                          </span>
                          {row.tex.has_alpha && (
                            <span className="shrink-0 rounded bg-sky-500/15 px-1 text-[9px] text-sky-300">
                              Alpha
                            </span>
                          )}
                        </div>
                        <div className="ml-2 flex shrink-0 items-center gap-2 font-mono text-[10px] text-zinc-400">
                          <span>
                            {row.tex.width}×{row.tex.height}
                          </span>
                          <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-amber-300">
                            {fmt}
                          </span>
                        </div>
                      </div>
                    );
                  }

                  // Normal IMG Entry row
                  const entry = row.entry;
                  const checked = selected.has(entry.index);
                  const isTxd = entry.ext === "txd";
                  const isExpanded = isTxd && expandedTxds.has(entry.index);
                  const cachedTxd = isTxd ? txdCache.get(entry.index) : undefined;
                  const isActiveRow =
                    activeSelection?.kind === "entry" &&
                    activeSelection.entry.index === entry.index;

                  return (
                    <div
                      key={row.key}
                      style={{ height: ROW_HEIGHT }}
                      onClick={() => {
                        if (isTxd) {
                          toggleExpandTxd(entry);
                        } else {
                          setActiveSelection({ kind: "entry", entry });
                        }
                      }}
                      onDoubleClick={() => {
                        if (isTxd) onEditTxdFromImg(entry.index);
                        else if (entry.ext === "dff") onViewDff3DFromImg(entry.index);
                        else if (entry.ext === "col") onViewCol3DFromImg(entry.index);
                        else if (entry.ext === "ifp") onOpenIfpFromImg(entry.index);
                        else if (entry.ext === "ipl") onViewIplFromImg(entry.index, entry.name);
                      }}
                      className={`grid cursor-pointer grid-cols-[32px_54px_1fr_64px_86px_220px] items-center border-b border-zinc-900 px-3 text-xs transition ${
                        isActiveRow
                          ? "bg-amber-500/15"
                          : checked
                            ? "bg-amber-500/10"
                            : "hover:bg-zinc-900/70"
                      }`}
                    >
                      <div onClick={(e) => e.stopPropagation()}>
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={(e) => {
                            setSelected((prev) => {
                              const n = new Set(prev);
                              if (e.target.checked) n.add(entry.index);
                              else n.delete(entry.index);
                              return n;
                            });
                          }}
                          className="accent-amber-500"
                        />
                      </div>
                      <div className="font-mono text-[11px] text-zinc-500">{entry.index}</div>
                      <div className="flex min-w-0 items-center gap-1.5 pr-2 font-mono text-zinc-100">
                        {isTxd ? (
                          <>
                            {isExpanded ? (
                              <ChevronDown className="h-3.5 w-3.5 shrink-0 text-amber-400" />
                            ) : (
                              <ChevronRight className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                            )}
                            {isExpanded ? (
                              <FolderOpen className="h-3.5 w-3.5 shrink-0 text-amber-400" />
                            ) : (
                              <Folder className="h-3.5 w-3.5 shrink-0 text-amber-400/75" />
                            )}
                          </>
                        ) : (
                          <span className="inline-block w-4 shrink-0" />
                        )}
                        <span className="truncate">{entry.name}</span>
                        {(() => {
                          const d = diffByIndex.get(entry.index);
                          if (!d) return null;
                          if (d.status === "modified") {
                            const deltaSign = d.size_delta_bytes > 0 ? "+" : "";
                            const deltaLabel = d.same_sector_size
                              ? "mesmo setor (hash alterado)"
                              : `${deltaSign}${formatBytes(Math.abs(d.size_delta_bytes))}`;
                            return (
                              <span
                                title={`Modificado em relação ao original!\nOriginal: ${formatBytes(d.vanilla_bytes ?? 0)} (CRC32 ${d.vanilla_crc32})\nAtual: ${formatBytes(d.current_bytes)} (CRC32 ${d.current_crc32})\nDiferença: ${deltaLabel}`}
                                className="shrink-0 rounded border border-amber-500/50 bg-amber-500/20 px-1.5 py-0.2 text-[9px] font-bold text-amber-300"
                              >
                                MODIFICADO
                              </span>
                            );
                          }
                          if (d.status === "added") {
                            return (
                              <span
                                title={`Arquivo extra (não existe no IMG original)\nTamanho: ${formatBytes(d.current_bytes)} · CRC32: ${d.current_crc32}`}
                                className="shrink-0 rounded border border-emerald-500/50 bg-emerald-500/20 px-1.5 py-0.2 text-[9px] font-bold text-emerald-300"
                              >
                                NOVO
                              </span>
                            );
                          }
                          return (
                            <span
                              title={`Intacto (idêntico ao original — CRC32 ${d.current_crc32})`}
                              className="shrink-0 rounded bg-zinc-800/80 px-1.5 py-0.2 text-[9px] text-zinc-400"
                            >
                              ORIGINAL
                            </span>
                          );
                        })()}
                        {cachedTxd && (
                          <span className="shrink-0 rounded bg-amber-500/15 px-1.5 py-0.2 text-[9px] text-amber-300">
                            {cachedTxd.textures.length} tex
                          </span>
                        )}
                      </div>
                      <div>
                        <span
                          className={`rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase ${
                            entry.ext === "txd"
                              ? "bg-amber-500/15 text-amber-400"
                              : entry.ext === "dff"
                                ? "bg-sky-500/15 text-sky-400"
                                : entry.ext === "col"
                                  ? "bg-emerald-500/15 text-emerald-400"
                                  : entry.ext === "ifp"
                                    ? "bg-purple-500/15 text-purple-400"
                                    : "bg-zinc-800 text-zinc-400"
                          }`}
                        >
                          {entry.ext || "bin"}
                        </span>
                      </div>
                      <div className="text-[11px] tabular-nums text-zinc-300">
                        {formatBytes(entry.size_bytes)}
                      </div>
                      <div
                        className="flex items-center justify-end gap-1"
                        onClick={(e) => e.stopPropagation()}
                      >
                        {isTxd && (
                          <button
                            onClick={() => onEditTxdFromImg(entry.index)}
                            title="Abrir este TXD no Editor TXD Completo"
                            className="flex items-center gap-1 rounded bg-amber-500/15 px-2 py-0.5 text-[11px] font-semibold text-amber-400 hover:bg-amber-500 hover:text-zinc-950"
                          >
                            <ImageIcon className="h-3 w-3" />
                            Editar
                          </button>
                        )}
                        {entry.ext === "dff" && (
                          <>
                            <button
                              onClick={() => onViewDff3DFromImg(entry.index)}
                              title="Visualizar modelo 3D com texturas e colisão no Viewport 3D"
                              className="flex items-center gap-1 rounded bg-sky-500/20 px-2 py-0.5 text-[11px] font-semibold text-sky-300 hover:bg-sky-500 hover:text-zinc-950"
                            >
                              <Box className="h-3 w-3" />
                              3D
                            </button>
                            <button
                              onClick={() => onCheckDffFromImg(entry.index)}
                              title="Abrir relatório completo do DFF Checker"
                              className="rounded p-1 text-emerald-400 hover:bg-emerald-500/15"
                            >
                              <CheckSquare className="h-3.5 w-3.5" />
                            </button>
                          </>
                        )}
                        {entry.ext === "col" && (
                          <button
                            onClick={() => onViewCol3DFromImg(entry.index)}
                            title="Visualizar colisões (malha, esferas, caixas, shadow mesh) no Viewport 3D"
                            className="flex items-center gap-1 rounded bg-emerald-500/15 px-2 py-0.5 text-[11px] font-semibold text-emerald-300 hover:bg-emerald-500 hover:text-zinc-950"
                          >
                            <Shield className="h-3 w-3" />
                            COL
                          </button>
                        )}
                        {entry.ext === "ifp" && (
                          <button
                            onClick={() => onOpenIfpFromImg(entry.index)}
                            title="Abrir e reproduzir/editar animações IFP diretamente do IMG"
                            className="flex items-center gap-1 rounded bg-purple-500/20 px-2 py-0.5 text-[11px] font-semibold text-purple-300 hover:bg-purple-500 hover:text-zinc-950"
                          >
                            <PersonStanding className="h-3 w-3" />
                            IFP
                          </button>
                        )}
                        {entry.ext === "ipl" && (
                          <button
                            onClick={() => onViewIplFromImg(entry.index, entry.name)}
                            title="Descompilar e visualizar IPL binário (bnry)"
                            className="flex items-center gap-1 rounded bg-purple-500/15 px-2 py-0.5 text-[11px] font-semibold text-purple-300 hover:bg-purple-500 hover:text-zinc-950"
                          >
                            <FileCode2 className="h-3 w-3" />
                            IPL
                          </button>
                        )}
                        <button
                          onClick={() => handleSaveEntriesToModLoader([entry.index])}
                          title="Salvar este arquivo no ModLoader (modloader/gta-studio/)"
                          className="rounded p-1 text-emerald-400/90 hover:bg-emerald-500/15 hover:text-emerald-300"
                        >
                          <Package className="h-3.5 w-3.5" />
                        </button>
                        <button
                          onClick={() => handleExtractOne(entry)}
                          title="Extrair"
                          className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                        >
                          <Download className="h-3.5 w-3.5" />
                        </button>
                        <button
                          onClick={() => handleReplace(entry)}
                          title="Substituir"
                          className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                        >
                          <Upload className="h-3.5 w-3.5" />
                        </button>
                        <button
                          onClick={() =>
                            setRenameTarget({ index: entry.index, name: entry.name })
                          }
                          title="Renomear"
                          className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                        >
                          <Pencil className="h-3.5 w-3.5" />
                        </button>
                        <button
                          onClick={() => handleRemove([entry.index])}
                          title="Remover"
                          className="rounded p-1 text-rose-400/80 hover:bg-rose-500/15 hover:text-rose-300"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </div>

        {/* Right Side Panel: Texture Viewer + TXD/Texture Properties + DFF Relations */}
        <ImgInspectorPanel
          img={img}
          catalog={catalog}
          selection={activeSelection}
          selectedTxdInfo={
            activeSelection?.entry.ext === "txd"
              ? txdCache.get(activeSelection.entry.index) ?? null
              : null
          }
          loadingTxd={
            activeSelection?.entry.ext === "txd" &&
            loadingTxds.has(activeSelection.entry.index)
          }
          onEditTxdFromImg={onEditTxdFromImg}
          onViewDff3DFromImg={onViewDff3DFromImg}
          onSelectTextureInTxd={(entry, txd, texture) =>
            setActiveSelection({ kind: "texture", entry, txd, texture })
          }
          onJumpToImgEntry={handleJumpToImgEntry}
          onTextureReloadedInImg={(entryIdx) => {
            setTxdCache((prev) => {
              const next = new Map(prev);
              next.delete(entryIdx);
              return next;
            });
            void ensureTxdLoaded(entryIdx);
          }}
          notify={notify}
        />
      </div>

      {/* Rename Modal */}
      {renameTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
          <div className="w-full max-w-sm rounded-xl border border-zinc-800 bg-zinc-900 p-4 text-xs shadow-2xl">
            <h3 className="mb-2 text-sm font-semibold text-zinc-100">
              Renomear entrada no IMG (máx. 23 chars)
            </h3>
            <input
              autoFocus
              maxLength={23}
              value={renameTarget.name}
              onChange={(e) =>
                setRenameTarget({ ...renameTarget, name: e.target.value })
              }
              className="w-full rounded-md border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-100 outline-none focus:border-amber-500"
            />
            <div className="mt-3 flex justify-end gap-2">
              <button
                onClick={() => setRenameTarget(null)}
                className="rounded-lg border border-zinc-700 px-3 py-1.5 text-zinc-300 hover:bg-zinc-800"
              >
                Cancelar
              </button>
              <button
                onClick={async () => {
                  try {
                    const next = await imgApi.renameEntry(
                      renameTarget.index,
                      renameTarget.name,
                    );
                    onImgChange(next);
                    setRenameTarget(null);
                    notify("ok", "Entrada renomeada");
                  } catch (e) {
                    notify("err", String(e));
                  }
                }}
                className="rounded-lg bg-amber-500 px-4 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
              >
                Salvar
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
