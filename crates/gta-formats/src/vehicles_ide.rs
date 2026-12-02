//! Parser, serializer, and data models for `data/vehicles.ide`.
//!
//! GTA San Andreas vehicle definitions:
//! - Vehicle IDs (400..611)
//! - Model DFF and Texture TXD names
//! - Vehicle type (`car`, `bike`, `heli`, `plane`, `boat`, `train`, `trailer`, `bmx`, `quad`, `mtruck`)
//! - Handling ID (cross-reference to `handling.cfg`)
//! - Game name (GXT key for on-screen name)
//! - Anim group
//! - Vehicle class (`poorfamily`, `richfamily`, `executive`, `normal`, `worker`, `big`, `ignore`, etc.)
//! - Spawn frequency (1..10)
//! - Flags
//! - CompRules (hex extra parts)
//! - Wheel model ID, front and rear wheel scale, and tuning workshop class (0=TransFender, 1=Wheel Arch Angels, 2=Loco Low Co, -1=None)

use serde::{Deserialize, Serialize};

/// One vehicle definition record in `vehicles.ide`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VehicleIdeEntry {
    pub id: u32,
    pub model_name: String,
    pub txd_name: String,
    pub veh_type: String,
    pub handling_id: String,
    pub game_name: String,
    pub anims: String,
    pub veh_class: String,
    pub frequency: u32,
    pub flags: u32,
    pub comprules: String,
    pub wheel_model_id: Option<i32>,
    pub wheel_scale_front: Option<f32>,
    pub wheel_scale_rear: Option<f32>,
    pub wheel_upgrade_class: Option<i32>,
}

/// Full parsed `data/vehicles.ide` file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehiclesIdeFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub vehicles: Vec<VehicleIdeEntry>,
    pub other_lines: Vec<String>,
}

/// Parse `vehicles.ide` content string into `VehiclesIdeFile`.
pub fn parse_vehicles_ide(content: &str, file_path: &str) -> Result<VehiclesIdeFile, String> {
    let mut header_comments = Vec::new();
    let mut vehicles = Vec::new();
    let mut other_lines = Vec::new();

    let mut inside_cars_section = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();

        if line.is_empty() {
            if !inside_cars_section {
                header_comments.push(raw_line.to_string());
            }
            continue;
        }

        if line.starts_with('#') {
            if !inside_cars_section {
                header_comments.push(raw_line.to_string());
            } else {
                other_lines.push(raw_line.to_string());
            }
            continue;
        }

        if line.eq_ignore_ascii_case("cars") {
            inside_cars_section = true;
            continue;
        }

        if line.eq_ignore_ascii_case("end") {
            inside_cars_section = false;
            continue;
        }

        if inside_cars_section {
            // Split by comma, but handle Rockstar's missing comma quirk (e.g. `emperor emperor`)
            let comma_parts: Vec<&str> = line.split(',').collect();
            let mut tokens: Vec<String> = Vec::new();

            for part in comma_parts {
                let trimmed = part.trim();
                if trimmed.is_empty() {
                    continue;
                }
                // If there's whitespace inside a part where a comma was missed (e.g. `emperor\temperor`), split it
                let words: Vec<&str> = trimmed.split_whitespace().collect();
                for w in words {
                    tokens.push(w.to_string());
                }
            }

            if tokens.len() >= 11 {
                let id = tokens[0].parse::<u32>().map_err(|e| {
                    format!("ID inválido '{}' na linha {line}: {e}", tokens[0])
                })?;
                let model_name = tokens[1].clone();
                let txd_name = tokens[2].clone();
                let veh_type = tokens[3].clone();
                let handling_id = tokens[4].clone();
                let game_name = tokens[5].clone();
                let anims = tokens[6].clone();
                let veh_class = tokens[7].clone();
                let frequency = tokens[8].parse::<u32>().unwrap_or(10);
                let flags = tokens[9].parse::<u32>().unwrap_or(0);
                let comprules = tokens[10].clone();

                let mut wheel_model_id = None;
                let mut wheel_scale_front = None;
                let mut wheel_scale_rear = None;
                let mut wheel_upgrade_class = None;

                if tokens.len() >= 14 {
                    wheel_model_id = tokens[11].parse::<i32>().ok();
                    wheel_scale_front = tokens[12].parse::<f32>().ok();
                    wheel_scale_rear = tokens[13].parse::<f32>().ok();
                }

                if tokens.len() >= 15 {
                    wheel_upgrade_class = tokens[14].parse::<i32>().ok();
                }

                vehicles.push(VehicleIdeEntry {
                    id,
                    model_name,
                    txd_name,
                    veh_type,
                    handling_id,
                    game_name,
                    anims,
                    veh_class,
                    frequency,
                    flags,
                    comprules,
                    wheel_model_id,
                    wheel_scale_front,
                    wheel_scale_rear,
                    wheel_upgrade_class,
                });
            } else {
                other_lines.push(raw_line.to_string());
            }
        } else {
            other_lines.push(raw_line.to_string());
        }
    }

    Ok(VehiclesIdeFile {
        file_path: file_path.to_string(),
        modloader_path: None,
        loaded_from_modloader: false,
        header_comments,
        vehicles,
        other_lines,
    })
}

/// Serialize a `VehiclesIdeFile` back to standard `vehicles.ide` format.
pub fn serialize_vehicles_ide(file: &VehiclesIdeFile) -> String {
    let mut out = String::with_capacity(32768);

    // Header comments
    if !file.header_comments.is_empty() {
        for h in &file.header_comments {
            out.push_str(h);
            out.push('\n');
        }
    } else {
        out.push_str("#\n# vehicles.ide - GTA Studio\n#\n");
    }

    out.push_str("cars\n");
    out.push_str("# Id,  Model name,   Txd name,     Type,       HandlingId, Game name,  Anims,     Class,      Frq, flags, Comprules, WheelModelId, WheelScaleF, WheelScaleR, UpgradeClass\n");

    for v in &file.vehicles {
        if let (Some(wmid), Some(wsf), Some(wsr)) = (v.wheel_model_id, v.wheel_scale_front, v.wheel_scale_rear) {
            let upg = v.wheel_upgrade_class.unwrap_or(0);
            out.push_str(&format!(
                "{:<4}, {:<13}, {:<13}, {:<11}, {:<11}, {:<10}, {:<10}, {:<12}, {:<3}, {:<2}, {:<8}, {:<3}, {:<5.3}, {:<5.3}, {}\n",
                v.id,
                v.model_name,
                v.txd_name,
                v.veh_type,
                v.handling_id,
                v.game_name,
                v.anims,
                v.veh_class,
                v.frequency,
                v.flags,
                v.comprules,
                wmid,
                wsf,
                wsr,
                upg
            ));
        } else {
            // Boats or vehicles without wheels
            out.push_str(&format!(
                "{:<4}, {:<13}, {:<13}, {:<11}, {:<11}, {:<10}, {:<10}, {:<12}, {:<3}, {:<2}, {}\n",
                v.id,
                v.model_name,
                v.txd_name,
                v.veh_type,
                v.handling_id,
                v.game_name,
                v.anims,
                v.veh_class,
                v.frequency,
                v.flags,
                v.comprules
            ));
        }
    }

    out.push_str("end\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_serializes_vehicles_ide_snippet() {
        let snippet = r#"# Vehicles Test
cars
# Id, Model name, Txd name, Type, HandlingId, Game name, Anims, Class, Frq, flags, Comprules
400, landstal, landstal, car, LANDSTAL, LANDSTK, null, normal, 10, 0, 0, -1, 0.768, 0.768, 0
411, infernus, infernus, car, INFERNUS, INFERNU, null, executive, 5, 0, 0, -1, 0.7, 0.7, 0
430, predator, predator, boat, PREDATOR, PREDATR, null, ignore, 10, 0, 0
585, emperor emperor, car, EMPEROR, EMPEROR, null, normal, 10, 0, 0, -1, 0.74, 0.74, 0
end
"#;

        let parsed = parse_vehicles_ide(snippet, "test/vehicles.ide").expect("Should parse snippet");
        assert_eq!(parsed.vehicles.len(), 4);
        assert_eq!(parsed.vehicles[0].id, 400);
        assert_eq!(parsed.vehicles[0].model_name, "landstal");
        assert_eq!(parsed.vehicles[0].wheel_scale_front, Some(0.768));

        assert_eq!(parsed.vehicles[2].id, 430);
        assert_eq!(parsed.vehicles[2].veh_type, "boat");
        assert_eq!(parsed.vehicles[2].wheel_model_id, None);

        // Verify missing comma quirk handled on emperor
        assert_eq!(parsed.vehicles[3].id, 585);
        assert_eq!(parsed.vehicles[3].model_name, "emperor");
        assert_eq!(parsed.vehicles[3].txd_name, "emperor");

        let serialized = serialize_vehicles_ide(&parsed);
        let roundtrip = parse_vehicles_ide(&serialized, "test/vehicles.ide").expect("Should re-parse");
        assert_eq!(roundtrip.vehicles.len(), 4);
    }

    #[test]
    fn parses_real_vanilla_vehicles_ide_if_present() {
        let vanilla_path = &crate::file_diff::default_documents_gta_dir().join(r"data\vehicles.ide");
        if !vanilla_path.exists() {
            return;
        }

        let content = std::fs::read_to_string(vanilla_path).expect("Read real vehicles.ide");
        let parsed = parse_vehicles_ide(&content, vanilla_path.to_str().unwrap()).expect("Parse real vehicles.ide");

        assert_eq!(parsed.vehicles.len(), 212, "Vanilla vehicles.ide must contain exactly 212 vehicles");

        // Verify first and last
        assert_eq!(parsed.vehicles[0].id, 400);
        assert_eq!(parsed.vehicles[0].model_name, "landstal");
        assert_eq!(parsed.vehicles[211].id, 611);
        assert_eq!(parsed.vehicles[211].model_name, "utiltr1");

        // Verify Sultan has tuning workshop class 1 (Wheel Arch Angels)
        let sultan = parsed.vehicles.iter().find(|v| v.id == 560).expect("Sultan present");
        assert_eq!(sultan.wheel_upgrade_class, Some(1));

        // Verify Blade has tuning workshop class 2 (Loco Low Co.)
        let blade = parsed.vehicles.iter().find(|v| v.id == 536).expect("Blade present");
        assert_eq!(sultan.wheel_upgrade_class, Some(1));
        assert_eq!(blade.wheel_upgrade_class, Some(2));
    }
}
