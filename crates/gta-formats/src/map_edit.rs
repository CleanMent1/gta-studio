use crate::float_fmt::F;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Source descriptor for an IPL file loaded into the 3D Map Editor (either loose text/binary file on disk or binary stream IPL inside an IMG).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MapIplSource {
    /// Stable unique ID (e.g. `FILE::C:\GTA\data\maps\LA\LAn.ipl` or `IMG::C:\GTA\models\gta3.img::lan_stream0.ipl`)
    pub key: String,
    pub label: String,
    pub region: String,
    pub macro_zone: String,
    pub is_binary: bool,
    pub file_path: Option<String>,
    pub img_path: Option<String>,
    pub entry_name: Option<String>,
}

/// Editable map object instance (`inst` entry from an `.ipl` file).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapInstance {
    pub uid: u64,
    pub source_key: String,
    pub id: u32,
    pub model_name: String,
    pub txd_name: String,
    pub interior: i32,
    pub pos: [f32; 3],
    /// Quaternion `[qx, qy, qz, qw]` in GTA IPL format.
    pub rot: [f32; 4],
    pub lod: i32,
    pub source_ide: Option<String>,
    pub draw_distance: Option<f32>,
    pub flags: Option<u32>,
    pub time_on: Option<u8>,
    pub time_off: Option<u8>,
}

fn read_f32(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_i32(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Parse all `inst` entries from either a text `.ipl` or binary `bnry` `.ipl`.
/// Text of an `.ipl` line without its comment: the game ignores everything after `#`, and mod
/// authors (e.g. ModLoader packs) also use `//` comments, even on section lines like `inst // ...`.
pub fn strip_ipl_comment(line: &str) -> &str {
    let cut = [line.find('#'), line.find("//")].into_iter().flatten().min().unwrap_or(line.len());
    line[..cut].trim()
}

pub fn parse_ipl_instances(
    bytes: &[u8],
    source_key: &str,
    id_to_name: &HashMap<u32, String>,
    uid_counter: &mut u64,
) -> Result<(Vec<MapInstance>, bool), String> {
    if bytes.len() >= 76 && &bytes[0..4] == b"bnry" {
        let num_inst = read_u32(bytes, 4) as usize;
        let inst_off = read_u32(bytes, 28) as usize;
        let mut out = Vec::with_capacity(num_inst.min(32768));

        for i in 0..num_inst {
            let base = inst_off.saturating_add(i * 40);
            if base + 40 > bytes.len() {
                break;
            }
            let pos = [read_f32(bytes, base), read_f32(bytes, base + 4), read_f32(bytes, base + 8)];
            let rot = [
                read_f32(bytes, base + 12),
                read_f32(bytes, base + 16),
                read_f32(bytes, base + 20),
                read_f32(bytes, base + 24),
            ];
            let id = read_i32(bytes, base + 28).max(0) as u32;
            let interior = read_i32(bytes, base + 32);
            let lod = read_i32(bytes, base + 36);
            let model_name = id_to_name
                .get(&id)
                .cloned()
                .unwrap_or_else(|| format!("model_{id}"));

            *uid_counter += 1;
            out.push(MapInstance {
                uid: *uid_counter,
                source_key: source_key.to_string(),
                id,
                model_name,
                txd_name: String::new(),
                interior,
                pos,
                rot,
                lod,
                source_ide: None,
                draw_distance: None,
                flags: None,
                time_on: None,
                time_off: None,
            });
        }
        return Ok((out, true));
    }

    // Text IPL
    let text = String::from_utf8_lossy(bytes);
    let mut in_inst = false;
    let mut out = Vec::new();

    for raw in text.lines() {
        let line = strip_ipl_comment(raw);
        if line.is_empty() {
            continue;
        }
        let low = line.to_ascii_lowercase();
        if low == "inst" {
            in_inst = true;
            continue;
        }
        if low == "end" {
            in_inst = false;
            continue;
        }
        if !in_inst {
            continue;
        }

        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        if cols.len() < 10 {
            continue;
        }
        let Ok(id) = cols[0].parse::<u32>() else {
            continue;
        };
        let model_name = cols[1].to_string();

        // GTA SA has 11 columns: id, model, interior, x, y, z, qx, qy, qz, qw, lod
        // GTA III has 12 columns: id, model, x, y, z, sx, sy, sz, qx, qy, qz, qw (no interior/lod)
        // GTA VC has 13 columns: id, model, interior, x, y, z, sx, sy, sz, qx, qy, qz, qw
        let (interior, pos, rot, lod) = if cols.len() == 11 {
            let interior = cols[2].parse::<i32>().unwrap_or(0);
            let pos = [
                cols[3].parse::<f32>().unwrap_or(0.0),
                cols[4].parse::<f32>().unwrap_or(0.0),
                cols[5].parse::<f32>().unwrap_or(0.0),
            ];
            let rot = [
                cols[6].parse::<f32>().unwrap_or(0.0),
                cols[7].parse::<f32>().unwrap_or(0.0),
                cols[8].parse::<f32>().unwrap_or(0.0),
                cols[9].parse::<f32>().unwrap_or(1.0),
            ];
            let lod = cols[10].parse::<i32>().unwrap_or(-1);
            (interior, pos, rot, lod)
        } else if cols.len() >= 13 {
            let interior = cols[2].parse::<i32>().unwrap_or(0);
            let pos = [
                cols[3].parse::<f32>().unwrap_or(0.0),
                cols[4].parse::<f32>().unwrap_or(0.0),
                cols[5].parse::<f32>().unwrap_or(0.0),
            ];
            let rot = [
                cols[9].parse::<f32>().unwrap_or(0.0),
                cols[10].parse::<f32>().unwrap_or(0.0),
                cols[11].parse::<f32>().unwrap_or(0.0),
                cols[12].parse::<f32>().unwrap_or(1.0),
            ];
            (interior, pos, rot, -1)
        } else {
            // 12 cols (GTA III) or fallback
            let pos = [
                cols[2].parse::<f32>().unwrap_or(0.0),
                cols[3].parse::<f32>().unwrap_or(0.0),
                cols[4].parse::<f32>().unwrap_or(0.0),
            ];
            let rot = [
                cols[8].parse::<f32>().unwrap_or(0.0),
                cols[9].parse::<f32>().unwrap_or(0.0),
                cols[10].parse::<f32>().unwrap_or(0.0),
                cols[11].parse::<f32>().unwrap_or(1.0),
            ];
            (0, pos, rot, -1)
        };

        *uid_counter += 1;
        out.push(MapInstance {
            uid: *uid_counter,
            source_key: source_key.to_string(),
            id,
            model_name,
            txd_name: String::new(),
            interior,
            pos,
            rot,
            lod,
            source_ide: None,
            draw_distance: None,
            flags: None,
            time_on: None,
            time_off: None,
        });
    }

    Ok((out, false))
}

fn format_inst_line(m: &MapInstance) -> String {
    format!(
        "{}, {}, {}, {:.4}, {:.4}, {:.4}, {:.6}, {:.6}, {:.6}, {:.6}, {}",
        m.id,
        m.model_name,
        m.interior,
        F(m.pos[0]),
        F(m.pos[1]),
        F(m.pos[2]),
        F(m.rot[0]),
        F(m.rot[1]),
        F(m.rot[2]),
        F(m.rot[3]),
        m.lod
    )
}

/// Non-destructively rewrite ONLY the `inst ... end` section of a text `.ipl`,
/// preserving all comments and every other section (`cull`, `cars`, `occl`, `enex`, `zone`, etc.).
pub fn update_text_ipl(original_text: &str, instances: &[MapInstance]) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_inst = false;
    let mut replaced_inst = false;

    for line in original_text.lines() {
        let trimmed = strip_ipl_comment(line).to_ascii_lowercase();
        if trimmed == "inst" {
            in_inst = true;
            if !replaced_inst {
                out_lines.push("inst".to_string());
                for inst in instances {
                    out_lines.push(format_inst_line(inst));
                }
                replaced_inst = true;
            }
            continue;
        }
        if in_inst {
            if trimmed == "end" {
                in_inst = false;
                out_lines.push("end".to_string());
            }
            continue;
        }
        out_lines.push(line.to_string());
    }

    if !replaced_inst {
        out_lines.push("inst".to_string());
        for inst in instances {
            out_lines.push(format_inst_line(inst));
        }
        out_lines.push("end".to_string());
    }

    let mut result = out_lines.join("\r\n");
    if !result.ends_with("\r\n") {
        result.push_str("\r\n");
    }
    result
}

/// Rewrite a binary IPL (`bnry`) with updated `inst` entries while preserving existing `cars` (parked car generators).
pub fn update_binary_ipl(original_bytes: &[u8], instances: &[MapInstance]) -> Vec<u8> {
    // Extract existing `cars` block if present in the original binary IPL
    let mut cars_count = 0u32;
    let mut cars_raw: Vec<u8> = Vec::new();
    if original_bytes.len() >= 76 && &original_bytes[0..4] == b"bnry" {
        let n_cars = read_u32(original_bytes, 20);
        let cars_off = read_u32(original_bytes, 60) as usize;
        let cars_len = (n_cars as usize).saturating_mul(48);
        if n_cars > 0 && cars_off + cars_len <= original_bytes.len() {
            cars_count = n_cars;
            cars_raw = original_bytes[cars_off..cars_off + cars_len].to_vec();
        }
    }

    let inst_off: u32 = 76;
    let inst_bytes_len = (instances.len() * 40) as u32;
    let cars_off: u32 = inst_off + inst_bytes_len;

    let mut out = Vec::with_capacity(76 + inst_bytes_len as usize + cars_raw.len());
    out.extend_from_slice(b"bnry");
    out.extend_from_slice(&(instances.len() as u32).to_le_bytes()); // num_inst (4)
    out.extend_from_slice(&0u32.to_le_bytes()); // unk1 (8)
    out.extend_from_slice(&0u32.to_le_bytes()); // unk2 (12)
    out.extend_from_slice(&0u32.to_le_bytes()); // unk3 (16)
    out.extend_from_slice(&cars_count.to_le_bytes()); // num_cars (20)
    out.extend_from_slice(&0u32.to_le_bytes()); // unk4 (24)
    out.extend_from_slice(&inst_off.to_le_bytes()); // inst_offset (28)
    out.extend_from_slice(&0u32.to_le_bytes()); // unused (32..59)
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(if cars_count > 0 { cars_off } else { 0 }).to_le_bytes()); // cars_offset (60)
    out.extend_from_slice(&0u32.to_le_bytes()); // 64
    out.extend_from_slice(&0u32.to_le_bytes()); // 68
    out.extend_from_slice(&0u32.to_le_bytes()); // 72
    debug_assert_eq!(out.len(), 76);

    for m in instances {
        for f in m.pos {
            out.extend_from_slice(&f.to_le_bytes());
        }
        for f in m.rot {
            out.extend_from_slice(&f.to_le_bytes());
        }
        out.extend_from_slice(&(m.id as i32).to_le_bytes());
        out.extend_from_slice(&m.interior.to_le_bytes());
        out.extend_from_slice(&m.lod.to_le_bytes());
    }
    out.extend_from_slice(&cars_raw);
    out
}

/// Non-destructively update an object definition (`objs`, `tobj`, or `anim`) inside a `.ide` file,
/// or append a new `objs` line if the ID does not yet exist in that `.ide`.
pub fn update_ide_entry(
    original_text: &str,
    model_id: u32,
    model_name: &str,
    txd_name: &str,
    draw_distance: f32,
    flags: u32,
    time_on: Option<u8>,
    time_off: Option<u8>,
) -> String {
    let mut section = String::new();
    let mut out_lines: Vec<String> = Vec::new();
    let mut updated = false;

    for raw in original_text.lines() {
        let cleaned = raw.split('#').next().unwrap_or("").trim();
        let low = cleaned.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "objs" | "tobj" | "anim" | "cars" | "peds" | "weap" | "hier" | "txdp" | "2dfx" | "path"
        ) {
            section = low;
            out_lines.push(raw.to_string());
            continue;
        }
        if low == "end" {
            // If we didn't find the ID yet and this closes `objs`, we can leave inserting for end-of-file fallback
            section.clear();
            out_lines.push(raw.to_string());
            continue;
        }

        if !updated && matches!(section.as_str(), "objs" | "tobj" | "anim") && !cleaned.is_empty() {
            let cols: Vec<&str> = cleaned.split(',').map(str::trim).collect();
            if let Some(Ok(id)) = cols.first().map(|s| s.parse::<u32>()) {
                if id == model_id {
                    let replacement = match section.as_str() {
                        "tobj" => format!(
                            "{}, {}, {}, {:.1}, {}, {}, {}",
                            model_id,
                            model_name,
                            txd_name,
                            draw_distance,
                            flags,
                            time_on.unwrap_or(20),
                            time_off.unwrap_or(6)
                        ),
                        "anim" => {
                            let anim_file = cols.get(3).copied().unwrap_or("null");
                            format!(
                                "{}, {}, {}, {}, {:.1}, {}",
                                model_id, model_name, txd_name, anim_file, F(draw_distance), flags
                            )
                        }
                        _ => format!(
                            "{}, {}, {}, {:.1}, {}",
                            model_id, model_name, txd_name, F(draw_distance), flags
                        ),
                    };
                    out_lines.push(replacement);
                    updated = true;
                    continue;
                }
            }
        }

        out_lines.push(raw.to_string());
    }

    // If model_id wasn't present in this IDE, insert it into the first `objs` section (or create one)
    if !updated {
        let new_line = format!(
            "{}, {}, {}, {:.1}, {}",
            model_id, model_name, txd_name, F(draw_distance), flags
        );
        let mut inserted = false;
        let mut in_objs = false;
        let mut rebuilt = Vec::with_capacity(out_lines.len() + 3);
        for line in out_lines {
            let low = line.split('#').next().unwrap_or("").trim().to_ascii_lowercase();
            if low == "objs" {
                in_objs = true;
            } else if in_objs && low == "end" && !inserted {
                rebuilt.push(new_line.clone());
                inserted = true;
                in_objs = false;
            }
            rebuilt.push(line);
        }
        if !inserted {
            rebuilt.push("objs".to_string());
            rebuilt.push(new_line);
            rebuilt.push("end".to_string());
        }
        out_lines = rebuilt;
    }

    let mut result = out_lines.join("\r\n");
    if !result.ends_with("\r\n") {
        result.push_str("\r\n");
    }
    result
}

/// Create a one-time `.bak` backup alongside `path` before modifying a game `.ipl` or `.ide` file.
pub fn ensure_backup_file(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let bak = Path::new(&format!("{}.bak", path.display())).to_path_buf();
    if !bak.exists() {
        std::fs::copy(path, &bak)
            .map_err(|e| format!("Falha ao criar backup {}: {e}", bak.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_ipl_with_slash_comments_is_parsed() {
        let text = "inst // built by a mod\r\n12781, CE_safepool, 0, -2667.5, 942.1, 76.4, 0, 0, 0, -1, -1 //Pool_1 (Paradiso)\r\n# full comment\r\nend\r\ncull\r\nend\r\n";
        let names = std::collections::HashMap::new();
        let mut uid = 0u64;
        let (insts, _) = parse_ipl_instances(text.as_bytes(), "k", &names, &mut uid).unwrap();
        assert_eq!(insts.len(), 1);
        assert_eq!(insts[0].id, 12781);
        assert_eq!(insts[0].lod, -1);
        // Saving keeps a single inst section and the other sections.
        let saved = update_text_ipl(text, &insts);
        assert_eq!(saved.matches("inst").count(), 1, "{saved}");
        assert!(saved.contains("cull"));
    }

    #[test]
    fn text_and_binary_ipl_and_ide_roundtrip() {
        let sample_ipl = "# Test IPL\r\ninst\r\n4000, lan_bldg01, 0, 100.5, -200.25, 13.0, 0.0, 0.0, 0.0, 1.0, -1\r\nend\r\ncull\r\nend\r\n";
        let mut uid = 0u64;
        let (mut insts, is_bin) =
            parse_ipl_instances(sample_ipl.as_bytes(), "k", &HashMap::new(), &mut uid).unwrap();
        assert!(!is_bin);
        assert_eq!(insts.len(), 1);
        assert_eq!(insts[0].id, 4000);
        insts[0].pos[2] = 25.5;

        let updated_txt = update_text_ipl(sample_ipl, &insts);
        assert!(updated_txt.contains("25.5000"));
        assert!(updated_txt.contains("cull"));

        // Binary IPL roundtrip
        let bin = update_binary_ipl(&[], &insts);
        assert_eq!(&bin[0..4], b"bnry");
        let mut id_map = HashMap::new();
        id_map.insert(4000, "lan_bldg01".to_string());
        let (parsed_bin, is_bin2) = parse_ipl_instances(&bin, "k2", &id_map, &mut uid).unwrap();
        assert!(is_bin2);
        assert_eq!(parsed_bin.len(), 1);
        assert_eq!(parsed_bin[0].model_name, "lan_bldg01");
        assert!((parsed_bin[0].pos[2] - 25.5).abs() < 1e-4);

        // IDE edit preserves other lines
        let sample_ide = "objs\r\n4000, lan_bldg01, lan_tex, 250.0, 0\r\n4001, lan_prop, lan_tex, 100.0, 4\r\nend\r\ntxdp\r\nend\r\n";
        let updated_ide = update_ide_entry(sample_ide, 4000, "lan_bldg01", "lan_tex2", 300.0, 128, None, None);
        assert!(updated_ide.contains("4000, lan_bldg01, lan_tex2, 300.0, 128"));
        assert!(updated_ide.contains("4001, lan_prop, lan_tex, 100.0, 4"));
        assert!(updated_ide.contains("txdp"));
    }
}
