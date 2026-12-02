import { useEffect, useMemo, useRef, useState } from "react";
import {
  Archive,
  ArrowDownWideNarrow,
  ArrowUpNarrowWide,
  Box,
  ChevronLeft,
  ChevronRight,
  Compass,
  FolderSearch,
  Image as ImageIcon,
  Layers,
  Lightbulb,
  Loader2,
  Map as MapIcon,
  MapPin,
  Moon,
  Plus,
  MousePointerClick,
  Search,
  Sun,
  X,
} from "lucide-react";
import { type DffBoundsSummary, regionApi } from "../api/regionApi";
import type {
  CatalogModel,
  GameCatalog,
  RegionSummary,
} from "../types/catalog";
import type { ImgState } from "../types/img";
import type { TxdState } from "../types/txd";
import type { LightingMode, ViewportScene } from "../types/viewport";
import {
  type IsoAngle,
  isometricThumbRenderer,
  type ThumbRenderOptions,
} from "../utils/isometricThumbRenderer";

const PAGE_SIZE = 60;

type SortMode = "id" | "area_asc" | "area_desc" | "name";

function formatArea(areaM2: number): string {
  if (areaM2 >= 10000) return `${(areaM2 / 1000).toFixed(1)}k m²`;
  if (areaM2 >= 100) return `${Math.round(areaM2)} m²`;
  if (areaM2 >= 10) return `${areaM2.toFixed(1)} m²`;
  return `${areaM2.toFixed(2)} m²`;
}

interface RegionCatalogViewProps {
  catalog: GameCatalog | null;
  img: ImgState | null;
  tolerantMode: boolean;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  onOpenImgFile: () => void;
  onOpenInViewport3D: (scene: ViewportScene) => void;
  onOpenTxdInEditor: (txd: TxdState) => void;
  notify: (kind: "ok" | "err", text: string) => void;
  /** When provided, runs the exact same Regiões 3D browser as a Map Object Picker! */
  pickerMode?: {
    /** `"camera"` = in front of the camera; `"mouse"` = follow the mouse over the map and place on click. */
    onPickModel: (model: CatalogModel, placement: "camera" | "mouse") => void;
    onCancel: () => void;
    /** Offer the "place with the mouse" button (off for the Object Brush). */
    allowMousePlacement?: boolean;
  };
}

interface ThumbCardProps {
  model: CatalogModel;
  bounds: DffBoundsSummary | undefined;
  canRender3D: boolean;
  renderOpts: ThumbRenderOptions;
  cacheEpoch: number;
  selected: boolean;
  compact: boolean;
  isPicker?: boolean;
  onSelect: () => void;
  onPick?: () => void;
  /** Picker: place with the mouse instead of in front of the camera. */
  onPickWithMouse?: () => void;
  onOpen3D: () => void;
  onOpenTxd: () => void;
}

function IsometricObjectCard({
  model,
  bounds,
  canRender3D,
  renderOpts,
  cacheEpoch,
  selected,
  compact,
  isPicker,
  onSelect,
  onPick,
  onPickWithMouse,
  onOpen3D,
  onOpenTxd,
}: ThumbCardProps) {
  const cardRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    "idle",
  );
  const [thumbUrl, setThumbUrl] = useState<string | null>(null);

  const key = isometricThumbRenderer.makeKey(
    model.model_name,
    model.txd_name,
    renderOpts,
    cacheEpoch,
  );

  // Lazy trigger only when card scrolls near viewport
  useEffect(() => {
    const el = cardRef.current;
    if (!el) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          obs.disconnect();
        }
      },
      { rootMargin: "200px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  // Request isometric 3D render from the shared WebGL2 offscreen queue
  useEffect(() => {
    if (!canRender3D) {
      setStatus("idle");
      setThumbUrl(null);
      return;
    }
    const cached = isometricThumbRenderer.getCached(key);
    if (cached) {
      setThumbUrl(cached);
      setStatus("ready");
      return;
    }
    if (!inView) return;

    let cancelled = false;
    setStatus("loading");
    isometricThumbRenderer
      .requestThumbnail(model.model_name, model.txd_name, renderOpts, cacheEpoch)
      .then((url) => {
        if (cancelled) return;
        setThumbUrl(url);
        setStatus("ready");
      })
      .catch(() => {
        if (cancelled) return;
        setStatus("missing");
      });

    return () => {
      cancelled = true;
    };
  }, [canRender3D, inView, key, model.model_name, model.txd_name, renderOpts, cacheEpoch]);

  return (
    <div
      ref={cardRef}
      onClick={onSelect}
      onDoubleClick={() => {
        if (isPicker && onPick) onPick();
      }}
      className={`group relative flex cursor-pointer flex-col overflow-hidden rounded-xl border transition ${
        selected
          ? "border-amber-500 bg-amber-500/10 ring-1 ring-amber-500/50"
          : "border-zinc-800/90 bg-zinc-900/70 hover:border-zinc-600 hover:bg-zinc-900"
      }`}
    >
      {/* Isometric 3D Thumbnail Stage */}
      <div
        className={`relative flex items-center justify-center overflow-hidden bg-[radial-gradient(circle_at_50%_40%,_rgba(39,39,42,0.85),_rgba(9,9,11,0.98))] ${
          compact ? "h-28" : "h-40"
        }`}
      >
        {status === "ready" && thumbUrl ? (
          <img
            src={thumbUrl}
            alt={model.model_name}
            draggable={false}
            className="h-full w-full object-contain p-1.5 transition duration-200 group-hover:scale-105"
          />
        ) : status === "loading" ? (
          <div className="flex flex-col items-center gap-1.5 text-[10px] text-zinc-500">
            <Loader2 className="h-5 w-5 animate-spin text-amber-500/70" />
            <span>Render 3D...</span>
          </div>
        ) : status === "missing" ? (
          <div className="flex flex-col items-center gap-1 px-2 text-center text-[10px] text-zinc-500">
            <Box className="h-6 w-6 text-zinc-700" />
            <span>DFF fora do IMG</span>
          </div>
        ) : (
          <div className="flex flex-col items-center gap-1 px-2 text-center text-[10px] text-zinc-600">
            <Box className="h-6 w-6 text-zinc-700" />
            <span>{canRender3D ? "Aguardando..." : "Vincule GTA / IMG"}</span>
          </div>
        )}

        {/* ID Badge top-left */}
        <span className="absolute left-1.5 top-1.5 rounded bg-zinc-950/85 px-1.5 py-0.5 font-mono text-[10px] font-bold text-amber-400 backdrop-blur">
          #{model.id}
        </span>

        {/* IPL placement badge top-right */}
        {model.ipl_instance_count > 0 && (
          <span
            title={`Instanciado ${model.ipl_instance_count}x nos IPLs`}
            className="absolute right-1.5 top-1.5 rounded bg-zinc-950/85 px-1.5 py-0.5 font-mono text-[9px] text-emerald-300 backdrop-blur"
          >
            ×{model.ipl_instance_count}
          </span>
        )}

        {/* Physical 3D Area badge bottom-left (when measured) */}
        {bounds && (
          <span
            title={`Dimensões: ${bounds.size_x.toFixed(1)} × ${bounds.size_y.toFixed(1)} × ${bounds.size_z.toFixed(1)} m · Base: ${formatArea(bounds.footprint_area)}`}
            className="absolute bottom-1.5 left-1.5 rounded bg-zinc-950/85 px-1.5 py-0.5 font-mono text-[9px] text-sky-300 backdrop-blur"
          >
            {formatArea(bounds.surface_area)}
          </span>
        )}

        {/* Hover Quick Actions */}
        {isPicker && onPick ? (
          <div
            onClick={(e) => e.stopPropagation()}
            className="absolute bottom-1.5 right-1.5 flex items-center gap-1 opacity-95 transition group-hover:scale-105"
          >
            {onPickWithMouse && (
              <button
                onClick={onPickWithMouse}
                title="Posicionar com o mouse: o objeto segue o cursor sobre o mapa (semitransparente) e é colocado onde você clicar"
                className="flex items-center gap-1 rounded bg-sky-500 px-1.5 py-1 text-[10px] font-bold text-zinc-950 shadow-lg hover:bg-sky-400"
              >
                <MousePointerClick className="h-3 w-3" />
              </button>
            )}
            <button
              onClick={onPick}
              title="Adicionar na frente da câmera"
              className="flex items-center gap-1 rounded bg-emerald-500 px-2 py-1 text-[10px] font-bold text-zinc-950 shadow-lg hover:bg-emerald-400"
            >
              <Plus className="h-3 w-3" />
              Adicionar
            </button>
          </div>
        ) : (
          canRender3D && (
            <div
              onClick={(e) => e.stopPropagation()}
              className="absolute bottom-1.5 right-1.5 flex items-center gap-1 opacity-0 transition group-hover:opacity-100"
            >
              <button
                onClick={onOpen3D}
                title="Abrir no Viewport 3D completo"
                className="flex items-center gap-1 rounded bg-sky-500 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-950 shadow hover:bg-sky-400"
              >
                <Box className="h-2.5 w-2.5" />
                3D
              </button>
              <button
                onClick={onOpenTxd}
                title={`Editar ${model.txd_name}.txd`}
                className="flex items-center gap-1 rounded bg-amber-500 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-950 shadow hover:bg-amber-400"
              >
                <ImageIcon className="h-2.5 w-2.5" />
                TXD
              </button>
            </div>
          )
        )}
      </div>

      {/* Card Footer: DFF + TXD */}
      <div className="border-t border-zinc-800/80 px-2.5 py-2 text-[11px]">
        <div
          title={`${model.model_name}.dff`}
          className="truncate font-mono font-semibold text-zinc-100"
        >
          {model.model_name}
          <span className="text-zinc-500">.dff</span>
        </div>
        <div className="mt-0.5 flex items-center justify-between gap-1 text-[10px]">
          <span
            title={`${model.txd_name}.txd`}
            className="truncate font-mono text-sky-400"
          >
            {model.txd_name}.txd
          </span>
          {model.game_display_name && (
            <span className="truncate text-zinc-400">{model.game_display_name}</span>
          )}
        </div>
      </div>
    </div>
  );
}

export function RegionCatalogView({
  catalog,
  img,
  tolerantMode,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  onOpenImgFile,
  onOpenInViewport3D,
  onOpenTxdInEditor,
  notify,
  pickerMode,
}: RegionCatalogViewProps) {
  const [selectedRegionId, setSelectedRegionId] = useState<string>("ALL");
  const [regionScope, setRegionScope] = useState<"all" | "ide_only">("all");
  const [txdFilter, setTxdFilter] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [regionSearch, setRegionSearch] = useState("");
  const [page, setPage] = useState(0);
  const [selectedModel, setSelectedModel] = useState<CatalogModel | null>(null);
  const [sortMode, setSortMode] = useState<SortMode>("id");
  const [boundsMap, setBoundsMap] = useState<Record<string, DffBoundsSummary>>({});
  const [measuring, setMeasuring] = useState(false);

  // Isometric Thumbnail Render Settings
  const [isoAngle, setIsoAngle] = useState<IsoAngle>("ne");
  const [lightingMode, setLightingMode] = useState<LightingMode>("studio");
  const [wireframe, setWireframe] = useState(false);
  const [gridDensity, setGridDensity] = useState<"sm" | "md" | "lg">("md");
  const [cacheEpoch, setCacheEpoch] = useState(0);

  const canRender3D = Boolean(
    img || (catalog && catalog.img_paths.length > 0),
  );

  // Bump thumbnail cache & clear bounds cache whenever the active IMG or GTA installation changes
  useEffect(() => {
    isometricThumbRenderer.clearCache();
    setBoundsMap({});
    setCacheEpoch((e) => e + 1);
  }, [img?.img_path, catalog?.root_dir]);

  // Auto-select first map region (prefer LAn if present!) when a full GTA folder is loaded
  useEffect(() => {
    if (!catalog || catalog.regions.length === 0) return;
    const lan = catalog.regions.find((r) => r.id.toLowerCase() === "lan");
    if (lan) {
      setSelectedRegionId(lan.id);
    } else if (selectedRegionId !== "ALL") {
      const stillExists = catalog.regions.some(
        (r) => r.id.toLowerCase() === selectedRegionId.toLowerCase(),
      );
      if (!stillExists) setSelectedRegionId(catalog.regions[0].id);
    }
    setTxdFilter(null);
    setPage(0);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [catalog?.root_dir, catalog?.is_offline_fallback]);

  const renderOpts = useMemo<ThumbRenderOptions>(
    () => ({ angle: isoAngle, lightingMode, wireframe }),
    [isoAngle, lightingMode, wireframe],
  );

  // Group regions by Macro Zone for clean sidebar navigation
  const regionsByZone = useMemo(() => {
    const map = new Map<string, RegionSummary[]>();
    if (!catalog) return map;
    const rq = regionSearch.trim().toLowerCase();
    for (const r of catalog.regions) {
      if (
        rq &&
        !r.id.toLowerCase().includes(rq) &&
        !r.label.toLowerCase().includes(rq) &&
        !r.macro_zone.toLowerCase().includes(rq)
      ) {
        continue;
      }
      const list = map.get(r.macro_zone) ?? [];
      list.push(r);
      map.set(r.macro_zone, list);
    }
    return map;
  }, [catalog, regionSearch]);

  const activeRegion = useMemo(() => {
    if (!catalog || selectedRegionId === "ALL") return null;
    return (
      catalog.regions.find(
        (r) => r.id.toLowerCase() === selectedRegionId.toLowerCase(),
      ) ?? null
    );
  }, [catalog, selectedRegionId]);

  // Filter models belonging to the selected region (IDE or IDE+IPL) + TXD filter + Search query
  const filteredRawModels = useMemo(() => {
    if (!catalog) return [] as CatalogModel[];
    const q = query.trim().toLowerCase();
    const selLow = selectedRegionId.toLowerCase();
    const txdLow = txdFilter?.toLowerCase() ?? null;

    return catalog.models.filter((m) => {
      if (selectedRegionId !== "ALL") {
        const inIde = m.region.toLowerCase() === selLow;
        const inIpl = m.ipl_regions.some((r) => r.toLowerCase() === selLow);
        if (regionScope === "ide_only" ? !inIde : !inIde && !inIpl) {
          return false;
        }
      }
      if (txdLow && m.txd_name.toLowerCase() !== txdLow) {
        return false;
      }
      if (q) {
        return (
          String(m.id).includes(q) ||
          m.model_name.toLowerCase().includes(q) ||
          m.txd_name.toLowerCase().includes(q) ||
          (m.game_display_name?.toLowerCase().includes(q) ?? false)
        );
      }
      return true;
    });
  }, [catalog, selectedRegionId, regionScope, txdFilter, query]);

  // Measure 3D bounding-box areas on demand whenever sorting by physical area is enabled
  useEffect(() => {
    if (
      !canRender3D ||
      (sortMode !== "area_asc" && sortMode !== "area_desc") ||
      filteredRawModels.length === 0
    ) {
      return;
    }
    const missingNames: string[] = [];
    const seen = new Set<string>();
    for (const m of filteredRawModels) {
      const k = m.model_name.toLowerCase();
      if (!(k in boundsMap) && !seen.has(k)) {
        seen.add(k);
        missingNames.push(m.model_name);
      }
    }
    if (missingNames.length === 0) return;

    let cancelled = false;
    setMeasuring(true);
    regionApi
      .measureModels(missingNames)
      .then((measured) => {
        if (cancelled) return;
        setBoundsMap((prev) => ({ ...prev, ...measured }));
      })
      .catch((e) => {
        if (!cancelled) notify("err", String(e));
      })
      .finally(() => {
        if (!cancelled) setMeasuring(false);
      });

    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sortMode, filteredRawModels, canRender3D]);

  // Apply chosen sort mode (ID, Smallest->Largest Area, Largest->Smallest Area, Name)
  const filteredModels = useMemo(() => {
    if (sortMode === "id") return filteredRawModels;
    const copy = [...filteredRawModels];
    if (sortMode === "name") {
      copy.sort((a, b) => a.model_name.localeCompare(b.model_name));
    } else {
      const asc = sortMode === "area_asc";
      copy.sort((a, b) => {
        const ba = boundsMap[a.model_name.toLowerCase()];
        const bb = boundsMap[b.model_name.toLowerCase()];
        // Always push unmeasured / missing DFFs to the end
        if (!ba && !bb) return a.id - b.id;
        if (!ba) return 1;
        if (!bb) return -1;
        const diff = ba.surface_area - bb.surface_area;
        return asc ? diff : -diff;
      });
    }
    return copy;
  }, [filteredRawModels, sortMode, boundsMap]);

  const totalPages = Math.max(1, Math.ceil(filteredModels.length / PAGE_SIZE));
  const safePage = Math.min(page, totalPages - 1);
  const pageModels = useMemo(
    () =>
      filteredModels.slice(
        safePage * PAGE_SIZE,
        (safePage + 1) * PAGE_SIZE,
      ),
    [filteredModels, safePage],
  );

  const handleOpenModel3D = async (m: CatalogModel) => {
    try {
      const scene = await regionApi.openModelInViewport(m.model_name, m.txd_name);
      onOpenInViewport3D(scene);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handleOpenTxd = async (txdName: string) => {
    try {
      const state = await regionApi.openTxdInEditor(txdName, tolerantMode);
      onOpenTxdInEditor(state);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const gridClass =
    gridDensity === "sm"
      ? "grid-cols-2 sm:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 2xl:grid-cols-7"
      : gridDensity === "lg"
        ? "grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4"
        : "grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5";

  const selectedThumbKey = selectedModel
    ? isometricThumbRenderer.makeKey(
        selectedModel.model_name,
        selectedModel.txd_name,
        renderOpts,
        cacheEpoch,
      )
    : null;
  const selectedThumbUrl = selectedThumbKey
    ? isometricThumbRenderer.getCached(selectedThumbKey)
    : undefined;

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950">
      {/* Top Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/60 px-3 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-2">
          {pickerMode ? (
            <>
              <span className="flex items-center gap-1.5 rounded-md bg-emerald-500/15 px-2.5 py-1 font-semibold text-emerald-300">
                <Plus className="h-3.5 w-3.5" />
                Selecionar Objeto para o Mapa (duplo clique ou + Adicionar)
              </span>
              <button
                onClick={pickerMode.onCancel}
                className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-zinc-200 hover:bg-zinc-700"
              >
                <X className="h-3.5 w-3.5" />
                Fechar Seletor
              </button>
            </>
          ) : (
            <button
              disabled={loadingGtaFolder}
              onClick={onPickGlobalGtaFolder}
              className="flex items-center gap-1.5 rounded-md bg-amber-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-40"
            >
              <FolderSearch className="h-3.5 w-3.5" />
              {loadingGtaFolder
                ? "Indexando Pasta do GTA..."
                : catalog?.root_dir
                  ? "Trocar Pasta do GTA"
                  : "Selecionar Pasta do GTA"}
            </button>
          )}

          {!canRender3D && (
            <button
              onClick={onOpenImgFile}
              className="flex items-center gap-1 rounded-md border border-sky-500/40 bg-sky-500/10 px-2.5 py-1.5 font-medium text-sky-300 hover:bg-sky-500/20"
            >
              <Archive className="h-3.5 w-3.5" />
              Abrir gta3.img para Miniaturas 3D
            </button>
          )}

          {catalog && (
            <span className="text-[11px] text-zinc-400">
              <strong className="text-zinc-200">{catalog.regions.length}</strong> regiões ·{" "}
              <strong className="text-zinc-200">{catalog.ide_files_loaded}</strong> IDEs ·{" "}
              <strong className="text-zinc-200">{catalog.ipl_files_indexed}</strong> IPLs
            </span>
          )}
        </div>

        {/* Isometric Camera Angle + Lighting + Grid Density Controls */}
        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <div className="flex items-center gap-1 rounded-md border border-zinc-800 bg-zinc-950 p-0.5">
            <Compass className="ml-1.5 h-3.5 w-3.5 text-amber-400" />
            {(["ne", "se", "sw", "nw"] as const).map((ang) => (
              <button
                key={ang}
                onClick={() => setIsoAngle(ang)}
                title={`Ângulo isométrico ${ang.toUpperCase()}`}
                className={`rounded px-1.5 py-0.5 font-mono uppercase transition ${
                  isoAngle === ang
                    ? "bg-amber-500 font-bold text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-100"
                }`}
              >
                {ang}
              </button>
            ))}
          </div>

          <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5">
            {(
              [
                ["studio", "Estúdio", Lightbulb],
                ["gta_day", "Dia", Sun],
                ["gta_night", "Noite", Moon],
              ] as const
            ).map(([m, label, Icon]) => (
              <button
                key={m}
                onClick={() => setLightingMode(m)}
                className={`flex items-center gap-1 rounded px-2 py-0.5 font-medium transition ${
                  lightingMode === m
                    ? "bg-amber-500 text-zinc-950"
                    : "text-zinc-400 hover:text-zinc-100"
                }`}
              >
                <Icon className="h-3 w-3" />
                {label}
              </button>
            ))}
          </div>

          <button
            onClick={() => setWireframe((v) => !v)}
            className={`rounded-md border px-2 py-1 font-medium ${
              wireframe
                ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
                : "border-zinc-800 bg-zinc-900 text-zinc-400"
            }`}
          >
            Wire
          </button>

          <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5">
            {(["sm", "md", "lg"] as const).map((sz) => (
              <button
                key={sz}
                onClick={() => setGridDensity(sz)}
                className={`rounded px-2 py-0.5 font-semibold uppercase ${
                  gridDensity === sz
                    ? "bg-zinc-700 text-zinc-100"
                    : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                {sz === "sm" ? "P" : sz === "md" ? "M" : "G"}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Main 3-Column Body: Regions Sidebar + Isometric 3D Grid + Object Details */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left Sidebar: Map Regions (IDE + IPL) & TXDs of Selected Region */}
        <aside className="flex w-72 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/70">
          <div className="border-b border-zinc-800 p-2.5 space-y-2">
            <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              <span className="flex items-center gap-1.5">
                <MapIcon className="h-3.5 w-3.5 text-amber-400" />
                Regiões (IDE / IPL)
              </span>
              <button
                onClick={() => {
                  setSelectedRegionId("ALL");
                  setTxdFilter(null);
                  setPage(0);
                }}
                className={`rounded px-1.5 py-0.5 text-[10px] ${
                  selectedRegionId === "ALL"
                    ? "bg-amber-500 text-zinc-950"
                    : "bg-zinc-800 text-zinc-300 hover:bg-zinc-700"
                }`}
              >
                Todas
              </button>
            </div>
            <div className="relative">
              <Search className="pointer-events-none absolute left-2 top-1.5 h-3.5 w-3.5 text-zinc-500" />
              <input
                value={regionSearch}
                onChange={(e) => setRegionSearch(e.target.value)}
                placeholder="Filtrar região (ex.: LAn, SFn, vegas)..."
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
              />
            </div>
          </div>

          {/* Regions Tree */}
          <div className="flex-1 overflow-y-auto p-2 space-y-3">
            {Array.from(regionsByZone.entries()).map(([zone, regs]) => (
              <div key={zone} className="space-y-1">
                <div className="px-1.5 text-[10px] font-bold uppercase tracking-wider text-zinc-500">
                  {zone}
                </div>
                {regs.map((r) => {
                  const isSel =
                    selectedRegionId.toLowerCase() === r.id.toLowerCase();
                  return (
                    <button
                      key={r.id}
                      onClick={() => {
                        setSelectedRegionId(r.id);
                        setTxdFilter(null);
                        setPage(0);
                      }}
                      className={`flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs transition ${
                        isSel
                          ? "bg-amber-500/15 font-semibold text-amber-300 ring-1 ring-amber-500/40"
                          : "text-zinc-300 hover:bg-zinc-800/80"
                      }`}
                    >
                      <span className="truncate font-mono text-[11px]">
                        {r.label}
                      </span>
                      <span className="ml-1.5 shrink-0 rounded bg-zinc-950/80 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
                        {r.total_unique_models}
                      </span>
                    </button>
                  );
                })}
              </div>
            ))}
          </div>

          {/* TXD List for the Selected Region */}
          {activeRegion && (
            <div className="flex h-56 shrink-0 flex-col border-t border-zinc-800 bg-zinc-950/60">
              <div className="flex items-center justify-between border-b border-zinc-800 px-2.5 py-1.5 text-[11px]">
                <span className="font-semibold text-sky-300">
                  TXDs em {activeRegion.id} ({activeRegion.txds.length})
                </span>
                {txdFilter && (
                  <button
                    onClick={() => {
                      setTxdFilter(null);
                      setPage(0);
                    }}
                    className="text-[10px] text-amber-400 hover:underline"
                  >
                    Limpar filtro
                  </button>
                )}
              </div>
              <div className="flex-1 overflow-y-auto p-1.5 space-y-0.5">
                {activeRegion.txds.map((t) => {
                  const isSel =
                    txdFilter?.toLowerCase() === t.txd_name.toLowerCase();
                  return (
                    <div
                      key={t.txd_name}
                      className={`flex items-center justify-between rounded px-2 py-1 text-[11px] ${
                        isSel
                          ? "bg-sky-500/20 text-sky-200"
                          : "text-zinc-300 hover:bg-zinc-900"
                      }`}
                    >
                      <button
                        onClick={() => {
                          setTxdFilter(isSel ? null : t.txd_name);
                          setPage(0);
                        }}
                        className="flex min-w-0 flex-1 items-center justify-between pr-1 text-left font-mono"
                      >
                        <span className="truncate">{t.txd_name}.txd</span>
                        <span className="ml-1 shrink-0 text-[10px] text-zinc-500">
                          {t.dff_count}
                        </span>
                      </button>
                      {canRender3D && (
                        <button
                          onClick={() => handleOpenTxd(t.txd_name)}
                          title={`Editar ${t.txd_name}.txd`}
                          className="rounded p-0.5 text-amber-400 hover:bg-amber-500/20"
                        >
                          <ImageIcon className="h-3 w-3" />
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </aside>

        {/* Center: Region Header + Isometric 3D Thumbnail Grid */}
        <div className="flex min-w-0 flex-1 flex-col">
          {/* Region Context & Filter Bar */}
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/35 px-4 py-2 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              <MapPin className="h-4 w-4 text-amber-400" />
              <span className="font-semibold text-zinc-100">
                {activeRegion ? activeRegion.label : "Todas as Regiões do Catálogo"}
              </span>
              {activeRegion && (
                <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5 text-[10px]">
                  <button
                    onClick={() => {
                      setRegionScope("all");
                      setPage(0);
                    }}
                    className={`rounded px-2 py-0.5 font-medium ${
                      regionScope === "all"
                        ? "bg-amber-500 text-zinc-950"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    IDE + IPL ({activeRegion.total_unique_models})
                  </button>
                  <button
                    onClick={() => {
                      setRegionScope("ide_only");
                      setPage(0);
                    }}
                    className={`rounded px-2 py-0.5 font-medium ${
                      regionScope === "ide_only"
                        ? "bg-amber-500 text-zinc-950"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    Só IDE ({activeRegion.ide_model_count})
                  </button>
                </div>
              )}
              {txdFilter && (
                <span className="flex items-center gap-1 rounded-full border border-sky-500/40 bg-sky-500/15 px-2.5 py-0.5 font-mono text-[11px] text-sky-300">
                  TXD: {txdFilter}.txd
                  <button onClick={() => setTxdFilter(null)}>
                    <X className="h-3 w-3" />
                  </button>
                </span>
              )}
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {/* Sort by Physical 3D Model Area (Smallest -> Largest / Largest -> Smallest) */}
              <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5 text-[11px]">
                <button
                  onClick={() => {
                    setSortMode("id");
                    setPage(0);
                  }}
                  className={`rounded px-2 py-1 font-medium transition ${
                    sortMode === "id"
                      ? "bg-zinc-700 text-zinc-100"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  ID
                </button>
                <button
                  disabled={!canRender3D}
                  onClick={() => {
                    setSortMode("area_asc");
                    setPage(0);
                  }}
                  title="Classificar pelo tamanho físico 3D (área em m²): do menor objeto para o maior"
                  className={`flex items-center gap-1 rounded px-2 py-1 font-medium transition disabled:opacity-35 ${
                    sortMode === "area_asc"
                      ? "bg-amber-500 font-semibold text-zinc-950"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  <ArrowUpNarrowWide className="h-3.5 w-3.5" />
                  Menor → Maior
                </button>
                <button
                  disabled={!canRender3D}
                  onClick={() => {
                    setSortMode("area_desc");
                    setPage(0);
                  }}
                  title="Classificar pelo tamanho físico 3D (área em m²): do maior objeto para o menor"
                  className={`flex items-center gap-1 rounded px-2 py-1 font-medium transition disabled:opacity-35 ${
                    sortMode === "area_desc"
                      ? "bg-amber-500 font-semibold text-zinc-950"
                      : "text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  <ArrowDownWideNarrow className="h-3.5 w-3.5" />
                  Maior → Menor
                </button>
              </div>

              {measuring && (
                <span className="flex items-center gap-1 text-[11px] text-amber-400">
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  Medindo área 3D...
                </span>
              )}

              <div className="relative w-56">
                <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                <input
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setPage(0);
                  }}
                  placeholder="Buscar ID, DFF ou TXD..."
                  className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
                />
              </div>
              <span className="text-[11px] tabular-nums text-zinc-400">
                {filteredModels.length.toLocaleString()} objeto(s)
              </span>
            </div>
          </div>

          {/* Info banner while no GTA folder is connected (the app ships no game data) */}
          {catalog?.is_offline_fallback && (
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-amber-500/30 bg-amber-500/10 px-4 py-2 text-xs text-amber-200">
              <span>
                <strong>Nenhuma pasta do GTA conectada.</strong> O GTA Studio usa os arquivos do
                seu GTA San Andreas instalado. Para ver as regiões do mapa e as miniaturas 3D,
                clique em <strong>Carregar Pasta do GTA</strong>.
              </span>
              <button
                onClick={onPickGlobalGtaFolder}
                className="rounded bg-amber-500 px-2.5 py-1 text-[11px] font-semibold text-zinc-950 hover:bg-amber-400"
              >
                Selecionar Pasta do GTA
              </button>
            </div>
          )}

          {/* Isometric Thumbnail Grid */}
          <div className="flex-1 overflow-y-auto p-4">
            {pageModels.length === 0 ? (
              <div className="flex h-full flex-col items-center justify-center text-center text-xs text-zinc-500">
                <Layers className="mb-2 h-8 w-8 text-zinc-700" />
                Nenhum objeto encontrado com os filtros atuais.
              </div>
            ) : (
              <div className={`grid gap-3 ${gridClass}`}>
                {pageModels.map((m) => (
                  <IsometricObjectCard
                    key={`${m.id}-${m.model_name}-${m.source_ide}`}
                    model={m}
                    bounds={boundsMap[m.model_name.toLowerCase()]}
                    canRender3D={canRender3D}
                    renderOpts={renderOpts}
                    cacheEpoch={cacheEpoch}
                    selected={
                      selectedModel?.id === m.id &&
                      selectedModel.model_name === m.model_name
                    }
                    compact={gridDensity === "sm"}
                    isPicker={Boolean(pickerMode)}
                    onSelect={() => setSelectedModel(m)}
                    onPick={pickerMode ? () => pickerMode.onPickModel(m, "camera") : undefined}
                    onPickWithMouse={
                      pickerMode?.allowMousePlacement ? () => pickerMode.onPickModel(m, "mouse") : undefined
                    }
                    onOpen3D={() => handleOpenModel3D(m)}
                    onOpenTxd={() => handleOpenTxd(m.txd_name)}
                  />
                ))}
              </div>
            )}
          </div>

          {/* Pagination Footer */}
          {totalPages > 1 && (
            <div className="flex items-center justify-between border-t border-zinc-800 bg-zinc-900/60 px-4 py-2 text-xs">
              <span className="text-zinc-400">
                Mostrando {safePage * PAGE_SIZE + 1}–
                {Math.min((safePage + 1) * PAGE_SIZE, filteredModels.length)} de{" "}
                {filteredModels.length.toLocaleString()} objetos
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  disabled={safePage === 0}
                  onClick={() => setPage((p) => Math.max(0, p - 1))}
                  className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-zinc-200 hover:bg-zinc-800 disabled:opacity-35"
                >
                  <ChevronLeft className="h-3.5 w-3.5" />
                  Anterior
                </button>
                <span className="px-2 font-mono text-zinc-300">
                  {safePage + 1} / {totalPages}
                </span>
                <button
                  disabled={safePage >= totalPages - 1}
                  onClick={() => setPage((p) => Math.min(totalPages - 1, p + 1))}
                  className="flex items-center gap-1 rounded border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-zinc-200 hover:bg-zinc-800 disabled:opacity-35"
                >
                  Próxima
                  <ChevronRight className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          )}
        </div>

        {/* Right Details Drawer when an object card is selected */}
        {selectedModel && (
          <aside className="flex w-80 shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/80 text-xs">
            <div className="flex items-center justify-between border-b border-zinc-800 px-3.5 py-2.5">
              <span className="font-mono font-bold text-amber-400">
                Objeto #{selectedModel.id}
              </span>
              <button
                onClick={() => setSelectedModel(null)}
                className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>

            <div className="flex-1 overflow-y-auto p-3.5 space-y-3">
              {/* Large Isometric Preview */}
              <div className="flex h-48 items-center justify-center rounded-xl border border-zinc-800 bg-[radial-gradient(circle_at_50%_40%,_rgba(39,39,42,0.9),_rgba(9,9,11,1))]">
                {selectedThumbUrl ? (
                  <img
                    src={selectedThumbUrl}
                    alt={selectedModel.model_name}
                    className="h-full w-full object-contain p-2"
                  />
                ) : (
                  <Box className="h-10 w-10 text-zinc-700" />
                )}
              </div>

              <div className="space-y-1.5 rounded-lg border border-zinc-800 bg-zinc-950 p-3">
                {selectedModel.game_display_name && (
                  <div className="text-sm font-semibold text-zinc-100">
                    {selectedModel.game_display_name}
                  </div>
                )}
                <div className="grid grid-cols-[84px_1fr] gap-y-1 text-[11px]">
                  <span className="text-zinc-500">Modelo DFF:</span>
                  <span className="truncate font-mono text-zinc-100">
                    {selectedModel.model_name}.dff
                  </span>
                  <span className="text-zinc-500">Textura TXD:</span>
                  <span className="truncate font-mono text-sky-300">
                    {selectedModel.txd_name}.txd
                  </span>
                  <span className="text-zinc-500">Região IDE:</span>
                  <span className="font-mono text-amber-300">
                    {selectedModel.region}
                  </span>
                  <span className="text-zinc-500">Arquivo IDE:</span>
                  <span className="truncate font-mono text-zinc-400">
                    {selectedModel.source_ide}
                  </span>
                  {selectedModel.draw_distance !== null && (
                    <>
                      <span className="text-zinc-500">DrawDist:</span>
                      <span className="text-zinc-200">
                        {selectedModel.draw_distance}m
                      </span>
                    </>
                  )}
                  {(() => {
                    const b = boundsMap[selectedModel.model_name.toLowerCase()];
                    if (!b) return null;
                    return (
                      <>
                        <span className="text-zinc-500">Área 3D:</span>
                        <span className="font-mono text-sky-300">
                          {formatArea(b.surface_area)} (base {formatArea(b.footprint_area)})
                        </span>
                        <span className="text-zinc-500">Dimensões:</span>
                        <span className="font-mono text-zinc-200">
                          {b.size_x.toFixed(1)} × {b.size_y.toFixed(1)} × {b.size_z.toFixed(1)} m
                        </span>
                      </>
                    );
                  })()}
                  {selectedModel.ipl_instance_count > 0 && (
                    <>
                      <span className="text-zinc-500">Instâncias:</span>
                      <span className="text-emerald-300">
                        {selectedModel.ipl_instance_count}× no mapa
                      </span>
                    </>
                  )}
                </div>
              </div>

              {/* Quick 1-click Actions */}
              {pickerMode ? (
                <div className="flex flex-col gap-1.5">
                  <button
                    onClick={() => pickerMode.onPickModel(selectedModel, "camera")}
                    className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-emerald-500 py-2.5 text-xs font-bold text-zinc-950 shadow hover:bg-emerald-400"
                  >
                    <Plus className="h-4 w-4" />
                    Adicionar perto da câmera
                  </button>
                  {pickerMode.allowMousePlacement && (
                    <button
                      onClick={() => pickerMode.onPickModel(selectedModel, "mouse")}
                      title="O objeto segue o cursor sobre o mapa, semitransparente, encostando no objeto embaixo do mouse; clique para colocar (ESC cancela)"
                      className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-sky-500 py-2.5 text-xs font-bold text-zinc-950 shadow hover:bg-sky-400"
                    >
                      <MousePointerClick className="h-4 w-4" />
                      Posicionar com o mouse
                    </button>
                  )}
                </div>
              ) : (
                canRender3D && (
                  <div className="flex flex-col gap-1.5">
                    <button
                      onClick={() => handleOpenModel3D(selectedModel)}
                      className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-sky-500 py-2 font-semibold text-zinc-950 hover:bg-sky-400"
                    >
                      <Box className="h-4 w-4" />
                      Abrir no Viewport 3D Completo
                    </button>
                    <button
                      onClick={() => handleOpenTxd(selectedModel.txd_name)}
                      className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-amber-500 py-2 font-semibold text-zinc-950 hover:bg-amber-400"
                    >
                      <ImageIcon className="h-4 w-4" />
                      Editar {selectedModel.txd_name}.txd no Editor
                    </button>
                  </div>
                )
              )}

              {/* IPL Regions where this object appears */}
              {selectedModel.ipl_regions.length > 0 && (
                <div className="space-y-1.5 border-t border-zinc-800 pt-3">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                    Presente nos IPLs das Regiões ({selectedModel.ipl_regions.length})
                  </div>
                  <div className="flex flex-wrap gap-1">
                    {selectedModel.ipl_regions.map((reg) => (
                      <button
                        key={reg}
                        onClick={() => {
                          setSelectedRegionId(reg);
                          setTxdFilter(null);
                          setPage(0);
                        }}
                        className="rounded bg-emerald-500/15 px-2 py-0.5 font-mono text-[11px] text-emerald-300 hover:bg-emerald-500/30"
                      >
                        {reg}
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
