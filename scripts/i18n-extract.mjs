// Extrai os textos visíveis em português do front-end (src/**/*.ts{,x}) para src/i18n/pt-strings.json.
// Uso: node scripts/i18n-extract.mjs   (reexecute depois de mudar textos; scripts/i18n-check.mjs mostra o que falta traduzir)
import fs from 'node:fs';
import path from 'node:path';
import ts from 'typescript';

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, '$1')), '..');
const SRC = path.join(ROOT, 'src');
const SKIP_ATTR = new Set(['className', 'key', 'id', 'type', 'href', 'src', 'style', 'role', 'name', 'value', 'd', 'fill', 'stroke', 'viewBox', 'xmlns', 'accept', 'mode', 'variant', 'size', 'color', 'side', 'align', 'tone']);
const PT = /[áàâãéêíóôõúçÁÀÂÃÉÊÍÓÔÕÚÇ]|\b(de|do|da|dos|das|para|com|sem|não|um|uma|os|as|no|na|nos|nas|ao|em|por|ou|é|se|que|mais|seu|sua|este|esta|esse|essa|arquivo|arquivos|pasta|abrir|salvar|fechar|carregar|selecione|nenhum|nenhuma|erro|falha|editar|novo|nova|cancelar|aplicar|remover|adicionar|copiar|exportar|importar|buscar|filtrar|todos|todas|jogo|modelo|veículo|arma|pedestre|carro|textura|limpar|ver|mostrar|ocultar|tocar|parar|voltar|próximo|anterior|sim|ok|pronto|aguarde|carregando|salvo|aberto|pesquisar|tamanho|nome|tipo|valor|padrão|ativo|ativar|desativar|ligado|desligado|confirmar|substituir|extrair|gerar|criar|excluir|apagar|mudar|trocar|escolha|escolher|usar|clique|arraste|solte)\b/i;

function walk(dir, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) { if (e.name !== 'i18n') walk(p, out); }
    else if (/\.(tsx?|mts)$/.test(e.name) && !/\.d\.ts$|\.test\./.test(e.name)) out.push(p);
  }
  return out;
}

const literals = new Map(); // texto -> arquivos
const templates = new Map(); // padrão com {0},{1} -> arquivos
const add = (m, s, f) => { if (!m.has(s)) m.set(s, new Set()); m.get(s).add(f); };
const norm = (s) => s.replace(/\s+/g, ' ').trim();
// Lista de classes CSS (Tailwind): todos os tokens têm cara de classe. Frases comuns em minúsculas passam.
const CSS_WORD = /^(flex|grid|block|hidden|relative|absolute|fixed|sticky|truncate|italic|underline|uppercase|lowercase|capitalize|border|rounded|shadow|transition|group|peer|container|inline|contents|static|grow|shrink|invisible|visible|outline|ring|blur|filter|antialiased|resize|select|cursor|pointer|transform|isolate|shrink-0|grow-0|ml-auto|mx-auto)$/;
const looksCss = (s) => s.split(/\s+/).every((t) => /[-:/[\]0-9]/.test(t) || CSS_WORD.test(t));
const wanted = (s) => /\p{L}{2}/u.test(s) && (PT.test(s) || /\p{L} e \p{L}/u.test(s)) && !/^[\w./\\:-]+$/.test(s) && !looksCss(s);

function attrName(node) {
  let p = node.parent;
  while (p && (ts.isJsxExpression(p) || ts.isConditionalExpression(p) || ts.isBinaryExpression(p) || ts.isParenthesizedExpression(p))) p = p.parent;
  return p && ts.isJsxAttribute(p) ? p.name.getText() : null;
}
function skipContext(node) {
  const p = node.parent;
  if (!p) return false;
  if (ts.isImportDeclaration(p) || ts.isExportDeclaration(p) || ts.isLiteralTypeNode(p) || ts.isExternalModuleReference(p)) return true;
  if (ts.isPropertyAssignment(p) && p.name === node) return true;
  if (ts.isElementAccessExpression(p) && p.argumentExpression === node) return true;
  if (ts.isCallExpression(p) && /^(invoke|require|import|querySelector|getItem|setItem|removeItem|addEventListener|removeEventListener|getElementById|emit|listen|startsWith|endsWith|includes|split|join|replace|test|match|localeCompare|getObjectByName|toLowerCase)$/.test(p.expression.getText().split('.').pop() ?? '')) return true;
  if (ts.isBinaryExpression(p) && /===|!==|==|!=/.test(p.operatorToken.getText())) return true;
  if (ts.isCaseClause(p)) return true;
  const a = attrName(node);
  if (a && SKIP_ATTR.has(a)) return true;
  return false;
}

for (const file of walk(SRC)) {
  const rel = path.relative(ROOT, file).replace(/\\/g, '/');
  const sf = ts.createSourceFile(file, fs.readFileSync(file, 'utf8'), ts.ScriptTarget.Latest, true, file.endsWith('x') ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const visit = (node) => {
    if (ts.isJsxText(node)) {
      const ENT = { amp: '&', quot: '"', apos: "'", lt: '<', gt: '>', nbsp: ' ', rdquo: '”', ldquo: '“', rsquo: '’', lsquo: '‘', middot: '·', mdash: '—', ndash: '–', hellip: '…', times: '×', rarr: '→', larr: '←' };
      const s = norm(node.text.replace(/&(#x?[0-9a-f]+|\w+);/gi, (m, e) => e[0] === '#' ? String.fromCodePoint(e[1].toLowerCase() === 'x' ? parseInt(e.slice(2), 16) : Number(e.slice(1))) : ENT[e] ?? m));
      if (s && (wanted(s) || /\p{L}{3}/u.test(s))) add(literals, s, rel);
    } else if ((ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) && !skipContext(node)) {
      const s = norm(node.text);
      const a = attrName(node);
      const prop = ts.isPropertyAssignment(node.parent) ? node.parent.name.getText() : '';
      const uiSlot = (a && /^(title|placeholder|aria-label|label|alt|tooltip|hint|description|subtitle|emptyText)$/.test(a)) ||
        /^(label|title|desc|description|hint|placeholder|text|tip|tooltip|subtitle|help|caption|summary|message|detail|short|long|note|group|category|badge)$/i.test(prop);
      if (s && (wanted(s) || (uiSlot && /\p{L}{3}/u.test(s) && !/^[a-z0-9_.:/-]+$/.test(s)))) add(literals, s, rel);
    } else if (ts.isTemplateExpression(node) && !skipContext(node)) {
      let s = node.head.text; let i = 0;
      for (const span of node.templateSpans) s += `{${i++}}` + span.literal.text;
      s = norm(s);
      if (wanted(s.replace(/\{\d+\}/g, ' '))) add(templates, s, rel);
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
}

// Mensagens do backend Rust que chegam à tela (erros, avisos, nomes do catálogo).
const RUST_DIRS = ['src-tauri/src', 'crates/gta-engine/src', 'crates/gta-formats/src', 'crates/rw-core/src'];
const rustFiles = (dir, out = []) => {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) { if (e.name !== 'tests') rustFiles(p, out); } else if (e.name.endsWith('.rs')) out.push(p);
  }
  return out;
};
const unescapeRs = (s) => s.replace(/\\(n|t|r|"|'|\\|u\{([0-9a-fA-F]+)\})/g, (_, c, u) => (u ? String.fromCodePoint(parseInt(u, 16)) : { n: '\n', t: '\t', r: '', '"': '"', "'": "'", '\\': '\\' }[c]));
for (const dir of RUST_DIRS) {
  for (const file of rustFiles(path.join(ROOT, dir))) {
    const rel = path.relative(ROOT, file).replace(/\\/g, '/');
    // remove comentários de linha e o bloco de testes
    const code = fs.readFileSync(file, 'utf8').split(/#\[cfg\(test\)\]/)[0].replace(/^\s*\/\/.*$/gm, '');
    for (const m of code.matchAll(/(?<![r#\w])"((?:[^"\\]|\\.)*)"/g)) {
      let s = unescapeRs(m[1]);
      if (!/\{[^{}]*\}/.test(s.replace(/\{\{|\}\}/g, ''))) {
        s = norm(s.replace(/\{\{/g, '{').replace(/\}\}/g, '}'));
        if (s && wanted(s)) add(literals, s, rel);
        continue;
      }
      let i = 0;
      s = s.replace(/\{\{|\}\}|\{[^{}]*\}/g, (t) => (t === '{{' ? '{' : t === '}}' ? '}' : `{${i++}}`));
      s = norm(s);
      if (wanted(s.replace(/\{\d+\}/g, ' '))) add(templates, s, rel);
    }
  }
}

// Tabelas de dados em src/data/*.json mostradas na tela (nomes de grupos, títulos, descrições).
const DATA_KEYS = /^(name|description|title|giver|cat|category|label|group)$/;
for (const e of fs.readdirSync(path.join(SRC, 'data'))) {
  if (!e.endsWith('.json')) continue;
  const rel = `src/data/${e}`;
  const visitJson = (o, key) => {
    if (typeof o === 'string') { const s = norm(o); if (DATA_KEYS.test(key) && wanted(s)) add(literals, s, rel); return; }
    if (o && typeof o === 'object') for (const [k, v] of Object.entries(o)) visitJson(v, Array.isArray(o) ? key : k);
  };
  visitJson(JSON.parse(fs.readFileSync(path.join(SRC, 'data', e), 'utf8').replace(/^﻿/, '')), '');
}

const out = {
  literals: [...literals.keys()].sort((a, b) => a.localeCompare(b, 'pt')),
  templates: [...templates.keys()].sort((a, b) => a.localeCompare(b, 'pt')),
};
fs.mkdirSync(path.join(SRC, 'i18n'), { recursive: true });
fs.writeFileSync(path.join(SRC, 'i18n', 'pt-strings.json'), JSON.stringify(out, null, 1) + '\n');
console.log('literais', out.literals.length, 'modelos', out.templates.length,
  'caracteres', out.literals.join('').length + out.templates.join('').length);
