import { useEffect, useState } from "react";
import { AlertTriangle, History, Package, X } from "lucide-react";

type Pending = { target: string; resolve: (ok: boolean) => void };

let show: ((p: Pending) => void) | null = null;

/**
 * Asks the user before an editor writes straight into the game's original files.
 * Resolves true when the user confirms. Without a mounted host it resolves true
 * so callers never hang.
 */
export function confirmGameWrite(target: string): Promise<boolean> {
  return new Promise((resolve) => {
    if (!show) {
      resolve(true);
      return;
    }
    show({ target, resolve });
  });
}

/** Modal host for {@link confirmGameWrite}; mount once near the app root. */
export function GameWriteConfirmHost({ onOpenBackups }: { onOpenBackups: () => void }) {
  const [pending, setPending] = useState<Pending | null>(null);

  useEffect(() => {
    show = (p) => setPending(p);
    return () => {
      show = null;
    };
  }, []);

  if (!pending) return null;
  const close = (ok: boolean) => {
    pending.resolve(ok);
    setPending(null);
  };

  return (
    <div className="fixed inset-0 z-[100] flex items-center justify-center bg-black/60 p-4">
      <div className="w-full max-w-md rounded-xl border border-amber-500/40 bg-zinc-900 p-5 shadow-2xl">
        <div className="mb-3 flex items-start justify-between gap-3">
          <div className="flex items-center gap-2 text-amber-300">
            <AlertTriangle className="h-5 w-5 shrink-0" />
            <h2 className="text-sm font-semibold">Modificar os arquivos originais do jogo?</h2>
          </div>
          <button onClick={() => close(false)} className="rounded p-1 text-zinc-400 hover:bg-zinc-800">
            <X className="h-4 w-4" />
          </button>
        </div>
        <p className="text-xs leading-relaxed text-zinc-300">
          Isto vai gravar direto em <code className="rounded bg-zinc-800 px-1 text-amber-200">{pending.target}</code>, um arquivo
          da sua instalação do GTA.
        </p>
        <p className="mt-2 flex gap-1.5 text-xs leading-relaxed text-zinc-400">
          <Package className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-400" />
          Salvar no ModLoader é mais seguro: não toca nos originais e dá para desfazer só apagando o mod.
        </p>
        <p className="mt-2 flex gap-1.5 text-xs leading-relaxed text-zinc-400">
          <History className="mt-0.5 h-3.5 w-3.5 shrink-0 text-sky-400" />
          O GTA Studio guarda uma cópia do original antes de gravar. Você pode ver e restaurar essas cópias na tela Histórico,
          em Arquivos modificados.
        </p>
        <div className="mt-5 flex flex-wrap justify-end gap-2 text-xs">
          <button
            onClick={() => {
              close(false);
              onOpenBackups();
            }}
            className="rounded-md border border-zinc-700 px-3 py-1.5 text-zinc-300 hover:bg-zinc-800"
          >
            Abrir backups
          </button>
          <button
            onClick={() => close(false)}
            className="rounded-md border border-zinc-700 px-3 py-1.5 text-zinc-200 hover:bg-zinc-800"
          >
            Cancelar
          </button>
          <button
            onClick={() => close(true)}
            className="rounded-md bg-amber-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-amber-400"
          >
            Sim, modificar o jogo
          </button>
        </div>
      </div>
    </div>
  );
}
