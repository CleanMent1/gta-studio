import { useEffect, useRef, useState } from "react";
import {
  Download,
  FlipVertical2,
  Grid,
  Layers,
  Maximize2,
  Paintbrush,
  Settings,
  Upload,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import type { ArtCraftDecodedRgba } from "../api/artcraftApi";
import type { ChannelViewMode, TextureMeta } from "../types/txd";
import { txdApi } from "../api/txdApi";
import { ArtCraftCompareView } from "./ArtCraftCompareView";

interface ArtCraftSessionView {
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
}

interface TextureCanvasProps {
  texture: TextureMeta | null;
  revision: number;
  viewMode: ChannelViewMode;
  onViewModeChange: (mode: ChannelViewMode) => void;
  mipLevel: number;
  onMipLevelChange: (level: number) => void;
  onImportChannel: (mode: "full" | "rgb" | "alpha") => void;
  onExportChannel: (mode: "full" | "alpha") => void;
  onFlipVertical: () => void;
  onResizeOpen: () => void;
  artcraftSession: ArtCraftSessionView | null;
  onOpenWithArtCraft: () => void;
  onConfirmArtCraftPending: () => void;
  onDiscardArtCraftPending: () => void;
  onJumpToArtCraftTexture: (texIndex: number) => void;
  onPickArtCraftExe: () => void;
}

export function TextureCanvas({
  texture,
  revision,
  viewMode,
  onViewModeChange,
  mipLevel,
  onMipLevelChange,
  onImportChannel,
  onExportChannel,
  onFlipVertical,
  onResizeOpen,
  artcraftSession,
  onOpenWithArtCraft,
  onConfirmArtCraftPending,
  onDiscardArtCraftPending,
  onJumpToArtCraftTexture,
  onPickArtCraftExe,
}: TextureCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [zoom, setZoom] = useState(1);
  const [bgStyle, setBgStyle] = useState<"checker" | "black" | "white">("checker");
  const [decodedSize, setDecodedSize] = useState<[number, number]>([0, 0]);

  const isComparingPending = Boolean(
    texture && artcraftSession?.pending && artcraftSession.texIndex === texture.index,
  );

  useEffect(() => {
    if (!texture || isComparingPending) return;
    let active = true;
    const safeMip = Math.min(mipLevel, Math.max(0, texture.mipmap_count - 1));
    txdApi
      .getTextureRgba(texture.index, safeMip, viewMode)
      .then(({ width, height, rgba }) => {
        if (!active || !canvasRef.current) return;
        const c = canvasRef.current;
        c.width = width;
        c.height = height;
        setDecodedSize([width, height]);
        const ctx = c.getContext("2d");
        if (!ctx) return;
        ctx.putImageData(
          new ImageData(new Uint8ClampedArray(rgba), width, height),
          0,
          0,
        );
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [texture, mipLevel, viewMode, revision, isComparingPending]);

  if (!texture) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center bg-zinc-950 p-8 text-center">
        <div className="max-w-md rounded-2xl border border-dashed border-zinc-800 bg-zinc-900/40 p-8">
          <Layers className="mx-auto mb-3 h-10 w-10 text-amber-500/80" />
          <h2 className="text-base font-semibold text-zinc-100">
            Nenhuma textura selecionada
          </h2>
          <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
            Abra um arquivo <code className="text-amber-400">.txd</code>, crie um novo dicionário ou
            arraste texturas (<code className="text-zinc-300">PNG, DDS, TGA, BMP, JPG, TIFF</code>)
            para começar a editar.
          </p>
        </div>
      </div>
    );
  }

  const bgClass =
    bgStyle === "checker"
      ? "checkerboard-dark"
      : bgStyle === "black"
        ? "bg-black"
        : "bg-white";

  return (
    <div className="flex min-w-0 flex-1 flex-col bg-zinc-950">
      {/* Canvas action toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/50 px-3 py-2">
        {/* Channel view selector (TXD Workshop RGB / Alpha Mask / Mixed View!) */}
        <div className="flex items-center rounded-lg border border-zinc-800 bg-zinc-950 p-0.5 text-xs">
          {(
            [
              ["mixed", "Mixed (RGBA)"],
              ["rgb", "Imagem (RGB)"],
              ["alpha", "Alpha / Mask"],
            ] as [ChannelViewMode, string][]
          ).map(([mode, label]) => (
            <button
              key={mode}
              onClick={() => onViewModeChange(mode)}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                viewMode === mode
                  ? "bg-amber-500 text-zinc-950"
                  : "text-zinc-400 hover:text-zinc-100"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        {/* Direct channel import/export & quick transform actions */}
        <div className="flex items-center gap-1.5">
          <button
            onClick={() =>
              onImportChannel(
                viewMode === "alpha" ? "alpha" : viewMode === "rgb" ? "rgb" : "full",
              )
            }
            title={
              viewMode === "alpha"
                ? "Importar imagem P&B diretamente no canal Alpha/Mask"
                : viewMode === "rgb"
                  ? "Substituir apenas os canais RGB mantendo o Alpha atual"
                  : "Substituir imagem completa (RGB + Alpha)"
            }
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800/80 px-2.5 py-1 text-xs font-medium text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
          >
            <Upload className="h-3.5 w-3.5" />
            {viewMode === "alpha"
              ? "Importar Mask"
              : viewMode === "rgb"
                ? "Substituir RGB"
                : "Substituir"}
          </button>

          <button
            onClick={() => onExportChannel(viewMode === "alpha" ? "alpha" : "full")}
            title={
              viewMode === "alpha"
                ? "Exportar máscara Alpha em escala de cinza"
                : "Exportar textura (PNG, DDS, TGA, BMP, JPG, TIFF)"
            }
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800/80 px-2.5 py-1 text-xs font-medium text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
          >
            <Download className="h-3.5 w-3.5" />
            {viewMode === "alpha" ? "Exportar Mask" : "Exportar"}
          </button>

          {/* ArtCraft / PhotoCraft Integration */}
          <div className="flex items-center">
            <button
              onClick={onOpenWithArtCraft}
              title="Exporta a textura em PNG com Alpha e abre imediatamente no ArtCraft / PhotoCraft"
              className="flex items-center gap-1.5 rounded-l-md border border-purple-500/50 bg-purple-500/20 px-2.5 py-1 text-xs font-semibold text-purple-200 hover:bg-purple-500 hover:text-zinc-950"
            >
              <Paintbrush className="h-3.5 w-3.5" />
              Abrir com ArtCraft
            </button>
            <button
              onClick={onPickArtCraftExe}
              title="Configurar executável do ArtCraft / PhotoCraft"
              className="rounded-r-md border border-l-0 border-purple-500/50 bg-purple-500/15 px-1.5 py-1 text-purple-300 hover:bg-purple-500/30"
            >
              <Settings className="h-3.5 w-3.5" />
            </button>
          </div>

          {artcraftSession &&
            artcraftSession.texIndex === texture.index &&
            !artcraftSession.pending && (
              <span
                title={`Monitorando ${artcraftSession.tempPngPath} — salve (Ctrl+S) no ${artcraftSession.exeName} para comparar Antes/Depois`}
                className="flex items-center gap-1.5 rounded-md border border-purple-500/35 bg-purple-500/10 px-2 py-1 text-[11px] font-medium text-purple-200"
              >
                <span className="h-2 w-2 animate-pulse rounded-full bg-purple-400" />
                Monitorando {artcraftSession.exeName}...
              </span>
            )}

          <div className="mx-1 h-4 w-px bg-zinc-800" />

          <button
            onClick={onResizeOpen}
            title="Redimensionar textura (Alt+S)"
            className="rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1 text-xs text-zinc-300 hover:bg-zinc-800"
          >
            Resize
          </button>
          <button
            onClick={onFlipVertical}
            title="Inverter textura verticalmente (Flip)"
            className="rounded-md border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            <FlipVertical2 className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Zoom & background controls */}
        <div className="flex items-center gap-1">
          <button
            onClick={() =>
              setBgStyle((b) =>
                b === "checker" ? "black" : b === "black" ? "white" : "checker",
              )
            }
            title="Alternar fundo (Quadriculado / Preto / Branco)"
            className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <Grid className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => setZoom((z) => Math.max(0.25, +(z - 0.25).toFixed(2)))}
            title="Reduzir zoom"
            className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <ZoomOut className="h-3.5 w-3.5" />
          </button>
          <span className="min-w-11 text-center text-xs tabular-nums text-zinc-300">
            {Math.round(zoom * 100)}%
          </span>
          <button
            onClick={() => setZoom((z) => Math.min(8, +(z + 0.25).toFixed(2)))}
            title="Aumentar zoom"
            className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <ZoomIn className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => setZoom(1)}
            title="Resetar zoom 100%"
            className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <Maximize2 className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Alert banner if pending ArtCraft edit belongs to another texture in this TXD */}
      {artcraftSession?.pending && artcraftSession.texIndex !== texture.index && (
        <div className="flex items-center justify-between gap-2 border-b border-purple-500/40 bg-purple-500/15 px-3 py-1.5 text-xs text-purple-100">
          <span>
            Edição pendente do <strong>{artcraftSession.exeName}</strong> detectada para{" "}
            <code className="font-mono text-amber-300">{artcraftSession.textureName}</code>.
          </span>
          <button
            onClick={() => onJumpToArtCraftTexture(artcraftSession.texIndex)}
            className="rounded bg-purple-500 px-2.5 py-0.5 text-[11px] font-semibold text-zinc-950 hover:bg-purple-400"
          >
            Revisar Antes / Depois
          </button>
        </div>
      )}

      {/* Pending ArtCraft Before/After Review OR Main scrollable preview viewport */}
      {artcraftSession?.pending && artcraftSession.texIndex === texture.index ? (
        <ArtCraftCompareView
          textureName={artcraftSession.textureName}
          exeName={artcraftSession.exeName}
          before={artcraftSession.pending.before}
          after={artcraftSession.pending.after}
          confirmLabel="Confirmar Importação no TXD"
          onConfirm={onConfirmArtCraftPending}
          onDiscard={onDiscardArtCraftPending}
        />
      ) : (
        <div
          className="relative flex flex-1 items-center justify-center overflow-auto p-6"
          onWheel={(e) => {
            if (e.ctrlKey) {
              e.preventDefault();
              setZoom((z) =>
                Math.min(8, Math.max(0.25, +(z + (e.deltaY < 0 ? 0.25 : -0.25)).toFixed(2))),
              );
            }
          }}
        >
          <div
            className={`inline-flex items-center justify-center rounded border border-zinc-700/80 shadow-2xl ${bgClass}`}
          >
            <canvas
              ref={canvasRef}
              style={{
                width: decodedSize[0] * zoom,
                height: decodedSize[1] * zoom,
                imageRendering: zoom >= 2 ? "pixelated" : "auto",
              }}
              className="block"
            />
          </div>
        </div>
      )}

      {/* Bottom Mipmap Scrubber & info bar */}
      <div className="flex items-center justify-between gap-4 border-t border-zinc-800 bg-zinc-900/60 px-4 py-2 text-xs">
        <div className="flex items-center gap-3 text-zinc-400">
          <span className="font-mono text-zinc-200">{texture.name}</span>
          {texture.mask_name && (
            <span className="text-sky-400">Mask: {texture.mask_name}</span>
          )}
          <span>
            Mip {Math.min(mipLevel, texture.mipmap_count - 1) + 1}/{texture.mipmap_count} (
            {decodedSize[0]}×{decodedSize[1]})
          </span>
        </div>

        <div className="flex items-center gap-3">
          <span className="text-[11px] text-zinc-400">Nível de Mipmap:</span>
          <input
            type="range"
            min={0}
            max={Math.max(0, texture.mipmap_count - 1)}
            value={Math.min(mipLevel, Math.max(0, texture.mipmap_count - 1))}
            disabled={texture.mipmap_count <= 1}
            onChange={(e) => onMipLevelChange(Number(e.target.value))}
            className="w-36 accent-amber-500 disabled:opacity-40"
          />
        </div>
      </div>
    </div>
  );
}
