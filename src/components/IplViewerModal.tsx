import { save } from "../i18n/dialog";
import { Copy, Download, X } from "lucide-react";
import { catalogApi } from "../api/catalogApi";
import type { DecompiledIpl } from "../types/catalog";

interface IplViewerModalProps {
  title: string;
  ipl: DecompiledIpl;
  onClose: () => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

export function IplViewerModal({
  title,
  ipl,
  onClose,
  notify,
}: IplViewerModalProps) {
  const handleSaveText = async () => {
    const dest = await save({
      title: "Exportar IPL em texto",
      defaultPath: title.endsWith(".ipl") ? title : `${title}.ipl`,
      filters: [{ name: "GTA IPL Text", extensions: ["ipl"] }],
    });
    if (!dest) return;
    try {
      await catalogApi.saveTextFile(dest, ipl.text);
      notify("ok", "IPL texto exportado com sucesso");
    } catch (e) {
      notify("err", String(e));
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-xs">
      <div className="flex h-[82vh] w-full max-w-4xl flex-col rounded-xl border border-zinc-800 bg-zinc-900 shadow-2xl">
        <div className="flex items-center justify-between border-b border-zinc-800 px-4 py-3">
          <div>
            <h3 className="text-sm font-semibold text-zinc-100">
              Visualizador / Descompilador IPL —{" "}
              <span className="font-mono text-amber-400">{title}</span>
            </h3>
            <p className="text-[11px] text-zinc-400">
              Formato:{" "}
              <strong className="text-zinc-200">
                {ipl.is_binary ? "IPL Binário (bnry) descompilado" : "IPL Texto"}
              </strong>{" "}
              · {ipl.inst_count} instâncias · {ipl.cars_count} veículos estacionados
            </p>
          </div>
          <div className="flex items-center gap-1.5 text-xs">
            <button
              onClick={() => {
                navigator.clipboard.writeText(ipl.text);
                notify("ok", "Texto IPL copiado");
              }}
              className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-zinc-200 hover:bg-zinc-700"
            >
              <Copy className="h-3.5 w-3.5" />
              Copiar
            </button>
            <button
              onClick={handleSaveText}
              className="flex items-center gap-1 rounded-md bg-amber-500 px-2.5 py-1 font-semibold text-zinc-950 hover:bg-amber-400"
            >
              <Download className="h-3.5 w-3.5" />
              Salvar .ipl
            </button>
            <button
              onClick={onClose}
              className="ml-1 rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <pre className="flex-1 overflow-auto bg-zinc-950 p-4 font-mono text-[11px] leading-relaxed text-zinc-200">
          {ipl.text}
        </pre>
      </div>
    </div>
  );
}
