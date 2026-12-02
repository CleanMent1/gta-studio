import { useState, useEffect, useMemo } from "react";
import { open, save } from "../i18n/dialog";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FileCode,
  FileWarning,
  FolderOpen,
  FolderSearch,
  Headphones,
  Image as ImageIcon,
  Layers,
  Package,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Upload,
  X,
} from "lucide-react";
import {
  integrityApi,
  type FileDiffCategory,
  type FileDiffItem,
  type FileIntegrityReport,
} from "../api/integrityApi";
import type { GameCatalog } from "../types/catalog";

interface IntegrityComparatorModalProps {
  isOpen: boolean;
  onClose: () => void;
  catalog: GameCatalog | null;
  initialCategory?: FileDiffCategory;
  onPickGlobalGtaFolder: () => void;
  notify: (kind: "ok" | "err", msg: string) => void;
}

export function IntegrityComparatorModal({
  isOpen,
  onClose,
  catalog,
  initialCategory = "all",
  onPickGlobalGtaFolder,
  notify,
}: IntegrityComparatorModalProps) {
  const [activeCategory, setActiveCategory] = useState<FileDiffCategory>(initialCategory);
  const [loading, setLoading] = useState(false);
  const [restoringPath, setRestoringPath] = useState<string | null>(null);
  const [report, setReport] = useState<FileIntegrityReport | null>(null);

  // Search and status filter
  const [searchQuery, setSearchQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "modified" | "missing" | "added" | "intact" | "modloader">("all");

  // Custom snapshot file if loaded
  const [customSnapshotPath, setCustomSnapshotPath] = useState<string | null>(null);

  // Run integrity comparison
  const runComparison = async (cat: FileDiffCategory = activeCategory, snap: string | null = customSnapshotPath) => {
    if (!catalog?.root_dir) return;
    try {
      setLoading(true);
      const rep = await integrityApi.compareFiles(cat, snap);
      setReport(rep);
      // Auto-set filter to modified/missing if changes exist
      if (rep.modified_count > 0 || rep.missing_count > 0) {
        setStatusFilter("modified");
      } else {
        setStatusFilter("all");
      }
    } catch (e) {
      notify("err", `Erro ao comparar integridade: ${e}`);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (isOpen && catalog?.root_dir) {
      runComparison(activeCategory, customSnapshotPath);
    }
  }, [isOpen, activeCategory, catalog?.root_dir]);

  // Handle restoring an individual file
  const handleRestoreFile = async (item: FileDiffItem) => {
    const key = `${item.category}/${item.rel_path}`;
    try {
      setRestoringPath(key);
      const msg = await integrityApi.restoreVanillaFile(item.category, item.rel_path);
      notify("ok", msg);
      // Refresh comparison
      await runComparison(activeCategory, customSnapshotPath);
    } catch (e) {
      notify("err", `Falha ao restaurar: ${e}`);
    } finally {
      setRestoringPath(null);
    }
  };

  // Pick custom reference snapshot
  const handlePickCustomSnapshot = async () => {
    const picked = await open({
      title: "Selecionar Snapshot de Referência (.tsv)",
      filters: [{ name: "Snapshot de Integridade (.tsv)", extensions: ["tsv", "txt"] }],
    });
    if (typeof picked !== "string") return;
    setCustomSnapshotPath(picked);
    runComparison(activeCategory, picked);
    notify("ok", `Snapshot customizado carregado: ${picked}`);
  };

  // Create snapshot of current files
  const handleSaveSnapshot = async () => {
    const out = await save({
      title: "Salvar Snapshot de Integridade Atual (.tsv)",
      defaultPath: "gta_sa_integridade_snapshot.tsv",
      filters: [{ name: "Snapshot TSV", extensions: ["tsv"] }],
    });
    if (!out) return;
    try {
      const msg = await integrityApi.createSnapshot(out);
      notify("ok", msg);
    } catch (e) {
      notify("err", `Falha ao exportar snapshot: ${e}`);
    }
  };

  // Filtered items
  const filteredItems = useMemo(() => {
    if (!report) return [];
    let list = report.items;

    // Filter by category if not "all"
    if (activeCategory !== "all") {
      const targetCat = activeCategory === "models_txd" ? "models" : activeCategory;
      list = list.filter((it) => it.category === targetCat);
    }

    // Filter by status
    if (statusFilter === "modified") {
      list = list.filter((it) => it.status === "modified");
    } else if (statusFilter === "missing") {
      list = list.filter((it) => it.status === "missing");
    } else if (statusFilter === "added") {
      list = list.filter((it) => it.status === "added");
    } else if (statusFilter === "intact") {
      list = list.filter((it) => it.status === "intact");
    } else if (statusFilter === "modloader") {
      list = list.filter((it) => Boolean(it.modloader_override));
    }

    // Search query
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase().trim();
      list = list.filter(
        (it) =>
          it.rel_path.toLowerCase().includes(q) ||
          it.file_name.toLowerCase().includes(q) ||
          (it.current_crc32 && it.current_crc32.toLowerCase().includes(q)) ||
          (it.vanilla_crc32 && it.vanilla_crc32.toLowerCase().includes(q)) ||
          (it.modloader_override && it.modloader_override.toLowerCase().includes(q))
      );
    }

    return list;
  }, [report, activeCategory, statusFilter, searchQuery]);

  // Format bytes helper
  const formatBytes = (bytes: number | null | undefined): string => {
    if (bytes === null || bytes === undefined) return "—";
    if (bytes === 0) return "0 B";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4">
      <div className="flex h-[92vh] w-[95vw] max-w-7xl flex-col rounded-xl border border-zinc-700 bg-zinc-950 shadow-2xl overflow-hidden text-zinc-100">
        {/* 1. Modal Header */}
        <div className="flex flex-wrap items-center justify-between border-b border-zinc-800 bg-zinc-900/90 px-5 py-3 gap-3">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-emerald-500/15 border border-emerald-500/30 text-emerald-400">
              <ShieldCheck className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-base font-bold text-zinc-100">
                  Verificador de Originalidade & Integridade
                </h2>
                <span className="rounded bg-zinc-800 px-2 py-0.5 text-[11px] font-mono text-zinc-300 border border-zinc-700">
                  data/ · models/*.txd · audio/
                </span>
              </div>
              <p className="text-xs text-zinc-400 mt-0.5">
                Compara arquivos da sua instalação contra os arquivos limpos originais (CRC-32 & tamanho)
              </p>
            </div>
          </div>

          {/* Action buttons */}
          <div className="flex items-center gap-2">
            <button
              onClick={() => runComparison(activeCategory, customSnapshotPath)}
              disabled={loading || !catalog?.root_dir}
              className="flex items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin text-amber-400" : ""}`} />
              Reverificar
            </button>

            <button
              onClick={handleSaveSnapshot}
              disabled={!report}
              className="flex items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs text-zinc-200 hover:border-zinc-500 disabled:opacity-50"
            >
              <Download className="h-3.5 w-3.5" />
              Salvar Snapshot (.tsv)
            </button>

            <button
              onClick={handlePickCustomSnapshot}
              className="flex items-center gap-1.5 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs text-zinc-200 hover:border-zinc-500"
            >
              <Upload className="h-3.5 w-3.5" />
              Carregar Snapshot
            </button>

            <button
              onClick={onClose}
              className="ml-2 rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <X className="h-5 w-5" />
            </button>
          </div>
        </div>

        {/* 2. Warning if GTA folder not set */}
        {!catalog?.root_dir ? (
          <div className="flex flex-1 flex-col items-center justify-center p-8 text-center">
            <FolderSearch className="h-12 w-12 text-zinc-600 mb-3" />
            <h3 className="text-base font-semibold text-zinc-200">
              Nenhuma pasta do GTA San Andreas selecionada
            </h3>
            <p className="text-xs text-zinc-400 max-w-md mt-1 mb-4">
              Selecione o diretório de instalação do jogo para verificar quais arquivos da pasta data, texturas soltas e áudios continuam 100% originais.
            </p>
            <button
              onClick={onPickGlobalGtaFolder}
              className="flex items-center gap-2 rounded-lg bg-emerald-500 px-4 py-2 font-semibold text-zinc-950 hover:bg-emerald-400"
            >
              <FolderOpen className="h-4 w-4" /> Selecionar Pasta do GTA
            </button>
          </div>
        ) : (
          <div className="flex flex-1 flex-col min-h-0">
            {/* Category selection tabs & Reference info */}
            <div className="flex flex-wrap items-center justify-between border-b border-zinc-800 bg-zinc-900/50 px-5 py-2.5 gap-2">
              <div className="flex items-center gap-1.5">
                {[
                  { id: "all", label: "Todos os Arquivos", icon: Layers },
                  { id: "data", label: "Pasta Data (data/)", icon: SlidersHorizontal },
                  { id: "models_txd", label: "Texturas Soltas (models/*.txd)", icon: ImageIcon },
                  { id: "audio", label: "Áudio do Jogo (audio/)", icon: Headphones },
                ].map((cat) => {
                  const Icon = cat.icon;
                  const isSel = activeCategory === cat.id;
                  return (
                    <button
                      key={cat.id}
                      onClick={() => setActiveCategory(cat.id as FileDiffCategory)}
                      className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                        isSel
                          ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                          : "text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                      }`}
                    >
                      <Icon className="h-3.5 w-3.5" />
                      {cat.label}
                    </button>
                  );
                })}
              </div>

              {report && (
                <div className="text-xs text-zinc-400 flex items-center gap-2">
                  <span>Referência:</span>
                  <span className="font-mono text-zinc-200 bg-zinc-800 px-2 py-0.5 rounded border border-zinc-700">
                    {report.reference_source}
                  </span>
                </div>
              )}
            </div>

            {/* Metric Status Cards */}
            {report && (
              <div className="grid grid-cols-2 md:grid-cols-6 gap-3 p-4 border-b border-zinc-800 bg-zinc-950/60">
                {/* Total Scanned */}
                <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
                  <span className="text-[10px] font-semibold uppercase tracking-wider text-zinc-400">
                    Total Analisado
                  </span>
                  <div className="text-lg font-bold font-mono text-zinc-100 mt-1">
                    {report.total_files_scanned}
                  </div>
                  <span className="text-[11px] text-zinc-500">arquivos no disco</span>
                </div>

                {/* Intact / Clean */}
                <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-emerald-300">
                      Intactos (100% Originais)
                    </span>
                    <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                  </div>
                  <div className="text-lg font-bold font-mono text-emerald-300 mt-1">
                    {report.intact_count}
                  </div>
                  <span className="text-[11px] text-emerald-400/80">
                    {report.total_files_scanned > 0
                      ? `${((report.intact_count / report.total_files_scanned) * 100).toFixed(1)}% vanilla`
                      : "0%"}
                  </span>
                </div>

                {/* Modified */}
                <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-amber-300">
                      Modificados
                    </span>
                    <FileWarning className="h-3.5 w-3.5 text-amber-400" />
                  </div>
                  <div className="text-lg font-bold font-mono text-amber-300 mt-1">
                    {report.modified_count}
                  </div>
                  <span className="text-[11px] text-amber-400/80">CRC32 ou tamanho alterado</span>
                </div>

                {/* Missing */}
                <div className="rounded-lg border border-red-500/30 bg-red-500/10 p-3">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-red-300">
                      Faltando / Removidos
                    </span>
                    <AlertTriangle className="h-3.5 w-3.5 text-red-400" />
                  </div>
                  <div className="text-lg font-bold font-mono text-red-300 mt-1">
                    {report.missing_count}
                  </div>
                  <span className="text-[11px] text-red-400/80">Pode causar crashes no jogo</span>
                </div>

                {/* Added */}
                <div className="rounded-lg border border-sky-500/30 bg-sky-500/10 p-3">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-sky-300">
                      Adicionados (Mods)
                    </span>
                    <FileCode className="h-3.5 w-3.5 text-sky-400" />
                  </div>
                  <div className="text-lg font-bold font-mono text-sky-300 mt-1">
                    {report.added_count}
                  </div>
                  <span className="text-[11px] text-sky-400/80">Arquivos não vanilla</span>
                </div>

                {/* ModLoader Overrides */}
                <div className="rounded-lg border border-purple-500/30 bg-purple-500/10 p-3">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-purple-300">
                      ModLoader Ativo
                    </span>
                    <Package className="h-3.5 w-3.5 text-purple-400" />
                  </div>
                  <div className="text-lg font-bold font-mono text-purple-300 mt-1">
                    {report.modloader_override_count}
                  </div>
                  <span className="text-[11px] text-purple-400/80">Substituídos por mods</span>
                </div>
              </div>
            )}

            {/* Filter and search toolbar */}
            <div className="flex flex-wrap items-center justify-between border-b border-zinc-800 bg-zinc-900/40 p-3 gap-3">
              <div className="flex items-center gap-1.5 flex-wrap">
                <span className="text-xs font-semibold text-zinc-400 mr-1">Filtrar:</span>
                {[
                  { id: "all", label: `Todos (${report?.items.length ?? 0})` },
                  { id: "modified", label: `Modificados (${report?.modified_count ?? 0})`, color: "text-amber-400" },
                  { id: "missing", label: `Faltando (${report?.missing_count ?? 0})`, color: "text-red-400" },
                  { id: "added", label: `Adicionados (${report?.added_count ?? 0})`, color: "text-sky-400" },
                  { id: "modloader", label: `ModLoader (${report?.modloader_override_count ?? 0})`, color: "text-purple-400" },
                  { id: "intact", label: `Intactos (${report?.intact_count ?? 0})`, color: "text-emerald-400" },
                ].map((flt) => (
                  <button
                    key={flt.id}
                    onClick={() => setStatusFilter(flt.id as any)}
                    className={`rounded-md px-2.5 py-1 text-xs font-medium border transition ${
                      statusFilter === flt.id
                        ? "bg-zinc-800 text-zinc-100 border-zinc-600"
                        : "bg-zinc-950 text-zinc-400 border-zinc-800 hover:text-zinc-200"
                    }`}
                  >
                    <span className={flt.color}>{flt.label}</span>
                  </button>
                ))}
              </div>

              {/* Search input */}
              <div className="relative w-72">
                <Search className="absolute left-2.5 top-2.5 h-3.5 w-3.5 text-zinc-500" />
                <input
                  type="text"
                  placeholder="Buscar arquivo, caminho ou CRC..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-3 text-xs text-zinc-200 placeholder-zinc-500 focus:border-amber-500 focus:outline-none"
                />
              </div>
            </div>

            {/* Files Diff List Table */}
            <div className="flex-1 overflow-y-auto">
              <table className="w-full text-left text-xs border-collapse">
                <thead className="sticky top-0 bg-zinc-900 border-b border-zinc-800 text-zinc-400 font-semibold uppercase text-[10px] tracking-wider z-10">
                  <tr>
                    <th className="py-2.5 px-4 w-32">Status</th>
                    <th className="py-2.5 px-4">Arquivo & Caminho Relativo</th>
                    <th className="py-2.5 px-4 w-44">Tamanho (Atual / Original)</th>
                    <th className="py-2.5 px-4 w-52">Soma de Verificação CRC32</th>
                    <th className="py-2.5 px-4 w-48">ModLoader Override</th>
                    <th className="py-2.5 px-4 w-36 text-right">Ação</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/40 font-mono">
                  {filteredItems.map((item, idx) => {
                    const isRestoring = restoringPath === `${item.category}/${item.rel_path}`;

                    let badgeColor = "bg-zinc-800 text-zinc-400 border-zinc-700";
                    let badgeLabel = "Desconhecido";

                    if (item.status === "intact") {
                      badgeColor = "bg-emerald-500/15 text-emerald-300 border-emerald-500/30";
                      badgeLabel = "100% Intacto";
                    } else if (item.status === "modified") {
                      badgeColor = "bg-amber-500/15 text-amber-300 border-amber-500/30 font-semibold";
                      badgeLabel = "Modificado";
                    } else if (item.status === "missing") {
                      badgeColor = "bg-red-500/15 text-red-300 border-red-500/30 font-semibold";
                      badgeLabel = "Faltando";
                    } else if (item.status === "added") {
                      badgeColor = "bg-sky-500/15 text-sky-300 border-sky-500/30";
                      badgeLabel = "Adicionado";
                    }

                    return (
                      <tr
                        key={`${item.category}-${item.rel_path}-${idx}`}
                        className={`hover:bg-zinc-900/60 transition ${
                          item.status === "modified"
                            ? "bg-amber-500/[0.02]"
                            : item.status === "missing"
                            ? "bg-red-500/[0.03]"
                            : ""
                        }`}
                      >
                        {/* Status Badge */}
                        <td className="py-2.5 px-4">
                          <span className={`inline-block rounded px-2 py-0.5 text-[10px] border ${badgeColor}`}>
                            {badgeLabel}
                          </span>
                        </td>

                        {/* File & Path */}
                        <td className="py-2.5 px-4">
                          <div className="flex flex-col">
                            <span className="font-semibold text-zinc-200">
                              {item.category}/{item.rel_path}
                            </span>
                            {item.has_bak_backup && (
                              <span className="text-[10px] text-emerald-400 font-sans">
                                ✓ Backup .bak existente
                              </span>
                            )}
                          </div>
                        </td>

                        {/* Size Comparison */}
                        <td className="py-2.5 px-4 text-zinc-300">
                          <div className="flex items-center gap-1.5">
                            <span>{formatBytes(item.current_bytes)}</span>
                            {item.vanilla_bytes !== null && item.vanilla_bytes !== undefined && (
                              <>
                                <span className="text-zinc-500">/</span>
                                <span className="text-zinc-400">{formatBytes(item.vanilla_bytes)}</span>
                              </>
                            )}
                          </div>
                          {item.size_delta_bytes !== 0 && (
                            <span
                              className={`text-[10px] ${
                                item.size_delta_bytes > 0 ? "text-amber-400" : "text-red-400"
                              }`}
                            >
                              {item.size_delta_bytes > 0 ? "+" : ""}
                              {formatBytes(item.size_delta_bytes)}
                            </span>
                          )}
                        </td>

                        {/* CRC-32 Checksum */}
                        <td className="py-2.5 px-4">
                          <div className="flex flex-col text-[11px]">
                            {item.current_crc32 ? (
                              <span className={item.status === "intact" ? "text-emerald-400" : "text-amber-300 font-bold"}>
                                Atual: {item.current_crc32}
                              </span>
                            ) : (
                              <span className="text-red-400 italic">Atual: [Ausente]</span>
                            )}
                            {item.vanilla_crc32 && (
                              <span className="text-zinc-500 text-[10px]">
                                Original: {item.vanilla_crc32}
                              </span>
                            )}
                          </div>
                        </td>

                        {/* ModLoader Override */}
                        <td className="py-2.5 px-4 font-sans text-xs">
                          {item.modloader_override ? (
                            <span
                              title={`Substituído por: ${item.modloader_override}`}
                              className="inline-flex items-center gap-1 rounded bg-purple-500/20 border border-purple-500/40 px-2 py-0.5 text-[10px] text-purple-300 truncate max-w-44"
                            >
                              <Package className="h-3 w-3 shrink-0" />
                              <span className="truncate">{item.modloader_override}</span>
                            </span>
                          ) : (
                            <span className="text-zinc-600">—</span>
                          )}
                        </td>

                        {/* Actions */}
                        <td className="py-2.5 px-4 text-right">
                          {(item.status === "modified" || item.status === "missing") && (
                            <button
                              onClick={() => handleRestoreFile(item)}
                              disabled={isRestoring}
                              title="Restaurar arquivo limpo original da pasta do GTA vanilla ou backup .bak"
                              className="inline-flex items-center gap-1 rounded border border-amber-500/40 bg-amber-500/10 px-2 py-1 text-[11px] font-sans font-medium text-amber-200 hover:bg-amber-500/20 transition disabled:opacity-50"
                            >
                              <RotateCcw className={`h-3 w-3 ${isRestoring ? "animate-spin" : ""}`} />
                              {isRestoring ? "Restaurando..." : "Restaurar"}
                            </button>
                          )}
                          {item.status === "intact" && (
                            <span className="text-emerald-400 text-[11px] font-sans">
                              Original
                            </span>
                          )}
                        </td>
                      </tr>
                    );
                  })}

                  {filteredItems.length === 0 && (
                    <tr>
                      <td colSpan={6} className="py-12 text-center text-zinc-500 font-sans">
                        {loading ? "Calculando somas de verificação CRC32..." : "Nenhum arquivo encontrado com os filtros atuais."}
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
