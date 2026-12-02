import { useState } from "react";
import { Info, X } from "lucide-react";
import type {
  AddTextureInput,
  Compression,
  GameVersionPreset,
  PaletteType,
  RasterFormat,
} from "../types/txd";

interface ModalFrameProps {
  title: string;
  onClose: () => void;
  children: React.ReactNode;
}

function ModalFrame({ title, onClose, children }: ModalFrameProps) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
      <div className="w-full max-w-md rounded-xl border border-zinc-800 bg-zinc-900 shadow-2xl">
        <div className="flex items-center justify-between border-b border-zinc-800 px-4 py-3">
          <h3 className="text-sm font-semibold text-zinc-100">{title}</h3>
          <button
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="p-4">{children}</div>
      </div>
    </div>
  );
}

interface VersionModalProps {
  title: string;
  confirmLabel: string;
  presets: GameVersionPreset[];
  initialPlatformId?: number;
  initialVersion?: string;
  onConfirm: (platformId: number, rwVersion: string) => void;
  onClose: () => void;
}

export function VersionModal({
  title,
  confirmLabel,
  presets,
  initialPlatformId = 9,
  initialVersion = "3.6.0.3",
  onConfirm,
  onClose,
}: VersionModalProps) {
  const [platformId, setPlatformId] = useState(initialPlatformId);
  const [rwVersion, setRwVersion] = useState(initialVersion);

  return (
    <ModalFrame title={title} onClose={onClose}>
      <div className="space-y-3 text-xs">
        <div>
          <span className="mb-1.5 block text-[11px] font-medium text-zinc-400">
            Presets de Jogo (PC — v1)
          </span>
          <div className="grid grid-cols-1 gap-1.5">
            {presets.map((p) => {
              const active =
                p.platform_id === platformId && p.rw_version_str === rwVersion;
              return (
                <button
                  key={p.id}
                  onClick={() => {
                    setPlatformId(p.platform_id);
                    setRwVersion(p.rw_version_str);
                  }}
                  className={`flex items-center justify-between rounded-lg border px-3 py-2 text-left transition ${
                    active
                      ? "border-amber-500 bg-amber-500/10 text-amber-200"
                      : "border-zinc-800 bg-zinc-950 text-zinc-300 hover:border-zinc-700"
                  }`}
                >
                  <span className="font-medium">{p.name}</span>
                  <span className="font-mono text-[11px] text-zinc-400">
                    {p.platform} · {p.rw_version_str}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-2 border-t border-zinc-800 pt-3">
          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">Plataforma</span>
            <select
              value={platformId}
              onChange={(e) => setPlatformId(Number(e.target.value))}
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-zinc-100"
            >
              <option value={9}>Direct3D 9 (GTA SA)</option>
              <option value={8}>Direct3D 8 (GTA III / VC)</option>
            </select>
          </label>
          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">Versão RW</span>
            <input
              value={rwVersion}
              onChange={(e) => setRwVersion(e.target.value)}
              placeholder="3.6.0.3"
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-100"
            />
          </label>
        </div>

        <div className="flex justify-end gap-2 pt-2">
          <button
            onClick={onClose}
            className="rounded-lg border border-zinc-700 px-3 py-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            Cancelar
          </button>
          <button
            onClick={() => onConfirm(platformId, rwVersion)}
            className="rounded-lg bg-amber-500 px-4 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </ModalFrame>
  );
}

interface AddTextureModalProps {
  filePath: string;
  onConfirm: (input: AddTextureInput) => void;
  onClose: () => void;
}

export function AddTextureModal({
  filePath,
  onConfirm,
  onClose,
}: AddTextureModalProps) {
  const defaultName =
    filePath
      .split(/[/\\]/)
      .pop()
      ?.replace(/\.[^.]+$/, "")
      .slice(0, 31) ?? "texture";

  const [name, setName] = useState(defaultName);
  const [maskName, setMaskName] = useState("");
  const [compression, setCompression] = useState<Compression>("Dxt1");
  const [rasterFormat, setRasterFormat] = useState<RasterFormat>("C8888");
  const [paletteType, setPaletteType] = useState<PaletteType>("None");
  const [genMipmaps, setGenMipmaps] = useState(true);

  return (
    <ModalFrame title="Adicionar Textura ao TXD" onClose={onClose}>
      <div className="space-y-3 text-xs">
        <div className="truncate rounded bg-zinc-950 px-2.5 py-1.5 font-mono text-[11px] text-zinc-400">
          {filePath}
        </div>

        <div className="grid grid-cols-2 gap-2">
          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">Nome</span>
            <input
              value={name}
              maxLength={31}
              onChange={(e) => setName(e.target.value)}
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-100"
            />
          </label>
          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">
              Mask Name (opcional)
            </span>
            <input
              value={maskName}
              maxLength={31}
              onChange={(e) => setMaskName(e.target.value)}
              placeholder="ex.: texturaa"
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-sky-300"
            />
          </label>
        </div>

        <label className="block">
          <span className="mb-1 block text-[11px] text-zinc-400">Compressão</span>
          <select
            value={compression}
            onChange={(e) => {
              const c = e.target.value as Compression;
              setCompression(c);
              if (c !== "None") setPaletteType("None");
            }}
            className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-zinc-100"
          >
            <option value="Dxt1">DXT1 (Texturas sem transparência — 2x mais leve)</option>
            <option value="Dxt5">DXT5 (Texturas com transparência suave)</option>
            <option value="Dxt3">DXT3 (Texturas com recorte nítido)</option>
            <option value="None">Sem compressão (Sprites / HUD / player.img)</option>
          </select>
        </label>

        {compression === "None" && (
          <div className="grid grid-cols-2 gap-2">
            <label className="block">
              <span className="mb-1 block text-[11px] text-zinc-400">Pixel Format</span>
              <select
                value={rasterFormat}
                onChange={(e) => setRasterFormat(e.target.value as RasterFormat)}
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-zinc-100"
              >
                <option value="C8888">A8R8G8B8 (32-bit)</option>
                <option value="C888">X8R8G8B8 (32-bit RGB)</option>
                <option value="C565">R5G6B5 (16-bit)</option>
                <option value="C1555">A1R5G5B5 (16-bit)</option>
                <option value="C4444">A4R4G4B4 (16-bit)</option>
                <option value="Lum8">LUM8 (Grayscale)</option>
              </select>
            </label>
            <label className="block">
              <span className="mb-1 block text-[11px] text-zinc-400">Paleta</span>
              <select
                value={paletteType}
                onChange={(e) => setPaletteType(e.target.value as PaletteType)}
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-zinc-100"
              >
                <option value="None">Nenhuma</option>
                <option value="Pal8">PAL8 (256 cores)</option>
                <option value="Pal4">PAL4 (16 cores)</option>
              </select>
            </label>
          </div>
        )}

        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={genMipmaps}
            onChange={(e) => setGenMipmaps(e.target.checked)}
            className="accent-amber-500"
          />
          <span className="text-zinc-200">Gerar cadeia de Mipmaps automaticamente</span>
        </label>

        {/* Magic.TXD-inspired helpful modding notice */}
        <div className="flex gap-2 rounded-lg border border-amber-500/25 bg-amber-500/5 p-2.5 text-[11px] leading-relaxed text-zinc-300">
          <Info className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
          <span>
            {compression !== "None"
              ? "DXT exige dimensões potência de 2 (64, 128, 256, 512...). Use DXT1 sem alpha, DXT5 com transparência e evite comprimir sprites de HUD ou player.img."
              : "Sem compressão preserva qualidade máxima — ideal para HUD, menus, player.img e texturas críticas de vehicle.txd."}
          </span>
        </div>

        <div className="flex justify-end gap-2 pt-2">
          <button
            onClick={onClose}
            className="rounded-lg border border-zinc-700 px-3 py-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            Cancelar
          </button>
          <button
            onClick={() =>
              onConfirm({
                path: filePath,
                name,
                mask_name: maskName || undefined,
                compression,
                raster_format: rasterFormat,
                palette_type: paletteType,
                gen_mipmaps: genMipmaps,
              })
            }
            className="rounded-lg bg-amber-500 px-4 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
          >
            Adicionar
          </button>
        </div>
      </div>
    </ModalFrame>
  );
}

interface ResizeModalProps {
  currentWidth: number;
  currentHeight: number;
  onConfirm: (width: number, height: number) => void;
  onClose: () => void;
}

const POW2_SIZES = [16, 32, 64, 128, 256, 512, 1024, 2048];

export function ResizeModal({
  currentWidth,
  currentHeight,
  onConfirm,
  onClose,
}: ResizeModalProps) {
  const [width, setWidth] = useState(currentWidth);
  const [height, setHeight] = useState(currentHeight);

  return (
    <ModalFrame title="Redimensionar Textura" onClose={onClose}>
      <div className="space-y-3 text-xs">
        <div className="grid grid-cols-2 gap-3">
          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">Largura (px)</span>
            <input
              type="number"
              min={1}
              max={4096}
              value={width}
              onChange={(e) => setWidth(Math.max(1, Number(e.target.value)))}
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-100"
            />
          </label>
          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">Altura (px)</span>
            <input
              type="number"
              min={1}
              max={4096}
              value={height}
              onChange={(e) => setHeight(Math.max(1, Number(e.target.value)))}
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-100"
            />
          </label>
        </div>

        <div>
          <span className="mb-1.5 block text-[11px] text-zinc-400">
            Atalhos Potência de 2 (quadrada)
          </span>
          <div className="flex flex-wrap gap-1.5">
            {POW2_SIZES.map((s) => (
              <button
                key={s}
                onClick={() => {
                  setWidth(s);
                  setHeight(s);
                }}
                className="rounded border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-[11px] text-zinc-300 hover:border-amber-500/60 hover:text-amber-300"
              >
                {s}×{s}
              </button>
            ))}
          </div>
        </div>

        <div className="flex justify-end gap-2 pt-2">
          <button
            onClick={onClose}
            className="rounded-lg border border-zinc-700 px-3 py-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            Cancelar
          </button>
          <button
            onClick={() => onConfirm(width, height)}
            className="rounded-lg bg-amber-500 px-4 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
          >
            Aplicar Resize
          </button>
        </div>
      </div>
    </ModalFrame>
  );
}
