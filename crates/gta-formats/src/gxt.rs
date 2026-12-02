use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// GTA SA uses standard IEEE CRC32 without final XOR (`JAMCRC`) over ASCII uppercase key bytes.
pub fn gta_sa_gxt_hash(key: &str) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for b in key.bytes() {
        let up = b.to_ascii_uppercase();
        crc ^= up as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

static KNOWN_KEYS_MAP: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();

/// Lookup human-readable key name from bundled San Andreas key registry (`keys_sa.lst`).
pub fn get_known_key_name(hash: u32) -> Option<&'static str> {
    let map = KNOWN_KEYS_MAP.get_or_init(|| {
        let text = include_str!("../data/sa_offline/keys_sa.lst");
        let mut m = HashMap::with_capacity(9000);
        for line in text.lines() {
            let k = line.trim();
            if !k.is_empty() {
                m.insert(gta_sa_gxt_hash(k), k);
            }
        }
        m
    });
    map.get(&hash).copied()
}

/// Decode single byte from GTA San Andreas font table into UTF-8 character.
pub fn decode_gta_sa_char(byte: u8) -> char {
    match byte {
        0x80 => 'À',
        0x81 => 'Á',
        0x82 => 'Â',
        0x83 => 'Ä',
        0x84 => 'Å',
        0x85 => 'Ç',
        0x86 => 'È',
        0x87 => 'É',
        0x88 => 'È',
        0x89 => 'É',
        0x8A => 'Ì',
        0x8B => 'Í',
        0x8C => 'Ì',
        0x8D => 'Í',
        0x8E => 'Ò',
        0x8F => 'Ó',
        0x90 => 'Ù',
        0x91 => 'Ö',
        0x92 => 'Ù',
        0x93 => 'Ú',
        0x94 => 'Ô',
        0x95 => 'Ü',
        0x96 => 'ß',
        0x97 => 'à',
        0x98 => 'á',
        0x99 => 'â',
        0x9A => 'ä',
        0x9B => 'â',
        0x9C => 'ç',
        0x9D => 'è',
        0x9E => 'é',
        0x9F => 'ê',
        0xA0 => 'ê',
        0xA1 => 'ì',
        0xA2 => 'í',
        0xA3 => 'î',
        0xA4 => 'ï',
        0xA5 => 'ò',
        0xA6 => 'ó',
        0xA7 => 'ô',
        0xA8 => 'ö',
        0xA9 => 'ù',
        0xAA => 'ú',
        0xAB => 'û',
        0xAC => 'ü',
        0xAD => 'Ñ',
        0xAE => 'ñ',
        0xAF => '¿',
        0xB0 => '¡',
        0xC3 => 'Ã',
        0xD5 => 'Õ',
        0xE3 => 'ã',
        0xF5 => 'õ',
        b if b >= 32 && b <= 126 => b as char,
        _ => byte as char,
    }
}

/// Encode Unicode character into GTA San Andreas font table byte.
pub fn encode_gta_sa_char(c: char) -> u8 {
    match c {
        'À' => 0x80,
        'Á' => 0x81,
        'Â' => 0x82,
        'Ä' => 0x83,
        'Å' => 0x84,
        'Ç' => 0x85,
        'È' => 0x86,
        'É' => 0x87,
        'Ì' => 0x8A,
        'Í' => 0x8B,
        'Ò' => 0x8E,
        'Ó' => 0x8F,
        'Ö' => 0x91,
        'Ù' => 0x92,
        'Ú' => 0x93,
        'Ô' => 0x94,
        'Ü' => 0x95,
        'ß' => 0x96,
        'à' => 0x97,
        'á' => 0x98,
        'â' => 0x99,
        'ä' => 0x9A,
        'ç' => 0x9C,
        'è' => 0x9D,
        'é' => 0x9E,
        'ê' => 0x9F,
        'ë' => 0x9F,
        'ì' => 0xA1,
        'í' => 0xA2,
        'î' => 0xA3,
        'ï' => 0xA4,
        'ò' => 0xA5,
        'ó' => 0xA6,
        'ô' => 0xA7,
        'ö' => 0xA8,
        'ù' => 0xA9,
        'ú' => 0xAA,
        'û' => 0xAB,
        'ü' => 0xAC,
        'Ñ' => 0xAD,
        'ñ' => 0xAE,
        '¿' => 0xAF,
        '¡' => 0xB0,
        // Portuguese specific ã, õ, Ã, Õ
        'Ã' => 0xC3,
        'Õ' => 0xD5,
        'ã' => 0xE3,
        'õ' => 0xF5,
        // Standard Latin-1 / ASCII pass-through
        c if (c as u32) <= 127 => c as u8,
        _ => b'?',
    }
}

/// Decodes raw string bytes from GXT TDAT block into UTF-8.
pub fn decode_gta_sa_string(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b == 0 {
            break;
        }
        out.push(decode_gta_sa_char(b));
    }
    out
}

/// Encodes UTF-8 string into GXT TDAT raw byte sequence.
pub fn encode_gta_sa_string(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + 1);
    for c in s.chars() {
        out.push(encode_gta_sa_char(c));
    }
    out.push(0); // Null terminator
    out
}

/// An individual subtitle / text string entry in a GXT table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GxtEntry {
    /// Human-readable key name if known (e.g. "INFERNU", "CJ_1", "CAR_MOD")
    pub key_name: Option<String>,
    /// CRC32 / JAMCRC hash used by the game engine
    pub hash: u32,
    /// Decoded UTF-8 string value (including control tokens like `~w~`, `~r~`, `~h~`, `~1~`, `~k~~PED_FIREWEAPON~`)
    pub value: String,
}

/// A named string table inside a GXT file (`MAIN`, `SWEET`, `RYDER`, `CASINO1`, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GxtNamedTable {
    pub name: String,
    pub entries: Vec<GxtEntry>,
}

/// Complete in-memory representation of a GTA San Andreas `.gxt` subtitle / text file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GxtFile {
    pub version: u16,
    pub char_bits: u16,
    pub tables: Vec<GxtNamedTable>,
}

impl Default for GxtFile {
    fn default() -> Self {
        Self {
            version: 4,
            char_bits: 8,
            tables: vec![GxtNamedTable {
                name: "MAIN".to_string(),
                entries: Vec::new(),
            }],
        }
    }
}

impl GxtFile {
    /// Parse `.gxt` binary file from disk.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Falha ao ler arquivo GXT {}: {e}", path.display()))?;
        Self::from_bytes(&bytes)
    }

    /// Parse `.gxt` binary bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 {
            return Err("Arquivo GXT corrompido ou muito pequeno (< 12 bytes)".into());
        }

        let ver = u16::from_le_bytes([bytes[0], bytes[1]]);
        let char_bits = u16::from_le_bytes([bytes[2], bytes[3]]);

        if ver != 4 || (char_bits != 8 && char_bits != 16) || bytes.get(4..8) != Some(b"TABL") {
            return Err("Cabeçalho GXT inválido (esperado Versão 4, 8/16 bits, bloco TABL)".into());
        }

        let is_utf16 = char_bits == 16;
        let tabl_size =
            u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let tabl_end = (12 + tabl_size).min(bytes.len());

        let mut table_headers = Vec::new();
        let mut pos = 12usize;
        while pos + 12 <= tabl_end {
            let name_raw = &bytes[pos..pos + 8];
            let nul = name_raw.iter().position(|&b| b == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&name_raw[..nul]).trim().to_string();

            let offset = u32::from_le_bytes([
                bytes[pos + 8],
                bytes[pos + 9],
                bytes[pos + 10],
                bytes[pos + 11],
            ]) as usize;

            table_headers.push((name, offset));
            pos += 12;
        }

        let mut tables = Vec::with_capacity(table_headers.len());
        for (tbl_name, offset) in table_headers {
            if offset >= bytes.len() {
                continue;
            }

            let tkey_pos = if bytes.get(offset..offset + 4) == Some(b"TKEY") {
                offset
            } else if bytes.get(offset + 8..offset + 12) == Some(b"TKEY") {
                offset + 8
            } else {
                continue;
            };

            if tkey_pos + 8 > bytes.len() {
                continue;
            }

            let tkey_size = u32::from_le_bytes([
                bytes[tkey_pos + 4],
                bytes[tkey_pos + 5],
                bytes[tkey_pos + 6],
                bytes[tkey_pos + 7],
            ]) as usize;

            let tkey_start = tkey_pos + 8;
            let tkey_end = (tkey_start + tkey_size).min(bytes.len());
            let tdat_pos = tkey_end;

            if bytes.get(tdat_pos..tdat_pos + 4) != Some(b"TDAT") || tdat_pos + 8 > bytes.len() {
                continue;
            }

            let tdat_size = u32::from_le_bytes([
                bytes[tdat_pos + 4],
                bytes[tdat_pos + 5],
                bytes[tdat_pos + 6],
                bytes[tdat_pos + 7],
            ]) as usize;

            let tdat_start = tdat_pos + 8;
            let tdat_end = (tdat_start + tdat_size).min(bytes.len());
            let tdat = &bytes[tdat_start..tdat_end];

            let mut entries = Vec::with_capacity(tkey_size / 8);
            let mut p = tkey_start;
            while p + 8 <= tkey_end {
                let str_off =
                    u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]])
                        as usize;
                let hash = u32::from_le_bytes([
                    bytes[p + 4],
                    bytes[p + 5],
                    bytes[p + 6],
                    bytes[p + 7],
                ]);
                p += 8;

                if str_off >= tdat.len() {
                    continue;
                }

                let value = if is_utf16 {
                    read_utf16_cstr(&tdat[str_off..])
                } else {
                    let nul = tdat[str_off..]
                        .iter()
                        .position(|&b| b == 0)
                        .unwrap_or(tdat.len() - str_off);
                    decode_gta_sa_string(&tdat[str_off..str_off + nul])
                };

                let key_name = get_known_key_name(hash).map(|s| s.to_string());

                entries.push(GxtEntry {
                    key_name,
                    hash,
                    value,
                });
            }

            tables.push(GxtNamedTable {
                name: tbl_name,
                entries,
            });
        }

        Ok(GxtFile {
            version: ver,
            char_bits,
            tables,
        })
    }

    /// Serialize GXT data into valid GTA San Andreas binary bytes.
    ///
    /// Generates:
    /// - 4 bytes: `version = 4` (u16 LE), `char_bits = 8` (u16 LE)
    /// - 8 bytes: `b"TABL"`, `tabl_size = (tables.len() * 12) as u32`
    /// - `tables.len() * 12` bytes: `table_name` (8 bytes) + `table_offset` (4 bytes LE)
    /// - For each table:
    ///   - If non-`MAIN`: `table_name` (8 bytes)
    ///   - `b"TKEY"` + 4 bytes `tkey_size` + sorted 8-byte key entries (`str_off`, `hash`)
    ///   - `b"TDAT"` + 4 bytes `tdat_size` + encoded string bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut tables_data = Vec::with_capacity(self.tables.len());
        let mut total_tables_data_len = 0usize;

        for table in &self.tables {
            let is_main = table.name.eq_ignore_ascii_case("MAIN");

            // Sort entries ascending by hash (game engine requirement for binary search!)
            let mut sorted_entries = table.entries.clone();
            sorted_entries.sort_by_key(|e| e.hash);

            let mut tdat = Vec::new();
            let mut tkey = Vec::with_capacity(sorted_entries.len() * 8);

            for entry in &sorted_entries {
                let str_off = tdat.len() as u32;
                tkey.extend_from_slice(&str_off.to_le_bytes());
                tkey.extend_from_slice(&entry.hash.to_le_bytes());

                let encoded_bytes = encode_gta_sa_string(&entry.value);
                tdat.extend_from_slice(&encoded_bytes);
            }

            // Calculate total table block size
            let prefix_len = if is_main { 0 } else { 8 };
            let tkey_block_len = 8 + tkey.len();
            let tdat_block_len = 8 + tdat.len();
            let table_total_len = prefix_len + tkey_block_len + tdat_block_len;

            tables_data.push((is_main, table.name.clone(), tkey, tdat, table_total_len));
            total_tables_data_len += table_total_len;
        }

        let tabl_entries_count = self.tables.len();
        let tabl_size = (tabl_entries_count * 12) as u32;
        let header_size = 12 + (tabl_size as usize);

        let mut out = Vec::with_capacity(header_size + total_tables_data_len);

        // Header
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&self.char_bits.to_le_bytes());
        out.extend_from_slice(b"TABL");
        out.extend_from_slice(&tabl_size.to_le_bytes());

        // TABL Directory
        let mut cur_offset = header_size as u32;
        for (_is_main, ref name, _, _, total_len) in &tables_data {
            let mut name_buf = [0u8; 8];
            let name_bytes = name.as_bytes();
            let copy_len = name_bytes.len().min(7);
            name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);

            out.extend_from_slice(&name_buf);
            out.extend_from_slice(&cur_offset.to_le_bytes());
            cur_offset += *total_len as u32;
        }

        // Table Blocks
        for (is_main, ref name, ref tkey, ref tdat, _) in tables_data {
            if !is_main {
                let mut name_buf = [0u8; 8];
                let name_bytes = name.as_bytes();
                let copy_len = name_bytes.len().min(7);
                name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
                out.extend_from_slice(&name_buf);
            }

            // TKEY block
            out.extend_from_slice(b"TKEY");
            out.extend_from_slice(&(tkey.len() as u32).to_le_bytes());
            out.extend_from_slice(&tkey);

            // TDAT block
            out.extend_from_slice(b"TDAT");
            out.extend_from_slice(&(tdat.len() as u32).to_le_bytes());
            out.extend_from_slice(&tdat);
        }

        out
    }

    /// Save `.gxt` file to disk.
    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let bytes = self.to_bytes();
        std::fs::write(path, bytes)
            .map_err(|e| format!("Falha ao salvar GXT em {}: {e}", path.display()))
    }

    /// Total count of string entries across all tables.
    pub fn total_entries_count(&self) -> usize {
        self.tables.iter().map(|t| t.entries.len()).sum()
    }

    /// Find an entry by key name or hex hash in a given table (or all tables if None).
    pub fn find_entry(&self, table_name: Option<&str>, key_or_hash: &str) -> Option<&GxtEntry> {
        let search_hash = if let Some(hex_str) = key_or_hash.strip_prefix("0x").or_else(|| key_or_hash.strip_prefix("0X")) {
            u32::from_str_radix(hex_str, 16).ok()
        } else {
            Some(gta_sa_gxt_hash(key_or_hash))
        };

        let target_hash = search_hash?;
        for t in &self.tables {
            if let Some(tn) = table_name {
                if !t.name.eq_ignore_ascii_case(tn) {
                    continue;
                }
            }
            if let Some(entry) = t.entries.iter().find(|e| e.hash == target_hash) {
                return Some(entry);
            }
        }
        None
    }

    /// Insert or update an entry in a specific table.
    pub fn set_entry(&mut self, table_name: &str, key_name: &str, value: &str) {
        let hash = if let Some(hex_str) = key_name.strip_prefix("0x").or_else(|| key_name.strip_prefix("0X")) {
            u32::from_str_radix(hex_str, 16).unwrap_or_else(|_| gta_sa_gxt_hash(key_name))
        } else {
            gta_sa_gxt_hash(key_name)
        };

        let resolved_name = if key_name.starts_with("0x") || key_name.starts_with("0X") {
            get_known_key_name(hash).map(|s| s.to_string())
        } else {
            Some(key_name.to_ascii_uppercase())
        };

        let table = if let Some(pos) = self.tables.iter().position(|t| t.name.eq_ignore_ascii_case(table_name)) {
            &mut self.tables[pos]
        } else {
            self.tables.push(GxtNamedTable {
                name: table_name.to_ascii_uppercase(),
                entries: Vec::new(),
            });
            self.tables.last_mut().unwrap()
        };

        if let Some(entry) = table.entries.iter_mut().find(|e| e.hash == hash) {
            entry.value = value.to_string();
            if entry.key_name.is_none() && resolved_name.is_some() {
                entry.key_name = resolved_name;
            }
        } else {
            table.entries.push(GxtEntry {
                key_name: resolved_name,
                hash,
                value: value.to_string(),
            });
        }
    }

    /// Remove an entry by key name or hash from a specific table.
    pub fn remove_entry(&mut self, table_name: &str, key_or_hash: &str) -> bool {
        let search_hash = if let Some(hex_str) = key_or_hash.strip_prefix("0x").or_else(|| key_or_hash.strip_prefix("0X")) {
            u32::from_str_radix(hex_str, 16).ok()
        } else {
            Some(gta_sa_gxt_hash(key_or_hash))
        };

        let Some(target_hash) = search_hash else {
            return false;
        };

        if let Some(table) = self.tables.iter_mut().find(|t| t.name.eq_ignore_ascii_case(table_name)) {
            if let Some(pos) = table.entries.iter().position(|e| e.hash == target_hash) {
                table.entries.remove(pos);
                return true;
            }
        }
        false
    }
}

/// Decoded GTA GXT text dictionary supporting GTA SA (CRC32 v2), GTA VC (TABL UTF-16), and GTA III (TKEY UTF-16).
/// Kept for fast read-only offline lookups in `ide.rs`.
#[derive(Debug, Clone, Default)]
pub struct GxtTable {
    by_hash: HashMap<u32, String>,
    by_key: HashMap<String, String>,
}

impl GxtTable {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Failed to read GXT {}: {e}", path.display()))?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 {
            return Err("GXT file too small".into());
        }
        let mut table = Self::default();

        let ver = u16::from_le_bytes([bytes[0], bytes[1]]);
        let char_bits = u16::from_le_bytes([bytes[2], bytes[3]]);

        if ver == 4 && (char_bits == 8 || char_bits == 16) && bytes.get(4..8) == Some(b"TABL") {
            let tabl_size =
                u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let tabl_end = (12 + tabl_size).min(bytes.len());
            let mut pos = 12usize;
            while pos + 12 <= tabl_end {
                let offset = u32::from_le_bytes([
                    bytes[pos + 8],
                    bytes[pos + 9],
                    bytes[pos + 10],
                    bytes[pos + 11],
                ]) as usize;
                pos += 12;
                table.parse_sa_table(bytes, offset, char_bits == 16);
            }
            return Ok(table);
        }

        // GTA Vice City: starts with "TABL" at offset 0 (UTF-16LE strings, 8-byte ASCII keys)
        if bytes.get(0..4) == Some(b"TABL") {
            let tabl_size =
                u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
            let tabl_end = (8 + tabl_size).min(bytes.len());
            let mut pos = 8usize;
            while pos + 12 <= tabl_end {
                let offset = u32::from_le_bytes([
                    bytes[pos + 8],
                    bytes[pos + 9],
                    bytes[pos + 10],
                    bytes[pos + 11],
                ]) as usize;
                pos += 12;
                table.parse_utf16_named_table(bytes, offset);
            }
            return Ok(table);
        }

        // GTA III: starts directly with "TKEY" at offset 0
        if bytes.get(0..4) == Some(b"TKEY") {
            table.parse_utf16_named_table(bytes, 0);
            return Ok(table);
        }

        Err("Unrecognized GXT format header".into())
    }

    fn parse_sa_table(&mut self, bytes: &[u8], offset: usize, is_utf16: bool) {
        let tkey_pos = if bytes.get(offset..offset + 4) == Some(b"TKEY") {
            offset
        } else if bytes.get(offset + 8..offset + 12) == Some(b"TKEY") {
            offset + 8
        } else {
            return;
        };
        if tkey_pos + 8 > bytes.len() {
            return;
        }
        let tkey_size = u32::from_le_bytes([
            bytes[tkey_pos + 4],
            bytes[tkey_pos + 5],
            bytes[tkey_pos + 6],
            bytes[tkey_pos + 7],
        ]) as usize;
        let tkey_start = tkey_pos + 8;
        let tkey_end = (tkey_start + tkey_size).min(bytes.len());
        let tdat_pos = tkey_end;
        if bytes.get(tdat_pos..tdat_pos + 4) != Some(b"TDAT") || tdat_pos + 8 > bytes.len() {
            return;
        }
        let tdat_size = u32::from_le_bytes([
            bytes[tdat_pos + 4],
            bytes[tdat_pos + 5],
            bytes[tdat_pos + 6],
            bytes[tdat_pos + 7],
        ]) as usize;
        let tdat_start = tdat_pos + 8;
        let tdat_end = (tdat_start + tdat_size).min(bytes.len());
        let tdat = &bytes[tdat_start..tdat_end];

        let mut p = tkey_start;
        while p + 8 <= tkey_end {
            let str_off =
                u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]) as usize;
            let hash = u32::from_le_bytes([
                bytes[p + 4],
                bytes[p + 5],
                bytes[p + 6],
                bytes[p + 7],
            ]);
            p += 8;
            if str_off >= tdat.len() {
                continue;
            }
            let text = if is_utf16 {
                read_utf16_cstr(&tdat[str_off..])
            } else {
                let nul = tdat[str_off..]
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(tdat.len() - str_off);
                decode_gta_sa_string(&tdat[str_off..str_off + nul])
            };
            self.by_hash.entry(hash).or_insert(text);
        }
    }

    fn parse_utf16_named_table(&mut self, bytes: &[u8], offset: usize) {
        let tkey_pos = if bytes.get(offset..offset + 4) == Some(b"TKEY") {
            offset
        } else if bytes.get(offset + 8..offset + 12) == Some(b"TKEY") {
            offset + 8
        } else {
            return;
        };
        if tkey_pos + 8 > bytes.len() {
            return;
        }
        let tkey_size = u32::from_le_bytes([
            bytes[tkey_pos + 4],
            bytes[tkey_pos + 5],
            bytes[tkey_pos + 6],
            bytes[tkey_pos + 7],
        ]) as usize;
        let tkey_start = tkey_pos + 8;
        let tkey_end = (tkey_start + tkey_size).min(bytes.len());
        let tdat_pos = tkey_end;
        if bytes.get(tdat_pos..tdat_pos + 4) != Some(b"TDAT") || tdat_pos + 8 > bytes.len() {
            return;
        }
        let tdat_size = u32::from_le_bytes([
            bytes[tdat_pos + 4],
            bytes[tdat_pos + 5],
            bytes[tdat_pos + 6],
            bytes[tdat_pos + 7],
        ]) as usize;
        let tdat_start = tdat_pos + 8;
        let tdat_end = (tdat_start + tdat_size).min(bytes.len());
        let tdat = &bytes[tdat_start..tdat_end];

        let mut p = tkey_start;
        while p + 12 <= tkey_end {
            let str_off =
                u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]) as usize;
            let key_raw = &bytes[p + 4..p + 12];
            let nul = key_raw.iter().position(|&b| b == 0).unwrap_or(8);
            let key = String::from_utf8_lossy(&key_raw[..nul]).to_ascii_uppercase();
            p += 12;
            if str_off >= tdat.len() {
                continue;
            }
            let text = read_utf16_cstr(&tdat[str_off..]);
            self.by_key.entry(key).or_insert(text);
        }
    }

    /// Lookup a GXT key (case-insensitive) across both SA CRC32 and III/VC ASCII tables.
    pub fn lookup(&self, key: &str) -> Option<&str> {
        let up = key.trim().to_ascii_uppercase();
        if let Some(v) = self.by_key.get(&up) {
            return Some(v.as_str());
        }
        let hash = gta_sa_gxt_hash(&up);
        self.by_hash.get(&hash).map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.by_hash.len() + self.by_key.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn read_utf16_cstr(slice: &[u8]) -> String {
    let mut u16s = Vec::new();
    for pair in slice.chunks_exact(2) {
        let v = u16::from_le_bytes([pair[0], pair[1]]);
        if v == 0 {
            break;
        }
        u16s.push(v);
    }
    String::from_utf16_lossy(&u16s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real-game check: needs `GTA_SA_DIR` pointing at an installed GTA San Andreas
    /// (the repository ships no Rockstar files). Skipped when unset.
    #[test]
    fn installed_sa_american_gxt_resolves_vehicles() {
        let Some(root) = std::env::var_os("GTA_SA_DIR") else {
            eprintln!("skipped: set GTA_SA_DIR to an installed GTA San Andreas folder");
            return;
        };
        let path = std::path::Path::new(&root).join("text").join("american.gxt");
        let bytes = std::fs::read(&path).expect("read text/american.gxt from GTA_SA_DIR");
        let gxt = GxtTable::from_bytes(&bytes).expect("parse SA american.gxt");
        assert!(gxt.len() > 1000);
        assert_eq!(gxt.lookup("INFERNU"), Some("Infernus"));
        assert_eq!(gxt.lookup("LANDSTK"), Some("Landstalker"));
        assert_eq!(gxt.lookup("FIRETRK"), Some("Fire Truck"));
        assert_eq!(gxt.lookup("WHOOPEE"), Some("Mr. Whoopee"));
    }

    #[test]
    fn test_gxt_file_roundtrip_and_accents() {
        let mut file = GxtFile::default();
        file.set_entry("MAIN", "TEST_KEY", "Olá Mundo! ~r~Missão Cumprida~w~: $1000");
        file.set_entry("MAIN", "INFERNU", "Veículo Especial ~h~Infernus~w~");
        file.set_entry("SWEET", "SWEET_1", "Vamos lá, CJ! ~g~Siga o Sweet~w~");

        let bytes = file.to_bytes();
        let reparsed = GxtFile::from_bytes(&bytes).expect("Failed to reparse GxtFile");

        assert_eq!(reparsed.tables.len(), 2);
        let entry1 = reparsed.find_entry(Some("MAIN"), "TEST_KEY").unwrap();
        assert_eq!(entry1.value, "Olá Mundo! ~r~Missão Cumprida~w~: $1000");
        assert_eq!(entry1.hash, gta_sa_gxt_hash("TEST_KEY"));

        let infernu = reparsed.find_entry(Some("MAIN"), "INFERNU").unwrap();
        assert_eq!(infernu.value, "Veículo Especial ~h~Infernus~w~");
        assert_eq!(infernu.key_name, Some("INFERNU".to_string()));

        let entry_sw = reparsed.find_entry(Some("SWEET"), "SWEET_1").unwrap();
        assert_eq!(entry_sw.value, "Vamos lá, CJ! ~g~Siga o Sweet~w~");
    }

    #[test]
    fn test_parse_real_vanilla_american_gxt() {
        let path = &crate::file_diff::default_documents_gta_dir().join(r"text\american.gxt");
        if let Ok(file) = GxtFile::from_file(Path::new(path)) {
            assert!(file.tables.len() >= 100, "Expected >= 100 tables in american.gxt");
            let total = file.total_entries_count();
            assert!(total > 10000, "Expected >10000 entries in american.gxt");

            let infernu = file.find_entry(Some("MAIN"), "INFERNU").unwrap();
            assert_eq!(infernu.value, "Infernus");
            assert_eq!(infernu.key_name, Some("INFERNU".to_string()));

            // Test roundtrip
            let bytes = file.to_bytes();
            let reparsed = GxtFile::from_bytes(&bytes).expect("Failed to reparse serialized american.gxt");
            assert_eq!(reparsed.tables.len(), file.tables.len());
            assert_eq!(reparsed.total_entries_count(), total);
        }
    }
}
