#!/usr/bin/env node
/**
 * Corrige e enriquece EXCLUSIVAMENTE as falas `ingame` (e falas faltantes de missões multi-parte
 * como INTRO1, CAT, RIOT1, BCRASH1) sem mexer em nenhuma linha `cutscene` já sincronizada!
 *
 * O que faz:
 *  1. Baixa roteiros (/Transcript) extras para tabelas multi-missão (INTRO1, CAT, RIOT1, BCRASH1, etc.)
 *  2. Faz matching aprimorado (normalizando contrações e trechos curtos) apenas nas linhas `ingame` sem speaker
 *  3. Ordena as linhas `ingame` pela ordem cronológica real (Wiki Transcript -> ordem real em `data/script/main.txt`)
 *  4. Preserva 100% intactas todas as linhas `cutscene` já existentes!
 */
import fs from "fs";
import path from "path";
import os from "os";
import { fileURLToPath } from "url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");

const GTA_ROOT =
  process.env.GTA_SA_ROOT ||
  path.join(os.homedir(), "Documents", "Grand Theft Auto San Andreas");
const GXT_PATH = path.join(GTA_ROOT, "text", "american.gxt");
const MAIN_TXT_PATH = path.join(GTA_ROOT, "data", "script", "main.txt");
const CATALOG_PATH = path.join(ROOT, "src", "data", "gxtCatalogOrder.json");
const DATA_COPY_PATH = path.join(ROOT, "data", "gxt_catalog_order.json");
const CACHE_PATH = path.join(ROOT, "scripts", ".wiki_transcripts_cache_v2.json");

// Extra /Transcript slugs for multi-mission tables or disambiguated titles
const EXTRA_TRANSCRIPTS = {
  INTRO1: [
    "In_the_Beginning/Transcript",
    "Big_Smoke_(mission)/Transcript",
    "Sweet_&_Kendl/Transcript",
  ],
  CAT: [
    "First_Date/Transcript",
    "First_Base/Transcript",
    "Gone_Courting/Transcript",
    "Made_in_Heaven/Transcript",
    "Tanker_Commander/Transcript",
    "Local_Liquor_Store/Transcript",
    "Small_Town_Bank/Transcript",
    "Against_All_Odds/Transcript",
  ],
  RIOT1: ["Riot_(mission)/Transcript", "Riot/Transcript"],
  BCRASH1: ["Badlands_(mission)/Transcript", "Badlands/Transcript"],
  ZERO3: ["Air_Raid/Transcript", "Supply_Lines.../Transcript", "New_Model_Army/Transcript"],
  RIOT3: ["End_of_the_Line/Transcript"],
  RIOT4: ["End_of_the_Line/Transcript"],
  WUZI1: ["Mountain_Cloud_Boys/Transcript"],
  SMOKE3: ["Wrong_Side_of_the_Tracks/Transcript"],
  STRAP1: ["Life's_a_Beach/Transcript"],
};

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

function parseGxtFile(filePath) {
  const buf = fs.readFileSync(filePath);
  const tablSize = buf.readUInt32LE(8);
  const numTables = Math.floor(tablSize / 12);
  const tables = [];
  for (let i = 0; i < numTables; i++) {
    const off = 12 + i * 12;
    const rawName = buf.subarray(off, off + 8);
    const nul = rawName.indexOf(0);
    tables.push({
      name: rawName.subarray(0, nul === -1 ? 8 : nul).toString("ascii"),
      offset: buf.readUInt32LE(off + 8),
    });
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
    const map = new Map();
    for (let i = 0; i < count; i++) {
      const eOff = tkeyStart + i * 8;
      const strOffset = buf.readUInt32LE(eOff);
      const hash = buf.readUInt32LE(eOff + 4);
      let end = tdatStart + strOffset;
      while (end < buf.length && buf[end] !== 0) end++;
      map.set(hash, buf.subarray(tdatStart + strOffset, end).toString("latin1"));
    }
    result.set(tbl.name, map);
  }
  return result;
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

function normalizeText(str) {
  return str
    .replace(/~[a-zA-Z0-9_]+~/g, " ")
    .replace(/\[\[([^|\]]+\|)?([^\]]+)\]\]/g, "$2")
    .replace(/''+/g, "")
    .replace(/<[^>]+>/g, " ")
    .replace(/\{\{[^}]+\}\}/g, " ")
    .replace(/\([^)]*\)/g, " ")
    .replace(/\*[^*]{2,45}\*/g, " ")
    .replace(/\[[^\]]*\]/g, " ")
    .replace(/ni\*\*a(s)?/gi, "nigga$1")
    .replace(/f\*\*k/gi, "fuck")
    .replace(/s\*\*t/gi, "shit")
    .replace(/\bwhat've\b/gi, "what have")
    .replace(/\bwe've\b/gi, "we have")
    .replace(/\bi've\b/gi, "i have")
    .replace(/\byou've\b/gi, "you have")
    .replace(/\bi'm\b/gi, "i am")
    .replace(/\byou're\b/gi, "you are")
    .replace(/\bwe're\b/gi, "we are")
    .replace(/\bthey're\b/gi, "they are")
    .replace(/\bain't\b/gi, "aint")
    .replace(/\bdon't\b/gi, "dont")
    .replace(/\bcan't\b/gi, "cant")
    .replace(/\bwon't\b/gi, "wont")
    .replace(/\bwe'll\b/gi, "we will")
    .replace(/\bi'll\b/gi, "i will")
    .replace(/\byou'll\b/gi, "you will")
    .replace(/['"`´’‘]/g, "")
    .replace(/[^a-zA-Z0-9\s]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
}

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
      headers: { "User-Agent": "GTA-Studio-GXT-Organizer/2.1" },
      signal: ctrl.signal,
    });
    if (!res.ok) return "";
    const json = await res.json();
    return typeof json?.parse?.wikitext?.["*"] === "string" ? json.parse.wikitext["*"] : "";
  } catch {
    return "";
  } finally {
    clearTimeout(timer);
  }
}

function parseWikiLines(wikitext) {
  const out = [];
  let scene = "Gameplay";

  if (/\{\{\s*line\b/i.test(wikitext)) {
    const blocks = wikitext.split(/\{\{\s*line\b/i).slice(1);
    for (const rawBlock of blocks) {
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
      const bgMatch = body.match(/\|\s*background\s*=\s*([\s\S]*?)(?=\|\s*(?:name|dialogue|background)\s*=|$)/i);
      if (bgMatch) {
        const bgPlain = stripWikiMarkup(bgMatch[1]);
        if (bgPlain.length > 3) {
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
        const parts = /(<br\s*\/?>|\n)\s*\*/i.test(rawDlg)
          ? rawDlg
              .split(/(?:<br\s*\/?>|\n)\s*\*/i)
              .map((p) => p.replace(/^\*+/, "").trim())
              .filter((p) => p.length >= 2)
          : [rawDlg];
        for (const part of parts) {
          const clean = normalizeText(part);
          if (clean.length < 2) continue;
          out.push({ speaker: speakerId, raw_speaker: spPlain, scene, clean });
        }
      }
    }
    if (out.length > 0) return out;
  }

  for (const raw of wikitext.split(/\r?\n/)) {
    const line = raw.trim();
    const d = line.match(/^[:*#\s]*'''(.+?)'''\s*:?\s*(.+)$/);
    if (d) {
      const spPlain = stripWikiMarkup(d[1].trim().replace(/:$/, "").trim());
      const txt = d[2].trim().replace(/^:/, "").trim();
      if (!txt || spPlain.length > 48) continue;
      const clean = normalizeText(txt);
      if (clean.length < 2) continue;
      out.push({ speaker: resolveSpeakerId(spPlain), raw_speaker: spPlain, scene, clean });
    }
  }
  return out;
}

// Build map of GXT hash -> first line number in data/script/main.txt (real execution order!)
function buildMainTxtOrderMap() {
  const hashOrder = new Map();
  if (!fs.existsSync(MAIN_TXT_PATH)) return hashOrder;
  const lines = fs.readFileSync(MAIN_TXT_PATH, "utf8").split(/\r?\n/);
  const re = /'([A-Z0-9_]{3,8})'/g;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!line.includes("'")) continue;
    if (!line.includes("05A9:") && !line.includes("00BC:") && !line.includes("00BA:")) continue;
    let m;
    while ((m = re.exec(line)) !== null) {
      const h = gtaSaHash(m[1]);
      if (!hashOrder.has(h)) hashOrder.set(h, i + 1);
    }
  }
  return hashOrder;
}

async function main() {
  const gxtTables = parseGxtFile(GXT_PATH);
  const catalog = JSON.parse(fs.readFileSync(CATALOG_PATH, "utf8"));
  const cache = fs.existsSync(CACHE_PATH) ? JSON.parse(fs.readFileSync(CACHE_PATH, "utf8")) : {};
  const mainOrderMap = buildMainTxtOrderMap();
  console.log(`Loaded main.txt real execution order for ${mainOrderMap.size} GXT keys.`);

  // 1. Fetch missing extra transcripts
  const toFetch = [];
  for (const slugs of Object.values(EXTRA_TRANSCRIPTS)) {
    for (const s of slugs) {
      if (!(s in cache) || !cache[s]) toFetch.push(s);
    }
  }
  const uniqueFetch = [...new Set(toFetch)];
  if (uniqueFetch.length > 0) {
    console.log(`Fetching ${uniqueFetch.length} extra GTA Wiki transcripts...`);
    for (const slug of uniqueFetch) {
      const wt = await fetchWikiPage(slug);
      cache[slug] = wt;
      console.log(`  ${slug}: ${wt ? wt.length + " chars" : "empty"}`);
    }
    fs.writeFileSync(CACHE_PATH, JSON.stringify(cache), "utf8");
  }

  let newlyAttributed = 0;
  let reorderedIngame = 0;

  for (const grp of catalog.groups) {
    for (const tbl of grp.tables) {
      if (tbl.table === "MAIN") continue;
      const gxtMap = gxtTables.get(tbl.table);
      if (!gxtMap) continue;
      const oe = tbl.ordered_entries || [];
      if (oe.length === 0) continue;

      // Gather all wikitexts for this mission (primary + any EXTRA_TRANSCRIPTS)
      const wikiTexts = [];
      if (EXTRA_TRANSCRIPTS[tbl.table]) {
        for (const s of EXTRA_TRANSCRIPTS[tbl.table]) {
          if (cache[s]) wikiTexts.push(cache[s]);
        }
      }
      if (tbl.wiki_slug && cache[tbl.wiki_slug]) {
        wikiTexts.push(cache[tbl.wiki_slug]);
      }

      const wikiLines = [];
      for (const wt of wikiTexts) {
        wikiLines.push(...parseWikiLines(wt));
      }

      // Separate:
      //  - Cutscenes (NEVER TOUCH! Preserve exact order, speaker, scene, context)
      //  - In-game lines (preserve already-attributed ones, enrich unattributed ones, reorder by Wiki -> main.txt!)
      //  - Non-dialogue (objective, tip, fail, ui — keep after in-game in existing order)
      const cutscenes = oe.filter((x) => x.c === "cutscene");
      const ingame = oe.filter((x) => x.c === "ingame");
      const others = oe.filter((x) => x.c !== "cutscene" && x.c !== "ingame");

      // Match unattributed ingame lines against wikiLines
      const wikiOrderByHash = new Map();
      if (wikiLines.length > 0) {
        const unattributed = ingame.filter((x) => !x.s && !x.sn);
        const usedHashes = new Set();

        for (let wi = 0; wi < wikiLines.length; wi++) {
          const wl = wikiLines[wi];
          const matches = [];
          for (const item of unattributed) {
            if (usedHashes.has(item.h)) continue;
            const rawText = gxtMap.get(item.h) || "";
            const clean = normalizeText(rawText);
            if (clean.length < 3) continue;

            if (clean === wl.clean) {
              matches.push({ item, pos: 0, score: 1.0 });
            } else if (clean.length >= 8 && wl.clean.includes(clean)) {
              matches.push({ item, pos: wl.clean.indexOf(clean), score: 0.95 });
            } else if (wl.clean.length >= 8 && clean.includes(wl.clean)) {
              matches.push({ item, pos: 0, score: 0.9 });
            } else {
              const jac = jaccard(clean, wl.clean);
              if (jac >= 0.54) {
                matches.push({ item, pos: 9999, score: jac });
              }
            }
          }

          if (matches.length > 0) {
            matches.sort((a, b) => a.pos - b.pos || b.score - a.score);
            const chosen =
              matches[0].score >= 0.9
                ? matches.filter((m) => m.score >= 0.9).slice(0, 6)
                : [matches[0]];
            let subIdx = 0;
            for (const ch of chosen) {
              if (usedHashes.has(ch.item.h)) continue;
              usedHashes.add(ch.item.h);
              if (wl.speaker) ch.item.s = wl.speaker;
              else if (wl.raw_speaker) ch.item.sn = wl.raw_speaker;
              if (!ch.item.sc && wl.scene) ch.item.sc = wl.scene;
              wikiOrderByHash.set(ch.item.h, wi * 10 + subIdx++);
              newlyAttributed++;
            }
          }
        }
      }

      // Sort ONLY the `ingame` bucket chronologically:
      //  1. Lines that already had Wiki order stay in their relative Wiki order
      //  2. Newly matched Wiki lines follow their Wiki transcript index
      //  3. Remaining ingame lines follow exact execution order in `data/script/main.txt`!
      const alreadyHadOrder = new Map();
      ingame.forEach((item, idx) => {
        if ((item.s || item.sn) && !wikiOrderByHash.has(item.h)) {
          alreadyHadOrder.set(item.h, idx);
        }
      });

      const beforeOrder = ingame.map((x) => x.h).join(",");
      ingame.sort((a, b) => {
        const aMain = mainOrderMap.get(a.h);
        const bMain = mainOrderMap.get(b.h);
        const aWiki = wikiOrderByHash.get(a.h);
        const bWiki = wikiOrderByHash.get(b.h);
        const aPrev = alreadyHadOrder.get(a.h);
        const bPrev = alreadyHadOrder.get(b.h);

        // If both are newly matched from extra transcripts (e.g. INTRO1, CAT, RIOT1), use Wiki order
        if (aWiki !== undefined && bWiki !== undefined) return aWiki - bWiki;
        // If both were already ordered from Wiki, keep their relative order
        if (aPrev !== undefined && bPrev !== undefined) return aPrev - bPrev;
        // If both exist in main.txt, use exact real game script order!
        if (aMain !== undefined && bMain !== undefined) return aMain - bMain;
        // Otherwise attributed before unattributed
        const aHas = a.s || a.sn ? 0 : 1;
        const bHas = b.s || b.sn ? 0 : 1;
        if (aHas !== bHas) return aHas - bHas;
        return a.o - b.o;
      });
      if (ingame.map((x) => x.h).join(",") !== beforeOrder) {
        reorderedIngame++;
      }

      // Reassemble: Cutscenes (untouched!) -> In-game (chronological!) -> Objectives/Tips/Fails/UI
      const rebuilt = [...cutscenes, ...ingame, ...others];
      rebuilt.forEach((item, idx) => {
        item.o = idx + 1;
      });
      tbl.ordered_entries = rebuilt;
      tbl.wiki_matched = rebuilt.filter((x) => x.s || x.sn).length;
    }
  }

  let totalMatched = 0;
  for (const grp of catalog.groups) {
    for (const tbl of grp.tables) {
      if (tbl.table !== "MAIN") totalMatched += tbl.wiki_matched || 0;
    }
  }
  if (catalog.stats) {
    catalog.stats.wiki_lines_matched = totalMatched;
  }
  catalog.generated_at = new Date().toISOString();

  fs.writeFileSync(CATALOG_PATH, JSON.stringify(catalog), "utf8");
  fs.writeFileSync(DATA_COPY_PATH, JSON.stringify(catalog, null, 2), "utf8");

  console.log("DONE!");
  console.log(`  Cutscenes untouched (100% preserved).`);
  console.log(`  Newly attributed in-game lines: +${newlyAttributed} (total attributed now: ${totalMatched})`);
  console.log(`  Missions with in-game lines reordered by real main.txt / Wiki order: ${reorderedIngame}`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
