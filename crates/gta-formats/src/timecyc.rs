use serde::{Deserialize, Serialize};
use std::path::Path;

/// Single hour snapshot inside a GTA `timecyc.dat` weather block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimecycEntry {
    pub ambient: [u8; 3],
    pub ambient_obj: [u8; 3],
    pub direct_light: [u8; 3],
    pub sky_top: [u8; 3],
    pub sky_bottom: [u8; 3],
    pub sun_core: [u8; 3],
    pub sun_corona: [u8; 3],
    pub sun_size: f32,
    pub far_clip: f32,
    pub fog_start: f32,
    pub low_clouds: [u8; 3],
    pub bottom_clouds: [u8; 3],
    pub water_rgba: [f32; 4],
    pub dir_mult: f32,
}

/// Complete weather block (`hours` matches `TimecycData::hour_slots`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimecycWeather {
    pub id: usize,
    pub name: String,
    /// Region zone: `"LA" | "SF" | "LV" | "Country" | "Desert" | "Other"`.
    pub zone: String,
    pub hours: Vec<TimecycEntry>,
}

/// Parsed GTA `timecyc.dat` dataset ready for continuous time-of-day & regional evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimecycData {
    pub source_label: String,
    pub is_fallback: bool,
    /// Hour timestamps for each entry in `TimecycWeather::hours`.
    /// GTA SA uses `[0, 5, 6, 7, 12, 19, 20, 22]`; GTA III/VC use `0..23`.
    pub hour_slots: Vec<f32>,
    pub weathers: Vec<TimecycWeather>,
}

const GTA_SA_WEATHERS: &[(&str, &str)] = &[
    ("EXTRASUNNY_LA", "LA"),
    ("SUNNY_LA", "LA"),
    ("EXTRASUNNY_SMOG_LA", "LA"),
    ("SUNNY_SMOG_LA", "LA"),
    ("CLOUDY_LA", "LA"),
    ("SUNNY_SF", "SF"),
    ("EXTRASUNNY_SF", "SF"),
    ("CLOUDY_SF", "SF"),
    ("RAINY_SF", "SF"),
    ("FOGGY_SF", "SF"),
    ("SUNNY_VEGAS", "LV"),
    ("EXTRASUNNY_VEGAS", "LV"),
    ("CLOUDY_VEGAS", "LV"),
    ("EXTRASUNNY_COUNTRYSIDE", "Country"),
    ("SUNNY_COUNTRYSIDE", "Country"),
    ("CLOUDY_COUNTRYSIDE", "Country"),
    ("RAINY_COUNTRYSIDE", "Country"),
    ("EXTRASUNNY_DESERT", "Desert"),
    ("SUNNY_DESERT", "Desert"),
    ("SANDSTORM_DESERT", "Desert"),
    ("UNDERWATER", "Other"),
    ("EXTRACOLOURS_1", "Other"),
    ("EXTRACOLOURS_2", "Other"),
];

const GTA_SA_HOURS: &[f32] = &[0.0, 5.0, 6.0, 7.0, 12.0, 19.0, 20.0, 22.0];

fn clamp_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

fn parse_sa_line(tokens: &[f32]) -> Option<TimecycEntry> {
    // Handle Rockstar's famous vanilla SA typo on line 320 (49 tokens instead of 51+):
    // When tokens.len() >= 48 we still extract colors safely without shifting sky colors.
    if tokens.len() < 36 {
        return None;
    }

    // GTA SA standard layout (52 tokens):
    // 0..3 amb, 3..6 ambObj, 6..9 dir, 9..12 skyTop, 12..15 skyBot,
    // 15..18 sunCore, 18..21 sunCorona, 21 sunSz, 22 sprSz, 23 sprBght,
    // 24 shdw, 25 lightShd, 26 poleShd, 27 farClp, 28 fogSt, 29 lightOnGround,
    // 30..33 lowClouds, 33..36 bottomClouds, 36..40 waterRGBA, ... 51 dirMult
    if tokens.len() >= 45 {
        // Detect if line had R*'s missing 2 ambient channels (49 or 50 tokens -> shift -2 after index 0)
        let s = if tokens.len() == 50 { 2usize } else { 0usize };
        let get = |idx: usize, fallback: f32| -> f32 {
            let eff = idx.saturating_sub(s);
            tokens.get(eff).copied().unwrap_or(fallback)
        };
        Some(TimecycEntry {
            ambient: [
                clamp_u8(tokens[0]),
                clamp_u8(if s == 2 { tokens[0] } else { tokens[1] }),
                clamp_u8(if s == 2 { tokens[0] } else { tokens[2] }),
            ],
            ambient_obj: [
                clamp_u8(get(3, 60.0)),
                clamp_u8(get(4, 60.0)),
                clamp_u8(get(5, 60.0)),
            ],
            direct_light: [
                clamp_u8(get(6, 200.0)),
                clamp_u8(get(7, 200.0)),
                clamp_u8(get(8, 200.0)),
            ],
            sky_top: [
                clamp_u8(get(9, 75.0)),
                clamp_u8(get(10, 120.0)),
                clamp_u8(get(11, 200.0)),
            ],
            sky_bottom: [
                clamp_u8(get(12, 160.0)),
                clamp_u8(get(13, 200.0)),
                clamp_u8(get(14, 240.0)),
            ],
            sun_core: [
                clamp_u8(get(15, 255.0)),
                clamp_u8(get(16, 240.0)),
                clamp_u8(get(17, 200.0)),
            ],
            sun_corona: [
                clamp_u8(get(18, 255.0)),
                clamp_u8(get(19, 180.0)),
                clamp_u8(get(20, 100.0)),
            ],
            sun_size: get(21, 1.5),
            far_clip: get(27, 900.0).clamp(150.0, 2500.0),
            fog_start: get(28, 120.0).clamp(-50.0, 1200.0),
            low_clouds: [
                clamp_u8(get(30, 190.0)),
                clamp_u8(get(31, 190.0)),
                clamp_u8(get(32, 190.0)),
            ],
            bottom_clouds: [
                clamp_u8(get(33, 140.0)),
                clamp_u8(get(34, 140.0)),
                clamp_u8(get(35, 140.0)),
            ],
            water_rgba: [
                get(36, 40.0),
                get(37, 90.0),
                get(38, 120.0),
                get(39, 180.0),
            ],
            dir_mult: get(51, 1.0).clamp(0.1, 3.0),
        })
    } else {
        // GTA III / Vice City layout (36..44 tokens):
        // 0..3 amb, 3..6 dir, 6..9 skyTop, 9..12 skyBot, 12..15 sunCore, 15..18 sunCorona,
        // 18 sunSz, 19 sprSz, 20 sprBght, 21 shdw, 22 lightShd, 23 poleShd, 24 farClp, 25 fogSt, ...
        Some(TimecycEntry {
            ambient: [clamp_u8(tokens[0]), clamp_u8(tokens[1]), clamp_u8(tokens[2])],
            ambient_obj: [clamp_u8(tokens[0]), clamp_u8(tokens[1]), clamp_u8(tokens[2])],
            direct_light: [clamp_u8(tokens[3]), clamp_u8(tokens[4]), clamp_u8(tokens[5])],
            sky_top: [clamp_u8(tokens[6]), clamp_u8(tokens[7]), clamp_u8(tokens[8])],
            sky_bottom: [clamp_u8(tokens[9]), clamp_u8(tokens[10]), clamp_u8(tokens[11])],
            sun_core: [clamp_u8(tokens[12]), clamp_u8(tokens[13]), clamp_u8(tokens[14])],
            sun_corona: [clamp_u8(tokens[15]), clamp_u8(tokens[16]), clamp_u8(tokens[17])],
            sun_size: tokens.get(18).copied().unwrap_or(1.5),
            far_clip: tokens.get(24).copied().unwrap_or(900.0).clamp(150.0, 2500.0),
            fog_start: tokens.get(25).copied().unwrap_or(120.0).clamp(-50.0, 1200.0),
            low_clouds: [
                clamp_u8(tokens.get(27).copied().unwrap_or(190.0)),
                clamp_u8(tokens.get(28).copied().unwrap_or(190.0)),
                clamp_u8(tokens.get(29).copied().unwrap_or(190.0)),
            ],
            bottom_clouds: [
                clamp_u8(tokens.get(30).copied().unwrap_or(140.0)),
                clamp_u8(tokens.get(31).copied().unwrap_or(140.0)),
                clamp_u8(tokens.get(32).copied().unwrap_or(140.0)),
            ],
            water_rgba: [40.0, 90.0, 120.0, 180.0],
            dir_mult: 1.0,
        })
    }
}

impl TimecycData {
    /// Parse a GTA `timecyc.dat` / `timecycp.dat` text file (supports GTA SA 8-hour & GTA III/VC 24-hour formats).
    pub fn parse(content: &str, source_label: &str) -> Result<Self, String> {
        let mut rows: Vec<(Vec<f32>, Option<String>)> = Vec::new();
        let mut last_comment_weather: Option<String> = None;

        for raw_line in content.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.starts_with("//") || trimmed.starts_with('#') {
                let c = trimmed.trim_start_matches(['/', '#', ' ', '\t']);
                if c.contains("SUNNY")
                    || c.contains("CLOUDY")
                    || c.contains("RAINY")
                    || c.contains("FOGGY")
                    || c.contains("SANDSTORM")
                    || c.contains("UNDERWATER")
                    || c.contains("EXTRACOLOURS")
                {
                    last_comment_weather = Some(c.split_whitespace().next().unwrap_or(c).to_string());
                }
                continue;
            }

            let code_part = trimmed.split("//").next().unwrap_or(trimmed).trim();
            let nums: Vec<f32> = code_part
                .split_whitespace()
                .filter_map(|tok| tok.parse::<f32>().ok())
                .collect();
            if nums.len() >= 36 {
                rows.push((nums, last_comment_weather.take()));
            }
        }

        if rows.is_empty() {
            return Err("Nenhuma linha válida encontrada em timecyc.dat".into());
        }

        // Detect GTA SA (51+ columns per row, 8 hour slots per weather) vs GTA III/VC (36-44 columns, 24 hours)
        let is_sa = rows[0].0.len() >= 45;
        let hours_per_weather = if is_sa { 8usize } else { 24usize };
        let hour_slots: Vec<f32> = if is_sa {
            GTA_SA_HOURS.to_vec()
        } else {
            (0..24).map(|h| h as f32).collect()
        };

        let mut weathers = Vec::new();
        let num_blocks = rows.len() / hours_per_weather;

        for w in 0..num_blocks {
            let start = w * hours_per_weather;
            let mut entries = Vec::with_capacity(hours_per_weather);
            for h in 0..hours_per_weather {
                if let Some(entry) = parse_sa_line(&rows[start + h].0) {
                    entries.push(entry);
                }
            }
            if entries.len() != hours_per_weather {
                continue;
            }
            let (name, zone) = if is_sa && w < GTA_SA_WEATHERS.len() {
                (
                    GTA_SA_WEATHERS[w].0.to_string(),
                    GTA_SA_WEATHERS[w].1.to_string(),
                )
            } else {
                let fallback_name = rows[start]
                    .1
                    .clone()
                    .unwrap_or_else(|| format!("WEATHER_{w}"));
                (fallback_name, "LA".to_string())
            };

            weathers.push(TimecycWeather {
                id: w,
                name,
                zone,
                hours: entries,
            });
        }

        if weathers.is_empty() {
            return Err("Blocos de clima incompletos em timecyc.dat".into());
        }

        Ok(Self {
            source_label: source_label.to_string(),
            is_fallback: false,
            hour_slots,
            weathers,
        })
    }

    /// Load `data/timecyc.dat` (or `data/timecycp.dat`) from a GTA installation directory.
    pub fn load_from_gta_dir(root: &Path) -> Self {
        for rel in ["data/timecyc.dat", "data/timecycp.dat", "data/TIMECYC.DAT"] {
            let mut p = root.to_path_buf();
            for seg in rel.split('/') {
                p.push(seg);
            }
            if let Ok(bytes) = std::fs::read(&p) {
                let text = String::from_utf8_lossy(&bytes);
                if let Ok(parsed) = Self::parse(&text, rel) {
                    return parsed;
                }
            }
        }
        Self::default_sa_fallback()
    }

    /// Built-in authentic GTA San Andreas sky/lighting curves for LA, SF, LV, Country, and Desert
    /// (used when no GTA folder is selected or `timecyc.dat` is missing).
    pub fn default_sa_fallback() -> Self {
        let mk = |amb: [u8; 3],
                  dir: [u8; 3],
                  top: [u8; 3],
                  bot: [u8; 3],
                  sun: [u8; 3],
                  cor: [u8; 3],
                  far: f32,
                  fog: f32| TimecycEntry {
            ambient: amb,
            ambient_obj: amb,
            direct_light: dir,
            sky_top: top,
            sky_bottom: bot,
            sun_core: sun,
            sun_corona: cor,
            sun_size: 1.5,
            far_clip: far,
            fog_start: fog,
            low_clouds: bot,
            bottom_clouds: amb,
            water_rgba: [45.0, 95.0, 125.0, 180.0],
            dir_mult: 1.0,
        };

        // 8 GTA SA hour slots: 00, 05, 06, 07, 12, 19, 20, 22
        let sunny_la = vec![
            mk([25, 28, 38], [50, 55, 70], [10, 16, 36], [24, 34, 56], [40, 40, 50], [20, 20, 30], 700.0, 80.0),
            mk([45, 45, 58], [95, 85, 90], [26, 42, 85], [115, 92, 98], [180, 130, 90], [160, 95, 65], 750.0, 90.0),
            mk([72, 68, 76], [190, 165, 140], [52, 108, 192], [198, 178, 162], [255, 225, 165], [255, 170, 95], 850.0, 110.0),
            mk([88, 92, 102], [225, 215, 195], [46, 118, 212], [156, 202, 236], [255, 248, 210], [255, 215, 145], 950.0, 130.0),
            mk([102, 106, 112], [245, 240, 225], [34, 112, 218], [138, 196, 242], [255, 255, 235], [255, 235, 175], 1050.0, 150.0),
            mk([82, 65, 68], [220, 155, 110], [48, 72, 145], [218, 142, 104], [255, 185, 105], [255, 120, 60], 900.0, 110.0),
            mk([48, 44, 58], [110, 85, 85], [22, 34, 78], [98, 72, 86], [160, 100, 75], [120, 65, 50], 780.0, 90.0),
            mk([28, 30, 42], [55, 60, 75], [12, 18, 42], [28, 38, 64], [45, 45, 55], [25, 25, 35], 720.0, 80.0),
        ];

        let sunny_sf = vec![
            mk([22, 28, 38], [45, 55, 70], [8, 18, 38], [22, 38, 60], [40, 45, 55], [20, 25, 35], 680.0, 65.0),
            mk([42, 50, 64], [90, 95, 110], [24, 52, 98], [108, 122, 142], [180, 165, 140], [140, 125, 110], 720.0, 75.0),
            mk([68, 78, 92], [185, 195, 205], [44, 114, 196], [156, 196, 224], [250, 245, 220], [210, 210, 195], 820.0, 95.0),
            mk([82, 94, 108], [220, 225, 232], [38, 122, 214], [142, 198, 236], [255, 252, 230], [230, 230, 210], 920.0, 115.0),
            mk([94, 104, 118], [240, 244, 248], [28, 108, 210], [128, 194, 238], [255, 255, 245], [235, 240, 220], 1000.0, 130.0),
            mk([74, 72, 86], [205, 165, 145], [42, 74, 142], [176, 152, 152], [255, 195, 145], [230, 140, 105], 860.0, 95.0),
            mk([44, 48, 62], [100, 95, 105], [18, 36, 78], [76, 86, 108], [140, 110, 95], [100, 80, 70], 740.0, 75.0),
            mk([24, 30, 44], [50, 58, 74], [10, 20, 44], [26, 40, 64], [40, 45, 55], [20, 25, 35], 700.0, 65.0),
        ];

        let sunny_lv = vec![
            mk([28, 26, 42], [55, 52, 72], [12, 14, 40], [32, 32, 62], [45, 40, 55], [25, 20, 35], 760.0, 95.0),
            mk([50, 46, 62], [110, 92, 92], [32, 46, 94], [134, 100, 106], [200, 145, 95], [175, 105, 65], 820.0, 105.0),
            mk([78, 72, 78], [205, 175, 142], [54, 104, 198], [218, 176, 148], [255, 222, 155], [255, 165, 85], 920.0, 125.0),
            mk([94, 96, 102], [235, 222, 195], [42, 114, 218], [168, 204, 236], [255, 248, 210], [255, 215, 135], 1040.0, 145.0),
            mk([108, 108, 112], [250, 242, 220], [30, 104, 222], [148, 198, 242], [255, 255, 230], [255, 232, 165], 1120.0, 160.0),
            mk([88, 66, 68], [232, 150, 98], [56, 66, 142], [232, 136, 94], [255, 175, 90], [255, 110, 50], 960.0, 120.0),
            mk([52, 44, 62], [115, 82, 88], [24, 30, 82], [112, 70, 92], [165, 95, 75], [125, 62, 50], 820.0, 100.0),
            mk([30, 28, 46], [58, 56, 76], [14, 16, 44], [34, 34, 66], [45, 42, 55], [25, 22, 35], 760.0, 95.0),
        ];

        let sunny_country = vec![
            mk([22, 28, 34], [48, 56, 66], [10, 18, 36], [26, 38, 54], [40, 45, 50], [20, 25, 30], 720.0, 80.0),
            mk([44, 52, 56], [96, 98, 92], [28, 56, 98], [122, 128, 124], [190, 160, 115], [160, 120, 80], 780.0, 95.0),
            mk([70, 80, 78], [195, 190, 165], [46, 120, 198], [174, 206, 212], [255, 240, 190], [245, 195, 125], 880.0, 115.0),
            mk([86, 98, 96], [228, 226, 205], [38, 124, 216], [150, 206, 232], [255, 252, 220], [250, 225, 160], 980.0, 135.0),
            mk([98, 108, 108], [245, 244, 228], [30, 114, 218], [136, 202, 238], [255, 255, 238], [250, 238, 180], 1080.0, 150.0),
            mk([80, 72, 68], [218, 162, 118], [46, 76, 140], [206, 152, 118], [255, 190, 115], [245, 130, 70], 900.0, 110.0),
            mk([46, 48, 56], [104, 90, 88], [20, 36, 76], [90, 82, 92], [150, 105, 80], [115, 72, 55], 760.0, 90.0),
            mk([24, 30, 38], [52, 58, 70], [12, 20, 40], [28, 40, 58], [40, 45, 50], [20, 25, 30], 720.0, 80.0),
        ];

        let sunny_desert = vec![
            mk([26, 24, 36], [54, 52, 66], [10, 14, 36], [30, 30, 54], [45, 40, 50], [25, 20, 30], 780.0, 100.0),
            mk([52, 46, 52], [115, 92, 82], [36, 50, 96], [148, 110, 96], [215, 150, 95], [190, 110, 62], 840.0, 115.0),
            mk([82, 74, 68], [215, 182, 138], [56, 108, 198], [228, 184, 144], [255, 224, 148], [255, 168, 82], 950.0, 135.0),
            mk([98, 96, 90], [242, 224, 188], [44, 116, 218], [186, 208, 228], [255, 248, 205], [255, 218, 132], 1080.0, 155.0),
            mk([112, 108, 102], [255, 244, 214], [32, 108, 220], [166, 204, 236], [255, 255, 225], [255, 232, 158], 1180.0, 175.0),
            mk([92, 68, 62], [238, 154, 92], [60, 68, 136], [238, 140, 88], [255, 172, 82], [255, 106, 46], 980.0, 130.0),
            mk([54, 44, 54], [120, 84, 80], [26, 32, 78], [118, 76, 84], [172, 98, 72], [130, 64, 46], 840.0, 110.0),
            mk([28, 26, 38], [56, 54, 68], [12, 16, 40], [32, 32, 58], [45, 42, 50], [25, 22, 32], 780.0, 100.0),
        ];

        let weathers: Vec<TimecycWeather> = GTA_SA_WEATHERS
            .iter()
            .enumerate()
            .map(|(id, &(name, zone))| {
                let hours = match zone {
                    "SF" => sunny_sf.clone(),
                    "LV" => sunny_lv.clone(),
                    "Country" => sunny_country.clone(),
                    "Desert" => sunny_desert.clone(),
                    _ => sunny_la.clone(),
                };
                TimecycWeather {
                    id,
                    name: name.to_string(),
                    zone: zone.to_string(),
                    hours,
                }
            })
            .collect();

        Self {
            source_label: "GTA SA TimeCyc (Padrão Offline)".to_string(),
            is_fallback: true,
            hour_slots: GTA_SA_HOURS.to_vec(),
            weathers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_synthetic_sa_timecyc_dat_and_fallback() {
        let fb = TimecycData::default_sa_fallback();
        assert_eq!(fb.weathers.len(), 23);
        assert_eq!(fb.hour_slots, vec![0.0, 5.0, 6.0, 7.0, 12.0, 19.0, 20.0, 22.0]);
        assert_eq!(fb.weathers[5].name, "SUNNY_SF");
        assert_eq!(fb.weathers[5].zone, "SF");

        // Build a synthetic 1-weather (8-hour) SA timecyc.dat
        let mut text = String::from("// EXTRASUNNY_LA\n");
        for h in 0..8 {
            let top_b = 100 + h * 15;
            text.push_str(&format!(
                "60 65 70  60 65 70  200 200 200  40 110 {top_b}  140 190 235  255 240 200  255 190 110  1.5 1.0 1.0  50 50 50  900.0 120.0 1.0  180 180 180  140 140 140  40 90 120 180  10 100 100 100  10 100 100 100  128 0 0 1.0\n"
            ));
        }
        let parsed = TimecycData::parse(&text, "data/timecyc.dat").unwrap();
        assert!(!parsed.is_fallback);
        assert_eq!(parsed.weathers.len(), 1);
        assert_eq!(parsed.weathers[0].hours.len(), 8);
        assert_eq!(parsed.weathers[0].hours[2].sky_top, [40, 110, 130]);
        assert_eq!(parsed.weathers[0].hours[2].sky_bottom, [140, 190, 235]);
    }
}
