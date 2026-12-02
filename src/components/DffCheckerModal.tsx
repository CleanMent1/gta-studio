import { CheckCircle2, Info, X, XCircle } from "lucide-react";
import type { DffCheckReport } from "../types/catalog";

interface DffCheckerModalProps {
  report: DffCheckReport;
  onClose: () => void;
}

export function DffCheckerModal({ report, onClose }: DffCheckerModalProps) {
  const { inspection } = report;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-xs">
      <div className="flex max-h-[88vh] w-full max-w-3xl flex-col rounded-xl border border-zinc-800 bg-zinc-900 shadow-2xl">
        <div className="flex items-center justify-between border-b border-zinc-800 px-4 py-3">
          <div>
            <h3 className="text-sm font-semibold text-zinc-100">
              DFF Checker Completo —{" "}
              <span className="font-mono text-amber-400">{report.dff_name}</span>
            </h3>
            <p className="text-[11px] text-zinc-400">
              Comparando contra:{" "}
              <span className="font-mono text-zinc-200">
                {report.txd_name ?? "Nenhum TXD aberto no Editor"}
              </span>{" "}
              · RW {inspection.rw_version} ({inspection.rw_version_hex}) ·{" "}
              {inspection.geometry_count} geom(s) ·{" "}
              {inspection.total_vertices.toLocaleString()} vértices ·{" "}
              {inspection.total_triangles.toLocaleString()} triângulos
            </p>
          </div>
          <button
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Detected RenderWare plugins bar */}
        <div className="flex flex-wrap items-center gap-1.5 border-b border-zinc-800 bg-zinc-950/60 px-4 py-2 text-[10px]">
          <span className="mr-1 text-zinc-500">Plugins / Recursos no DFF:</span>
          {[
            ["SkinPLG (Ped)", inspection.has_skin_plg],
            ["HAnimPLG (Esqueleto)", inspection.has_hanim_plg],
            ["Night Vertex Colors", inspection.has_night_vert_colors],
            ["2DFX Lights", inspection.has_2dfx],
            ["Colisão Embutida", inspection.has_embedded_col],
          ].map(([label, present]) => (
            <span
              key={String(label)}
              className={`rounded px-2 py-0.5 font-medium ${
                present
                  ? "bg-emerald-500/15 text-emerald-300"
                  : "bg-zinc-900 text-zinc-600"
              }`}
            >
              {String(label)}
            </span>
          ))}
        </div>

        {/* Two columns: DFF required vs Unused in TXD */}
        <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-y-auto p-4 md:grid-cols-2 text-xs">
          {/* Left: textures requested by DFF */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="font-semibold text-zinc-200">
                Texturas pedidas pelo DFF ({report.dff_textures.length})
              </span>
              <span className="text-[11px] text-zinc-400">
                <span className="text-emerald-400">{report.matched_count} OK</span> ·{" "}
                <span className="text-rose-400">{report.missing_count} faltando</span>
              </span>
            </div>

            {report.dff_textures.length === 0 ? (
              <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-4 text-zinc-500">
                Este DFF não referencia nenhuma textura.
              </div>
            ) : (
              <div className="space-y-1.5">
                {report.dff_textures.map((m, i) => (
                  <div
                    key={`${m.kind}-${m.name}-${i}`}
                    className={`rounded-lg border p-2 ${
                      m.found_in_txd
                        ? "border-emerald-500/25 bg-emerald-500/5"
                        : "border-rose-500/30 bg-rose-500/5"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5 min-w-0">
                        {m.found_in_txd ? (
                          <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                        ) : (
                          <XCircle className="h-3.5 w-3.5 shrink-0 text-rose-400" />
                        )}
                        <span className="truncate font-mono text-zinc-100">{m.name}</span>
                      </div>
                      <span
                        className={`shrink-0 rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase ${
                          m.kind === "diffuse"
                            ? "bg-amber-500/15 text-amber-300"
                            : m.kind === "alpha"
                              ? "bg-sky-500/15 text-sky-300"
                              : "bg-purple-500/15 text-purple-300"
                        }`}
                      >
                        {m.kind === "spec" ? "Spec/Env" : m.kind}
                      </span>
                    </div>
                    {m.note && (
                      <div className="mt-1 flex items-center gap-1 text-[10px] text-zinc-400">
                        <Info className="h-3 w-3 text-sky-400" />
                        {m.note}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Right: unused textures in TXD */}
          <div className="space-y-2">
            <div className="font-semibold text-zinc-200">
              Texturas no TXD não usadas por este DFF ({report.unused_in_txd.length})
            </div>
            {!report.txd_name ? (
              <div className="rounded-lg border border-amber-500/30 bg-amber-500/5 p-3 text-[11px] text-amber-200">
                Abra um arquivo <code>.txd</code> no <strong>Editor TXD</strong> antes de rodar o
                DFF Checker para cruzar texturas presentes e sobrando.
              </div>
            ) : report.unused_in_txd.length === 0 ? (
              <div className="rounded-lg border border-emerald-500/25 bg-emerald-500/5 p-3 text-[11px] text-emerald-300">
                Todas as texturas do TXD são utilizadas por este DFF.
              </div>
            ) : (
              <div className="space-y-1">
                {report.unused_in_txd.map((u) => (
                  <div
                    key={u}
                    className="flex items-center justify-between rounded border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 font-mono text-zinc-300"
                  >
                    <span>{u}</span>
                    <span className="text-[10px] text-zinc-500">não referenciada</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        <div className="flex justify-end border-t border-zinc-800 px-4 py-2.5">
          <button
            onClick={onClose}
            className="rounded-lg bg-amber-500 px-4 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
          >
            Fechar
          </button>
        </div>
      </div>
    </div>
  );
}
