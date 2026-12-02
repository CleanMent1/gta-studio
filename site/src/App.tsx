import {
  Archive, Bone, Bot, Box, CarFront, ChevronLeft, ChevronRight, Clapperboard, Database, Download, Eye,
  FileCheck2, FolderOpen, Github, Globe, Headphones, History, Image, Layers, Map as MapIcon,
  MessageSquareText, MousePointerClick, Package, PersonStanding, Route, Save, ShieldCheck,
  SlidersHorizontal, Sparkles, X, type LucideIcon,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { LANGS, TEXTS, type GroupId, type Lang, type ToolId } from "./i18n";

export const REPO_URL = "https://github.com/CleanMent1/gta-studio";
export const DOWNLOAD_URL = `${REPO_URL}/releases/latest`;

const TOOL_ICON: Record<ToolId, LucideIcon> = {
  img: Archive, batch: Layers, txd: Image, catalog: Database, data: SlidersHorizontal,
  regions: Globe, map: MapIcon, paths: Route, director: Clapperboard,
  effects: Sparkles, viewport: Box, rigging: Bone, ifp: PersonStanding, garage: CarFront,
  audio: Headphones, gxt: MessageSquareText, savegame: Save,
  modloader: Package, integrity: ShieldCheck, history: History, mcp: Bot,
};

/** Tools by group, in the order of the app's home screen. Batch and Integrity live in the toolbar. */
const GROUPS: { id: GroupId; tools: ToolId[] }[] = [
  { id: "files", tools: ["img", "txd", "catalog", "data", "batch"] },
  { id: "world", tools: ["map", "regions", "paths", "director"] },
  { id: "models", tools: ["garage", "effects", "viewport", "rigging", "ifp"] },
  { id: "media", tools: ["gxt", "audio", "savegame"] },
  { id: "mods", tools: ["modloader", "mcp", "history", "integrity"] },
];
const TOOLBAR = new Set<ToolId>(["batch", "integrity"]);
/** Every tool has a screenshot in public/screenshots/<id>.jpg (paths blurred). */
const SHOTS = new Set<ToolId>(GROUPS.flatMap((g) => g.tools));
const shotOf = (id: ToolId) => `/screenshots/${id}.jpg`;

const LANG_KEY = "gta-studio-site-lang";
const readLang = (): Lang => {
  try {
    const v = localStorage.getItem(LANG_KEY);
    if (v && LANGS.some((l) => l.id === v)) return v as Lang;
  } catch {
    /* storage blocked: English */
  }
  return "en";
};

const Logo: React.FC<{ size?: number }> = ({ size = 36 }) => (
  <img src="/logo.svg" width={size} height={size} alt="" className="logo-img" />
);

/** Brazil flag (SVG: emoji flags do not render on Windows). */
const BrazilFlag: React.FC<{ size?: number }> = ({ size = 22 }) => (
  <svg width={size} height={(size * 14) / 20} viewBox="0 0 20 14" aria-hidden="true" className="flag">
    <rect width="20" height="14" rx="2" fill="#009c3b" />
    <path d="M10 1.6 18.2 7 10 12.4 1.8 7Z" fill="#ffdf00" />
    <circle cx="10" cy="7" r="3.3" fill="#002776" />
    <path d="M6.8 6.3c2.2-.5 4.5-.2 6.4.9" stroke="#fff" strokeWidth=".6" fill="none" />
  </svg>
);

export const App: React.FC = () => {
  const [lang, setLang] = useState<Lang>(readLang);
  const t = TEXTS[lang];
  const [shot, setShot] = useState<number | null>(null);

  useEffect(() => {
    document.documentElement.lang = lang === "pt" ? "pt-BR" : lang;
    document.title = t.meta.title;
    document.querySelector('meta[name="description"]')?.setAttribute("content", t.meta.description);
    try {
      localStorage.setItem(LANG_KEY, lang);
    } catch {
      /* ignore */
    }
  }, [lang, t]);

  const gallery = useMemo(() => GROUPS.flatMap((g) => g.tools).filter((id) => SHOTS.has(id)), []);
  const openShot = (id: ToolId) => setShot(gallery.indexOf(id));

  return (
    <>
      <Header lang={lang} setLang={setLang} />
      <main>
        <section className="hero" id="top">
          <div className="hero-glow" aria-hidden="true" />
          <div className="wrap hero-inner">
            <div className="eyebrow">
              <FolderOpen size={14} /> {t.hero.eyebrow}
            </div>
            <h1>
              {t.hero.title1} <span className="brand">{t.hero.title2}</span>
            </h1>
            <p className="lead">{t.hero.sub}</p>
            <div className="hero-actions">
              <a className="btn btn-primary" href={DOWNLOAD_URL} target="_blank" rel="noreferrer">
                <Download size={18} /> {t.hero.download}
              </a>
              <a className="btn btn-ghost" href={REPO_URL} target="_blank" rel="noreferrer">
                <Github size={18} /> {t.hero.github}
              </a>
            </div>
            <p className="note">{t.hero.note}</p>
            <button className="window" onClick={() => setShot(-1)} aria-label={t.features.zoom}>
              <div className="window-bar">
                <span /> <span /> <span />
                <b>GTA Studio</b>
              </div>
              <img src="/screenshots/home.jpg" alt="GTA Studio" width={1380} height={860} />
            </button>
          </div>
        </section>

        <section className="stats wrap" aria-label="GTA Studio">
          <Stat value="19" label={t.stats.tools} />
          <Stat value="~140" label={t.stats.mcp} />
          <Stat value="4" label={t.stats.langs} />
          <Stat value=".bak" label={t.stats.originals} />
        </section>

        {t.video.youtubeId && (
          <section className="section wrap" id="video">
            <h2>{t.video.title}</h2>
            <p className="sub">{t.video.sub}</p>
            <div className="video-frame">
              <iframe
                key={t.video.youtubeId}
                src={`https://www.youtube-nocookie.com/embed/${t.video.youtubeId}`}
                title={t.video.title}
                loading="lazy"
                allow="accelerometer; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
                referrerPolicy="strict-origin-when-cross-origin"
                allowFullScreen
              />
            </div>
          </section>
        )}

        <section className="section wrap" id="why">
          <h2>{t.why.title}</h2>
          <p className="sub">{t.why.sub}</p>
          <div className="why-grid">
            {t.why.items.map((it, i) => {
              const Icon = [Package, Save, Eye, FileCheck2][i] ?? Package;
              return (
                <div className="card why" key={it.title}>
                  <div className="icon-tile"><Icon size={20} /></div>
                  <h3>{it.title}</h3>
                  <p>{it.text}</p>
                </div>
              );
            })}
          </div>
        </section>

        <section className="section wrap" id="features">
          <h2>{t.features.title}</h2>
          <p className="sub">{t.features.sub}</p>
          <nav className="group-nav" aria-label={t.nav.features}>
            {GROUPS.map((g) => (
              <a key={g.id} href={`#g-${g.id}`}>{t.groups[g.id]}</a>
            ))}
          </nav>
          {GROUPS.map((g) => (
            <div className="group" id={`g-${g.id}`} key={g.id}>
              <h3 className="group-title">{t.groups[g.id]}</h3>
              <div className="tool-grid">
                {g.tools.map((id) => {
                  const Icon = TOOL_ICON[id];
                  const tool = t.tools[id];
                  const hasShot = SHOTS.has(id);
                  return (
                    <article className={`card tool${hasShot ? " has-shot" : ""}`} key={id}>
                      {hasShot && (
                        <button className="shot" onClick={() => openShot(id)} aria-label={`${tool.name}: ${t.features.zoom}`}>
                          <img src={shotOf(id)} alt={tool.name} loading="lazy" width={1380} height={860} />
                          <span className="zoom"><MousePointerClick size={14} /> {t.features.zoom}</span>
                        </button>
                      )}
                      <div className="tool-body">
                        <div className="tool-head">
                          <div className="icon-tile"><Icon size={18} /></div>
                          <h4>{tool.name}</h4>
                          {TOOLBAR.has(id) && <span className="chip">{t.features.toolbar}</span>}
                        </div>
                        <p>{tool.text}</p>
                      </div>
                    </article>
                  );
                })}
              </div>
            </div>
          ))}
        </section>

        <section className="section wrap" id="safe">
          <div className="split">
            <div>
              <h2>{t.safe.title}</h2>
              <p className="sub">{t.safe.sub}</p>
              <div className="save-demo" aria-hidden="true">
                <span className="demo-btn ml"><Package size={14} /> {t.safe.buttons[0]}</span>
                <span className="demo-btn direct"><Save size={14} /> {t.safe.buttons[1]}</span>
              </div>
              <p className="tip">{t.safe.tip}</p>
            </div>
            <ul className="checks">
              {t.safe.items.map((it) => (
                <li key={it.title}>
                  <ShieldCheck size={20} className="check-icon" />
                  <div>
                    <h3>{it.title}</h3>
                    <p>{it.text}</p>
                  </div>
                </li>
              ))}
            </ul>
          </div>
        </section>

        <section className="section wrap" id="ai">
          <div className="card ai">
            <div className="ai-text">
              <div className="icon-tile big"><Bot size={26} /></div>
              <h2>{t.ai.title}</h2>
              <p className="sub">{t.ai.sub}</p>
              <ul className="ai-points">
                {t.ai.points.map((p) => <li key={p}>{p}</li>)}
              </ul>
              <p className="clients">{t.ai.clients}</p>
            </div>
            <pre className="code" aria-hidden="true">
{`{
  "mcpServers": {
    "gta-studio": {
      "command": "gta-studio-mcp.exe",
      "args": ["--read-only"]
    }
  }
}`}
            </pre>
          </div>
        </section>

        <section className="section wrap" id="start">
          <h2>{t.start.title}</h2>
          <ol className="steps">
            {t.start.steps.map((s, i) => (
              <li className="card step" key={s.title}>
                <span className="step-n">{i + 1}</span>
                <h3>{s.title}</h3>
                <p>{s.text}</p>
              </li>
            ))}
          </ol>
          <p className="req"><b>{t.start.reqTitle}:</b> {t.start.req}</p>
        </section>

        <section className="cta wrap">
          <Logo size={64} />
          <h2>{t.cta.title}</h2>
          <p className="sub">{t.cta.sub}</p>
          <a className="btn btn-primary btn-lg" href={DOWNLOAD_URL} target="_blank" rel="noreferrer">
            <Download size={20} /> {t.cta.button}
          </a>
        </section>
      </main>

      <footer className="footer">
        <div className="wrap footer-inner">
          <div className="footer-brand">
            <Logo size={28} />
            <span className="wordmark">GTA <span className="brand">Studio</span></span>
          </div>
          <div className="footer-links">
            <a href={REPO_URL} target="_blank" rel="noreferrer"><Github size={15} /> {t.footer.source}</a>
            <a href={DOWNLOAD_URL} target="_blank" rel="noreferrer"><Download size={15} /> {t.footer.releases}</a>
          </div>
          <p className="disclaimer">{t.footer.disclaimer}</p>
          <p className="made-in"><BrazilFlag size={20} /> {t.footer.madeIn}</p>
        </div>
      </footer>

      <a className="br-badge" href="#top" title={t.footer.madeIn} aria-label={t.footer.madeIn}>
        <BrazilFlag size={24} />
        <span>{t.footer.madeIn}</span>
      </a>

      {shot !== null && (
        <Lightbox
          items={shot === -1 ? [{ src: "/screenshots/home.jpg", name: "GTA Studio" }] : gallery.map((id) => ({ src: shotOf(id), name: t.tools[id].name }))}
          index={shot === -1 ? 0 : shot}
          onIndex={(i) => setShot(shot === -1 ? -1 : i)}
          onClose={() => setShot(null)}
          labels={t.lightbox}
        />
      )}
    </>
  );
};

const Stat: React.FC<{ value: string; label: string }> = ({ value, label }) => (
  <div className="stat">
    <b>{value}</b>
    <span>{label}</span>
  </div>
);

const Header: React.FC<{ lang: Lang; setLang: (l: Lang) => void }> = ({ lang, setLang }) => {
  const t = TEXTS[lang];
  return (
    <header className="header">
      <div className="wrap header-inner">
        <a className="header-brand" href="#top">
          <Logo size={32} />
          <span className="wordmark">GTA <span className="brand">Studio</span></span>
        </a>
        <nav className="header-nav">
          <a href="#features">{t.nav.features}</a>
          <a href="#safe">{t.nav.safe}</a>
          <a href="#ai">{t.nav.ai}</a>
          <a href="#start">{t.nav.start}</a>
        </nav>
        <div className="header-actions">
          <label className="lang">
            <Globe size={15} />
            <span className="sr">{t.nav.language}</span>
            <select value={lang} onChange={(e) => setLang(e.target.value as Lang)} aria-label={t.nav.language}>
              {LANGS.map((l) => (
                <option key={l.id} value={l.id}>{l.short} · {l.label}</option>
              ))}
            </select>
          </label>
          <a className="icon-btn" href={REPO_URL} target="_blank" rel="noreferrer" aria-label={t.nav.github} title={t.nav.github}>
            <Github size={18} />
          </a>
          <a className="btn btn-primary btn-sm" href={DOWNLOAD_URL} target="_blank" rel="noreferrer">
            <Download size={16} /> <span className="hide-xs">{t.nav.download}</span>
          </a>
        </div>
      </div>
    </header>
  );
};

const Lightbox: React.FC<{
  items: { src: string; name: string }[];
  index: number;
  onIndex: (i: number) => void;
  onClose: () => void;
  labels: { close: string; prev: string; next: string };
}> = ({ items, index, onIndex, onClose, labels }) => {
  const n = items.length;
  const go = useCallback((d: number) => onIndex((index + d + n) % n), [index, n, onIndex]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      if (e.key === "ArrowRight") go(1);
      if (e.key === "ArrowLeft") go(-1);
    };
    window.addEventListener("keydown", onKey);
    document.body.style.overflow = "hidden";
    return () => {
      window.removeEventListener("keydown", onKey);
      document.body.style.overflow = "";
    };
  }, [go, onClose]);
  const item = items[index];
  if (!item) return null;
  return (
    <div className="lightbox" role="dialog" aria-modal="true" aria-label={item.name} onClick={onClose}>
      <figure onClick={(e) => e.stopPropagation()}>
        <img src={item.src} alt={item.name} />
        <figcaption>
          <span>{item.name}</span>
          {n > 1 && <span className="count">{index + 1} / {n}</span>}
        </figcaption>
      </figure>
      <button className="lb-btn lb-close" onClick={onClose} aria-label={labels.close}><X size={22} /></button>
      {n > 1 && (
        <>
          <button className="lb-btn lb-prev" onClick={(e) => { e.stopPropagation(); go(-1); }} aria-label={labels.prev}><ChevronLeft size={26} /></button>
          <button className="lb-btn lb-next" onClick={(e) => { e.stopPropagation(); go(1); }} aria-label={labels.next}><ChevronRight size={26} /></button>
        </>
      )}
    </div>
  );
};
