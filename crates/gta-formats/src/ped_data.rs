//! Parsers and serializers for individual pedestrian behavior/relationship data files:
//! - `data/pedstats.dat` (personality, fear, temper, lawfulness, combat multipliers, AI decision maker)
//! - `data/ped.dat` (respect / like / dislike / hate relationships between PedTypes)

use serde::{Deserialize, Serialize};

/// One `STAT_*` personality & combat row in `data/pedstats.dat`.
///
/// NOTE: GTA San Andreas indexes `pedstats.dat` strictly by line order (0..41), so
/// serialization always preserves the exact sequence of entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedStatEntry {
    pub index: usize,
    pub name: String,
    /// Column B: Flee distance in meters.
    pub flee_distance: f32,
    /// Column C: Heading change rate in degrees.
    pub heading_change_rate: f32,
    /// Column D: Fear (0..100, 100 = scared of everything).
    pub fear: i32,
    /// Column E: Temper / anger (0..100, 100 = bad tempered / aggressive).
    pub temper: i32,
    /// Column F: Lawfulness (0..100, 100 = boy scout).
    pub lawfulness: i32,
    /// Column G: Sexiness / appeal (0..100).
    pub sexiness: i32,
    /// Column H: Attack strength damage multiplier.
    pub attack_strength: f32,
    /// Column I: Defend weakness received-damage multiplier (higher = takes more damage).
    pub defend_weakness: f32,
    /// Column J: Shooting rate (0..100).
    pub shooting_rate: i32,
    /// Column K: Default Decision Maker (`0` group, `1` cop, `2` rand_norm, `3` rand_tough, `4` rand_weak, `5` fireman).
    pub default_decision_maker: i32,
}

/// Parsed representation of `data/pedstats.dat`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedStatsFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub entries: Vec<PedStatEntry>,
}

/// One `PedType` relationship block inside `data/ped.dat`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedRelationGroup {
    pub ped_type: String,
    pub respect: Vec<String>,
    pub like: Vec<String>,
    pub dislike: Vec<String>,
    pub hate: Vec<String>,
}

/// Parsed representation of `data/ped.dat`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedRelationsFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub groups: Vec<PedRelationGroup>,
}

impl PedRelationsFile {
    /// Return the acquaintance relation from `from_type` to `to_type` (`"respect" | "like" | "dislike" | "hate"` or `None` for neutral).
    pub fn get_relation(&self, from_type: &str, to_type: &str) -> Option<&'static str> {
        let from_u = from_type.trim().to_ascii_uppercase();
        let to_u = to_type.trim().to_ascii_uppercase();
        let group = self
            .groups
            .iter()
            .find(|g| g.ped_type.eq_ignore_ascii_case(&from_u))?;
        if group.respect.iter().any(|x| x.eq_ignore_ascii_case(&to_u)) {
            Some("respect")
        } else if group.like.iter().any(|x| x.eq_ignore_ascii_case(&to_u)) {
            Some("like")
        } else if group.dislike.iter().any(|x| x.eq_ignore_ascii_case(&to_u)) {
            Some("dislike")
        } else if group.hate.iter().any(|x| x.eq_ignore_ascii_case(&to_u)) {
            Some("hate")
        } else {
            None
        }
    }

    /// Set or update the relation from `from_type` to `to_type`.
    /// `level` must be `"respect"`, `"like"`, `"dislike"`, `"hate"`, or `"neutral"`/`""` to clear.
    pub fn set_relation(&mut self, from_type: &str, to_type: &str, level: &str) {
        let from_u = from_type.trim().to_ascii_uppercase();
        let to_u = to_type.trim().to_ascii_uppercase();

        let group_idx = if let Some(idx) = self
            .groups
            .iter()
            .position(|g| g.ped_type.eq_ignore_ascii_case(&from_u))
        {
            idx
        } else {
            self.groups.push(PedRelationGroup {
                ped_type: from_u,
                respect: Vec::new(),
                like: Vec::new(),
                dislike: Vec::new(),
                hate: Vec::new(),
            });
            self.groups.len() - 1
        };

        let g = &mut self.groups[group_idx];
        g.respect.retain(|x| !x.eq_ignore_ascii_case(&to_u));
        g.like.retain(|x| !x.eq_ignore_ascii_case(&to_u));
        g.dislike.retain(|x| !x.eq_ignore_ascii_case(&to_u));
        g.hate.retain(|x| !x.eq_ignore_ascii_case(&to_u));

        match level.to_ascii_lowercase().as_str() {
            "respect" => g.respect.push(to_u),
            "like" => g.like.push(to_u),
            "dislike" => g.dislike.push(to_u),
            "hate" => g.hate.push(to_u),
            _ => {} // neutral / clear
        }
    }
}

/// Parse `data/pedstats.dat` while preserving header comments and exact row order.
pub fn parse_pedstats_dat(
    raw: &str,
    file_path: String,
    modloader_path: Option<String>,
    loaded_from_modloader: bool,
) -> PedStatsFile {
    let mut header_comments = Vec::new();
    let mut entries = Vec::new();
    let mut seen_entry = false;

    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            if !seen_entry {
                header_comments.push(line.to_string());
            }
            continue;
        }

        let code = trimmed.split('#').next().unwrap_or("").trim();
        let tokens: Vec<&str> = code.split_whitespace().collect();
        if tokens.len() < 11 {
            continue;
        }

        seen_entry = true;
        let idx = entries.len();
        entries.push(PedStatEntry {
            index: idx,
            name: tokens[0].to_string(),
            flee_distance: tokens[1].parse::<f32>().unwrap_or(17.0),
            heading_change_rate: tokens[2].parse::<f32>().unwrap_or(7.5),
            fear: tokens[3].parse::<i32>().unwrap_or(50),
            temper: tokens[4].parse::<i32>().unwrap_or(50),
            lawfulness: tokens[5].parse::<i32>().unwrap_or(50),
            sexiness: tokens[6].parse::<i32>().unwrap_or(50),
            attack_strength: tokens[7].parse::<f32>().unwrap_or(1.0),
            defend_weakness: tokens[8].parse::<f32>().unwrap_or(1.0),
            shooting_rate: tokens[9].parse::<i32>().unwrap_or(40),
            default_decision_maker: tokens[10].parse::<i32>().unwrap_or(2),
        });
    }

    PedStatsFile {
        file_path,
        modloader_path,
        loaded_from_modloader,
        header_comments,
        entries,
    }
}

fn format_float_1(v: f32) -> String {
    if (v * 10.0).fract().abs() < 0.001 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// Serialize `PedStatsFile` back into cleanly aligned `data/pedstats.dat` text (`\r\n`).
pub fn serialize_pedstats_dat(file: &PedStatsFile) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(file.header_comments.len() + file.entries.len() + 2);
    for h in &file.header_comments {
        lines.push(h.clone());
    }

    for e in &file.entries {
        lines.push(format!(
            "{:<20} {:<5} {:<6} {:<3} {:<3} {:<3} {:<3} {:<5} {:<5} {:<4} {}",
            e.name.trim(),
            format_float_1(e.flee_distance),
            format_float_1(e.heading_change_rate),
            e.fear,
            e.temper,
            e.lawfulness,
            e.sexiness,
            format_float_1(e.attack_strength),
            format_float_1(e.defend_weakness),
            e.shooting_rate,
            e.default_decision_maker,
        ));
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

/// Parse `data/ped.dat` into structured `PedRelationGroup` entries.
pub fn parse_ped_dat(
    raw: &str,
    file_path: String,
    modloader_path: Option<String>,
    loaded_from_modloader: bool,
) -> PedRelationsFile {
    let mut header_comments = Vec::new();
    let mut groups: Vec<PedRelationGroup> = Vec::new();
    let mut seen_group = false;

    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            if !seen_group {
                header_comments.push(line.to_string());
            }
            continue;
        }

        let code = trimmed.split('#').next().unwrap_or("").trim();
        let tokens: Vec<&str> = code.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }

        let first = tokens[0];
        let is_relation_kw = first.eq_ignore_ascii_case("Respect")
            || first.eq_ignore_ascii_case("Like")
            || first.eq_ignore_ascii_case("Dislike")
            || first.eq_ignore_ascii_case("Hate");

        if is_relation_kw {
            if let Some(cur) = groups.last_mut() {
                let target_list = if first.eq_ignore_ascii_case("Respect") {
                    &mut cur.respect
                } else if first.eq_ignore_ascii_case("Like") {
                    &mut cur.like
                } else if first.eq_ignore_ascii_case("Dislike") {
                    &mut cur.dislike
                } else {
                    &mut cur.hate
                };
                for &tok in &tokens[1..] {
                    let upper = tok.to_ascii_uppercase();
                    if !target_list.iter().any(|x| x.eq_ignore_ascii_case(&upper)) {
                        target_list.push(upper);
                    }
                }
            }
        } else {
            seen_group = true;
            groups.push(PedRelationGroup {
                ped_type: first.to_ascii_uppercase(),
                respect: Vec::new(),
                like: Vec::new(),
                dislike: Vec::new(),
                hate: Vec::new(),
            });
        }
    }

    PedRelationsFile {
        file_path,
        modloader_path,
        loaded_from_modloader,
        header_comments,
        groups,
    }
}

/// Serialize `PedRelationsFile` back into clean GTA San Andreas `data/ped.dat` text (`\r\n`).
pub fn serialize_ped_dat(file: &PedRelationsFile) -> String {
    let mut lines: Vec<String> = Vec::new();
    for h in &file.header_comments {
        lines.push(h.clone());
    }

    for g in &file.groups {
        if g.respect.is_empty()
            && g.like.is_empty()
            && g.dislike.is_empty()
            && g.hate.is_empty()
        {
            continue;
        }
        lines.push(g.ped_type.trim().to_ascii_uppercase());
        if !g.hate.is_empty() {
            lines.push(format!("    Hate {}", g.hate.join(" ")));
        }
        if !g.dislike.is_empty() {
            lines.push(format!("    Dislike {}", g.dislike.join(" ")));
        }
        if !g.like.is_empty() {
            lines.push(format!("    Like {}", g.like.join(" ")));
        }
        if !g.respect.is_empty() {
            lines.push(format!("    Respect {}", g.respect.join(" ")));
        }
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedstats_parse_and_roundtrip_preserves_order_and_values() {
        let sample = "\
# pedstats header
STAT_PLAYER          0.0   9.0    50  50  50  50  3.0   0.4   40\t2
STAT_PSYCHO          17.0  7.5    0   100  0  50  1.0   1.0   40 \t3
STAT_COWARD \t  \t 17.0  7.5    65  30  70  20  0.7   1.1   40 \t4
";
        let parsed = parse_pedstats_dat(sample, "pedstats.dat".into(), None, false);
        assert_eq!(parsed.entries.len(), 3);
        assert_eq!(parsed.entries[0].name, "STAT_PLAYER");
        assert_eq!(parsed.entries[0].attack_strength, 3.0);
        assert_eq!(parsed.entries[0].defend_weakness, 0.4);
        assert_eq!(parsed.entries[1].fear, 0);
        assert_eq!(parsed.entries[1].temper, 100);
        assert_eq!(parsed.entries[2].name, "STAT_COWARD");
        assert_eq!(parsed.entries[2].default_decision_maker, 4);

        let serialized = serialize_pedstats_dat(&parsed);
        let reparsed = parse_pedstats_dat(&serialized, "pedstats.dat".into(), None, false);
        assert_eq!(reparsed.entries.len(), 3);
        assert_eq!(reparsed.entries[1].temper, 100);
        assert_eq!(reparsed.entries[2].name, "STAT_COWARD");
        assert!((reparsed.entries[2].defend_weakness - 1.1).abs() < 0.001);
    }

    #[test]
    fn ped_dat_parse_and_roundtrip_relations() {
        let sample = "\
# Acquaintance options
COP
    Hate CRIMINAL DEALER
    Respect MEDIC FIREMAN COP
GANG2
    Hate GANG1 GANG3
    Respect GANG2
";
        let parsed = parse_ped_dat(sample, "ped.dat".into(), None, false);
        assert_eq!(parsed.groups.len(), 2);
        assert_eq!(parsed.groups[0].ped_type, "COP");
        assert_eq!(parsed.groups[0].hate, vec!["CRIMINAL", "DEALER"]);
        assert_eq!(parsed.groups[0].respect, vec!["MEDIC", "FIREMAN", "COP"]);

        let serialized = serialize_ped_dat(&parsed);
        let reparsed = parse_ped_dat(&serialized, "ped.dat".into(), None, false);
        assert_eq!(reparsed.groups.len(), 2);
        assert_eq!(reparsed.groups[1].ped_type, "GANG2");
        assert_eq!(reparsed.groups[1].hate, vec!["GANG1", "GANG3"]);

        // Test dynamic lookup and mutators
        assert_eq!(reparsed.get_relation("COP", "CRIMINAL"), Some("hate"));
        assert_eq!(reparsed.get_relation("COP", "MEDIC"), Some("respect"));
        assert_eq!(reparsed.get_relation("COP", "CIVMALE"), None);

        let mut mutated = reparsed;
        mutated.set_relation("COP", "CIVMALE", "like");
        assert_eq!(mutated.get_relation("COP", "CIVMALE"), Some("like"));
        mutated.set_relation("COP", "CIVMALE", "neutral");
        assert_eq!(mutated.get_relation("COP", "CIVMALE"), None);
    }
}
