/**
 * Idioma da interface (português ou inglês).
 *
 * O app é escrito em português. Em inglês, uma camada troca na tela cada texto que tem tradução no
 * dicionário `en.json` (gerado por scripts/i18n-*.mjs): textos dos componentes, dicas (title),
 * placeholders, mensagens do backend e caixas de confirmação. A lógica do app nunca vê o texto
 * traduzido, então nada que compare textos internamente muda de comportamento.
 *
 * Textos montados com valores (`${n} arquivos`) são casados por modelos com `{0}`, `{1}`…; o valor
 * encaixado também é traduzido quando o dicionário o conhece (ex.: uma mensagem de erro do backend).
 */

/** Idiomas disponíveis. */
export type Lang = "pt" | "en" | "es" | "ru";

/** Idiomas na ordem do seletor, com o nome de cada um no próprio idioma. */
export const LANGS: readonly { id: Lang; short: string; name: string }[] = [
  { id: "pt", short: "PT", name: "Português" },
  { id: "en", short: "EN", name: "English" },
  { id: "es", short: "ES", name: "Español" },
  { id: "ru", short: "RU", name: "Русский" },
];
const LOCALES: Record<Lang, string> = { pt: "pt-BR", en: "en-US", es: "es-ES", ru: "ru-RU" };

const STORAGE_KEY = "gta_studio_lang";
const ATTRS = ["title", "placeholder", "aria-label", "alt"] as const;
/** Elementos cujo texto interno não é traduzido (os atributos, como placeholder, são). */
const SKIP_TAGS = new Set(["SCRIPT", "STYLE", "TEXTAREA", "CANVAS"]);
/** Separadores usados ao juntar dois textos na tela (`${rótulo}: ${dica}`, `${a} — ${b}`). */
const JOINERS = [": ", " — ", " · ", " | ", " – ", " - "];

interface Dict {
  literals: Record<string, string>;
  templates: Record<string, string>;
}
interface Template {
  re: RegExp;
  out: string;
  probe: string;
}

let lang: Lang = readStoredLang();
let literals = new Map<string, string>();
let templates: Template[] = [];
let observer: MutationObserver | null = null;
const cache = new Map<string, string | null>();
const listeners = new Set<(l: Lang) => void>();
/** texto original e texto mostrado de cada nó de texto traduzido */
const textState = new WeakMap<Text, { src: string; out: string }>();
/** idem para atributos */
const attrState = new WeakMap<Element, Map<string, { src: string; out: string }>>();

function readStoredLang(): Lang {
  try {
    // lembra o último idioma escolhido (mesma memória local que guarda a pasta do GTA);
    // na primeira vez que o app abre, começa em inglês
    const v = localStorage.getItem(STORAGE_KEY);
    return LANGS.some((l) => l.id === v) ? (v as Lang) : "en";
  } catch {
    return "en";
  }
}

/** Idioma atual da interface. */
export function getLang(): Lang {
  return lang;
}

/** Locale para datas e números (`toLocaleString`). */
export function uiLocale(): string {
  return LOCALES[lang];
}

/** Avisa quando o idioma muda; devolve a função que cancela o aviso. */
export function onLangChange(fn: (l: Lang) => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

function compile(dict: Dict) {
  literals = new Map(Object.entries(dict.literals));
  templates = Object.entries(dict.templates)
    .map(([src, out]) => {
      const parts = src.split(/\{\d+\}/);
      const order = [...src.matchAll(/\{(\d+)\}/g)].map((m) => Number(m[1]));
      // cada {n} vira um grupo nomeado g<n>; a saída usa os mesmos números
      let pattern = "";
      parts.forEach((p, i) => {
        pattern += escapeRe(p);
        // um valor encaixado pode ser vazio (`${a}${sufixo}` com sufixo "")
        if (i < order.length) pattern += `(?<g${order[i]}>[\\s\\S]*?)`;
      });
      const probe = parts.reduce((a, b) => (b.length > a.length ? b : a), "");
      return { re: new RegExp(`^${pattern}$`), out, probe, weight: parts.join("").trim().length };
    })
    // modelo sem texto fixo (só `{0}{1}`) casaria com qualquer coisa
    .filter((t) => t.weight >= 3)
    .sort((a, b) => b.weight - a.weight)
    .map(({ re, out, probe }) => ({ re, out, probe }));
  cache.clear();
}

/** Traduz um texto já sem espaços nas pontas; `null` quando não há tradução. */
function lookup(s: string, depth = 0): string | null {
  const hit = literals.get(s);
  if (hit !== undefined) return hit;
  if (depth > 3 || !/\p{L}/u.test(s)) return null;
  const cached = cache.get(s);
  if (cached !== undefined) return cached;
  let result: string | null = null;
  for (const t of templates) {
    if (t.probe && !s.includes(t.probe)) continue;
    const m = t.re.exec(s);
    if (!m?.groups) continue;
    const groups = m.groups;
    result = t.out.replace(/\{(\d+)\}/g, (_, n: string) => {
      const v = groups[`g${n}`] ?? "";
      return translateText(v, depth + 1);
    });
    break;
  }
  result ??= splitLookup(s, depth);
  if (cache.size > 5000) cache.clear();
  cache.set(s, result);
  return result;
}

/**
 * Último recurso para textos montados por concatenação: divide no primeiro separador comum, ou
 * separa um parêntese final, e traduz cada parte. Só devolve algo se alguma parte mudou.
 */
function splitLookup(s: string, depth: number): string | null {
  if (depth > 3) return null;
  const part = (x: string) => lookup(x, depth + 1) ?? x;
  for (const sep of JOINERS) {
    const i = s.indexOf(sep);
    if (i <= 0 || i + sep.length >= s.length) continue;
    const a = s.slice(0, i);
    const b = s.slice(i + sep.length);
    const ta = part(a);
    const tb = part(b);
    if (ta !== a || tb !== b) return ta + sep + tb;
  }
  const m = /^(.+?) \(([^()]+)\)([.!:…]*)$/.exec(s);
  if (m?.[1] && m[2] !== undefined) {
    const head = part(m[1]);
    const inner = part(m[2]);
    if (head !== m[1] || inner !== m[2]) return `${head} (${inner})${m[3] ?? ""}`;
  }
  return null;
}

/** Traduz um texto qualquer para o idioma atual (devolve o próprio texto se não houver tradução). */
export function translateText(s: string, depth = 0): string {
  if (lang === "pt" || !s) return s;
  const trimmed = s.replace(/\s+/g, " ").trim();
  if (!trimmed) return s;
  const t = lookup(trimmed, depth);
  if (t === null) return s;
  const lead = /^\s*/.exec(s)?.[0] ?? "";
  const trail = /\s*$/.exec(s)?.[0] ?? "";
  return lead + t + trail;
}

/** Atalho para traduzir textos usados fora do DOM (janelas nativas, canvas). */
export const tr = (s: string): string => translateText(s);

function skipped(el: Element | null): boolean {
  for (let e = el; e; e = e.parentElement) {
    if (SKIP_TAGS.has(e.tagName.toUpperCase()) || e.hasAttribute("data-no-i18n") || (e as HTMLElement).isContentEditable) return true;
  }
  return false;
}

function applyText(node: Text) {
  const cur = node.nodeValue ?? "";
  const st = textState.get(node);
  if (st && cur === st.out) return;
  const src = cur;
  if (!/\p{L}/u.test(src) || skipped(node.parentElement)) return;
  const out = translateText(src);
  if (out !== src) {
    textState.set(node, { src, out });
    node.nodeValue = out;
  } else if (st) {
    textState.delete(node);
  }
}

function applyAttr(el: Element, name: string) {
  const cur = el.getAttribute(name);
  if (cur === null) return;
  let map = attrState.get(el);
  const st = map?.get(name);
  if (st && cur === st.out) return;
  if (!/\p{L}/u.test(cur)) return;
  const out = translateText(cur);
  if (out === cur) {
    map?.delete(name);
    return;
  }
  if (!map) attrState.set(el, (map = new Map()));
  map.set(name, { src: cur, out });
  el.setAttribute(name, out);
}

function applyTree(root: Node) {
  if (root.nodeType === Node.TEXT_NODE) {
    applyText(root as Text);
    return;
  }
  if (!(root instanceof Element) && root !== document) return;
  const base = root instanceof Element ? root : document.body;
  if (root instanceof Element && skipped(root)) {
    if (SKIP_TAGS.has(root.tagName.toUpperCase())) for (const a of ATTRS) if (root.hasAttribute(a)) applyAttr(root, a);
    return;
  }
  const walker = document.createTreeWalker(base, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, {
    acceptNode: (n) => {
      if (!(n instanceof Element)) return NodeFilter.FILTER_ACCEPT;
      if (n.hasAttribute("data-no-i18n")) return NodeFilter.FILTER_REJECT;
      if (SKIP_TAGS.has(n.tagName.toUpperCase())) {
        for (const a of ATTRS) if (n.hasAttribute(a)) applyAttr(n, a);
        return NodeFilter.FILTER_REJECT;
      }
      return NodeFilter.FILTER_ACCEPT;
    },
  });
  for (let n: Node | null = walker.currentNode; n; n = walker.nextNode()) {
    if (n.nodeType === Node.TEXT_NODE) applyText(n as Text);
    else if (n instanceof Element) for (const a of ATTRS) if (n.hasAttribute(a)) applyAttr(n, a);
  }
}

function restoreTree() {
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
  for (let n: Node | null = walker.currentNode; n; n = walker.nextNode()) {
    if (n.nodeType === Node.TEXT_NODE) {
      const st = textState.get(n as Text);
      if (st && n.nodeValue === st.out) n.nodeValue = st.src;
      textState.delete(n as Text);
    } else if (n instanceof Element) {
      const map = attrState.get(n);
      if (!map) continue;
      for (const [a, st] of map) if (n.getAttribute(a) === st.out) n.setAttribute(a, st.src);
      attrState.delete(n);
    }
  }
}

function startObserver() {
  if (observer) return;
  observer = new MutationObserver((records) => {
    for (const r of records) {
      if (r.type === "characterData") applyText(r.target as Text);
      else if (r.type === "attributes" && r.attributeName) applyAttr(r.target as Element, r.attributeName);
      else r.addedNodes.forEach((n) => applyTree(n));
    }
  });
  observer.observe(document.body, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: [...ATTRS],
  });
}

const nativeAlert = window.alert.bind(window);
const nativeConfirm = window.confirm.bind(window);
const nativePrompt = window.prompt.bind(window);
window.alert = (m?: unknown) => nativeAlert(typeof m === "string" ? tr(m) : m);
window.confirm = (m?: string) => nativeConfirm(m === undefined ? m : tr(m));
window.prompt = (m?: string, d?: string) => nativePrompt(m === undefined ? m : tr(m), d);

type DictModule = { default: unknown };
/** Dicionário gerado + manual (traduções escritas à mão para rótulos curtos; têm prioridade). */
const DICTS: Record<Exclude<Lang, "pt">, () => Promise<[DictModule, DictModule]>> = {
  en: () => Promise.all([import("./en.json"), import("./en-manual.json")]),
  es: () => Promise.all([import("./es.json"), import("./es-manual.json")]),
  ru: () => Promise.all([import("./ru.json"), import("./ru-manual.json")]),
};
const loadedDicts = new Map<Lang, Dict>();
async function loadDict(l: Exclude<Lang, "pt">): Promise<Dict> {
  const hit = loadedDicts.get(l);
  if (hit) return hit;
  const [gen, manual] = await DICTS[l]();
  const g = gen.default as Dict;
  const m = manual.default as Partial<Dict>;
  const dict = { literals: { ...g.literals, ...m.literals }, templates: { ...g.templates, ...m.templates } };
  loadedDicts.set(l, dict);
  return dict;
}

/** Troca o idioma da interface, traduzindo (ou restaurando) tudo o que já está na tela. */
export async function setLang(next: Lang): Promise<void> {
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    /* sem armazenamento: vale só nesta sessão */
  }
  const dict = next === "pt" ? null : await loadDict(next);
  // volta tudo ao português antes de aplicar outro idioma
  observer?.disconnect();
  observer = null;
  restoreTree();
  lang = next;
  document.documentElement.lang = LOCALES[next];
  cache.clear();
  if (dict) {
    compile(dict);
    applyTree(document.body);
    startObserver();
  }
  listeners.forEach((fn) => fn(next));
}

/** Aplica o idioma salvo; chamado uma vez antes de montar o app. */
export async function initI18n(): Promise<void> {
  if (lang !== "pt") await setLang(lang);
}
