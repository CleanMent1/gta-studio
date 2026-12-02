import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Box,
  ChevronDown,
  ChevronRight,
  FileCode2,
  Image as ImageIcon,
  Layers,
  Loader2,
  Map as MapIcon,
  Package,
  RefreshCw,
  Search,
  Shield,
} from "lucide-react";
import {
  mapApi,
  type IdeObjectEntry,
  type ModLoaderAssetFile,
  type ModLoaderBrowse,
  type TxdFilePreview,
  type TxdFilePreviewTexture,
} from "../api/mapApi";

type Kind = ModLoaderAssetFile["kind"];
type KindFilter = "all" | Kind;

const KIND_META: Record<Kind, { label: string; badge: string; Icon: typeof Box }> = {
  txd: { label: "TXD", badge: "bg-emerald-500/15 text-emerald-300", Icon: ImageIcon },
  dff: { label: "DFF", badge: "bg-sky-500/15 text-sky-300", Icon: Box },
  ide: { label: "IDE", badge: "bg-amber-500/15 text-amber-300", Icon: FileCode2 },
  ipl: { label: "IPL", badge: "bg-purple-500/20 text-purple-300", Icon: MapIcon },
  col: { label: "COL", badge: "bg-rose-500/15 text-rose-300", Icon: Shield },
  img: { label: "IMG", badge: "bg-zinc-500/25 text-zinc-200", Icon: Package },
};

interface Props {
  /** GTA folder currently open (the browser is empty without one). */
  rootDir: string | null;
  /** Add a ModLoader .ipl to the scene. */
  onLoadIpl: (file: ModLoaderAssetFile) => void;
  /** Open a file in the matching full editor (TXD editor, 3D viewport, IMG Explorer). */
  onOpenFile?: (kind: "txd" | "dff" | "col" | "img", absPath: string) => void;
  notify: (kind: "ok" | "err", msg: string) => void;
}

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${bytes} B`;
}

function TextureThumb({ tex }: { tex: TxdFilePreviewTexture }) {
  const ref = useRef<HTMLCanvasElement | null>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c || tex.width === 0 || tex.height === 0) return;
    c.width = tex.width;
    c.height = tex.height;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.putImageData(new ImageData(new Uint8ClampedArray(tex.rgba), tex.width, tex.height), 0, 0);
  }, [tex]);
  return (
    <div
      className="flex flex-col items-center gap-0.5 rounded border border-zinc-800 bg-zinc-950 p-1"
      title={`${tex.name} · ${tex.original_width}×${tex.original_height} · ${tex.format}${tex.has_alpha ? " · alpha" : ""} · ${tex.mip_count} mip(s)`}
    >
      <canvas
        ref={ref}
        className="h-16 w-16 object-contain [image-rendering:pixelated]"
        style={{
          backgroundImage:
            "linear-gradient(45deg,#27272a 25%,transparent 25%),linear-gradient(-45deg,#27272a 25%,transparent 25%),linear-gradient(45deg,transparent 75%,#27272a 75%),linear-gradient(-45deg,transparent 75%,#27272a 75%)",
          backgroundSize: "8px 8px",
        }}
      />
      <span className="w-16 truncate text-center font-mono text-[9px] text-zinc-400">{tex.name}</span>
      <span className="text-[8px] text-zinc-600">
        {tex.original_width}×{tex.original_height}
      </span>
    </div>
  );
}

/**
 * Browse the TXD / DFF / IDE / IPL / COL files of every ModLoader mod folder from the Map Editor:
 * preview textures, list the objects an IDE defines, add a ModLoader IPL to the 3D scene and open
 * models or textures in the full editors.
 */
export function ModLoaderAssetBrowser({ rootDir, onLoadIpl, onOpenFile, notify }: Props) {
  const [data, setData] = useState<ModLoaderBrowse | null>(null);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<KindFilter>("all");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [selected, setSelected] = useState<ModLoaderAssetFile | null>(null);
  const [txdPreview, setTxdPreview] = useState<TxdFilePreview | null>(null);
  const [ideObjects, setIdeObjects] = useState<IdeObjectEntry[] | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [hideIgnored, setHideIgnored] = useState(false);
  // TXD of an IDE object, which may live inside a ModLoader .img ("<archive.img>::<entry>").
  const [ideTxd, setIdeTxd] = useState<{ location: string; preview: TxdFilePreview | null } | null>(null);

  const refresh = useCallback(async () => {
    if (!rootDir) return;
    setLoading(true);
    try {
      setData(await mapApi.listModLoaderAssets());
    } catch (e) {
      notify("err", `Falha ao listar o ModLoader: ${e}`);
    } finally {
      setLoading(false);
    }
  }, [rootDir, notify]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Load the detail of the selected file (texture thumbnails, IDE objects).
  useEffect(() => {
    setTxdPreview(null);
    setIdeObjects(null);
    setIdeTxd(null);
    setDetailError(null);
    if (!selected || (selected.kind !== "txd" && selected.kind !== "ide")) return;
    let cancelled = false;
    setDetailLoading(true);
    const job =
      selected.kind === "txd"
        ? mapApi.previewTxdFile(selected.abs_path).then((p) => !cancelled && setTxdPreview(p))
        : mapApi.inspectModLoaderIde(selected.abs_path).then((o) => !cancelled && setIdeObjects(o));
    job
      .catch((e) => !cancelled && setDetailError(String(e)))
      .finally(() => !cancelled && setDetailLoading(false));
    return () => {
      cancelled = true;
    };
  }, [selected]);

  const q = query.trim().toLowerCase();
  const filtered = useMemo(() => {
    if (!data) return [];
    return data.mods
      .map((m) => ({
        name: m.name,
        ignored: m.ignored,
        files: m.files.filter(
          (f) =>
            (kind === "all" || f.kind === kind) &&
            (!hideIgnored || !f.ignored) &&
            (!q || f.rel_path.toLowerCase().includes(q) || m.name.toLowerCase().includes(q))
        ),
      }))
      .filter((m) => m.files.length > 0);
  }, [data, kind, q, hideIgnored]);

  const showIdeTxd = (location: string) => {
    setIdeTxd({ location, preview: null });
    mapApi
      .previewTxdFile(location)
      .then((p) => setIdeTxd((cur) => (cur?.location === location ? { location, preview: p } : cur)))
      .catch((e) => {
        setIdeTxd(null);
        notify("err", String(e));
      });
  };
  const shownCount = filtered.reduce((n, m) => n + m.files.length, 0);

  const toggle = (name: string) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });

  // Pick a related file (from an IDE row) by absolute path.
  const selectByPath = (absPath: string) => {
    const lower = absPath.toLowerCase();
    for (const m of data?.mods ?? []) {
      const f = m.files.find((x) => x.abs_path.toLowerCase() === lower);
      if (f) {
        setSelected(f);
        return;
      }
    }
  };

  if (!rootDir) {
    return (
      <div className="p-4 text-center text-xs text-zinc-500">
        <Package className="mx-auto mb-2 h-8 w-8 text-zinc-700" />
        Selecione a <strong>Pasta do GTA</strong> no topo para listar os arquivos do ModLoader.
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col text-xs">
      <div className="space-y-2 border-b border-zinc-800 p-2.5">
        <div className="flex gap-1.5">
          <div className="relative flex-1">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar mod ou arquivo..."
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500/70"
            />
          </div>
          <button
            onClick={() => void refresh()}
            disabled={loading}
            title="Reler a pasta modloader/"
            className="rounded-md border border-zinc-800 px-2 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200 disabled:opacity-40"
          >
            {loading ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <RefreshCw className="h-3.5 w-3.5" />}
          </button>
        </div>
        <div className="flex flex-wrap gap-1">
          {(["all", "txd", "dff", "ide", "ipl", "col", "img"] as KindFilter[]).map((k) => {
            const count =
              k === "all"
                ? Object.values(data?.totals ?? {}).reduce((a, b) => a + b, 0)
                : data?.totals[k] ?? 0;
            return (
              <button
                key={k}
                onClick={() => setKind(k)}
                className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                  kind === k ? "bg-amber-500 text-zinc-950" : "bg-zinc-800 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {k === "all" ? "Todos" : KIND_META[k].label} {count}
              </button>
            );
          })}
        </div>
        {data && (
          <div className="flex items-center justify-between gap-2 text-[10px] text-zinc-500">
            <span title={data.profile_note}>
              {filtered.length} mod(s) · {shownCount.toLocaleString()} arquivo(s)
            </span>
            <label className="flex items-center gap-1" title="Mods que o modloader.ini manda ignorar (o jogo não carrega)">
              <input
                type="checkbox"
                checked={hideIgnored}
                onChange={(e) => setHideIgnored(e.target.checked)}
                className="accent-amber-500"
              />
              Ocultar ignorados
            </label>
          </div>
        )}
      </div>

      <div className="min-h-0 flex-1 space-y-1 overflow-y-auto p-1.5">
        {data && data.mods.length === 0 && (
          <div className="p-3 text-center text-zinc-500">
            Nenhum TXD, DFF, IDE, IPL ou COL encontrado em <code>modloader/</code>.
          </div>
        )}
        {filtered.map((m) => {
          const open = expanded.has(m.name) || q.length > 0;
          return (
            <div key={m.name} className="rounded border border-zinc-800/80 bg-zinc-950/60">
              <button
                onClick={() => toggle(m.name)}
                className="flex w-full items-center justify-between gap-1 px-2 py-1.5 text-left hover:bg-zinc-900"
              >
                <span className="flex min-w-0 items-center gap-1">
                  {open ? (
                    <ChevronDown className="h-3 w-3 shrink-0 text-zinc-500" />
                  ) : (
                    <ChevronRight className="h-3 w-3 shrink-0 text-zinc-500" />
                  )}
                  <span className={`truncate font-semibold ${m.ignored ? "text-zinc-500 line-through" : "text-amber-300"}`}>
                    {m.name}
                  </span>
                </span>
                <span className="flex shrink-0 items-center gap-1 text-[10px] text-zinc-500">
                  {m.ignored && <span className="rounded bg-zinc-800 px-1 text-[9px] text-zinc-400">ignorado</span>}
                  {m.files.length}
                </span>
              </button>
              {open && (
                <div className="space-y-0.5 px-1 pb-1">
                  {m.files.slice(0, 400).map((f) => {
                    const meta = KIND_META[f.kind];
                    const isSel = selected?.abs_path === f.abs_path;
                    return (
                      <button
                        key={f.abs_path}
                        onClick={() => setSelected(f)}
                        onDoubleClick={() => {
                          if (f.kind === "ipl") onLoadIpl(f);
                          else if (f.kind !== "ide") onOpenFile?.(f.kind, f.abs_path);
                        }}
                        title={`${f.rel_path} (${formatSize(f.size_bytes)}) · prioridade ${f.priority}${
                          f.ignored ? " · IGNORADO pelo modloader.ini" : ""
                        } — duplo clique: ${
                          f.kind === "ipl" ? "carregar na cena" : f.kind === "ide" ? "ver objetos" : "abrir no editor"
                        }`}
                        className={`flex w-full items-center justify-between gap-1.5 rounded px-1.5 py-1 text-left text-[11px] ${
                          isSel ? "bg-amber-500/15 text-amber-200" : "text-zinc-300 hover:bg-zinc-900"
                        } ${f.ignored ? "opacity-45" : ""}`}
                      >
                        <span className="flex min-w-0 items-center gap-1.5">
                          <meta.Icon className="h-3 w-3 shrink-0 text-zinc-500" />
                          <span className="truncate font-mono">{f.file_name}</span>
                        </span>
                        <span className={`shrink-0 rounded px-1 text-[9px] font-semibold ${meta.badge}`}>
                          {meta.label}
                        </span>
                      </button>
                    );
                  })}
                  {m.files.length > 400 && (
                    <div className="px-1.5 py-1 text-[10px] text-zinc-500">
                      +{m.files.length - 400} arquivos — refine a busca para ver o resto.
                    </div>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>

      {selected && (
        <div className="flex max-h-[45%] min-h-[9rem] flex-col border-t border-zinc-800 bg-zinc-950/80">
          <div className="space-y-1.5 border-b border-zinc-800 p-2">
            <div className="flex items-start justify-between gap-1">
              <div className="min-w-0">
                <div className="truncate font-mono text-[11px] font-semibold text-zinc-100">{selected.file_name}</div>
                <div className="truncate text-[10px] text-zinc-500" title={selected.abs_path}>
                  {selected.rel_path} · {formatSize(selected.size_bytes)}
                </div>
              </div>
              <span className={`shrink-0 rounded px-1 text-[9px] font-semibold ${KIND_META[selected.kind].badge}`}>
                {KIND_META[selected.kind].label}
              </span>
            </div>
            <div className="flex flex-wrap gap-1">
              {selected.kind === "ipl" && (
                <button
                  onClick={() => onLoadIpl(selected)}
                  className="flex items-center gap-1 rounded bg-amber-500 px-2 py-1 text-[10px] font-semibold text-zinc-950 hover:bg-amber-400"
                >
                  <Layers className="h-3 w-3" /> Adicionar à cena 3D
                </button>
              )}
              {(selected.kind === "dff" || selected.kind === "col") && onOpenFile && (
                <button
                  onClick={() => onOpenFile(selected.kind as "dff" | "col", selected.abs_path)}
                  className="flex items-center gap-1 rounded bg-sky-500/20 px-2 py-1 text-[10px] font-semibold text-sky-200 hover:bg-sky-500/30"
                >
                  <Box className="h-3 w-3" /> Ver no Viewport 3D
                </button>
              )}
              {selected.kind === "img" && onOpenFile && (
                <button
                  onClick={() => onOpenFile("img", selected.abs_path)}
                  className="flex items-center gap-1 rounded bg-zinc-500/25 px-2 py-1 text-[10px] font-semibold text-zinc-100 hover:bg-zinc-500/40"
                >
                  <Package className="h-3 w-3" /> Abrir no IMG Explorer
                </button>
              )}
              {selected.kind === "txd" && onOpenFile && (
                <button
                  onClick={() => onOpenFile("txd", selected.abs_path)}
                  className="flex items-center gap-1 rounded bg-emerald-500/20 px-2 py-1 text-[10px] font-semibold text-emerald-200 hover:bg-emerald-500/30"
                >
                  <ImageIcon className="h-3 w-3" /> Abrir no Editor TXD
                </button>
              )}
            </div>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto p-2">
            {detailLoading && (
              <div className="flex items-center gap-1.5 text-zinc-500">
                <Loader2 className="h-3.5 w-3.5 animate-spin" /> Lendo arquivo...
              </div>
            )}
            {detailError && <div className="text-rose-300">{detailError}</div>}
            {selected.ignored && (
              <p className="mb-1.5 rounded bg-zinc-800/70 px-1.5 py-1 text-[10px] text-zinc-300">
                Este mod está na lista de ignorados do <code>modloader.ini</code>: o jogo não o carrega, e
                ele não substitui modelos na cena 3D.
              </p>
            )}
            {selected.kind === "img" && (
              <p className="text-[10px] text-zinc-500">
                Os DFF, TXD e COL dentro deste IMG entram como substitutos na cena 3D (respeitando a
                prioridade do <code>modloader.ini</code>). Prioridade deste mod: {selected.priority}.
              </p>
            )}
            {selected.kind === "ipl" && (
              <p className="text-[10px] text-zinc-500">
                Os objetos deste IPL entram junto com o que já está na cena. IDs definidos só em IDEs do
                ModLoader são resolvidos automaticamente.
              </p>
            )}
            {(selected.kind === "dff" || selected.kind === "col") && (
              <p className="text-[10px] text-zinc-500">
                Com "Modelos"/"Texturas" em ModLoader na barra, este arquivo substitui o do IMG nos objetos da cena que
                usam o mesmo nome de modelo.
              </p>
            )}
            {txdPreview && (
              <>
                <div className="mb-1.5 text-[10px] text-zinc-500">
                  {txdPreview.texture_count} textura(s)
                </div>
                <div className="grid grid-cols-[repeat(auto-fill,minmax(4.5rem,1fr))] gap-1">
                  {txdPreview.textures.map((t) => (
                    <TextureThumb key={t.name} tex={t} />
                  ))}
                </div>
              </>
            )}
            {ideObjects && (
              <>
                <div className="mb-1 text-[10px] text-zinc-500">{ideObjects.length} objeto(s) definido(s)</div>
                <table className="w-full text-[10px]">
                  <thead className="text-zinc-500">
                    <tr>
                      <th className="text-left font-medium">ID</th>
                      <th className="text-left font-medium">Modelo</th>
                      <th className="text-left font-medium">TXD</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {ideObjects.slice(0, 500).map((o) => (
                      <tr key={`${o.section}-${o.id}-${o.model_name}`} className="border-t border-zinc-900">
                        <td className="py-0.5 font-mono text-zinc-400">{o.id}</td>
                        <td className="truncate font-mono text-zinc-200" title={o.section}>
                          {o.model_name}
                        </td>
                        <td className="truncate font-mono text-zinc-400">{o.txd_name}</td>
                        <td className="whitespace-nowrap text-right">
                          {o.dff_path ? (
                            <button
                              onClick={() => onOpenFile?.("dff", o.dff_path!)}
                              title={o.dff_path}
                              className="rounded px-1 text-sky-300 hover:bg-sky-500/20"
                            >
                              3D
                            </button>
                          ) : o.dff_location ? (
                            <span
                              className="px-1 text-[9px] text-zinc-500"
                              title={`DFF dentro de ${o.dff_location} (${o.dff_mod ?? ""}) — aparece na cena 3D`}
                            >
                              IMG
                            </span>
                          ) : (
                            <span className="px-1 text-[9px] text-zinc-600" title="Sem DFF no ModLoader: vem do jogo">
                              jogo
                            </span>
                          )}
                          {o.txd_location && (
                            <button
                              onClick={() =>
                                o.txd_path ? selectByPath(o.txd_path) : showIdeTxd(o.txd_location!)
                              }
                              title={o.txd_location}
                              className="rounded px-1 text-emerald-300 hover:bg-emerald-500/20"
                            >
                              TXD
                            </button>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {ideTxd && (
                  <div className="mt-2 border-t border-zinc-800 pt-1.5">
                    <div className="mb-1 truncate text-[10px] text-zinc-400" title={ideTxd.location}>
                      {ideTxd.location.split(/[\\/]/).slice(-2).join("/")}
                    </div>
                    {ideTxd.preview ? (
                      <div className="grid grid-cols-[repeat(auto-fill,minmax(4.5rem,1fr))] gap-1">
                        {ideTxd.preview.textures.map((t) => (
                          <TextureThumb key={t.name} tex={t} />
                        ))}
                      </div>
                    ) : (
                      <Loader2 className="h-3.5 w-3.5 animate-spin text-zinc-500" />
                    )}
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
