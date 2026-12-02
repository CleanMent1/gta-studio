import { useState, useEffect, useMemo, useRef } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import {
  Copy,
  Download,
  FileText,
  Film,
  FolderSearch,
  Languages,
  MessageSquareText,
  Package,
  Plus,
  RefreshCw,
  Save,
  Search,
  Sparkles,
  Table2,
  Trash2,
} from "lucide-react";
import {
  gxtApi,
  type GxtFile,
  type GxtTable,
  type GxtEntry,
  type GxtLanguageInfo,
  GXT_FORMAT_TOKENS,
} from "../api/gxtApi";
import type { GameCatalog } from "../types/catalog";
import type { ModLoaderSaveResult } from "../api/modloaderApi";
import type { GxtCatalogOrder } from "../types/gxtCatalog";
import gxtCatalogOrderRaw from "../data/gxtCatalogOrder.json";
import { GxtMissionScriptView } from "./GxtMissionScriptView";

const GXT_CATALOG_ORDER = gxtCatalogOrderRaw as unknown as GxtCatalogOrder;

interface GxtEditorViewProps {
  isActive: boolean;
  catalog: GameCatalog | null;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  notify: (kind: "ok" | "err", msg: string) => void;
}

export function GxtEditorView({
  isActive,
  catalog,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  onModLoaderSaved,
  notify,
}: GxtEditorViewProps) {
  // Languages list and current selection
  const [languages, setLanguages] = useState<GxtLanguageInfo[]>([]);
  const [selectedLanguageFile, setSelectedLanguageFile] = useState<string>("american.gxt");
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);

  // View mode: Mission / Conversation Script vs Raw Table / Terms
  const [viewMode, setViewMode] = useState<"mission" | "table">("mission");

  // Active loaded GXT file data
  const [gxtFile, setGxtFile] = useState<GxtFile | null>(null);
  const [selectedTableName, setSelectedTableName] = useState<string>("INTRO1");
  const [selectedEntryIndex, setSelectedEntryIndex] = useState<number>(0);
  const [selectedEntryHash, setSelectedEntryHash] = useState<number | null>(null);

  // Search & Filters
  const [tableSearch, setTableSearch] = useState("");
  const [entrySearch, setEntrySearch] = useState("");
  const [filterMode, setFilterMode] = useState<"all" | "formatted" | "variables">("all");

  // Dirty tracking
  const [isDirty, setIsDirty] = useState(false);

  // New item modals / inputs
  const [newTableModalOpen, setNewTableModalOpen] = useState(false);
  const [newTableNameInput, setNewTableNameInput] = useState("");
  const [newEntryKeyInput, setNewEntryKeyInput] = useState("");

  const textareaRef = useRef<HTMLTextAreaElement>(null);

  // Refresh language list when tab becomes active or catalog changes
  const refreshLanguages = async () => {
    try {
      setLoading(true);
      const langs = await gxtApi.listLanguages();
      setLanguages(langs);
      if (langs.length > 0 && !langs.some((l) => l.file_name === selectedLanguageFile)) {
        setSelectedLanguageFile(langs[0]?.file_name ?? "american.gxt");
      }
    } catch (e) {
      notify("err", `Falha ao listar legendas: ${e}`);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (isActive) {
      refreshLanguages();
    }
  }, [isActive, catalog?.root_dir]);

  // Load selected language file
  const loadSelectedFile = async (fileName: string) => {
    try {
      setLoading(true);
      const file = await gxtApi.loadFile(fileName, true);
      setGxtFile(file);
      setIsDirty(false);
      // Select INTRO1 in mission mode if available, otherwise MAIN or first table
      if (file.tables.some((t) => t.name === "INTRO1")) {
        setSelectedTableName("INTRO1");
      } else if (file.tables.some((t) => t.name === "MAIN")) {
        setSelectedTableName("MAIN");
      } else if (file.tables.length > 0 && file.tables[0]) {
        setSelectedTableName(file.tables[0].name);
      }
      setSelectedEntryIndex(0);
      setSelectedEntryHash(null);
    } catch (e) {
      notify("err", `Falha ao carregar ${fileName}: ${e}`);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (selectedLanguageFile) {
      loadSelectedFile(selectedLanguageFile);
    }
  }, [selectedLanguageFile]);

  // Current active table
  const currentTable = useMemo(() => {
    if (!gxtFile) return null;
    return gxtFile.tables.find((t) => t.name === selectedTableName) ?? gxtFile.tables[0] ?? null;
  }, [gxtFile, selectedTableName]);

  // Filtered tables
  const filteredTables = useMemo(() => {
    if (!gxtFile) return [];
    if (!tableSearch.trim()) return gxtFile.tables;
    const q = tableSearch.toLowerCase().trim();
    return gxtFile.tables.filter((t) => t.name.toLowerCase().includes(q));
  }, [gxtFile, tableSearch]);

  // Filtered entries in active table
  const filteredEntries = useMemo(() => {
    if (!currentTable) return [];
    let list = currentTable.entries;

    // Filter by mode
    if (filterMode === "formatted") {
      list = list.filter((e) => e.value.includes("~"));
    } else if (filterMode === "variables") {
      list = list.filter((e) => /~[12ak]~/.test(e.value));
    }

    // Search query
    if (entrySearch.trim()) {
      const q = entrySearch.toLowerCase().trim();
      list = list.filter(
        (e) =>
          (e.key_name && e.key_name.toLowerCase().includes(q)) ||
          e.hash_hex.toLowerCase().includes(q) ||
          e.value.toLowerCase().includes(q)
      );
    }

    return list;
  }, [currentTable, entrySearch, filterMode]);

  // Active entry (prefers explicit hash selection from Mission Mode, falls back to filtered index)
  const activeEntry = useMemo(() => {
    if (selectedEntryHash !== null && currentTable) {
      const byHash = currentTable.entries.find((e) => e.hash === selectedEntryHash);
      if (byHash) return byHash;
    }
    if (!filteredEntries || filteredEntries.length === 0) return null;
    if (selectedEntryIndex >= filteredEntries.length) {
      return filteredEntries[0] ?? null;
    }
    return filteredEntries[selectedEntryIndex] ?? null;
  }, [currentTable, filteredEntries, selectedEntryIndex, selectedEntryHash]);

  // Handle entry text edit
  const handleUpdateEntryValue = (newValue: string) => {
    if (!gxtFile || !currentTable || !activeEntry) return;

    setGxtFile((prev) => {
      if (!prev) return prev;
      const newTables = prev.tables.map((tbl) => {
        if (tbl.name !== currentTable.name) return tbl;
        const newEntries = tbl.entries.map((entry) => {
          if (entry.hash === activeEntry.hash) {
            return { ...entry, value: newValue };
          }
          return entry;
        });
        return { ...tbl, entries: newEntries };
      });
      return { ...prev, tables: newTables };
    });
    setIsDirty(true);
  };

  // Handle entry key name edit & real-time hash update
  const handleUpdateEntryKeyName = async (newKey: string) => {
    if (!gxtFile || !currentTable || !activeEntry) return;
    try {
      const hashRes = await gxtApi.calcKeyHash(newKey);
      setGxtFile((prev) => {
        if (!prev) return prev;
        const newTables = prev.tables.map((tbl) => {
          if (tbl.name !== currentTable.name) return tbl;
          const newEntries = tbl.entries.map((entry) => {
            if (entry.hash === activeEntry.hash) {
              return {
                ...entry,
                key_name: newKey,
                hash: hashRes.hash,
                hash_hex: hashRes.hash_hex,
              };
            }
            return entry;
          });
          return { ...tbl, entries: newEntries };
        });
        return { ...prev, tables: newTables };
      });
      setIsDirty(true);
    } catch {
      // Ignored
    }
  };

  // Insert token at cursor in textarea
  const insertToken = (token: string) => {
    const el = textareaRef.current;
    if (!el || !activeEntry) return;

    const start = el.selectionStart;
    const end = el.selectionEnd;
    const text = activeEntry.value;
    const updated = text.substring(0, start) + token + text.substring(end);

    handleUpdateEntryValue(updated);

    // Reposition cursor after token
    setTimeout(() => {
      el.focus();
      const pos = start + token.length;
      el.setSelectionRange(pos, pos);
    }, 0);
  };

  // Add new entry
  const handleAddEntry = async () => {
    if (!gxtFile || !currentTable) return;
    const key = newEntryKeyInput.trim() || `KEY_${Date.now().toString(36).toUpperCase()}`;
    const hashRes = await gxtApi.calcKeyHash(key);

    const newEntry: GxtEntry = {
      key_name: key,
      hash: hashRes.hash,
      hash_hex: hashRes.hash_hex,
      value: "Nova linha de legenda ~w~",
    };

    setGxtFile((prev) => {
      if (!prev) return prev;
      const newTables = prev.tables.map((tbl) => {
        if (tbl.name !== currentTable.name) return tbl;
        return {
          ...tbl,
          entries_count: tbl.entries_count + 1,
          entries: [newEntry, ...tbl.entries],
        };
      });
      return {
        ...prev,
        total_entries: prev.total_entries + 1,
        tables: newTables,
      };
    });

    setNewEntryKeyInput("");
    setSelectedEntryIndex(0);
    setIsDirty(true);
    notify("ok", `Chave "${key}" adicionada à tabela ${currentTable.name}`);
  };

  // Duplicate current entry
  const handleDuplicateEntry = async () => {
    if (!gxtFile || !currentTable || !activeEntry) return;
    const baseKey = activeEntry.key_name || "ENTRY";
    const newKey = `${baseKey}_CPY`;
    const hashRes = await gxtApi.calcKeyHash(newKey);

    const dupEntry: GxtEntry = {
      key_name: newKey,
      hash: hashRes.hash,
      hash_hex: hashRes.hash_hex,
      value: activeEntry.value,
    };

    setGxtFile((prev) => {
      if (!prev) return prev;
      const newTables = prev.tables.map((tbl) => {
        if (tbl.name !== currentTable.name) return tbl;
        return {
          ...tbl,
          entries_count: tbl.entries_count + 1,
          entries: [dupEntry, ...tbl.entries],
        };
      });
      return {
        ...prev,
        total_entries: prev.total_entries + 1,
        tables: newTables,
      };
    });

    setSelectedEntryIndex(0);
    setIsDirty(true);
    notify("ok", `Entrada duplicada como "${newKey}"`);
  };

  // Delete current entry
  const handleDeleteEntry = () => {
    if (!gxtFile || !currentTable || !activeEntry) return;
    if (!confirm(`Excluir a entrada "${activeEntry.key_name || activeEntry.hash_hex}"?`)) return;

    setGxtFile((prev) => {
      if (!prev) return prev;
      const newTables = prev.tables.map((tbl) => {
        if (tbl.name !== currentTable.name) return tbl;
        const newEntries = tbl.entries.filter((e) => e.hash !== activeEntry.hash);
        return {
          ...tbl,
          entries_count: newEntries.length,
          entries: newEntries,
        };
      });
      return {
        ...prev,
        total_entries: prev.total_entries - 1,
        tables: newTables,
      };
    });

    setSelectedEntryIndex(0);
    setIsDirty(true);
    notify("ok", "Entrada excluída");
  };

  // Add new table
  const handleAddTable = () => {
    if (!gxtFile) return;
    const name = newTableNameInput.trim().toUpperCase();
    if (!name) return;
    if (name.length > 7) {
      notify("err", "Nome da tabela pode ter no máximo 7 caracteres (padrão GXT)");
      return;
    }
    if (gxtFile.tables.some((t) => t.name.toUpperCase() === name)) {
      notify("err", `Tabela ${name} já existe`);
      return;
    }

    const newTable: GxtTable = {
      name,
      entries_count: 0,
      entries: [],
    };

    setGxtFile((prev) => {
      if (!prev) return prev;
      return {
        ...prev,
        total_tables: prev.total_tables + 1,
        tables: [...prev.tables, newTable],
      };
    });

    setSelectedTableName(name);
    setNewTableNameInput("");
    setNewTableModalOpen(false);
    setIsDirty(true);
    notify("ok", `Tabela "${name}" criada com sucesso`);
  };

  // Delete table
  const handleDeleteTable = () => {
    if (!gxtFile || !currentTable) return;
    if (currentTable.name === "MAIN") {
      notify("err", "A tabela MAIN é o núcleo de textos do GTA e não pode ser excluída.");
      return;
    }
    if (!confirm(`Excluir a tabela "${currentTable.name}" e todas as suas ${currentTable.entries_count} entradas?`)) return;

    setGxtFile((prev) => {
      if (!prev) return prev;
      const countRemoved = currentTable.entries_count;
      const newTables = prev.tables.filter((t) => t.name !== currentTable.name);
      return {
        ...prev,
        total_tables: newTables.length,
        total_entries: prev.total_entries - countRemoved,
        tables: newTables,
      };
    });

    setSelectedTableName("MAIN");
    setSelectedEntryIndex(0);
    setIsDirty(true);
    notify("ok", `Tabela "${currentTable.name}" removida`);
  };

  // Save Direct to text/{file}
  const handleSaveDirect = async () => {
    if (!gxtFile) return;
    if (!(await confirmGameWrite(`text/${selectedLanguageFile}`))) return;
    try {
      setSaving(true);
      const res = await gxtApi.saveDirect(selectedLanguageFile, gxtFile);
      setIsDirty(false);
      notify("ok", res.message);
      refreshLanguages();
    } catch (e) {
      notify("err", `Falha ao salvar: ${e}`);
    } finally {
      setSaving(false);
    }
  };

  // Save to ModLoader
  const handleSaveModLoader = async () => {
    if (!gxtFile) return;
    try {
      setSaving(true);
      const res = await gxtApi.saveModLoader(selectedLanguageFile, gxtFile);
      setIsDirty(false);
      onModLoaderSaved({
        saved_files: [res.path],
        summary: res.message,
        modloader_installed: true,
        gta_root: catalog?.root_dir ?? "",
      });
      notify("ok", res.message);
      refreshLanguages();
    } catch (e) {
      notify("err", `Falha ao salvar no ModLoader: ${e}`);
    } finally {
      setSaving(false);
    }
  };

  // Export JSON
  const handleExportJson = async () => {
    if (!gxtFile) return;
    try {
      const jsonStr = await gxtApi.exportTableJson(gxtFile, selectedTableName);
      const blob = new Blob([jsonStr], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${selectedLanguageFile}_${selectedTableName}.json`;
      a.click();
      URL.revokeObjectURL(url);
      notify("ok", `Tabela ${selectedTableName} exportada como JSON`);
    } catch (e) {
      notify("err", `Falha ao exportar: ${e}`);
    }
  };

  // Render in-game visual preview segments
  const renderedSubtitle = useMemo(() => {
    if (!activeEntry) return null;
    const text = activeEntry.value;

    // Parser for ~w~, ~r~, ~g~, ~b~, ~y~, ~p~, ~h~, ~n~, ~1~, ~k~~...~
    const segments: Array<{ text: string; color: string; isVariable?: boolean }> = [];
    let currentColor = "#FFFFFF";

    const regex = /(~[a-zA-Z0-9_]+~(~[a-zA-Z0-9_]+~)?)/g;
    let lastIndex = 0;
    let match;

    while ((match = regex.exec(text)) !== null) {
      // Preceding text
      if (match.index > lastIndex) {
        segments.push({
          text: text.substring(lastIndex, match.index),
          color: currentColor,
        });
      }

      const token = match[0].toLowerCase();
      if (token === "~w~") {
        currentColor = "#FFFFFF";
      } else if (token === "~r~") {
        currentColor = "#FF3B30";
      } else if (token === "~g~") {
        currentColor = "#34C759";
      } else if (token === "~b~") {
        currentColor = "#007AFF";
      } else if (token === "~y~") {
        currentColor = "#FFCC00";
      } else if (token === "~p~") {
        currentColor = "#AF52DE";
      } else if (token === "~h~") {
        currentColor = "#FFFFFF";
      } else if (token === "~n~") {
        segments.push({ text: "\n", color: currentColor });
      } else {
        // Variable token like ~1~, ~k~~PED_FIREWEAPON~
        segments.push({
          text: match[0],
          color: "#38BDF8",
          isVariable: true,
        });
      }

      lastIndex = regex.lastIndex;
    }

    if (lastIndex < text.length) {
      segments.push({
        text: text.substring(lastIndex),
        color: currentColor,
      });
    }

    return segments;
  }, [activeEntry?.value]);

  return (
    <div className="flex h-full flex-col bg-zinc-950 text-zinc-100 select-none">
      {/* GTA Folder Warning / Banner if not connected */}
      {!catalog?.root_dir && (
        <div className="flex items-center justify-between border-b border-amber-500/20 bg-amber-500/10 px-4 py-1.5 text-xs text-amber-300">
          <span>
            Exibindo catálogo interno offline (american.gxt). Para editar todas as legendas da sua instalação do GTA:
          </span>
          <button
            onClick={onPickGlobalGtaFolder}
            disabled={loadingGtaFolder}
            className="flex items-center gap-1 rounded bg-amber-500/20 border border-amber-500/40 px-2 py-0.5 font-medium text-amber-200 hover:bg-amber-500/30"
          >
            <FolderSearch className="h-3.5 w-3.5" />
            {loadingGtaFolder ? "Indexando..." : "Selecionar Pasta do GTA"}
          </button>
        </div>
      )}

      {/* 1. Header Toolbar */}
      <div className="flex flex-wrap items-center justify-between border-b border-zinc-800 bg-zinc-900/80 px-4 py-2.5 gap-3">
        {/* Language selector & File Info */}
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2">
            <Languages className="h-5 w-5 text-amber-400" />
            <span className="font-semibold text-sm text-zinc-200">Legendas & Textos GXT:</span>
          </div>

          <select
            value={selectedLanguageFile}
            onChange={(e) => setSelectedLanguageFile(e.target.value)}
            disabled={loading || saving}
            className="rounded border border-zinc-700 bg-zinc-800 px-3 py-1 text-sm font-medium text-amber-300 focus:border-amber-500 focus:outline-none"
          >
            {languages.map((l) => (
              <option key={l.file_name} value={l.file_name}>
                {l.display_name} ({l.file_name})
              </option>
            ))}
          </select>

          {gxtFile && (
            <div className="flex items-center gap-2 text-xs text-zinc-400">
              {/* View Mode Switcher: Mission Script vs Raw Table */}
              <div className="flex items-center rounded-md border border-zinc-700 bg-zinc-950 p-0.5">
                <button
                  onClick={() => setViewMode("mission")}
                  className={`flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-medium transition ${
                    viewMode === "mission"
                      ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                      : "text-zinc-400 hover:text-zinc-200 border border-transparent"
                  }`}
                >
                  <Film className="h-3.5 w-3.5" />
                  Modo Missão (Conversa)
                </button>
                <button
                  onClick={() => setViewMode("table")}
                  className={`flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-medium transition ${
                    viewMode === "table"
                      ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                      : "text-zinc-400 hover:text-zinc-200 border border-transparent"
                  }`}
                >
                  <Table2 className="h-3.5 w-3.5" />
                  Modo Termos (Tabela)
                </button>
              </div>

              <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-300 border border-zinc-700">
                {gxtFile.total_tables} tabelas · {gxtFile.total_entries.toLocaleString()} entradas
              </span>
              {gxtFile.is_modloader ? (
                <span className="rounded bg-purple-500/20 px-2 py-0.5 text-purple-300 border border-purple-500/30">
                  ModLoader Ativo
                </span>
              ) : (
                <span className="rounded bg-emerald-500/20 px-2 py-0.5 text-emerald-300 border border-emerald-500/30">
                  text/ Oficial
                </span>
              )}
              {isDirty && (
                <span className="rounded bg-amber-500/20 px-2 py-0.5 text-amber-300 font-semibold border border-amber-500/30 animate-pulse">
                  Modificado
                </span>
              )}
            </div>
          )}
        </div>

        {/* Global actions (Save Direct, Save ModLoader, JSON) */}
        <div className="flex items-center gap-2">
          <button
            onClick={refreshLanguages}
            disabled={loading}
            title="Recarregar arquivos de legenda"
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2 py-1 text-xs text-zinc-300 hover:bg-zinc-700 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Recarregar
          </button>

          <button
            onClick={handleExportJson}
            disabled={!gxtFile}
            title="Exportar tabela atual em JSON para tradução externa"
            className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:border-zinc-500 hover:text-zinc-100 disabled:opacity-50"
          >
            <Download className="h-3.5 w-3.5" />
            Exportar JSON
          </button>

          <button
            onClick={handleSaveModLoader}
            disabled={!isDirty || saving}
            title="Salva com segurança no ModLoader (modloader/gta-studio/text/)"
            className="flex items-center gap-1 rounded border border-purple-500/40 bg-purple-600/20 px-3 py-1 text-xs font-medium text-purple-200 hover:bg-purple-600/30 disabled:opacity-40"
          >
            <Package className="h-3.5 w-3.5" />
            Salvar no ModLoader
          </button>

          <button
            onClick={handleSaveDirect}
            disabled={!isDirty || saving}
            title="Grava direto na pasta text/ (cria automaticamente cópia de segurança .bak)"
            className="flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-600/20 px-3 py-1 text-xs font-medium text-emerald-200 hover:bg-emerald-600/30 disabled:opacity-40"
          >
            <Save className="h-3.5 w-3.5" />
            Salvar no jogo
          </button>
        </div>
      </div>

      {/* 2. Main Layout: Mission Script Mode OR Raw 3-Column Table Mode + Right Editor */}
      <div className="flex min-h-0 flex-1">
        {viewMode === "mission" && gxtFile ? (
          <GxtMissionScriptView
            gxtFile={gxtFile}
            catalogOrder={GXT_CATALOG_ORDER}
            selectedTableName={selectedTableName}
            selectedEntryHash={activeEntry?.hash ?? null}
            canRender3D={Boolean(catalog?.root_dir)}
            onSelectTable={(tblName) => {
              setSelectedTableName(tblName);
              setSelectedEntryIndex(0);
              setSelectedEntryHash(null);
            }}
            onSelectEntry={(tblName, entry) => {
              if (tblName !== selectedTableName) {
                setSelectedTableName(tblName);
              }
              setSelectedEntryHash(entry.hash);
            }}
            notify={notify}
            onModLoaderSaved={onModLoaderSaved}
          />
        ) : (
          <>
        {/* LEFT COLUMN: Tables Directory */}
        <div className="flex w-64 flex-col border-r border-zinc-800 bg-zinc-900/40">
          <div className="flex items-center justify-between border-b border-zinc-800 p-2.5">
            <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
              Tabelas ({filteredTables.length})
            </span>
            <button
              onClick={() => setNewTableModalOpen(true)}
              title="Criar nova tabela de legendas"
              className="flex items-center gap-1 rounded bg-zinc-800 px-2 py-0.5 text-xs text-zinc-300 hover:bg-zinc-700 hover:text-amber-300"
            >
              <Plus className="h-3 w-3" /> Nova
            </button>
          </div>

          {/* Table search filter */}
          <div className="border-b border-zinc-800 p-2">
            <div className="relative">
              <Search className="absolute left-2.5 top-2.5 h-3.5 w-3.5 text-zinc-500" />
              <input
                type="text"
                placeholder="Filtrar tabela..."
                value={tableSearch}
                onChange={(e) => setTableSearch(e.target.value)}
                className="w-full rounded border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2 text-xs text-zinc-200 placeholder-zinc-500 focus:border-amber-500 focus:outline-none"
              />
            </div>
          </div>

          {/* Table List */}
          <div className="flex-1 overflow-y-auto divide-y divide-zinc-800/40">
            {filteredTables.map((tbl) => {
              const isSelected = tbl.name === selectedTableName;
              const isMain = tbl.name === "MAIN";
              return (
                <button
                  key={tbl.name}
                  onClick={() => {
                    setSelectedTableName(tbl.name);
                    setSelectedEntryIndex(0);
                    setSelectedEntryHash(null);
                  }}
                  className={`flex w-full items-center justify-between px-3 py-2 text-left text-xs transition ${
                    isSelected
                      ? "bg-amber-500/15 text-amber-300 font-semibold border-l-2 border-amber-400"
                      : "text-zinc-300 hover:bg-zinc-800/60"
                  }`}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <FileText className={`h-3.5 w-3.5 shrink-0 ${isMain ? "text-amber-400" : "text-zinc-500"}`} />
                    <span className="truncate font-mono">{tbl.name}</span>
                    {isMain && (
                      <span className="rounded bg-amber-500/20 px-1 py-0.2 text-[9px] text-amber-300">
                        Principal
                      </span>
                    )}
                  </div>
                  <span className="rounded bg-zinc-800/80 px-1.5 py-0.5 text-[10px] text-zinc-400 font-mono">
                    {tbl.entries_count}
                  </span>
                </button>
              );
            })}
          </div>

          {currentTable && currentTable.name !== "MAIN" && (
            <div className="border-t border-zinc-800 p-2">
              <button
                onClick={handleDeleteTable}
                className="flex w-full items-center justify-center gap-1.5 rounded border border-red-500/30 bg-red-500/10 py-1 text-xs text-red-300 hover:bg-red-500/20"
              >
                <Trash2 className="h-3.5 w-3.5" /> Excluir Tabela {currentTable.name}
              </button>
            </div>
          )}
        </div>

        {/* CENTER COLUMN: Entries List in Selected Table */}
        <div className="flex w-80 flex-col border-r border-zinc-800 bg-zinc-900/20">
          <div className="flex items-center justify-between border-b border-zinc-800 p-2.5">
            <div className="flex items-center gap-2">
              <span className="text-xs font-semibold text-zinc-300">
                {currentTable?.name} ({filteredEntries.length})
              </span>
            </div>
            <div className="flex items-center gap-1">
              <button
                onClick={() => setFilterMode(filterMode === "formatted" ? "all" : "formatted")}
                title="Apenas entradas com formatação de cor ou quebra de linha"
                className={`rounded px-1.5 py-0.5 text-[10px] font-medium border ${
                  filterMode === "formatted"
                    ? "border-amber-500 bg-amber-500/20 text-amber-300"
                    : "border-zinc-800 bg-zinc-800/60 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                ~Cores~
              </button>
              <button
                onClick={() => setFilterMode(filterMode === "variables" ? "all" : "variables")}
                title="Apenas entradas com variáveis dinâmicas (~1~, ~k~, ~a~)"
                className={`rounded px-1.5 py-0.5 text-[10px] font-medium border ${
                  filterMode === "variables"
                    ? "border-sky-500 bg-sky-500/20 text-sky-300"
                    : "border-zinc-800 bg-zinc-800/60 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                ~Var~
              </button>
            </div>
          </div>

          {/* Search entry by key, hash or text */}
          <div className="border-b border-zinc-800 p-2">
            <div className="relative">
              <Search className="absolute left-2.5 top-2.5 h-3.5 w-3.5 text-zinc-500" />
              <input
                type="text"
                placeholder="Buscar chave, hash ou texto..."
                value={entrySearch}
                onChange={(e) => {
                  setEntrySearch(e.target.value);
                  setSelectedEntryIndex(0);
                }}
                className="w-full rounded border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2 text-xs text-zinc-200 placeholder-zinc-500 focus:border-amber-500 focus:outline-none"
              />
            </div>
          </div>

          {/* Entry quick add */}
          <div className="flex items-center gap-1.5 border-b border-zinc-800/60 p-2 bg-zinc-950/40">
            <input
              type="text"
              placeholder="Nova Chave (ex: INFERNU)..."
              value={newEntryKeyInput}
              onChange={(e) => setNewEntryKeyInput(e.target.value.toUpperCase())}
              onKeyDown={(e) => e.key === "Enter" && handleAddEntry()}
              className="flex-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-xs text-zinc-200 placeholder-zinc-500 focus:border-amber-500 focus:outline-none font-mono"
            />
            <button
              onClick={handleAddEntry}
              title="Adicionar chave à tabela atual"
              className="flex items-center gap-1 rounded bg-amber-500/20 border border-amber-500/30 px-2 py-1 text-xs font-medium text-amber-300 hover:bg-amber-500/30"
            >
              <Plus className="h-3 w-3" /> Add
            </button>
          </div>

          {/* Entries Virtual List */}
          <div className="flex-1 overflow-y-auto divide-y divide-zinc-800/30">
            {filteredEntries.map((entry, idx) => {
              const isSelected = activeEntry?.hash === entry.hash;
              return (
                <div
                  key={entry.hash}
                  onClick={() => {
                    setSelectedEntryIndex(idx);
                    setSelectedEntryHash(entry.hash);
                  }}
                  className={`flex flex-col gap-1 p-2.5 cursor-pointer text-left transition ${
                    isSelected
                      ? "bg-amber-500/15 border-l-2 border-amber-400"
                      : "hover:bg-zinc-800/40"
                  }`}
                >
                  <div className="flex items-center justify-between gap-1">
                    <span className="font-mono text-xs font-semibold text-amber-300 truncate">
                      {entry.key_name || entry.hash_hex}
                    </span>
                    <span className="font-mono text-[10px] text-zinc-500 shrink-0">
                      {entry.hash_hex}
                    </span>
                  </div>
                  <p className="text-xs text-zinc-300 line-clamp-2 leading-relaxed">
                    {entry.value || <span className="italic text-zinc-600">[Vazio]</span>}
                  </p>
                </div>
              );
            })}
            {filteredEntries.length === 0 && (
              <div className="p-6 text-center text-xs text-zinc-500">
                Nenhuma entrada encontrada.
              </div>
            )}
          </div>
        </div>
          </>
        )}

        {/* RIGHT COLUMN: Visual Subtitle Editor & In-Game Text Simulator */}
        <div
          className={`flex flex-col overflow-y-auto p-4 space-y-4 ${
            viewMode === "mission"
              ? "w-[400px] xl:w-[460px] shrink-0 bg-zinc-950"
              : "flex-1"
          }`}
        >
          {activeEntry ? (
            <>
              {/* Entry Header Info & Actions */}
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
                <div className="flex items-center gap-3">
                  <div>
                    <label className="text-[10px] uppercase font-semibold text-zinc-400">
                      Nome da Chave (Key):
                    </label>
                    <div className="flex items-center gap-2 mt-0.5">
                      <input
                        type="text"
                        value={activeEntry.key_name || ""}
                        placeholder="Nome da Chave..."
                        onChange={(e) => handleUpdateEntryKeyName(e.target.value.toUpperCase())}
                        className="rounded border border-zinc-700 bg-zinc-950 px-2.5 py-1 text-sm font-mono font-semibold text-amber-300 focus:border-amber-500 focus:outline-none"
                      />
                      <span className="rounded bg-zinc-800 px-2 py-1 text-xs font-mono text-zinc-400 border border-zinc-700">
                        Hash: {activeEntry.hash_hex}
                      </span>
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <button
                    onClick={handleDuplicateEntry}
                    className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-700 hover:text-zinc-100"
                  >
                    <Copy className="h-3 w-3" /> Duplicar
                  </button>
                  <button
                    onClick={handleDeleteEntry}
                    className="flex items-center gap-1 rounded border border-red-500/30 bg-red-500/10 px-2.5 py-1 text-xs text-red-300 hover:bg-red-500/20"
                  >
                    <Trash2 className="h-3 w-3" /> Excluir
                  </button>
                </div>
              </div>

              {/* IN-GAME TEXT SIMULATOR (Visual Preview) */}
              <div className="rounded-lg border border-zinc-800 bg-zinc-900/80 p-4 shadow-xl">
                <div className="flex items-center justify-between mb-3">
                  <div className="flex items-center gap-2">
                    <Sparkles className="h-4 w-4 text-amber-400" />
                    <span className="text-xs font-semibold uppercase tracking-wider text-zinc-300">
                      Simulador em Jogo (Prévia Renderizada GTA SA)
                    </span>
                  </div>
                  <span className="text-[11px] text-zinc-500">
                    Fonte formatada com drop shadow estilo HUD
                  </span>
                </div>

                {/* Simulated Screen Subtitle Box */}
                <div
                  className="relative flex min-h-24 w-full items-center justify-center rounded-lg border border-zinc-800/80 p-6 text-center"
                  style={{
                    background:
                      "radial-gradient(ellipse at center, rgba(30,35,45,0.95) 0%, rgba(10,12,18,0.98) 100%)",
                    boxShadow: "inset 0 0 40px rgba(0,0,0,0.8)",
                  }}
                >
                  <div
                    className="font-bold text-lg leading-relaxed whitespace-pre-wrap max-w-2xl"
                    style={{
                      fontFamily: "'Trebuchet MS', Impact, sans-serif",
                      textShadow:
                        "2px 2px 0px #000, -2px -2px 0px #000, 2px -2px 0px #000, -2px 2px 0px #000, 0 3px 6px rgba(0,0,0,0.9)",
                    }}
                  >
                    {renderedSubtitle && renderedSubtitle.length > 0 ? (
                      renderedSubtitle.map((seg, i) => (
                        <span
                          key={i}
                          style={{ color: seg.color }}
                          className={seg.isVariable ? "bg-sky-950/60 rounded px-1 text-sm border border-sky-400/30" : ""}
                        >
                          {seg.text}
                        </span>
                      ))
                    ) : (
                      <span className="text-zinc-600 italic text-sm">
                        [Nenhum texto na legenda]
                      </span>
                    )}
                  </div>
                </div>
              </div>

              {/* Formatting Control Bar (1-Click Token Insertion) */}
              <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
                <div className="flex items-center justify-between mb-2">
                  <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                    Inserir Marcadores de Formatação GTA:
                  </span>
                  <span className="text-[11px] text-zinc-500">
                    Clique no botão para inserir no cursor
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  {GXT_FORMAT_TOKENS.map((tok) => (
                    <button
                      key={tok.token}
                      onClick={() => insertToken(tok.token)}
                      title={`${tok.description} (${tok.token})`}
                      className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-800/80 px-2 py-1 text-xs text-zinc-200 hover:border-amber-500/50 hover:bg-zinc-700 transition"
                    >
                      {tok.color && (
                        <span
                          className="h-2.5 w-2.5 rounded-full border border-black/40"
                          style={{ backgroundColor: tok.color }}
                        />
                      )}
                      <span>{tok.label}</span>
                      <span className="font-mono text-[10px] text-zinc-400 opacity-70">
                        {tok.token}
                      </span>
                    </button>
                  ))}
                </div>
              </div>

              {/* Textarea Subtitle Editor */}
              <div className="flex flex-1 flex-col rounded-lg border border-zinc-800 bg-zinc-900/60 p-3 space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold uppercase tracking-wider text-zinc-300">
                    Texto da Legenda (Suporta Acentuação em Português / Espanhol / etc.):
                  </span>
                  <span className="text-xs font-mono text-zinc-400">
                    {activeEntry.value.length} caracteres
                  </span>
                </div>

                <textarea
                  ref={textareaRef}
                  value={activeEntry.value}
                  onChange={(e) => handleUpdateEntryValue(e.target.value)}
                  rows={6}
                  placeholder="Digite o texto da legenda ou insira os marcadores de cores..."
                  className="w-full rounded border border-zinc-700 bg-zinc-950 p-3 text-sm text-zinc-100 placeholder-zinc-600 focus:border-amber-500 focus:outline-none font-sans leading-relaxed"
                />

                <div className="flex items-center justify-between text-[11px] text-zinc-500 pt-1">
                  <span>
                    Compatível com codificação EFIGS + Latin-1 (ã, õ, ç, á, é, í, ó, ú, â, ê, ô, à).
                  </span>
                  <span>GTA San Andreas PC GXT v4</span>
                </div>
              </div>
            </>
          ) : (
            <div className="flex h-full flex-col items-center justify-center text-center text-zinc-500">
              <MessageSquareText className="h-12 w-12 text-zinc-700 mb-2" />
              <p className="text-sm">Selecione uma entrada na lista ao lado para editar o texto.</p>
            </div>
          )}
        </div>
      </div>

      {/* New Table Modal */}
      {newTableModalOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm">
          <div className="w-96 rounded-lg border border-zinc-700 bg-zinc-900 p-4 shadow-2xl space-y-4">
            <div className="flex items-center justify-between border-b border-zinc-800 pb-2">
              <span className="font-semibold text-sm text-zinc-200">Criar Nova Tabela GXT</span>
              <button
                onClick={() => setNewTableModalOpen(false)}
                className="text-zinc-400 hover:text-zinc-200"
              >
                ✕
              </button>
            </div>

            <div className="space-y-2">
              <label className="text-xs text-zinc-400">
                Nome da Tabela (Máximo 7 caracteres, ex: MISSAO, CASINO, MEUMOD):
              </label>
              <input
                type="text"
                maxLength={7}
                placeholder="NOME"
                value={newTableNameInput}
                onChange={(e) => setNewTableNameInput(e.target.value.toUpperCase())}
                onKeyDown={(e) => e.key === "Enter" && handleAddTable()}
                className="w-full rounded border border-zinc-700 bg-zinc-950 px-3 py-1.5 font-mono text-sm font-semibold text-amber-300 focus:border-amber-500 focus:outline-none"
              />
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <button
                onClick={() => setNewTableModalOpen(false)}
                className="rounded border border-zinc-700 bg-zinc-800 px-3 py-1 text-xs text-zinc-300 hover:bg-zinc-700"
              >
                Cancelar
              </button>
              <button
                onClick={handleAddTable}
                className="rounded bg-amber-500 px-3 py-1 text-xs font-semibold text-black hover:bg-amber-400"
              >
                Criar Tabela
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
