//! Parser, serializer, and empirically verified GTA San Andreas voice bank catalog for `data/peds.ide`.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const SA_PED_VOICES_TSV: &str = include_str!("data/sa_ped_voices.tsv");

/// Metadata mapping a `peds.ide` voice constant (`VOICE_*`) to its exact `audio/SFX/*` archive and 1-based bank index.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedVoiceInfo {
    pub voice_name: String,
    pub sfx_archive: String,
    pub bank_1based: u32,
    pub audio_ped_type: String,
    pub category_label: String,
}

/// One pedestrian entry inside the `peds ... end` block of `data/peds.ide`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedIdeEntry {
    pub id: u32,
    pub model_name: String,
    pub txd_name: String,
    pub default_ped_type: String,
    pub behavior: String,
    pub anim_group: String,
    /// Hex bitmask controlling which vehicle classes this pedestrian can drive / spawn on foot (`0x1FFF` = all).
    pub cars_can_drive_mask: u32,
    /// Ped flags (`1` = buys drugs, `0` = default).
    pub flags: u32,
    pub anim_file: String,
    /// First preferred radio station ID (`0..11`).
    pub radio1: i32,
    /// Second preferred radio station ID (`0..11`).
    pub radio2: i32,
    /// Voice archive category (`PED_TYPE_GEN`, `PED_TYPE_GANG`, `PED_TYPE_EMG`, `PED_TYPE_GFD`, `PED_TYPE_PLAYER`, `PED_TYPE_SPC`).
    pub audio_ped_type: String,
    /// First voice in random selection range (e.g. `VOICE_EMG_LAPD1`).
    pub voice1: String,
    /// Last voice in random selection range (e.g. `VOICE_EMG_LAPD8`).
    pub voice2: String,
    /// Comment lines that appeared immediately before this entry inside the `peds` section.
    #[serde(default)]
    pub comments_before: Vec<String>,
    /// Optional trailing `# ...` inline comment.
    #[serde(default)]
    pub inline_comment: Option<String>,
}

/// Parsed representation of `data/peds.ide`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedIdeFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub trailing_lines: Vec<String>,
    pub entries: Vec<PedIdeEntry>,
}

struct VoiceCatalogCache {
    voices: Vec<PedVoiceInfo>,
    by_name: HashMap<String, usize>,
    by_archive_bank: HashMap<(String, u32), usize>,
}

static VOICE_CATALOG: OnceLock<VoiceCatalogCache> = OnceLock::new();

fn category_label_for(audio_ped_type: &str) -> &'static str {
    match audio_ped_type {
        "PED_TYPE_GEN" => "Civil / Geral",
        "PED_TYPE_GANG" => "Gangue",
        "PED_TYPE_EMG" => "Polícia / Emergência",
        "PED_TYPE_GFD" => "Namoradas / Lojistas",
        "PED_TYPE_PLAYER" => "Protagonista (CJ)",
        "PAIN" => "Dor / Dano",
        _ => "Especial",
    }
}

fn voice_cache() -> &'static VoiceCatalogCache {
    VOICE_CATALOG.get_or_init(|| {
        let mut voices = Vec::with_capacity(350);
        let mut by_name = HashMap::with_capacity(350);
        let mut by_archive_bank = HashMap::with_capacity(350);

        for (line_idx, line) in SA_PED_VOICES_TSV.lines().enumerate() {
            let trimmed = line.trim();
            if line_idx == 0 || trimmed.is_empty() {
                continue;
            }
            let mut cols = trimmed.split('\t');
            let Some(voice_name) = cols.next() else {
                continue;
            };
            let Some(sfx_archive) = cols.next() else {
                continue;
            };
            let Some(bank_str) = cols.next() else {
                continue;
            };
            let Some(audio_ped_type) = cols.next() else {
                continue;
            };
            let Ok(bank_1based) = bank_str.parse::<u32>() else {
                continue;
            };

            let idx = voices.len();
            let info = PedVoiceInfo {
                voice_name: voice_name.to_string(),
                sfx_archive: sfx_archive.to_string(),
                bank_1based,
                audio_ped_type: audio_ped_type.to_string(),
                category_label: category_label_for(audio_ped_type).to_string(),
            };
            by_name.insert(voice_name.to_ascii_uppercase(), idx);
            by_archive_bank.insert((sfx_archive.to_ascii_uppercase(), bank_1based), idx);
            voices.push(info);
        }

        VoiceCatalogCache {
            voices,
            by_name,
            by_archive_bank,
        }
    })
}

/// Return all embedded GTA San Andreas pedestrian/speech voices (`VOICE_*` -> SFX archive & 1-based bank).
pub fn ped_voice_catalog() -> &'static [PedVoiceInfo] {
    &voice_cache().voices
}

/// Look up a `VOICE_*` identifier (case-insensitive) to find its exact SFX archive and 1-based bank index.
pub fn lookup_ped_voice(voice_name: &str) -> Option<&'static PedVoiceInfo> {
    let key = voice_name.trim().to_ascii_uppercase();
    let cache = voice_cache();
    cache.by_name.get(&key).map(|&idx| &cache.voices[idx])
}

/// Reverse lookup: given an SFX archive (`SPC_EA`, `SPC_FA`, `SPC_GA`, `SPC_NA`, `SPC_PA`, `PAIN_A`) and 1-based bank index,
/// return the exact Rockstar voice identifier (`VOICE_*`).
pub fn lookup_voice_by_sfx_bank(archive_name: &str, bank_1based: u32) -> Option<&'static PedVoiceInfo> {
    let key = (archive_name.trim().to_ascii_uppercase(), bank_1based);
    let cache = voice_cache();
    cache.by_archive_bank.get(&key).map(|&idx| &cache.voices[idx])
}

fn split_code_and_comment(line: &str) -> (&str, Option<String>) {
    if let Some(pos) = line.find('#') {
        let code = &line[..pos];
        let comment = line[pos..].trim().to_string();
        (code, Some(comment))
    } else {
        (line, None)
    }
}

fn tokenize_ped_line(code: &str) -> Vec<&str> {
    code.split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|tok| !tok.is_empty())
        .collect()
}

fn parse_hex_mask(raw: &str) -> u32 {
    let clean = raw
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    u32::from_str_radix(clean, 16).unwrap_or(0)
}

/// Parse `data/peds.ide` text into structured entries while preserving header/inline comments.
pub fn parse_peds_ide(
    raw: &str,
    file_path: String,
    modloader_path: Option<String>,
    loaded_from_modloader: bool,
) -> PedIdeFile {
    let mut header_comments = Vec::new();
    let mut trailing_lines = Vec::new();
    let mut entries = Vec::new();

    let mut in_peds_section = false;
    let mut after_peds_section = false;
    let mut pending_comments: Vec<String> = Vec::new();

    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();

        if !in_peds_section && !after_peds_section {
            if trimmed.eq_ignore_ascii_case("peds") {
                in_peds_section = true;
                continue;
            }
            header_comments.push(line.to_string());
            continue;
        }

        if after_peds_section {
            trailing_lines.push(line.to_string());
            continue;
        }

        // Inside `peds ... end`
        if trimmed.eq_ignore_ascii_case("end") {
            if !pending_comments.is_empty() {
                trailing_lines.extend(pending_comments.drain(..));
            }
            in_peds_section = false;
            after_peds_section = true;
            continue;
        }

        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            pending_comments.push(line.to_string());
            continue;
        }

        let (code, inline_comment) = split_code_and_comment(trimmed);
        let tokens = tokenize_ped_line(code);
        if tokens.len() < 7 {
            // Preserve unparseable lines as comments so nothing is silently lost
            pending_comments.push(line.to_string());
            continue;
        }

        let Ok(id) = tokens[0].parse::<u32>() else {
            pending_comments.push(line.to_string());
            continue;
        };

        let model_name = tokens[1].to_string();
        let txd_name = tokens[2].to_string();
        let default_ped_type = tokens[3].to_string();
        let behavior = tokens[4].to_string();
        let anim_group = tokens[5].to_string();
        let cars_can_drive_mask = parse_hex_mask(tokens[6]);
        let flags = tokens
            .get(7)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let anim_file = tokens.get(8).copied().unwrap_or("null").to_string();
        let radio1 = tokens
            .get(9)
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);
        let radio2 = tokens
            .get(10)
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);
        let audio_ped_type = tokens
            .get(11)
            .copied()
            .unwrap_or("PED_TYPE_GEN")
            .to_string();
        let voice1 = tokens
            .get(12)
            .copied()
            .unwrap_or("VOICE_GEN_NOVOICE")
            .to_string();
        let voice2 = tokens
            .get(13)
            .copied()
            .unwrap_or(voice1.as_str())
            .to_string();

        entries.push(PedIdeEntry {
            id,
            model_name,
            txd_name,
            default_ped_type,
            behavior,
            anim_group,
            cars_can_drive_mask,
            flags,
            anim_file,
            radio1,
            radio2,
            audio_ped_type,
            voice1,
            voice2,
            comments_before: std::mem::take(&mut pending_comments),
            inline_comment,
        });
    }

    PedIdeFile {
        file_path,
        modloader_path,
        loaded_from_modloader,
        header_comments,
        trailing_lines,
        entries,
    }
}

/// Serialize `PedIdeFile` back into clean GTA San Andreas `data/peds.ide` text (`\r\n` endings).
pub fn serialize_peds_ide(file: &PedIdeFile) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(file.entries.len() + 32);

    for h in &file.header_comments {
        lines.push(h.clone());
    }
    lines.push("peds".to_string());

    for entry in &file.entries {
        for c in &entry.comments_before {
            lines.push(c.clone());
        }
        let mask_hex = if entry.cars_can_drive_mask == 0 {
            "0".to_string()
        } else {
            format!("{:X}", entry.cars_can_drive_mask)
        };
        let mut row = format!(
            "{}, {}, {}, {}, {}, {}, {},{},{},{},{}, {}, {}, {}",
            entry.id,
            entry.model_name.trim(),
            entry.txd_name.trim(),
            entry.default_ped_type.trim(),
            entry.behavior.trim(),
            entry.anim_group.trim(),
            mask_hex,
            entry.flags,
            entry.anim_file.trim(),
            entry.radio1,
            entry.radio2,
            entry.audio_ped_type.trim(),
            entry.voice1.trim(),
            entry.voice2.trim(),
        );
        if let Some(comment) = &entry.inline_comment {
            let trimmed = comment.trim();
            if !trimmed.is_empty() {
                row.push(' ');
                row.push_str(trimmed);
            }
        }
        lines.push(row);
    }

    lines.push("end".to_string());
    for t in &file.trailing_lines {
        lines.push(t.clone());
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_catalog_has_all_348_verified_banks() {
        let cat = ped_voice_catalog();
        assert_eq!(cat.len(), 348);

        let lapd1 = lookup_ped_voice("VOICE_EMG_LAPD1").expect("VOICE_EMG_LAPD1 must exist");
        assert_eq!(lapd1.sfx_archive, "SPC_EA");
        assert_eq!(lapd1.audio_ped_type, "PED_TYPE_EMG");

        let novoice = lookup_ped_voice("VOICE_GEN_NOVOICE").expect("VOICE_GEN_NOVOICE must exist");
        assert_eq!(novoice.sfx_archive, "SPC_GA");
        assert_eq!(novoice.bank_1based, 79);

        let rev = lookup_voice_by_sfx_bank("SPC_GA", 78).expect("SPC_GA bank 78");
        assert_eq!(rev.voice_name, "VOICE_GEN_MALE01");

        let ballas1 = lookup_ped_voice("VOICE_GNG_BALLAS1").expect("VOICE_GNG_BALLAS1");
        assert_eq!(ballas1.sfx_archive, "SPC_NA");
        assert_eq!(ballas1.bank_1based, 1);
    }

    #[test]
    fn parses_vanilla_missing_comma_quirk_and_roundtrips() {
        let sample = "\
# header comment
peds
0, player, player, PLAYER1, STAT_PLAYER, player, 1FFF, 0, null, 9,9, PED_TYPE_PLAYER, VOICE_PLY_CR, VOICE_PLY_CR
# missing comma between radio2 and PED_TYPE_GEN (vanilla line 88)
50, BMYMOUN, BMYMOUN, CIVMALE, STAT_SENSIBLE_GUY, man, 1983,1,man,2,0 PED_TYPE_GEN, VOICE_GEN_BMYMOUN, VOICE_GEN_BMYMOUN
280, lapd1, lapd1, COP, STAT_COP, man, 1FFF, 0, null, 9,9, PED_TYPE_EMG, VOICE_EMG_LAPD1, VOICE_EMG_LAPD8
end
";
        let parsed = parse_peds_ide(sample, "peds.ide".into(), None, false);
        assert_eq!(parsed.entries.len(), 3);
        assert_eq!(parsed.entries[0].id, 0);
        assert_eq!(parsed.entries[0].cars_can_drive_mask, 0x1FFF);
        assert_eq!(parsed.entries[1].id, 50);
        assert_eq!(parsed.entries[1].model_name, "BMYMOUN");
        assert_eq!(parsed.entries[1].radio1, 2);
        assert_eq!(parsed.entries[1].radio2, 0);
        assert_eq!(parsed.entries[1].audio_ped_type, "PED_TYPE_GEN");
        assert_eq!(parsed.entries[1].voice1, "VOICE_GEN_BMYMOUN");
        assert_eq!(parsed.entries[2].voice1, "VOICE_EMG_LAPD1");
        assert_eq!(parsed.entries[2].voice2, "VOICE_EMG_LAPD8");

        let serialized = serialize_peds_ide(&parsed);
        let reparsed = parse_peds_ide(&serialized, "peds.ide".into(), None, false);
        assert_eq!(reparsed.entries.len(), 3);
        assert_eq!(reparsed.entries[1].audio_ped_type, "PED_TYPE_GEN");
        assert_eq!(reparsed.entries[1].cars_can_drive_mask, 0x1983);
        assert_eq!(reparsed.entries[1].flags, 1);
    }
}
