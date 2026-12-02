import { useEffect, useMemo, useRef, useState } from "react";
import { open, save } from "../i18n/dialog";
import {
  Archive,
  Box,
  Car,
  CheckSquare,
  Contrast,
  Crosshair,
  Database,
  FileCode2,
  FlipVertical2,
  FolderSearch,
  Image as ImageIcon,
  Link2,
  Loader2,
  RotateCcw,
  Search,
  User,
  Wrench,
} from "lucide-react";
import { catalogApi } from "../api/catalogApi";
import type {
  CatalogModel,
  GameCatalog,
  ModelCategory,
  TxdRelationInfo,
} from "../types/catalog";
import type { ImgState } from "../types/img";
import {
  type AdaptiveBgTone,
  adaptiveThumbBgClass,
  adaptiveThumbBgLabel,
  isometricThumbRenderer,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

const ROW_HEIGHT = 56;
const OVERSCAN = 8;

const DEFAULT_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

type BgModeSetting = "auto" | AdaptiveBgTone;

function CategoryFallbackIcon({ category, className }: { category: ModelCategory; className?: string }) {
  switch (category) {
    case "Ped":
      return <User className={className} />;
    case "Vehicle":
      return <Car className={className} />;
    case "Weapon":
      return <Crosshair className={className} />;
    case "VehMod":
      return <Wrench className={className} />;
    default:
      return <Box className={className} />;
  }
}

interface CatalogModelThumbProps {
  model: CatalogModel;
  canRender3D: boolean;
  cacheEpoch: number;
  bgMode: BgModeSetting;
  size: "row" | "inspector";
}

function CatalogModelThumb({
  model,
  canRender3D,
  cacheEpoch,
  bgMode,
  size,
}: CatalogModelThumbProps) {
  const key = isometricThumbRenderer.makeKey(
    model.model_name,
    model.txd_name,
    DEFAULT_THUMB_OPTS,
    cacheEpoch,
  );
  const cachedInit = canRender3D ? isometricThumbRenderer.getCachedResult(key) ?? null : null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle",
  );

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

    let cancelled = false;
    setThumb(null);
    setStatus("loading");

    // Small debounce on list rows so fast scrolling doesn't flood the WebGL queue
    const delayMs = size === "inspector" ? 0 : 65;
    const timer = window.setTimeout(() => {
      if (cancelled) return;
      isometricThumbRenderer
        .requestThumbnailWithContrast(
          model.model_name,
          model.txd_name,
          DEFAULT_THUMB_OPTS,
          cacheEpoch,
        )
        .then((res) => {
          if (cancelled) return;
          setThumb(res);
          setStatus("ready");
        })
        .catch(() => {
          if (cancelled) return;
          setStatus("missing");
        });
    }, delayMs);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      isometricThumbRenderer.cancelQueued(key);
    };
  }, [canRender3D, key, model.model_name, model.txd_name, cacheEpoch, size]);

  const effectiveTone: AdaptiveBgTone =
    bgMode === "auto" ? (thumb?.bgTone ?? "dark") : bgMode;
  const bgCls =
    status === "ready" && thumb
      ? adaptiveThumbBgClass(effectiveTone)
      : "border-zinc-800 bg-zinc-900/90";
  const imgDropShadow =
    effectiveTone === "light"
      ? "drop-shadow-[0_1px_2px_rgba(0,0,0,0.45)]"
      : "drop-shadow-[0_1px_2px_rgba(255,255,255,0.14)]";

  if (size === "inspector") {
    return (
      <div
        className={`relative flex h-44 w-full items-center justify-center overflow-hidden rounded-lg border transition-colors ${bgCls}`}
      >
        {status === "ready" && thumb ? (
          <>
            <img
              src={thumb.dataUrl}
              alt={model.model_name}
              draggable={false}
              className={`h-full w-full object-contain p-2 ${imgDropShadow}`}
            />
            <span className="absolute bottom-1.5 right-1.5 rounded bg-zinc-950/80 px-1.5 py-0.5 font-mono text-[9px] text-zinc-200 backdrop-blur">
              {bgMode === "auto"
                ? adaptiveThumbBgLabel(thumb.bgTone)
                : `Fundo: ${bgMode}`}
            </span>
          </>
        ) : status === "loading" ? (
          <div className="flex flex-col items-center gap-1.5 text-[11px] text-zinc-400">
            <Loader2 className="h-5 w-5 animate-spin text-amber-400" />
            <span>Renderizando miniatura 3D...</span>
          </div>
        ) : (
          <div className="flex flex-col items-center gap-1 text-[11px] text-zinc-500">
            <CategoryFallbackIcon category={model.category} className="h-7 w-7 text-zinc-700" />
            <span>
              {canRender3D
                ? "DFF não encontrado nos IMGs"
                : "Carregue a Pasta do GTA para ver miniaturas 3D"}
            </span>
          </div>
        )}
      </div>
    );
  }

  return (
    <div
      title={
        status === "ready" && thumb
          ? `${model.model_name}.dff — ${adaptiveThumbBgLabel(effectiveTone)}`
          : `${model.model_name}.dff`
      }
      className={`relative flex h-11 w-11 shrink-0 items-center justify-center overflow-hidden rounded-md border transition-colors ${bgCls}`}
    >
      {status === "ready" && thumb ? (
        <img
          src={thumb.dataUrl}
          alt={model.model_name}
          draggable={false}
          className={`h-full w-full object-contain p-0.5 transition duration-150 group-hover:scale-110 ${imgDropShadow}`}
        />
      ) : status === "loading" ? (
        <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-500/70" />
      ) : (
        <CategoryFallbackIcon
          category={model.category}
          className={`h-4 w-4 ${status === "missing" ? "text-zinc-700" : "text-zinc-600"}`}
        />
      )}
    </div>
  );
}

const CATEGORY_LABELS: Record<ModelCategory, string> = {
  Ped: "Pedestre",
  Vehicle: "Veículo",
  Weapon: "Arma",
  VehMod: "Tuning",
  Object: "Objeto",
  TimeObject: "TOBJ",
  AnimObject: "Anim",
  Hier: "Cutscene",
};

const CATEGORY_COLORS: Record<ModelCategory, string> = {
  Ped: "bg-purple-500/15 text-purple-300",
  Vehicle: "bg-amber-500/15 text-amber-300",
  Weapon: "bg-rose-500/15 text-rose-300",
  VehMod: "bg-orange-500/15 text-orange-300",
  Object: "bg-sky-500/15 text-sky-300",
  TimeObject: "bg-indigo-500/15 text-indigo-300",
  AnimObject: "bg-emerald-500/15 text-emerald-300",
  Hier: "bg-zinc-700/60 text-zinc-300",
};

interface CatalogViewProps {
  catalog: GameCatalog | null;
  img: ImgState | null;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  onResetGlobalGtaFolder: () => void;
  onOpenImgPath: (path: string) => void;
  onEditTxdFromImg: (entryIndex: number) => void;
  onViewDff3DFromImg: (entryIndex: number) => void;
  onOpenModel3DGlobal: (modelName: string, txdName: string) => void;
  onOpenTxdGlobal: (txdName: string) => void;
  onRunDffCheckFile: () => void;
  onOpenIplFile: () => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

export function CatalogView({
  catalog,
  img,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  onResetGlobalGtaFolder,
  onOpenImgPath,
  onEditTxdFromImg,
  onViewDff3DFromImg,
  onOpenModel3DGlobal,
  onOpenTxdGlobal,
  onRunDffCheckFile,
  onOpenIplFile,
  notify,
}: CatalogViewProps) {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<ModelCategory | "ALL">("ALL");
  const [selectedModel, setSelectedModel] = useState<CatalogModel | null>(null);
  const [txdRel, setTxdRel] = useState<TxdRelationInfo | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [bgMode, setBgMode] = useState<BgModeSetting>("auto");
  const [cacheEpoch, setCacheEpoch] = useState(0);
  const viewportRef = useRef<HTMLDivElement | null>(null);

  const canRender3D = Boolean(img || (catalog && catalog.img_paths.length > 0));

  useEffect(() => {
    setCacheEpoch((e) => e + 1);
  }, [catalog?.root_dir, img?.img_path]);

  useEffect(() => {
    if (!selectedModel) {
      setTxdRel(null);
      return;
    }
    catalogApi
      .resolveTxdRelations(selectedModel.txd_name)
      .then(setTxdRel)
      .catch(() => setTxdRel(null));
  }, [selectedModel, catalog]);

  const counts = useMemo(() => {
    const map: Record<string, number> = {
      ALL: 0,
      Ped: 0,
      Vehicle: 0,
      Weapon: 0,
      VehMod: 0,
      Object: 0,
      TimeObject: 0,
      AnimObject: 0,
      Hier: 0,
    };
    if (!catalog) return map;
    map.ALL = catalog.models.length;
    for (const m of catalog.models) {
      map[m.category] = (map[m.category] ?? 0) + 1;
    }
    return map;
  }, [catalog]);

  const filtered = useMemo(() => {
    if (!catalog) return [] as CatalogModel[];
    const q = query.trim().toLowerCase();
    return catalog.models.filter((m) => {
      if (category !== "ALL" && m.category !== category) return false;
      if (!q) return true;
      return (
        String(m.id).includes(q) ||
        m.model_name.toLowerCase().includes(q) ||
        m.txd_name.toLowerCase().includes(q) ||
        (m.game_display_name?.toLowerCase().includes(q) ?? false) ||
        (m.anim_group?.toLowerCase().includes(q) ?? false) ||
        (m.handling_id?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [catalog, query, category]);

  const handleFlipDffUvs = async () => {
    const src = await open({
      title: "Selecionar DFF para inverter UVs (UV Flip)",
      filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
    });
    if (typeof src !== "string") return;
    const dst = await save({
      title: "Salvar DFF com UVs invertidas",
      defaultPath: src,
      filters: [{ name: "RenderWare DFF", extensions: ["dff"] }],
    });
    if (!dst) return;
    try {
      const count = await catalogApi.dffFlipUvs(src, dst);
      notify("ok", `UV Flip aplicado com sucesso (${count.toLocaleString()} coordenadas V invertidas)`);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const findEntryInOpenImg = (fileName: string): number | null => {
    if (!img) return null;
    const target = fileName.toLowerCase();
    const found = img.entries.find((e) => e.name.toLowerCase() === target);
    return found ? found.index : null;
  };

  const viewportHeight = viewportRef.current?.clientHeight ?? 600;
  const startIdx = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const visibleCount = Math.ceil(viewportHeight / ROW_HEIGHT) + OVERSCAN * 2;
  const endIdx = Math.min(filtered.length, startIdx + visibleCount);
  const visibleRows = filtered.slice(startIdx, endIdx);

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950">
      {/* Top Catalog Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/50 px-3 py-2 text-xs">
        <div className="flex items-center gap-2">
          <button
            disabled={loadingGtaFolder}
            onClick={onPickGlobalGtaFolder}
            className="flex items-center gap-1.5 rounded-md bg-amber-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-40"
          >
            <FolderSearch className="h-3.5 w-3.5" />
            {loadingGtaFolder
              ? "Indexando pasta GTA..."
              : catalog?.root_dir
                ? "Trocar Pasta do GTA"
                : "Carregar Pasta do GTA (III/VC/SA)"}
          </button>
          {catalog && !catalog.is_offline_fallback && (
            <button
              onClick={onResetGlobalGtaFolder}
              title="Desconectar Pasta do GTA e voltar para base offline"
              className="rounded border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <RotateCcw className="h-3.5 w-3.5" />
            </button>
          )}
          {catalog && (
            <div className="flex items-center gap-2 text-zinc-300">
              <span className="flex items-center gap-1 rounded bg-zinc-800 px-2 py-0.5 font-medium text-amber-300">
                <Database className="h-3 w-3" />
                {catalog.game_name}
              </span>
              <span className="text-[11px] text-zinc-400">
                {catalog.models.length.toLocaleString()} modelos · {catalog.ide_files_loaded} IDEs ·{" "}
                {Object.keys(catalog.txd_parents).length} heranças <code>txdp</code>
              </span>
            </div>
          )}
        </div>

        {/* Modder Tools: DFF Checker, UV Flip, Binary IPL */}
        <div className="flex items-center gap-1.5">
          <button
            onClick={onRunDffCheckFile}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 font-medium text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
          >
            <CheckSquare className="h-3.5 w-3.5 text-emerald-400" />
            DFF Checker
          </button>
          <button
            onClick={handleFlipDffUvs}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 font-medium text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
          >
            <FlipVertical2 className="h-3.5 w-3.5 text-sky-400" />
            UV Flip DFF
          </button>
          <button
            onClick={onOpenIplFile}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 font-medium text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
          >
            <FileCode2 className="h-3.5 w-3.5 text-purple-400" />
            Abrir IPL Binário
          </button>
        </div>
      </div>

      {/* Filter & Search Bar */}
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
            placeholder="Buscar ID, DFF, TXD, nome (Infernus) ou AnimGroup..."
            className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
          />
        </div>

        <div className="flex flex-wrap items-center gap-1 text-[11px]">
          <div
            title="Cor de fundo das miniaturas (Auto adapta entre claro, neutro e escuro conforme o brilho de cada objeto/NPC)"
            className="mr-1.5 flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-[11px] text-zinc-400"
          >
            <Contrast className="h-3 w-3 text-amber-400" />
            <span>Fundo:</span>
            <select
              value={bgMode}
              onChange={(e) => setBgMode(e.target.value as BgModeSetting)}
              className="bg-transparent font-medium text-zinc-200 outline-none"
            >
              <option value="auto" className="bg-zinc-900">
                Auto (Adaptável)
              </option>
              <option value="light" className="bg-zinc-900">
                Claro
              </option>
              <option value="neutral" className="bg-zinc-900">
                Neutro
              </option>
              <option value="dark" className="bg-zinc-900">
                Escuro
              </option>
            </select>
          </div>

          {(
            [
              ["ALL", "Todos"],
              ["Ped", "Pedestres"],
              ["Vehicle", "Veículos"],
              ["Weapon", "Armas"],
              ["VehMod", "Tuning"],
              ["Object", "Objetos"],
              ["TimeObject", "TOBJ"],
              ["AnimObject", "Anim"],
              ["Hier", "Hier"],
            ] as const
          ).map(([key, label]) => {
            const c = counts[key] ?? 0;
            if (key !== "ALL" && c === 0) return null;
            return (
              <button
                key={key}
                onClick={() => {
                  setCategory(key);
                  setScrollTop(0);
                  if (viewportRef.current) viewportRef.current.scrollTop = 0;
                }}
                className={`rounded-md px-2 py-1 font-medium transition ${
                  category === key
                    ? "bg-amber-500 text-zinc-950"
                    : "bg-zinc-900 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                }`}
              >
                {label} ({c})
              </button>
            );
          })}
        </div>
      </div>

      {/* Main Split: Virtualized Catalog Table + Relations Inspector */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="grid grid-cols-[58px_72px_92px_1fr_1fr_1fr_130px] items-center border-b border-zinc-800 bg-zinc-900/70 px-3 py-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            <div>3D</div>
            <div>ID</div>
            <div>Tipo</div>
            <div>Modelo (.dff)</div>
            <div>Textura (.txd)</div>
            <div>Nome / AnimGroup</div>
            <div>Origem IDE</div>
          </div>

          <div
            ref={viewportRef}
            onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
            className="relative flex-1 overflow-y-auto"
          >
            <div style={{ height: filtered.length * ROW_HEIGHT, position: "relative" }}>
              <div
                style={{
                  position: "absolute",
                  top: startIdx * ROW_HEIGHT,
                  left: 0,
                  right: 0,
                }}
              >
                {visibleRows.map((m) => {
                  const isSel = selectedModel?.id === m.id && selectedModel.model_name === m.model_name;
                  return (
                    <div
                      key={`${m.id}-${m.model_name}-${m.source_ide}`}
                      style={{ height: ROW_HEIGHT }}
                      onClick={() => setSelectedModel(m)}
                      className={`group grid cursor-pointer grid-cols-[58px_72px_92px_1fr_1fr_1fr_130px] items-center border-b border-zinc-900 px-3 text-xs transition ${
                        isSel ? "bg-amber-500/15" : "hover:bg-zinc-900/70"
                      }`}
                    >
                      <div className="flex items-center">
                        <CatalogModelThumb
                          model={m}
                          canRender3D={canRender3D}
                          cacheEpoch={cacheEpoch}
                          bgMode={bgMode}
                          size="row"
                        />
                      </div>
                      <div className="font-mono font-semibold text-amber-400">{m.id}</div>
                      <div>
                        <span
                          className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${CATEGORY_COLORS[m.category]}`}
                        >
                          {CATEGORY_LABELS[m.category]}
                        </span>
                      </div>
                      <div className="truncate pr-2 font-mono text-zinc-100">
                        {m.model_name}.dff
                      </div>
                      <div className="truncate pr-2 font-mono text-sky-300">
                        {m.txd_name}.txd
                      </div>
                      <div className="truncate pr-2 text-zinc-300">
                        {m.game_display_name ?? m.anim_group ?? m.anim_file ?? "—"}
                      </div>
                      <div className="truncate font-mono text-[10px] text-zinc-500">
                        {m.source_ide}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </div>

        {/* Right Relations & Asset Graph Inspector */}
        <aside className="flex w-96 shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/70">
          <div className="flex items-center gap-1.5 border-b border-zinc-800 px-3.5 py-2.5 text-xs font-semibold uppercase tracking-wider text-zinc-400">
            <Link2 className="h-3.5 w-3.5 text-amber-400" />
            Grafo de Relações
          </div>

          <div className="flex-1 overflow-y-auto p-3.5 space-y-4 text-xs">
            {!selectedModel ? (
              <div className="text-zinc-500">
                Clique em qualquer Pedestre, Veículo, Arma, Tuning ou Objeto na lista para
                inspecionar suas relações <code>ID ↔ DFF ↔ TXD ↔ TXDP ↔ IFP</code>.
              </div>
            ) : (
              <>
                <CatalogModelThumb
                  model={selectedModel}
                  canRender3D={canRender3D}
                  cacheEpoch={cacheEpoch}
                  bgMode={bgMode}
                  size="inspector"
                />

                <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-1.5">
                  <div className="flex items-center justify-between">
                    <span className="font-mono text-base font-bold text-amber-400">
                      ID #{selectedModel.id}
                    </span>
                    <span
                      className={`rounded px-2 py-0.5 text-[10px] font-semibold ${CATEGORY_COLORS[selectedModel.category]}`}
                    >
                      {CATEGORY_LABELS[selectedModel.category]}
                    </span>
                  </div>
                  {selectedModel.game_display_name && (
                    <div className="text-sm font-semibold text-zinc-100">
                      {selectedModel.game_display_name}
                    </div>
                  )}
                  <div className="grid grid-cols-[88px_1fr] gap-y-1 pt-1 text-[11px]">
                    <span className="text-zinc-500">Modelo 3D:</span>
                    <span className="font-mono text-zinc-100">{selectedModel.model_name}.dff</span>
                    <span className="text-zinc-500">Dicionário:</span>
                    <span className="font-mono text-sky-300">{selectedModel.txd_name}.txd</span>
                    <span className="text-zinc-500">Arquivo IDE:</span>
                    <span className="font-mono text-zinc-400">{selectedModel.source_ide}</span>
                    {selectedModel.ped_type && (
                      <>
                        <span className="text-zinc-500">PedType:</span>
                        <span className="text-zinc-200">{selectedModel.ped_type}</span>
                      </>
                    )}
                    {selectedModel.anim_group && (
                      <>
                        <span className="text-zinc-500">AnimGroup:</span>
                        <span className="font-mono text-purple-300">{selectedModel.anim_group}</span>
                      </>
                    )}
                    {selectedModel.anim_file && (
                      <>
                        <span className="text-zinc-500">Animação IFP:</span>
                        <span className="font-mono text-emerald-300">{selectedModel.anim_file}.ifp</span>
                      </>
                    )}
                    {selectedModel.handling_id && (
                      <>
                        <span className="text-zinc-500">HandlingId:</span>
                        <span className="font-mono text-zinc-200">
                          {selectedModel.handling_id} ({selectedModel.veh_type} · {selectedModel.veh_class})
                        </span>
                      </>
                    )}
                    {selectedModel.draw_distance !== null && (
                      <>
                        <span className="text-zinc-500">DrawDist:</span>
                        <span className="text-zinc-200">
                          {selectedModel.draw_distance}m{" "}
                          {selectedModel.flags !== null ? `· Flags ${selectedModel.flags}` : ""}
                        </span>
                      </>
                    )}
                    {selectedModel.time_on !== null && selectedModel.time_off !== null && (
                      <>
                        <span className="text-zinc-500">Horário TOBJ:</span>
                        <span className="text-zinc-200">
                          {selectedModel.time_on}:00 → {selectedModel.time_off}:00
                        </span>
                      </>
                    )}
                  </div>

                  {/* Direct quick actions from open IMG or Global GTA Game Folder */}
                  {(() => {
                    const dffIdx = findEntryInOpenImg(`${selectedModel.model_name}.dff`);
                    const txdIdx = findEntryInOpenImg(`${selectedModel.txd_name}.txd`);
                    const hasGlobalGame = Boolean(catalog && catalog.img_paths.length > 0);
                    if (dffIdx === null && txdIdx === null && !hasGlobalGame) return null;
                    return (
                      <div className="mt-2 flex flex-col gap-1.5">
                        {(dffIdx !== null || hasGlobalGame) && (
                          <button
                            onClick={() =>
                              dffIdx !== null
                                ? onViewDff3DFromImg(dffIdx)
                                : onOpenModel3DGlobal(
                                    selectedModel.model_name,
                                    selectedModel.txd_name,
                                  )
                            }
                            className="flex w-full items-center justify-center gap-1.5 rounded-md bg-sky-500 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-sky-400"
                          >
                            <Box className="h-3.5 w-3.5" />
                            Ver {selectedModel.model_name}.dff em 3D (com Texturas)
                          </button>
                        )}
                        {(txdIdx !== null || hasGlobalGame) && (
                          <button
                            onClick={() =>
                              txdIdx !== null
                                ? onEditTxdFromImg(txdIdx)
                                : onOpenTxdGlobal(selectedModel.txd_name)
                            }
                            className="flex w-full items-center justify-center gap-1.5 rounded-md bg-amber-500 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
                          >
                            <ImageIcon className="h-3.5 w-3.5" />
                            Editar {selectedModel.txd_name}.txd no Editor
                          </button>
                        )}
                      </div>
                    );
                  })()}
                </div>

                {/* TXDP Parent Inheritance Chain */}
                {txdRel && (
                  <div className="space-y-2 border-t border-zinc-800 pt-3">
                    <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                      Cadeia de Herança TXD (<code>txdp</code>)
                    </div>
                    <div className="flex flex-wrap items-center gap-1 font-mono text-[11px]">
                      {txdRel.parent_chain.map((name, i) => (
                        <span key={name} className="flex items-center gap-1">
                          {i > 0 && <span className="text-zinc-500">→</span>}
                          <span className="rounded bg-sky-500/15 px-2 py-0.5 text-sky-300">
                            {name}.txd
                          </span>
                        </span>
                      ))}
                      {(selectedModel.category === "Vehicle" ||
                        selectedModel.category === "VehMod") && (
                        <>
                          <span className="text-zinc-500">→</span>
                          <span className="rounded bg-zinc-800 px-2 py-0.5 text-zinc-400">
                            vehicle.txd
                          </span>
                        </>
                      )}
                      <span className="text-zinc-500">→</span>
                      <span className="rounded bg-zinc-800 px-2 py-0.5 text-zinc-400">
                        generic.txd
                      </span>
                    </div>

                    <div className="pt-2 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                      Modelos que compartilham{" "}
                      <span className="font-mono text-sky-300">{txdRel.txd_name}.txd</span> (
                      {txdRel.referencing_models.length})
                    </div>
                    <div className="max-h-48 space-y-1 overflow-y-auto">
                      {txdRel.referencing_models.slice(0, 100).map((rm) => (
                        <button
                          key={`${rm.id}-${rm.model_name}`}
                          onClick={() => setSelectedModel(rm)}
                          className="flex w-full items-center justify-between rounded border border-zinc-800 bg-zinc-950 px-2 py-1 text-left hover:border-amber-500/50"
                        >
                          <span className="font-mono text-zinc-200">
                            <span className="text-amber-400">#{rm.id}</span> {rm.model_name}.dff
                          </span>
                          <span className="text-[10px] text-zinc-500">
                            {CATEGORY_LABELS[rm.category]}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {/* Discovered IMG Archives in GTA Installation */}
                {catalog && catalog.img_paths.length > 0 && (
                  <div className="space-y-1.5 border-t border-zinc-800 pt-3">
                    <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                      Arquivos IMG desta Instalação ({catalog.img_paths.length})
                    </div>
                    {catalog.img_paths.map((p) => {
                      const fname = p.split(/[/\\]/).pop() ?? p;
                      return (
                        <button
                          key={p}
                          onClick={() => onOpenImgPath(p)}
                          className="flex w-full items-center justify-between rounded border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-left hover:border-amber-500/60"
                        >
                          <span className="flex items-center gap-1.5 font-mono text-zinc-200">
                            <Archive className="h-3.5 w-3.5 text-amber-400" />
                            {fname}
                          </span>
                          <span className="text-[10px] text-amber-400">Abrir →</span>
                        </button>
                      );
                    })}
                  </div>
                )}
              </>
            )}
          </div>
        </aside>
      </div>
    </div>
  );
}
