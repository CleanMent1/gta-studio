use serde::{Deserialize, Serialize};

/// Vanilla GTA San Andreas engine limit for `cargrp.dat` (`MAX_NUM_CAR_MODELS_IN_GROUP`).
/// Entries after index 22 (position 24+) are ignored by the unmodded game (famous Euros/Phoenix bug).
pub const CARGRP_VANILLA_LIMIT: usize = 23;

/// Vanilla GTA San Andreas engine limit for `pedgrp.dat` (`CPopulation::m_PedGroups[53][21]`).
/// Entries after index 20 (position 22+) exceed the vanilla per-group array size.
pub const PEDGRP_VANILLA_LIMIT: usize = 21;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataGroupKind {
    Cargrp,
    Pedgrp,
}

impl DataGroupKind {
    pub fn file_name(self) -> &'static str {
        match self {
            DataGroupKind::Cargrp => "cargrp.dat",
            DataGroupKind::Pedgrp => "pedgrp.dat",
        }
    }

    pub fn vanilla_limit(self) -> usize {
        match self {
            DataGroupKind::Cargrp => CARGRP_VANILLA_LIMIT,
            DataGroupKind::Pedgrp => PEDGRP_VANILLA_LIMIT,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataGroupRow {
    /// 0-based line/group index (preserved strictly on save because GTA SA indexes groups by row order).
    pub index: usize,
    /// Original `# ...` comment from the `.dat` file.
    pub comment: String,
    /// Human-friendly PT-BR label derived from the group comment/index.
    pub label_pt: String,
    /// Visual tier category: `"popcycle" | "gang" | "special" | "cheat"`.
    pub category: String,
    /// Optional city tag (`"LS" | "SF" | "LV"`) for `pedgrp.dat` regional rows.
    pub city: Option<String>,
    /// Ordered list of model names (vehicles in `cargrp.dat`, peds in `pedgrp.dat`).
    pub members: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataGroupFile {
    pub kind: DataGroupKind,
    pub file_name: String,
    pub file_path: String,
    pub vanilla_limit: usize,
    pub modloader_path: Option<String>,
    pub loaded_from_modloader: bool,
    pub header_comments: Vec<String>,
    pub groups: Vec<DataGroupRow>,
}

fn classify_group_meta(comment: &str, index: usize, kind: DataGroupKind) -> (String, String, Option<String>) {
    let up = comment.to_ascii_uppercase();

    let city = if up.contains("(SF)") {
        Some("SF".to_string())
    } else if up.contains("(VEGAS)") {
        Some("LV".to_string())
    } else if kind == DataGroupKind::Pedgrp && up.starts_with("POPCYCLE_GROUP_") {
        // Check if this is one of the multi-city popcycle groups (LS is the unlabeled first row)
        if up.contains("WORKERS") && !up.contains("FACTORY")
            || up.contains("BUSINESS")
            || up.contains("CLUBBERS")
            || up.contains("PARKFOLK")
            || up.contains("CASUAL_RICH")
            || up.contains("CASUAL_AVERAGE")
            || up.contains("CASUAL_POOR")
            || up.contains("PROSTITUTES")
            || up.contains("CRIMINALS")
        {
            Some("LS".to_string())
        } else {
            None
        }
    } else {
        None
    };

    if up.contains("GANG 1") && !up.contains("GANG 10") {
        return ("Gangue 1 — Ballas".into(), "gang".into(), None);
    }
    if up.contains("GANG 2") {
        return ("Gangue 2 — Grove Street Families".into(), "gang".into(), None);
    }
    if up.contains("GANG 3") {
        return ("Gangue 3 — Los Santos Vagos".into(), "gang".into(), None);
    }
    if up.contains("GANG 4") {
        return ("Gangue 4 — San Fierro Rifa".into(), "gang".into(), None);
    }
    if up.contains("GANG 5") {
        return ("Gangue 5 — Da Nang Boys".into(), "gang".into(), None);
    }
    if up.contains("GANG 6") {
        return ("Gangue 6 — Máfia Italiana".into(), "gang".into(), None);
    }
    if up.contains("GANG 7") {
        return ("Gangue 7 — Tríades".into(), "gang".into(), None);
    }
    if up.contains("GANG 8") {
        return ("Gangue 8 — Varrio Los Aztecas".into(), "gang".into(), None);
    }
    if up.contains("GANG 9") {
        return ("Gangue 9 (Não usada)".into(), "gang".into(), None);
    }
    if up.contains("GANG 10") {
        return ("Gangue 10 (Não usada)".into(), "gang".into(), None);
    }
    if up.contains("CHEAT1") {
        return ("Cheat 1 — Carros Velhos / Sucata".into(), "cheat".into(), None);
    }
    if up.contains("CHEAT2") {
        return ("Cheat 2 — Carros Esportivos / Rápidos".into(), "cheat".into(), None);
    }
    if up.contains("CHEAT3") {
        return ("Cheat 3 — Tema Ninja (Motos)".into(), "cheat".into(), None);
    }
    if up.contains("CHEAT4") {
        return ("Cheat 4 — Tema Funhouse / Diversão".into(), "cheat".into(), None);
    }
    if up.contains("DEALERS") {
        return ("Traficantes (Dealers)".into(), "special".into(), None);
    }
    if up.contains("BOATS") {
        return ("Barcos & Embarcações".into(), "special".into(), None);
    }
    if up.contains("SHOPKEEPERS") {
        return ("Lojistas (Shopkeepers)".into(), "special".into(), None);
    }
    if up.contains("OFFICE") {
        return ("Trabalhadores de Escritório".into(), "special".into(), None);
    }
    if up.contains("HUSBANDS") {
        return ("Maridos (Casais)".into(), "special".into(), None);
    }
    if up.contains("WIVES") {
        return ("Esposas (Casais)".into(), "special".into(), None);
    }

    let pop_label = if up.contains("OUT_OF_TOWN_FACTORY") {
        "Fábrica / Zona Industrial Rural"
    } else if up.contains("AIRCREW_RUNWAY") {
        "Pista de Aeroporto (Runway)"
    } else if up.contains("AIRCREW") {
        "Equipe de Aeroporto"
    } else if up.contains("WORKERS") {
        "Trabalhadores / Operários"
    } else if up.contains("BUSINESS") {
        "Executivos / Negócios"
    } else if up.contains("CLUBBERS") {
        "Baladeiros / Vida Noturna"
    } else if up.contains("FARMERS") {
        "Fazendeiros / Zona Rural"
    } else if up.contains("BEACHFOLK") {
        "Frequentadores de Praia"
    } else if up.contains("PARKFOLK") {
        "Frequentadores de Parques"
    } else if up.contains("CASUAL_RICH") {
        "Casuais Ricos (Bairros Nobres)"
    } else if up.contains("CASUAL_AVERAGE") {
        "Casuais Médios (Classe Média)"
    } else if up.contains("CASUAL_POOR") {
        "Casuais Pobres (Subúrbio)"
    } else if up.contains("PROSTITUTES") {
        "Prostitutas"
    } else if up.contains("CRIMINALS") {
        "Criminosos"
    } else if up.contains("GOLFERS") {
        "Golfistas (Country Club)"
    } else if up.contains("SERVANTS") {
        "Funcionários / Segurança / Valet"
    } else if up.contains("ENTERTAINERS") {
        "Artistas / Celebridades / DJs"
    } else if up.contains("DESERT_FOLK") {
        "Habitantes do Deserto"
    } else {
        ""
    };

    if !pop_label.is_empty() {
        let with_city = match city.as_deref() {
            Some("SF") => format!("{pop_label} — San Fierro"),
            Some("LV") => format!("{pop_label} — Las Venturas"),
            Some("LS") => format!("{pop_label} — Los Santos"),
            _ => pop_label.to_string(),
        };
        return (with_city, "popcycle".into(), city);
    }

    let fallback = if comment.trim().is_empty() {
        format!("Grupo #{}", index + 1)
    } else {
        comment.trim().to_string()
    };
    (fallback, "special".into(), city)
}

/// Parse `data/cargrp.dat` or `data/pedgrp.dat` preserving exact group order and comments.
pub fn parse_data_group_file(
    raw: &str,
    kind: DataGroupKind,
    file_path: String,
    modloader_path: Option<String>,
    loaded_from_modloader: bool,
) -> DataGroupFile {
    let mut header_comments = Vec::new();
    let mut groups = Vec::new();
    let mut seen_first_group = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') || trimmed.starts_with(';') {
            if !seen_first_group {
                header_comments.push(trimmed.to_string());
            }
            continue;
        }

        seen_first_group = true;
        let (data_part, comment) = match line.find('#') {
            Some(pos) => (&line[..pos], line[pos + 1..].trim().to_string()),
            None => (line, String::new()),
        };

        let members: Vec<String> = data_part
            .split(|c: char| c == ',' || c.is_whitespace())
            .map(|tok| tok.trim())
            .filter(|tok| !tok.is_empty())
            .map(|tok| tok.to_string())
            .collect();

        let idx = groups.len();
        let (label_pt, category, city) = classify_group_meta(&comment, idx, kind);
        groups.push(DataGroupRow {
            index: idx,
            comment,
            label_pt,
            category,
            city,
            members,
        });
    }

    DataGroupFile {
        kind,
        file_name: kind.file_name().to_string(),
        file_path,
        vanilla_limit: kind.vanilla_limit(),
        modloader_path,
        loaded_from_modloader,
        header_comments,
        groups,
    }
}

/// Serialize `DataGroupFile` back to exact GTA San Andreas `cargrp.dat` / `pedgrp.dat` format.
pub fn serialize_data_group_file(file: &DataGroupFile) -> String {
    let mut out = String::new();
    if file.header_comments.is_empty() {
        out.push_str("#\r\n");
        out.push_str(&format!("# file: {}\r\n", file.file_name));
        out.push_str("# edited with GTA Studio\r\n");
        out.push_str("#\r\n");
    } else {
        for h in &file.header_comments {
            out.push_str(h);
            out.push_str("\r\n");
        }
    }
    out.push_str("\r\n");

    for grp in &file.groups {
        let list = grp
            .members
            .iter()
            .map(|m| m.trim())
            .filter(|m| !m.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let comment = grp.comment.trim();
        if comment.is_empty() {
            out.push_str(&format!("{list}\r\n"));
        } else {
            out.push_str(&format!("{list}\t# {comment}\r\n"));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargrp_and_pedgrp_parse_roundtrip_and_detect_overflow() {
        let sample_cargrp = "\
# file: cargrp.dat
# header
stretch, buffalo, elegant, premier, stratum, infernus, cheetah, banshee, freeway, zr350, comet, supergt, fcr900, windsor, jester, elegy, broadway, stafford, huntley, taxi, cabbie, alpha, slamvan, euros, phoenix, emperor\t# POPCYCLE_GROUP_CASUAL_RICH
majestic, tahoma\t# Gang 1 (BALLAS - BLACK)
";
        let parsed = parse_data_group_file(
            sample_cargrp,
            DataGroupKind::Cargrp,
            "data/cargrp.dat".into(),
            None,
            false,
        );
        assert_eq!(parsed.vanilla_limit, 23);
        assert_eq!(parsed.groups.len(), 2);
        assert_eq!(parsed.groups[0].members.len(), 26);
        assert_eq!(parsed.groups[0].members[23], "euros");
        assert_eq!(parsed.groups[1].category, "gang");
        assert_eq!(parsed.groups[1].label_pt, "Gangue 1 — Ballas");

        let serialized = serialize_data_group_file(&parsed);
        let reparsed = parse_data_group_file(
            &serialized,
            DataGroupKind::Cargrp,
            "data/cargrp.dat".into(),
            None,
            false,
        );
        assert_eq!(reparsed.groups.len(), 2);
        assert_eq!(reparsed.groups[0].members, parsed.groups[0].members);
        assert_eq!(reparsed.groups[1].comment, "Gang 1 (BALLAS - BLACK)");
    }
}
