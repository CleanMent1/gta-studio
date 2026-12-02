import type { ComponentType } from "react";
import { uiLocale } from "../i18n";
import { ArrowRight, FilePlus2, FolderOpen, FolderSearch, ShieldCheck } from "lucide-react";
import logoCamadas from "../assets/logo-camadas.svg";
import type { GameCatalog } from "../types/catalog";

/** One workspace tool shown as a card on the home screen. */
export interface HomeTool {
  id: string;
  label: string;
  description: string;
  group: string;
  Icon: ComponentType<{ className?: string }>;
}

interface HomeViewProps {
  tools: readonly HomeTool[];
  catalog: GameCatalog | null;
  loadingGtaFolder: boolean;
  onOpenTool: (id: string) => void;
  onPickGtaFolder: () => void;
  onNewTxd: () => void;
  onOpenTxd: () => void;
  onIntegrity: () => void;
}

/** Start screen: what GTA Studio is, the state of the game folder and a door to every tool. */
export function HomeView({
  tools,
  catalog,
  loadingGtaFolder,
  onOpenTool,
  onPickGtaFolder,
  onNewTxd,
  onOpenTxd,
  onIntegrity,
}: HomeViewProps) {
  const groups: string[] = [];
  for (const t of tools) if (!groups.includes(t.group)) groups.push(t.group);
  const connected = Boolean(catalog?.root_dir);

  return (
    <div className="relative h-full overflow-y-auto bg-zinc-950">
      {/* Layered backdrop echoing the logo: stacked, offset planes over a faint grid */}
      <div
        aria-hidden
        className="pointer-events-none absolute inset-x-0 top-0 h-[420px] opacity-60"
        style={{
          backgroundImage:
            "linear-gradient(rgba(245,158,11,0.06) 1px, transparent 1px), linear-gradient(90deg, rgba(245,158,11,0.06) 1px, transparent 1px)",
          backgroundSize: "32px 32px",
          maskImage: "linear-gradient(to bottom, black, transparent)",
          WebkitMaskImage: "linear-gradient(to bottom, black, transparent)",
        }}
      />

      <div className="relative mx-auto max-w-6xl px-6 pb-12 pt-10">
        {/* Hero */}
        <section className="flex flex-col items-start gap-6 md:flex-row md:items-center">
          <img
            src={logoCamadas}
            alt=""
            draggable={false}
            className="h-24 w-24 shrink-0 rounded-2xl shadow-2xl shadow-amber-500/10"
          />
          <div className="min-w-0 flex-1">
            <h1 className="text-3xl font-bold tracking-tight text-zinc-50">GTA Studio</h1>
            <p className="mt-1 text-sm text-zinc-400">
              Estúdio completo para GTA San Andreas (PC): arquivos IMG e
              TXD, mapa e regiões, modelos 3D, animações, áudio, textos, ModLoader e cenas com IA.
            </p>
            <div className="mt-4 flex flex-wrap items-center gap-2 text-xs">
              <button
                disabled={loadingGtaFolder}
                onClick={onPickGtaFolder}
                title={catalog?.root_dir ?? "Selecionar a pasta de instalação do GTA"}
                className={`flex items-center gap-1.5 rounded-md border px-3 py-1.5 font-medium disabled:opacity-40 ${
                  connected
                    ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300 hover:bg-emerald-500/20"
                    : "border-amber-500 bg-amber-500 text-zinc-950 hover:bg-amber-400"
                }`}
              >
                <FolderSearch className="h-3.5 w-3.5" />
                {loadingGtaFolder
                  ? "Indexando..."
                  : connected
                    ? "Trocar pasta do GTA"
                    : "Selecionar pasta do GTA"}
              </button>
              <button
                onClick={onOpenTxd}
                className="flex items-center gap-1.5 rounded-md border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-zinc-200 hover:border-zinc-700 hover:bg-zinc-800"
              >
                <FolderOpen className="h-3.5 w-3.5 text-amber-400" />
                Abrir TXD
              </button>
              <button
                onClick={onNewTxd}
                className="flex items-center gap-1.5 rounded-md border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-zinc-200 hover:border-zinc-700 hover:bg-zinc-800"
              >
                <FilePlus2 className="h-3.5 w-3.5 text-amber-400" />
                Novo TXD
              </button>
              <button
                onClick={onIntegrity}
                className="flex items-center gap-1.5 rounded-md border border-zinc-800 bg-zinc-900 px-3 py-1.5 text-zinc-200 hover:border-zinc-700 hover:bg-zinc-800"
              >
                <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
                Integridade
              </button>
            </div>
          </div>
        </section>

        {/* Game folder status */}
        <section className="mt-8 rounded-xl border border-zinc-800 bg-zinc-900/60 p-4">
          {connected && catalog ? (
            <div className="flex flex-wrap items-center gap-x-8 gap-y-3">
              <div className="min-w-0">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-emerald-400">
                  Jogo conectado
                </div>
                <div className="text-sm font-semibold text-zinc-100">{catalog.game_name}</div>
                <div className="max-w-md truncate font-mono text-[11px] text-zinc-500">
                  {catalog.root_dir}
                </div>
              </div>
              {(
                [
                  ["Modelos", catalog.models.length],
                  ["Regiões", catalog.regions.length],
                  ["Arquivos IMG", catalog.img_files.length],
                  ["IPLs", catalog.ipl_files_indexed],
                  ["IDEs", catalog.ide_files_loaded],
                ] as const
              ).map(([label, value]) => (
                <div key={label}>
                  <div className="text-lg font-bold tabular-nums text-zinc-100">
                    {value.toLocaleString(uiLocale())}
                  </div>
                  <div className="text-[11px] text-zinc-500">{label}</div>
                </div>
              ))}
            </div>
          ) : (
            <div className="text-xs text-zinc-400">
              <span className="font-semibold text-amber-400">Nenhuma pasta do GTA conectada.</span>{" "}
              Selecione a pasta de instalação para liberar o catálogo de modelos, o editor de mapa,
              regiões 3D e as demais telas que leem os arquivos do jogo.
            </div>
          )}
        </section>

        {/* Tools by group */}
        {groups.map((group) => (
          <section key={group} className="mt-8">
            <h2 className="mb-3 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
              {group}
            </h2>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
              {tools
                .filter((t) => t.group === group)
                .map(({ id, label, description, Icon }) => (
                  <button
                    key={id}
                    onClick={() => onOpenTool(id)}
                    className="group flex items-start gap-3 rounded-xl border border-zinc-800 bg-zinc-900/60 p-3.5 text-left transition hover:border-amber-500/50 hover:bg-zinc-900"
                  >
                    <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-amber-500/10 text-amber-400 group-hover:bg-amber-500 group-hover:text-zinc-950">
                      <Icon className="h-[18px] w-[18px]" />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center justify-between gap-2 text-sm font-semibold text-zinc-100">
                        {label}
                        <ArrowRight className="h-3.5 w-3.5 text-zinc-600 transition group-hover:translate-x-0.5 group-hover:text-amber-400" />
                      </span>
                      <span className="mt-0.5 block text-[11px] leading-snug text-zinc-500">
                        {description}
                      </span>
                    </span>
                  </button>
                ))}
            </div>
          </section>
        ))}

        <p className="mt-10 text-center text-[11px] text-zinc-600">
          Clique no logotipo no canto superior esquerdo para voltar a esta tela.
        </p>
      </div>
    </div>
  );
}
