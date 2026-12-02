import { useEffect, useState } from "react";
import { ask, open } from "../i18n/dialog";
import {
  ChevronDown,
  ChevronRight,
  Eye,
  EyeOff,
  Loader2,
  Package,
  PencilLine,
  Replace,
  Save,
  X,
  XCircle,
} from "lucide-react";
import { txdApi } from "../api/txdApi";
import { viewportApi } from "../api/viewportApi";
import type { TxdState } from "../types/txd";
import type { ViewportScene } from "../types/viewport";

const IMAGE_EXTENSIONS = ["png", "dds", "tga", "bmp", "jpg", "jpeg", "tif", "tiff"];
const THUMB_SIZE = 96;

interface ViewportTxdPanelProps {
  scene: ViewportScene | null;
  /** The TXD open in the TXD editor (shared with the Editor TXD tab). */
  txd: TxdState | null;
  hiddenTextures: ReadonlySet<string>;
  onToggleHidden: (name: string) => void;
  onShowAll: () => void;
  onAttachTxd: () => void;
  /** Remove a non-editor TXD from the model. */
  onDetachTxd: (label: string) => Promise<void>;
  onTxdState: (next: TxdState) => void;
  onSaveOriginal: () => Promise<void>;
  onSaveModLoader: () => Promise<void>;
  notify: (kind: "ok" | "err", text: string) => void;
}

/** Turn decoded RGBA into a small data URL for a thumbnail tile. */
function rgbaToThumbUrl(width: number, height: number, rgba: Uint8Array): string {
  const src = document.createElement("canvas");
  src.width = width;
  src.height = height;
  const sctx = src.getContext("2d");
  if (!sctx) return "";
  const data = new ImageData(new Uint8ClampedArray(rgba.subarray(0, width * height * 4)), width, height);
  sctx.putImageData(data, 0, 0);
  const scale = Math.min(1, THUMB_SIZE / Math.max(width, height));
  const dst = document.createElement("canvas");
  dst.width = Math.max(1, Math.round(width * scale));
  dst.height = Math.max(1, Math.round(height * scale));
  const dctx = dst.getContext("2d");
  if (!dctx) return "";
  dctx.imageSmoothingQuality = "high";
  dctx.drawImage(src, 0, 0, dst.width, dst.height);
  return dst.toDataURL("image/png");
}

/**
 * Every texture of every TXD feeding the 3D model, as clickable thumbnails: click hides or shows
 * the texture on the model; "Trocar" replaces the image through the TXD editor (the model updates
 * right away), which can then be saved to the original file/IMG or to ModLoader.
 */
export function ViewportTxdPanel({
  scene,
  txd,
  hiddenTextures,
  onToggleHidden,
  onShowAll,
  onAttachTxd,
  onDetachTxd,
  onTxdState,
  onSaveOriginal,
  onSaveModLoader,
  notify,
}: ViewportTxdPanelProps) {
  const sources = scene?.txd_sources ?? [];
  const [thumbs, setThumbs] = useState<Map<string, string>>(new Map());
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Thumbnails of the effective copy of each texture (what the model renders).
  const effectiveKey = sources
    .flatMap((s) => s.textures.filter((t) => t.effective).map((t) => `${s.label}/${t.name}`))
    .join("|");
  useEffect(() => {
    let cancelled = false;
    const names = sources.flatMap((s) => s.textures.filter((t) => t.effective).map((t) => t.name));
    if (names.length === 0) {
      setThumbs(new Map());
      return;
    }
    void (async () => {
      const next = new Map<string, string>();
      for (const name of names) {
        try {
          const d = await viewportApi.getTextureRgba(name);
          if (cancelled) return;
          next.set(name.toLowerCase(), rgbaToThumbUrl(d.width, d.height, d.rgba));
        } catch {
          // Texture disappeared between the scene snapshot and this fetch: leave it blank.
        }
      }
      if (!cancelled) setThumbs(next);
    })();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
    // `scene` changes after the viewport re-syncs with the editor TXD, which is when the backend
    // texture cache holds the new pixels; keying on txdRevision alone fetched the stale copy.
  }, [effectiveKey, scene]);

  const editorSource = sources.find((s) => s.is_editor) ?? null;
  const missing = (scene?.textures ?? []).filter((t) => !t.found);
  const hiddenCount = hiddenTextures.size;

  /** Open a non-editor source in the TXD editor, confirming before discarding unsaved edits. */
  const openSourceInEditor = async (label: string): Promise<TxdState | null> => {
    if (txd?.dirty) {
      const ok = await ask(
        `O Editor TXD tem alterações não salvas em "${txd.file_name}". Abrir "${label}" descarta essas alterações. Continuar?`,
        { title: "Alterações não salvas", kind: "warning" },
      );
      if (!ok) return null;
    }
    const opened = await viewportApi.openTxdSourceInEditor(label);
    onTxdState(opened);
    return opened;
  };

  const handleEditSource = async (label: string) => {
    setBusy(label);
    try {
      const opened = await openSourceInEditor(label);
      if (opened) notify("ok", `${opened.file_name} aberto para edição — troque as imagens e salve.`);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleReplace = async (label: string, isEditor: boolean, texName: string) => {
    const picked = await open({
      title: `Trocar a imagem de "${texName}"`,
      filters: [{ name: "Imagens", extensions: IMAGE_EXTENSIONS }],
    });
    if (typeof picked !== "string") return;
    setBusy(`${label}/${texName}`);
    try {
      const state = isEditor ? txd : await openSourceInEditor(label);
      if (!state) return;
      const idx = state.textures.findIndex((t) => t.name.toLowerCase() === texName.toLowerCase());
      if (idx < 0) {
        notify("err", `A textura "${texName}" não existe em ${state.file_name}.`);
        return;
      }
      const next = await txdApi.replaceTextureImage(idx, picked, "full");
      onTxdState(next);
      if (hiddenTextures.has(texName.toLowerCase())) onToggleHidden(texName);
      notify("ok", `"${texName}" trocada — salve no original ou no ModLoader.`);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setBusy(null);
    }
  };

  const runSave = async (fn: () => Promise<void>) => {
    setSaving(true);
    try {
      await fn();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-3 pr-2">
      {/* Header: visibility summary */}
      <div className="flex flex-wrap items-center justify-between gap-x-2 gap-y-1 text-[11px]">
        <span className="font-semibold uppercase tracking-wider text-zinc-400">Texturas do modelo</span>
        <div className="flex items-center gap-2">
          {hiddenCount > 0 && (
            <button onClick={onShowAll} className="flex items-center gap-1 text-amber-400 hover:underline">
              <Eye className="h-3 w-3" />
              Mostrar todas ({hiddenCount})
            </button>
          )}
          <button onClick={onAttachTxd} className="text-amber-400 hover:underline">
            + Anexar TXD
          </button>
        </div>
      </div>
      <p className="text-[10px] leading-snug text-zinc-500">
        Clique numa imagem para ocultá-la no modelo (a área fica sem textura). Use <strong>Trocar</strong> para
        substituir a imagem — o modelo atualiza na hora.
      </p>

      {/* Save bar for the TXD under edit */}
      {editorSource && txd && (
        <div className="space-y-1.5 rounded-lg border border-amber-500/40 bg-amber-500/10 p-2">
          <div className="flex items-center gap-1.5 text-[11px] text-amber-200">
            <PencilLine className="h-3.5 w-3.5 shrink-0" />
            <span className="min-w-0 truncate">
              Em edição: <span className="font-mono">{txd.img_origin ? `${txd.img_origin.img_name} → ${txd.img_origin.entry_name}` : txd.file_name}</span>
              {txd.dirty ? " *" : ""}
            </span>
          </div>
          <div className="grid grid-cols-2 gap-1.5">
            <button
              disabled={saving || !txd.dirty}
              onClick={() => void runSave(onSaveOriginal)}
              title={txd.img_origin ? `Gravar dentro de ${txd.img_origin.img_name}` : `Gravar em ${txd.file_path ?? txd.file_name}`}
              className="flex items-center justify-center gap-1 rounded-md bg-amber-500 px-2 py-1.5 text-[11px] font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-35"
            >
              {saving ? <Loader2 className="h-3 w-3 animate-spin" /> : <Save className="h-3 w-3" />}
              Salvar no original
            </button>
            <button
              disabled={saving}
              onClick={() => void runSave(onSaveModLoader)}
              title="Salvar uma cópia em modloader/gta-studio/ sem alterar o arquivo original"
              className="flex items-center justify-center gap-1 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2 py-1.5 text-[11px] font-semibold text-emerald-200 hover:bg-emerald-500 hover:text-zinc-950 disabled:opacity-35"
            >
              <Package className="h-3 w-3" />
              Salvar no ModLoader
            </button>
          </div>
        </div>
      )}

      {sources.length === 0 && (
        <div className="rounded border border-zinc-800 bg-zinc-950 p-2.5 text-zinc-500">
          {scene?.clump ? "Nenhum TXD encontrado para este modelo — anexe um .txd." : "Carregue um modelo DFF."}
        </div>
      )}

      {sources.map((src) => {
        const isCollapsed = collapsed.has(src.label);
        const usedCount = src.textures.filter((t) => t.used_by_model).length;
        return (
          <div key={src.label} className="rounded-lg border border-zinc-800 bg-zinc-950/60">
            <div className="flex items-center gap-1 px-2 py-1.5">
              <button
                onClick={() =>
                  setCollapsed((prev) => {
                    const n = new Set(prev);
                    if (n.has(src.label)) n.delete(src.label);
                    else n.add(src.label);
                    return n;
                  })
                }
                className="flex min-w-0 flex-1 items-center gap-1 text-left"
              >
                {isCollapsed ? (
                  <ChevronRight className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                ) : (
                  <ChevronDown className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                )}
                <span className="truncate font-mono text-[11px] text-sky-300" title={src.label}>
                  {src.label}
                </span>
                <span className="shrink-0 text-[10px] text-zinc-500">
                  {src.textures.length} · {usedCount} no modelo
                </span>
              </button>
              {src.is_editor ? (
                <span className="shrink-0 rounded bg-amber-500/20 px-1.5 py-0.5 text-[9px] font-semibold text-amber-300">
                  EM EDIÇÃO
                </span>
              ) : (
                <button
                  disabled={busy !== null}
                  onClick={() => void handleEditSource(src.label)}
                  title="Abrir este TXD para edição (trocar imagens e salvar)"
                  className="shrink-0 rounded px-1.5 py-0.5 text-[10px] text-amber-400 hover:bg-amber-500/15 disabled:opacity-40"
                >
                  {busy === src.label ? <Loader2 className="h-3 w-3 animate-spin" /> : "Editar"}
                </button>
              )}
              {!src.is_editor && (
                <button
                  disabled={busy !== null}
                  onClick={async () => {
                    setBusy(`remove:${src.label}`);
                    try {
                      await onDetachTxd(src.label);
                    } finally {
                      setBusy(null);
                    }
                  }}
                  title="Remover este TXD do modelo (não apaga o arquivo)"
                  className="shrink-0 rounded p-0.5 text-zinc-500 hover:bg-rose-500/15 hover:text-rose-300 disabled:opacity-40"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              )}
            </div>

            {!isCollapsed && (
              <div className="grid grid-cols-3 gap-1.5 border-t border-zinc-800 p-1.5">
                {src.textures.map((t) => {
                  const key = t.name.toLowerCase();
                  const hidden = hiddenTextures.has(key);
                  const thumb = t.effective ? thumbs.get(key) : undefined;
                  const tileBusy = busy === `${src.label}/${t.name}`;
                  return (
                    <div
                      key={t.name}
                      className={`group relative overflow-hidden rounded-md border ${
                        hidden ? "border-rose-500/50" : t.used_by_model ? "border-zinc-700" : "border-zinc-800"
                      } bg-zinc-900`}
                    >
                      <button
                        onClick={() => onToggleHidden(t.name)}
                        title={
                          hidden
                            ? `Mostrar "${t.name}" no modelo`
                            : t.effective
                              ? `Ocultar "${t.name}" no modelo`
                              : `"${t.name}" está sobreposta por um TXD de prioridade maior`
                        }
                        className="relative block aspect-square w-full"
                        style={{
                          backgroundImage:
                            "linear-gradient(45deg,#27272a 25%,transparent 25%),linear-gradient(-45deg,#27272a 25%,transparent 25%),linear-gradient(45deg,transparent 75%,#27272a 75%),linear-gradient(-45deg,transparent 75%,#27272a 75%)",
                          backgroundSize: "10px 10px",
                          backgroundPosition: "0 0,0 5px,5px -5px,-5px 0",
                        }}
                      >
                        {thumb ? (
                          <img
                            src={thumb}
                            alt={t.name}
                            draggable={false}
                            className={`h-full w-full object-contain transition ${hidden ? "opacity-20 grayscale" : ""}`}
                          />
                        ) : (
                          <span className="flex h-full w-full items-center justify-center p-1 text-center text-[9px] text-zinc-500">
                            {t.effective ? "…" : "sobreposta"}
                          </span>
                        )}
                        {hidden && (
                          <span className="absolute inset-0 flex items-center justify-center">
                            <EyeOff className="h-5 w-5 text-rose-300" />
                          </span>
                        )}
                        {t.used_by_model && (
                          <span
                            title="Usada pelo modelo"
                            className="absolute left-1 top-1 h-1.5 w-1.5 rounded-full bg-emerald-400"
                          />
                        )}
                      </button>
                      <div className="px-1 pb-1 pt-0.5">
                        <div className="truncate font-mono text-[9px] text-zinc-200" title={t.name}>
                          {t.name}
                        </div>
                        <div className="flex items-center justify-between gap-1">
                          <span className="text-[9px] text-zinc-500">
                            {t.width}×{t.height}
                          </span>
                          <button
                            disabled={busy !== null}
                            onClick={() => void handleReplace(src.label, src.is_editor, t.name)}
                            title={`Trocar a imagem de "${t.name}"`}
                            className="flex items-center gap-0.5 rounded px-1 text-[9px] text-amber-400 hover:bg-amber-500/15 disabled:opacity-40"
                          >
                            {tileBusy ? <Loader2 className="h-2.5 w-2.5 animate-spin" /> : <Replace className="h-2.5 w-2.5" />}
                            Trocar
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        );
      })}

      {missing.length > 0 && (
        <div className="space-y-1">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-rose-300">
            Não encontradas ({missing.length})
          </div>
          {missing.map((t) => (
            <div
              key={t.name}
              className="flex items-center gap-1.5 rounded border border-zinc-800 bg-zinc-950 px-2 py-1 font-mono text-[10px] text-zinc-300"
            >
              <XCircle className="h-3 w-3 shrink-0 text-rose-400" />
              {t.name}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
