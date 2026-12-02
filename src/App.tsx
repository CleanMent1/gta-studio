import { useCallback, useEffect, useState } from "react";
import { open, save } from "./i18n/dialog";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  AlertTriangle,
  Archive,
  Bone,
  Bot,
  Box,
  Car,
  Clapperboard,
  Database,
  Download,
  FilePlus2,
  FolderOpen,
  FolderSearch,
  Globe,
  Headphones,
  History,
  Heart,
  Image as ImageIcon,
  Layers,
  Map as MapIcon,
  MessageSquareText,
  Package,
  PersonStanding,
  Redo2,
  RotateCcw,
  Route,
  Save,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Undo2,
  Wand2,
  X,
} from "lucide-react";
import { renderDffPreviewGrid2x2, type DffPreview3DRequest } from "./utils/dffPreviewRenderer";
import LanguageSwitch from "./components/LanguageSwitch";
import { txdApi, type TxdOriginalDiff } from "./api/txdApi";
import { imgApi } from "./api/imgApi";
import { catalogApi } from "./api/catalogApi";
import { viewportApi } from "./api/viewportApi";
import { ifpApi } from "./api/ifpApi";
import { regionApi } from "./api/regionApi";
import { modloaderApi, type ModLoaderSaveResult } from "./api/modloaderApi";
import { historyApi, type ChangeLogTarget } from "./api/historyApi";
import {
  artcraftApi,
  type ArtCraftDecodedRgba,
} from "./api/artcraftApi";
import type {
  AddTextureInput,
  ChannelViewMode,
  GameVersionPreset,
  TxdState,
  UpdateTexturePropsInput,
} from "./types/txd";
import type { ImgState } from "./types/img";
import type { DecompiledIpl, DffCheckReport, GameCatalog } from "./types/catalog";
import type { ViewportScene } from "./types/viewport";
import type { IfpState } from "./types/ifp";
import { TextureList } from "./components/TextureList";
import { TextureCanvas } from "./components/TextureCanvas";
import { PropertiesPanel } from "./components/PropertiesPanel";
import { AddTextureModal, ResizeModal, VersionModal } from "./components/Modals";
import { ImgExplorerView } from "./components/ImgExplorerView";
import { BatchToolsModal } from "./components/BatchToolsModal";
import { CatalogView } from "./components/CatalogView";
import { DffCheckerModal } from "./components/DffCheckerModal";
import { IplViewerModal } from "./components/IplViewerModal";
import { Viewport3DView } from "./components/Viewport3DView";
import { IfpStudioView } from "./components/IfpStudioView";
import { RegionCatalogView } from "./components/RegionCatalogView";
import { MapEditorView } from "./components/MapEditorView";
import { PathEditorView } from "./components/PathEditorView";
import logoCamadas from "./assets/logo-camadas.svg";
import { HomeView, type HomeTool } from "./components/HomeView";
import { DirectorModeView } from "./components/DirectorModeView";
import { EffectsStudioView } from "./components/EffectsStudioView";
import { ModLoaderInstallModal } from "./components/ModLoaderInstallModal";
import { UpdateNotice } from "./components/UpdateNotice";
import { GameWriteConfirmHost, confirmGameWrite } from "./lib/gameWriteConfirm";
import { HistoryView } from "./components/HistoryView";
import { ModLoaderManagerView } from "./components/ModLoaderManagerView";
import { AudioStudioView } from "./components/AudioStudioView";
import { DataEditorView } from "./components/DataEditorView";
import { GarageStudioView } from "./components/GarageStudioView";
import { GxtEditorView } from "./components/GxtEditorView";
import { SaveGameEditorView } from "./components/SaveGameEditorView";
import { McpStudioView } from "./components/McpStudioView";
import { CreditsView } from "./components/CreditsView";
import { RiggingStudioView } from "./components/RiggingStudioView";
import { IntegrityComparatorModal } from "./components/IntegrityComparatorModal";
import type { FileDiffCategory } from "./api/integrityApi";

type WorkspaceTab =
  | "home"
  | "txd"
  | "img"
  | "catalog"
  | "regions"
  | "map"
  | "paths"
  | "director"
  | "effects"
  | "viewport3d"
  | "rigging"
  | "ifp"
  | "audio"
  | "data"
  | "garage"
  | "gxt"
  | "savegame"
  | "modloader"
  | "mcp"
  | "history"
  | "credits";

/** Workspace tools in tab-bar order, with the blurb and group shown on the home screen. */
const WORKSPACE_TOOLS = [
  { id: "img", label: "IMG Explorer", Icon: Archive, group: "Arquivos do jogo", description: "Abrir, extrair, substituir e criar arquivos .img (v1/v2)." },
  { id: "txd", label: "Editor TXD", Icon: ImageIcon, group: "Arquivos do jogo", description: "Editar texturas: importar, redimensionar, mipmaps e compressão." },
  { id: "catalog", label: "Catálogo IDs", Icon: Database, group: "Arquivos do jogo", description: "Todos os modelos do jogo por ID, DFF e TXD, com prévia." },
  { id: "data", label: "Pasta Data", Icon: SlidersHorizontal, group: "Arquivos do jogo", description: "Editar handling, IDEs, IPLs e demais arquivos de data/." },
  { id: "regions", label: "Regiões 3D", Icon: Globe, group: "Mundo", description: "Navegar pelas regiões do mapa e os modelos de cada uma." },
  { id: "map", label: "Editor Mapa", Icon: MapIcon, group: "Mundo", description: "Carregar IPLs em 3D, mover, adicionar e salvar objetos." },
  { id: "paths", label: "Editor de Paths", Icon: Route, group: "Mundo", description: "Ver e editar as rotas de carros e pedestres em 3D e testar com um carro ou NPC." },
  { id: "director", label: "Modo Diretor", Icon: Clapperboard, group: "Mundo", description: "Montar cenas com atores, veículos, câmeras e gravar takes." },
  { id: "effects", label: "Gerenciador de Effects", Icon: Sparkles, group: "Modelos & animação", description: "Ver em 3D, tocar e editar explosões, fogo, fumaça e demais efeitos do jogo (effects.fxp)." },
  { id: "viewport3d", label: "Viewport 3D", Icon: Box, group: "Modelos & animação", description: "Visualizar DFFs com texturas, materiais e colisão." },
  { id: "rigging", label: "Rigging & 3D", Icon: Bone, group: "Modelos & animação", description: "Esqueletos, pesos de skin e conversão de personagens." },
  { id: "ifp", label: "Animações IFP", Icon: PersonStanding, group: "Modelos & animação", description: "Abrir e reproduzir animações IFP em peds." },
  { id: "garage", label: "Garagem 3D", Icon: Car, group: "Modelos & animação", description: "Veículos em 3D: pinturas, peças de tuning e física em tempo real." },
  { id: "audio", label: "Áudio", Icon: Headphones, group: "Mídia & textos", description: "Explorar e ouvir os sons e streams do jogo." },
  { id: "gxt", label: "Legendas & Textos", Icon: MessageSquareText, group: "Mídia & textos", description: "Editar textos e legendas GXT." },
  { id: "savegame", label: "Savegames", Icon: Save, group: "Mídia & textos", description: "Editar savegames e gerenciar backups." },
  { id: "modloader", label: "ModLoader", Icon: Package, group: "Mods & automação", description: "Gerenciar mods, prioridades e arquivos sobrepostos." },
  { id: "mcp", label: "MCP (IA)", Icon: Bot, group: "Mods & automação", description: "Conectar agentes de IA às ferramentas do estúdio." },
  { id: "history", label: "Histórico", Icon: History, group: "Mods & automação", description: "Registro das alterações feitas pelo estúdio nos arquivos." },
  { id: "credits", label: "Desenvolvedores", Icon: Heart, group: "Mods & automação", description: "Quem fez o estúdio, agradecimentos e as ferramentas que inspiraram." },
] as const satisfies readonly (HomeTool & { id: WorkspaceTab })[];

const IMAGE_EXTENSIONS = ["png", "dds", "tga", "bmp", "jpg", "jpeg", "tif", "tiff"];
const GTA_ROOT_STORAGE_KEY = "gta_studio_game_root";

export function App() {
  const [activeTab, setActiveTab] = useState<WorkspaceTab>("home");
  // Keep every visited tab mounted so scroll position, filters, 3D cameras, loaded maps & peds never reset on tab switch
  const [visitedTabs, setVisitedTabs] = useState<Set<WorkspaceTab>>(
    () => new Set<WorkspaceTab>(["home"]),
  );
  useEffect(() => {
    setVisitedTabs((prev) => {
      if (prev.has(activeTab)) return prev;
      const next = new Set(prev);
      next.add(activeTab);
      return next;
    });
  }, [activeTab]);
  const [txd, setTxd] = useState<TxdState | null>(null);
  const [img, setImg] = useState<ImgState | null>(null);
  const [catalog, setCatalog] = useState<GameCatalog | null>(null);
  const [loadingGtaFolder, setLoadingGtaFolder] = useState(false);
  const [viewportScene, setViewportScene] = useState<ViewportScene | null>(null);
  const [ifp, setIfp] = useState<IfpState | null>(null);
  const [presets, setPresets] = useState<GameVersionPreset[]>([]);
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
  const [viewMode, setViewMode] = useState<ChannelViewMode>("mixed");
  const [mipLevel, setMipLevel] = useState(0);
  const [revision, setRevision] = useState(0);
  const [txdOriginalDiff, setTxdOriginalDiff] = useState<TxdOriginalDiff | null>(null);
  const [tolerantMode, setTolerantMode] = useState(true);
  const [toast, setToast] = useState<{ kind: "ok" | "err"; text: string } | null>(
    null,
  );

  // Modals
  const [showNewModal, setShowNewModal] = useState(false);
  const [showVersionModal, setShowVersionModal] = useState(false);
  const [showResizeModal, setShowResizeModal] = useState(false);
  const [showBatchModal, setShowBatchModal] = useState(false);
  const [showIntegrityModal, setShowIntegrityModal] = useState(false);
  const [integrityCategory, setIntegrityCategory] = useState<FileDiffCategory>("all");
  const [pendingAddPath, setPendingAddPath] = useState<string | null>(null);
  const [bridgeQueue, setBridgeQueue] = useState<
    Array<{ id: number; command: string; payload: Record<string, unknown> }>
  >([]);

  // Listen to MCP Director Bridge requests from 127.0.0.1:47892 and auto-open Modo Diretor!
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listen<{ id: number; command: string; payload: Record<string, unknown> }>(
      "director-bridge-request",
      (ev) => {
        if (ev.payload.command === "render_dff_preview") {
          renderDffPreviewGrid2x2(ev.payload.payload as unknown as DffPreview3DRequest)
            .then((res) => ifpApi.directorBridgeReply(ev.payload.id, true, res))
            .catch((err) =>
              ifpApi.directorBridgeReply(ev.payload.id, false, undefined, String(err)),
            );
          return;
        }
        setActiveTab("director");
        setBridgeQueue((prev) => [...prev, ev.payload]);
      }
    )
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);
  const [dffReport, setDffReport] = useState<DffCheckReport | null>(null);
  const [iplViewer, setIplViewer] = useState<{ title: string; ipl: DecompiledIpl } | null>(
    null,
  );
  const [modloaderPrompt, setModloaderPrompt] = useState<ModLoaderSaveResult | null>(null);
  const [artcraftSession, setArtcraftSession] = useState<{
    texIndex: number;
    textureName: string;
    tempPngPath: string;
    exeName: string;
    lastConfirmedMtimeMs: number;
    pending: {
      mtimeMs: number;
      before: ArtCraftDecodedRgba;
      after: ArtCraftDecodedRgba;
    } | null;
  } | null>(null);

  const notify = useCallback((kind: "ok" | "err", text: string) => {
    setToast({ kind, text });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const id = setTimeout(() => setToast(null), 4500);
    return () => clearTimeout(id);
  }, [toast]);

  const applyState = useCallback(
    (next: TxdState, keepOrSelect?: number | null) => {
      setTxd(next);
      setRevision((r) => r + 1);
      setSelectedIndex((prev) => {
        if (next.textures.length === 0) return null;
        if (keepOrSelect !== undefined) {
          return keepOrSelect === null
            ? null
            : Math.min(keepOrSelect, next.textures.length - 1);
        }
        if (prev === null) return 0;
        return Math.min(prev, next.textures.length - 1);
      });
    },
    [],
  );

  // Which textures of the open TXD differ from the game's own version ("Restaurar original").
  const txdSourceKey = txd
    ? `${txd.file_path ?? ""}|${txd.img_origin?.img_path ?? ""}|${txd.img_origin?.entry_name ?? ""}`
    : null;
  useEffect(() => {
    if (txdSourceKey === null) {
      setTxdOriginalDiff(null);
      return;
    }
    let cancelled = false;
    const handle = window.setTimeout(() => {
      txdApi
        .originalDiff()
        .then((d) => {
          if (!cancelled) setTxdOriginalDiff(d);
        })
        .catch(() => {
          if (!cancelled) setTxdOriginalDiff(null);
        });
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(handle);
    };
  }, [txdSourceKey, revision]);

  const restoreSelectedTextureOriginal = useCallback(
    (name: string, index: number) => {
      txdApi
        .restoreTextureOriginal(name)
        .then((s) => {
          applyState(s, index);
          notify("ok", `Textura '${name}' voltou ao original do jogo. Salve o TXD para gravar (Ctrl+Z desfaz).`);
        })
        .catch((e) => notify("err", String(e)));
    },
    [applyState, notify],
  );

  // Initial load + Tauri native drag-and-drop listener
  useEffect(() => {
    txdApi.getVersionPresets().then(setPresets).catch(() => {});
    txdApi
      .getState()
      .then((s) => {
        if (s) applyState(s, s.textures.length > 0 ? 0 : null);
      })
      .catch(() => {});
    imgApi
      .getState()
      .then((s) => {
        if (s) setImg(s);
      })
      .catch(() => {});
    catalogApi
      .getState()
      .then((c) => {
        setCatalog(c);
        // Auto-restore last selected global GTA game folder on startup
        if (c.is_offline_fallback) {
          const savedRoot = localStorage.getItem(GTA_ROOT_STORAGE_KEY);
          if (savedRoot) {
            setLoadingGtaFolder(true);
            catalogApi
              .loadGtaFolder(savedRoot)
              .then((loaded) => {
                setCatalog(loaded);
                notify(
                  "ok",
                  `Pasta do GTA restaurada: ${loaded.game_name} (${loaded.img_files.length} IMGs · ${loaded.standalone_txds.length} TXDs · ${loaded.ifp_entries.length} IFPs)`,
                );
              })
              .catch(() => {
                localStorage.removeItem(GTA_ROOT_STORAGE_KEY);
              })
              .finally(() => setLoadingGtaFolder(false));
          }
        }
      })
      .catch(() => {});
    viewportApi
      .getScene()
      .then(setViewportScene)
      .catch(() => {});
    ifpApi
      .getState()
      .then((s) => {
        if (s) setIfp(s);
      })
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type !== "drop") return;
        const paths = event.payload.paths;
        if (!paths || paths.length === 0) return;
        const first = paths[0];
        const ext = first.split(".").pop()?.toLowerCase() ?? "";
        if (ext === "img" || ext === "dir") {
          imgApi
            .openImg(first)
            .then((s) => {
              setImg(s);
              setActiveTab("img");
              notify("ok", `Aberto IMG: ${s.img_name} (${s.entry_count} arquivos)`);
            })
            .catch((e) => notify("err", String(e)));
        } else if (ext === "txd") {
          txdApi
            .openTxd(first, tolerantMode)
            .then((s) => {
              applyState(s, s.textures.length > 0 ? 0 : null);
              setActiveTab("txd");
              setMipLevel(0);
              notify("ok", `Aberto: ${s.file_name} (${s.textures.length} texturas)`);
            })
            .catch((e) => notify("err", String(e)));
        } else if (ext === "dff") {
          viewportApi
            .loadDffFile(first)
            .then((s) => {
              setViewportScene(s);
              setActiveTab("viewport3d");
              const found = s.textures.filter((t) => t.found).length;
              notify(
                "ok",
                `3D carregado: ${s.dff_name} (${s.total_triangles.toLocaleString()} tris, ${found}/${s.textures.length} texturas)`,
              );
            })
            .catch((e) => notify("err", String(e)));
        } else if (ext === "col") {
          viewportApi
            .loadColFile(first)
            .then((s) => {
              setViewportScene(s);
              setActiveTab("viewport3d");
              notify(
                "ok",
                `Colisão carregada: ${s.col_source} (${s.col_models.length} modelo(s))`,
              );
            })
            .catch((e) => notify("err", String(e)));
        } else if (ext === "ifp") {
          ifpApi
            .openFile(first)
            .then((s) => {
              setIfp(s);
              setActiveTab("ifp");
              notify("ok", `IFP aberto: ${s.file_name} (${s.animations.length} animações)`);
            })
            .catch((e) => notify("err", String(e)));
        } else if (ext === "ipl") {
          const fname = first.split(/[/\\]/).pop() ?? first;
          catalogApi
            .decompileIplFile(first)
            .then((ipl) => setIplViewer({ title: fname, ipl }))
            .catch((e) => notify("err", String(e)));
        } else if (IMAGE_EXTENSIONS.includes(ext)) {
          setActiveTab("txd");
          setPendingAddPath(first);
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      unlisten?.();
    };
  }, [applyState, notify, tolerantMode]);

  const handlePickGlobalGtaFolder = async () => {
    const dir = await open({
      title: "Selecionar Pasta do GTA San Andreas",
      directory: true,
    });
    if (typeof dir !== "string") return;
    setLoadingGtaFolder(true);
    try {
      const next = await catalogApi.loadGtaFolder(dir);
      setCatalog(next);
      localStorage.setItem(GTA_ROOT_STORAGE_KEY, dir);
      notify(
        "ok",
        `Pasta global carregada (${next.game_name}): ${next.img_files.length} IMGs · ${next.standalone_txds.length} TXDs soltos · ${next.ifp_entries.length} IFPs · ${next.regions.length} regiões`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingGtaFolder(false);
    }
  };

  const handleResetGlobalGtaFolder = async () => {
    try {
      localStorage.removeItem(GTA_ROOT_STORAGE_KEY);
      const next = await catalogApi.resetOffline();
      setCatalog(next);
      notify("ok", "Pasta do GTA desconectada");
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleOpenTxdPath = async (absPath: string) => {
    try {
      const s = await txdApi.openTxd(absPath, tolerantMode);
      applyState(s, s.textures.length > 0 ? 0 : null);
      setActiveTab("txd");
      setMipLevel(0);
      notify("ok", `Aberto ${s.file_name} (${s.textures.length} texturas)`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleOpenTxd = async () => {
    const picked = await open({
      title: "Abrir arquivo TXD",
      filters: [{ name: "RenderWare TXD", extensions: ["txd"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const s = await txdApi.openTxd(picked, tolerantMode);
      applyState(s, s.textures.length > 0 ? 0 : null);
      setActiveTab("txd");
      setMipLevel(0);
      notify("ok", `Aberto ${s.file_name} (${s.textures.length} texturas)`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleEditTxdFromImg = async (entryIndex: number) => {
    try {
      const s = await txdApi.openTxdFromImg(entryIndex, tolerantMode);
      applyState(s, s.textures.length > 0 ? 0 : null);
      setActiveTab("txd");
      setMipLevel(0);
      notify(
        "ok",
        `Editando ${s.file_name} direto do IMG (${s.textures.length} texturas) — Ctrl+S salva no IMG`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleViewDff3DFromImg = async (entryIndex: number) => {
    try {
      const s = await viewportApi.loadDffFromImg(entryIndex);
      setViewportScene(s);
      setActiveTab("viewport3d");
      const found = s.textures.filter((t) => t.found).length;
      notify(
        "ok",
        `3D: ${s.dff_name} (${s.total_triangles.toLocaleString()} tris · ${found}/${s.textures.length} texturas${s.col_models.length > 0 ? " · COL embutida" : ""})`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleViewCol3DFromImg = async (entryIndex: number) => {
    try {
      const s = await viewportApi.loadColFromImg(entryIndex);
      setViewportScene(s);
      setActiveTab("viewport3d");
      notify(
        "ok",
        `Colisão carregada: ${s.col_source} (${s.col_models.length} modelo(s))`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleOpenIfpFromImg = async (entryIndex: number) => {
    try {
      const s = await ifpApi.openFromImg(entryIndex);
      setIfp(s);
      setActiveTab("ifp");
      notify(
        "ok",
        `IFP aberto direto do IMG: ${s.file_name} (${s.animations.length} animações)`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleSave = async () => {
    if (!txd) return;
    if (!txd.file_path && !txd.img_origin) {
      await handleSaveAs();
      return;
    }
    try {
      const s = await txdApi.saveTxd();
      applyState(s);
      if (s.img_origin) {
        // Refresh IMG Explorer state to reflect updated offset/size immediately
        const refreshed = await imgApi.getState();
        if (refreshed) setImg(refreshed);
        notify("ok", `Salvo diretamente no IMG: ${s.img_origin.img_name} → ${s.img_origin.entry_name}`);
      } else {
        notify("ok", `Salvo em ${s.file_name}`);
      }
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleSaveAs = async () => {
    if (!txd) return;
    const dest = await save({
      title: "Salvar TXD como...",
      defaultPath: txd.file_name,
      filters: [{ name: "RenderWare TXD", extensions: ["txd"] }],
    });
    if (!dest) return;
    try {
      const s = await txdApi.saveTxdAs(dest);
      applyState(s);
      notify("ok", `Salvo em ${s.file_name}`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleModLoaderSaved = useCallback(
    (res: ModLoaderSaveResult) => {
      notify("ok", res.summary);
      if (!res.modloader_installed) {
        setModloaderPrompt(res);
      }
    },
    [notify],
  );

  const handleSaveTxdToModLoader = async () => {
    if (!txd) return;
    try {
      const res = await modloaderApi.saveTxd();
      const refreshed = await txdApi.getState();
      if (refreshed) applyState(refreshed);
      handleModLoaderSaved(res);
    } catch (e) {
      notify("err", String(e));
    }
  };

  // A TXD counts as a game original when it lives in an IMG or in the game folder outside modloader/.
  const txdIsGameFile = (() => {
    if (!txd) return false;
    if (txd.img_origin) return true;
    const root = catalog?.root_dir?.replace(/\\/g, "/").toLowerCase().replace(/\/+$/, "");
    const p = txd.file_path?.replace(/\\/g, "/").toLowerCase();
    if (!root || !p || !p.startsWith(root + "/")) return false;
    return !p.slice(root.length).startsWith("/modloader/");
  })();

  const handleSaveTxdToGame = async () => {
    if (!txd) return;
    if (txdIsGameFile) {
      const target = txd.img_origin ? `${txd.img_origin.img_name} → ${txd.img_origin.entry_name}` : txd.file_name;
      if (!(await confirmGameWrite(target))) return;
    }
    await handleSave();
  };

  /** Ctrl+S / main button: ModLoader for game originals, the file itself otherwise. */
  const handleSaveTxdPrimary = () => (txdIsGameFile ? handleSaveTxdToModLoader() : handleSave());

  const handleOpenHistoryTarget = async (target: ChangeLogTarget) => {
    try {
      if (!target.exists) {
        notify("err", `Arquivo não encontrado no disco: ${target.file_path}`);
        await historyApi.revealInExplorer(target.file_path).catch(() => {});
        return;
      }

      // Entry inside an IMG archive
      if (target.img_entry) {
        const opened = await imgApi.openImg(target.file_path);
        setImg(opened);
        const idx = opened.entries.findIndex(
          (e) => e.name.toLowerCase() === target.img_entry!.toLowerCase(),
        );
        if (idx < 0) {
          setActiveTab("img");
          notify(
            "err",
            `'${target.img_entry}' não está mais presente em ${opened.img_name}. Aberto no IMG Explorer.`,
          );
          return;
        }
        if (target.kind === "txd") {
          await handleEditTxdFromImg(idx);
        } else if (target.kind === "dff") {
          await handleViewDff3DFromImg(idx);
        } else if (target.kind === "col") {
          await handleViewCol3DFromImg(idx);
        } else if (target.kind === "ifp") {
          await handleOpenIfpFromImg(idx);
        } else if (target.kind === "ipl") {
          const ipl = await catalogApi.decompileIplFromImg(idx);
          setIplViewer({ title: target.img_entry, ipl });
        } else {
          setActiveTab("img");
          notify("ok", `Aberto ${opened.img_name}`);
        }
        return;
      }

      // Loose file or folder on disk
      switch (target.kind) {
        case "txd":
          await handleOpenTxdPath(target.file_path);
          break;
        case "img": {
          const opened = await imgApi.openImg(target.file_path);
          setImg(opened);
          setActiveTab("img");
          notify("ok", `Aberto ${opened.img_name} (${opened.entry_count} arquivos)`);
          break;
        }
        case "dff": {
          const s = await viewportApi.loadDffFile(target.file_path);
          setViewportScene(s);
          setActiveTab("viewport3d");
          notify("ok", `3D: ${s.dff_name}`);
          break;
        }
        case "col": {
          const s = await viewportApi.loadColFile(target.file_path);
          setViewportScene(s);
          setActiveTab("viewport3d");
          notify("ok", `Colisão carregada: ${target.label}`);
          break;
        }
        case "ifp": {
          const s = await ifpApi.openFile(target.file_path);
          setIfp(s);
          setActiveTab("ifp");
          notify("ok", `IFP aberto: ${s.file_name} (${s.animations.length} animações)`);
          break;
        }
        case "ipl": {
          const ipl = await catalogApi.decompileIplFile(target.file_path);
          setIplViewer({ title: target.label, ipl });
          break;
        }
        case "ide":
        case "txt":
        case "audio":
          await historyApi.openExternal(target.file_path);
          break;
        default:
          await historyApi.revealInExplorer(target.file_path);
          break;
      }
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handlePickAddImage = async () => {
    const picked = await open({
      title: "Importar textura",
      filters: [{ name: "Imagens", extensions: IMAGE_EXTENSIONS }],
    });
    if (typeof picked === "string") {
      setPendingAddPath(picked);
    }
  };

  const handleConfirmAdd = async (input: AddTextureInput) => {
    setPendingAddPath(null);
    try {
      const s = await txdApi.addTexture(input);
      applyState(s, s.textures.length - 1);
      setMipLevel(0);
      notify("ok", `Textura adicionada: ${s.textures[s.textures.length - 1]?.name}`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleImportChannel = async (mode: "full" | "rgb" | "alpha") => {
    if (selectedIndex === null) return;
    const picked = await open({
      title:
        mode === "alpha"
          ? "Importar Máscara Alpha (BMP/PNG/TGA)"
          : mode === "rgb"
            ? "Substituir canal RGB"
            : "Substituir textura completa",
      filters: [{ name: "Imagens", extensions: IMAGE_EXTENSIONS }],
    });
    if (typeof picked !== "string") return;
    try {
      const s = await txdApi.replaceTextureImage(selectedIndex, picked, mode);
      applyState(s, selectedIndex);
      notify(
        "ok",
        mode === "alpha"
          ? "Canal Alpha/Mask atualizado!"
          : mode === "rgb"
            ? "Canais RGB atualizados mantendo o Alpha!"
            : "Textura substituída!",
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleExportChannel = async (mode: "full" | "alpha") => {
    if (!txd || selectedIndex === null) return;
    const tex = txd.textures[selectedIndex];
    if (!tex) return;
    const dest = await save({
      title: mode === "alpha" ? "Exportar Máscara Alpha" : "Exportar Textura",
      defaultPath: mode === "alpha" ? `${tex.name}_alpha.png` : `${tex.name}.png`,
      filters: [
        { name: "PNG (com Alpha)", extensions: ["png"] },
        { name: "DirectDraw Surface (DDS / DXT)", extensions: ["dds"] },
        { name: "TGA (com Alpha)", extensions: ["tga"] },
        { name: "BMP", extensions: ["bmp"] },
        { name: "JPEG", extensions: ["jpg"] },
        { name: "TIFF", extensions: ["tiff"] },
      ],
    });
    if (!dest) return;
    try {
      await txdApi.exportTexture(selectedIndex, dest, mode);
      notify("ok", "Textura exportada com sucesso");
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleExportAll = async () => {
    if (!txd || txd.textures.length === 0) return;
    const dir = await open({
      title: "Escolha a pasta para exportar todas as texturas (PNG)",
      directory: true,
    });
    if (typeof dir !== "string") return;
    try {
      const count = await txdApi.exportAllTextures(dir, "png");
      notify("ok", `${count} texturas exportadas em PNG`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleOpenTextureWithArtCraft = async () => {
    if (selectedIndex === null) return;
    try {
      const res = await artcraftApi.openTxdTexture(selectedIndex);
      setArtcraftSession({
        texIndex: selectedIndex,
        textureName: res.texture_name,
        tempPngPath: res.temp_png_path,
        exeName: res.exe_name,
        lastConfirmedMtimeMs: res.initial_mtime_ms,
        pending: null,
      });
      notify(
        "ok",
        `Aberto '${res.texture_name}.png' no ${res.exe_name}! Ao salvar lá (Ctrl+S), a edição aparecerá aqui como pendente para você comparar Antes/Depois e confirmar.`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  // Automatically watch the ArtCraft temp PNG for saves (pending confirmation, never mutates TXD automatically)
  useEffect(() => {
    if (!artcraftSession) return;
    let cancelled = false;
    let busy = false;
    const targetMtime =
      artcraftSession.pending?.mtimeMs ?? artcraftSession.lastConfirmedMtimeMs;

    const timer = window.setInterval(async () => {
      if (cancelled || busy) return;
      busy = true;
      try {
        const st = await artcraftApi.pollFileStatus(
          artcraftSession.tempPngPath,
          targetMtime,
        );
        if (cancelled || !st.modified) return;
        const [before, after] = await Promise.all([
          txdApi.getTextureRgba(artcraftSession.texIndex, 0, "mixed"),
          artcraftApi.readPngRgba(artcraftSession.tempPngPath),
        ]);
        if (cancelled) return;
        setArtcraftSession((prev) =>
          prev && prev.tempPngPath === artcraftSession.tempPngPath
            ? {
                ...prev,
                pending: {
                  mtimeMs: st.mtime_ms,
                  before,
                  after,
                },
              }
            : prev,
        );
        notify(
          "ok",
          `Edição detectada no ${artcraftSession.exeName} para '${artcraftSession.textureName}' — compare Antes/Depois e confirme a importação.`,
        );
      } catch {
        // File may still be mid-save; next tick will read cleanly
      } finally {
        busy = false;
      }
    }, 750);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [
    artcraftSession?.tempPngPath,
    artcraftSession?.texIndex,
    artcraftSession?.lastConfirmedMtimeMs,
    artcraftSession?.pending?.mtimeMs,
    artcraftSession?.exeName,
    artcraftSession?.textureName,
    notify,
  ]);

  const handleConfirmArtCraftPending = async () => {
    if (!artcraftSession) return;
    try {
      const confirmedMtime =
        artcraftSession.pending?.mtimeMs ?? artcraftSession.lastConfirmedMtimeMs;
      const s = await txdApi.replaceTextureImage(
        artcraftSession.texIndex,
        artcraftSession.tempPngPath,
        "full",
      );
      applyState(s, artcraftSession.texIndex);
      setArtcraftSession((prev) =>
        prev
          ? {
              ...prev,
              lastConfirmedMtimeMs: confirmedMtime,
              pending: null,
            }
          : null,
      );
      notify(
        "ok",
        `Importação confirmada! '${artcraftSession.textureName}' atualizada a partir do ${artcraftSession.exeName}.`,
      );
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleDiscardArtCraftPending = () => {
    if (!artcraftSession?.pending) return;
    const skippedMtime = artcraftSession.pending.mtimeMs;
    setArtcraftSession((prev) =>
      prev
        ? {
            ...prev,
            lastConfirmedMtimeMs: skippedMtime,
            pending: null,
          }
        : null,
    );
    notify("ok", "Edição pendente do ArtCraft descartada (TXD mantido intacto).");
  };

  const handlePickArtCraftExe = async () => {
    const picked = await open({
      title: "Selecionar executável do ArtCraft / PhotoCraft (.exe)",
      filters: [{ name: "Executável Windows", extensions: ["exe"] }],
    });
    if (typeof picked !== "string") return;
    artcraftApi.setSavedCustomExe(picked);
    notify("ok", `Executável ArtCraft configurado: ${picked}`);
  };

  const handleApplyProps = async (input: UpdateTexturePropsInput) => {
    try {
      const s = await txdApi.updateTextureProperties(input);
      applyState(s, input.index);
      notify("ok", "Propriedades aplicadas");
    } catch (e) {
      notify("err", String(e));
    }
  };

  // Global keyboard shortcuts (Ctrl+O, Ctrl+S, Ctrl+Z, Ctrl+Y)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        handleOpenTxd();
      } else if (activeTab === "txd" && e.ctrlKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void handleSaveTxdPrimary();
      } else if (
        activeTab === "txd" &&
        e.ctrlKey &&
        !e.shiftKey &&
        e.key.toLowerCase() === "z"
      ) {
        if (txd?.can_undo) {
          e.preventDefault();
          txdApi.undo().then((s) => applyState(s)).catch(() => {});
        }
      } else if (
        activeTab === "txd" &&
        ((e.ctrlKey && e.key.toLowerCase() === "y") ||
          (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "z"))
      ) {
        if (txd?.can_redo) {
          e.preventDefault();
          txdApi.redo().then((s) => applyState(s)).catch(() => {});
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const selectedTexture =
    txd && selectedIndex !== null ? txd.textures[selectedIndex] ?? null : null;

  return (
    <div className="flex h-screen w-screen flex-col bg-zinc-950 text-zinc-100">
      {/* Top Studio Navigation Bar */}
      <header className="flex h-12 shrink-0 items-center justify-between border-b border-zinc-800 bg-zinc-900 px-3">
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => setActiveTab("home")}
            title="Tela inicial"
            aria-label="Tela inicial"
            className={`group flex shrink-0 items-center gap-2 rounded-lg py-0.5 pl-0.5 pr-2 text-left transition ${
              activeTab === "home" ? "bg-amber-500/10 ring-1 ring-amber-500/50" : "hover:bg-zinc-800/80"
            }`}
          >
            <img
              src={logoCamadas}
              alt=""
              className="h-7 w-7 rounded-lg shadow transition group-hover:brightness-110"
              draggable={false}
            />
            <div className="leading-tight">
              <div className="text-xs font-bold tracking-wide text-zinc-100">
                GTA Studio
              </div>
              <div className="text-[10px] text-zinc-400">
                RenderWare PC · v1.0
              </div>
            </div>
          </button>

          <div className="h-5 w-px bg-zinc-800" />

          {/* Unified workspace tabs */}
          <nav className="flex items-center gap-1 text-xs">
            {WORKSPACE_TOOLS.filter((t) => t.id !== "credits").map(({ id, label, Icon }) => {
              // "Desenvolvedores" fica só na tela inicial para não lotar a barra de abas.
              const ready = true;
              // Only the active tab shows its name; the others are icon-only with a tooltip,
              // so the bar fits without squeezing every label.
              const active = activeTab === id;
              return (
              <button
                key={id}
                onClick={() => setActiveTab(id)}
                title={label}
                aria-label={label}
                aria-current={active ? "page" : undefined}
                className={`flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-md py-1.5 font-medium transition ${
                  active
                    ? "bg-amber-500/15 px-2.5 text-amber-400"
                    : "px-2 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                }`}
              >
                <Icon className="h-4 w-4" />
                {active && label}
                {!ready && (
                  <span className="rounded bg-zinc-800 px-1 py-0.2 text-[9px] text-zinc-500">
                    Em breve
                  </span>
                )}
              </button>
              );
            })}
          </nav>
        </div>

        {/* Global GTA Folder, Batch & File actions */}
        <div className="flex items-center gap-1.5 text-xs">
          {/* Global Game Folder Selector */}
          {catalog?.root_dir ? (
            <div
              title={`Pasta Global do GTA: ${catalog.root_dir}`}
              className="flex items-center rounded-md border border-emerald-500/40 bg-emerald-500/10 text-[11px] text-emerald-300"
            >
              <button
                disabled={loadingGtaFolder}
                onClick={handlePickGlobalGtaFolder}
                className="flex items-center gap-1.5 px-2 py-1 font-medium hover:bg-emerald-500/15"
              >
                <FolderSearch className="h-3.5 w-3.5 shrink-0" />
                <span className="max-w-36 truncate font-mono">
                  {catalog.root_dir.split(/[/\\]/).filter(Boolean).pop() ?? catalog.game_name}
                </span>
              </button>
              <button
                onClick={handleResetGlobalGtaFolder}
                title="Desconectar Pasta do GTA"
                className="border-l border-emerald-500/30 px-1.5 py-1 text-emerald-400/80 hover:bg-emerald-500/20 hover:text-emerald-200"
              >
                <X className="h-3 w-3" />
              </button>
            </div>
          ) : (
            <button
              disabled={loadingGtaFolder}
              onClick={handlePickGlobalGtaFolder}
              title="Selecionar pasta global da instalação do GTA (III / VC / SA) para todas as telas"
              className="flex items-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/10 px-2.5 py-1.5 font-medium text-emerald-300 hover:bg-emerald-500/20 disabled:opacity-40"
            >
              <FolderSearch className="h-3.5 w-3.5" />
              {loadingGtaFolder ? "Indexando..." : "Pasta do GTA"}
            </button>
          )}

          <button
            onClick={() => setShowBatchModal(true)}
            className="flex items-center gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5 font-medium text-amber-300 hover:bg-amber-500/20"
          >
            <Layers className="h-3.5 w-3.5" />
            Em Massa
          </button>

          <button
            onClick={() => {
              setIntegrityCategory("all");
              setShowIntegrityModal(true);
            }}
            title="Comparar arquivos de data/, models/*.txd e áudio com a instalação original limpa (CRC-32)"
            className="flex items-center gap-1 rounded-md border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1.5 font-medium text-emerald-300 hover:bg-emerald-500/20"
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            Integridade
          </button>

          <div className="mx-0.5 h-4 w-px bg-zinc-800" />

          <button
            onClick={() => setShowNewModal(true)}
            className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-zinc-200 hover:border-zinc-700 hover:bg-zinc-800"
          >
            <FilePlus2 className="h-3.5 w-3.5 text-amber-400" />
            Novo TXD
          </button>
          <button
            onClick={handleOpenTxd}
            className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-zinc-200 hover:border-zinc-700 hover:bg-zinc-800"
          >
            <FolderOpen className="h-3.5 w-3.5 text-amber-400" />
            Abrir TXD
          </button>


          <div className="mx-0.5 h-4 w-px bg-zinc-800" />

          <button
            disabled={!txd?.can_undo}
            onClick={() => txdApi.undo().then((s) => applyState(s)).catch(() => {})}
            title="Desfazer (Ctrl+Z)"
            className="rounded p-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
          >
            <Undo2 className="h-3.5 w-3.5" />
          </button>
          <button
            disabled={!txd?.can_redo}
            onClick={() => txdApi.redo().then((s) => applyState(s)).catch(() => {})}
            title="Refazer (Ctrl+Y)"
            className="rounded p-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-30"
          >
            <Redo2 className="h-3.5 w-3.5" />
          </button>
          <LanguageSwitch />
        </div>
      </header>

      {/* Persistent Keep-Alive Workspace Area (preserves scroll, selection, cameras, maps & peds across all tabs) */}
      <div className="relative min-h-0 flex-1 overflow-hidden">
        {/* 0. Home / start screen */}
        {activeTab === "home" && (
          <div className="absolute inset-0 z-20">
            <HomeView
              tools={WORKSPACE_TOOLS}
              catalog={catalog}
              loadingGtaFolder={loadingGtaFolder}
              onOpenTool={(id) => {
                const tool = WORKSPACE_TOOLS.find((t) => t.id === id);
                if (tool) setActiveTab(tool.id);
              }}
              onPickGtaFolder={handlePickGlobalGtaFolder}
              onNewTxd={() => setShowNewModal(true)}
              onOpenTxd={handleOpenTxd}
              onIntegrity={() => {
                setIntegrityCategory("all");
                setShowIntegrityModal(true);
              }}
            />
          </div>
        )}
        {/* 1. IMG Explorer */}
        {visitedTabs.has("img") && (
          <div
            aria-hidden={activeTab !== "img"}
            className={
              activeTab === "img"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <ImgExplorerView
              img={img}
              catalog={catalog}
              tolerantMode={tolerantMode}
              gameImgFiles={catalog?.img_files ?? []}
              gameRootDir={catalog?.root_dir ?? null}
              onImgChange={setImg}
              onEditTxdFromImg={handleEditTxdFromImg}
              onViewDff3DFromImg={handleViewDff3DFromImg}
              onViewCol3DFromImg={handleViewCol3DFromImg}
              onOpenIfpFromImg={handleOpenIfpFromImg}
              onCheckDffFromImg={(entryIndex) =>
                catalogApi
                  .dffCheckImgEntry(entryIndex)
                  .then(setDffReport)
                  .catch((e) => notify("err", String(e)))
              }
              onViewIplFromImg={(entryIndex, name) =>
                catalogApi
                  .decompileIplFromImg(entryIndex)
                  .then((ipl) => setIplViewer({ title: name, ipl }))
                  .catch((e) => notify("err", String(e)))
              }
              onModLoaderSaved={handleModLoaderSaved}
              notify={notify}
            />
          </div>
        )}

        {/* 2. Editor TXD (includes its own secondary ribbon so other tabs never resize on switch) */}
        {visitedTabs.has("txd") && (
          <div
            aria-hidden={activeTab !== "txd"}
            className={
              activeTab === "txd"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <div className="flex h-9 shrink-0 items-center justify-between border-b border-zinc-800/80 bg-zinc-900/40 px-3 text-[11px]">
              <div className="flex items-center gap-2">
                {txd ? (
                  <>
                    {txd.img_origin ? (
                      <button
                        onClick={() => setActiveTab("img")}
                        title="Voltar ao IMG Explorer"
                        className="flex items-center gap-1 rounded border border-sky-500/40 bg-sky-500/10 px-2 py-0.5 font-mono font-semibold text-sky-300 hover:bg-sky-500/20"
                      >
                        <Archive className="h-3 w-3" />
                        {txd.img_origin.img_name} → {txd.img_origin.entry_name}
                        {txd.dirty ? " *" : ""}
                      </button>
                    ) : (
                      <span className="font-mono font-semibold text-zinc-200">
                        {txd.file_name}
                        {txd.dirty ? " *" : ""}
                      </span>
                    )}
                    <button
                      onClick={() => setShowVersionModal(true)}
                      className="flex items-center gap-1 rounded-full border border-amber-500/30 bg-amber-500/10 px-2.5 py-0.5 font-medium text-amber-300 hover:bg-amber-500/20"
                    >
                      <Settings2 className="h-3 w-3" />
                      {txd.game_preset} · {txd.rw_version} ({txd.rw_version_hex})
                    </button>
                {txdIsGameFile ? (
                  <>
                    <button
                      onClick={handleSaveTxdToModLoader}
                
                      title="Salvar uma cópia em modloader/gta-studio/ sem mexer nos arquivos do jogo (Ctrl+S)"
                      className="flex items-center gap-1 rounded bg-amber-500 px-2 py-0.5 font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-35"
                    >
                      <Package className="h-3 w-3" />
                      Salvar no ModLoader
                      {txd.dirty ? "*" : ""}
                    </button>
                    <button
                      onClick={() => void handleSaveTxdToGame()}
                
                      title="Gravar direto no arquivo original do jogo (pede confirmação)"
                      className="flex items-center gap-1 rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 text-zinc-300 hover:border-zinc-700 hover:bg-zinc-800 disabled:opacity-35"
                    >
                      <Save className="h-3 w-3" />
                      Salvar no jogo
                    </button>
                  </>
                ) : (
                  <button
                    onClick={() => void handleSave()}
                    title="Salvar neste arquivo (Ctrl+S)"
                    className="flex items-center gap-1 rounded bg-amber-500 px-2 py-0.5 font-semibold text-zinc-950 hover:bg-amber-400"
                  >
                    <Save className="h-3 w-3" />
                    Salvar
                    {txd.dirty ? "*" : ""}
                  </button>
                )}
                  </>
                ) : (
                  <span className="text-zinc-500">
                    Nenhum arquivo TXD aberto — abra um <code>.txd</code>, um <code>.img</code> no{" "}
                    <strong>IMG Explorer</strong> ou arraste arquivos para a janela.
                  </span>
                )}
              </div>

              <div className="flex items-center gap-1.5">
                {txd && (
                  <>
                    <button
                      onClick={handleSaveAs}
                      className="rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:bg-zinc-800"
                    >
                      Salvar Como...
                    </button>
                    <button
                      onClick={() =>
                        txdApi
                          .compressAllTextures(true)
                          .then((s) => {
                            applyState(s);
                            notify("ok", "Texturas POT configuradas para DXT1 / DXT5");
                          })
                          .catch((e) => notify("err", String(e)))
                      }
                      className="rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:border-amber-500/50 hover:text-amber-300"
                    >
                      Comprimir Todas (DXT1/5)
                    </button>
                    <button
                      onClick={() =>
                        txdApi
                          .decompressAllTextures()
                          .then((s) => {
                            applyState(s);
                            notify("ok", "Todas as texturas descomprimidas para 32-bit");
                          })
                          .catch((e) => notify("err", String(e)))
                      }
                      className="rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:bg-zinc-800"
                    >
                      Descomprimir
                    </button>
                    <button
                      onClick={() =>
                        txdApi
                          .generateAllMipmaps(true)
                          .then((s) => {
                            applyState(s);
                            notify("ok", "Mipmaps gerados nas texturas sugeridas (≥64px POT)");
                          })
                          .catch((e) => notify("err", String(e)))
                      }
                      className="flex items-center gap-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:border-amber-500/50 hover:text-amber-300"
                    >
                      <Sparkles className="h-3 w-3" />
                      Mipmaps Sugeridos
                    </button>
                    <button
                      onClick={() =>
                        txdApi
                          .zmodelerRenameAlphas()
                          .then((s) => {
                            applyState(s);
                            notify("ok", "Alphas renomeados no padrão ZModeler");
                          })
                          .catch((e) => notify("err", String(e)))
                      }
                      title="Renomeia máscaras alpha seguindo as regras do TXD Workshop / ZModeler"
                      className="flex items-center gap-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:bg-zinc-800"
                    >
                      <Wand2 className="h-3 w-3" />
                      Auto-Alpha
                    </button>
                    {selectedTexture &&
                      txdOriginalDiff?.changed.includes(selectedTexture.name.toLowerCase()) && (
                        <button
                          onClick={() =>
                            selectedIndex !== null &&
                            restoreSelectedTextureOriginal(selectedTexture.name, selectedIndex)
                          }
                          title={`Voltar '${selectedTexture.name}' para a versão ${
                            txdOriginalDiff.reference === "original"
                              ? "original do jogo (guardada antes da 1ª alteração do GTA Studio)"
                              : "do arquivo do jogo"
                          }`}
                          className="flex items-center gap-1 rounded border border-amber-500/50 bg-amber-500/15 px-2 py-0.5 font-medium text-amber-200 hover:bg-amber-500 hover:text-zinc-950"
                        >
                          <RotateCcw className="h-3 w-3" />
                          Restaurar textura original
                        </button>
                      )}
                    {txdOriginalDiff &&
                      (txdOriginalDiff.reference === "original" || txdOriginalDiff.reference === "disco") &&
                      txdOriginalDiff.changed.length +
                        txdOriginalDiff.added.length +
                        txdOriginalDiff.removed.length >
                        0 && (
                        <button
                          onClick={() =>
                            txdApi
                              .restoreAllOriginal()
                              .then((s) => {
                                applyState(s, 0);
                                notify("ok", "TXD inteiro voltou ao original do jogo. Salve para gravar (Ctrl+Z desfaz).");
                              })
                              .catch((e) => notify("err", String(e)))
                          }
                          title={`${txdOriginalDiff.changed.length} alterada(s), ${txdOriginalDiff.added.length} nova(s), ${txdOriginalDiff.removed.length} removida(s) em relação ao original`}
                          className="flex items-center gap-1 rounded border border-amber-500/30 bg-zinc-900 px-2 py-0.5 text-amber-300 hover:bg-amber-500/15"
                        >
                          <RotateCcw className="h-3 w-3" />
                          TXD original
                        </button>
                      )}
                    <button
                      onClick={handleExportAll}
                      className="flex items-center gap-1 rounded border border-zinc-800 bg-zinc-900 px-2 py-0.5 text-zinc-300 hover:bg-zinc-800"
                    >
                      <Download className="h-3 w-3" />
                      Exportar Todas
                    </button>
                  </>
                )}

                <label
                  title="Deserialize without blocklengths (Magic.TXD)"
                  className="ml-2 flex items-center gap-1 text-zinc-400"
                >
                  <input
                    type="checkbox"
                    checked={tolerantMode}
                    onChange={(e) => setTolerantMode(e.target.checked)}
                    className="accent-amber-500"
                  />
                  Tolerante
                </label>
              </div>
            </div>

            <main className="flex min-h-0 flex-1 overflow-hidden">
              <TextureList
                textures={txd?.textures ?? []}
                selectedIndex={selectedIndex}
                revision={revision}
                activeTxdPath={txd?.file_path ?? null}
                modifiedNames={txdOriginalDiff?.changed ?? []}
                addedNames={
                  txdOriginalDiff && txdOriginalDiff.reference !== "nenhum" ? txdOriginalDiff.added : []
                }
                standaloneTxds={catalog?.standalone_txds ?? []}
                onOpenStandaloneTxd={handleOpenTxdPath}
                onSelect={(idx) => {
                  setSelectedIndex(idx);
                  setMipLevel(0);
                }}
                onAdd={handlePickAddImage}
                onDelete={(idx) =>
                  txdApi
                    .removeTexture(idx)
                    .then((s) => {
                      applyState(s, Math.max(0, idx - 1));
                      notify("ok", "Textura removida");
                    })
                    .catch((e) => notify("err", String(e)))
                }
                onDuplicate={(idx) =>
                  txdApi
                    .duplicateTexture(idx)
                    .then((s) => {
                      applyState(s, idx + 1);
                      notify("ok", "Textura duplicada");
                    })
                    .catch((e) => notify("err", String(e)))
                }
                onMoveUp={(idx) =>
                  txdApi
                    .reorderTexture(idx, idx - 1)
                    .then((s) => applyState(s, idx - 1))
                    .catch(() => {})
                }
                onMoveDown={(idx) =>
                  txdApi
                    .reorderTexture(idx, idx + 1)
                    .then((s) => applyState(s, idx + 1))
                    .catch(() => {})
                }
              />

              <TextureCanvas
                texture={selectedTexture}
                revision={revision}
                viewMode={viewMode}
                onViewModeChange={setViewMode}
                mipLevel={mipLevel}
                onMipLevelChange={setMipLevel}
                onImportChannel={handleImportChannel}
                onExportChannel={handleExportChannel}
                onFlipVertical={() => {
                  if (selectedIndex === null) return;
                  txdApi
                    .flipTextureVertical(selectedIndex)
                    .then((s) => {
                      applyState(s, selectedIndex);
                      notify("ok", "Textura invertida verticalmente");
                    })
                    .catch((e) => notify("err", String(e)));
                }}
                onResizeOpen={() => setShowResizeModal(true)}
                artcraftSession={artcraftSession}
                onOpenWithArtCraft={handleOpenTextureWithArtCraft}
                onConfirmArtCraftPending={handleConfirmArtCraftPending}
                onDiscardArtCraftPending={handleDiscardArtCraftPending}
                onJumpToArtCraftTexture={(idx) => {
                  setSelectedIndex(idx);
                  setMipLevel(0);
                }}
                onPickArtCraftExe={handlePickArtCraftExe}
              />

              <PropertiesPanel
                texture={selectedTexture}
                onApply={handleApplyProps}
                onGenerateMipmaps={(idx) =>
                  txdApi
                    .generateMipmaps(idx)
                    .then((s) => {
                      applyState(s, idx);
                      notify("ok", "Cadeia de mipmaps gerada");
                    })
                    .catch((e) => notify("err", String(e)))
                }
                onClearMipmaps={(idx) =>
                  txdApi
                    .clearMipmaps(idx)
                    .then((s) => {
                      applyState(s, idx);
                      setMipLevel(0);
                      notify("ok", "Mipmaps removidos");
                    })
                    .catch((e) => notify("err", String(e)))
                }
              />
            </main>
          </div>
        )}

        {/* 3. Catálogo IDs */}
        {visitedTabs.has("catalog") && (
          <div
            aria-hidden={activeTab !== "catalog"}
            className={
              activeTab === "catalog"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <CatalogView
              catalog={catalog}
              img={img}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onResetGlobalGtaFolder={handleResetGlobalGtaFolder}
              onOpenImgPath={(p) =>
                imgApi
                  .openImg(p)
                  .then((s) => {
                    setImg(s);
                    setActiveTab("img");
                    notify("ok", `Aberto ${s.img_name} (${s.entry_count} arquivos)`);
                  })
                  .catch((e) => notify("err", String(e)))
              }
              onEditTxdFromImg={handleEditTxdFromImg}
              onViewDff3DFromImg={handleViewDff3DFromImg}
              onOpenModel3DGlobal={(modelName, txdName) =>
                regionApi
                  .openModelInViewport(modelName, txdName)
                  .then((s) => {
                    setViewportScene(s);
                    setActiveTab("viewport3d");
                    const found = s.textures.filter((t) => t.found).length;
                    notify(
                      "ok",
                      `3D: ${s.dff_name} (${s.total_triangles.toLocaleString()} tris · ${found}/${s.textures.length} texturas)`,
                    );
                  })
                  .catch((e) => notify("err", String(e)))
              }
              onOpenTxdGlobal={(txdName) =>
                regionApi
                  .openTxdInEditor(txdName, tolerantMode)
                  .then((s) => {
                    applyState(s, s.textures.length > 0 ? 0 : null);
                    setActiveTab("txd");
                    setMipLevel(0);
                    notify("ok", `Editando ${s.file_name} (${s.textures.length} texturas)`);
                  })
                  .catch((e) => notify("err", String(e)))
              }
              onRunDffCheckFile={async () => {
                const picked = await open({
                  title: "Selecionar arquivo DFF para DFF Checker",
                  filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
                });
                if (typeof picked !== "string") return;
                catalogApi
                  .dffCheckFile(picked)
                  .then(setDffReport)
                  .catch((e) => notify("err", String(e)));
              }}
              onOpenIplFile={async () => {
                const picked = await open({
                  title: "Selecionar arquivo IPL (Texto ou Binário bnry)",
                  filters: [{ name: "GTA IPL", extensions: ["ipl"] }],
                });
                if (typeof picked !== "string") return;
                const fname = picked.split(/[/\\]/).pop() ?? picked;
                catalogApi
                  .decompileIplFile(picked)
                  .then((ipl) => setIplViewer({ title: fname, ipl }))
                  .catch((e) => notify("err", String(e)));
              }}
              notify={notify}
            />
          </div>
        )}

        {/* 4. Regiões 3D */}
        {visitedTabs.has("regions") && (
          <div
            aria-hidden={activeTab !== "regions"}
            className={
              activeTab === "regions"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <RegionCatalogView
              catalog={catalog}
              img={img}
              tolerantMode={tolerantMode}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onOpenImgFile={async () => {
                const picked = await open({
                  title: "Abrir arquivo IMG (ex.: gta3.img)",
                  filters: [{ name: "GTA IMG Archive", extensions: ["img", "dir"] }],
                });
                if (typeof picked !== "string") return;
                imgApi
                  .openImg(picked)
                  .then((s) => {
                    setImg(s);
                    notify("ok", `Aberto IMG: ${s.img_name} (${s.entry_count} arquivos) — miniaturas 3D liberadas!`);
                  })
                  .catch((e) => notify("err", String(e)));
              }}
              onOpenInViewport3D={(s) => {
                setViewportScene(s);
                setActiveTab("viewport3d");
                const found = s.textures.filter((t) => t.found).length;
                notify(
                  "ok",
                  `3D: ${s.dff_name} (${s.total_triangles.toLocaleString()} tris · ${found}/${s.textures.length} texturas)`,
                );
              }}
              onOpenTxdInEditor={(s) => {
                applyState(s, s.textures.length > 0 ? 0 : null);
                setActiveTab("txd");
                setMipLevel(0);
                notify(
                  "ok",
                  `Editando ${s.file_name} (${s.textures.length} texturas) — Ctrl+S salva direto no IMG`,
                );
              }}
              notify={notify}
            />
          </div>
        )}

        {/* Editor de Paths (nodes*.dat) */}
        {visitedTabs.has("paths") && (
          <div
            aria-hidden={activeTab !== "paths"}
            className={
              activeTab === "paths"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <PathEditorView isActive={activeTab === "paths"} catalog={catalog} notify={notify} />
          </div>
        )}

        {/* 5. Editor Mapa (MEd) */}
        {visitedTabs.has("map") && (
          <div
            aria-hidden={activeTab !== "map"}
            className={
              activeTab === "map"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <MapEditorView
              isActive={activeTab === "map"}
              catalog={catalog}
              img={img}
              tolerantMode={tolerantMode}
              loadingGtaFolder={loadingGtaFolder}
              onCatalogChange={setCatalog}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onModLoaderSaved={handleModLoaderSaved}
              onOpenModelInViewport={async (modelName, txdName, preferModLoader) => {
                try {
                  const s = await regionApi.openModelInViewport(modelName, txdName, preferModLoader);
                  setViewportScene(s);
                  setActiveTab("viewport3d");
                  const found = s.textures.filter((t) => t.found).length;
                  notify(
                    "ok",
                    `3D: ${s.dff_name} (${s.total_triangles.toLocaleString()} tris · ${found}/${s.textures.length} texturas)`,
                  );
                } catch (e) {
                  notify("err", String(e));
                }
              }}
              onOpenModLoaderFile={async (kind, path) => {
                try {
                  if (kind === "txd") {
                    await handleOpenTxdPath(path);
                  } else if (kind === "img") {
                    const opened = await imgApi.openImg(path);
                    setImg(opened);
                    setActiveTab("img");
                    notify("ok", `Aberto ${opened.img_name} (${opened.entry_count} arquivos)`);
                  } else if (kind === "dff") {
                    const s = await viewportApi.loadDffFile(path);
                    setViewportScene(s);
                    setActiveTab("viewport3d");
                    const found = s.textures.filter((t) => t.found).length;
                    notify("ok", `3D: ${s.dff_name} (${found}/${s.textures.length} texturas)`);
                  } else {
                    const s = await viewportApi.loadColFile(path);
                    setViewportScene(s);
                    setActiveTab("viewport3d");
                    notify("ok", `Colisão carregada: ${s.col_source} (${s.col_models.length} modelo(s))`);
                  }
                } catch (e) {
                  notify("err", String(e));
                }
              }}
              notify={notify}
            />
          </div>
        )}

        {/* 6. Viewport 3D */}
        {visitedTabs.has("viewport3d") && (
          <div
            aria-hidden={activeTab !== "viewport3d"}
            className={
              activeTab === "viewport3d"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <Viewport3DView
              isActive={activeTab === "viewport3d"}
              scene={viewportScene}
              txdRevision={revision}
              txd={txd}
              onTxdState={(next) => applyState(next)}
              onSaveTxdOriginal={handleSave}
              onSaveTxdModLoader={handleSaveTxdToModLoader}
              onSceneChange={setViewportScene}
              onModLoaderSaved={handleModLoaderSaved}
              notify={notify}
            />
          </div>
        )}

        {/* 7. Animações IFP */}
        {visitedTabs.has("ifp") && (
          <div
            aria-hidden={activeTab !== "ifp"}
            className={
              activeTab === "ifp"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <IfpStudioView
              isActive={activeTab === "ifp"}
              ifp={ifp}
              catalog={catalog}
              scene={viewportScene}
              img={img}
              txdRevision={revision}
              onIfpChange={setIfp}
              onSceneChange={setViewportScene}
              onModLoaderSaved={handleModLoaderSaved}
              notify={notify}
            />
          </div>
        )}

        {/* 8. Estúdio de Áudio (SFX & Streams) */}
        {visitedTabs.has("audio") && (
          <div
            aria-hidden={activeTab !== "audio"}
            className={
              activeTab === "audio"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <AudioStudioView
              isActive={activeTab === "audio"}
              gtaRootDir={catalog?.root_dir ?? null}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onModLoaderSaved={handleModLoaderSaved}
              onOpenIntegrity={(cat) => {
                setIntegrityCategory(cat);
                setShowIntegrityModal(true);
              }}
              notify={notify}
            />
          </div>
        )}

        {/* 9. Editor da Pasta Data (cargrp, pedgrp, configs) */}
        {visitedTabs.has("data") && (
          <div
            aria-hidden={activeTab !== "data"}
            className={
              activeTab === "data"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <DataEditorView
              isActive={activeTab === "data"}
              catalog={catalog}
              img={img}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onModLoaderSaved={handleModLoaderSaved}
              onOpenIntegrity={(cat) => {
                setIntegrityCategory(cat);
                setShowIntegrityModal(true);
              }}
              notify={notify}
            />
          </div>
        )}

        {/* 9b. Garagem 3D Interativa (Showroom + Pintura + Peças + Handling) */}
        {visitedTabs.has("garage") && (
          <div
            aria-hidden={activeTab !== "garage"}
            className={
              activeTab === "garage"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <GarageStudioView
              onOpenTxdFile={(p) => void handleOpenTxdPath(p)}
              isActive={activeTab === "garage"}
              catalog={catalog}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onModLoaderSaved={handleModLoaderSaved}
              notify={notify}
              onOpenTxdGlobal={(txdName) =>
                regionApi
                  .openTxdInEditor(txdName, tolerantMode)
                  .then((s) => {
                    applyState(s, s.textures.length > 0 ? 0 : null);
                    setActiveTab("txd");
                    setMipLevel(0);
                    notify("ok", `Editando ${s.file_name} (${s.textures.length} texturas)`);
                  })
                  .catch((e) => notify("err", String(e)))
              }
            />
          </div>
        )}

        {/* 10. Editor de Legendas & Textos GXT */}
        {visitedTabs.has("gxt") && (
          <div
            aria-hidden={activeTab !== "gxt"}
            className={
              activeTab === "gxt"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <GxtEditorView
              isActive={activeTab === "gxt"}
              catalog={catalog}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onModLoaderSaved={handleModLoaderSaved}
              notify={notify}
            />
          </div>
        )}

        {/* 10b. Editor de Savegames & Backups */}
        {visitedTabs.has("savegame") && (
          <div
            aria-hidden={activeTab !== "savegame"}
            className={
              activeTab === "savegame"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <SaveGameEditorView
              isActive={activeTab === "savegame"}
              notify={notify}
            />
          </div>
        )}

        {/* 10. Modo Diretor (Editor Cinemático / SFM para GTA SA) */}
        {visitedTabs.has("director") && (
          <div
            aria-hidden={activeTab !== "director"}
            className={
              activeTab === "director"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <DirectorModeView
              isActive={activeTab === "director"}
              catalog={catalog}
              img={img}
              tolerantMode={tolerantMode}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              bridgeQueue={bridgeQueue}
              onConsumeBridgeReq={(id) =>
                setBridgeQueue((prev) => prev.filter((r) => r.id !== id))
              }
              notify={notify}
            />
          </div>
        )}

        {/* 10c. Gerenciador de Effects (effects.fxp + effectsPC.txd) */}
        {visitedTabs.has("effects") && (
          <div
            aria-hidden={activeTab !== "effects"}
            className={
              activeTab === "effects"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <EffectsStudioView
              isActive={activeTab === "effects"}
              gtaRoot={catalog?.root_dir ?? null}
              notify={notify}
            />
          </div>
        )}

        {/* 10. Gestão do ModLoader */}
        {visitedTabs.has("modloader") && (
          <div
            aria-hidden={activeTab !== "modloader"}
            className={
              activeTab === "modloader"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <ModLoaderManagerView
              isActive={activeTab === "modloader"}
              gtaRootDir={catalog?.root_dir ?? null}
              loadingGtaFolder={loadingGtaFolder}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              onOpenFileInStudio={handleOpenHistoryTarget}
              notify={notify}
            />
          </div>
        )}

        {/* 11. MCP Studio (Integração com Agentes de IA) */}
        {visitedTabs.has("mcp") && (
          <div
            aria-hidden={activeTab !== "mcp"}
            className={
              activeTab === "mcp"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <McpStudioView
              catalog={catalog}
              onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
              notify={notify}
            />
          </div>
        )}

        {/* 12. Estúdio de Rigging, Esqueletos & Modelagem 3D (DFF + SkinPLG + COL3) */}
        {visitedTabs.has("rigging") && (
          <div
            aria-hidden={activeTab !== "rigging"}
            className={
              activeTab === "rigging"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <RiggingStudioView catalog={catalog} onToast={notify} />
          </div>
        )}

        {/* 9. Histórico de Alterações & Log */}
        {visitedTabs.has("history") && (
          <div
            aria-hidden={activeTab !== "history"}
            className={
              activeTab === "history"
                ? "absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden visible opacity-100 pointer-events-auto"
                : "absolute inset-0 z-0 flex min-h-0 flex-col overflow-hidden invisible opacity-0 pointer-events-none"
            }
          >
            <HistoryView
              isActive={activeTab === "history"}
              gtaRootDir={catalog?.root_dir ?? null}
              onOpenTargetInStudio={handleOpenHistoryTarget}
              notify={notify}
            />
          </div>
        )}

        {/* 10. Desenvolvedores & agradecimentos */}
        {activeTab === "credits" && (
          <div className="absolute inset-0 z-10 flex min-h-0 flex-col overflow-hidden">
            <CreditsView />
          </div>
        )}
      </div>

      {/* Warnings & Toast Footer */}
      {(toast || (txd && txd.warnings.length > 0)) && (
        <div className="flex items-center justify-between border-t border-zinc-800 bg-zinc-900 px-4 py-1.5 text-xs">
          <div className="flex items-center gap-2">
            {txd && txd.warnings.length > 0 && (
              <span className="flex items-center gap-1 text-amber-400">
                <AlertTriangle className="h-3.5 w-3.5" />
                {txd.warnings.length} aviso(s): {txd.warnings[0]}
              </span>
            )}
          </div>
          {toast && (
            <span
              className={
                toast.kind === "err" ? "font-medium text-rose-400" : "text-emerald-400"
              }
            >
              {toast.text}
            </span>
          )}
        </div>
      )}

      {/* Modals */}
      {showNewModal && (
        <VersionModal
          title="Novo Dicionário TXD"
          confirmLabel="Criar TXD"
          presets={presets}
          onConfirm={(plat, ver) => {
            setShowNewModal(false);
            txdApi
              .newTxd(plat, ver)
              .then((s) => {
                applyState(s, null);
                setActiveTab("txd");
                setMipLevel(0);
                notify("ok", `Novo TXD criado (${s.game_preset})`);
              })
              .catch((e) => notify("err", String(e)));
          }}
          onClose={() => setShowNewModal(false)}
        />
      )}

      {showVersionModal && txd && (
        <VersionModal
          title="Configurar Versão / Plataforma do TXD"
          confirmLabel="Aplicar Versão"
          presets={presets}
          initialPlatformId={txd.platform_id}
          initialVersion={txd.rw_version}
          onConfirm={(plat, ver) => {
            setShowVersionModal(false);
            txdApi
              .setTxdVersion(plat, ver)
              .then((s) => {
                applyState(s);
                notify("ok", `Versão alterada para ${s.game_preset} (${s.rw_version})`);
              })
              .catch((e) => notify("err", String(e)));
          }}
          onClose={() => setShowVersionModal(false)}
        />
      )}

      {pendingAddPath && (
        <AddTextureModal
          filePath={pendingAddPath}
          onConfirm={handleConfirmAdd}
          onClose={() => setPendingAddPath(null)}
        />
      )}

      {showResizeModal && selectedTexture && (
        <ResizeModal
          currentWidth={selectedTexture.width}
          currentHeight={selectedTexture.height}
          onConfirm={(w, h) => {
            setShowResizeModal(false);
            txdApi
              .resizeTexture(selectedTexture.index, w, h)
              .then((s) => {
                applyState(s, selectedTexture.index);
                notify("ok", `Redimensionado para ${w}×${h}`);
              })
              .catch((e) => notify("err", String(e)));
          }}
          onClose={() => setShowResizeModal(false)}
        />
      )}

      {showBatchModal && (
        <BatchToolsModal
          presets={presets}
          tolerantMode={tolerantMode}
          onClose={() => setShowBatchModal(false)}
        />
      )}

      {dffReport && (
        <DffCheckerModal
          report={dffReport}
          onClose={() => setDffReport(null)}
        />
      )}

      {iplViewer && (
        <IplViewerModal
          title={iplViewer.title}
          ipl={iplViewer.ipl}
          onClose={() => setIplViewer(null)}
          notify={notify}
        />
      )}

      <GameWriteConfirmHost onOpenBackups={() => setActiveTab("history")} />

      <UpdateNotice />

      {modloaderPrompt && (
        <ModLoaderInstallModal
          result={modloaderPrompt}
          onClose={() => setModloaderPrompt(null)}
          notify={notify}
        />
      )}

      <IntegrityComparatorModal
        isOpen={showIntegrityModal}
        onClose={() => setShowIntegrityModal(false)}
        catalog={catalog}
        initialCategory={integrityCategory}
        onPickGlobalGtaFolder={handlePickGlobalGtaFolder}
        notify={notify}
      />
    </div>
  );
}
export default App;
