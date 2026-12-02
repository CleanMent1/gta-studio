import { useEffect, useRef, useState } from "react";
import {
  Box,
  CheckCircle2,
  Image as ImageIcon,
  Info,
  Layers,
  Link2,
  Loader2,
  Paintbrush,
  XCircle,
} from "lucide-react";
import {
  artcraftApi,
  type ArtCraftDecodedRgba,
} from "../api/artcraftApi";
import { catalogApi } from "../api/catalogApi";
import { imgApi } from "../api/imgApi";
import { ask } from "../i18n/dialog";
import { ArtCraftCompareView } from "./ArtCraftCompareView";
import type {
  CatalogModel,
  DffCheckReport,
  GameCatalog,
  TxdRelationInfo,
} from "../types/catalog";
import type { ImgEntry, ImgState, ImgTxdInfo } from "../types/img";
import type { ChannelViewMode, TextureMeta } from "../types/txd";

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

export type ImgSelection =
  | { kind: "entry"; entry: ImgEntry }
  | { kind: "texture"; entry: ImgEntry; txd: ImgTxdInfo; texture: TextureMeta };

interface ImgInspectorPanelProps {
  img: ImgState;
  catalog: GameCatalog | null;
  selection: ImgSelection | null;
  selectedTxdInfo: ImgTxdInfo | null;
  loadingTxd: boolean;
  onEditTxdFromImg: (entryIndex: number) => void;
  onViewDff3DFromImg: (entryIndex: number) => void;
  onSelectTextureInTxd: (entry: ImgEntry, txd: ImgTxdInfo, tex: TextureMeta) => void;
  onJumpToImgEntry: (entryName: string, expandIfTxd?: boolean) => void;
  onTextureReloadedInImg: (entryIndex: number) => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

export function ImgInspectorPanel({
  img,
  catalog,
  selection,
  selectedTxdInfo,
  loadingTxd,
  onEditTxdFromImg,
  onViewDff3DFromImg,
  onSelectTextureInTxd,
  onJumpToImgEntry,
  onTextureReloadedInImg,
  notify,
}: ImgInspectorPanelProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [viewMode, setViewMode] = useState<ChannelViewMode>("mixed");
  const [mipLevel, setMipLevel] = useState(0);
  const [imgDims, setImgDims] = useState<{ w: number; h: number } | null>(null);
  const [loadingImg, setLoadingImg] = useState(false);
  const [previewNonce, setPreviewNonce] = useState(0);
  const [artcraftTemp, setArtcraftTemp] = useState<{
    entryIndex: number;
    texIndex: number;
    textureName: string;
    exeName: string;
    pngPath: string;
    lastConfirmedMtimeMs: number;
    pending: {
      mtimeMs: number;
      before: ArtCraftDecodedRgba;
      after: ArtCraftDecodedRgba;
    } | null;
  } | null>(null);

  // Automatically detect saves from ArtCraft for the open IMG texture (pending confirmation!)
  useEffect(() => {
    if (!artcraftTemp) return;
    let cancelled = false;
    let busy = false;
    const sinceMtime =
      artcraftTemp.pending?.mtimeMs ?? artcraftTemp.lastConfirmedMtimeMs;

    const timer = window.setInterval(async () => {
      if (cancelled || busy) return;
      busy = true;
      try {
        const st = await artcraftApi.pollFileStatus(
          artcraftTemp.pngPath,
          sinceMtime,
        );
        if (cancelled || !st.modified) return;
        const [before, after] = await Promise.all([
          imgApi.getTxdTextureRgba(
            artcraftTemp.entryIndex,
            artcraftTemp.texIndex,
            0,
            "mixed",
          ),
          artcraftApi.readPngRgba(artcraftTemp.pngPath),
        ]);
        if (cancelled) return;
        setArtcraftTemp((prev) =>
          prev && prev.pngPath === artcraftTemp.pngPath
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
          `Edição detectada no ${artcraftTemp.exeName} para '${artcraftTemp.textureName}' — compare Antes/Depois e confirme no IMG.`,
        );
      } catch {
        // File may still be flushing on disk; retry on next poll
      } finally {
        busy = false;
      }
    }, 750);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [
    artcraftTemp?.pngPath,
    artcraftTemp?.entryIndex,
    artcraftTemp?.texIndex,
    artcraftTemp?.lastConfirmedMtimeMs,
    artcraftTemp?.pending?.mtimeMs,
    artcraftTemp?.exeName,
    artcraftTemp?.textureName,
    notify,
  ]);

  const [txdRel, setTxdRel] = useState<TxdRelationInfo | null>(null);
  const [dffReport, setDffReport] = useState<DffCheckReport | null>(null);
  const [loadingDff, setLoadingDff] = useState(false);

  const activeEntry = selection?.entry ?? null;
  const activeTex = selection?.kind === "texture" ? selection.texture : null;
  const activeTxd =
    selection?.kind === "texture" ? selection.txd : selectedTxdInfo;

  // Reset mip level when switching texture
  useEffect(() => {
    setMipLevel(0);
  }, [activeEntry?.index, activeTex?.index]);

  // Render selected texture RGBA onto preview canvas
  useEffect(() => {
    if (!activeEntry || !activeTex) {
      setImgDims(null);
      return;
    }
    let cancelled = false;
    setLoadingImg(true);
    imgApi
      .getTxdTextureRgba(activeEntry.index, activeTex.index, mipLevel, viewMode)
      .then(({ width, height, rgba }) => {
        if (cancelled) return;
        setImgDims({ w: width, h: height });
        const canvas = canvasRef.current;
        if (!canvas || width === 0 || height === 0) return;
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext("2d");
        if (!ctx) return;
        const clamped = new Uint8ClampedArray(rgba.length);
        clamped.set(rgba);
        ctx.putImageData(new ImageData(clamped, width, height), 0, 0);
      })
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setLoadingImg(false);
      });

    return () => {
      cancelled = true;
    };
  }, [activeEntry?.index, activeTex?.index, mipLevel, viewMode, previewNonce]);

  // Fetch TXD <-> DFF relations whenever a TXD or Texture inside a TXD is selected
  useEffect(() => {
    if (!activeEntry || activeEntry.ext !== "txd") {
      setTxdRel(null);
      return;
    }
    const stem = activeEntry.name.replace(/\.txd$/i, "");
    let cancelled = false;
    catalogApi
      .resolveTxdRelations(stem)
      .then((r) => {
        if (!cancelled) setTxdRel(r);
      })
      .catch(() => {
        if (!cancelled) setTxdRel(null);
      });
    return () => {
      cancelled = true;
    };
  }, [activeEntry?.index, activeEntry?.name, activeEntry?.ext, catalog]);

  // Fetch DFF inspection whenever a DFF entry is selected
  useEffect(() => {
    if (!activeEntry || activeEntry.ext !== "dff") {
      setDffReport(null);
      return;
    }
    let cancelled = false;
    setLoadingDff(true);
    catalogApi
      .dffCheckImgEntry(activeEntry.index)
      .then((rep) => {
        if (!cancelled) setDffReport(rep);
      })
      .catch(() => {
        if (!cancelled) setDffReport(null);
      })
      .finally(() => {
        if (!cancelled) setLoadingDff(false);
      });
    return () => {
      cancelled = true;
    };
  }, [activeEntry?.index, activeEntry?.ext]);

  if (!selection || !activeEntry) {
    return (
      <aside className="flex w-[420px] shrink-0 flex-col items-center justify-center border-l border-zinc-800 bg-zinc-900/60 p-6 text-center text-xs text-zinc-500">
        <ImageIcon className="mb-2.5 h-9 w-9 text-zinc-700" />
        <p className="font-medium text-zinc-300">
          Inspetor de Texturas, TXD & Relações DFF
        </p>
        <p className="mt-1.5 leading-relaxed">
          Clique em qualquer arquivo <code className="text-amber-400">.txd</code> na lista para
          expandir suas texturas em árvore, clique em uma textura para visualizar a imagem e suas
          propriedades, ou selecione um <code className="text-sky-400">.dff</code> para ver suas
          texturas e relações.
        </p>
      </aside>
    );
  }

  // Find matching CatalogModel if DFF selected
  const dffStem = activeEntry.name.replace(/\.dff$/i, "").toLowerCase();
  const catalogDffModel: CatalogModel | null =
    activeEntry.ext === "dff" && catalog
      ? catalog.models.find((m) => m.model_name.toLowerCase() === dffStem) ?? null
      : null;

  // Same-name DFF in open IMG when inspecting a TXD
  const txdStem = activeEntry.name.replace(/\.txd$/i, "").toLowerCase();
  const matchingImgDff =
    activeEntry.ext === "txd"
      ? img.entries.find((e) => e.name.toLowerCase() === `${txdStem}.dff`) ?? null
      : null;

  // Helper to find entry index in open IMG by filename
  const findImgEntryIndex = (fileName: string): number | null => {
    const target = fileName.toLowerCase();
    const found = img.entries.find((e) => e.name.toLowerCase() === target);
    return found ? found.index : null;
  };

  return (
    <aside className="flex w-[430px] shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/75 text-xs">
      {/* Inspector Header */}
      <div className="flex items-center justify-between gap-2 border-b border-zinc-800 px-3.5 py-2.5">
        <div className="min-w-0">
          <div className="truncate font-mono text-sm font-semibold text-zinc-100">
            {activeTex ? activeTex.name : activeEntry.name}
          </div>
          <div className="truncate font-mono text-[10px] text-zinc-400">
            {activeTex
              ? `${activeEntry.name} · Textura #${activeTex.index + 1}`
              : `${activeEntry.ext.toUpperCase() || "BIN"} · ${formatBytes(activeEntry.size_bytes)} · Offset 0x${activeEntry.offset_bytes.toString(16).toUpperCase()}`}
          </div>
        </div>
        {activeEntry.ext === "txd" && (
          <button
            onClick={() => onEditTxdFromImg(activeEntry.index)}
            className="shrink-0 rounded-md bg-amber-500 px-2.5 py-1 text-[11px] font-semibold text-zinc-950 hover:bg-amber-400"
          >
            Editar TXD
          </button>
        )}
        {activeEntry.ext === "dff" && (
          <button
            onClick={() => onViewDff3DFromImg(activeEntry.index)}
            className="shrink-0 rounded-md bg-sky-500 px-2.5 py-1 text-[11px] font-semibold text-zinc-950 hover:bg-sky-400"
          >
            Ver em 3D
          </button>
        )}
      </div>

      {/* Scrollable Inspector Body */}
      <div className="flex-1 overflow-y-auto p-3.5 space-y-4">
        {/* 1. TEXTURE IMAGE VIEWER (when a texture inside an expanded TXD is clicked) */}
        {activeTex && (
          <div className="space-y-2">
            {/* Channel & Mipmap controls */}
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-950 p-0.5 text-[10px]">
                {(
                  [
                    ["mixed", "Misto"],
                    ["rgb", "RGB"],
                    ["alpha", "Alpha"],
                  ] as const
                ).map(([m, label]) => (
                  <button
                    key={m}
                    onClick={() => setViewMode(m)}
                    className={`rounded px-2 py-0.5 font-medium transition ${
                      viewMode === m
                        ? "bg-amber-500 text-zinc-950"
                        : "text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>

              {activeTex.mipmap_count > 1 && (
                <select
                  value={mipLevel}
                  onChange={(e) => setMipLevel(Number(e.target.value))}
                  className="rounded border border-zinc-800 bg-zinc-950 px-2 py-0.5 font-mono text-[10px] text-zinc-200 outline-none focus:border-amber-500"
                >
                  {activeTex.mip_dimensions.map(([mw, mh], i) => (
                    <option key={i} value={i}>
                      Mip {i} ({mw}×{mh})
                    </option>
                  ))}
                </select>
              )}
            </div>

            {/* ArtCraft quick open & live monitor bar */}
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                onClick={() => {
                  artcraftApi
                    .openImgTexture(activeEntry.index, activeTex.index)
                    .then((res) => {
                      setArtcraftTemp({
                        entryIndex: activeEntry.index,
                        texIndex: activeTex.index,
                        textureName: res.texture_name,
                        exeName: res.exe_name,
                        pngPath: res.temp_png_path,
                        lastConfirmedMtimeMs: res.initial_mtime_ms,
                        pending: null,
                      });
                      notify(
                        "ok",
                        `Aberto '${res.texture_name}.png' no ${res.exe_name}! Ao salvar lá (Ctrl+S), a edição aparecerá aqui como pendente para comparação Antes/Depois.`,
                      );
                    })
                    .catch((e) => notify("err", String(e)));
                }}
                className="flex flex-1 items-center justify-center gap-1.5 rounded-md border border-purple-500/50 bg-purple-500/20 px-2.5 py-1.5 text-[11px] font-semibold text-purple-200 hover:bg-purple-500 hover:text-zinc-950"
              >
                <Paintbrush className="h-3.5 w-3.5" />
                Abrir com ArtCraft
              </button>
              {artcraftTemp &&
                artcraftTemp.entryIndex === activeEntry.index &&
                artcraftTemp.texIndex === activeTex.index &&
                !artcraftTemp.pending && (
                  <span className="flex items-center gap-1.5 rounded-md border border-purple-500/35 bg-purple-500/10 px-2 py-1 text-[10px] font-medium text-purple-200">
                    <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-purple-400" />
                    Monitorando...
                  </span>
                )}
            </div>

            {/* Pending ArtCraft Before/After Comparison OR Checkerboard Canvas Stage */}
            {artcraftTemp?.pending &&
            artcraftTemp.entryIndex === activeEntry.index &&
            artcraftTemp.texIndex === activeTex.index ? (
              <ArtCraftCompareView
                compact
                textureName={artcraftTemp.textureName}
                exeName={artcraftTemp.exeName}
                before={artcraftTemp.pending.before}
                after={artcraftTemp.pending.after}
                confirmLabel="Salvar no ModLoader"
                onConfirm={() => {
                  const pendingMtime =
                    artcraftTemp.pending?.mtimeMs ??
                    artcraftTemp.lastConfirmedMtimeMs;
                  artcraftApi
                    .saveImgTextureToModLoader(
                      artcraftTemp.entryIndex,
                      artcraftTemp.texIndex,
                      artcraftTemp.pngPath,
                    )
                    .then((msg) => {
                      setArtcraftTemp((prev) =>
                        prev
                          ? {
                              ...prev,
                              lastConfirmedMtimeMs: pendingMtime,
                              pending: null,
                            }
                          : null,
                      );
                      setPreviewNonce((n) => n + 1);
                      notify("ok", msg);
                    })
                    .catch((e) => notify("err", String(e)));
                }}
                altConfirmLabel="Salvar no IMG original"
                onAltConfirm={() => {
                  const pending = artcraftTemp;
                  const pendingMtime =
                    pending.pending?.mtimeMs ?? pending.lastConfirmedMtimeMs;
                  void ask(
                    "Tem certeza que quer gravar esta edição direto no IMG original? O recomendado é salvar no ModLoader, que deixa o jogo original intacto.",
                    { title: "Salvar no IMG original", kind: "warning" },
                  ).then((ok) => {
                    if (!ok) return;
                    artcraftApi
                      .reloadImgTexture(
                        pending.entryIndex,
                        pending.texIndex,
                        pending.pngPath,
                      )
                      .then((msg) => {
                        setArtcraftTemp((prev) =>
                          prev
                            ? {
                                ...prev,
                                lastConfirmedMtimeMs: pendingMtime,
                                pending: null,
                              }
                            : null,
                        );
                        setPreviewNonce((n) => n + 1);
                        onTextureReloadedInImg(pending.entryIndex);
                        notify("ok", msg);
                      })
                      .catch((e) => notify("err", String(e)));
                  });
                }}
                onDiscard={() => {
                  const skippedMtime =
                    artcraftTemp.pending?.mtimeMs ??
                    artcraftTemp.lastConfirmedMtimeMs;
                  setArtcraftTemp((prev) =>
                    prev
                      ? {
                          ...prev,
                          lastConfirmedMtimeMs: skippedMtime,
                          pending: null,
                        }
                      : null,
                  );
                  setPreviewNonce((n) => n + 1);
                  notify(
                    "ok",
                    "Edição pendente do ArtCraft descartada (IMG mantido intacto).",
                  );
                }}
              />
            ) : (
              <div className="relative flex h-64 items-center justify-center overflow-hidden rounded-xl border border-zinc-800 checkerboard-dark p-2">
                {loadingImg && (
                  <div className="absolute inset-0 flex items-center justify-center bg-zinc-950/60">
                    <Loader2 className="h-5 w-5 animate-spin text-amber-400" />
                  </div>
                )}
                <canvas
                  ref={canvasRef}
                  className="max-h-full max-w-full object-contain shadow-lg"
                  style={{ imageRendering: (imgDims?.w ?? 256) <= 64 ? "pixelated" : "auto" }}
                />
                {imgDims && (
                  <span className="absolute bottom-2 right-2 rounded bg-zinc-950/85 px-1.5 py-0.5 font-mono text-[10px] text-zinc-300">
                    {imgDims.w}×{imgDims.h}
                  </span>
                )}
              </div>
            )}

            {/* Texture Technical Properties */}
            <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-1.5">
              <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-amber-400">
                <Info className="h-3.5 w-3.5" />
                Propriedades da Textura
              </div>
              <div className="grid grid-cols-[105px_1fr] gap-y-1 text-[11px]">
                <span className="text-zinc-500">Nome:</span>
                <span className="truncate font-mono text-zinc-100">{activeTex.name}</span>
                <span className="text-zinc-500">Máscara Alpha:</span>
                <span className="truncate font-mono text-zinc-300">
                  {activeTex.mask_name || "—"}
                </span>
                <span className="text-zinc-500">Dimensões:</span>
                <span className="font-mono text-zinc-200">
                  {activeTex.width} × {activeTex.height} px{" "}
                  {activeTex.is_power_of_two ? "(POT)" : "(NPOT)"}
                </span>
                <span className="text-zinc-500">Compressão:</span>
                <span className="font-mono text-amber-300">
                  {activeTex.compression !== "None"
                    ? activeTex.compression
                    : activeTex.palette_type !== "None"
                      ? activeTex.palette_type
                      : "Sem compressão (RAW)"}
                </span>
                <span className="text-zinc-500">Formato Raster:</span>
                <span className="font-mono text-zinc-200">
                  {activeTex.raster_label} ({activeTex.depth}-bit)
                </span>
                <span className="text-zinc-500">Mipmaps:</span>
                <span className="text-zinc-200">
                  {activeTex.mipmap_count} nível(is)
                </span>
                <span className="text-zinc-500">Canal Alpha:</span>
                <span className={activeTex.has_alpha ? "text-sky-300" : "text-zinc-400"}>
                  {activeTex.has_alpha ? "Sim (Transparência)" : "Opaca"}
                </span>
                <span className="text-zinc-500">Filtro / UV:</span>
                <span className="font-mono text-zinc-300">
                  {activeTex.filter_mode} · U:{activeTex.u_addressing} / V:{activeTex.v_addressing}
                </span>
              </div>
            </div>
          </div>
        )}

        {/* 2. TXD PROPERTIES (shown for both TXD node and Texture node) */}
        {activeEntry.ext === "txd" && (
          <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-2">
            <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              <span className="flex items-center gap-1.5">
                <Layers className="h-3.5 w-3.5 text-amber-400" />
                Propriedades da TXD
              </span>
              {loadingTxd && <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-400" />}
            </div>

            {activeTxd ? (
              <div className="grid grid-cols-[105px_1fr] gap-y-1 text-[11px]">
                <span className="text-zinc-500">Arquivo:</span>
                <span className="truncate font-mono text-zinc-100">{activeTxd.entry_name}</span>
                <span className="text-zinc-500">Jogo / Preset:</span>
                <span className="text-amber-300">{activeTxd.game_preset}</span>
                <span className="text-zinc-500">Versão RW:</span>
                <span className="font-mono text-zinc-200">
                  {activeTxd.rw_version} ({activeTxd.rw_version_hex})
                </span>
                <span className="text-zinc-500">Plataforma:</span>
                <span className="text-zinc-200">{activeTxd.platform_name}</span>
                <span className="text-zinc-500">Texturas:</span>
                <span className="text-zinc-200">{activeTxd.textures.length}</span>
                <span className="text-zinc-500">Tamanho IMG:</span>
                <span className="font-mono text-zinc-300">
                  {formatBytes(activeEntry.size_bytes)} ({activeEntry.size_sectors} setores)
                </span>
              </div>
            ) : (
              <div className="text-zinc-500">Lendo cabeçalho TXD...</div>
            )}

            {/* Quick clickable texture list when inspecting the TXD parent directly */}
            {!activeTex && activeTxd && activeTxd.textures.length > 0 && (
              <div className="border-t border-zinc-800 pt-2 space-y-1">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-zinc-500">
                  Clique em uma textura para visualizar ({activeTxd.textures.length})
                </div>
                <div className="max-h-40 space-y-1 overflow-y-auto">
                  {activeTxd.textures.map((t) => (
                    <button
                      key={`${t.index}-${t.name}`}
                      onClick={() => onSelectTextureInTxd(activeEntry, activeTxd, t)}
                      className="flex w-full items-center justify-between rounded border border-zinc-800 bg-zinc-900/70 px-2 py-1 text-left font-mono text-[11px] text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
                    >
                      <span className="truncate">{t.name}</span>
                      <span className="ml-2 shrink-0 text-[10px] text-zinc-500">
                        {t.width}×{t.height} ·{" "}
                        {t.compression !== "None" ? t.compression : t.raster_format}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {/* 3. TXD -> DFF & TXDP RELATIONS */}
        {activeEntry.ext === "txd" && (
          <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-2.5">
            <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-sky-400">
              <Link2 className="h-3.5 w-3.5" />
              Relações com DFF & Herança TXDP
            </div>

            {txdRel && txdRel.parent_chain.length > 1 && (
              <div className="space-y-1">
                <div className="text-[10px] text-zinc-500">Cadeia TXDP:</div>
                <div className="flex flex-wrap items-center gap-1 font-mono text-[10px]">
                  {txdRel.parent_chain.map((p, idx) => (
                    <span key={p} className="flex items-center gap-1">
                      {idx > 0 && <span className="text-zinc-500">→</span>}
                      <button
                        onClick={() => onJumpToImgEntry(`${p}.txd`, true)}
                        className="rounded bg-sky-500/15 px-1.5 py-0.5 text-sky-300 hover:bg-sky-500/30"
                      >
                        {p}.txd
                      </button>
                    </span>
                  ))}
                </div>
              </div>
            )}

            {/* Catalog models referencing this TXD */}
            {txdRel && txdRel.referencing_models.length > 0 ? (
              <div className="space-y-1">
                <div className="text-[10px] text-zinc-400">
                  Modelos DFF que usam esta TXD ({txdRel.referencing_models.length}):
                </div>
                <div className="max-h-48 space-y-1 overflow-y-auto">
                  {txdRel.referencing_models.slice(0, 60).map((m) => {
                    const dffIdx = findImgEntryIndex(`${m.model_name}.dff`);
                    return (
                      <div
                        key={`${m.id}-${m.model_name}`}
                        className="flex items-center justify-between gap-2 rounded border border-zinc-800 bg-zinc-900/70 px-2 py-1.5"
                      >
                        <div className="min-w-0">
                          <div className="truncate font-mono text-[11px] text-zinc-100">
                            <span className="text-amber-400">#{m.id}</span> {m.model_name}.dff
                          </div>
                          <div className="truncate text-[10px] text-zinc-500">
                            {m.region} · {m.category}
                            {m.game_display_name ? ` · ${m.game_display_name}` : ""}
                          </div>
                        </div>
                        {dffIdx !== null && (
                          <button
                            onClick={() => onViewDff3DFromImg(dffIdx)}
                            title="Abrir este DFF no Viewport 3D"
                            className="shrink-0 rounded bg-sky-500/20 px-2 py-0.5 text-[10px] font-semibold text-sky-300 hover:bg-sky-500 hover:text-zinc-950"
                          >
                            Ver 3D
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            ) : matchingImgDff ? (
              <div className="flex items-center justify-between rounded border border-zinc-800 bg-zinc-900/70 px-2.5 py-2">
                <div>
                  <div className="font-mono text-[11px] text-zinc-100">
                    {matchingImgDff.name}
                  </div>
                  <div className="text-[10px] text-zinc-500">
                    DFF de mesmo nome encontrado neste IMG
                  </div>
                </div>
                <button
                  onClick={() => onViewDff3DFromImg(matchingImgDff.index)}
                  className="rounded bg-sky-500 px-2 py-1 text-[10px] font-semibold text-zinc-950 hover:bg-sky-400"
                >
                  Ver 3D
                </button>
              </div>
            ) : (
              <div className="text-[11px] text-zinc-500">
                Nenhum DFF vinculado encontrado no catálogo atual. Selecione a{" "}
                <strong>Pasta do GTA</strong> no topo para mapear todos os objetos do mapa.
              </div>
            )}
          </div>
        )}

        {/* 4. DFF PROPERTIES & TEXTURE RELATIONS (when a .dff entry is selected) */}
        {activeEntry.ext === "dff" && (
          <>
            <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-2">
              <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-sky-400">
                <span className="flex items-center gap-1.5">
                  <Box className="h-3.5 w-3.5" />
                  Propriedades do DFF & Catálogo
                </span>
                {loadingDff && <Loader2 className="h-3.5 w-3.5 animate-spin text-sky-400" />}
              </div>

              {catalogDffModel && (
                <div className="grid grid-cols-[95px_1fr] gap-y-1 border-b border-zinc-800 pb-2 text-[11px]">
                  <span className="text-zinc-500">ID / Tipo:</span>
                  <span className="font-mono text-amber-400">
                    #{catalogDffModel.id} ({catalogDffModel.category})
                  </span>
                  {catalogDffModel.game_display_name && (
                    <>
                      <span className="text-zinc-500">Nome:</span>
                      <span className="font-semibold text-zinc-100">
                        {catalogDffModel.game_display_name}
                      </span>
                    </>
                  )}
                  <span className="text-zinc-500">TXD Vinculada:</span>
                  <button
                    onClick={() => onJumpToImgEntry(`${catalogDffModel.txd_name}.txd`, true)}
                    className="truncate text-left font-mono text-sky-300 hover:underline"
                  >
                    {catalogDffModel.txd_name}.txd →
                  </button>
                  <span className="text-zinc-500">Região IDE:</span>
                  <span className="font-mono text-zinc-300">
                    {catalogDffModel.region} ({catalogDffModel.macro_zone})
                  </span>
                </div>
              )}

              {dffReport && (
                <div className="space-y-2">
                  <div className="grid grid-cols-[95px_1fr] gap-y-1 text-[11px]">
                    <span className="text-zinc-500">Versão RW:</span>
                    <span className="font-mono text-zinc-200">
                      {dffReport.inspection.rw_version} ({dffReport.inspection.rw_version_hex})
                    </span>
                    <span className="text-zinc-500">Malha:</span>
                    <span className="text-zinc-200">
                      {dffReport.inspection.total_vertices.toLocaleString()} verts ·{" "}
                      {dffReport.inspection.total_triangles.toLocaleString()} tris
                    </span>
                    <span className="text-zinc-500">Estrutura:</span>
                    <span className="text-zinc-200">
                      {dffReport.inspection.frame_count} frame(s) ·{" "}
                      {dffReport.inspection.geometry_count} geometria(s)
                    </span>
                  </div>

                  <div className="flex flex-wrap gap-1 text-[10px]">
                    {dffReport.inspection.has_skin_plg && (
                      <span className="rounded bg-purple-500/20 px-1.5 py-0.5 text-purple-300">
                        SkinPLG
                      </span>
                    )}
                    {dffReport.inspection.has_hanim_plg && (
                      <span className="rounded bg-sky-500/20 px-1.5 py-0.5 text-sky-300">
                        HAnimPLG
                      </span>
                    )}
                    {dffReport.inspection.has_night_vert_colors && (
                      <span className="rounded bg-indigo-500/20 px-1.5 py-0.5 text-indigo-300">
                        Noite 0x0253F2F9
                      </span>
                    )}
                    {dffReport.inspection.has_2dfx && (
                      <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-amber-300">
                        Luzes 2DFX
                      </span>
                    )}
                    {dffReport.inspection.has_embedded_col && (
                      <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-emerald-300">
                        Colisão Embutida
                      </span>
                    )}
                  </div>
                </div>
              )}
            </div>

            {/* Textures Referenced by this DFF */}
            {dffReport && (
              <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-3 space-y-2">
                <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                  <span>Texturas usadas por este DFF ({dffReport.dff_textures.length})</span>
                  {dffReport.txd_name && (
                    <button
                      onClick={() => onJumpToImgEntry(dffReport.txd_name!, true)}
                      className="font-mono text-[10px] font-normal text-amber-400 hover:underline"
                    >
                      {dffReport.txd_name}
                    </button>
                  )}
                </div>
                <div className="max-h-56 space-y-1 overflow-y-auto">
                  {dffReport.dff_textures.map((t) => (
                    <div
                      key={`${t.kind}-${t.name}`}
                      className="flex items-center justify-between rounded border border-zinc-800 bg-zinc-900/60 px-2 py-1 text-[11px]"
                    >
                      <span className="flex min-w-0 items-center gap-1.5 font-mono">
                        {t.found_in_txd ? (
                          <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                        ) : (
                          <XCircle className="h-3.5 w-3.5 shrink-0 text-rose-400" />
                        )}
                        <span className="truncate text-zinc-100">{t.name}</span>
                      </span>
                      <span className="ml-2 shrink-0 rounded bg-zinc-800 px-1.5 py-0.5 text-[9px] uppercase text-zinc-400">
                        {t.kind}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </>
        )}
      </div>
    </aside>
  );
}
