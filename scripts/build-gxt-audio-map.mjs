#!/usr/bin/env node
/**
 * Gera `src/data/gxtAudioMap.json` com o mapeamento 100% oficial entre hashes CRC32 de legendas GXT
 * e seus áudios reais do GTA San Andreas:
 *   1. Diálogos In-Game -> `audio/SFX/SCRIPT` (bank 1-based, sound 1-based) extraídos de `data/script/main.txt`
 *   2. Cutscenes -> `audio/streams/CUTSCENE` (track 1-based, start_ms, duration_ms) extraídos de `gta_sa.exe` + `anim/cuts.img`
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

const OUT_PATH = path.join(ROOT, "src", "data", "gxtAudioMap.json");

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

// ---------------------------------------------------------------------------
// 1. Extract the EXACT official Cutscene -> TrakLkup table from gta_sa.exe + TrakLkup.dat
// ---------------------------------------------------------------------------
function extractCutsceneTrackTable(exePath, gtaRoot) {
  // Find the first global TrakLkup index belonging to stream "CUTSCENE"
  const strmPaks = fs.readFileSync(path.join(gtaRoot, "audio", "CONFIG", "StrmPaks.dat"));
  const spaks = [];
  for (let i = 0; i < strmPaks.length; i += 16) {
    const s = strmPaks.subarray(i, i + 16);
    const nul = s.indexOf(0);
    spaks.push(s.subarray(0, nul === -1 ? 16 : nul).toString("ascii"));
  }
  const cutPakIdx = spaks.indexOf("CUTSCENE");
  const trakLkup = fs.readFileSync(path.join(gtaRoot, "audio", "CONFIG", "TrakLkup.dat"));
  let firstCutGlobalIdx = -1;
  let cutTrackCount = 0;
  for (let i = 0; i < trakLkup.length; i += 12) {
    if (trakLkup[i] === cutPakIdx) {
      if (firstCutGlobalIdx === -1) firstCutGlobalIdx = i / 12;
      cutTrackCount++;
    }
  }
  if (firstCutGlobalIdx === -1) {
    throw new Error("Stream CUTSCENE não encontrado em TrakLkup.dat");
  }

  // Parse PE sections of gta_sa.exe to resolve pointer table of { const char* name; uint32 trakId }
  const exe = fs.readFileSync(exePath);
  const peOff = exe.readUInt32LE(0x3c);
  const numSec = exe.readUInt16LE(peOff + 6);
  const optSize = exe.readUInt16LE(peOff + 20);
  const imageBase = exe.readUInt32LE(peOff + 24 + 28);
  const secStart = peOff + 24 + optSize;
  const secs = [];
  for (let i = 0; i < numSec; i++) {
    const o = secStart + i * 40;
    secs.push({
      vaddr: exe.readUInt32LE(o + 12),
      rsize: exe.readUInt32LE(o + 16),
      rptr: exe.readUInt32LE(o + 20),
    });
  }
  const offToVa = (off) => {
    for (const s of secs) {
      if (off >= s.rptr && off < s.rptr + s.rsize) return imageBase + s.vaddr + (off - s.rptr);
    }
    return -1;
  };
  const vaToOff = (va) => {
    const rva = va - imageBase;
    for (const s of secs) {
      if (rva >= s.vaddr && rva < s.vaddr + s.rsize) return s.rptr + (rva - s.vaddr);
    }
    return -1;
  };

  const bcesar2Off = exe.indexOf(Buffer.from("BCESAR2\0"));
  if (bcesar2Off === -1) throw new Error("BCESAR2 não encontrado em gta_sa.exe");
  const bcesar2Va = offToVa(bcesar2Off);
  const needle = Buffer.alloc(4);
  needle.writeUInt32LE(bcesar2Va >>> 0, 0);
  const tableOff = exe.indexOf(needle);
  if (tableOff === -1) throw new Error("Tabela de ponteiros de cutscene não encontrada em gta_sa.exe");

  const names = [];
  const trackMap = new Map(); // UPPERCASE_NAME -> track_1based (within CUTSCENE stream)
  for (let k = 0; k < 200; k++) {
    const va = exe.readUInt32LE(tableOff + k * 8);
    const globalTrackId = exe.readUInt32LE(tableOff + k * 8 + 4);
    const so = vaToOff(va);
    if (so <= 0 || so >= exe.length) break;
    let e = so;
    while (e < exe.length && exe[e] !== 0 && e - so < 16) e++;
    const name = exe.subarray(so, e).toString("ascii");
    if (!/^[A-Za-z0-9_]{3,10}$/.test(name)) break;
    const track1 = globalTrackId - firstCutGlobalIdx + 1;
    if (track1 >= 1 && track1 <= cutTrackCount) {
      trackMap.set(name.toUpperCase(), track1);
      names.push(`${name}=#${track1}`);
    }
  }
  return { names, trackMap };
}

// ---------------------------------------------------------------------------
// 2. Parse all .cut files in anim/cuts.img for exact (GXT_KEY -> start_ms, dur_ms)
// ---------------------------------------------------------------------------
function extractCutsceneTimings(cutsImgPath, trackMap) {
  const buf = fs.readFileSync(cutsImgPath);
  const count = buf.readUInt32LE(4);
  const entries = new Map(); // hash_u32 -> { t: "cut", tr, cn, ms, dur }
  let matchedCuts = 0;
  let unmatchedCuts = [];

  for (let i = 0; i < count; i++) {
    const off = 8 + i * 32;
    const startSec = buf.readUInt32LE(off);
    const sizeSec = buf.readUInt16LE(off + 4);
    const rawName = buf.subarray(off + 8, off + 32);
    const nul = rawName.indexOf(0);
    const name = rawName.subarray(0, nul === -1 ? 24 : nul).toString("ascii");
    if (!name.toLowerCase().endsWith(".cut")) continue;

    const stem = name.slice(0, -4).toUpperCase();
    const track1 = trackMap.get(stem);
    const txt = buf
      .subarray(startSec * 2048, (startSec + sizeSec) * 2048)
      .toString("latin1");
    const m = txt.match(/\btext\r?\n([\s\S]*?)\r?\nend\b/);
    if (!m) continue;

    if (!track1) {
      unmatchedCuts.push(stem);
      continue;
    }
    matchedCuts++;

    const lines = m[1].split(/\r?\n/);
    for (const rawLine of lines) {
      const lm = rawLine.trim().match(/^(\d+)\s*,\s*(\d+)\s*,\s*([A-Za-z0-9_]+)/);
      if (!lm) continue;
      const ms = parseInt(lm[1], 10);
      const dur = parseInt(lm[2], 10);
      const key = lm[3].toUpperCase();
      const h = gtaSaHash(key);
      entries.set(h, {
        t: "cut",
        tr: track1,
        cn: stem,
        ms,
        dur,
      });
    }
  }
  return { entries, matchedCuts, unmatchedCuts };
}

// ---------------------------------------------------------------------------
// 3. Parse data/script/main.txt for all In-Game SFX/SCRIPT audio mappings
// ---------------------------------------------------------------------------
function extractScriptSfxMappings(mainTxtPath, scriptBankSizes) {
  const lines = fs.readFileSync(mainTxtPath, "utf8").split(/\r?\n/);
  const entries = new Map(); // hash_u32 -> { t: "sfx", b: bank_1based, s: sound_1based }

  const record = (key, audioId) => {
    if (audioId < 2000 || audioId > 46000) return;
    const bank0 = Math.floor((audioId - 2000) / 200);
    const sound0 = (audioId - 2000) % 200;
    const maxSounds = scriptBankSizes[bank0];
    if (!maxSounds || sound0 >= maxSounds) return;
    const h = gtaSaHash(key.toUpperCase());
    if (!entries.has(h)) {
      entries.set(h, { t: "sfx", b: bank0 + 1, s: sound0 + 1 });
    }
  };

  let i = 0;
  while (i < lines.length) {
    // Pattern A: consecutive 05A9 string array assignments followed by audio ID assignments
    const m = lines[i].match(/05A9:\s+[^=]+=\s+'([A-Z0-9_]+)'/i);
    if (m) {
      const keys = [m[1].toUpperCase()];
      let j = i + 1;
      while (j < lines.length) {
        const m2 = lines[j].match(/05A9:\s+[^=]+=\s+'([A-Z0-9_]+)'/i);
        if (m2) {
          keys.push(m2[1].toUpperCase());
          j++;
        } else break;
      }
      const ids = [];
      let k = j;
      while (k < Math.min(lines.length, j + keys.length + 8) && ids.length < keys.length) {
        const idm = lines[k].match(/(?:04AF:|0004:|0006:|=)\s*(?:\S+\s*=\s*)?(\d{4,5})\b/);
        if (idm) {
          const val = parseInt(idm[1], 10);
          if (val >= 2000 && val <= 46000) ids.push(val);
        }
        k++;
      }
      if (ids.length === keys.length) {
        for (let x = 0; x < keys.length; x++) {
          record(keys[x], ids[x]);
        }
      }
      i = j;
      continue;
    }

    // Pattern B: 03CF: load_wav <id> as <slot> followed nearby by 00BC: show_text_highpriority GXT '<KEY>'
    const m3 = lines[i].match(/03CF:\s+load_wav\s+(\d{4,5})\b/i);
    if (m3) {
      const val = parseInt(m3[1], 10);
      for (let k = i + 1; k < Math.min(lines.length, i + 20); k++) {
        const mk = lines[k].match(/00BC:.*'([A-Z0-9_]+)'/i);
        if (mk) {
          record(mk[1].toUpperCase(), val);
          break;
        }
      }
    }
    i++;
  }

  return entries;
}

function readScriptBankSizes(gtaRoot) {
  const pakFiles = fs.readFileSync(path.join(gtaRoot, "audio", "CONFIG", "PakFiles.dat"));
  const paks = [];
  for (let i = 0; i < pakFiles.length; i += 52) {
    const s = pakFiles.subarray(i, i + 52);
    const nul = s.indexOf(0);
    paks.push(s.subarray(0, nul === -1 ? 52 : nul).toString("ascii"));
  }
  const scriptPakIdx = paks.indexOf("SCRIPT");
  const bankLkup = fs.readFileSync(path.join(gtaRoot, "audio", "CONFIG", "BankLkup.dat"));
  const offsets = [];
  for (let i = 0; i < bankLkup.length; i += 12) {
    if (bankLkup[i] === scriptPakIdx) {
      offsets.push(bankLkup.readUInt32LE(i + 4));
    }
  }
  const fd = fs.openSync(path.join(gtaRoot, "audio", "SFX", "SCRIPT"), "r");
  const hdr = Buffer.alloc(4);
  const sizes = offsets.map((off) => {
    fs.readSync(fd, hdr, 0, 4, off);
    return hdr.readUInt16LE(0);
  });
  fs.closeSync(fd);
  return sizes;
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------
const { names: csNames, trackMap } = extractCutsceneTrackTable(
  path.join(GTA_ROOT, "gta_sa.exe"),
  GTA_ROOT
);
console.log(`Cutscene tracks extracted from gta_sa.exe: ${csNames.length}`);
console.log(`  First 5: ${csNames.slice(0, 5).join(", ")}`);
console.log(`  Last 5:  ${csNames.slice(-5).join(", ")}`);

const { entries: cutEntries, matchedCuts, unmatchedCuts } = extractCutsceneTimings(
  path.join(GTA_ROOT, "anim", "cuts.img"),
  trackMap
);
console.log(`Matched .cut files: ${matchedCuts} (unmatched: ${unmatchedCuts.length}: ${unmatchedCuts.join(", ")})`);
console.log(`Cutscene subtitle audio timings: ${cutEntries.size}`);

const scriptBankSizes = readScriptBankSizes(GTA_ROOT);
const sfxEntries = extractScriptSfxMappings(
  path.join(GTA_ROOT, "data", "script", "main.txt"),
  scriptBankSizes
);
console.log(`In-game SFX/SCRIPT subtitle mappings (validated against real SCRIPT banks): ${sfxEntries.size}`);

// Merge into one compact hash-indexed map (Cutscenes + In-Game SFX)
const byHash = {};
for (const [h, v] of sfxEntries.entries()) {
  byHash[String(h)] = v;
}
for (const [h, v] of cutEntries.entries()) {
  byHash[String(h)] = v;
}

const out = {
  version: 1,
  stats: {
    cutscene_tracks: csNames.length,
    cutscene_lines: cutEntries.size,
    sfx_lines: sfxEntries.size,
    total_mapped: Object.keys(byHash).length,
  },
  by_hash: byHash,
};

fs.writeFileSync(OUT_PATH, JSON.stringify(out), "utf8");
console.log(
  `Saved ${OUT_PATH} (${(fs.statSync(OUT_PATH).size / 1024).toFixed(1)} KB, total ${out.stats.total_mapped} mapped voice lines!)`
);
