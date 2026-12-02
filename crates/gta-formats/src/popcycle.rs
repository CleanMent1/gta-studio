//! Parser, serializer, and data models for `data/popcycle.dat`.
//!
//! GTA San Andreas population cycle configuration:
//! 20 zones, each with 2 schedules (Weekday, Weekend), each with 12 time slots (0h..22h in 2h steps).
//! Total: 480 rows, each with exactly 24 integer columns.

use serde::{Deserialize, Serialize};

/// Number of hours in the GTA SA popcycle schedule (midnight, 2am, 4am, 6am, 8am, 10am, noon, 2pm, 4pm, 6pm, 8pm, 10pm).
pub const POPCYCLE_TIME_SLOTS: usize = 12;

/// Time slot labels in 2-hour increments.
pub const TIME_SLOT_LABELS: [&str; POPCYCLE_TIME_SLOTS] = [
    "00:00 (Meia-noite)",
    "02:00 (Madrugada)",
    "04:00 (Madrugada)",
    "06:00 (Alvorecer)",
    "08:00 (Manhã)",
    "10:00 (Manhã)",
    "12:00 (Meio-dia)",
    "14:00 (Tarde)",
    "16:00 (Tarde)",
    "18:00 (Anoitecer)",
    "20:00 (Noite)",
    "22:00 (Noite)",
];

/// One 24-column row representing population & traffic density for a specific 2-hour window.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PopCycleTimeRow {
    pub slot_index: usize, // 0..11
    pub time_label: String,

    // Core limits
    pub max_peds: u32, // Col 0: #Peds (0..20)
    pub max_cars: u32, // Col 1: #Cars (0..18)

    // Special modifier percentages (0..100)
    pub dealers_pct: u32, // Col 2: Dealers
    pub gang_pct: u32,    // Col 3: Gang
    pub cops_pct: u32,    // Col 4: Cops
    pub other_pct: u32,   // Col 5: Other

    // Civilian "Other" distribution percentages (Col 6..23, should sum to ~100)
    pub workers: u32,         // Col 6
    pub business: u32,        // Col 7
    pub clubbers: u32,        // Col 8
    pub farmers: u32,         // Col 9
    pub beachfolk: u32,       // Col 10
    pub parkfolk: u32,        // Col 11
    pub casual_rich: u32,     // Col 12
    pub casual_average: u32,  // Col 13
    pub casual_poor: u32,     // Col 14
    pub prozzies: u32,        // Col 15 (Prostitutas)
    pub criminals: u32,       // Col 16 (Criminosos)
    pub golfers: u32,         // Col 17
    pub servants: u32,        // Col 18
    pub aircrew: u32,         // Col 19
    pub entertainers: u32,    // Col 20
    pub oot_fact: u32,        // Col 21 (Fábrica fora da cidade)
    pub desertfolk: u32,      // Col 22 (Povo do deserto)
    pub aircrew_runway: u32,  // Col 23 (Pista do aeroporto)
}

impl PopCycleTimeRow {
    /// Sum of the 18 civilian sub-categories (should equal 100%).
    pub fn civilian_sum(&self) -> u32 {
        self.workers
            + self.business
            + self.clubbers
            + self.farmers
            + self.beachfolk
            + self.parkfolk
            + self.casual_rich
            + self.casual_average
            + self.casual_poor
            + self.prozzies
            + self.criminals
            + self.golfers
            + self.servants
            + self.aircrew
            + self.entertainers
            + self.oot_fact
            + self.desertfolk
            + self.aircrew_runway
    }

    /// Scale civilian percentages so their sum equals exactly 100.
    pub fn normalize_civilians(&mut self) {
        let total = self.civilian_sum();
        if total == 0 || total == 100 {
            return;
        }
        let scale = 100.0 / (total as f32);
        self.workers = ((self.workers as f32) * scale).round() as u32;
        self.business = ((self.business as f32) * scale).round() as u32;
        self.clubbers = ((self.clubbers as f32) * scale).round() as u32;
        self.farmers = ((self.farmers as f32) * scale).round() as u32;
        self.beachfolk = ((self.beachfolk as f32) * scale).round() as u32;
        self.parkfolk = ((self.parkfolk as f32) * scale).round() as u32;
        self.casual_rich = ((self.casual_rich as f32) * scale).round() as u32;
        self.casual_average = ((self.casual_average as f32) * scale).round() as u32;
        self.casual_poor = ((self.casual_poor as f32) * scale).round() as u32;
        self.prozzies = ((self.prozzies as f32) * scale).round() as u32;
        self.criminals = ((self.criminals as f32) * scale).round() as u32;
        self.golfers = ((self.golfers as f32) * scale).round() as u32;
        self.servants = ((self.servants as f32) * scale).round() as u32;
        self.aircrew = ((self.aircrew as f32) * scale).round() as u32;
        self.entertainers = ((self.entertainers as f32) * scale).round() as u32;
        self.oot_fact = ((self.oot_fact as f32) * scale).round() as u32;
        self.desertfolk = ((self.desertfolk as f32) * scale).round() as u32;
        self.aircrew_runway = ((self.aircrew_runway as f32) * scale).round() as u32;

        let diff = 100i32 - (self.civilian_sum() as i32);
        if diff != 0 {
            // Apply rounding remainder to casual_average or casual_poor
            if self.casual_average > 0 || (self.casual_average as i32 + diff) >= 0 {
                self.casual_average = (self.casual_average as i32 + diff).max(0) as u32;
            } else {
                self.casual_poor = (self.casual_poor as i32 + diff).max(0) as u32;
            }
        }
    }
}

/// One schedule (Weekday or Weekend) containing 12 time slots.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PopCycleSchedule {
    pub schedule_type: String, // "Weekday" | "Weekend"
    pub rows: Vec<PopCycleTimeRow>,
}

/// One zone section (e.g., BUSINESS, DESERT, GANGLAND) containing Weekday and Weekend schedules.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PopCycleZone {
    pub zone_key: String,
    pub label_pt: String,
    pub description_pt: String,
    pub weekday: PopCycleSchedule,
    pub weekend: PopCycleSchedule,
}

/// Full parsed file of `data/popcycle.dat`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopCycleFile {
    pub file_path: String,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub zones: Vec<PopCycleZone>,
}

/// Canonical Portuguese labels and descriptions for all 20 GTA SA population zones.
pub fn popcycle_zone_info(key: &str) -> (&'static str, &'static str) {
    match key.to_ascii_uppercase().as_str() {
        "BUSINESS" => (
            "Centro Empresarial",
            "Prédios corporativos, executivos, escritórios e movimento comercial intenso",
        ),
        "DESERT" => (
            "Deserto",
            "Grandes áreas áridas, nômades, caminhoneiros e densidade populacional muito baixa",
        ),
        "ENTERTAINMENT" => (
            "Entretenimento (LA / SF)",
            "Boates, teatros, bares e vida noturna agitada em Los Santos e San Fierro",
        ),
        "COUNTRYSIDE" => (
            "Área Rural / Campo",
            "Fazendas, pequenas vilas rurais, tratores e agricultores locais",
        ),
        "RESIDENTIAL_RICH" => (
            "Bairro Nobre / Mansões",
            "Áreas de alta renda (Rodeo, Mulholland, Vinewood), carros esportivos e luxo",
        ),
        "RESIDENTIAL_AVERAGE" => (
            "Bairro de Classe Média",
            "Residências urbanas comuns, famílias e tráfego regular",
        ),
        "RESIDENTIAL_POOR" => (
            "Bairro Periférico / Pobre",
            "Habitações populares, pedestres humildes e veículos antigos",
        ),
        "GANGLAND" => (
            "Território de Gangues",
            "Ganton, Idlewood, East LS; presença maciça de gangues, conflitos e traficantes",
        ),
        "BEACH" => (
            "Praia & Orla",
            "Santa Maria Beach, banhistas, esportistas, quiosques e lazer litorâneo",
        ),
        "SHOPPING" => (
            "Centros Comerciais / Lojas",
            "Shoppings urbanos, pedestres em compras e tráfego comercial médio",
        ),
        "PARK" => (
            "Parques & Praças",
            "Parques municipais, pedestres caminhando, lazer e esportistas",
        ),
        "INDUSTRY" => (
            "Área Industrial / Docas",
            "Porto, galpões, operários, caminhões pesados e carretas",
        ),
        "ENTERTAINMENT_BUSY" => (
            "Las Vegas Strip (Cassinos)",
            "Avenida dos grandes cassinos em Las Venturas; turistas, artistas e vida noturna 24h",
        ),
        "SHOPPING_BUSY" => (
            "Comércio Intenso (Las Vegas)",
            "Centros comerciais movimentados de Las Venturas e grande circulação",
        ),
        "SHOPPING_POSH" => (
            "Lojas de Alto Padrão / Luxo",
            "Boutiques de grife frequentadas exclusivamente pela alta sociedade",
        ),
        "RESIDENTIAL_RICH_SECLUDED" => (
            "Mansões Isoladas & Jardins",
            "Grandes propriedades isoladas; circulação predominante de funcionários e serventes",
        ),
        "AIRPORT" => (
            "Terminais de Aeroporto",
            "Áreas de passageiros dos aeroportos de LS, SF e LV; malas e tripulantes",
        ),
        "GOLF_CLUB" => (
            "Clube de Golfe",
            "Campos de golfe (Avispa Country Club); carrinhos Caddy e golfistas",
        ),
        "OUT_OF_TOWN_FACTORY" => (
            "Fábricas Fora da Cidade",
            "Indústrias rurais isoladas, operários de fábrica e veículos de carga",
        ),
        "AIRPORT_RUNWAY" => (
            "Pistas de Pouso do Aeroporto",
            "Pistas ativas; circulação exclusiva de pessoal autorizado e veículos de apoio",
        ),
        _ => ("Zona Urbana", "Zona de ciclo de população do mapa"),
    }
}

fn parse_tokens_to_row(tokens: &[&str], slot_idx: usize) -> Option<PopCycleTimeRow> {
    if tokens.len() < 24 {
        return None;
    }
    let p = |idx: usize| tokens.get(idx)?.parse::<u32>().ok();
    Some(PopCycleTimeRow {
        slot_index: slot_idx,
        time_label: TIME_SLOT_LABELS.get(slot_idx).copied().unwrap_or("").to_string(),
        max_peds: p(0)?,
        max_cars: p(1)?,
        dealers_pct: p(2)?,
        gang_pct: p(3)?,
        cops_pct: p(4)?,
        other_pct: p(5)?,
        workers: p(6)?,
        business: p(7)?,
        clubbers: p(8)?,
        farmers: p(9)?,
        beachfolk: p(10)?,
        parkfolk: p(11)?,
        casual_rich: p(12)?,
        casual_average: p(13)?,
        casual_poor: p(14)?,
        prozzies: p(15)?,
        criminals: p(16)?,
        golfers: p(17)?,
        servants: p(18)?,
        aircrew: p(19)?,
        entertainers: p(20)?,
        oot_fact: p(21)?,
        desertfolk: p(22)?,
        aircrew_runway: p(23)?,
    })
}

/// Parse `data/popcycle.dat` into structured zones and schedules.
pub fn parse_popcycle_dat(
    raw: &str,
    file_path: String,
    modloader_path: Option<String>,
    loaded_from_modloader: bool,
) -> PopCycleFile {
    let mut header_comments = Vec::new();
    let mut zones: Vec<PopCycleZone> = Vec::new();

    let mut current_zone_key = String::new();
    let mut current_schedule = "Weekday".to_string();
    let mut weekday_rows: Vec<PopCycleTimeRow> = Vec::with_capacity(12);
    let mut weekend_rows: Vec<PopCycleTimeRow> = Vec::with_capacity(12);
    let mut in_data = false;

    let flush_current_zone = |zones: &mut Vec<PopCycleZone>,
                              zone_key: &str,
                              w_rows: &mut Vec<PopCycleTimeRow>,
                              e_rows: &mut Vec<PopCycleTimeRow>| {
        if !zone_key.is_empty() && (!w_rows.is_empty() || !e_rows.is_empty()) {
            let (label_pt, desc_pt) = popcycle_zone_info(zone_key);
            zones.push(PopCycleZone {
                zone_key: zone_key.to_string(),
                label_pt: label_pt.to_string(),
                description_pt: desc_pt.to_string(),
                weekday: PopCycleSchedule {
                    schedule_type: "Weekday".to_string(),
                    rows: std::mem::take(w_rows),
                },
                weekend: PopCycleSchedule {
                    schedule_type: "Weekend".to_string(),
                    rows: std::mem::take(e_rows),
                },
            });
        }
    };

    for raw_line in raw.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();

        if !in_data {
            if trimmed.starts_with("// BUSINESS") {
                in_data = true;
            } else {
                header_comments.push(line.to_string());
                continue;
            }
        }

        // Zone header detection: e.g. `// BUSINESS`, `// DESERT`, `// ENTERTAINMENT   - this is used for LA and SF`
        if trimmed.starts_with("//") {
            let after_slashes = trimmed.trim_start_matches('/').trim();
            if after_slashes.starts_with('#')
                || after_slashes.is_empty()
                || after_slashes.starts_with("---")
            {
                continue;
            }
            if after_slashes.eq_ignore_ascii_case("Weekday") {
                current_schedule = "Weekday".to_string();
                continue;
            }
            if after_slashes.eq_ignore_ascii_case("Weekend") {
                current_schedule = "Weekend".to_string();
                continue;
            }

            // Extract uppercase zone identifier before any comment dash or tab
            let first_token = after_slashes
                .split(|c: char| c.is_whitespace() || c == '-')
                .next()
                .unwrap_or("")
                .trim();
            if !first_token.is_empty() && first_token.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
                flush_current_zone(
                    &mut zones,
                    &current_zone_key,
                    &mut weekday_rows,
                    &mut weekend_rows,
                );
                current_zone_key = first_token.to_string();
                current_schedule = "Weekday".to_string();
                continue;
            }
        }

        if trimmed.is_empty() {
            continue;
        }

        // Extract code before inline `//` comment
        let code = trimmed.split("//").next().unwrap_or("").trim();
        let tokens: Vec<&str> = code.split_whitespace().collect();
        if tokens.len() < 24 {
            continue;
        }

        let target_rows = if current_schedule == "Weekend" {
            &mut weekend_rows
        } else {
            &mut weekday_rows
        };
        let slot_idx = target_rows.len();
        if let Some(row) = parse_tokens_to_row(&tokens, slot_idx) {
            target_rows.push(row);
        }
    }

    flush_current_zone(
        &mut zones,
        &current_zone_key,
        &mut weekday_rows,
        &mut weekend_rows,
    );

    PopCycleFile {
        file_path,
        modloader_path,
        loaded_from_modloader,
        header_comments,
        zones,
    }
}

/// Serialize `PopCycleFile` back into clean, exact 24-column `data/popcycle.dat` text (`\r\n`).
pub fn serialize_popcycle_dat(file: &PopCycleFile) -> String {
    let mut lines = Vec::new();
    for h in &file.header_comments {
        lines.push(h.clone());
    }

    let col_headers = "// #Peds #Cars Dealers Gang Cops Other     Workers Business Clubbers Farmers BeachFolk Parkfolk Casual_Rich Casual_Average Casual_Poor Prozzies Crimimals Golfers Servants Aircrew Entertainers oot_fact Desertfolk Aircrew_runway";

    for zone in &file.zones {
        lines.push(
            "////////////////////////////////////////////////////////////////////////////////////////"
                .to_string(),
        );
        lines.push(format!("// {}", zone.zone_key));
        lines.push(
            "////////////////////////////////////////////////////////////////////////////////////////"
                .to_string(),
        );

        // Weekday
        lines.push("// Weekday".to_string());
        lines.push("//".to_string());
        lines.push(col_headers.to_string());
        for row in &zone.weekday.rows {
            lines.push(format_popcycle_row(row));
        }

        // Weekend
        lines.push(
            "////////////////////////////////////////////////////////////////////////////////////////"
                .to_string(),
        );
        lines.push("// Weekend".to_string());
        lines.push("//".to_string());
        lines.push(col_headers.to_string());
        for row in &zone.weekend.rows {
            lines.push(format_popcycle_row(row));
        }
        lines.push("".to_string());
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

fn format_popcycle_row(r: &PopCycleTimeRow) -> String {
    format!(
        "{:>5} {:>5} {:>7} {:>6} {:>4} {:>5} {:>8} {:>8} {:>8} {:>7} {:>9} {:>8} {:>11} {:>14} {:>11} {:>8} {:>9} {:>7} {:>8} {:>7} {:>12} {:>8} {:>10} {:>14}   // {}",
        r.max_peds,
        r.max_cars,
        r.dealers_pct,
        r.gang_pct,
        r.cops_pct,
        r.other_pct,
        r.workers,
        r.business,
        r.clubbers,
        r.farmers,
        r.beachfolk,
        r.parkfolk,
        r.casual_rich,
        r.casual_average,
        r.casual_poor,
        r.prozzies,
        r.criminals,
        r.golfers,
        r.servants,
        r.aircrew,
        r.entertainers,
        r.oot_fact,
        r.desertfolk,
        r.aircrew_runway,
        TIME_SLOT_LABELS.get(r.slot_index).copied().unwrap_or("")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_serializes_popcycle_snippet() {
        let snippet = "\
// Intro comment
// BUSINESS
// Weekday
// #Peds #Cars Dealers Gang Cops Other     Workers Business Clubbers Farmers BeachFolk Parkfolk Casual_Rich Casual_Average Casual_Poor Prozzies Crimimals Golfers Servants Aircrew Entertainers oot_fact Desertfolk Aircrew_runway
    3     9     100      100 100  100        0        0       15       0       0       0         0            0               35         35        15      0       0         0       0            0      0         0   // Midnight
    5    12     100      100 100  100        0       80       0        0       0       0         0            20              0          0         0       0       0         0       0            0      0         0 // 6am
// Weekend
// #Peds #Cars Dealers Gang Cops Other     Workers Business Clubbers Farmers BeachFolk Parkfolk Casual_Rich Casual_Average Casual_Poor Prozzies Crimimals Golfers Servants Aircrew Entertainers oot_fact Desertfolk Aircrew_runway
    3     9     100     100  100  100        0       0        15       0       0       0        0            0                35       35       15       0       0         0       0            0      0           0          // Midnight
";
        let parsed = parse_popcycle_dat(snippet, "popcycle.dat".into(), None, false);
        assert_eq!(parsed.zones.len(), 1);
        let z = &parsed.zones[0];
        assert_eq!(z.zone_key, "BUSINESS");
        assert_eq!(z.weekday.rows.len(), 2);
        assert_eq!(z.weekend.rows.len(), 1);
        assert_eq!(z.weekday.rows[0].max_peds, 3);
        assert_eq!(z.weekday.rows[0].max_cars, 9);
        assert_eq!(z.weekday.rows[1].max_peds, 5);
        assert_eq!(z.weekday.rows[1].business, 80);
        assert_eq!(z.weekday.rows[1].civilian_sum(), 100);

        let out = serialize_popcycle_dat(&parsed);
        let reparsed = parse_popcycle_dat(&out, "popcycle.dat".into(), None, false);
        assert_eq!(reparsed.zones.len(), 1);
        assert_eq!(reparsed.zones[0].weekday.rows.len(), 2);
        assert_eq!(reparsed.zones[0].weekend.rows.len(), 1);
        assert_eq!(reparsed.zones[0].weekday.rows[1].business, 80);
    }

    #[test]
    fn parses_real_vanilla_popcycle_if_present() {
        let vanilla_path = &crate::file_diff::default_documents_gta_dir().join(r"data\popcycle.dat");
        if !vanilla_path.exists() {
            return;
        }
        let content = std::fs::read_to_string(vanilla_path).expect("read vanilla popcycle.dat");
        let parsed = parse_popcycle_dat(&content, vanilla_path.display().to_string(), None, false);

        assert_eq!(parsed.zones.len(), 20, "Should have all 20 zones: {:?}", parsed.zones.iter().map(|z| &z.zone_key).collect::<Vec<_>>());
        for z in &parsed.zones {
            assert_eq!(z.weekday.rows.len(), 12, "Zone {} weekday row count", z.zone_key);
            assert_eq!(z.weekend.rows.len(), 12, "Zone {} weekend row count", z.zone_key);
        }

        // Verify total rows = 480
        let total_rows: usize = parsed.zones.iter().map(|z| z.weekday.rows.len() + z.weekend.rows.len()).sum();
        assert_eq!(total_rows, 480);
    }
}
