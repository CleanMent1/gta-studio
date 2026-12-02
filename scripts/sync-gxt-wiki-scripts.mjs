#!/usr/bin/env node
/**
 * Sincroniza os roteiros oficiais (/Transcript) da GTA Wiki com o american.gxt real
 * do GTA San Andreas e atualiza `src/data/gxtCatalogOrder.json` com:
 *   - ordem cronológica exata fala-por-fala (`o`)
 *   - quem falou cada linha (`s` / `sn`)
 *   - cena / seção (`sc`)
 *   - contexto (`cutscene` | `ingame` | `objective` | `tip` | `fail` | `ui`)
 *
 * Uso:
 *   node scripts/sync-gxt-wiki-scripts.mjs --gxt "C:\...\Grand Theft Auto San Andreas\text\american.gxt"
 */
import fs from "fs";
import path from "path";
import os from "os";
import { fileURLToPath } from "url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");

const args = process.argv.slice(2);
const gxtArgIdx = args.indexOf("--gxt");
const GXT_PATH =
  (gxtArgIdx !== -1 && args[gxtArgIdx + 1]) ||
  process.env.GTA_SA_GXT ||
  path.join(os.homedir(), "Documents", "Grand Theft Auto San Andreas", "text", "american.gxt");

const KEYS_PATH = path.join(ROOT, "crates", "gta-formats", "data", "sa_offline", "keys_sa.lst");
const CATALOG_PATH = path.join(ROOT, "src", "data", "gxtCatalogOrder.json");
const DATA_COPY_PATH = path.join(ROOT, "data", "gxt_catalog_order.json");
const CACHE_PATH = path.join(ROOT, "scripts", ".wiki_transcripts_cache_v2.json");

function gtaSaHash(key) {
  let crc = 0xffffffff;
  for (let i = 0; i < key.length; i++) {
    let up = key.charCodeAt(i);
    if (up >= 97 && up <= 122) up -= 32;
    crc ^= up;
    for (let j = 0; j < 8; j++) {
      crc = (crc & 1) !== 0 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
    }
  }
  return crc >>> 0;
}

function hashToHex(h) {
  return "0x" + (h >>> 0).toString(16).toUpperCase().padStart(8, "0");
}

function parseGxtFile(filePath) {
  const buf = fs.readFileSync(filePath);
  if (buf.readUInt16LE(0) !== 4 || buf.readUInt16LE(2) !== 8) {
    throw new Error("Formato GXT não suportado (esperado GTA SA v4 8-bit).");
  }
  const tablSize = buf.readUInt32LE(8);
  const numTables = Math.floor(tablSize / 12);
  const tables = [];
  for (let i = 0; i < numTables; i++) {
    const off = 12 + i * 12;
    const rawName = buf.subarray(off, off + 8);
    const nul = rawName.indexOf(0);
    const name = rawName.subarray(0, nul === -1 ? 8 : nul).toString("ascii");
    tables.push({ name, offset: buf.readUInt32LE(off + 8) });
  }
  const result = new Map();
  for (const tbl of tables) {
    let pos = tbl.offset;
    if (buf.toString("ascii", pos, pos + 4) !== "TKEY") pos += 8;
    if (buf.toString("ascii", pos, pos + 4) !== "TKEY") continue;
    const tkeySize = buf.readUInt32LE(pos + 4);
    const count = Math.floor(tkeySize / 8);
    const tkeyStart = pos + 8;
    const tdatHeader = tkeyStart + tkeySize;
    if (buf.toString("ascii", tdatHeader, tdatHeader + 4) !== "TDAT") continue;
    const tdatStart = tdatHeader + 8;
    const entries = [];
    for (let i = 0; i < count; i++) {
      const eOff = tkeyStart + i * 8;
      const strOffset = buf.readUInt32LE(eOff);
      const hash = buf.readUInt32LE(eOff + 4);
      let end = tdatStart + strOffset;
      while (end < buf.length && buf[end] !== 0) end++;
      entries.push({
        hash,
        hash_hex: hashToHex(hash),
        value: buf.subarray(tdatStart + strOffset, end).toString("latin1"),
      });
    }
    result.set(tbl.name, entries);
  }
  return result;
}

const SPEAKER_ALIASES = {
  cj: ["cj", "carl", "carl johnson", "carl 'cj' johnson"],
  sweet: ["sweet", "sean", "sean johnson", "sweet johnson"],
  smoke: ["big smoke", "smoke", "melvin", "melvin harris"],
  ryder: ["ryder", "lance", "lance wilson"],
  tenpenny: ["tenpenny", "frank tenpenny", "officer tenpenny", "officer frank tenpenny"],
  pulaski: ["pulaski", "eddie pulaski", "officer pulaski", "officer eddie pulaski"],
  hernandez: ["hernandez", "jimmy hernandez", "officer hernandez"],
  cesar: ["cesar", "cesar vialpando"],
  kendl: ["kendl", "kendl johnson"],
  ogloc: ["og loc", "loc", "jeffrey", "jeffrey cross"],
  catalina: ["catalina"],
  truth: ["the truth", "truth"],
  woozie: ["woozie", "wu zi mu", "wuzimu"],
  zero: ["zero"],
  jizzy: ["jizzy", "jizzy b", "jizzy b."],
  tbone: ["t-bone", "t-bone mendez", "tbone", "tbone mendez"],
  toreno: ["toreno", "mike toreno", "michael toreno", "voice"],
  madddogg: ["madd dogg", "maddogg"],
  rosenberg: ["ken", "rosenberg", "ken rosenberg"],
  kentpaul: ["kent paul", "paul"],
  maccer: ["maccer"],
  salvatore: ["salvatore", "salvatore leone", "don salvatore"],
  bdup: ["b dup", "b-dup", "bdup"],
  bigbear: ["big bear", "bear"],
  emmet: ["emmet", "emmett"],
  denise: ["denise", "denise robinson"],
  millie: ["millie", "millie perkins"],
  jethro: ["jethro"],
  dwaine: ["dwaine", "dwayne"],
  suzie: ["su xi mu", "suzie"],
  ranfali: ["ran fa li", "farlie"],
  maria: ["maria", "maria latore"],
  oldreece: ["old reece", "reece"],
  berkley: ["berkley"],
  freddy: ["freddy"],
  pizza_clerk: ["well stacked pizza clerk", "pizza clerk", "pizza stack clerk"],
};

function resolveSpeakerId(raw) {
  const cleaned = raw
    .replace(/\[\[([^|\]]+\|)?([^\]]+)\]\]/g, "$2")
    .replace(/''+/g, "")
    .replace(/\(.*?\)/g, "")
    .replace(/[:\-]+$/g, "")
    .trim()
    .toLowerCase();
  for (const [id, aliases] of Object.entries(SPEAKER_ALIASES)) {
    if (aliases.some((a) => cleaned === a || cleaned.startsWith(a + " ") || cleaned.endsWith(" " + a))) {
      return id;
    }
  }
  return null;
}

function cleanText(str) {
  return str
    .replace(/~[a-zA-Z0-9_]+~/g, " ")
    .replace(/\[\[([^|\]]+\|)?([^\]]+)\]\]/g, "$2")
    .replace(/''+/g, "")
    .replace(/<[^>]+>/g, " ")
    .replace(/\{\{[^}]+\}\}/g, " ")
    .replace(/\([^)]*\)/g, " ")
    .replace(/\*[^*]{2,40}\*/g, " ")
    .replace(/\[[^\]]*\]/g, " ")
    .replace(/ni\*\*a(s)?/gi, "nigga$1")
    .replace(/['"`´’‘]/g, "")
    .replace(/[^a-zA-Z0-9\s]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
}

function jaccard(a, b) {
  const ta = new Set(a.split(" ").filter(Boolean));
  const tb = new Set(b.split(" ").filter(Boolean));
  if (!ta.size || !tb.size) return 0;
  let inter = 0;
  for (const w of ta) if (tb.has(w)) inter++;
  return inter / (ta.size + tb.size - inter);
}

async function fetchWikiPage(pageTitle) {
  const url = `https://gta.fandom.com/api.php?action=parse&page=${encodeURIComponent(pageTitle)}&prop=wikitext&redirects=1&format=json`;
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), 9000);
  try {
    const res = await fetch(url, {
      headers: { "User-Agent": "GTA-Studio-GXT-Organizer/2.0" },
      signal: ctrl.signal,
    });
    if (!res.ok) return { title: pageTitle, text: "" };
    const json = await res.json();
    const text = typeof json?.parse?.wikitext?.["*"] === "string" ? json.parse.wikitext["*"] : "";
    const resolvedTitle = typeof json?.parse?.title === "string" ? json.parse.title : pageTitle;
    return { title: resolvedTitle, text };
  } catch {
    return { title: pageTitle, text: "" };
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Given a catalog wiki_slug (which may end in /Script or be a base title),
 * resolves the actual GTA Wiki /Transcript page (including redirects & base page fallbacks).
 */
async function fetchMissionTranscript(rawSlug) {
  let decoded = rawSlug;
  try {
    decoded = decodeURIComponent(rawSlug);
  } catch {
    // keep rawSlug
  }
  const base = decoded.replace(/\/(Script|Transcript)$/i, "").replace(/_/g, " ").trim();

  // 1. Try "<base>/Transcript" directly (standard on GTA Wiki for SA missions)
  const t1 = await fetchWikiPage(`${base}/Transcript`);
  if (t1.text && t1.text.length > 80) return t1.text;

  // 2. Try "<base> (mission)/Transcript" if not already suffixed
  if (!base.includes("(mission)")) {
    const t2 = await fetchWikiPage(`${base} (mission)/Transcript`);
    if (t2.text && t2.text.length > 80) return t2.text;
  }

  // 3. Try base page itself (some pages embed {{/Transcript}} under a redirected title or inline)
  const mainPage = await fetchWikiPage(base);
  if (mainPage.text) {
    if (mainPage.text.includes("{{/Transcript}}")) {
      const t3 = await fetchWikiPage(`${mainPage.title}/Transcript`);
      if (t3.text && t3.text.length > 80) return t3.text;
    }
    return mainPage.text;
  }

  return "";
}

function stripWikiMarkup(str) {
  return str
    .replace(/\[\[([^|\]]+\|)?([^\]]+)\]\]/g, "$2")
    .replace(/<br\s*\/?>/gi, " ")
    .replace(/<[^>]+>/g, "")
    .replace(/''+/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

function inferContextFromBackground(bgText, currentCtx) {
  const low = bgText.toLowerCase();
  if (
    /\b(if cj|if carl|if the player|gets out|crashes|drive to|drives to|head to|heads to|get into|get in|leaves?|exits?|begins? chasing|starts? to|during|mission|shoot|kill|spray|steal|return to|arrives? at|stops? at|pulls? up)\b/.test(
      low
    )
  ) {
    return "ingame";
  }
  if (/\b(cutscene|intro|outro|enters the house|enters .*house|in the room|sitting|playing|arguing|camera pans)\b/.test(low)) {
    return "cutscene";
  }
  return currentCtx;
}

function parseWikiLines(wikitext) {
  const out = [];
  let scene = "Intro Cutscene";
  let ctx = "cutscene";

  // 1. Parse GTA Wiki {{line |background=... |name=... |dialogue=... }} templates
  if (/\{\{\s*line\b/i.test(wikitext)) {
    const blocks = wikitext.split(/\{\{\s*line\b/i).slice(1);
    for (const rawBlock of blocks) {
      // Find end of this {{line ...}} block (matching nested [[...]] / {{...}})
      let depth = 2;
      let endIdx = rawBlock.length;
      for (let i = 0; i < rawBlock.length - 1; i++) {
        const pair = rawBlock[i] + rawBlock[i + 1];
        if (pair === "{{") {
          depth += 2;
          i++;
        } else if (pair === "}}") {
          depth -= 2;
          if (depth <= 0) {
            endIdx = i;
            break;
          }
          i++;
        }
      }
      const body = rawBlock.slice(0, endIdx);

      // Extract |background=, |name=, |dialogue= fields cleanly
      const bgMatch = body.match(/\|\s*background\s*=\s*([\s\S]*?)(?=\|\s*(?:name|dialogue|background)\s*=|$)/i);
      if (bgMatch) {
        const bgPlain = stripWikiMarkup(bgMatch[1]);
        if (bgPlain.length > 3) {
          ctx = inferContextFromBackground(bgPlain, ctx);
          // Keep scene header concise (max 78 chars)
          scene = bgPlain.length > 78 ? bgPlain.slice(0, 75).trim() + "..." : bgPlain;
        }
      }

      const nameMatch = body.match(/\|\s*name\s*=\s*([\s\S]*?)(?=\|\s*(?:dialogue|background|name)\s*=|$)/i);
      const dlgMatch = body.match(/\|\s*dialogue\s*=\s*([\s\S]*?)(?=\|\s*(?:name|background|dialogue)\s*=|$)/i);
      if (nameMatch && dlgMatch) {
        const spPlain = stripWikiMarkup(nameMatch[1])
          .replace(/\(voice only\)/gi, "")
          .replace(/\(phone\)/gi, "")
          .trim();
        const speakerId = resolveSpeakerId(spPlain);
        const rawDlg = dlgMatch[1].trim();

        // Handle bulleted variation lists like "<br>*Hop in, CJ.<br>*Jump in."
        const parts = /(<br\s*\/?>|\n)\s*\*/i.test(rawDlg)
          ? rawDlg
              .split(/(?:<br\s*\/?>|\n)\s*\*/i)
              .map((p) => p.replace(/^\*+/, "").trim())
              .filter((p) => p.length >= 2)
          : [rawDlg];

        for (const part of parts) {
          const clean = cleanText(part);
          if (clean.length < 2) continue;
          out.push({
            speaker: speakerId,
            raw_speaker: spPlain,
            context: ctx,
            scene,
            clean,
          });
        }
      }
    }
    if (out.length > 0) return out;
  }

  // 2. Fallback: Parse markdown/wikitext bulleted format (*'''CJ''': Text)
  for (const raw of wikitext.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line) continue;

    // Heading: == ... == or === ... ===
    const h = line.match(/^={2,4}\s*(.+?)\s*={2,4}$/);
    if (h) {
      const heading = stripWikiMarkup(h[1]);
      const low = heading.toLowerCase();
      if (
        low.includes("navigation") ||
        low.includes("see also") ||
        low.includes("trivia") ||
        low.includes("gallery") ||
        low.includes("references") ||
        low.includes("walkthrough")
      ) {
        continue;
      }
      scene = heading;
      if (
        low.includes("cutscene") ||
        low.includes("intro") ||
        low.includes("outro") ||
        low.includes("ending") ||
        low.includes("opening")
      ) {
        ctx = "cutscene";
      } else if (
        low.includes("gameplay") ||
        low.includes("mission") ||
        low.includes("drive") ||
        low.includes("driving") ||
        low.includes("in-game") ||
        low.includes("optional") ||
        low.includes("phone") ||
        low.includes("call") ||
        low.includes("fail") ||
        low.includes("during")
      ) {
        ctx = "ingame";
      }
      continue;
    }

    const d = line.match(/^[:*#\s]*'''(.+?)'''\s*:?\s*(.+)$/);
    if (d) {
      let sp = d[1].trim().replace(/:$/, "").trim();
      let txt = d[2].trim().replace(/^:/, "").trim();
      if (!txt || txt.length < 2) continue;
      const spPlain = stripWikiMarkup(sp);
      if (spPlain.length > 48 || /^(note|trivia|reward|tip|warning|source|transcript)$/i.test(spPlain)) {
        continue;
      }
      const clean = cleanText(txt);
      if (clean.length < 2) continue;
      out.push({
        speaker: resolveSpeakerId(spPlain),
        raw_speaker: spPlain,
        context: ctx,
        scene,
        clean,
      });
    }
  }
  return out;
}

function classifyNative(text) {
  const t = text.trim();
  if (t.includes("~z~")) return "ingame";
  if (t.includes("~k~~")) return "tip";
  if (t.startsWith("~r~")) return "fail";
  if (t.startsWith("~s~") || /~[ybg]~/.test(t)) return "objective";
  return "ui";
}

async function main() {
  if (!fs.existsSync(GXT_PATH)) {
    console.error(`GXT não encontrado em: ${GXT_PATH}`);
    process.exit(1);
  }
  const gxtTables = parseGxtFile(GXT_PATH);
  const knownKeys = new Map();
  if (fs.existsSync(KEYS_PATH)) {
    for (const l of fs.readFileSync(KEYS_PATH, "utf8").split(/\r?\n/)) {
      const k = l.trim();
      if (k) knownKeys.set(gtaSaHash(k), k);
    }
  }
  const catalog = JSON.parse(fs.readFileSync(CATALOG_PATH, "utf8"));
  let cache = fs.existsSync(CACHE_PATH) ? JSON.parse(fs.readFileSync(CACHE_PATH, "utf8")) : {};

  // Deduplicate slugs to fetch
  const slugsSet = new Set();
  for (const g of catalog.groups) {
    for (const t of g.tables) {
      if (t.table !== "MAIN" && t.wiki_slug && !(t.wiki_slug in cache)) {
        slugsSet.add(t.wiki_slug);
      }
    }
  }
  const slugs = [...slugsSet];

  console.log(`Sincronizando ${slugs.length} roteiros (/Transcript) da GTA Wiki...`);
  let idx = 0;
  let completed = 0;
  await Promise.all(
    Array.from({ length: 6 }, async () => {
      while (true) {
        const myIdx = idx++;
        if (myIdx >= slugs.length) break;
        const s = slugs[myIdx];
        cache[s] = await fetchMissionTranscript(s);
        completed++;
        if (completed % 10 === 0 || completed === slugs.length) {
          fs.writeFileSync(CACHE_PATH, JSON.stringify(cache), "utf8");
          console.log(`  Progresso: ${completed}/${slugs.length}`);
        }
      }
    })
  );

  let totalMatched = 0;
  let scriptsFound = 0;
  let totalMissionEntries = 0;

  for (const g of catalog.groups) {
    for (const tbl of g.tables) {
      if (tbl.table === "MAIN") continue;
      const raw = gxtTables.get(tbl.table) || [];
      const entries = raw.map((e) => ({
        ...e,
        key_name: knownKeys.get(e.hash) || null,
        clean: cleanText(e.value),
        native: classifyNative(e.value),
      }));
      const wt = tbl.wiki_slug ? cache[tbl.wiki_slug] : "";
      const wikiLines = wt ? parseWikiLines(wt) : [];
      if (wikiLines.length > 0) scriptsFound++;

      const used = new Set();
      const matched = [];
      let wOrder = 1;

      for (const wl of wikiLines) {
        // One Wiki line may correspond to 1 or more consecutive GXT subtitle chunks
        // Find all strong matches for this wiki line and sort by position inside wl.clean
        const chunkMatches = [];

        for (let i = 0; i < entries.length; i++) {
          if (used.has(i)) continue;
          const e = entries[i];
          if (!e.clean || e.clean.length < 3) continue;
          if (e.native !== "ingame" && e.clean.length < 14) continue;

          if (e.clean === wl.clean) {
            chunkMatches.push({ i, pos: 0, score: 1.0 });
            continue;
          }
          // Substring match (e.g., GXT line is one sentence inside a longer Wiki paragraph)
          if (e.clean.length >= 12 && wl.clean.includes(e.clean)) {
            chunkMatches.push({ i, pos: wl.clean.indexOf(e.clean), score: 0.95 });
            continue;
          }
          if (wl.clean.length >= 12 && e.clean.includes(wl.clean)) {
            chunkMatches.push({ i, pos: 0, score: 0.9 });
            continue;
          }
          const jac = jaccard(e.clean, wl.clean);
          if (jac >= 0.68) {
            chunkMatches.push({ i, pos: 9999, score: jac });
          }
        }

        if (chunkMatches.length > 0) {
          // Sort chunks by their order of appearance inside the Wiki line
          chunkMatches.sort((a, b) => a.pos - b.pos || b.score - a.score);
          // Take exact/substring chunks (up to 4 chunks per wiki paragraph) or best single fuzzy match
          const chosen =
            chunkMatches[0].score >= 0.9
              ? chunkMatches.filter((c) => c.score >= 0.9).slice(0, 5)
              : [chunkMatches[0]];

          for (const ch of chosen) {
            if (used.has(ch.i)) continue;
            used.add(ch.i);
            matched.push({ e: entries[ch.i], m: { ...wl, order: wOrder++ } });
            totalMatched++;
          }
        }
      }

      const rest = entries
        .filter((_, i) => !used.has(i))
        .sort((a, b) =>
          (a.key_name || a.hash_hex).localeCompare(b.key_name || b.hash_hex, undefined, {
            numeric: true,
          })
        );

      const ordered = [];
      let seq = 1;
      for (const { e, m } of matched) {
        const item = { h: e.hash, o: seq++, c: m.context };
        if (m.speaker) item.s = m.speaker;
        else if (m.raw_speaker) item.sn = m.raw_speaker;
        if (m.scene) item.sc = m.scene;
        ordered.push(item);
      }
      for (const bucket of ["ingame", "objective", "tip", "fail", "ui"]) {
        for (const e of rest.filter((x) => x.native === bucket)) {
          ordered.push({ h: e.hash, o: seq++, c: bucket });
        }
      }

      tbl.ordered_entries = ordered;
      tbl.wiki_matched = matched.length;
      tbl.total_entries = entries.length;
      totalMissionEntries += entries.length;
    }
  }

  catalog.generated_at = new Date().toISOString();
  catalog.stats = {
    total_mission_entries: totalMissionEntries,
    wiki_scripts_found: scriptsFound,
    wiki_lines_matched: totalMatched,
  };

  fs.writeFileSync(CATALOG_PATH, JSON.stringify(catalog), "utf8");
  fs.writeFileSync(DATA_COPY_PATH, JSON.stringify(catalog, null, 2), "utf8");
  console.log(
    `Concluído! ${scriptsFound} roteiros encontrados, ${totalMatched} falas sincronizadas com personagem e ordem exata.`
  );
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
