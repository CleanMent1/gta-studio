//! `enex` section of text `.ipl` files: entrances/exits (doors, interiors).
//!
//! Each line is one marker:
//! `enterX, enterY, enterZ, enterRot, sizeX, sizeY, const8, exitX, exitY, exitZ, exitAngle,
//!  interior, flags, "name", sky, numPeds, timeOn, timeOff`.
//! Markers with the same name are linked: entering one places the player at the other's
//! exit point, in the other's interior.

use crate::float_fmt::F;
use crate::map_edit::strip_ipl_comment;
use serde::{Deserialize, Serialize};

/// Default size of the game's entry/exit pool (`CEntryExitManager`, 400 slots in GTA SA 1.0).
pub const VANILLA_ENEX_LIMIT: usize = 400;

/// One `enex` line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnexEntry {
    /// Stable id within one load (not stored in the file).
    pub uid: u64,
    /// File the entry belongs to (absolute path of the `.ipl` in the game folder).
    pub source_file: String,
    pub enter_pos: [f32; 3],
    /// Rotation of the entrance area, in radians.
    pub enter_rot: f32,
    pub size: [f32; 2],
    /// Seventh field; always 8 in the original files.
    pub unknown: f32,
    /// Where the player appears when arriving through this marker.
    pub exit_pos: [f32; 3],
    /// Heading of the player at `exit_pos`, in degrees (GTA heading: 0 = north, counter-clockwise).
    pub exit_angle: f32,
    /// Interior where this marker lives (0 = outside world).
    pub interior: i32,
    pub flags: i32,
    pub name: String,
    pub sky: i32,
    pub num_peds: i32,
    pub time_on: i32,
    pub time_off: i32,
    /// Original line text, kept so unchanged entries are written back byte for byte.
    #[serde(default)]
    pub raw: Option<String>,
}

fn parse_line(line: &str, uid: u64, source_file: &str) -> Option<EnexEntry> {
    let p: Vec<&str> = line.split(',').map(str::trim).collect();
    if p.len() < 14 {
        return None;
    }
    let f = |i: usize| p.get(i).and_then(|s| s.parse::<f32>().ok());
    let n = |i: usize, d: i32| {
        p.get(i)
            .and_then(|s| s.parse::<i32>().ok().or_else(|| s.parse::<f32>().ok().map(|v| v as i32)))
            .unwrap_or(d)
    };
    Some(EnexEntry {
        uid,
        source_file: source_file.to_string(),
        enter_pos: [f(0)?, f(1)?, f(2)?],
        enter_rot: f(3).unwrap_or(0.0),
        size: [f(4).unwrap_or(2.0), f(5).unwrap_or(2.0)],
        unknown: f(6).unwrap_or(8.0),
        exit_pos: [f(7)?, f(8)?, f(9)?],
        exit_angle: f(10).unwrap_or(0.0),
        interior: n(11, 0),
        flags: n(12, 0),
        name: p[13].trim_matches('"').to_string(),
        sky: n(14, 0),
        num_peds: n(15, 0),
        time_on: n(16, 0),
        time_off: n(17, 24),
        raw: Some(line.to_string()),
    })
}

/// Parse every `enex` line of a text `.ipl`.
pub fn parse_ipl_enex(text: &str, source_file: &str, uid_counter: &mut u64) -> Vec<EnexEntry> {
    let mut out = Vec::new();
    let mut in_enex = false;
    for raw in text.lines() {
        let line = strip_ipl_comment(raw);
        if line.is_empty() {
            continue;
        }
        let low = line.to_ascii_lowercase();
        if low == "enex" {
            in_enex = true;
            continue;
        }
        if low == "end" {
            in_enex = false;
            continue;
        }
        if in_enex {
            if let Some(e) = parse_line(line, *uid_counter, source_file) {
                *uid_counter += 1;
                out.push(e);
            }
        }
    }
    out
}

/// Text of one entry; the original line when nothing changed.
pub fn format_enex_line(e: &EnexEntry) -> String {
    if let Some(raw) = &e.raw {
        if let Some(orig) = parse_line(raw, e.uid, &e.source_file) {
            if orig == *e {
                return raw.clone();
            }
        }
    }
    format!(
        "{}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, \"{}\", {}, {}, {}, {}",
        F(e.enter_pos[0]),
        F(e.enter_pos[1]),
        F(e.enter_pos[2]),
        F(e.enter_rot),
        F(e.size[0]),
        F(e.size[1]),
        F(e.unknown),
        F(e.exit_pos[0]),
        F(e.exit_pos[1]),
        F(e.exit_pos[2]),
        F(e.exit_angle),
        e.interior,
        e.flags,
        e.name.replace('"', ""),
        e.sky,
        e.num_peds,
        e.time_on,
        e.time_off
    )
}

/// Replace the `enex` section of a text `.ipl` with `entries`, keeping every other line.
/// Adds an `enex … end` section at the end when the file has none.
pub fn replace_ipl_enex(text: &str, entries: &[EnexEntry]) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = Vec::new();
    let mut in_enex = false;
    let mut written = false;
    for raw in text.lines() {
        let low = strip_ipl_comment(raw).to_ascii_lowercase();
        if in_enex {
            if low == "end" {
                in_enex = false;
                out.push(raw.to_string());
            }
            continue;
        }
        out.push(raw.to_string());
        if low == "enex" && !written {
            in_enex = true;
            written = true;
            out.extend(entries.iter().map(format_enex_line));
        }
    }
    if !written && !entries.is_empty() {
        out.push("enex".into());
        out.extend(entries.iter().map(format_enex_line));
        out.push("end".into());
    }
    let mut s = out.join(nl);
    if text.ends_with('\n') || !written {
        s.push_str(nl);
    }
    s
}

// ---------------------------------------------------------------------------------------------
// Game folder scan (shared by the desktop app and the MCP server)
// ---------------------------------------------------------------------------------------------

/// A text `.ipl` that can hold ENEX entries.
#[derive(Debug, Clone, Serialize)]
pub struct EnexFile {
    /// Game file path (the key used by the entries' `source_file`).
    pub path: String,
    /// Path relative to the game folder.
    pub label: String,
    /// ModLoader copy, when one exists (the game reads it instead of `path`).
    pub modloader_path: Option<String>,
    pub count: usize,
}

/// Configured entry/exit limit found in a limit adjuster's `.ini`.
#[derive(Debug, Clone, Serialize)]
pub struct EnexLimitOverride {
    pub value: usize,
    pub file: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnexLimitInfo {
    /// Size of the game's pool without a limit adjuster.
    pub vanilla: usize,
    /// Value from a limit adjuster `.ini`, when found.
    pub adjuster: Option<EnexLimitOverride>,
    /// Entries in the files the game loads (gta.dat IPLs, ModLoader copies included).
    pub total: usize,
}

impl EnexLimitInfo {
    /// Limit in effect (the adjuster's value when one was found).
    pub fn effective(&self) -> usize {
        self.adjuster.as_ref().map(|a| a.value).unwrap_or(self.vanilla)
    }
}

/// Result of scanning the game folder.
#[derive(Debug, Clone, Serialize)]
pub struct EnexScan {
    pub entries: Vec<EnexEntry>,
    pub files: Vec<EnexFile>,
    pub limit: EnexLimitInfo,
    /// The game's 3D marker model (`models/generic/arrow.dff`), drawn at ENEX entrances.
    pub marker_dff: Option<String>,
}

/// File in `dir` whose name matches `name` ignoring case.
fn find_ci(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)))
}

/// `p` relative to `root`, with `/` separators.
pub fn enex_rel_of(root: &std::path::Path, p: &std::path::Path) -> String {
    p.strip_prefix(root)
        .map(|r| r.display().to_string())
        .unwrap_or_else(|_| p.display().to_string())
        .replace('\\', "/")
}

/// Copy of `game_file` inside the ModLoader folder `ml_root` (same relative path).
pub fn enex_ml_copy(root: &std::path::Path, ml_root: &std::path::Path, game_file: &std::path::Path) -> std::path::PathBuf {
    let mut out = ml_root.to_path_buf();
    for seg in enex_rel_of(root, game_file).split('/') {
        if !seg.is_empty() && seg != "." && seg != ".." {
            out.push(seg);
        }
    }
    out
}

/// Search the `.ini` files of the game folder (and `scripts/`) for an entry/exit limit, as set by
/// limit adjusters (e.g. fastman92's `Entry exits = N`).
pub fn find_enex_limit_override(root: &std::path::Path) -> Option<EnexLimitOverride> {
    for d in [root.to_path_buf(), root.join("scripts")] {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for f in rd.flatten() {
            let p = f.path();
            if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&p) else { continue };
            for line in String::from_utf8_lossy(&bytes).lines() {
                let t = line.split([';', '#']).next().unwrap_or("").trim();
                let Some((k, v)) = t.split_once('=') else { continue };
                let key: String = k.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                if matches!(key.as_str(), "entryexits" | "entryexit" | "enex" | "enexs") {
                    if let Ok(value) = v.trim().parse::<usize>() {
                        return Some(EnexLimitOverride { value, file: enex_rel_of(root, &p), line: t.to_string() });
                    }
                }
            }
        }
    }
    None
}

/// Every ENEX of the text `.ipl` files listed in gta.dat (`ipl_paths`, in load order), reading the
/// ModLoader copy under `ml_root` when there is one. Uids start at 1 in load order, so the i-th
/// entry (0-based) matches slot i of the savegame's entry/exit block.
pub fn scan_enex(root: &std::path::Path, ipl_paths: &[String], ml_root: &std::path::Path) -> EnexScan {
    let mut entries = Vec::new();
    let mut files = Vec::new();
    let mut uid = 1u64;
    let mut seen = std::collections::HashSet::new();
    for p_str in ipl_paths {
        let p = std::path::PathBuf::from(p_str);
        if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ipl")) {
            continue;
        }
        if !seen.insert(p_str.to_ascii_lowercase().replace('\\', "/")) {
            continue;
        }
        let ml = enex_ml_copy(root, ml_root, &p);
        let read_from = if ml.is_file() { &ml } else { &p };
        let Ok(bytes) = std::fs::read(read_from) else { continue };
        if bytes.starts_with(b"bnry") {
            continue;
        }
        let found = parse_ipl_enex(&String::from_utf8_lossy(&bytes), p_str, &mut uid);
        files.push(EnexFile {
            path: p_str.clone(),
            label: enex_rel_of(root, &p),
            modloader_path: ml.is_file().then(|| ml.display().to_string()),
            count: found.len(),
        });
        entries.extend(found);
    }
    let limit = EnexLimitInfo { vanilla: VANILLA_ENEX_LIMIT, adjuster: find_enex_limit_override(root), total: entries.len() };
    let marker_dff = find_ci(root, "models")
        .and_then(|m| find_ci(&m, "generic"))
        .and_then(|g| find_ci(&g, "arrow.dff"))
        .map(|p| p.display().to_string());
    EnexScan { entries, files, limit, marker_dff }
}

/// Meaning of each `flags` bit, as documented by the modding community.
pub const ENEX_FLAG_NAMES: &[(i32, &str)] = &[
    (0x1, "unknown_interior"),
    (0x2, "unknown_pairing"),
    (0x4, "create_linked_pair"),
    (0x8, "reward_interior"),
    (0x10, "used_reward_entrance"),
    (0x20, "cars_and_aircraft"),
    (0x40, "bike_and_motorcycle"),
    (0x80, "disable_on_foot"),
    (0x100, "accept_npc_group"),
    (0x200, "food_date_flag"),
    (0x400, "unknown_burglary"),
    (0x800, "disable_exit"),
    (0x1000, "burglary_access"),
    (0x2000, "entered_without_exit"),
    (0x4000, "enable_access"),
    (0x8000, "delete_enex"),
];

#[cfg(test)]
mod tests {
    use super::*;

    const IPL: &str = "inst\nend\nenex\n2483.38, -1996.19, 12.8507, 0, 2, 2, 8, 2483.4, -1999.18, 12.8507, -180, 0, 4, \"SVLASM\", 0, 2, 0, 24\nend\npick\nend\n";

    #[test]
    fn round_trip_keeps_unchanged_lines() {
        let mut uid = 0;
        let e = parse_ipl_enex(IPL, "a.ipl", &mut uid);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].name, "SVLASM");
        assert_eq!(e[0].exit_angle, -180.0);
        assert_eq!(replace_ipl_enex(IPL, &e), IPL);
    }

    #[test]
    fn edits_and_appends() {
        let mut uid = 0;
        let mut e = parse_ipl_enex(IPL, "a.ipl", &mut uid);
        e[0].interior = 7;
        let mut n = e[0].clone();
        n.raw = None;
        n.name = "NOVO".into();
        e.push(n);
        let out = replace_ipl_enex(IPL, &e);
        let back = parse_ipl_enex(&out, "a.ipl", &mut uid);
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].interior, 7);
        assert_eq!(back[1].name, "NOVO");
        assert!(out.contains("pick\nend"));
    }

    #[test]
    fn adds_section_when_missing() {
        let mut uid = 0;
        let e = parse_ipl_enex(IPL, "a.ipl", &mut uid);
        let out = replace_ipl_enex("inst\nend\n", &e);
        assert_eq!(parse_ipl_enex(&out, "a.ipl", &mut uid).len(), 1);
    }
}
