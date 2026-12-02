import { useState } from "react";
import { open } from "../i18n/dialog";
import {
  CheckCircle2,
  FolderSearch,
  Hammer,
  Loader2,
  PackageOpen,
  Repeat,
  X,
} from "lucide-react";
import { imgApi } from "../api/imgApi";
import type { BatchSummary, MassExportLayout } from "../types/img";
import type { GameVersionPreset, PaletteType } from "../types/txd";

interface BatchToolsModalProps {
  presets: GameVersionPreset[];
  tolerantMode: boolean;
  onClose: () => void;
}

type BatchTab = "convert" | "build" | "export";

export function BatchToolsModal({
  presets,
  tolerantMode,
  onClose,
}: BatchToolsModalProps) {
  const [tab, setTab] = useState<BatchTab>("convert");
  const [inputRoot, setInputRoot] = useState("");
  const [outputRoot, setOutputRoot] = useState("");
  const [running, setRunning] = useState(false);
  const [summary, setSummary] = useState<BatchSummary | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Target version (Convert & Build)
  const [platformId, setPlatformId] = useState(9);
  const [rwVersion, setRwVersion] = useState("3.6.0.3");

  // Convert options
  const [compressTex, setCompressTex] = useState(true);
  const [preferDxt5, setPreferDxt5] = useState(true);
  const [genMips, setGenMips] = useState(true);
  const [clearMips, setClearMips] = useState(false);
  const [improveFilter, setImproveFilter] = useState(true);
  const [reconstructImg, setReconstructImg] = useState(false);

  // Build options
  const [palettized, setPalettized] = useState(false);
  const [paletteType, setPaletteType] = useState<PaletteType>("Pal8");

  // Export options
  const [exportExt, setExportExt] = useState("png");
  const [exportLayout, setExportLayout] = useState<MassExportLayout>("SeparateFolders");
  const [includeImgExport, setIncludeImgExport] = useState(false);

  const pickDir = async (setter: (p: string) => void, title: string) => {
    const dir = await open({ title, directory: true });
    if (typeof dir === "string") setter(dir);
  };

  const handleRun = async () => {
    if (!inputRoot || !outputRoot) {
      setError("Selecione as pastas de entrada e saída.");
      return;
    }
    setRunning(true);
    setError(null);
    setSummary(null);
    try {
      let res: BatchSummary;
      if (tab === "convert") {
        res = await imgApi.batchMassConvert({
          input_root: inputRoot,
          output_root: outputRoot,
          target_platform_id: platformId,
          target_rw_version: rwVersion,
          compress_textures: compressTex,
          prefer_dxt5_for_alpha: preferDxt5,
          generate_mipmaps: genMips,
          clear_mipmaps: clearMips,
          max_mip_levels: null,
          improve_filtering: improveFilter,
          reconstruct_img_archives: reconstructImg,
          tolerant_block_lengths: tolerantMode,
        });
      } else if (tab === "build") {
        res = await imgApi.batchMassBuild({
          input_root: inputRoot,
          output_root: outputRoot,
          target_platform_id: platformId,
          target_rw_version: rwVersion,
          compress_textures: compressTex,
          prefer_dxt5_for_alpha: preferDxt5,
          palettized,
          palette_type: paletteType,
          generate_mipmaps: genMips,
          max_mip_levels: null,
        });
      } else {
        res = await imgApi.batchMassExport({
          input_root: inputRoot,
          output_root: outputRoot,
          format_ext: exportExt,
          layout: exportLayout,
          include_img_archives: includeImgExport,
          tolerant_block_lengths: tolerantMode,
        });
      }
      setSummary(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-xs">
      <div className="flex max-h-[90vh] w-full max-w-2xl flex-col rounded-xl border border-zinc-800 bg-zinc-900 shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-zinc-800 px-4 py-3">
          <div>
            <h3 className="text-sm font-semibold text-zinc-100">
              Ferramentas em Massa (Multithreaded · Rayon)
            </h3>
            <p className="text-[11px] text-zinc-400">
              Conversão, construção por pastas/INI e exportação em lote estilo Magic.TXD
            </p>
          </div>
          <button
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Tabs */}
        <div className="flex gap-1 border-b border-zinc-800 bg-zinc-950/60 px-4 pt-2 text-xs">
          {(
            [
              ["convert", "Mass Convert", Repeat],
              ["build", "Mass Build (Pastas → TXD)", Hammer],
              ["export", "Mass Export", PackageOpen],
            ] as const
          ).map(([id, label, Icon]) => (
            <button
              key={id}
              onClick={() => {
                setTab(id);
                setSummary(null);
                setError(null);
              }}
              className={`flex items-center gap-1.5 rounded-t-lg border-x border-t px-3.5 py-2 font-medium transition ${
                tab === id
                  ? "border-zinc-800 bg-zinc-900 text-amber-400"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {label}
            </button>
          ))}
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-4 space-y-4 text-xs">
          {/* Paths */}
          <div className="space-y-2">
            <label className="block">
              <span className="mb-1 block text-[11px] text-zinc-400">Pasta de Entrada</span>
              <div className="flex gap-2">
                <input
                  value={inputRoot}
                  onChange={(e) => setInputRoot(e.target.value)}
                  placeholder="Selecione a pasta raiz de origem..."
                  className="flex-1 rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-200"
                />
                <button
                  onClick={() => pickDir(setInputRoot, "Selecionar pasta de entrada")}
                  className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-zinc-200 hover:bg-zinc-700"
                >
                  <FolderSearch className="h-3.5 w-3.5" />
                  Procurar
                </button>
              </div>
            </label>

            <label className="block">
              <span className="mb-1 block text-[11px] text-zinc-400">Pasta de Saída</span>
              <div className="flex gap-2">
                <input
                  value={outputRoot}
                  onChange={(e) => setOutputRoot(e.target.value)}
                  placeholder="Selecione a pasta de destino..."
                  className="flex-1 rounded-md border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-200"
                />
                <button
                  onClick={() => pickDir(setOutputRoot, "Selecionar pasta de saída")}
                  className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-zinc-200 hover:bg-zinc-700"
                >
                  <FolderSearch className="h-3.5 w-3.5" />
                  Procurar
                </button>
              </div>
            </label>
          </div>

          {/* Preset selector for Convert & Build */}
          {(tab === "convert" || tab === "build") && (
            <div className="grid grid-cols-2 gap-3 rounded-lg border border-zinc-800 bg-zinc-950/60 p-3">
              <label className="block">
                <span className="mb-1 block text-[11px] text-zinc-400">Jogo / Preset Alvo</span>
                <select
                  value={`${platformId}:${rwVersion}`}
                  onChange={(e) => {
                    const [p, v] = e.target.value.split(":");
                    setPlatformId(Number(p));
                    setRwVersion(v);
                  }}
                  className="w-full rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-100"
                >
                  {presets.map((p) => (
                    <option
                      key={p.id}
                      value={`${p.platform_id}:${p.rw_version_str}`}
                    >
                      {p.name} ({p.platform} · {p.rw_version_str})
                    </option>
                  ))}
                </select>
              </label>

              <div className="flex flex-col justify-center space-y-1.5">
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={compressTex}
                    onChange={(e) => setCompressTex(e.target.checked)}
                    className="accent-amber-500"
                  />
                  <span>Comprimir texturas POT (DXT1 / {preferDxt5 ? "DXT5" : "DXT3"})</span>
                </label>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={genMips && !clearMips}
                    disabled={clearMips}
                    onChange={(e) => setGenMips(e.target.checked)}
                    className="accent-amber-500"
                  />
                  <span>Gerar Mipmaps automaticamente</span>
                </label>
              </div>
            </div>
          )}

          {/* Convert specific */}
          {tab === "convert" && (
            <div className="grid grid-cols-2 gap-2.5 rounded-lg border border-zinc-800 bg-zinc-950/40 p-3">
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={improveFilter}
                  onChange={(e) => setImproveFilter(e.target.checked)}
                  className="accent-amber-500"
                />
                <span>Melhorar Filtragem (corrige blackroads)</span>
              </label>
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={clearMips}
                  onChange={(e) => setClearMips(e.target.checked)}
                  className="accent-amber-500"
                />
                <span>Limpar Mipmaps existentes</span>
              </label>
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={preferDxt5}
                  onChange={(e) => setPreferDxt5(e.target.checked)}
                  className="accent-amber-500"
                />
                <span>Preferir DXT5 para transparência</span>
              </label>
              <label className="flex items-center gap-2 text-amber-300">
                <input
                  type="checkbox"
                  checked={reconstructImg}
                  onChange={(e) => setReconstructImg(e.target.checked)}
                  className="accent-amber-500"
                />
                <span>Reconstruir arquivos .IMG encontrados</span>
              </label>
            </div>
          )}

          {/* Build specific */}
          {tab === "build" && (
            <div className="space-y-2 rounded-lg border border-zinc-800 bg-zinc-950/40 p-3">
              <p className="text-[11px] text-zinc-400">
                Cada subpasta com imagens (<code>PNG/DDS/TGA/BMP/JPG/TIFF</code>) gera um{" "}
                <code>&lt;nome_da_pasta&gt;.txd</code>. Suporta arquivo opcional{" "}
                <code className="text-amber-400">build.ini</code> dentro de cada pasta (chaves:{" "}
                <code>compressed</code>, <code>palettized</code>, <code>genMipmaps</code>,{" "}
                <code>uAddress</code>, <code>vAddress</code>, <code>filtering</code>).
              </p>
              {!compressTex && (
                <div className="flex items-center gap-4 pt-1">
                  <label className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={palettized}
                      onChange={(e) => setPalettized(e.target.checked)}
                      className="accent-amber-500"
                    />
                    <span>Paletizar (libimagequant)</span>
                  </label>
                  {palettized && (
                    <select
                      value={paletteType}
                      onChange={(e) => setPaletteType(e.target.value as PaletteType)}
                      className="rounded border border-zinc-800 bg-zinc-900 px-2 py-1 text-zinc-100"
                    >
                      <option value="Pal8">PAL8 (256 cores)</option>
                      <option value="Pal4">PAL4 (16 cores)</option>
                    </select>
                  )}
                </div>
              )}
            </div>
          )}

          {/* Export specific */}
          {tab === "export" && (
            <div className="space-y-3 rounded-lg border border-zinc-800 bg-zinc-950/40 p-3">
              <div className="grid grid-cols-2 gap-3">
                <label className="block">
                  <span className="mb-1 block text-[11px] text-zinc-400">Formato de Imagem</span>
                  <select
                    value={exportExt}
                    onChange={(e) => setExportExt(e.target.value)}
                    className="w-full rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-100"
                  >
                    <option value="png">PNG (Recomendado)</option>
                    <option value="dds">DDS (Preserva DXT + Mipmaps)</option>
                    <option value="tga">TGA</option>
                    <option value="bmp">BMP</option>
                    <option value="jpg">JPEG</option>
                    <option value="tiff">TIFF</option>
                  </select>
                </label>

                <label className="block">
                  <span className="mb-1 block text-[11px] text-zinc-400">Organização de Saída</span>
                  <select
                    value={exportLayout}
                    onChange={(e) => setExportLayout(e.target.value as MassExportLayout)}
                    className="w-full rounded-md border border-zinc-800 bg-zinc-900 px-2 py-1.5 text-zinc-100"
                  >
                    <option value="SeparateFolders">Em pastas separadas por TXD</option>
                    <option value="PrefixedWithTxd">Prefixado com nome do TXD</option>
                    <option value="TextureNameOnly">Apenas nome da textura</option>
                  </select>
                </label>
              </div>
              <label className="flex items-center gap-2 text-amber-300">
                <input
                  type="checkbox"
                  checked={includeImgExport}
                  onChange={(e) => setIncludeImgExport(e.target.checked)}
                  className="accent-amber-500"
                />
                <span>Também extrair texturas de dentro de arquivos .IMG</span>
              </label>
            </div>
          )}

          {/* Error or Result Summary */}
          {error && (
            <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 p-3 text-rose-300">
              {error}
            </div>
          )}

          {summary && (
            <div className="space-y-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3 text-emerald-200">
              <div className="flex items-center gap-2 font-semibold">
                <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                Operação concluída!
              </div>
              <div className="flex flex-wrap gap-4 text-[11px]">
                <span>Arquivos TXD: <strong>{summary.files_processed}</strong></span>
                <span>Texturas: <strong>{summary.textures_processed}</strong></span>
                {summary.img_archives_processed > 0 && (
                  <span>Arquivos IMG: <strong>{summary.img_archives_processed}</strong></span>
                )}
                <span>Erros: <strong>{summary.errors.length}</strong></span>
              </div>
              {summary.errors.length > 0 && (
                <div className="max-h-28 overflow-y-auto rounded bg-zinc-950 p-2 font-mono text-[10px] text-rose-300">
                  {summary.errors.slice(0, 50).map((e, i) => (
                    <div key={i}>{e}</div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex justify-end gap-2 border-t border-zinc-800 px-4 py-3 text-xs">
          <button
            onClick={onClose}
            className="rounded-lg border border-zinc-700 px-3.5 py-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            Fechar
          </button>
          <button
            disabled={running}
            onClick={handleRun}
            className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-5 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-40"
          >
            {running && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
            {running
              ? "Processando..."
              : tab === "convert"
                ? "Converter em Massa"
                : tab === "build"
                  ? "Construir TXDs"
                  : "Exportar em Massa"}
          </button>
        </div>
      </div>
    </div>
  );
}
