import { useEffect, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Copy,
  FolderOpen,
  ImagePlus,
  Search,
  Trash2,
} from "lucide-react";
import type { GameFileEntry } from "../types/catalog";
import type { TextureMeta } from "../types/txd";
import { txdApi } from "../api/txdApi";

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${bytes} B`;
}

interface TextureThumbProps {
  index: number;
  revision: number;
}

function TextureThumb({ index, revision }: TextureThumbProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    let active = true;
    txdApi
      .getTextureRgba(index, 0, "mixed")
      .then(({ width, height, rgba }) => {
        if (!active || !canvasRef.current || width === 0 || height === 0) return;
        const off = document.createElement("canvas");
        off.width = width;
        off.height = height;
        const octx = off.getContext("2d");
        if (!octx) return;
        octx.putImageData(new ImageData(new Uint8ClampedArray(rgba), width, height), 0, 0);

        const c = canvasRef.current;
        const ctx = c.getContext("2d");
        if (!ctx) return;
        ctx.clearRect(0, 0, c.width, c.height);
        const scale = Math.min(c.width / width, c.height / height);
        const dw = width * scale;
        const dh = height * scale;
        ctx.drawImage(off, (c.width - dw) / 2, (c.height - dh) / 2, dw, dh);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [index, revision]);

  return (
    <canvas
      ref={canvasRef}
      width={40}
      height={40}
      className="h-10 w-10 shrink-0 rounded border border-zinc-700/60 checkerboard-dark"
    />
  );
}

interface TextureListProps {
  textures: TextureMeta[];
  selectedIndex: number | null;
  revision: number;
  activeTxdPath: string | null;
  standaloneTxds: GameFileEntry[];
  onOpenStandaloneTxd: (absPath: string) => void;
  onSelect: (index: number) => void;
  onAdd: () => void;
  onDelete: (index: number) => void;
  onDuplicate: (index: number) => void;
  onMoveUp: (index: number) => void;
  onMoveDown: (index: number) => void;
  /** Lower-case names of textures that differ from the game's version (shown with a dot). */
  modifiedNames?: string[];
  /** Lower-case names of textures the game's version does not have. */
  addedNames?: string[];
}

export function TextureList({
  textures,
  selectedIndex,
  revision,
  activeTxdPath,
  standaloneTxds,
  onOpenStandaloneTxd,
  onSelect,
  onAdd,
  onDelete,
  onDuplicate,
  onMoveUp,
  onMoveDown,
  modifiedNames = [],
  addedNames = [],
}: TextureListProps) {
  const [sidebarMode, setSidebarMode] = useState<"textures" | "game_txds">("textures");
  const [query, setQuery] = useState("");
  const [txdFileQuery, setTxdFileQuery] = useState("");

  // Auto-show game's loose TXDs when a GTA folder is loaded and no TXD is open yet
  useEffect(() => {
    if (textures.length === 0 && standaloneTxds.length > 0 && !activeTxdPath) {
      setSidebarMode("game_txds");
    }
  }, [textures.length, standaloneTxds.length, activeTxdPath]);

  const q = query.trim().toLowerCase();
  const filtered = q
    ? textures.filter(
        (t) =>
          t.name.toLowerCase().includes(q) ||
          t.mask_name.toLowerCase().includes(q) ||
          t.compression.toLowerCase().includes(q),
      )
    : textures;

  const fq = txdFileQuery.trim().toLowerCase();
  const filteredGameTxds = fq
    ? standaloneTxds.filter(
        (f) =>
          f.name.toLowerCase().includes(fq) ||
          f.rel_path.toLowerCase().includes(fq),
      )
    : standaloneTxds;

  return (
    <aside className="flex h-full w-72 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/70 dark:bg-zinc-900/70">
      {/* Sub-tabs when GTA global folder has loose TXDs */}
      {standaloneTxds.length > 0 && (
        <div className="grid grid-cols-2 border-b border-zinc-800 text-[11px] font-semibold">
          <button
            onClick={() => setSidebarMode("textures")}
            className={`border-b-2 py-2 transition ${
              sidebarMode === "textures"
                ? "border-amber-500 text-amber-400"
                : "border-transparent text-zinc-400 hover:text-zinc-200"
            }`}
          >
            Texturas ({textures.length})
          </button>
          <button
            onClick={() => setSidebarMode("game_txds")}
            className={`flex items-center justify-center gap-1 border-b-2 py-2 transition ${
              sidebarMode === "game_txds"
                ? "border-amber-500 text-amber-400"
                : "border-transparent text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <FolderOpen className="h-3 w-3" />
            TXDs do Jogo ({standaloneTxds.length})
          </button>
        </div>
      )}

      {sidebarMode === "game_txds" && standaloneTxds.length > 0 ? (
        <>
          <div className="border-b border-zinc-800 px-2.5 py-2">
            <div className="relative">
              <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
              <input
                value={txdFileQuery}
                onChange={(e) => setTxdFileQuery(e.target.value)}
                placeholder="Buscar hud, fonts, vehicle, grass..."
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-200 placeholder-zinc-500 outline-none focus:border-amber-500/70"
              />
            </div>
          </div>
          <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
            {filteredGameTxds.map((f) => {
              const isCurrent =
                activeTxdPath?.toLowerCase() === f.abs_path.toLowerCase();
              return (
                <button
                  key={f.abs_path}
                  onClick={() => {
                    onOpenStandaloneTxd(f.abs_path);
                    setSidebarMode("textures");
                  }}
                  className={`flex w-full flex-col rounded-lg border px-2.5 py-2 text-left transition ${
                    isCurrent
                      ? "border-amber-500/70 bg-amber-500/15"
                      : "border-transparent bg-zinc-950/50 hover:border-zinc-700 hover:bg-zinc-800/70"
                  }`}
                >
                  <div className="flex items-center justify-between gap-1 text-xs">
                    <span className="truncate font-mono font-semibold text-zinc-100">
                      {f.name}
                    </span>
                    <span className="shrink-0 font-mono text-[10px] text-zinc-400">
                      {formatBytes(f.size_bytes)}
                    </span>
                  </div>
                  <span className="mt-0.5 truncate font-mono text-[10px] text-zinc-500">
                    {f.rel_path}
                  </span>
                </button>
              );
            })}
          </div>
        </>
      ) : (
        <>
          <div className="flex items-center justify-between border-b border-zinc-800 px-3 py-2.5">
            <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
              Texturas ({textures.length})
            </span>
            <div className="flex items-center gap-1">
              <button
                onClick={onAdd}
                title="Adicionar textura (PNG, DDS, TGA, BMP, JPG, TIFF)"
                className="flex items-center gap-1 rounded bg-amber-500 px-2 py-1 text-xs font-semibold text-zinc-950 transition hover:bg-amber-400"
              >
                <ImagePlus className="h-3.5 w-3.5" />
                Add
              </button>
            </div>
          </div>

          <div className="border-b border-zinc-800 px-2.5 py-2">
            <div className="relative">
              <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Filtrar por nome, mask ou DXT..."
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-2.5 text-xs text-zinc-200 placeholder-zinc-500 outline-none focus:border-amber-500/70"
              />
            </div>
          </div>

          <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
            {filtered.length === 0 ? (
              <div className="px-3 py-8 text-center text-xs text-zinc-500">
                {textures.length === 0
                  ? "TXD vazio. Clique em Add ou arraste imagens aqui."
                  : "Nenhuma textura corresponde ao filtro."}
              </div>
            ) : (
              filtered.map((tex) => {
                const isSelected = tex.index === selectedIndex;
                const fmtBadge =
                  tex.compression !== "None"
                    ? tex.compression.toUpperCase()
                    : tex.palette_type !== "None"
                      ? tex.palette_type.toUpperCase()
                      : tex.raster_format.replace(/^C/, "");
                return (
                  <div
                    key={`${tex.index}-${tex.name}`}
                    onClick={() => onSelect(tex.index)}
                    className={`group flex cursor-pointer items-center gap-2.5 rounded-lg border px-2 py-1.5 transition ${
                      isSelected
                        ? "border-amber-500/70 bg-amber-500/10"
                        : "border-transparent hover:border-zinc-700/70 hover:bg-zinc-800/60"
                    }`}
                  >
                    <TextureThumb index={tex.index} revision={revision} />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-1">
                        <span className="flex min-w-0 items-center gap-1 truncate text-xs font-medium text-zinc-100">
                          {modifiedNames.includes(tex.name.toLowerCase()) && (
                            <span
                              title="Diferente do original do jogo"
                              className="h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400"
                            />
                          )}
                          {addedNames.includes(tex.name.toLowerCase()) && (
                            <span
                              title="Não existe no original do jogo"
                              className="h-1.5 w-1.5 shrink-0 rounded-full bg-sky-400"
                            />
                          )}
                          <span className="truncate">{tex.name || `(sem nome #${tex.index})`}</span>
                        </span>
                        <span className="shrink-0 rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-semibold text-amber-400">
                          {fmtBadge}
                        </span>
                      </div>
                      <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-zinc-400">
                        <span>
                          {tex.width}×{tex.height}
                        </span>
                        <span>·</span>
                        <span>
                          {tex.mipmap_count} {tex.mipmap_count === 1 ? "mip" : "mips"}
                        </span>
                        {tex.has_alpha && (
                          <span className="rounded bg-sky-500/15 px-1 text-[10px] text-sky-400">
                            Alpha
                          </span>
                        )}
                        {!tex.is_power_of_two && (
                          <span
                            title="Dimensão não é potência de 2"
                            className="rounded bg-rose-500/15 px-1 text-[10px] text-rose-400"
                          >
                            NPOT
                          </span>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })
            )}
          </div>

          {selectedIndex !== null && textures[selectedIndex] && (
            <div className="flex items-center justify-between border-t border-zinc-800 bg-zinc-950/60 px-2.5 py-2">
              <div className="flex items-center gap-1">
                <button
                  onClick={() => onMoveUp(selectedIndex)}
                  disabled={selectedIndex <= 0}
                  title="Mover textura para cima"
                  className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 disabled:opacity-30"
                >
                  <ArrowUp className="h-3.5 w-3.5" />
                </button>
                <button
                  onClick={() => onMoveDown(selectedIndex)}
                  disabled={selectedIndex >= textures.length - 1}
                  title="Mover textura para baixo"
                  className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 disabled:opacity-30"
                >
                  <ArrowDown className="h-3.5 w-3.5" />
                </button>
                <button
                  onClick={() => onDuplicate(selectedIndex)}
                  title="Duplicar textura"
                  className="rounded p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
                >
                  <Copy className="h-3.5 w-3.5" />
                </button>
              </div>
              <button
                onClick={() => onDelete(selectedIndex)}
                title="Remover textura (Del)"
                className="flex items-center gap-1 rounded px-2 py-1 text-xs text-rose-400 hover:bg-rose-500/15"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Remover
              </button>
            </div>
          )}
        </>
      )}
    </aside>
  );
}
