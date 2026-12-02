import { Bot, Globe, Heart, Sparkles, Users, Wrench } from "lucide-react";

/** Bandeira do Brasil em SVG (emoji de bandeira não aparece no Windows). */
function BrazilFlag({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 28 20" className={className} role="img" aria-label="Brasil">
      <rect width="28" height="20" rx="2" fill="#009C3B" />
      <path d="M14 2.5 25.5 10 14 17.5 2.5 10Z" fill="#FFDF00" />
      <circle cx="14" cy="10" r="4.6" fill="#002776" />
      <path d="M9.5 9.2c3-.9 6.3-.5 9 1.1" stroke="#fff" strokeWidth="0.9" fill="none" />
    </svg>
  );
}

interface Credit {
  name: string;
  by: string;
  note: string;
}

const CLASSIC_TOOLS: Credit[] = [
  { name: "MEd (MapEditor)", by: "Tony Wroblewski", note: "O editor de mapa que inspirou o Editor de Mapa 3D." },
  { name: "TXD Workshop", by: "Jernej L.", note: "Referência de edição de texturas TXD por mais de 15 anos." },
  { name: "Magic.TXD", by: "The_GTA & DK22Pac", note: "Inspirou o modo tolerante e os formatos do Editor TXD." },
  { name: "Game Archive Viewer / DFF Viewer", by: "Denull", note: "Clássico para abrir arquivos IMG e ver modelos DFF." },
  { name: "GTA Animation Manager", by: "gtasamod (comunidade japonesa)", note: "Inspirou o estúdio de animações IFP." },
  { name: "GXT Editor 1.3", by: "Comunidade GTA", note: "Inspirou o editor de legendas e textos GXT." },
  { name: "Sanny Builder 4", by: "Seemann", note: "Fonte de catálogos e nomes usados no estúdio." },
  { name: "San Andreas Audio Toolkit (SAAT)", by: "P.D. Escobar", note: "Base do conhecimento sobre os bancos de áudio do SA." },
  { name: "SAAT GUI FrontEnd", by: "Alci", note: "Nomes das faixas e sons usados no Estúdio de Áudio." },
  { name: "GTA SA Save Game Editor", by: "Ryosuke839", note: "Referência para o editor de savegames." },
];

const GAME_AND_MODS: Credit[] = [
  { name: "Grand Theft Auto: San Andreas", by: "Rockstar Games", note: "O jogo que até hoje mantém a comunidade viva." },
  { name: "RenderWare", by: "Criterion Software", note: "O motor gráfico por trás dos formatos DFF, TXD e IFP." },
  { name: "ModLoader", by: "LINK/2012", note: "A forma segura de instalar mods sem tocar nos arquivos originais." },
  { name: "Silent's ASI Loader", by: "Silent", note: "O carregador de plugins .asi usado por quase todo mod." },
  { name: "REA", by: "morluto", note: "As ferramentas de engenharia reversa usadas para estudar os formatos." },
];

const COMMUNITIES: { name: string; note: string }[] = [
  { name: "GTAForums", note: "Onde nasceram a maioria das ferramentas e tutoriais." },
  { name: "GTAGarage", note: "Casa histórica de ferramentas e mods." },
  { name: "GTAMods Wiki", note: "Documentação dos formatos de arquivo do jogo." },
  { name: "LibertyCity.net", note: "Um dos maiores acervos de mods e programas." },
  { name: "GTAinside", note: "Mods e ferramentas para toda a série." },
  { name: "Grand Theft Wiki", note: "Informações sobre o jogo e sobre os formatos." },
];

const AI_TOOLS: Credit[] = [
  { name: "Claude", by: "Anthropic", note: "Ajudou a escrever, revisar e testar o código." },
  { name: "Antigravity (Gemini)", by: "Google", note: "Ajudou no início do projeto e na análise das ferramentas." },
];

function CreditCard({ c }: { c: Credit }) {
  return (
    <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
      <div className="flex flex-wrap items-baseline justify-between gap-x-2">
        <span className="font-semibold text-zinc-100">{c.name}</span>
        <span className="font-mono text-xs text-amber-400">{c.by}</span>
      </div>
      <p className="mt-1 text-xs text-zinc-400">{c.note}</p>
    </div>
  );
}

function Section({ icon: Icon, title, children }: { icon: typeof Heart; title: string; children: React.ReactNode }) {
  return (
    <section className="space-y-3">
      <h2 className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-amber-400">
        <Icon className="h-4 w-4" />
        <span>{title}</span>
      </h2>
      {children}
    </section>
  );
}

/** Tela de desenvolvedores: autor, agradecimentos e programas/comunidades que inspiraram o estúdio. */
export function CreditsView() {
  return (
    <div className="h-full overflow-y-auto bg-zinc-950">
      <div className="mx-auto max-w-5xl space-y-8 px-6 py-8">
        <header className="flex flex-col items-center gap-3 rounded-xl border border-amber-500/30 bg-gradient-to-b from-amber-500/10 to-transparent p-6 text-center">
          <span className="text-xs uppercase tracking-widest text-zinc-400">Desenvolvido por</span>
          <span className="text-3xl font-black text-zinc-50">CleanMent1</span>
          <span className="flex items-center gap-2 text-sm text-zinc-300">
            <BrazilFlag className="h-5 w-7 shadow" />
            <span>Desenvolvido no Brasil</span>
          </span>
          <p className="max-w-2xl text-sm text-zinc-400">
            Feito por um fã de GTA San Andreas para a comunidade de modding, juntando em um só lugar o que aprendemos com as ferramentas e as pessoas que vieram antes.
          </p>
        </header>

        <Section icon={Heart} title="Agradecimento especial">
          <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/5 p-4">
            <div className="flex flex-wrap items-baseline justify-between gap-x-2">
              <span className="text-lg font-bold text-zinc-100">MixMods</span>
              <span className="font-mono text-xs text-emerald-400">Junior_Djjr & equipe</span>
            </div>
            <p className="mt-2 text-sm text-zinc-300">
              Obrigado pelos mods, pela comunidade e pela inspiração. Os guias, tutoriais e mods organizados da MixMods ensinaram muita gente a modar com segurança e foram a base do jeito que o GTA Studio trata o ModLoader e os backups.
            </p>
          </div>
        </Section>

        <Section icon={Wrench} title="Ferramentas clássicas que inspiraram o estúdio">
          <div className="grid gap-3 sm:grid-cols-2">
            {CLASSIC_TOOLS.map((c) => <CreditCard key={c.name} c={c} />)}
          </div>
        </Section>

        <Section icon={Sparkles} title="O jogo e a base dos mods">
          <div className="grid gap-3 sm:grid-cols-2">
            {GAME_AND_MODS.map((c) => <CreditCard key={c.name} c={c} />)}
          </div>
        </Section>

        <Section icon={Globe} title="Comunidades e sites de modding">
          <div className="grid gap-3 sm:grid-cols-3">
            {COMMUNITIES.map((c) => (
              <div key={c.name} className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
                <span className="font-semibold text-zinc-100">{c.name}</span>
                <p className="mt-1 text-xs text-zinc-400">{c.note}</p>
              </div>
            ))}
          </div>
        </Section>

        <Section icon={Bot} title="Feito com ajuda de IA">
          <div className="grid gap-3 sm:grid-cols-2">
            {AI_TOOLS.map((c) => <CreditCard key={c.name} c={c} />)}
          </div>
        </Section>

        <Section icon={Users} title="A todos os modders">
          <p className="text-sm text-zinc-300">
            A cada pessoa que criou um mod, escreveu um tutorial, documentou um formato ou respondeu uma dúvida num fórum: este estúdio existe por causa de vocês.
          </p>
        </Section>

        <p className="border-t border-zinc-800 pt-4 text-center text-xs text-zinc-500">
          O GTA Studio é uma ferramenta feita por fãs, sem ligação com a Rockstar Games ou a Take-Two Interactive. Os nomes e marcas citados pertencem aos seus donos.
        </p>
      </div>
    </div>
  );
}
