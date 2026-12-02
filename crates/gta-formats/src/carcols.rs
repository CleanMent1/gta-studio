//! Parser, serializer, and data models for `data/carcols.dat`.
//!
//! GTA San Andreas vehicle color tables:
//! - `col`: Global palette of 128+ RGB colors with names and radio chat color tags.
//! - `car`: Vehicle color variations (pairs of primary and secondary colors).
//! - `car4`: 4-color vehicle variations (e.g., Camper, Cement, Squalo).

use serde::{Deserialize, Serialize};

/// One RGB color entry in the `col` section of `carcols.dat`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CarColor {
    pub id: usize,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub name: String,
    pub radio_voice: String,
    pub hex: String,
}

impl CarColor {
    pub fn new(id: usize, r: u8, g: u8, b: u8, name: String, radio_voice: String) -> Self {
        let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
        Self {
            id,
            r,
            g,
            b,
            name,
            radio_voice,
            hex,
        }
    }
}

/// One color combination for a vehicle (typically 2 colors [primary, secondary], or 4 for car4).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CarColorVariation {
    pub colors: Vec<usize>,
}

/// One vehicle definition in `carcols.dat` with its list of possible color variations.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CarColEntry {
    pub vehicle_name: String,
    pub is_quad: bool,
    pub variations: Vec<CarColorVariation>,
}

/// Full parsed `data/carcols.dat` file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CarColsFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub colors: Vec<CarColor>,
    pub cars: Vec<CarColEntry>,
}

#[derive(PartialEq)]
enum Section {
    None,
    Col,
    Car,
    Car4,
}

/// Parse `data/carcols.dat` content into structured models.
pub fn parse_carcols_dat(
    raw: &str,
    file_path: String,
    modloader_path: Option<String>,
    loaded_from_modloader: bool,
) -> CarColsFile {
    let mut header_comments = Vec::new();
    let mut colors = Vec::new();
    let mut cars = Vec::new();

    let mut current_section = Section::None;
    let mut in_data = false;
    let mut color_index = 0usize;

    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();

        if !in_data {
            if trimmed.eq_ignore_ascii_case("col") {
                in_data = true;
                current_section = Section::Col;
                continue;
            } else {
                header_comments.push(line.to_string());
                continue;
            }
        }

        if trimmed.is_empty() {
            continue;
        }

        // Section delimiters
        if trimmed.eq_ignore_ascii_case("col") {
            current_section = Section::Col;
            continue;
        } else if trimmed.eq_ignore_ascii_case("car") {
            current_section = Section::Car;
            continue;
        } else if trimmed.eq_ignore_ascii_case("car4") {
            current_section = Section::Car4;
            continue;
        } else if trimmed.eq_ignore_ascii_case("end") {
            current_section = Section::None;
            continue;
        }

        // Ignore pure comment lines inside sections
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }

        match current_section {
            Section::Col => {
                // Example line: `42,119,161 # 2 police car blue blue`
                let (rgb_part, comment_part) = if let Some(idx) = trimmed.find('#') {
                    (&trimmed[..idx], Some(trimmed[idx + 1..].trim()))
                } else {
                    (trimmed, None)
                };

                // Split by comma or dot (vanilla GTA SA quirk: color #98 has a typo `77.93,96`)
                let parts: Vec<&str> = rgb_part
                    .split(|c: char| c == ',' || c == '.')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect();
                if parts.len() >= 3 {
                    if let (Ok(r), Ok(g), Ok(b)) = (
                        parts[0].parse::<u8>(),
                        parts[1].parse::<u8>(),
                        parts[2].parse::<u8>(),
                    ) {
                        let mut name = format!("Cor {}", color_index);
                        let mut radio_voice = String::new();

                        if let Some(comment) = comment_part {
                            let tokens: Vec<&str> = comment.split_whitespace().collect();
                            if !tokens.is_empty() {
                                // First token might be the color index number
                                let start_tok = if tokens[0].parse::<usize>().is_ok() {
                                    1
                                } else {
                                    0
                                };
                                if tokens.len() > start_tok {
                                    let last_tok = tokens[tokens.len() - 1];
                                    radio_voice = last_tok.to_string();
                                    if tokens.len() - 1 > start_tok {
                                        name = tokens[start_tok..tokens.len() - 1].join(" ");
                                    } else {
                                        name = last_tok.to_string();
                                    }
                                }
                            }
                        }

                        colors.push(CarColor::new(
                            color_index,
                            r,
                            g,
                            b,
                            name,
                            radio_voice,
                        ));
                        color_index += 1;
                    }
                }
            }
            Section::Car | Section::Car4 => {
                // Example: `admiral, 34,34, 35,35, 37,37, 39,39`
                // Example car4: `camper, 1,31,1,0, 1,31,1,0, ...`
                let is_quad = current_section == Section::Car4;
                let clean_line = if let Some(idx) = trimmed.find('#') {
                    trimmed[..idx].trim()
                } else {
                    trimmed
                };
                if clean_line.is_empty() {
                    continue;
                }

                // Split by comma or whitespace
                // First segment before first comma is vehicle name
                let mut comma_split = clean_line.splitn(2, ',');
                let veh_name = comma_split.next().unwrap_or("").trim().to_string();
                if veh_name.is_empty() {
                    continue;
                }

                let rest = comma_split.next().unwrap_or("");
                // Extract all numbers
                let numbers: Vec<usize> = rest
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter_map(|tok| tok.trim().parse::<usize>().ok())
                    .collect();

                let chunk_size = if is_quad { 4 } else { 2 };
                let mut variations = Vec::new();
                for chunk in numbers.chunks(chunk_size) {
                    if !chunk.is_empty() {
                        variations.push(CarColorVariation {
                            colors: chunk.to_vec(),
                        });
                    }
                }

                cars.push(CarColEntry {
                    vehicle_name: veh_name,
                    is_quad,
                    variations,
                });
            }
            Section::None => {}
        }
    }

    CarColsFile {
        file_path,
        modloader_path,
        loaded_from_modloader,
        header_comments,
        colors,
        cars,
    }
}

/// Serialize `CarColsFile` back to exact GTA San Andreas `data/carcols.dat` format (`\r\n`).
pub fn serialize_carcols_dat(file: &CarColsFile) -> String {
    let mut lines = Vec::new();

    // Preserve header comments
    for h in &file.header_comments {
        lines.push(h.clone());
    }

    // `col` section
    lines.push("col".to_string());
    for c in &file.colors {
        let tag = if !c.name.is_empty() || !c.radio_voice.is_empty() {
            format!("\t\t\t\t# {} {}\t\t\t\t{}", c.id, c.name, c.radio_voice)
        } else {
            String::new()
        };
        lines.push(format!("{},{},{}{}", c.r, c.g, c.b, tag));
    }
    lines.push("end".to_string());

    // `car` section (2-color vehicles)
    lines.push("car".to_string());
    for car in file.cars.iter().filter(|c| !c.is_quad) {
        let var_strs: Vec<String> = car
            .variations
            .iter()
            .map(|v| {
                v.colors
                    .iter()
                    .map(|num| num.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect();
        if var_strs.is_empty() {
            lines.push(car.vehicle_name.clone());
        } else {
            lines.push(format!("{}, {}", car.vehicle_name, var_strs.join(", ")));
        }
    }
    lines.push("end".to_string());

    // `car4` section (4-color vehicles)
    let quad_cars: Vec<&CarColEntry> = file.cars.iter().filter(|c| c.is_quad).collect();
    if !quad_cars.is_empty() {
        lines.push("car4".to_string());
        for car in quad_cars {
            let var_strs: Vec<String> = car
                .variations
                .iter()
                .map(|v| {
                    v.colors
                        .iter()
                        .map(|num| num.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .collect();
            if var_strs.is_empty() {
                lines.push(car.vehicle_name.clone());
            } else {
                lines.push(format!("{}, {}", car.vehicle_name, var_strs.join(", ")));
            }
        }
        lines.push("end".to_string());
    }

    lines.join("\r\n") + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_serializes_carcols_snippet() {
        let snippet = "\
# Car colours file
col
0,0,0				# 0 black				black
245,245,245			# 1 white				white
42,119,161			# 2 police car blue			blue
132,4,16			# 3 cherry red				red
end

car
admiral, 34,34, 35,35, 37,37
alpha, 58,1, 69,1
end

car4
camper, 1,31,1,0, 1,20,3,0
squalo, 0,0,0,1, 1,5,1,1
end
";
        let parsed = parse_carcols_dat(snippet, "carcols.dat".into(), None, false);
        assert_eq!(parsed.colors.len(), 4);
        assert_eq!(parsed.colors[0].id, 0);
        assert_eq!(parsed.colors[0].name, "black");
        assert_eq!(parsed.colors[0].radio_voice, "black");
        assert_eq!(parsed.colors[2].id, 2);
        assert_eq!(parsed.colors[2].r, 42);
        assert_eq!(parsed.colors[2].g, 119);
        assert_eq!(parsed.colors[2].b, 161);
        assert_eq!(parsed.colors[2].name, "police car blue");
        assert_eq!(parsed.colors[2].radio_voice, "blue");

        assert_eq!(parsed.cars.len(), 4);
        assert_eq!(parsed.cars[0].vehicle_name, "admiral");
        assert!(!parsed.cars[0].is_quad);
        assert_eq!(parsed.cars[0].variations.len(), 3);
        assert_eq!(parsed.cars[0].variations[0].colors, vec![34, 34]);

        assert_eq!(parsed.cars[2].vehicle_name, "camper");
        assert!(parsed.cars[2].is_quad);
        assert_eq!(parsed.cars[2].variations.len(), 2);
        assert_eq!(parsed.cars[2].variations[0].colors, vec![1, 31, 1, 0]);

        let out = serialize_carcols_dat(&parsed);
        let reparsed = parse_carcols_dat(&out, "carcols.dat".into(), None, false);
        assert_eq!(reparsed.colors.len(), 4);
        assert_eq!(reparsed.cars.len(), 4);
        assert_eq!(reparsed.cars[0].variations[0].colors, vec![34, 34]);
        assert_eq!(reparsed.cars[2].variations[0].colors, vec![1, 31, 1, 0]);
    }

    #[test]
    fn parses_real_vanilla_carcols_if_present() {
        let vanilla_path = &crate::file_diff::default_documents_gta_dir().join(r"data\carcols.dat");
        if !vanilla_path.exists() {
            return;
        }
        let content = std::fs::read_to_string(vanilla_path).expect("read vanilla carcols.dat");
        let parsed = parse_carcols_dat(&content, vanilla_path.display().to_string(), None, false);

        assert!(parsed.colors.len() >= 127, "Colors count: {}", parsed.colors.len());
        assert!(parsed.cars.len() >= 180, "Cars count: {}", parsed.cars.len());

        let quad_count = parsed.cars.iter().filter(|c| c.is_quad).count();
        assert_eq!(quad_count, 3, "Camper, cement, squalo in car4");

        // Verify roundtrip preservation
        let out = serialize_carcols_dat(&parsed);
        let reparsed = parse_carcols_dat(&out, vanilla_path.display().to_string(), None, false);
        assert_eq!(reparsed.colors.len(), parsed.colors.len());
        assert_eq!(reparsed.cars.len(), parsed.cars.len());
    }
}
