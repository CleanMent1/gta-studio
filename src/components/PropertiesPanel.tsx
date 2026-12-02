import { useEffect, useState } from "react";
import {
  Bug,
  Check,
  Layers,
  Sparkles,
  Trash,
} from "lucide-react";
import type {
  AddressingMode,
  Compression,
  FilterMode,
  PaletteType,
  RasterFormat,
  TextureMeta,
  UpdateTexturePropsInput,
} from "../types/txd";

interface PropertiesPanelProps {
  texture: TextureMeta | null;
  onApply: (input: UpdateTexturePropsInput) => void;
  onGenerateMipmaps: (index: number) => void;
  onClearMipmaps: (index: number) => void;
}

const RASTER_OPTIONS: [RasterFormat, string][] = [
  ["C8888", "A8R8G8B8 (32-bit RGBA)"],
  ["C888", "X8R8G8B8 (32-bit RGB)"],
  ["C565", "R5G6B5 (16-bit RGB)"],
  ["C1555", "A1R5G5B5 (16-bit 1-bit Alpha)"],
  ["C4444", "A4R4G4B4 (16-bit 4-bit Alpha)"],
  ["C555", "X1R5G5B5 (16-bit RGB)"],
  ["Lum8", "LUM8 (8-bit Grayscale)"],
];

const FILTER_OPTIONS: [FilterMode, string][] = [
  ["None", "None"],
  ["Nearest", "Point (Nearest)"],
  ["Linear", "Linear (Bilinear)"],
  ["MipNearest", "Point Mip Point"],
  ["MipLinear", "Point Mip Linear"],
  ["LinearMipNearest", "Linear Mip Point"],
  ["LinearMipLinear", "Linear Mip Linear (Trilinear)"],
];

const ADDR_OPTIONS: AddressingMode[] = ["Wrap", "Mirror", "Clamp", "Border", "None"];

export function PropertiesPanel({
  texture,
  onApply,
  onGenerateMipmaps,
  onClearMipmaps,
}: PropertiesPanelProps) {
  const [name, setName] = useState("");
  const [maskName, setMaskName] = useState("");
  const [hasAlpha, setHasAlpha] = useState(false);
  const [compression, setCompression] = useState<Compression>("None");
  const [rasterFormat, setRasterFormat] = useState<RasterFormat>("C8888");
  const [paletteType, setPaletteType] = useState<PaletteType>("None");
  const [filterMode, setFilterMode] = useState<FilterMode>("Linear");
  const [uAddr, setUAddr] = useState<AddressingMode>("Wrap");
  const [vAddr, setVAddr] = useState<AddressingMode>("Wrap");
  const [autoMipmaps, setAutoMipmaps] = useState(false);
  const [showDebug, setShowDebug] = useState(false);

  useEffect(() => {
    if (!texture) return;
    setName(texture.name);
    setMaskName(texture.mask_name);
    setHasAlpha(texture.has_alpha);
    setCompression(texture.compression);
    setRasterFormat(texture.raster_format);
    setPaletteType(texture.palette_type);
    setFilterMode(texture.filter_mode);
    setUAddr(texture.u_addressing);
    setVAddr(texture.v_addressing);
    setAutoMipmaps(texture.auto_mipmaps);
  }, [texture]);

  if (!texture) {
    return (
      <aside className="flex h-full w-80 shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/70 p-4 text-xs text-zinc-500">
        Selecione uma textura para inspecionar e editar propriedades, compressão,
        mipmaps e cabeçalhos RenderWare.
      </aside>
    );
  }

  const handleApply = () => {
    onApply({
      index: texture.index,
      name,
      mask_name: maskName,
      has_alpha: hasAlpha,
      compression,
      raster_format: rasterFormat,
      palette_type: paletteType,
      filter_mode: filterMode,
      u_addressing: uAddr,
      v_addressing: vAddr,
      auto_mipmaps: autoMipmaps,
    });
  };

  const rawFlags = texture.header_debug.raster_format_raw;

  return (
    <aside className="flex h-full w-80 shrink-0 flex-col border-l border-zinc-800 bg-zinc-900/70">
      <div className="flex items-center justify-between border-b border-zinc-800 px-3.5 py-2.5">
        <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
          Propriedades
        </span>
        <button
          onClick={() => setShowDebug((s) => !s)}
          title="Debug / Cabeçalhos RenderWare & Flags 32-bit"
          className={`flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium transition ${
            showDebug
              ? "bg-amber-500/20 text-amber-400"
              : "text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
          }`}
        >
          <Bug className="h-3 w-3" />
          Debug RW
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-3.5 space-y-4 text-xs">
        {/* Identity */}
        <section className="space-y-2">
          <label className="block">
            <span className="mb-1 block text-[11px] font-medium text-zinc-400">
              Nome da Textura (máx. 31 chars)
            </span>
            <input
              value={name}
              maxLength={31}
              onChange={(e) => setName(e.target.value)}
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-amber-500/70"
            />
          </label>

          <label className="flex items-center gap-2 pt-0.5">
            <input
              type="checkbox"
              checked={hasAlpha}
              onChange={(e) => {
                const checked = e.target.checked;
                setHasAlpha(checked);
                if (checked && !maskName) {
                  setMaskName(`${name}a`.slice(0, 31));
                }
              }}
              className="accent-amber-500"
            />
            <span className="text-zinc-300">Alpha / Transparência ativa</span>
          </label>

          {hasAlpha && (
            <label className="block">
              <span className="mb-1 block text-[11px] font-medium text-zinc-400">
                Nome da Máscara Alpha (Mask Name)
              </span>
              <input
                value={maskName}
                maxLength={31}
                onChange={(e) => setMaskName(e.target.value)}
                placeholder="ex.: texturaa"
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-xs text-sky-300 outline-none focus:border-sky-500/70"
              />
            </label>
          )}
        </section>

        {/* Format & Compression */}
        <section className="space-y-2.5 border-t border-zinc-800 pt-3">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            Formato Raster & Compressão
          </div>

          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">Compressão DXT</span>
            <select
              value={compression}
              onChange={(e) => {
                const c = e.target.value as Compression;
                setCompression(c);
                if (c !== "None") {
                  setPaletteType("None");
                  if (c === "Dxt1") {
                    setRasterFormat(hasAlpha ? "C1555" : "C565");
                  } else {
                    setRasterFormat("C4444");
                  }
                }
              }}
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500/70"
            >
              <option value="None">Sem compressão (Raw / Paletizado)</option>
              <option value="Dxt1">DXT1 (Sem alpha ou recorte 1-bit)</option>
              <option value="Dxt3">DXT3 (Alpha nítido / sharp)</option>
              <option value="Dxt5">DXT5 (Alpha suave — recomendado)</option>
            </select>
          </label>

          {compression === "None" && (
            <>
              <label className="block">
                <span className="mb-1 block text-[11px] text-zinc-400">Formato de Pixel</span>
                <select
                  value={rasterFormat}
                  onChange={(e) => setRasterFormat(e.target.value as RasterFormat)}
                  className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500/70"
                >
                  {RASTER_OPTIONS.map(([val, lbl]) => (
                    <option key={val} value={val}>
                      {lbl}
                    </option>
                  ))}
                </select>
              </label>

              <label className="block">
                <span className="mb-1 block text-[11px] text-zinc-400">
                  Paleta (quantizada via libimagequant)
                </span>
                <select
                  value={paletteType}
                  onChange={(e) => setPaletteType(e.target.value as PaletteType)}
                  className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500/70"
                >
                  <option value="None">Sem paleta</option>
                  <option value="Pal8">PAL8 (256 cores)</option>
                  <option value="Pal4">PAL4 (16 cores)</option>
                </select>
              </label>
            </>
          )}

          {compression !== "None" && !texture.is_power_of_two && (
            <div className="rounded-md border border-rose-500/30 bg-rose-500/10 p-2 text-[11px] text-rose-300">
              Atenção: {texture.width}×{texture.height} não é potência de 2. Use{" "}
              <strong>Resize</strong> antes de salvar em DXT para evitar crash no GTA.
            </div>
          )}
        </section>

        {/* Mipmaps */}
        <section className="space-y-2 border-t border-zinc-800 pt-3">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              Mipmaps ({texture.mipmap_count})
            </span>
            <label className="flex items-center gap-1.5 text-[11px] text-zinc-400">
              <input
                type="checkbox"
                checked={autoMipmaps}
                onChange={(e) => setAutoMipmaps(e.target.checked)}
                className="accent-amber-500"
              />
              Auto-Mipmap
            </label>
          </div>
          <div className="grid grid-cols-2 gap-1.5">
            <button
              onClick={() => onGenerateMipmaps(texture.index)}
              className="flex items-center justify-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2 py-1.5 text-[11px] font-medium text-zinc-200 hover:border-amber-500/60 hover:text-amber-300"
            >
              <Sparkles className="h-3 w-3" />
              Gerar Mipmaps
            </button>
            <button
              onClick={() => onClearMipmaps(texture.index)}
              disabled={texture.mipmap_count <= 1}
              className="flex items-center justify-center gap-1 rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-[11px] text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200 disabled:opacity-40"
            >
              <Trash className="h-3 w-3" />
              Limpar Mips
            </button>
          </div>
        </section>

        {/* RenderWare Rendering Properties (Magic.TXD blackroads fix!) */}
        <section className="space-y-2 border-t border-zinc-800 pt-3">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            Propriedades de Renderização
          </div>
          <label className="block">
            <span className="mb-1 block text-[11px] text-zinc-400">Filtragem</span>
            <select
              value={filterMode}
              onChange={(e) => setFilterMode(e.target.value as FilterMode)}
              className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500/70"
            >
              {FILTER_OPTIONS.map(([val, lbl]) => (
                <option key={val} value={val}>
                  {lbl}
                </option>
              ))}
            </select>
          </label>
          <div className="grid grid-cols-2 gap-2">
            <label className="block">
              <span className="mb-1 block text-[11px] text-zinc-400">U Addressing</span>
              <select
                value={uAddr}
                onChange={(e) => setUAddr(e.target.value as AddressingMode)}
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500/70"
              >
                {ADDR_OPTIONS.map((a) => (
                  <option key={a} value={a}>
                    {a}
                  </option>
                ))}
              </select>
            </label>
            <label className="block">
              <span className="mb-1 block text-[11px] text-zinc-400">V Addressing</span>
              <select
                value={vAddr}
                onChange={(e) => setVAddr(e.target.value as AddressingMode)}
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 outline-none focus:border-amber-500/70"
              >
                {ADDR_OPTIONS.map((a) => (
                  <option key={a} value={a}>
                    {a}
                  </option>
                ))}
              </select>
            </label>
          </div>
        </section>

        {/* Raw RenderWare Header Debugger & 32-bit Flags (TXD Workshop feature!) */}
        {showDebug && (
          <section className="space-y-2 rounded-lg border border-amber-500/30 bg-zinc-950 p-2.5 font-mono text-[11px]">
            <div className="flex items-center gap-1.5 font-sans text-xs font-semibold text-amber-400">
              <Layers className="h-3.5 w-3.5" />
              Cabeçalho RenderWare Bruto
            </div>
            <div className="grid grid-cols-2 gap-x-2 gap-y-1 text-zinc-300">
              <span className="text-zinc-500">platform_id:</span>
              <span>{texture.header_debug.platform_id}</span>
              <span className="text-zinc-500">filter_flags:</span>
              <span>0x{texture.header_debug.filter_flags.toString(16).padStart(8, "0")}</span>
              <span className="text-zinc-500">rasterFormat:</span>
              <span>0x{rawFlags.toString(16).padStart(8, "0")}</span>
              <span className="text-zinc-500">d3dFmt/alpha:</span>
              <span>0x{texture.header_debug.d3d_format_or_alpha.toString(16).padStart(8, "0")}</span>
              <span className="text-zinc-500">depth / type:</span>
              <span>
                {texture.depth} bpp / 0x{texture.header_debug.raster_type.toString(16)}
              </span>
              <span className="text-zinc-500">comp/d3d9Flg:</span>
              <span>0x{texture.header_debug.compression_or_flags.toString(16).padStart(2, "0")}</span>
              {texture.sky_mipmap_val !== null && (
                <>
                  <span className="text-zinc-500">SkyMipmapVal:</span>
                  <span>0x{texture.sky_mipmap_val.toString(16).padStart(8, "0")}</span>
                </>
              )}
            </div>
            <div className="pt-1">
              <div className="mb-1 text-[10px] text-zinc-500">
                RasterFormat Flags (32 bits):
              </div>
              <div className="grid grid-cols-8 gap-1">
                {Array.from({ length: 32 }, (_, bit) => {
                  const on = ((rawFlags >>> bit) & 1) === 1;
                  return (
                    <div
                      key={bit}
                      title={`Bit ${bit}`}
                      className={`rounded py-0.5 text-center text-[9px] ${
                        on
                          ? "bg-amber-500/30 font-bold text-amber-300"
                          : "bg-zinc-900 text-zinc-600"
                      }`}
                    >
                      {bit}
                    </div>
                  );
                })}
              </div>
            </div>
          </section>
        )}
      </div>

      <div className="border-t border-zinc-800 bg-zinc-950/70 p-3">
        <button
          onClick={handleApply}
          className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-amber-500 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-amber-400"
        >
          <Check className="h-4 w-4" />
          Aplicar Alterações
        </button>
      </div>
    </aside>
  );
}
