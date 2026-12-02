//! GTA San Andreas particle FX project (`models/effects.fxp`) parser.
//!
//! The file is the text export of Rockstar's FX tool: `FX_SYSTEM_DATA` blocks hold one or more
//! `FX_PRIM_EMITTER_DATA` prims, and each prim carries `FX_INFO_*_DATA` blocks whose channels are
//! keyframed curves (`FX_INTERP_DATA` → `FX_KEYFLOAT_DATA` `TIME`/`VAL`). Info blocks are parsed
//! generically (every channel and scalar is kept by name) so all 29 info kinds survive untouched.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One keyframe of an FX curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FxKey {
    /// Seconds (emission infos, system time) or normalized 0..1 particle life (`TIMEMODEPRT: 1`).
    pub t: f32,
    pub v: f32,
}

/// A keyframed channel (`FX_INTERP_DATA`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxInterp {
    pub looped: bool,
    pub keys: Vec<FxKey>,
}

/// One `FX_INFO_<KIND>_DATA` block, e.g. kind `EMRATE`, `SIZE`, `COLOURBRIGHT`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxInfo {
    pub kind: String,
    /// `TIMEMODEPRT`: true = curves run over the particle's normalized life; false = system time.
    /// Absent on emission infos (they always use system time).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_mode_prt: Option<bool>,
    /// Keyframed channels by name (`RATE`, `SIZEX`, `RED`, ...).
    pub channels: BTreeMap<String, FxInterp>,
    /// Channel names in file order (the game reads them positionally); others follow sorted.
    pub channel_order: Vec<String>,
    /// Plain values other than `TIMEMODEPRT` (rare, e.g. `TEXID`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub scalars: BTreeMap<String, String>,
}

/// One particle emitter of a system.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxPrim {
    pub name: String,
    /// RenderWare 3x4 matrix: right, up, at, pos.
    pub matrix: [f32; 12],
    /// Non-`NULL` textures from `TEXTURE`..`TEXTURE4` (in `effectsPC.txd`), lower case.
    pub textures: Vec<String>,
    /// `TEXTURE`..`TEXTURE4` exactly as written (`NULL` = empty slot); the source of truth on save.
    pub texture_slots: Vec<String>,
    pub alpha_on: bool,
    /// FX blend ids: 0 ZERO, 1 ONE, 2 SRCCOLOR, 3 INVSRCCOLOR, 4 SRCALPHA, 5 INVSRCALPHA, 6 DESTALPHA,
    /// 7 INVDESTALPHA, 8 DESTCOLOR, 9 INVDESTCOLOR, 10 SRCALPHASAT.
    pub src_blend: u8,
    pub dst_blend: u8,
    pub lod_start: f32,
    pub lod_end: f32,
    pub infos: Vec<FxInfo>,
}

/// One named effect (`FX_SYSTEM_DATA`), e.g. `explosion_medium`, `fire_car`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxSystem {
    /// Format version line after `FX_SYSTEM_DATA:` (`109` in the PC file).
    pub version: String,
    /// Source path in Rockstar's FX tool (`FILENAME`), kept verbatim.
    pub filename: String,
    pub name: String,
    /// Seconds of emission timeline.
    pub length: f32,
    pub loop_interval_min: f32,
    pub loop_length: f32,
    /// 0 = one shot (plays `length` once); otherwise the emission timeline repeats.
    pub play_mode: u8,
    pub cull_dist: f32,
    pub bounding_sphere: [f32; 4],
    /// `BOUNDINGSPHERE` as written (the file mixes `0.0` and `0.000`); reused while the values match.
    pub bounding_sphere_text: String,
    pub prims: Vec<FxPrim>,
    pub omit_textures: bool,
    /// `TXDNAME` (`NOTXDSET` = textures come from `effectsPC.txd`).
    pub txd_name: String,
}

/// Parsed `effects.fxp`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FxProject {
    pub systems: Vec<FxSystem>,
}

impl FxProject {
    /// System by name (case-insensitive).
    pub fn system(&self, name: &str) -> Option<&FxSystem> {
        self.systems.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }

    /// Every texture referenced by the given systems (or all), lower case, sorted, unique.
    pub fn textures(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .systems
            .iter()
            .flat_map(|s| s.prims.iter().flat_map(|p| p.textures.iter().cloned()))
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// Where in the block structure the parser currently is.
enum Scope {
    Top,
    System,
    Prim,
    Info,
}

fn num(v: &str) -> f32 {
    v.trim().parse::<f32>().unwrap_or(0.0)
}

fn floats<const N: usize>(v: &str) -> [f32; N] {
    let mut out = [0.0; N];
    for (slot, tok) in out.iter_mut().zip(v.split_whitespace()) {
        *slot = tok.parse().unwrap_or(0.0);
    }
    out
}

/// Parse the text of an `effects.fxp` file. Unknown lines are ignored; never fails.
pub fn parse_fx_project(text: &str) -> FxProject {
    let mut project = FxProject::default();
    let mut scope = Scope::Top;
    let mut sys_length_seen = false;
    let mut channel: Option<String> = None;
    // Lines still owed to the keys announced by `NUM_KEYS` (3 per key: header, TIME, VAL).
    let mut key_lines_left: usize = 0;
    let mut key_line: usize = 0;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        // The game reads a curve's keys by position and ignores their labels (each field is
        // `sscanf("%s %f")`), so malformed packs (a doubled `FX_KEYFLOAT_DATA:`) load the same here.
        if key_lines_left > 0 {
            key_lines_left -= 1;
            let field = key_line % 3;
            key_line += 1;
            let value = line.split_whitespace().nth(1).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            let curve = channel.as_ref().and_then(|name| {
                project.systems.last_mut()?.prims.last_mut()?.infos.last_mut()?.channels.get_mut(name)
            });
            if let Some(curve) = curve {
                match field {
                    0 => curve.keys.push(FxKey { t: 0.0, v: 0.0 }),
                    1 => {
                        if let Some(k) = curve.keys.last_mut() {
                            k.t = value;
                        }
                    }
                    _ => {
                        if let Some(k) = curve.keys.last_mut() {
                            k.v = value;
                        }
                    }
                }
            }
            continue;
        }
        // Hand-edited packs sometimes drop the colon (`LODSTART 5.000`); the game reads the
        // value either way, so accept `KEY value` too.
        let bare = line
            .split_once(char::is_whitespace)
            .filter(|(k, _)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'));
        let (key, value) = match line.split_once(':').or(bare) {
            Some((k, v)) => (k.trim(), v.trim()),
            None => {
                // The format version follows `FX_SYSTEM_DATA:` on its own line.
                if let (Scope::System, Some(sys)) = (&scope, project.systems.last_mut()) {
                    if sys.version.is_empty() && sys.name.is_empty() {
                        sys.version = line.to_string();
                    }
                }
                continue;
            }
        };

        match key {
            "FX_SYSTEM_DATA" => {
                project.systems.push(FxSystem::default());
                scope = Scope::System;
                sys_length_seen = false;
                continue;
            }
            "FX_PRIM_EMITTER_DATA" => {
                if let Some(sys) = project.systems.last_mut() {
                    sys.prims.push(FxPrim {
                        matrix: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
                        alpha_on: true,
                        src_blend: 4,
                        dst_blend: 5,
                        ..FxPrim::default()
                    });
                    scope = Scope::Prim;
                }
                continue;
            }
            k if k.starts_with("FX_INFO_") && k.ends_with("_DATA") => {
                if let Some(prim) = project.systems.last_mut().and_then(|s| s.prims.last_mut()) {
                    prim.infos.push(FxInfo {
                        kind: k["FX_INFO_".len()..k.len() - "_DATA".len()].to_string(),
                        ..FxInfo::default()
                    });
                    scope = Scope::Info;
                    channel = None;
                }
                continue;
            }
            _ => {}
        }

        let Some(sys) = project.systems.last_mut() else {
            continue;
        };
        // Prim-level keys that follow the info list end the info scope.
        if matches!(key, "LODSTART" | "LODEND") {
            if let Some(prim) = sys.prims.last_mut() {
                if key == "LODSTART" {
                    prim.lod_start = num(value);
                } else {
                    prim.lod_end = num(value);
                }
            }
            scope = Scope::Prim;
            continue;
        }
        if matches!(key, "OMITTEXTURES" | "TXDNAME") {
            if key == "OMITTEXTURES" {
                sys.omit_textures = num(value) != 0.0;
            } else {
                sys.txd_name = value.to_string();
            }
            scope = Scope::System;
            continue;
        }

        match scope {
            Scope::Top => {}
            Scope::System => match key {
                "NAME" => sys.name = value.to_string(),
                "FILENAME" => sys.filename = value.to_string(),
                "LENGTH" if !sys_length_seen => {
                    sys.length = num(value);
                    sys_length_seen = true;
                }
                "LENGTH" => sys.loop_length = num(value),
                "LOOPINTERVALMIN" => sys.loop_interval_min = num(value),
                "PLAYMODE" => sys.play_mode = num(value) as u8,
                "CULLDIST" => sys.cull_dist = num(value),
                "BOUNDINGSPHERE" => {
                    sys.bounding_sphere = floats::<4>(value);
                    sys.bounding_sphere_text = value.to_string();
                }
                _ => {}
            },
            Scope::Prim => {
                let Some(prim) = sys.prims.last_mut() else {
                    continue;
                };
                match key {
                    "NAME" => prim.name = value.to_string(),
                    "MATRIX" => prim.matrix = floats::<12>(value),
                    k if k.strip_prefix("TEXTURE").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())) => {
                        prim.texture_slots.push(value.to_string());
                        if !value.is_empty() && !value.eq_ignore_ascii_case("NULL") {
                            prim.textures.push(value.to_ascii_lowercase());
                        }
                    }
                    "ALPHAON" => prim.alpha_on = num(value) != 0.0,
                    "SRCBLENDID" => prim.src_blend = num(value) as u8,
                    "DSTBLENDID" => prim.dst_blend = num(value) as u8,
                    _ => {}
                }
            }
            Scope::Info => {
                let Some(info) = sys.prims.last_mut().and_then(|p| p.infos.last_mut()) else {
                    continue;
                };
                match key {
                    "TIMEMODEPRT" => info.time_mode_prt = Some(num(value) != 0.0),
                    "FX_INTERP_DATA" => {}
                    "NUM_KEYS" => {
                        if let Some(name) = channel.as_ref() {
                            info.channels.entry(name.clone()).or_default();
                            key_lines_left = 3 * (num(value).max(0.0) as usize);
                            key_line = 0;
                        }
                    }
                    "FX_KEYFLOAT_DATA" | "LOOPED" | "TIME" | "VAL" => {
                        let Some(name) = channel.as_ref() else {
                            continue;
                        };
                        let curve = info.channels.entry(name.clone()).or_default();
                        match key {
                            "FX_KEYFLOAT_DATA" => curve.keys.push(FxKey { t: 0.0, v: 0.0 }),
                            "LOOPED" => curve.looped = num(value) != 0.0,
                            "TIME" => {
                                if let Some(k) = curve.keys.last_mut() {
                                    k.t = num(value);
                                }
                            }
                            _ => {
                                if let Some(k) = curve.keys.last_mut() {
                                    k.v = num(value);
                                }
                            }
                        }
                    }
                    _ if value.is_empty() => {
                        if !info.channel_order.iter().any(|c| c == key) {
                            info.channel_order.push(key.to_string());
                        }
                        channel = Some(key.to_string());
                    }
                    _ => {
                        info.scalars.insert(key.to_string(), value.to_string());
                    }
                }
            }
        }
    }
    project.systems.retain(|s| !s.name.is_empty());
    project
}

fn f3(v: f32) -> String {
    // Three decimals. A value that only rounds to zero is written "0.000"; a negative zero read
    // from the file (some modded projects have "-0.000") is kept so the file round-trips.
    let s = format!("{v:.3}");
    if s == "-0.000" && v != 0.0 { "0.000".to_string() } else { s }
}

/// Write a project in the exact text layout of the PC `effects.fxp` (CRLF, three decimals).
/// A file parsed by [`parse_fx_project`] and written back unchanged is byte-identical.
pub fn write_fx_project(project: &FxProject) -> String {
    use std::fmt::Write;
    let mut o = String::with_capacity(700_000);
    macro_rules! ln {
        ($($arg:tt)*) => {{
            let _ = write!(o, $($arg)*);
            o.push_str("\r\n");
        }};
    }
    ln!("FX_PROJECT_DATA:");
    ln!("");
    for sys in &project.systems {
        ln!("FX_SYSTEM_DATA:");
        ln!("{}", if sys.version.is_empty() { "109" } else { &sys.version });
        ln!("");
        ln!("FILENAME: {}", sys.filename);
        ln!("NAME: {}", sys.name);
        ln!("LENGTH: {}", f3(sys.length));
        ln!("LOOPINTERVALMIN: {}", f3(sys.loop_interval_min));
        ln!("LENGTH: {}", f3(sys.loop_length));
        ln!("PLAYMODE: {}", sys.play_mode);
        ln!("CULLDIST: {}", f3(sys.cull_dist));
        let b = &sys.bounding_sphere;
        if !sys.bounding_sphere_text.is_empty() && floats::<4>(&sys.bounding_sphere_text) == *b {
            ln!("BOUNDINGSPHERE: {}", sys.bounding_sphere_text);
        } else {
            ln!("BOUNDINGSPHERE: {} {} {} {}", f3(b[0]), f3(b[1]), f3(b[2]), f3(b[3]));
        }
        ln!("NUM_PRIMS: {}", sys.prims.len());
        for prim in &sys.prims {
            ln!("FX_PRIM_EMITTER_DATA:");
            ln!("");
            ln!("FX_PRIM_BASE_DATA:");
            ln!("NAME: {}", prim.name);
            let m: String = prim.matrix.iter().map(|v| format!("{} ", f3(*v))).collect();
            ln!("MATRIX: {m}");
            // Slots win when present; otherwise rebuild them from the lower-case texture list.
            let slots: Vec<&str> = if prim.texture_slots.is_empty() {
                prim.textures.iter().map(String::as_str).collect()
            } else {
                prim.texture_slots.iter().map(String::as_str).collect()
            };
            // The stock game reads four slots; packs for FxsFuncs add TEXTURE5..TEXTURE8 (kept).
            for i in 0..slots.len().max(4) {
                let v = slots.get(i).copied().filter(|s| !s.trim().is_empty()).unwrap_or("NULL");
                if i == 0 {
                    ln!("TEXTURE: {v}");
                } else {
                    ln!("TEXTURE{}: {v}", i + 1);
                }
            }
            ln!("ALPHAON: {}", u8::from(prim.alpha_on));
            ln!("SRCBLENDID: {}", prim.src_blend);
            ln!("DSTBLENDID: {}", prim.dst_blend);
            ln!("");
            ln!("NUM_INFOS: {}", prim.infos.len());
            for info in &prim.infos {
                ln!("FX_INFO_{}_DATA:", info.kind);
                if let Some(prt) = info.time_mode_prt {
                    ln!("TIMEMODEPRT: {}", u8::from(prt));
                }
                for (k, v) in &info.scalars {
                    ln!("{k}: {v}");
                }
                let mut names: Vec<&String> =
                    info.channel_order.iter().filter(|n| info.channels.contains_key(*n)).collect();
                names.extend(info.channels.keys().filter(|k| !info.channel_order.contains(k)));
                for name in names {
                    let Some(curve) = info.channels.get(name) else { continue };
                    ln!("{name}:");
                    ln!("FX_INTERP_DATA:");
                    ln!("LOOPED: {}", u8::from(curve.looped));
                    ln!("NUM_KEYS: {}", curve.keys.len());
                    for k in &curve.keys {
                        ln!("FX_KEYFLOAT_DATA:");
                        ln!("TIME: {}", f3(k.t));
                        ln!("VAL: {}", f3(k.v));
                    }
                }
                ln!("");
            }
            ln!("LODSTART: {}", f3(prim.lod_start));
            ln!("LODEND: {}", f3(prim.lod_end));
        }
        ln!("OMITTEXTURES: {}", u8::from(sys.omit_textures));
        ln!("TXDNAME: {}", if sys.txd_name.is_empty() { "NOTXDSET" } else { &sys.txd_name });
        ln!("");
    }
    ln!("FX_PROJECT_DATA_END:");
    o
}

/// `(NAME, PLAYMODE, LENGTH)` of every system in the vanilla PC `models/effects.fxp`, in file order.
/// Lets callers without the game files list the official systems; a modded file may add more.
pub const VANILLA_FX_SYSTEMS: &[(&str, u8, f32)] = &[
    ("prt_blood", 2, 1.0), ("prt_boatsplash", 2, 115.0), ("prt_bubble", 2, 5.0),
    ("prt_cardebris", 2, 11115.0), ("prt_collisionsmoke", 2, 5.0), ("prt_glass", 2, 11115.0),
    ("prt_gunshell", 2, 3.0), ("prt_sand", 2, 5.0), ("prt_sand2", 2, 15.0),
    ("prt_smokeII_3_expand", 2, 5.0), ("prt_smoke_huge", 2, 5.0), ("prt_spark", 2, 1.0),
    ("prt_spark_2", 2, 1.0), ("prt_splash", 2, 5.0), ("prt_wake", 0, 0.4),
    ("prt_watersplash", 2, 115.0), ("prt_wheeldirt", 2, 5.0), ("boat_prop", 2, 1.0),
    ("camflash", 0, 0.1), ("exhale", 0, 1.5), ("explosion_fuel_car", 0, 1.0),
    ("explosion_large", 0, 3.0), ("explosion_medium", 0, 3.0), ("explosion_molotov", 0, 3.0),
    ("explosion_small", 0, 3.0), ("explosion_tiny", 0, 3.0), ("extinguisher", 2, 5.0),
    ("fire", 2, 1.0), ("fire_bike", 2, 1.0), ("fire_car", 2, 1.0), ("fire_large", 2, 1.0),
    ("fire_med", 2, 1.0), ("flamethrower", 2, 5.0), ("gunflash", 0, 2.102), ("gunsmoke", 0, 1.0),
    ("heli_dust", 2, 1.0), ("jetpack", 2, 1.0), ("jetthrust", 2, 1.0), ("molotov_flame", 2, 10.0),
    ("nitro", 2, 1.0), ("overheat_car", 2, 1.0), ("overheat_car_electric", 2, 1.0),
    ("riot_smoke", 0, 10.0), ("spraycan", 2, 5.0), ("tank_fire", 0, 2.0), ("teargas", 2, 1.0),
    ("teargasAD", 1, 5.0), ("water_hydrant", 0, 10.0), ("water_ripples", 2, 1.0),
    ("water_speed", 2, 2.0), ("water_splash", 0, 2.0), ("water_splash_big", 0, 2.0),
    ("water_splsh_sml", 0, 1.0), ("water_swim", 0, 1.0), ("cigarette_smoke", 2, 5.0),
    ("Flame", 2, 10.0), ("insects", 2, 5.0), ("smoke30lit", 1, 1.0), ("smoke30m", 1, 1.0),
    ("smoke50lit", 1, 1.0), ("vent", 1, 1.0), ("vent2", 1, 1.0), ("waterfall_end", 2, 1.0),
    ("water_fnt_tme", 2, 10.0), ("water_fountain", 2, 10.0), ("tree_hit_fir", 0, 2.0),
    ("tree_hit_palm", 0, 2.0), ("blood_heli", 0, 3.0), ("carwashspray", 2, 5.0),
    ("cement", 2, 5.0), ("cloudfast", 2, 5.0), ("coke_puff", 2, 2.0), ("coke_trail", 2, 5.0),
    ("explosion_barrel", 0, 2.0), ("explosion_crate", 0, 2.0), ("explosion_door", 0, 4.0),
    ("petrolcan", 1, 5.0), ("puke", 0, 1.0), ("shootlight", 0, 2.0), ("smoke_flare", 2, 10.0),
    ("wallbust", 0, 1.0), ("WS_factorysmoke", 2, 8.0),
];

/// Short Portuguese label and category for the official systems (others fall back to the name).
pub fn fx_system_label(name: &str) -> (&'static str, &'static str) {
    let n = name.to_ascii_lowercase();
    let cat = if n.starts_with("explosion") || matches!(n.as_str(), "tank_fire" | "wallbust") {
        "explosão"
    } else if n.starts_with("fire") || n.contains("flame") || matches!(n.as_str(), "molotov_flame" | "flamethrower") {
        "fogo"
    } else if n.contains("smoke") || matches!(n.as_str(), "teargas" | "teargasad" | "exhale" | "vent" | "vent2" | "cloudfast" | "overheat_car" | "overheat_car_electric") {
        "fumaça"
    } else if n.contains("water") || n.contains("splash") || n.contains("bubble") || matches!(n.as_str(), "prt_wake" | "boat_prop" | "carwashspray") {
        "água"
    } else if matches!(n.as_str(), "gunflash" | "gunsmoke" | "shootlight" | "prt_gunshell" | "camflash") {
        "tiro"
    } else if n.contains("blood") || n == "puke" {
        "sangue"
    } else if n.contains("spark") || n.contains("debris") || n.contains("glass") || n.contains("dust") || n.contains("sand") || n.contains("dirt") || n.starts_with("tree_hit") || n == "cement" {
        "impacto/detritos"
    } else {
        "outros"
    };
    let label = match n.as_str() {
        "explosion_large" => "Explosão grande",
        "explosion_medium" => "Explosão média",
        "explosion_small" => "Explosão pequena",
        "explosion_tiny" => "Explosão minúscula",
        "explosion_fuel_car" => "Explosão de tanque de carro",
        "explosion_molotov" => "Explosão de molotov",
        "explosion_barrel" => "Explosão de barril",
        "explosion_crate" => "Explosão de caixote",
        "explosion_door" => "Explosão de porta",
        "fire" => "Fogo",
        "fire_med" => "Fogo médio",
        "fire_large" => "Fogo grande",
        "fire_car" => "Carro pegando fogo",
        "fire_bike" => "Moto pegando fogo",
        "molotov_flame" => "Chama de molotov",
        "flamethrower" => "Lança-chamas",
        "flame" => "Chama",
        "gunflash" => "Clarão do disparo",
        "gunsmoke" => "Fumaça do disparo",
        "shootlight" => "Luz do disparo",
        "prt_gunshell" => "Cápsulas ejetadas",
        "prt_blood" => "Sangue (gotas)",
        "blood_heli" => "Sangue (hélice)",
        "prt_spark" | "prt_spark_2" => "Faíscas",
        "prt_glass" => "Cacos de vidro",
        "prt_cardebris" => "Detritos de carro",
        "riot_smoke" => "Fumaça de tumulto",
        "teargas" | "teargasad" => "Gás lacrimogêneo",
        "smoke_flare" => "Sinalizador de fumaça",
        "overheat_car" => "Motor superaquecido",
        "water_hydrant" => "Hidrante jorrando",
        "water_fountain" | "water_fnt_tme" => "Chafariz",
        "water_splash" | "water_splash_big" | "water_splsh_sml" => "Respingo na água",
        "nitro" => "Nitro",
        "jetpack" => "Jetpack",
        "tank_fire" => "Disparo de tanque",
        "wallbust" => "Parede explodindo",
        "camflash" => "Flash de câmera",
        "cigarette_smoke" => "Fumaça de cigarro",
        "exhale" => "Baforada",
        "puke" => "Vômito",
        "spraycan" => "Lata de spray",
        "extinguisher" => "Extintor",
        "heli_dust" => "Poeira do helicóptero",
        "ws_factorysmoke" => "Chaminé de fábrica",
        _ => "",
    };
    (label, cat)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "FX_PROJECT_DATA:\n\nFX_SYSTEM_DATA:\n109\n\nFILENAME: x/explosion_tiny.fxs\nNAME: explosion_tiny\nLENGTH: 3.000\nLOOPINTERVALMIN: 0.000\nLENGTH: 0.500\nPLAYMODE: 0\nCULLDIST: 255.000\nBOUNDINGSPHERE: 0.0 0.0 0.0 0.0\nNUM_PRIMS: 1\nFX_PRIM_EMITTER_DATA:\n\nFX_PRIM_BASE_DATA:\nNAME: explosion\nMATRIX: 1.000 0.000 0.000 0.000 1.000 0.000 0.000 0.000 1.000 0.000 0.000 0.500 \nTEXTURE: fireball6\nTEXTURE2: NULL\nTEXTURE3: NULL\nTEXTURE4: NULL\nALPHAON: 1\nSRCBLENDID: 4\nDSTBLENDID: 1\n\nNUM_INFOS: 2\nFX_INFO_EMRATE_DATA:\nRATE:\nFX_INTERP_DATA:\nLOOPED: 0\nNUM_KEYS: 2\nFX_KEYFLOAT_DATA:\nTIME: 0.000\nVAL: 1200.000\nFX_KEYFLOAT_DATA:\nTIME: 0.100\nVAL: 0.000\n\nFX_INFO_SIZE_DATA:\nTIMEMODEPRT: 1\nSIZEX:\nFX_INTERP_DATA:\nLOOPED: 1\nNUM_KEYS: 1\nFX_KEYFLOAT_DATA:\nTIME: 0.000\nVAL: 4.500\n\nLODSTART: 120.000\nLODEND: 255.000\nOMITTEXTURES: 0\nTXDNAME: NOTXDSET\n\nFX_SYSTEM_DATA:\n109\n\nNAME: fire\nLENGTH: 1.000\nPLAYMODE: 2\nNUM_PRIMS: 0\nFX_PROJECT_DATA_END:\n";

    #[test]
    fn parses_systems_prims_infos_and_curves() {
        let p = parse_fx_project(SAMPLE);
        assert_eq!(p.systems.len(), 2);
        let s = p.system("EXPLOSION_TINY").unwrap();
        assert_eq!((s.length, s.loop_length, s.play_mode), (3.0, 0.5, 0));
        let prim = &s.prims[0];
        assert_eq!(prim.name, "explosion");
        assert_eq!(prim.textures, vec!["fireball6".to_string()]);
        assert_eq!((prim.src_blend, prim.dst_blend, prim.lod_end), (4, 1, 255.0));
        assert_eq!(prim.matrix[11], 0.5);
        let rate = &prim.infos[0];
        assert_eq!(rate.kind, "EMRATE");
        assert_eq!(rate.time_mode_prt, None);
        assert_eq!(rate.channels["RATE"].keys, vec![FxKey { t: 0.0, v: 1200.0 }, FxKey { t: 0.1, v: 0.0 }]);
        let size = &prim.infos[1];
        assert_eq!((size.kind.as_str(), size.time_mode_prt), ("SIZE", Some(true)));
        assert!(size.channels["SIZEX"].looped);
        assert_eq!(p.systems[1].play_mode, 2);
        assert_eq!(p.textures(), vec!["fireball6".to_string()]);
    }

    /// Real-data check, run when `GTA_STUDIO_ROOT` points at a GTA SA install.
    #[test]
    fn parses_the_installed_effects_fxp() {
        let Ok(root) = std::env::var("GTA_STUDIO_ROOT") else {
            return;
        };
        let text = std::fs::read_to_string(std::path::Path::new(&root).join("models/effects.fxp")).unwrap();
        let p = parse_fx_project(&text);
        assert_eq!(p.systems.len(), 82);
        // Writing the parsed project back reproduces the file byte for byte.
        let written = write_fx_project(&p);
        if written != text {
            let first = written.lines().zip(text.lines()).position(|(a, b)| a != b);
            panic!("round trip differs at line {first:?} (lens {} vs {})", written.len(), text.len());
        }
        // A project that went through JSON (the editor) still writes the same file.
        let json = serde_json::to_string(&p).unwrap();
        let back: FxProject = serde_json::from_str(&json).unwrap();
        assert_eq!(write_fx_project(&back), text);
        // The game loads FX textures from models/effectsPC.txd; every referenced one must be there.
        let txd = std::fs::read(std::path::Path::new(&root).join("models/effectsPC.txd")).unwrap();
        let dict = rw_core::TexDictionary::from_bytes(&txd, rw_core::TxdReadOptions::default()).unwrap();
        let have: Vec<String> = dict.textures.iter().map(|t| t.name.to_ascii_lowercase()).collect();
        let missing: Vec<String> = p.textures().into_iter().filter(|t| !have.contains(t)).collect();
        assert!(missing.is_empty(), "texturas ausentes no effectsPC.txd: {missing:?}");
        let from_file: Vec<(&str, u8, f32)> =
            p.systems.iter().map(|s| (s.name.as_str(), s.play_mode, s.length)).collect();
        assert_eq!(from_file.as_slice(), VANILLA_FX_SYSTEMS);
        let prims: usize = p.systems.iter().map(|s| s.prims.len()).sum();
        assert_eq!(prims, 161);
        let infos: usize = p.systems.iter().flat_map(|s| &s.prims).map(|pr| pr.infos.len()).sum();
        assert_eq!(infos, 1470);
        let em = p.system("explosion_medium").unwrap();
        let fireball = em.prims.iter().find(|pr| pr.name == "explosion").unwrap();
        let cb = fireball.infos.iter().find(|i| i.kind == "COLOURBRIGHT").unwrap();
        assert_eq!(cb.channels["GREEN"].keys[1], FxKey { t: 0.02, v: 155.0 });
        assert!(p.textures().contains(&"fireball6".to_string()));
    }

    /// Real-data check for modded projects (e.g. an effects pack under ModLoader), run when
    /// `GTA_STUDIO_FXP` points at an `effects.fxp`: parse -> write (and via JSON) is lossless.
    #[test]
    fn round_trips_a_modded_effects_fxp() {
        let Ok(path) = std::env::var("GTA_STUDIO_FXP") else {
            return;
        };
        let text = std::fs::read_to_string(&path).unwrap();
        let p = parse_fx_project(&text);
        assert!(!p.systems.is_empty());
        // Hand-edited packs have stray trailing spaces and `KEY value` lines (written back as
        // `KEY: value`); everything else must come back unchanged.
        let written = write_fx_project(&p);
        // Numbers are compared by value ("1.00" in the pack is written "1.000").
        let canon = |l: &str| -> String {
            let l = l.trim_end();
            let (k, v) = match l.split_once(':') {
                Some((k, v)) => (k, v),
                None => match l.split_once(' ') {
                    Some((k, v)) if !k.is_empty() && k.bytes().all(|b| b.is_ascii_uppercase() || b == b'_') => (k, v),
                    _ => return l.to_string(),
                },
            };
            let v: Vec<String> = v
                .split_whitespace()
                .map(|tok| tok.parse::<f32>().map_or_else(|_| tok.to_string(), |n| format!("{:.3}", n + 0.0)))
                .collect();
            format!("{}: {}", k.trim(), v.join(" "))
        };
        let (w, t): (Vec<String>, Vec<String>) = (written.lines().map(canon).collect(), text.lines().map(canon).collect());
        assert_eq!(w.len(), t.len(), "line count changed");
        // Mislabelled key lines (read by position, like the game) are the only allowed change.
        let key_field = |l: &str| ["FX_KEYFLOAT_DATA:", "TIME:", "VAL:"].iter().any(|p| l.starts_with(p));
        let relabelled = w.iter().zip(&t).filter(|(a, b)| a != b && key_field(a) && key_field(b)).count();
        assert!(relabelled < 20, "{relabelled} key lines changed");
        if w.iter().zip(&t).any(|(a, b)| a != b && !(key_field(a) && key_field(b))) {
            let first = w.iter().zip(&t).position(|(a, b)| a != b && !(key_field(a) && key_field(b))).unwrap_or(0);
            let ctx = |v: &[String]| v[first.saturating_sub(3)..(first + 4).min(v.len())].join(" | ");
            panic!("round trip differs at line {first}:\n written: {}\n file:    {}", ctx(&w), ctx(&t));
        }
        let back: FxProject = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(write_fx_project(&back), written);
        // What we write reads back as the same project.
        assert_eq!(write_fx_project(&parse_fx_project(&written)), written);
    }
}
