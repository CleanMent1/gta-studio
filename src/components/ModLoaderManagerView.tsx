import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  Eye,
  EyeOff,
  FileCode2,
  FileText,
  Folder,
  FolderOpen,
  FolderPlus,
  FolderSearch,
  GripVertical,
  Loader2,
  Package,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  Search,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Sliders,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import {
  modloaderApi,
  type ModFileEntry,
  type ModFolder,
  type ModLoaderGlobalConfig,
  type ModLoaderIni,
  type ModLoaderManagerState,
  type ModLoaderProfile,
} from "../api/modloaderApi";
import { historyApi, type ChangeLogTarget } from "../api/historyApi";

interface ModLoaderManagerViewProps {
  isActive?: boolean;
  gtaRootDir: string | null;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  onOpenFileInStudio: (target: ChangeLogTarget) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type ManagerSubTab = "mods" | "rules" | "conflicts" | "config";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function wildcardMatchCi(pattern: string, text: string): boolean {
  const escaped = pattern
    .toLowerCase()
    .replace(/[.+^${}()|[\]\\]/g, "\\$&")
    .replace(/\*/g, ".*")
    .replace(/\?/g, ".");
  try {
    return new RegExp(`^${escaped}$`).test(text.toLowerCase());
  } catch {
    return pattern.toLowerCase() === text.toLowerCase();
  }
}

function getPriorityLevel(
  prio: number,
  limit: number,
): { key: string; label: string; color: string } {
  if (prio <= 0) {
    return {
      key: "ignore",
      label: "Ignorar (0)",
      color: "border-rose-500/40 bg-rose-500/15 text-rose-300",
    };
  }
  const pct = (prio / Math.max(1, limit)) * 100;
  if (pct >= 92) {
    return {
      key: "critical",
      label: "Crítico",
      color: "border-emerald-400/50 bg-emerald-500/20 text-emerald-200",
    };
  }
  if (pct >= 78) {
    return {
      key: "very_high",
      label: "Muito Alta",
      color: "border-teal-400/40 bg-teal-500/15 text-teal-200",
    };
  }
  if (pct >= 62) {
    return {
      key: "high",
      label: "Alta",
      color: "border-sky-400/40 bg-sky-500/15 text-sky-200",
    };
  }
  if (pct >= 42) {
    return {
      key: "normal",
      label: "Normal",
      color: "border-zinc-700 bg-zinc-800/80 text-zinc-200",
    };
  }
  if (pct >= 20) {
    return {
      key: "low",
      label: "Baixa",
      color: "border-amber-500/40 bg-amber-500/15 text-amber-200",
    };
  }
  return {
    key: "min",
    label: "Mínima",
    color: "border-zinc-700 bg-zinc-900 text-zinc-400",
  };
}

function levelPresetToNumber(key: string, limit: number): number {
  const lim = Math.max(1, limit);
  switch (key) {
    case "critical":
      return lim;
    case "very_high":
      return Math.max(1, Math.round(lim * 0.85));
    case "high":
      return Math.max(1, Math.round(lim * 0.7));
    case "normal":
      return Math.max(1, Math.min(lim, Math.round(lim * 0.5)));
    case "low":
      return Math.max(1, Math.round(lim * 0.3));
    case "min":
      return Math.max(1, Math.round(lim * 0.1));
    case "ignore":
      return 0;
    default:
      return Math.min(lim, 50);
  }
}

function lookupPriority(
  profile: ModLoaderProfile,
  modName: string,
  limit: number,
): number {
  const key = Object.keys(profile.priorities).find(
    (k) => k.toLowerCase() === modName.toLowerCase(),
  );
  if (key !== undefined) return Math.min(limit, profile.priorities[key]);
  return Math.min(limit, 50);
}

function setPriorityInMap(
  priorities: Record<string, number>,
  modName: string,
  value: number,
): Record<string, number> {
  const next: Record<string, number> = {};
  for (const [k, v] of Object.entries(priorities)) {
    if (k.toLowerCase() !== modName.toLowerCase()) {
      next[k] = v;
    }
  }
  next[modName] = value;
  return next;
}

function inferKindFromExt(ext: string, isDir: boolean): string {
  if (isDir) return "dir";
  const e = ext.toLowerCase();
  if (["txd", "img", "ipl", "ide", "ifp", "dff", "col", "asi"].includes(e)) return e;
  if (["txt", "dat", "cfg", "log", "ini"].includes(e)) return "txt";
  return "other";
}

function createEmptyProfile(name: string): ModLoaderProfile {
  return {
    name,
    ignore_all_mods: false,
    exclude_all_mods: false,
    ignore_all_files: false,
    parents: "",
    use_if_module: "",
    use_if_cmd_arg: "",
    priorities: {},
    ignore_mods: [],
    include_mods: [],
    ignore_files: [],
    exclusive_mods: [],
  };
}

export function ModLoaderManagerView({
  isActive = true,
  gtaRootDir,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  onOpenFileInStudio,
  notify,
}: ModLoaderManagerViewProps) {
  const [state, setState] = useState<ModLoaderManagerState | null>(null);
  const [iniDraft, setIniDraft] = useState<ModLoaderIni | null>(null);
  const [globalDraft, setGlobalDraft] = useState<ModLoaderGlobalConfig | null>(null);
  const [iniDirty, setIniDirty] = useState(false);
  const [globalDirty, setGlobalDirty] = useState(false);
  const [loading, setLoading] = useState(false);
  const [savingIni, setSavingIni] = useState(false);
  const [savingGlobal, setSavingGlobal] = useState(false);
  const [installingMl, setInstallingMl] = useState(false);

  const [subTab, setSubTab] = useState<ManagerSubTab>("mods");
  const [selectedModName, setSelectedModName] = useState<string | null>(null);
  const [modSearch, setModSearch] = useState("");
  const [fileSearch, setFileSearch] = useState("");

  // Drag & Drop state
  const [draggedMod, setDraggedMod] = useState<string | null>(null);
  const [dragOverMod, setDragOverMod] = useState<string | null>(null);

  // Modals / inline inputs
  const [newFolderName, setNewFolderName] = useState("");
  const [showNewFolderInput, setShowNewFolderInput] = useState(false);
  const [renamingMod, setRenamingMod] = useState<{ oldName: string; value: string } | null>(
    null,
  );
  const [confirmDeleteMod, setConfirmDeleteMod] = useState<string | null>(null);
  const [newProfileName, setNewProfileName] = useState("");
  const [showNewProfileInput, setShowNewProfileInput] = useState(false);

  // Rule list inputs
  const [newIgnoreMod, setNewIgnoreMod] = useState("");
  const [newIgnoreFile, setNewIgnoreFile] = useState("");
  const [newIncludeMod, setNewIncludeMod] = useState("");
  const [newExclusiveMod, setNewExclusiveMod] = useState("");

  const loadState = useCallback(async () => {
    setLoading(true);
    try {
      const data = await modloaderApi.managerGetState();
      setState(data);
      setIniDraft(data.ini);
      setGlobalDraft(data.global_config);
      setIniDirty(false);
      setGlobalDirty(false);
      setSelectedModName((prev) => {
        if (prev && data.mods.some((m) => m.name === prev)) return prev;
        return data.mods[0]?.name ?? null;
      });
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoading(false);
    }
  }, [notify]);

  useEffect(() => {
    if (isActive) {
      loadState();
    }
  }, [isActive, gtaRootDir, loadState]);

  const activeProfile: ModLoaderProfile | null = useMemo(() => {
    if (!iniDraft) return null;
    return (
      iniDraft.profiles.find(
        (p) => p.name.toLowerCase() === iniDraft.active_profile.toLowerCase(),
      ) ??
      iniDraft.profiles[0] ??
      null
    );
  }, [iniDraft]);

  const updateActiveProfile = useCallback(
    (updater: (prof: ModLoaderProfile) => ModLoaderProfile) => {
      setIniDraft((prev) => {
        if (!prev) return prev;
        const targetName = prev.active_profile.toLowerCase();
        const nextProfiles = prev.profiles.map((p, idx) =>
          p.name.toLowerCase() === targetName ||
          (!prev.profiles.some((x) => x.name.toLowerCase() === targetName) && idx === 0)
            ? updater(p)
            : p,
        );
        return { ...prev, profiles: nextProfiles };
      });
      setIniDirty(true);
    },
    [],
  );

  // Mods sorted by effective priority descending in the current draft
  const sortedMods = useMemo(() => {
    if (!state || !iniDraft || !activeProfile) return [];
    const limit = Math.max(1, iniDraft.priority_limit);
    return [...state.mods].sort((a, b) => {
      const pa = lookupPriority(activeProfile, a.name, limit);
      const pb = lookupPriority(activeProfile, b.name, limit);
      if (pb !== pa) return pb - pa;
      return a.name.toLowerCase().localeCompare(b.name.toLowerCase());
    });
  }, [state, iniDraft, activeProfile]);

  const filteredMods = useMemo(() => {
    const q = modSearch.trim().toLowerCase();
    if (!q) return sortedMods;
    return sortedMods.filter(
      (m) =>
        m.name.toLowerCase().includes(q) ||
        m.files.some((f) => f.rel_path.toLowerCase().includes(q)),
    );
  }, [sortedMods, modSearch]);

  const selectedMod: ModFolder | null = useMemo(() => {
    if (!state || !selectedModName) return null;
    return state.mods.find((m) => m.name === selectedModName) ?? null;
  }, [state, selectedModName]);

  const filteredSelectedFiles = useMemo(() => {
    if (!selectedMod) return [];
    const q = fileSearch.trim().toLowerCase();
    if (!q) return selectedMod.files;
    return selectedMod.files.filter(
      (f) =>
        f.rel_path.toLowerCase().includes(q) || f.file_name.toLowerCase().includes(q),
    );
  }, [selectedMod, fileSearch]);

  // Conflict counts per mod (from backend state)
  const conflictCountByMod = useMemo(() => {
    const map = new Map<string, number>();
    if (!state) return map;
    for (const c of state.conflicts) {
      for (const p of c.providers) {
        const k = p.mod_name.toLowerCase();
        map.set(k, (map.get(k) ?? 0) + 1);
      }
    }
    return map;
  }, [state]);

  // Reorder mods visually (drag-and-drop OR arrow buttons) and assign clean descending priorities
  const reorderModVisual = useCallback(
    (sourceModName: string, targetModName: string) => {
      if (!iniDraft || !activeProfile || sourceModName === targetModName) return;
      const orderedNames = sortedMods.map((m) => m.name);
      const fromIdx = orderedNames.indexOf(sourceModName);
      const toIdx = orderedNames.indexOf(targetModName);
      if (fromIdx < 0 || toIdx < 0) return;

      orderedNames.splice(fromIdx, 1);
      orderedNames.splice(toIdx, 0, sourceModName);

      const limit = Math.max(1, iniDraft.priority_limit);
      const count = orderedNames.length;
      const nextPriorities: Record<string, number> = { ...activeProfile.priorities };

      // Distribute cleanly from `limit` down to `1` so the exact visual order is strictly preserved
      // (preserve `0` only if the user wasn't actively dragging that mod into a ranked slot)
      const activeRanked = orderedNames.filter((name) => {
        if (name === sourceModName) return true;
        return lookupPriority(activeProfile, name, limit) > 0;
      });
      const n = activeRanked.length;
      activeRanked.forEach((name, idx) => {
        let prio: number;
        if (n <= 1) {
          prio = Math.min(limit, 50);
        } else if (limit >= n) {
          const span = Math.max(1, limit - Math.max(1, Math.round(limit * 0.1)));
          const top = limit;
          prio = Math.max(1, Math.round(top - (idx * span) / (n - 1)));
          // Guarantee strict descending tie-breaker when span is tight
          if (idx > 0) {
            const prevName = activeRanked[idx - 1];
            const prevVal = nextPriorities[prevName] ?? top;
            if (prio >= prevVal) {
              prio = Math.max(1, prevVal - 1);
            }
          }
        } else {
          prio = Math.max(1, limit - Math.floor((idx * limit) / count));
        }
        for (const k of Object.keys(nextPriorities)) {
          if (k.toLowerCase() === name.toLowerCase()) delete nextPriorities[k];
        }
        nextPriorities[name] = prio;
      });

      updateActiveProfile((prof) => ({
        ...prof,
        priorities: nextPriorities,
      }));
    },
    [iniDraft, activeProfile, sortedMods, updateActiveProfile],
  );

  const handleMoveStep = (modName: string, delta: -1 | 1) => {
    const idx = sortedMods.findIndex((m) => m.name === modName);
    const targetIdx = idx + delta;
    if (idx < 0 || targetIdx < 0 || targetIdx >= sortedMods.length) return;
    reorderModVisual(modName, sortedMods[targetIdx].name);
  };

  const handleSetModPriority = (modName: string, prio: number) => {
    if (!iniDraft) return;
    const clamped = Math.max(0, Math.min(iniDraft.priority_limit, Math.round(prio)));
    updateActiveProfile((prof) => ({
      ...prof,
      priorities: setPriorityInMap(prof.priorities, modName, clamped),
    }));
  };

  const handleToggleIgnoreMod = (modName: string) => {
    updateActiveProfile((prof) => {
      const exists = prof.ignore_mods.some(
        (x) => x.toLowerCase() === modName.toLowerCase(),
      );
      return {
        ...prof,
        ignore_mods: exists
          ? prof.ignore_mods.filter((x) => x.toLowerCase() !== modName.toLowerCase())
          : [...prof.ignore_mods, modName],
      };
    });
  };

  const handleToggleIncludeMod = (modName: string) => {
    updateActiveProfile((prof) => {
      const exists = prof.include_mods.some(
        (x) => x.toLowerCase() === modName.toLowerCase(),
      );
      return {
        ...prof,
        include_mods: exists
          ? prof.include_mods.filter((x) => x.toLowerCase() !== modName.toLowerCase())
          : [...prof.include_mods, modName],
      };
    });
  };

  const handleToggleExclusiveMod = (modName: string) => {
    updateActiveProfile((prof) => {
      const exists = prof.exclusive_mods.some(
        (x) => x.toLowerCase() === modName.toLowerCase(),
      );
      return {
        ...prof,
        exclusive_mods: exists
          ? prof.exclusive_mods.filter((x) => x.toLowerCase() !== modName.toLowerCase())
          : [...prof.exclusive_mods, modName],
      };
    });
  };

  const handleSaveIni = async () => {
    if (!iniDraft) return;
    setSavingIni(true);
    try {
      const next = await modloaderApi.managerSaveIni(iniDraft);
      setState(next);
      setIniDraft(next.ini);
      setIniDirty(false);
      notify(
        "ok",
        `modloader.ini salvo! Perfil ativo: ${next.ini.active_profile} (${next.conflicts.length} conflito(s) detectado(s))`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingIni(false);
    }
  };

  const handleSaveGlobalConfig = async () => {
    if (!globalDraft) return;
    setSavingGlobal(true);
    try {
      const next = await modloaderApi.managerSaveGlobalConfig(globalDraft);
      setState(next);
      setGlobalDraft(next.global_config);
      setGlobalDirty(false);
      notify("ok", "Configurações globais salvas em modloader/.data/config.ini!");
    } catch (e) {
      notify("err", String(e));
    } finally {
      setSavingGlobal(false);
    }
  };

  const handleInstallModLoader = async () => {
    setInstallingMl(true);
    try {
      const res = await modloaderApi.installFromGithub();
      notify("ok", res.message);
      await loadState();
    } catch (e) {
      notify("err", String(e));
    } finally {
      setInstallingMl(false);
    }
  };

  const handleCreateFolder = async () => {
    const trimmed = newFolderName.trim();
    if (!trimmed) return;
    try {
      const next = await modloaderApi.managerCreateFolder(trimmed);
      setState(next);
      setIniDraft(next.ini);
      setSelectedModName(trimmed);
      setNewFolderName("");
      setShowNewFolderInput(false);
      notify("ok", `Pasta modloader/${trimmed} criada!`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleToggleDotPrefix = async (mod: ModFolder) => {
    const nextName = mod.disabled_by_dot_prefix
      ? mod.name.replace(/^\.\s+/, "")
      : `. ${mod.name}`;
    try {
      const next = await modloaderApi.managerRenameFolder(mod.name, nextName);
      setState(next);
      setIniDraft(next.ini);
      setIniDirty(false);
      setSelectedModName(nextName);
      notify(
        "ok",
        mod.disabled_by_dot_prefix
          ? `Mod reativado: ${nextName}`
          : `Mod desativado pelo prefixo ". ": ${nextName}`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleConfirmRename = async () => {
    if (!renamingMod) return;
    const target = renamingMod.value.trimEnd();
    if (!target || target === renamingMod.oldName) {
      setRenamingMod(null);
      return;
    }
    try {
      const next = await modloaderApi.managerRenameFolder(renamingMod.oldName, target);
      setState(next);
      setIniDraft(next.ini);
      setIniDirty(false);
      setSelectedModName(target);
      setRenamingMod(null);
      notify("ok", `Pasta renomeada para ${target}`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleDeleteFolder = async (name: string) => {
    try {
      const next = await modloaderApi.managerDeleteFolder(name);
      setState(next);
      setIniDraft(next.ini);
      setConfirmDeleteMod(null);
      if (selectedModName === name) {
        setSelectedModName(next.mods[0]?.name ?? null);
      }
      notify("ok", `Pasta modloader/${name} excluída.`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleCreateProfile = (duplicateActive: boolean) => {
    if (!iniDraft) return;
    const name = newProfileName.trim().replace(/[[\].\r\n]/g, "");
    if (!name) return;
    if (iniDraft.profiles.some((p) => p.name.toLowerCase() === name.toLowerCase())) {
      notify("err", `Já existe um perfil chamado '${name}'.`);
      return;
    }
    const created: ModLoaderProfile =
      duplicateActive && activeProfile
        ? {
            ...activeProfile,
            name,
            priorities: { ...activeProfile.priorities },
            ignore_mods: [...activeProfile.ignore_mods],
            include_mods: [...activeProfile.include_mods],
            ignore_files: [...activeProfile.ignore_files],
            exclusive_mods: [...activeProfile.exclusive_mods],
          }
        : createEmptyProfile(name);
    setIniDraft({
      ...iniDraft,
      active_profile: name,
      profiles: [...iniDraft.profiles, created],
    });
    setIniDirty(true);
    setNewProfileName("");
    setShowNewProfileInput(false);
    notify("ok", `Sessão/Perfil '${name}' criado (clique em Salvar modloader.ini para gravar).`);
  };

  const handleDeleteActiveProfile = () => {
    if (!iniDraft || !activeProfile || iniDraft.profiles.length <= 1) return;
    const remaining = iniDraft.profiles.filter(
      (p) => p.name.toLowerCase() !== activeProfile.name.toLowerCase(),
    );
    setIniDraft({
      ...iniDraft,
      active_profile: remaining[0].name,
      profiles: remaining,
    });
    setIniDirty(true);
    notify("ok", `Perfil '${activeProfile.name}' removido do rascunho.`);
  };

  const handlePromoteConflictMod = (modName: string, currentWinnerPrio: number) => {
    if (!iniDraft) return;
    const limit = Math.max(1, iniDraft.priority_limit);
    const desired = Math.min(limit, currentWinnerPrio + 5);
    handleSetModPriority(modName, desired);
    notify(
      "ok",
      `Prioridade de '${modName}' ajustada para ${desired}. Salve o modloader.ini para recalcular conflitos.`,
    );
  };

  const openModFile = (f: ModFileEntry) => {
    onOpenFileInStudio({
      label: f.file_name,
      file_path: f.abs_path,
      img_entry: null,
      kind: inferKindFromExt(f.ext, f.is_dir),
      exists: true,
    });
  };

  if (!gtaRootDir) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-3 bg-zinc-950 p-6 text-center">
        <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-emerald-500/40 bg-emerald-500/15 text-emerald-300">
          <Package className="h-6 w-6" />
        </div>
        <h2 className="text-base font-bold text-zinc-100">
          Gestor Completo do ModLoader
        </h2>
        <p className="max-w-md text-xs text-zinc-400">
          Selecione primeiro a <strong>Pasta do GTA</strong> no topo para visualizar
          todos os mods em <code>modloader/</code>, organizar prioridades via arrastar
          e soltar, editar sessões/perfis, <code>IgnoreMods</code>,{" "}
          <code>IgnoreFiles</code> e resolver conflitos.
        </p>
        <button
          disabled={loadingGtaFolder}
          onClick={onPickGlobalGtaFolder}
          className="mt-1 flex items-center gap-1.5 rounded-lg bg-emerald-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-emerald-400 disabled:opacity-40"
        >
          <FolderSearch className="h-4 w-4" />
          {loadingGtaFolder ? "Indexando..." : "Selecionar Pasta do GTA"}
        </button>
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950 text-zinc-100">
      {/* Top Status & Profile Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/75 px-4 py-2.5">
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-emerald-500/40 bg-emerald-500/15 text-emerald-300">
            <Package className="h-4 w-4" />
          </div>
          <div>
            <div className="flex flex-wrap items-center gap-2 text-sm font-bold text-zinc-100">
              Gestão do ModLoader
              {state?.modloader_installed ? (
                <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-300">
                  <ShieldCheck className="h-3 w-3" />
                  modloader.asi ativo
                </span>
              ) : (
                <span className="inline-flex items-center gap-1 rounded-full border border-amber-500/40 bg-amber-500/15 px-2 py-0.5 text-[10px] font-semibold text-amber-300">
                  <ShieldAlert className="h-3 w-3" />
                  modloader.asi não encontrado
                </span>
              )}
              {state && !state.asi_loader_detected && (
                <span
                  title="Nenhum ASI Loader comum (vorbisHooked.dll, dinput8.dll, etc.) foi detectado na raiz do jogo"
                  className="rounded-full border border-zinc-700 bg-zinc-800 px-2 py-0.5 text-[10px] text-zinc-400"
                >
                  ASI Loader não detectado
                </span>
              )}
            </div>
            <div className="font-mono text-[10px] text-zinc-400">
              {state?.modloader_dir ?? `${gtaRootDir}\\modloader`} ·{" "}
              {state?.mods.length ?? 0} pasta(s) de mod
            </div>
          </div>
        </div>

        {/* Profile / Session Switcher + Save INI */}
        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          {state && !state.modloader_installed && (
            <button
              disabled={installingMl}
              onClick={handleInstallModLoader}
              className="flex items-center gap-1 rounded-md bg-emerald-500 px-2.5 py-1.5 font-semibold text-zinc-950 hover:bg-emerald-400 disabled:opacity-40"
            >
              {installingMl ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Download className="h-3.5 w-3.5" />
              )}
              {installingMl ? "Instalando..." : "Instalar ModLoader (GitHub)"}
            </button>
          )}

          {iniDraft && (
            <div className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1">
              <span className="text-[10px] text-zinc-400">Sessão:</span>
              <select
                value={iniDraft.active_profile}
                onChange={(e) => {
                  setIniDraft({ ...iniDraft, active_profile: e.target.value });
                  setIniDirty(true);
                }}
                className="bg-transparent font-mono text-xs font-semibold text-emerald-300 outline-none"
              >
                {iniDraft.profiles.map((p) => (
                  <option key={p.name} value={p.name} className="bg-zinc-900 text-zinc-100">
                    {p.name}
                  </option>
                ))}
              </select>
              <button
                onClick={() => setShowNewProfileInput((v) => !v)}
                title="Criar ou duplicar sessão/perfil"
                className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-emerald-300"
              >
                <Plus className="h-3.5 w-3.5" />
              </button>
              {iniDraft.profiles.length > 1 && (
                <button
                  onClick={handleDeleteActiveProfile}
                  title={`Excluir perfil '${iniDraft.active_profile}'`}
                  className="rounded p-0.5 text-zinc-500 hover:bg-rose-500/20 hover:text-rose-300"
                >
                  <Trash2 className="h-3 w-3" />
                </button>
              )}
            </div>
          )}

          {iniDraft && (
            <div
              title="PriorityLimit em [Folder.Config] (valor máximo permitido de prioridade)"
              className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1"
            >
              <span className="text-[10px] text-zinc-400">Limite:</span>
              <input
                type="number"
                min={1}
                max={1000}
                value={iniDraft.priority_limit}
                onChange={(e) => {
                  const n = Math.max(1, Math.min(1000, parseInt(e.target.value, 10) || 100));
                  setIniDraft({ ...iniDraft, priority_limit: n });
                  setIniDirty(true);
                }}
                className="w-12 bg-transparent text-right font-mono text-xs text-amber-300 outline-none"
              />
            </div>
          )}

          <button
            disabled={!iniDraft || savingIni}
            onClick={handleSaveIni}
            className={`flex items-center gap-1 rounded-md px-3 py-1.5 font-semibold transition disabled:opacity-40 ${
              iniDirty
                ? "bg-amber-500 text-zinc-950 hover:bg-amber-400"
                : "border border-emerald-500/40 bg-emerald-500/15 text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
            }`}
          >
            <Save className="h-3.5 w-3.5" />
            {savingIni
              ? "Salvando..."
              : `Salvar modloader.ini${iniDirty ? " *" : ""}`}
          </button>

          <button
            onClick={() =>
              state?.modloader_dir &&
              historyApi
                .revealInExplorer(state.modloader_dir)
                .catch((e) => notify("err", String(e)))
            }
            title="Abrir pasta modloader/ no Windows Explorer"
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2 py-1.5 text-zinc-200 hover:bg-zinc-800"
          >
            <FolderOpen className="h-3.5 w-3.5" />
          </button>

          <button
            onClick={loadState}
            disabled={loading}
            title="Reescanear pasta modloader/ e recarregar modloader.ini"
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2 py-1.5 text-zinc-200 hover:bg-zinc-800 disabled:opacity-40"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      {/* Inline New Profile Creation Bar */}
      {showNewProfileInput && (
        <div className="flex flex-wrap items-center gap-2 border-b border-emerald-500/30 bg-emerald-950/30 px-4 py-2 text-xs">
          <span className="font-semibold text-emerald-200">Nova Sessão / Perfil:</span>
          <input
            value={newProfileName}
            onChange={(e) => setNewProfileName(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleCreateProfile(false)}
            placeholder="Ex.: SAMP, GraficosHD, Teste..."
            className="w-56 rounded border border-emerald-500/40 bg-zinc-950 px-2.5 py-1 font-mono text-xs text-zinc-100 outline-none focus:border-emerald-400"
          />
          <button
            onClick={() => handleCreateProfile(false)}
            className="rounded bg-emerald-500 px-2.5 py-1 font-semibold text-zinc-950 hover:bg-emerald-400"
          >
            Criar Limpa
          </button>
          <button
            onClick={() => handleCreateProfile(true)}
            className="flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1 font-medium text-emerald-200 hover:bg-emerald-500/25"
          >
            <Copy className="h-3 w-3" />
            Duplicar '{activeProfile?.name}'
          </button>
          <button
            onClick={() => setShowNewProfileInput(false)}
            className="rounded p-1 text-zinc-400 hover:text-zinc-200"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Sub-Navigation Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/40 px-4 py-1.5 text-xs">
        <div className="flex items-center gap-1">
          {(
            [
              ["mods", "Pastas & Prioridades (Arrastar)", Sliders, state?.mods.length ?? 0],
              [
                "rules",
                "Sessões, IgnoreMods & Regras",
                FileCode2,
                (activeProfile?.ignore_mods.length ?? 0) +
                  (activeProfile?.ignore_files.length ?? 0),
              ],
              ["conflicts", "Conflitos", AlertTriangle, state?.conflicts.length ?? 0],
              ["config", "Config Global & Logs", Settings, null],
            ] as const
          ).map(([id, label, Icon, badge]) => (
            <button
              key={id}
              onClick={() => setSubTab(id)}
              className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium transition ${
                subTab === id
                  ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/35"
                  : "text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200 border border-transparent"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {label}
              {badge !== null && (
                <span
                  className={`rounded-full px-1.5 py-0.2 font-mono text-[10px] ${
                    id === "conflicts" && badge > 0
                      ? "bg-amber-500/25 text-amber-300"
                      : "bg-zinc-800 text-zinc-300"
                  }`}
                >
                  {badge}
                </span>
              )}
            </button>
          ))}
        </div>

        {subTab === "mods" && (
          <div className="flex items-center gap-2">
            {showNewFolderInput ? (
              <div className="flex items-center gap-1">
                <input
                  value={newFolderName}
                  onChange={(e) => setNewFolderName(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && handleCreateFolder()}
                  placeholder="Nome da pasta do mod..."
                  autoFocus
                  className="w-48 rounded border border-emerald-500/40 bg-zinc-950 px-2 py-1 font-mono text-xs text-zinc-100 outline-none"
                />
                <button
                  onClick={handleCreateFolder}
                  className="rounded bg-emerald-500 px-2 py-1 font-semibold text-zinc-950 hover:bg-emerald-400"
                >
                  Criar
                </button>
                <button
                  onClick={() => setShowNewFolderInput(false)}
                  className="rounded p-1 text-zinc-400 hover:text-zinc-200"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            ) : (
              <button
                onClick={() => setShowNewFolderInput(true)}
                className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-zinc-200 hover:border-emerald-500/40 hover:text-emerald-300"
              >
                <FolderPlus className="h-3.5 w-3.5" />
                Nova Pasta de Mod
              </button>
            )}
            <div className="relative w-56">
              <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
              <input
                value={modSearch}
                onChange={(e) => setModSearch(e.target.value)}
                placeholder="Filtrar pastas ou arquivos..."
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-emerald-500"
              />
            </div>
          </div>
        )}
      </div>

      {/* TAB 1: MOD FOLDERS & DRAG-AND-DROP PRIORITIES */}
      {subTab === "mods" && iniDraft && activeProfile && (
        <div className="flex min-h-0 flex-1 overflow-hidden">
          {/* Left/Center: Draggable Priority List */}
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden border-r border-zinc-800">
            <div className="flex items-center justify-between border-b border-zinc-800/80 bg-zinc-900/25 px-4 py-1.5 text-[11px] text-zinc-400">
              <span>
                <strong className="text-emerald-300">Arraste e solte</strong> os diretórios
                para ordenar: <strong>topo = maior prioridade</strong> (vence conflitos),{" "}
                <strong>0 = ignorado</strong>, padrão = 50.
              </span>
              {activeProfile.ignore_all_mods && (
                <span className="rounded bg-rose-500/20 px-2 py-0.5 font-semibold text-rose-300">
                  IgnoreAllMods ATIVO nesta sessão
                </span>
              )}
              {activeProfile.exclude_all_mods && (
                <span className="rounded bg-amber-500/20 px-2 py-0.5 font-semibold text-amber-300">
                  ExcludeAllMods ATIVO (só carrega IncludeMods)
                </span>
              )}
            </div>

            <div className="min-h-0 flex-1 overflow-y-auto p-3 space-y-1.5">
              {filteredMods.length === 0 ? (
                <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-zinc-500">
                  <Package className="h-10 w-10 text-zinc-700" />
                  <div className="text-sm font-semibold text-zinc-300">
                    {state?.mods.length === 0
                      ? "Nenhuma pasta de mod dentro de modloader/"
                      : "Nenhuma pasta corresponde à busca"}
                  </div>
                  <p className="max-w-sm text-xs text-zinc-500">
                    Crie uma nova pasta acima ou salve qualquer arquivo pelo botão{" "}
                    <strong className="text-emerald-300">Salvar no ModLoader</strong> em
                    qualquer tela do GTA Studio.
                  </p>
                </div>
              ) : (
                filteredMods.map((mod, idx) => {
                  const limit = Math.max(1, iniDraft.priority_limit);
                  const prio = lookupPriority(activeProfile, mod.name, limit);
                  const level = getPriorityLevel(prio, limit);
                  const isIgnoredByIni = activeProfile.ignore_mods.some((pat) =>
                    wildcardMatchCi(pat, mod.name),
                  );
                  const isIncluded = activeProfile.include_mods.some((pat) =>
                    wildcardMatchCi(pat, mod.name),
                  );
                  const isExclusive = activeProfile.exclusive_mods.some((pat) =>
                    wildcardMatchCi(pat, mod.name),
                  );
                  const isDisabled =
                    mod.disabled_by_dot_prefix ||
                    isIgnoredByIni ||
                    prio === 0 ||
                    activeProfile.ignore_all_mods ||
                    (activeProfile.exclude_all_mods && !isIncluded);
                  const isSelected = selectedModName === mod.name;
                  const conflictsCount = conflictCountByMod.get(mod.name.toLowerCase()) ?? 0;

                  return (
                    <div
                      key={mod.name}
                      draggable={!modSearch.trim()}
                      onDragStart={(e) => {
                        setDraggedMod(mod.name);
                        e.dataTransfer.effectAllowed = "move";
                        e.dataTransfer.setData("text/plain", mod.name);
                      }}
                      onDragOver={(e) => {
                        e.preventDefault();
                        if (draggedMod && draggedMod !== mod.name) {
                          setDragOverMod(mod.name);
                        }
                      }}
                      onDragLeave={() => {
                        if (dragOverMod === mod.name) setDragOverMod(null);
                      }}
                      onDrop={(e) => {
                        e.preventDefault();
                        const src = draggedMod || e.dataTransfer.getData("text/plain");
                        if (src && src !== mod.name) {
                          reorderModVisual(src, mod.name);
                        }
                        setDraggedMod(null);
                        setDragOverMod(null);
                      }}
                      onDragEnd={() => {
                        setDraggedMod(null);
                        setDragOverMod(null);
                      }}
                      onClick={() => setSelectedModName(mod.name)}
                      className={`group flex flex-wrap items-center justify-between gap-2 rounded-xl border px-3 py-2 transition ${
                        dragOverMod === mod.name
                          ? "border-emerald-400 bg-emerald-500/15 ring-2 ring-emerald-400/50"
                          : isSelected
                            ? "border-amber-500/55 bg-zinc-900"
                            : "border-zinc-800/90 bg-zinc-900/45 hover:border-zinc-700"
                      } ${isDisabled ? "opacity-65" : ""}`}
                    >
                      {/* Left: Drag Handle + Rank + Name + Badges */}
                      <div className="flex min-w-0 flex-1 items-center gap-2">
                        <div
                          title={
                            modSearch.trim()
                              ? "Limpe a busca para arrastar e reordenar"
                              : "Arraste para cima ou para baixo para mudar a prioridade"
                          }
                          className={`flex shrink-0 items-center gap-1 ${
                            modSearch.trim()
                              ? "cursor-not-allowed text-zinc-700"
                              : "cursor-grab text-zinc-500 hover:text-emerald-300 active:cursor-grabbing"
                          }`}
                        >
                          <GripVertical className="h-4 w-4" />
                          <span className="w-5 text-center font-mono text-[10px] text-zinc-500">
                            #{idx + 1}
                          </span>
                        </div>

                        <div className="flex shrink-0 flex-col gap-0.5">
                          <button
                            disabled={idx === 0}
                            onClick={(e) => {
                              e.stopPropagation();
                              handleMoveStep(mod.name, -1);
                            }}
                            title="Subir prioridade (1 posição)"
                            className="rounded p-0.5 text-zinc-500 hover:bg-zinc-800 hover:text-emerald-300 disabled:opacity-20"
                          >
                            <ArrowUp className="h-3 w-3" />
                          </button>
                          <button
                            disabled={idx === filteredMods.length - 1}
                            onClick={(e) => {
                              e.stopPropagation();
                              handleMoveStep(mod.name, 1);
                            }}
                            title="Descer prioridade (1 posição)"
                            className="rounded p-0.5 text-zinc-500 hover:bg-zinc-800 hover:text-amber-300 disabled:opacity-20"
                          >
                            <ArrowDown className="h-3 w-3" />
                          </button>
                        </div>

                        <Folder
                          className={`h-4 w-4 shrink-0 ${
                            isDisabled
                              ? "text-zinc-600"
                              : mod.name.toLowerCase() === "gta-studio"
                                ? "text-emerald-400"
                                : "text-amber-400"
                          }`}
                        />

                        <div className="min-w-0 flex-1">
                          {renamingMod?.oldName === mod.name ? (
                            <div
                              className="flex items-center gap-1"
                              onClick={(e) => e.stopPropagation()}
                            >
                              <input
                                value={renamingMod.value}
                                onChange={(e) =>
                                  setRenamingMod({
                                    ...renamingMod,
                                    value: e.target.value,
                                  })
                                }
                                onKeyDown={(e) => {
                                  if (e.key === "Enter") handleConfirmRename();
                                  if (e.key === "Escape") setRenamingMod(null);
                                }}
                                autoFocus
                                className="w-48 rounded border border-amber-500 bg-zinc-950 px-1.5 py-0.5 font-mono text-xs text-zinc-100 outline-none"
                              />
                              <button
                                onClick={handleConfirmRename}
                                className="rounded bg-amber-500 px-2 py-0.5 text-[10px] font-bold text-zinc-950"
                              >
                                OK
                              </button>
                              <button
                                onClick={() => setRenamingMod(null)}
                                className="rounded p-0.5 text-zinc-400"
                              >
                                <X className="h-3 w-3" />
                              </button>
                            </div>
                          ) : (
                            <div className="flex flex-wrap items-center gap-1.5">
                              <span className="truncate font-mono text-xs font-bold text-zinc-100">
                                {mod.name}
                              </span>
                              {mod.name.toLowerCase() === "gta-studio" && (
                                <span className="rounded border border-emerald-500/40 bg-emerald-500/15 px-1.5 py-0.2 text-[9px] font-semibold text-emerald-300">
                                  GTA Studio
                                </span>
                              )}
                              {mod.disabled_by_dot_prefix && (
                                <span className="rounded border border-zinc-700 bg-zinc-800 px-1.5 py-0.2 text-[9px] font-semibold text-zinc-400">
                                  Desativado (. )
                                </span>
                              )}
                              {isIgnoredByIni && (
                                <span className="rounded border border-rose-500/40 bg-rose-500/15 px-1.5 py-0.2 text-[9px] font-semibold text-rose-300">
                                  IgnoreMods
                                </span>
                              )}
                              {isExclusive && (
                                <span className="rounded border border-violet-500/40 bg-violet-500/15 px-1.5 py-0.2 text-[9px] font-semibold text-violet-300">
                                  Exclusivo
                                </span>
                              )}
                              {activeProfile.exclude_all_mods && isIncluded && (
                                <span className="rounded border border-sky-500/40 bg-sky-500/15 px-1.5 py-0.2 text-[9px] font-semibold text-sky-300">
                                  IncludeMods
                                </span>
                              )}
                              {conflictsCount > 0 && (
                                <button
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    setSubTab("conflicts");
                                  }}
                                  title={`${conflictsCount} arquivo(s) em conflito com outros mods — clique para ver`}
                                  className="inline-flex items-center gap-0.5 rounded border border-amber-500/40 bg-amber-500/15 px-1.5 py-0.2 text-[9px] font-semibold text-amber-300 hover:bg-amber-500/25"
                                >
                                  <AlertTriangle className="h-2.5 w-2.5" />
                                  {conflictsCount} conflito(s)
                                </button>
                              )}
                              {mod.has_non_ascii_warning && (
                                <span
                                  title="Aviso MixMods: pastas com acentos/caracteres não-ASCII (russo, chinês, etc.) podem bugar no ModLoader. Renomeie para letras normais."
                                  className="rounded border border-rose-500/40 bg-rose-500/15 px-1.5 py-0.2 text-[9px] text-rose-300"
                                >
                                  Nome não-ASCII!
                                </span>
                              )}
                              {mod.has_txd_folder_warning && (
                                <span
                                  title="Aviso MixMods: subpasta chamada 'txd/' detectada! O ModLoader trata pastas chamadas 'txd' como sprites de models/txd/ — nunca coloque TXDs de modelos (gta3.img) lá dentro."
                                  className="rounded border border-amber-500/40 bg-amber-500/15 px-1.5 py-0.2 text-[9px] text-amber-300"
                                >
                                  Pasta txd/ (Sprites?)
                                </span>
                              )}
                            </div>
                          )}
                          <div className="mt-0.5 font-mono text-[10px] text-zinc-500">
                            {mod.file_count} arquivo(s) · {formatBytes(mod.total_bytes)}
                          </div>
                        </div>
                      </div>

                      {/* Right: Priority Level Select + Exact Numeric Input + Quick Actions */}
                      <div
                        className="flex flex-wrap items-center gap-1.5"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <select
                          value={level.key}
                          onChange={(e) =>
                            handleSetModPriority(
                              mod.name,
                              levelPresetToNumber(e.target.value, limit),
                            )
                          }
                          title="Escolher nível de prioridade do mod"
                          className={`rounded-md border px-2 py-1 text-[11px] font-semibold outline-none ${level.color}`}
                        >
                          <option value="critical" className="bg-zinc-900 text-zinc-100">
                            Crítico ({limit})
                          </option>
                          <option value="very_high" className="bg-zinc-900 text-zinc-100">
                            Muito Alta ({Math.round(limit * 0.85)})
                          </option>
                          <option value="high" className="bg-zinc-900 text-zinc-100">
                            Alta ({Math.round(limit * 0.7)})
                          </option>
                          <option value="normal" className="bg-zinc-900 text-zinc-100">
                            Normal ({Math.min(limit, 50)})
                          </option>
                          <option value="low" className="bg-zinc-900 text-zinc-100">
                            Baixa ({Math.round(limit * 0.3)})
                          </option>
                          <option value="min" className="bg-zinc-900 text-zinc-100">
                            Mínima ({Math.max(1, Math.round(limit * 0.1))})
                          </option>
                          <option value="ignore" className="bg-zinc-900 text-zinc-100">
                            Ignorar (0)
                          </option>
                        </select>

                        <input
                          type="number"
                          min={0}
                          max={limit}
                          value={prio}
                          onChange={(e) =>
                            handleSetModPriority(
                              mod.name,
                              parseInt(e.target.value, 10) || 0,
                            )
                          }
                          title={`Número exato de prioridade (0 = ignorar, 1..${limit})`}
                          className="w-14 rounded-md border border-zinc-700 bg-zinc-950 px-1.5 py-1 text-center font-mono text-xs font-bold text-amber-300 outline-none focus:border-amber-500"
                        />

                        {/* Toggle IgnoreMods in INI */}
                        <button
                          onClick={() => handleToggleIgnoreMod(mod.name)}
                          title={
                            isIgnoredByIni
                              ? "Remover de IgnoreMods (reativar nesta sessão)"
                              : "Adicionar em IgnoreMods (ignorar nesta sessão)"
                          }
                          className={`rounded-md border p-1.5 transition ${
                            isIgnoredByIni
                              ? "border-rose-500/40 bg-rose-500/20 text-rose-300"
                              : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                          }`}
                        >
                          {isIgnoredByIni ? (
                            <EyeOff className="h-3.5 w-3.5" />
                          ) : (
                            <Eye className="h-3.5 w-3.5" />
                          )}
                        </button>

                        {/* Toggle MixMods ". " prefix */}
                        <button
                          onClick={() => handleToggleDotPrefix(mod)}
                          title={
                            mod.disabled_by_dot_prefix
                              ? "Remover prefixo '. ' da pasta para reativar globalmente"
                              : "Adicionar prefixo '. ' na pasta (truque rápido MixMods para desativar)"
                          }
                          className={`rounded-md border px-1.5 py-1 font-mono text-[10px] font-bold transition ${
                            mod.disabled_by_dot_prefix
                              ? "border-amber-500/40 bg-amber-500/20 text-amber-300"
                              : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                          }`}
                        >
                          .
                        </button>

                        {activeProfile.exclude_all_mods && (
                          <button
                            onClick={() => handleToggleIncludeMod(mod.name)}
                            title="Alternar em IncludeMods (carregar mesmo com ExcludeAllMods ativo)"
                            className={`rounded-md border px-1.5 py-1 text-[10px] font-semibold ${
                              isIncluded
                                ? "border-sky-500/40 bg-sky-500/20 text-sky-300"
                                : "border-zinc-800 bg-zinc-950 text-zinc-500"
                            }`}
                          >
                            Inc
                          </button>
                        )}

                        <button
                          onClick={() => handleToggleExclusiveMod(mod.name)}
                          title="Marcar/desmarcar como mod exclusivo desta sessão (ExclusiveMods)"
                          className={`rounded-md border px-1.5 py-1 text-[10px] font-semibold ${
                            isExclusive
                              ? "border-violet-500/40 bg-violet-500/20 text-violet-300"
                              : "border-zinc-800 bg-zinc-950 text-zinc-500 hover:text-zinc-200"
                          }`}
                        >
                          Exc
                        </button>

                        <button
                          onClick={() =>
                            setRenamingMod({ oldName: mod.name, value: mod.name })
                          }
                          title="Renomear pasta"
                          className="rounded-md border border-zinc-800 bg-zinc-950 p-1.5 text-zinc-400 hover:text-zinc-200"
                        >
                          <Pencil className="h-3 w-3" />
                        </button>

                        <button
                          onClick={() =>
                            historyApi
                              .revealInExplorer(mod.abs_path)
                              .catch((e) => notify("err", String(e)))
                          }
                          title="Abrir pasta no Windows Explorer"
                          className="rounded-md border border-zinc-800 bg-zinc-950 p-1.5 text-zinc-400 hover:text-zinc-200"
                        >
                          <FolderOpen className="h-3 w-3" />
                        </button>

                        {confirmDeleteMod === mod.name ? (
                          <div className="flex items-center gap-1 rounded border border-rose-500/50 bg-rose-950/60 px-1.5 py-0.5">
                            <button
                              onClick={() => handleDeleteFolder(mod.name)}
                              className="text-[10px] font-bold text-rose-300 hover:text-rose-200"
                            >
                              Excluir?
                            </button>
                            <button
                              onClick={() => setConfirmDeleteMod(null)}
                              className="text-zinc-400 hover:text-zinc-200"
                            >
                              <X className="h-3 w-3" />
                            </button>
                          </div>
                        ) : (
                          <button
                            onClick={() => setConfirmDeleteMod(mod.name)}
                            title="Excluir pasta do ModLoader"
                            className="rounded-md border border-zinc-800 bg-zinc-950 p-1.5 text-zinc-500 hover:border-rose-500/40 hover:text-rose-300"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>

          {/* Right Pane: Selected Mod Directory Tree & Files */}
          <aside className="flex w-96 shrink-0 flex-col bg-zinc-950">
            <div className="border-b border-zinc-800 bg-zinc-900/40 px-3 py-2">
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="truncate font-mono text-xs font-bold text-amber-300">
                    {selectedMod ? selectedMod.name : "Selecione uma pasta de mod"}
                  </div>
                  {selectedMod && (
                    <div className="font-mono text-[10px] text-zinc-400">
                      {selectedMod.file_count} arquivo(s) ·{" "}
                      {formatBytes(selectedMod.total_bytes)}
                    </div>
                  )}
                </div>
                {selectedMod && (
                  <button
                    onClick={() =>
                      historyApi
                        .revealInExplorer(selectedMod.abs_path)
                        .catch((e) => notify("err", String(e)))
                    }
                    className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2 py-1 text-[10px] text-zinc-200 hover:bg-zinc-800"
                  >
                    <FolderOpen className="h-3 w-3" />
                    Explorer
                  </button>
                )}
              </div>

              {selectedMod && (
                <div className="relative mt-2">
                  <Search className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-zinc-500" />
                  <input
                    value={fileSearch}
                    onChange={(e) => setFileSearch(e.target.value)}
                    placeholder="Buscar arquivo dentro deste mod..."
                    className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-6 pr-2 text-[11px] text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500"
                  />
                </div>
              )}
            </div>

            <div className="min-h-0 flex-1 overflow-y-auto p-2 text-xs">
              {!selectedMod ? (
                <div className="flex h-full items-center justify-center text-zinc-600">
                  Clique em qualquer pasta à esquerda para ver todos os arquivos.
                </div>
              ) : filteredSelectedFiles.length === 0 ? (
                <div className="p-4 text-center text-zinc-500">
                  Pasta vazia (ou nenhum arquivo corresponde à busca).
                </div>
              ) : (
                <div className="space-y-0.5">
                  {filteredSelectedFiles.map((f) => {
                    const depth = f.rel_path.split("/").length - 1;
                    return (
                      <div
                        key={f.rel_path}
                        style={{ paddingLeft: `${depth * 12 + 6}px` }}
                        className="group flex items-center justify-between gap-1.5 rounded px-1.5 py-1 hover:bg-zinc-900"
                      >
                        <button
                          onClick={() => openModFile(f)}
                          title={
                            f.is_dir
                              ? `Abrir pasta ${f.rel_path}`
                              : `Abrir ${f.rel_path} no GTA Studio`
                          }
                          className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
                        >
                          {f.is_dir ? (
                            <Folder className="h-3.5 w-3.5 shrink-0 text-amber-400/80" />
                          ) : (
                            <FileText className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                          )}
                          <span
                            className={`truncate font-mono text-[11px] ${
                              f.is_dir
                                ? "font-semibold text-zinc-300"
                                : "text-zinc-200 group-hover:text-amber-300"
                            }`}
                          >
                            {f.file_name}
                          </span>
                        </button>
                        {!f.is_dir && (
                          <div className="flex shrink-0 items-center gap-1">
                            <span className="font-mono text-[9px] text-zinc-500">
                              {formatBytes(f.size_bytes)}
                            </span>
                            <button
                              onClick={() =>
                                historyApi
                                  .revealInExplorer(f.abs_path)
                                  .catch((e) => notify("err", String(e)))
                              }
                              title="Mostrar no Explorer"
                              className="opacity-0 rounded p-0.5 text-zinc-400 hover:text-zinc-100 group-hover:opacity-100"
                            >
                              <ExternalLink className="h-3 w-3" />
                            </button>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </aside>
        </div>
      )}

      {/* TAB 2: PROFILES, SESSIONS, IGNOREMODS, IGNOREFILES, INCLUDEMODS, EXCLUSIVEMODS */}
      {subTab === "rules" && iniDraft && activeProfile && (
        <div className="min-h-0 flex-1 overflow-y-auto p-4">
          <div className="mx-auto max-w-6xl space-y-4">
            {/* Profile Session Config */}
            <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
              <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-sm font-bold text-emerald-300">
                    Configurações da Sessão: [Profiles.{activeProfile.name}.Config]
                  </h3>
                  <p className="text-[11px] text-zinc-400">
                    Controle regras globais, herança entre perfis e ativação automática
                    por DLL ou argumento.
                  </p>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
                <label className="flex items-start gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-xs">
                  <input
                    type="checkbox"
                    checked={activeProfile.ignore_all_mods}
                    onChange={(e) =>
                      updateActiveProfile((p) => ({
                        ...p,
                        ignore_all_mods: e.target.checked,
                      }))
                    }
                    className="mt-0.5 accent-emerald-500"
                  />
                  <div>
                    <div className="font-mono font-semibold text-zinc-100">
                      IgnoreAllMods
                    </div>
                    <div className="text-[11px] text-zinc-400">
                      Ignora todos os mods (desativa o carregamento nesta sessão).
                    </div>
                  </div>
                </label>

                <label className="flex items-start gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-xs">
                  <input
                    type="checkbox"
                    checked={activeProfile.exclude_all_mods}
                    onChange={(e) =>
                      updateActiveProfile((p) => ({
                        ...p,
                        exclude_all_mods: e.target.checked,
                      }))
                    }
                    className="mt-0.5 accent-emerald-500"
                  />
                  <div>
                    <div className="font-mono font-semibold text-zinc-100">
                      ExcludeAllMods
                    </div>
                    <div className="text-[11px] text-zinc-400">
                      Bloqueia todos os mods EXCETO os listados em{" "}
                      <code>IncludeMods</code> (ideal para perfil SAMP/limpo).
                    </div>
                  </div>
                </label>

                <label className="flex items-start gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950 p-3 text-xs">
                  <input
                    type="checkbox"
                    checked={activeProfile.ignore_all_files}
                    onChange={(e) =>
                      updateActiveProfile((p) => ({
                        ...p,
                        ignore_all_files: e.target.checked,
                      }))
                    }
                    className="mt-0.5 accent-emerald-500"
                  />
                  <div>
                    <div className="font-mono font-semibold text-zinc-100">
                      IgnoreAllFiles
                    </div>
                    <div className="text-[11px] text-zinc-400">
                      Ignora todos os arquivos carregados pelo perfil.
                    </div>
                  </div>
                </label>
              </div>

              <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-3 text-xs">
                <div>
                  <label className="font-mono text-[11px] text-zinc-400">
                    Parents (Herdar configurações de outro perfil)
                  </label>
                  <input
                    value={activeProfile.parents}
                    onChange={(e) =>
                      updateActiveProfile((p) => ({ ...p, parents: e.target.value }))
                    }
                    placeholder="Ex.: Default"
                    className="mt-1 w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-emerald-500"
                  />
                </div>
                <div>
                  <label className="font-mono text-[11px] text-zinc-400">
                    UseIfModule (Ativar sessão se módulo/DLL existir)
                  </label>
                  <input
                    value={activeProfile.use_if_module}
                    onChange={(e) =>
                      updateActiveProfile((p) => ({
                        ...p,
                        use_if_module: e.target.value,
                      }))
                    }
                    placeholder="Ex.: samp.dll"
                    className="mt-1 w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-emerald-500"
                  />
                </div>
                <div>
                  <label className="font-mono text-[11px] text-zinc-400">
                    UseIfCmdArg (Ativar sessão por argumento CLI)
                  </label>
                  <input
                    value={activeProfile.use_if_cmd_arg}
                    onChange={(e) =>
                      updateActiveProfile((p) => ({
                        ...p,
                        use_if_cmd_arg: e.target.value,
                      }))
                    }
                    placeholder="Ex.: -modprofile"
                    className="mt-1 w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-emerald-500"
                  />
                </div>
              </div>
            </div>

            {/* 4 Rule Cards: IgnoreMods, IgnoreFiles, IncludeMods, ExclusiveMods */}
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              <RuleListCard
                title={`[Profiles.${activeProfile.name}.IgnoreMods]`}
                subtitle="Pastas de mods ou wildcards (ex.: PackCarros*) que serão ignorados nesta sessão."
                accentClass="text-rose-300"
                items={activeProfile.ignore_mods}
                inputValue={newIgnoreMod}
                placeholder="Nome da pasta ou wildcard..."
                suggestions={state?.mods.map((m) => m.name) ?? []}
                onInputChange={setNewIgnoreMod}
                onAdd={(val) => {
                  const t = val.trim();
                  if (!t) return;
                  updateActiveProfile((p) =>
                    p.ignore_mods.some((x) => x.toLowerCase() === t.toLowerCase())
                      ? p
                      : { ...p, ignore_mods: [...p.ignore_mods, t] },
                  );
                  setNewIgnoreMod("");
                }}
                onRemove={(item) =>
                  updateActiveProfile((p) => ({
                    ...p,
                    ignore_mods: p.ignore_mods.filter((x) => x !== item),
                  }))
                }
              />

              <RuleListCard
                title={`[Profiles.${activeProfile.name}.IgnoreFiles]`}
                subtitle="Arquivos específicos ou wildcards ignorados em qualquer mod (ex.: cheetah.dff, *.bak, mod/*.txd)."
                accentClass="text-amber-300"
                items={activeProfile.ignore_files}
                inputValue={newIgnoreFile}
                placeholder="Ex.: cheetah.dff ou *.bak..."
                suggestions={[]}
                onInputChange={setNewIgnoreFile}
                onAdd={(val) => {
                  const t = val.trim();
                  if (!t) return;
                  updateActiveProfile((p) =>
                    p.ignore_files.some((x) => x.toLowerCase() === t.toLowerCase())
                      ? p
                      : { ...p, ignore_files: [...p.ignore_files, t] },
                  );
                  setNewIgnoreFile("");
                }}
                onRemove={(item) =>
                  updateActiveProfile((p) => ({
                    ...p,
                    ignore_files: p.ignore_files.filter((x) => x !== item),
                  }))
                }
              />

              <RuleListCard
                title={`[Profiles.${activeProfile.name}.IncludeMods]`}
                subtitle="Lista branca: quando ExcludeAllMods está ativo, SOMENTE estes mods são carregados."
                accentClass="text-sky-300"
                items={activeProfile.include_mods}
                inputValue={newIncludeMod}
                placeholder="Nome da pasta ou wildcard..."
                suggestions={state?.mods.map((m) => m.name) ?? []}
                onInputChange={setNewIncludeMod}
                onAdd={(val) => {
                  const t = val.trim();
                  if (!t) return;
                  updateActiveProfile((p) =>
                    p.include_mods.some((x) => x.toLowerCase() === t.toLowerCase())
                      ? p
                      : { ...p, include_mods: [...p.include_mods, t] },
                  );
                  setNewIncludeMod("");
                }}
                onRemove={(item) =>
                  updateActiveProfile((p) => ({
                    ...p,
                    include_mods: p.include_mods.filter((x) => x !== item),
                  }))
                }
              />

              <RuleListCard
                title={`[Profiles.${activeProfile.name}.ExclusiveMods]`}
                subtitle="Mods exclusivos desta sessão: serão ignorados automaticamente em todos os outros perfis."
                accentClass="text-violet-300"
                items={activeProfile.exclusive_mods}
                inputValue={newExclusiveMod}
                placeholder="Nome da pasta ou wildcard..."
                suggestions={state?.mods.map((m) => m.name) ?? []}
                onInputChange={setNewExclusiveMod}
                onAdd={(val) => {
                  const t = val.trim();
                  if (!t) return;
                  updateActiveProfile((p) =>
                    p.exclusive_mods.some((x) => x.toLowerCase() === t.toLowerCase())
                      ? p
                      : { ...p, exclusive_mods: [...p.exclusive_mods, t] },
                  );
                  setNewExclusiveMod("");
                }}
                onRemove={(item) =>
                  updateActiveProfile((p) => ({
                    ...p,
                    exclusive_mods: p.exclusive_mods.filter((x) => x !== item),
                  }))
                }
              />
            </div>
          </div>
        </div>
      )}

      {/* TAB 3: CONFLICT DETECTOR & RESOLUTION */}
      {subTab === "conflicts" && state && (
        <div className="min-h-0 flex-1 overflow-y-auto p-4">
          <div className="mx-auto max-w-5xl space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/50 px-4 py-3 text-xs">
              <div>
                <div className="font-bold text-zinc-100">
                  Detector de Conflitos entre Mods Ativos ({state.conflicts.length})
                </div>
                <div className="text-[11px] text-zinc-400">
                  Quando dois ou mais mods substituem o mesmo arquivo, vence o mod com{" "}
                  <strong className="text-emerald-300">maior prioridade numérica</strong>.
                  {iniDirty && (
                    <span className="ml-1 text-amber-300">
                      (Salve o modloader.ini para atualizar a simulação de conflitos.)
                    </span>
                  )}
                </div>
              </div>
            </div>

            {state.conflicts.length === 0 ? (
              <div className="flex flex-col items-center justify-center gap-2 rounded-xl border border-emerald-500/25 bg-emerald-950/15 py-12 text-center">
                <CheckCircle2 className="h-9 w-9 text-emerald-400" />
                <div className="text-sm font-bold text-emerald-200">
                  Nenhum conflito entre os mods ativos!
                </div>
                <p className="text-xs text-zinc-400">
                  Todos os arquivos carregados na sessão{" "}
                  <code>{state.ini.active_profile}</code> são únicos.
                </p>
              </div>
            ) : (
              state.conflicts.map((conflict) => {
                const winnerPrio = conflict.providers[0]?.priority ?? 50;
                return (
                  <div
                    key={conflict.conflict_key}
                    className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-3"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-xs font-bold text-amber-300">
                        {conflict.display_name}
                      </span>
                      <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[10px] text-zinc-300">
                        {conflict.providers.length} mods competindo
                      </span>
                    </div>
                    <div className="mt-2 space-y-1.5">
                      {conflict.providers.map((prov) => (
                        <div
                          key={`${conflict.conflict_key}-${prov.mod_name}`}
                          className={`flex flex-wrap items-center justify-between gap-2 rounded-lg border px-2.5 py-1.5 text-xs ${
                            prov.is_winner
                              ? "border-emerald-500/40 bg-emerald-500/10"
                              : "border-zinc-800 bg-zinc-950/80"
                          }`}
                        >
                          <div className="flex items-center gap-2">
                            {prov.is_winner ? (
                              <span className="rounded bg-emerald-500 px-1.5 py-0.5 text-[9px] font-black text-zinc-950">
                                VENCE
                              </span>
                            ) : (
                              <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[9px] font-semibold text-zinc-400">
                                SOBRESCRITO
                              </span>
                            )}
                            <span className="font-mono font-bold text-zinc-100">
                              {prov.mod_name}
                            </span>
                            <span className="font-mono text-[10px] text-zinc-400">
                              {prov.rel_path}
                            </span>
                          </div>
                          <div className="flex items-center gap-2">
                            <span className="font-mono text-[11px] font-bold text-amber-300">
                              Prioridade: {prov.priority}
                            </span>
                            {!prov.is_winner && (
                              <button
                                onClick={() =>
                                  handlePromoteConflictMod(prov.mod_name, winnerPrio)
                                }
                                className="flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
                              >
                                <Sparkles className="h-3 w-3" />
                                Fazer Vencer
                              </button>
                            )}
                            <button
                              onClick={() =>
                                historyApi
                                  .revealInExplorer(prov.abs_path)
                                  .catch((e) => notify("err", String(e)))
                              }
                              title="Mostrar arquivo no Explorer"
                              className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                            >
                              <FolderOpen className="h-3 w-3" />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </div>
      )}

      {/* TAB 4: GLOBAL CONFIG (.data/config.ini), INI PREVIEW & MODLOADER.LOG */}
      {subTab === "config" && globalDraft && state && (
        <div className="min-h-0 flex-1 overflow-y-auto p-4">
          <div className="mx-auto max-w-6xl space-y-4">
            {/* Global plugin settings */}
            <div className="rounded-xl border border-zinc-800 bg-zinc-900/55 p-4">
              <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-sm font-bold text-zinc-100">
                    Configurações Globais do Plugin (modloader/.data/config.ini)
                  </h3>
                  <p className="text-[11px] text-zinc-400">
                    Opções globais do motor do ModLoader (menu in-game, atualização em
                    tempo real e log).
                  </p>
                </div>
                <button
                  disabled={savingGlobal}
                  onClick={handleSaveGlobalConfig}
                  className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold ${
                    globalDirty
                      ? "bg-amber-500 text-zinc-950 hover:bg-amber-400"
                      : "border border-emerald-500/40 bg-emerald-500/15 text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950"
                  }`}
                >
                  <Save className="h-3.5 w-3.5" />
                  {savingGlobal
                    ? "Salvando..."
                    : `Salvar config.ini${globalDirty ? " *" : ""}`}
                </button>
              </div>

              <div className="grid grid-cols-1 gap-2.5 md:grid-cols-3 text-xs">
                {(
                  [
                    [
                      "enable_menu",
                      "EnableMenu",
                      "Exibe o menu 'Mod Configuration' dentro das Opções do jogo",
                    ],
                    [
                      "auto_refresh",
                      "AutoRefresh",
                      "Recarrega mods automaticamente ao alterar arquivos com o GTA aberto",
                    ],
                    ["enable_mods", "EnableMods", "Habilita o carregamento de mods"],
                    [
                      "enable_plugins",
                      "EnablePlugins",
                      "Habilita os plugins internos do ModLoader (.data/plugins)",
                    ],
                    ["enable_log", "EnableLog", "Gera o arquivo modloader/modloader.log"],
                    [
                      "immediate_flush",
                      "ImmediateFlush",
                      "Grava cada linha no modloader.log imediatamente (útil para debug de crash)",
                    ],
                  ] as const
                ).map(([field, title, desc]) => (
                  <label
                    key={field}
                    className="flex items-start gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950 p-3"
                  >
                    <input
                      type="checkbox"
                      checked={globalDraft[field]}
                      onChange={(e) => {
                        setGlobalDraft({ ...globalDraft, [field]: e.target.checked });
                        setGlobalDirty(true);
                      }}
                      className="mt-0.5 accent-emerald-500"
                    />
                    <div>
                      <div className="font-mono font-semibold text-zinc-100">{title}</div>
                      <div className="text-[11px] text-zinc-400">{desc}</div>
                    </div>
                  </label>
                ))}
              </div>

              <div className="mt-3 flex items-center gap-2 text-xs">
                <span className="font-mono text-zinc-400">MaxLogSize (bytes):</span>
                <input
                  type="number"
                  min={1024}
                  step={1024}
                  value={globalDraft.max_log_size}
                  onChange={(e) => {
                    setGlobalDraft({
                      ...globalDraft,
                      max_log_size: Math.max(1024, parseInt(e.target.value, 10) || 5242880),
                    });
                    setGlobalDirty(true);
                  }}
                  className="w-36 rounded border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-xs text-zinc-100 outline-none focus:border-emerald-500"
                />
                <span className="text-[11px] text-zinc-500">
                  ({formatBytes(globalDraft.max_log_size)})
                </span>
              </div>
            </div>

            {/* Bottom Split: modloader.ini preview + modloader.log viewer */}
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              <div className="flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/50">
                <div className="flex items-center justify-between border-b border-zinc-800 px-3 py-2 text-xs">
                  <span className="font-mono font-bold text-amber-300">
                    modloader/modloader.ini
                  </span>
                  {state.ini_path && (
                    <button
                      onClick={() =>
                        historyApi
                          .openExternal(state.ini_path!)
                          .catch((e) => notify("err", String(e)))
                      }
                      className="flex items-center gap-1 rounded border border-zinc-700 px-2 py-0.5 text-[10px] text-zinc-300 hover:bg-zinc-800"
                    >
                      <ExternalLink className="h-3 w-3" />
                      Abrir no Editor
                    </button>
                  )}
                </div>
                <pre className="max-h-80 overflow-auto p-3 font-mono text-[11px] text-zinc-300">
                  {state.ini_raw_preview}
                </pre>
              </div>

              <div className="flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/50">
                <div className="flex items-center justify-between border-b border-zinc-800 px-3 py-2 text-xs">
                  <span className="font-mono font-bold text-sky-300">
                    modloader/modloader.log (últimas 200 linhas)
                  </span>
                  {state.modloader_log_path && state.modloader_log_tail && (
                    <button
                      onClick={() =>
                        historyApi
                          .openExternal(state.modloader_log_path!)
                          .catch((e) => notify("err", String(e)))
                      }
                      className="flex items-center gap-1 rounded border border-zinc-700 px-2 py-0.5 text-[10px] text-zinc-300 hover:bg-zinc-800"
                    >
                      <ExternalLink className="h-3 w-3" />
                      Abrir .log
                    </button>
                  )}
                </div>
                <pre className="max-h-80 overflow-auto p-3 font-mono text-[10px] text-zinc-400">
                  {state.modloader_log_tail ??
                    "modloader.log ainda não foi gerado pelo jogo. Inicie o GTA com o ModLoader instalado para gerar o log."}
                </pre>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

interface RuleListCardProps {
  title: string;
  subtitle: string;
  accentClass: string;
  items: string[];
  inputValue: string;
  placeholder: string;
  suggestions: string[];
  onInputChange: (v: string) => void;
  onAdd: (v: string) => void;
  onRemove: (item: string) => void;
}

function RuleListCard({
  title,
  subtitle,
  accentClass,
  items,
  inputValue,
  placeholder,
  suggestions,
  onInputChange,
  onAdd,
  onRemove,
}: RuleListCardProps) {
  const availableSuggestions = suggestions.filter(
    (s) => !items.some((i) => i.toLowerCase() === s.toLowerCase()),
  );

  return (
    <div className="flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/50 p-3.5">
      <div className={`font-mono text-xs font-bold ${accentClass}`}>{title}</div>
      <div className="mt-0.5 text-[11px] text-zinc-400">{subtitle}</div>

      <div className="mt-2.5 flex items-center gap-1.5">
        <input
          value={inputValue}
          onChange={(e) => onInputChange(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && onAdd(inputValue)}
          placeholder={placeholder}
          className="flex-1 rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-emerald-500"
        />
        <button
          onClick={() => onAdd(inputValue)}
          className="flex items-center gap-1 rounded-md bg-emerald-500 px-2.5 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-emerald-400"
        >
          <Plus className="h-3.5 w-3.5" />
          Adicionar
        </button>
      </div>

      {availableSuggestions.length > 0 && (
        <div className="mt-2 flex flex-wrap items-center gap-1">
          <span className="text-[10px] text-zinc-500">Pastas:</span>
          {availableSuggestions.slice(0, 8).map((s) => (
            <button
              key={s}
              onClick={() => onAdd(s)}
              className="rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-zinc-300 hover:border-emerald-500/40 hover:text-emerald-300"
            >
              + {s}
            </button>
          ))}
        </div>
      )}

      <div className="mt-2.5 flex min-h-16 flex-wrap content-start gap-1.5 rounded-lg border border-zinc-800/80 bg-zinc-950/70 p-2">
        {items.length === 0 ? (
          <span className="text-[11px] text-zinc-600">Nenhum item listado.</span>
        ) : (
          items.map((item) => (
            <span
              key={item}
              className="inline-flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2 py-0.5 font-mono text-[11px] text-zinc-200"
            >
              {item}
              <button
                onClick={() => onRemove(item)}
                className="text-zinc-500 hover:text-rose-400"
              >
                <X className="h-3 w-3" />
              </button>
            </span>
          ))
        )}
      </div>
    </div>
  );
}
