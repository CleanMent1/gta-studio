import { useEffect, useRef, useState } from "react";
import {
  Check,
  Columns2,
  Paintbrush,
  SlidersHorizontal,
  X,
} from "lucide-react";
import type { ArtCraftDecodedRgba } from "../api/artcraftApi";

export type CompareMode = "slider" | "side_by_side";

interface ArtCraftCompareViewProps {
  textureName: string;
  exeName: string;
  before: ArtCraftDecodedRgba;
  after: ArtCraftDecodedRgba;
  confirmLabel?: string;
  compact?: boolean;
  onConfirm: () => void;
  onDiscard: () => void;
  /** Optional second, less prominent confirm action (e.g. write into the original file). */
  altConfirmLabel?: string;
  onAltConfirm?: () => void;
}

function drawRgbaToCanvas(
  canvas: HTMLCanvasElement | null,
  img: ArtCraftDecodedRgba,
) {
  if (!canvas || img.width === 0 || img.height === 0) return;
  canvas.width = img.width;
  canvas.height = img.height;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const clamped = new Uint8ClampedArray(img.rgba.length);
  clamped.set(img.rgba);
  ctx.putImageData(new ImageData(clamped, img.width, img.height), 0, 0);
}

/**
 * Interactive Before vs After visual comparison for pending ArtCraft / PhotoCraft edits.
 * Lets the user inspect pixel-level changes via a Curtain Slider or Side-by-Side view
 * before confirming import into the TXD / IMG.
 */
export function ArtCraftCompareView({
  textureName,
  exeName,
  before,
  after,
  confirmLabel = "Confirmar Importação",
  compact = false,
  onConfirm,
  onDiscard,
  altConfirmLabel,
  onAltConfirm,
}: ArtCraftCompareViewProps) {
  const [mode, setMode] = useState<CompareMode>("side_by_side");
  const [splitPct, setSplitPct] = useState(50);

  const beforeSliderRef = useRef<HTMLCanvasElement | null>(null);
  const afterSliderRef = useRef<HTMLCanvasElement | null>(null);
  const beforeSideRef = useRef<HTMLCanvasElement | null>(null);
  const afterSideRef = useRef<HTMLCanvasElement | null>(null);
  const stageRef = useRef<HTMLDivElement | null>(null);
  const draggingRef = useRef(false);

  useEffect(() => {
    if (mode === "slider") {
      drawRgbaToCanvas(beforeSliderRef.current, before);
      drawRgbaToCanvas(afterSliderRef.current, after);
    } else {
      drawRgbaToCanvas(beforeSideRef.current, before);
      drawRgbaToCanvas(afterSideRef.current, after);
    }
  }, [before, after, mode]);

  const updateSplitFromClientX = (clientX: number) => {
    const el = stageRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return;
    const pct = ((clientX - rect.left) / rect.width) * 100;
    setSplitPct(Math.max(0, Math.min(100, pct)));
  };

  const dimsChanged =
    before.width !== after.width || before.height !== after.height;

  return (
    <div
      className={`flex flex-col rounded-xl border border-purple-500/50 bg-zinc-950/95 shadow-2xl ${
        compact ? "p-2.5 space-y-2" : "flex-1 min-h-0 m-3 p-3.5 space-y-3"
      }`}
    >
      {/* Header Banner */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 pb-2">
        <div className="flex min-w-0 items-center gap-2">
          <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md bg-purple-500/20 text-purple-300">
            <Paintbrush className="h-3.5 w-3.5" />
          </span>
          <div className="min-w-0">
            <div className="flex items-center gap-1.5 text-xs font-semibold text-purple-200">
              <span className="truncate">Edição pendente do {exeName}</span>
              <span className="rounded bg-amber-500/20 px-1.5 py-0.5 font-mono text-[10px] text-amber-300">
                Pendente
              </span>
            </div>
            <div className="truncate font-mono text-[10px] text-zinc-400">
              {textureName} · Antes {before.width}×{before.height} → Depois{" "}
              <span className={dimsChanged ? "font-semibold text-amber-300" : ""}>
                {after.width}×{after.height}
              </span>
            </div>
          </div>
        </div>

        {/* Mode toggle + Confirm / Discard actions */}
        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <div className="flex items-center rounded-md border border-zinc-800 bg-zinc-900 p-0.5 text-[10px]">
            <button
              onClick={() => setMode("side_by_side")}
              className={`flex items-center gap-1 rounded px-2 py-0.5 font-medium transition ${
                mode === "side_by_side"
                  ? "bg-purple-500 text-zinc-950"
                  : "text-zinc-400 hover:text-zinc-100"
              }`}
            >
              <Columns2 className="h-3 w-3" />
              Lado a Lado
            </button>
            <button
              onClick={() => setMode("slider")}
              className={`flex items-center gap-1 rounded px-2 py-0.5 font-medium transition ${
                mode === "slider"
                  ? "bg-purple-500 text-zinc-950"
                  : "text-zinc-400 hover:text-zinc-100"
              }`}
            >
              <SlidersHorizontal className="h-3 w-3" />
              Cortina
            </button>
          </div>

          <button
            onClick={onDiscard}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1 font-medium text-zinc-300 hover:border-rose-500/50 hover:text-rose-300"
          >
            <X className="h-3.5 w-3.5" />
            Descartar
          </button>
          {onAltConfirm && altConfirmLabel && (
            <button
              onClick={onAltConfirm}
              className="flex items-center gap-1 rounded-md border border-amber-500/40 bg-zinc-900 px-2.5 py-1 font-medium text-amber-300 hover:border-amber-400 hover:bg-amber-500/10"
            >
              {altConfirmLabel}
            </button>
          )}
          <button
            onClick={onConfirm}
            className="flex items-center gap-1 rounded-md bg-emerald-500 px-3 py-1 font-semibold text-zinc-950 hover:bg-emerald-400"
          >
            <Check className="h-3.5 w-3.5" />
            {confirmLabel}
          </button>
        </div>
      </div>

      {/* Comparison Stage */}
      {mode === "slider" ? (
        <div className={`flex flex-col items-center justify-center gap-2 ${compact ? "" : "min-h-0 flex-1"}`}>
          <div
            ref={stageRef}
            onPointerDown={(e) => {
              draggingRef.current = true;
              (e.currentTarget as HTMLDivElement).setPointerCapture(e.pointerId);
              updateSplitFromClientX(e.clientX);
            }}
            onPointerMove={(e) => {
              if (!draggingRef.current) return;
              updateSplitFromClientX(e.clientX);
            }}
            onPointerUp={() => {
              draggingRef.current = false;
            }}
            className={`relative select-none overflow-hidden rounded-lg border border-zinc-800 checkerboard-dark cursor-ew-resize ${
              compact ? "h-60 w-full" : "h-full w-full max-h-[560px] max-w-[780px] aspect-square"
            }`}
          >
            {/* Base layer: DEPOIS (ArtCraft) */}
            <canvas
              ref={afterSliderRef}
              className="pointer-events-none absolute inset-0 h-full w-full object-contain"
              style={{ imageRendering: after.width <= 64 ? "pixelated" : "auto" }}
            />

            {/* Clipped top layer: ANTES (TXD original) */}
            <div
              className="pointer-events-none absolute inset-0"
              style={{ clipPath: `inset(0 ${100 - splitPct}% 0 0)` }}
            >
              <canvas
                ref={beforeSliderRef}
                className="h-full w-full object-contain"
                style={{ imageRendering: before.width <= 64 ? "pixelated" : "auto" }}
              />
            </div>

            {/* Divider line + handle */}
            <div
              className="pointer-events-none absolute bottom-0 top-0 w-0.5 bg-amber-400 shadow-[0_0_8px_rgba(251,191,36,0.9)]"
              style={{ left: `${splitPct}%` }}
            >
              <div className="absolute left-1/2 top-1/2 flex h-7 w-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border-2 border-amber-400 bg-zinc-950/90 text-amber-300 shadow-lg">
                <SlidersHorizontal className="h-3.5 w-3.5" />
              </div>
            </div>

            {/* Corner labels */}
            <span className="pointer-events-none absolute left-2 top-2 rounded bg-zinc-950/85 px-2 py-0.5 font-mono text-[10px] font-semibold text-zinc-200">
              ANTES (TXD)
            </span>
            <span className="pointer-events-none absolute right-2 top-2 rounded bg-purple-600/90 px-2 py-0.5 font-mono text-[10px] font-semibold text-white">
              DEPOIS ({exeName})
            </span>
          </div>

          <div className="flex w-full max-w-[780px] items-center gap-2 text-[10px] text-zinc-400">
            <span>Antes</span>
            <input
              type="range"
              min={0}
              max={100}
              value={Math.round(splitPct)}
              onChange={(e) => setSplitPct(Number(e.target.value))}
              className="flex-1 accent-amber-400"
            />
            <span>Depois</span>
          </div>
        </div>
      ) : (
        <div className={`grid grid-cols-2 gap-2.5 ${compact ? "" : "min-h-0 flex-1"}`}>
          <div className="flex min-h-0 flex-col overflow-hidden rounded-lg border border-zinc-800 bg-zinc-900/50">
            <div className="flex items-center justify-between border-b border-zinc-800 px-2.5 py-1 text-[10px] font-semibold text-zinc-300">
              <span>ANTES (TXD Atual)</span>
              <span className="font-mono text-zinc-500">
                {before.width}×{before.height}
              </span>
            </div>
            <div
              className={`flex items-center justify-center p-2 checkerboard-dark ${
                compact ? "h-52" : "min-h-0 flex-1"
              }`}
            >
              <canvas
                ref={beforeSideRef}
                className="max-h-full max-w-full object-contain"
                style={{ imageRendering: before.width <= 64 ? "pixelated" : "auto" }}
              />
            </div>
          </div>

          <div className="flex min-h-0 flex-col overflow-hidden rounded-lg border border-purple-500/40 bg-zinc-900/50">
            <div className="flex items-center justify-between border-b border-purple-500/30 bg-purple-500/10 px-2.5 py-1 text-[10px] font-semibold text-purple-200">
              <span>DEPOIS ({exeName})</span>
              <span className="font-mono text-purple-300">
                {after.width}×{after.height}
              </span>
            </div>
            <div
              className={`flex items-center justify-center p-2 checkerboard-dark ${
                compact ? "h-52" : "min-h-0 flex-1"
              }`}
            >
              <canvas
                ref={afterSideRef}
                className="max-h-full max-w-full object-contain"
                style={{ imageRendering: after.width <= 64 ? "pixelated" : "auto" }}
              />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
