import { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Loader2,
  Package,
  X,
} from "lucide-react";
import {
  modloaderApi,
  type ModLoaderSaveResult,
} from "../api/modloaderApi";

interface ModLoaderInstallModalProps {
  result: ModLoaderSaveResult;
  onClose: () => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

export function ModLoaderInstallModal({
  result,
  onClose,
  notify,
}: ModLoaderInstallModalProps) {
  const [installing, setInstalling] = useState(false);
  const [installedMsg, setInstalledMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleInstall = async () => {
    setInstalling(true);
    setError(null);
    try {
      const res = await modloaderApi.installFromGithub();
      setInstalledMsg(res.message);
      notify("ok", res.message);
    } catch (e) {
      const msg = String(e);
      setError(msg);
      notify("err", msg);
    } finally {
      setInstalling(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
      <div className="w-full max-w-lg rounded-2xl border border-amber-500/40 bg-zinc-900 p-5 text-xs shadow-2xl space-y-4">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-amber-500/15 text-amber-400">
              {installedMsg ? (
                <CheckCircle2 className="h-5 w-5 text-emerald-400" />
              ) : (
                <AlertTriangle className="h-5 w-5" />
              )}
            </div>
            <div>
              <h3 className="text-sm font-semibold text-zinc-100">
                {installedMsg
                  ? "ModLoader instalado com sucesso!"
                  : "ModLoader não detectado na pasta do GTA"}
              </h3>
              <p className="mt-0.5 text-[11px] text-zinc-400">
                Raiz do jogo:{" "}
                <code className="font-mono text-zinc-300">{result.gta_root}</code>
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Already-saved files confirmation */}
        <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-3 space-y-1.5">
          <div className="flex items-center gap-1.5 font-semibold text-emerald-300">
            <Package className="h-3.5 w-3.5" />
            Arquivos já salvos na pasta modloader/gta-studio:
          </div>
          <ul className="max-h-28 space-y-0.5 overflow-y-auto font-mono text-[11px] text-emerald-200/90">
            {result.saved_files.map((f) => (
              <li key={f} className="truncate">
                • {f}
              </li>
            ))}
          </ul>
        </div>

        {installedMsg ? (
          <div className="rounded-xl border border-emerald-500/40 bg-zinc-950 p-3 text-emerald-200 leading-relaxed">
            {installedMsg}
          </div>
        ) : (
          <div className="space-y-2 leading-relaxed text-zinc-300">
            <p>
              O arquivo <code className="text-amber-300">modloader.asi</code> não foi
              encontrado na raiz do jogo. A pasta{" "}
              <code className="text-amber-300">modloader/gta-studio</code> já foi criada
              com seus arquivos no padrão oficial do ModLoader, mas o jogo só vai carregá-los
              se o ModLoader estiver instalado.
            </p>
            <p className="text-[11px] text-zinc-400">
              Deseja baixar e instalar automaticamente a versão oficial mais recente direto do
              repositório GitHub do criador (
              <code className="text-sky-300">thelink2012/modloader</code>)?
            </p>
          </div>
        )}

        {error && (
          <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 p-2.5 text-[11px] text-rose-200">
            {error}
          </div>
        )}

        <div className="flex items-center justify-end gap-2 border-t border-zinc-800 pt-3">
          <button
            onClick={onClose}
            disabled={installing}
            className="rounded-lg border border-zinc-700 bg-zinc-950 px-3.5 py-1.5 text-zinc-300 hover:bg-zinc-800 disabled:opacity-40"
          >
            {installedMsg ? "Fechar" : "Agora não"}
          </button>
          {!installedMsg && (
            <button
              onClick={handleInstall}
              disabled={installing}
              className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-4 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400 disabled:opacity-50"
            >
              {installing ? (
                <>
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  Baixando do GitHub...
                </>
              ) : (
                <>
                  <Download className="h-3.5 w-3.5" />
                  Instalar ModLoader Oficial (GitHub)
                </>
              )}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
