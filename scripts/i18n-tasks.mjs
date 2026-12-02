// Fluxo de tradução do GTA Studio (português → outro idioma).
//   node scripts/i18n-tasks.mjs chunks <pasta> [tamanho] [idioma]  escreve <pasta>/chunk-NN.txt com os textos ainda sem tradução
//                                                          (uma linha "índice<TAB>texto" por texto; \n vira ⏎). Para idiomas
//                                                          além do inglês, a linha leva também a versão inglesa: "índice<TAB>pt<TAB>⇢ en".
//   node scripts/i18n-tasks.mjs merge <pasta> [idioma]     junta <pasta>/<idioma>-NN.txt em src/i18n/<idioma>.json
//   node scripts/i18n-tasks.mjs check [idioma]             mostra os textos sem tradução e modelos com {n} inconsistentes
// idioma: en (padrão) ou ru. Textos que o inglês deixa iguais (nomes próprios, código) ficam iguais em todos os idiomas.
import fs from 'node:fs';
import path from 'node:path';

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, '$1')), '..');
const readJson = (f) => JSON.parse(fs.readFileSync(f, 'utf8').replace(/^﻿/, ''));
const pt = readJson(path.join(ROOT, 'src/i18n/pt-strings.json'));
const enFile = path.join(ROOT, 'src/i18n/en.json');
const en = fs.existsSync(enFile) ? readJson(enFile) : { literals: {}, templates: {} };
en.ignored ??= [];

const [cmd, ...args] = process.argv.slice(2);
const lang = (cmd === 'check' ? args[0] : cmd === 'merge' ? args[1] : args[2]) ?? 'en';
if (!/^(en|es|ru)$/.test(lang)) throw new Error(`idioma desconhecido: ${lang}`);
const OUT_FILE = path.join(ROOT, `src/i18n/${lang}.json`);
const out = lang === 'en' ? en : fs.existsSync(OUT_FILE) ? readJson(OUT_FILE) : { literals: {}, templates: {} };
out.ignored ??= [];

const done = (kind, s) => s in out[kind] || out.ignored.includes(s) || (lang !== 'en' && en.ignored.includes(s));
// para os outros idiomas só entra o que tem versão inglesa (o resto é nome próprio/código)
const source = (kind, s) => lang === 'en' || s in en[kind];
const todo = () => [
  ...pt.literals.filter((s) => source('literals', s) && !done('literals', s)).map((s) => ['literals', s]),
  ...pt.templates.filter((s) => source('templates', s) && !done('templates', s)).map((s) => ['templates', s]),
];
const sortObj = (o) => Object.fromEntries(Object.entries(o).sort(([a], [b]) => a.localeCompare(b, 'pt')));
const holes = (s) => [...s.matchAll(/\{(\d+)\}/g)].map((m) => m[1]).sort().join(',');
const flat = (s) => s.replace(/\n/g, '⏎');

if (cmd === 'chunks') {
  const [dir, sizeArg] = args;
  fs.mkdirSync(dir, { recursive: true });
  const list = todo();
  const size = Number(sizeArg ?? 250);
  for (let i = 0; i * size < list.length; i++) {
    const part = list.slice(i * size, (i + 1) * size);
    const name = String(i).padStart(2, '0');
    const line = ([k, s], j) => `${j}\t${k === 'templates' ? 'T ' : ''}${flat(s)}${lang === 'en' ? '' : `\t⇢ ${flat(en[k][s])}`}`;
    fs.writeFileSync(path.join(dir, `chunk-${name}.txt`), part.map(line).join('\n') + '\n');
    fs.writeFileSync(path.join(dir, `chunk-${name}.keys.json`), JSON.stringify(part));
  }
  console.log('sem tradução', list.length, 'blocos', Math.ceil(list.length / size));
} else if (cmd === 'merge') {
  const [dir] = args;
  let n = 0;
  // <idioma>-NN.txt: uma linha "índice<TAB>tradução" por texto do chunk; índice ausente = fica igual (nome próprio, código)
  const re = new RegExp(`^${lang}-(\\d+)\\.txt$`);
  for (const f of fs.readdirSync(dir).filter((f) => re.test(f)).sort()) {
    const keys = readJson(path.join(dir, f.replace(re, 'chunk-$1.keys.json')));
    const vals = new Map();
    for (const line of fs.readFileSync(path.join(dir, f), 'utf8').replace(/^﻿/, '').split(/\r?\n/)) {
      if (!line.trim()) continue;
      const m = /^(\d+)\t(.*)$/.exec(line);
      if (!m || Number(m[1]) >= keys.length) throw new Error(`${f}: linha inválida: ${line}`);
      vals.set(Number(m[1]), m[2].replace(/^T /, ''));
    }
    keys.forEach(([kind, s], i) => {
      const v = vals.get(i);
      if (v === undefined || v === s) { if (!out.ignored.includes(s)) out.ignored.push(s); return; }
      if (kind === 'templates' && holes(v) !== holes(s)) throw new Error(`${f}#${i}: lacunas diferentes\n  ${s}\n  ${v}`);
      out[kind][s] = v.replace(/⏎/g, '\n');
      n++;
    });
  }
  out.literals = sortObj(out.literals);
  out.templates = sortObj(out.templates);
  out.ignored.sort();
  fs.writeFileSync(OUT_FILE, JSON.stringify(out, null, 1) + '\n');
  console.log('traduções juntadas', n, '· total', Object.keys(out.literals).length + Object.keys(out.templates).length);
} else if (cmd === 'check') {
  const list = todo();
  for (const [k, s] of list.slice(0, 200)) console.log(k === 'templates' ? 'T' : 'L', s);
  console.log('sem tradução:', list.length);
  for (const [s, v] of Object.entries(out.templates)) if (holes(s) !== holes(v)) console.log('lacunas diferentes:', s, '→', v);
} else {
  console.log('uso: chunks <pasta> [tamanho] [idioma] | merge <pasta> [idioma] | check [idioma]');
}
