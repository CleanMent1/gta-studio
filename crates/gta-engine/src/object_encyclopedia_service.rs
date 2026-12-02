//! Complete GTA San Andreas Object Encyclopedia & World Placement Intelligence (`gta-engine` / `gta-mcp`).
//!
//! Gives AI agents TOTAL knowledge of all ~14,800+ game objects:
//! - Semantic classification into 24 human-readable categories + PT-BR/EN synonym search
//! - Full `DATA/object.dat` physical/destructible properties parser (mass, breakable, explosive, buoyancy)
//! - IDE flags decoder & TimeObject schedule interpretation
//! - 360° Object Dossier (ID, description, physical bounds in meters, DFF inspection, TXD chain, map placements)
//! - Global IPL placement finder across all text & binary `*_stream*.ipl` archives
//! - World radius spatial scanner (find every object around any `(x, y)` or iconic landmark)

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use gta_formats::{CatalogModel, ModelCategory};
use rw_core::{inspect_dff, measure_dff_bounds};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::director_service::DIRECTOR_LOCATIONS;
use crate::map_ifp_gxt_audio::{map_list_ipls, map_load_ipl};
use crate::workspace::EngineSession;

// =========================================================================
// 1. SEMANTIC TAXONOMY (24 CATEGORIES) & PT-BR <-> EN SYNONYMS
// =========================================================================

#[derive(Debug, Clone, Serialize)]
pub struct ObjectCategoryInfo {
    pub id: &'static str,
    pub label_pt: &'static str,
    pub description: &'static str,
}

pub const OBJECT_SEMANTIC_CATEGORIES: &[ObjectCategoryInfo] = &[
    ObjectCategoryInfo { id: "peds_characters", label_pt: "Personagens & Pedestres", description: "Skins de pedestres, gangues, policiais e personagens da história." },
    ObjectCategoryInfo { id: "vehicles_parts", label_pt: "Veículos & Tuning", description: "Carros, motos, aviões, barcos, helicópteros e peças de tuning (carmods)." },
    ObjectCategoryInfo { id: "weapons_pickups", label_pt: "Armas & Coletáveis", description: "Armas de fogo, brancas, pickups, maletas, mochilas e itens." },
    ObjectCategoryInfo { id: "vegetation_trees", label_pt: "Vegetação, Árvores & Palmeiras", description: "Árvores, palmeiras, arbustos, cactos, flores, grama e vasos." },
    ObjectCategoryInfo { id: "street_lighting", label_pt: "Postes, Luzes & Semáforos", description: "Postes de iluminação, semáforos, faróis de rua e holofotes." },
    ObjectCategoryInfo { id: "street_furniture", label_pt: "Mobiliário Urbano", description: "Bancos de praça, lixeiras, caçambas, hidrantes, cabines telefônicas, parquímetros e pontos de ônibus." },
    ObjectCategoryInfo { id: "signs_billboards", label_pt: "Placas, Outdoors & Letreiros", description: "Outdoors, placas de trânsito, letreiros de lojas, neons e grafites." },
    ObjectCategoryInfo { id: "roads_bridges", label_pt: "Ruas, Pontes & Calçadas", description: "Trechos de asfalto, rodovias, viadutos, pontes, túneis e calçadas." },
    ObjectCategoryInfo { id: "buildings_houses", label_pt: "Casas, Prédios & Estruturas", description: "Casas residenciais, prédios comerciais, arranha-céus, hotéis e garagens." },
    ObjectCategoryInfo { id: "shops_interiors", label_pt: "Lojas, Restaurantes & Interiores", description: "Fachadas e peças internas de lojas (Cluckin' Bell, Burger Shot, Binco, 24/7, Ammu-Nation, bares)." },
    ObjectCategoryInfo { id: "fences_walls", label_pt: "Cercas, Muros & Portões", description: "Muros, grades, cercas de madeira/arame, portões e barreiras." },
    ObjectCategoryInfo { id: "crates_barrels", label_pt: "Caixas, Barris & Containers", description: "Caixas de madeira/metal, barris (inclusive explosivos), pallets e containers." },
    ObjectCategoryInfo { id: "furniture_home", label_pt: "Móveis & Objetos Domésticos", description: "Sofás, mesas, cadeiras, camas, TVs, geladeiras, estantes e escritórios." },
    ObjectCategoryInfo { id: "industrial_docks", label_pt: "Industrial, Docas & Píeres", description: "Guindastes, fábricas, tubulações, tanques, galpões, docas e píeres." },
    ObjectCategoryInfo { id: "beach_water", label_pt: "Praia, Mar & Náutico", description: "Guarda-sóis, espreguiçadeiras, salva-vidas, píer turístico, bóias e barcos estáticos." },
    ObjectCategoryInfo { id: "military_airport", label_pt: "Militar & Aeroportos", description: "Hangares, torres de controle, radares, pistas, veículos militares e Área 69." },
    ObjectCategoryInfo { id: "casino_neon", label_pt: "Cassinos & Neon (Las Venturas)", description: "Cassinos, fachadas iluminadas, caça-níqueis, mesas de pôquer e letreiros de Vegas." },
    ObjectCategoryInfo { id: "rural_farm", label_pt: "Rural, Deserto & Terreno", description: "Celeiros, moinhos, silos, pedras, rochas, montanhas e pontes de madeira." },
    ObjectCategoryInfo { id: "stunts_ramps", label_pt: "Rampas & Obstáculos de Stunt", description: "Rampas de salto, pistas acrobáticas, cones e barreiras de corrida." },
    ObjectCategoryInfo { id: "time_night_objects", label_pt: "Objetos Noturnos/Horário (TOBJ)", description: "Objetos com `time_on`/`time_off` (janelas iluminadas, luzes noturnas, néons)." },
    ObjectCategoryInfo { id: "animated_objects", label_pt: "Objetos Animados (ANIM)", description: "Objetos com animação `.ifp` própria (cataventos, portas, bandeiras, etc.)." },
    ObjectCategoryInfo { id: "lod_distant", label_pt: "LOD (Malhas de Longa Distância)", description: "Modelos simplificados exibidos à longa distância (`LOD*`)." },
    ObjectCategoryInfo { id: "dynamic_breakable", label_pt: "Props Dinâmicos / Quebráveis", description: "Objetos com física em `DATA/object.dat` que podem ser derrubados, quebrados ou explodidos." },
    ObjectCategoryInfo { id: "misc_props", label_pt: "Outros Objetos & Props", description: "Props variados e estruturas específicas de cenário." },
];

const SYNONYM_GROUPS: &[&[&str]] = &[
    &["arvore", "árvore", "arvores", "árvores", "tree", "veg_", "bush", "arbusto", "floresta", "planta", "plant"],
    &["palmeira", "palmeiras", "palm", "coqueiro"],
    &["poste", "postes", "lamp", "lamppost", "streetlight", "iluminacao", "luz", "light"],
    &["semaforo", "semáforo", "sinal", "trafficlight", "traffic"],
    &["lixeira", "lixo", "cacamba", "caçamba", "bin", "trash", "dumpster", "garbage", "rubbish"],
    &["banco", "bancos", "bench", "parkbench"],
    &["placa", "placas", "sign", "roadsign", "streetname", "letreiro"],
    &["outdoor", "outdoors", "billboard", "billbd", "propaganda", "painel", "poster"],
    &["cerca", "cercas", "muro", "muros", "grade", "fence", "wall", "gate", "portao", "portão", "barrier"],
    &["caixa", "caixas", "crate", "box", "pallet", "container", "contêiner"],
    &["barril", "barris", "explosivo", "explosivos", "barrel", "drum", "gas", "fuel", "tank"],
    &["casa", "casas", "house", "home", "shack", "mansion", "mansao", "mansão", "bungalow", "motel"],
    &["predio", "prédio", "predios", "prédios", "edificio", "build", "tower", "office", "apart", "hotel", "skyscraper"],
    &["loja", "lojas", "shop", "store", "market", "cluckin", "burger", "pizza", "binco", "ammu", "barber", "247"],
    &["rua", "ruas", "estrada", "asfalto", "road", "street", "highway", "freeway", "pavement", "sidewalk", "calcada", "calçada"],
    &["ponte", "pontes", "viaduto", "bridge", "overpass", "tunnel", "tunel", "túnel"],
    &["sofa", "sofá", "couch", "poltrona", "armchair"],
    &["cadeira", "cadeiras", "chair", "stool", "banqueta"],
    &["mesa", "mesas", "table", "desk", "balcao", "balcão", "counter"],
    &["cama", "bed", "colchao", "mattress"],
    &["tv", "televisao", "televisão", "monitor", "computador", "pc", "fridge", "geladeira", "fogao", "stove"],
    &["hidrante", "hydrant", "firehydrant"],
    &["cabine", "telefone", "phonebooth", "phone", "payphone"],
    &["praia", "beach", "umbrella", "guarda-sol", "pier", "cais", "doca", "dock", "boat", "barco"],
    &["rampa", "rampas", "ramp", "jump", "stunt", "cone", "cones"],
    &["pedra", "rocha", "rock", "boulder", "cliff", "montanha", "mountain", "hill"],
    &["cassino", "casino", "neon", "vegas", "slot", "poker", "roulette"],
    &["maleta", "briefcase", "mochila", "backpack", "bag", "dinheiro", "money", "cash"],
    &["militar", "military", "army", "radar", "hangar", "airport", "aeroporto", "aviao", "avião", "plane"],
    &["hospital", "policia", "polícia", "police", "delegacia", "bombeiro", "firestation"],
    &["favela", "gueto", "grove", "ganton", "idlewood", "gang", "graffiti", "tag"],
    &["guindaste", "crane", "fabrica", "fábrica", "factory", "warehouse", "galpao", "galpão"],
];

fn expand_query_tokens(query: &str) -> Vec<Vec<String>> {
    let mut groups = Vec::new();
    for raw in query.split_whitespace() {
        let tok = raw.trim().to_ascii_lowercase();
        if tok.is_empty() {
            continue;
        }
        let mut alts = vec![tok.clone()];
        for syn in SYNONYM_GROUPS {
            if syn.iter().any(|&s| s == tok || (tok.len() >= 4 && s.contains(&tok))) {
                for &s in *syn {
                    if !alts.iter().any(|a| a == s) {
                        alts.push(s.to_string());
                    }
                }
            }
        }
        groups.push(alts);
    }
    groups
}

/// Classify any GTA SA `CatalogModel` into a primary semantic category and generate a clear PT-BR description.
pub fn classify_object_semantics(
    m: &CatalogModel,
    dynamic_info: Option<&ObjectDatEntry>,
) -> (&'static str, String) {
    let n = m.model_name.to_ascii_lowercase();
    let t = m.txd_name.to_ascii_lowercase();
    let reg = m.region.to_ascii_lowercase();
    let combined = format!("{n} {t} {reg}");

    if m.category == ModelCategory::Ped {
        let ptype = m.ped_type.as_deref().unwrap_or("Pedestre");
        return (
            "peds_characters",
            format!("Personagem/Pedestre ({ptype}) — modelo `{}`", m.model_name),
        );
    }
    if m.category == ModelCategory::Vehicle || m.category == ModelCategory::VehMod {
        let label = m.game_display_name.as_deref().unwrap_or(&m.model_name);
        let kind = if m.category == ModelCategory::VehMod {
            "Peça de tuning (carmods)"
        } else {
            m.veh_type.as_deref().unwrap_or("Veículo")
        };
        return ("vehicles_parts", format!("{kind}: {label}"));
    }
    if m.category == ModelCategory::Weapon {
        return (
            "weapons_pickups",
            format!("Arma / Equipamento: `{}`", m.model_name),
        );
    }
    if n.starts_with("lod") || n.contains("_lod") {
        return (
            "lod_distant",
            format!("Malha LOD de longa distância ({}) em {}", m.model_name, m.macro_zone),
        );
    }
    if m.category == ModelCategory::AnimObject {
        return (
            "animated_objects",
            format!(
                "Objeto animado ({}) usando IFP `{}`",
                m.model_name,
                m.anim_file.as_deref().unwrap_or("desconhecido")
            ),
        );
    }
    if m.category == ModelCategory::TimeObject {
        return (
            "time_night_objects",
            format!(
                "Objeto com horário ({}:00–{}:00) em {} — geralmente iluminação/janela noturna",
                m.time_on.unwrap_or(20),
                m.time_off.unwrap_or(6),
                m.macro_zone
            ),
        );
    }

    let contains_any = |keys: &[&str]| keys.iter().any(|k| combined.contains(k));

    let (cat, role) = if contains_any(&["palm", "tree", "veg_", "bush", "cactus", "fern", "shrub", "hedge", "flower", "grass", "ivy", "weed", "plant", "cypress", "pine", "oak"]) {
        ("vegetation_trees", "Vegetação / árvore / arbusto")
    } else if contains_any(&["lamppost", "streetlight", "lampost", "trafficlight", "traff", "streetlamp", "floodlight", "bollardlight", "lampp"]) {
        ("street_lighting", "Poste de iluminação / semáforo / luz de rua")
    } else if contains_any(&["bench", "bin1", "bin_", "trash", "dumpster", "rubbish", "hydrant", "phonebooth", "payphone", "busstop", "parkingmeter", "postbox", "mailbox", "newsstand", "vending", "sprunk", "vendmach"]) {
        ("street_furniture", "Mobiliário urbano (banco, lixeira, hidrante, cabine ou máquina)")
    } else if contains_any(&["billbd", "billboard", "sign", "neon", "graffiti", "tag_", "poster", "advert", "hoard", "banner", "plaque"]) {
        ("signs_billboards", "Placa, outdoor, letreiro ou propaganda")
    } else if contains_any(&["crate", "barrel", "drum", "pallet", "container", "cargobox", "explos", "propane", "gasbottle", "ammo_box", "briefcase", "kmb_packet"]) {
        ("crates_barrels", "Caixa, barril, pallet ou container de carga")
    } else if contains_any(&["fence", "gate", "wall", "barrier", "bollard", "railing", "hedgewall", "chainlink", "barbed"]) {
        ("fences_walls", "Cerca, muro, grade ou portão")
    } else if contains_any(&["sofa", "couch", "chair", "stool", "table", "desk", "bed", "mattress", "tv_", "fridge", "stove", "cabinet", "shelf", "bookshelf", "lamp_table", "toilet", "sink", "bathtub", "wardrobe", "pc_", "comp_"]) {
        ("furniture_home", "Móvel ou objeto doméstico/de escritório")
    } else if contains_any(&["ramp", "stunt", "jump", "cone", "roadblock", "loop_"]) {
        ("stunts_ramps", "Rampa, cone ou obstáculo de stunt/corrida")
    } else if contains_any(&["beach", "umbrella", "sunbed", "lifeguard", "surf", "buoy", "pier", "jetty", "marina", "boat"]) {
        ("beach_water", "Estrutura de praia, píer, marina ou náutica")
    } else if contains_any(&["airport", "hangar", "runway", "radar", "army", "military", "area51", "a51_", "missile", "sam_", "jet", "plane", "heli"]) {
        ("military_airport", "Estrutura militar, base secreta ou aeroporto")
    } else if contains_any(&["casino", "caligula", "fourdragon", "pirate", "camel", "visage", "excalibur", "slotmach", "poker", "roulette", "vgs_", "vegas"]) && contains_any(&["casino", "neon", "sign", "slot", "poker", "strip", "hotel"]) {
        ("casino_neon", "Estrutura de cassino, hotel ou néon de Las Venturas")
    } else if contains_any(&["cluckin", "burger", "pizza", "binco", "suburban", "prolaps", "zip_", "victim", "didier", "ammu", "barber", "tattoo", "247", "shop", "store", "diner", "bar_", "club", "gym", "int_"]) {
        ("shops_interiors", "Loja, restaurante, comércio ou peça de interior")
    } else if contains_any(&["crane", "factory", "refinery", "silo", "warehouse", "dock", "pipe", "chimney", "oil", "quarry", "industrial", "ind_"]) {
        ("industrial_docks", "Estrutura industrial, fábrica, doca ou guindaste")
    } else if contains_any(&["road", "street", "highway", "freeway", "bridge", "overpass", "tunnel", "junction", "pave", "sidewalk", "curb", "kerb", "track", "rail"]) {
        ("roads_bridges", "Trecho de rua, estrada, ponte, viaduto ou calçada")
    } else if contains_any(&["barn", "farm", "hay", "windmill", "rock", "boulder", "cliff", "canyon", "desert", "mount", "hill", "ranch", "cabin"]) {
        ("rural_farm", "Estrutura rural, fazenda, rocha ou terreno natural")
    } else if contains_any(&["house", "home", "shack", "mansion", "apart", "motel", "hotel", "tower", "office", "build", "block", "garage", "roof", "skyscr", "condo", "villa", "civic", "church", "hosp", "police"]) {
        ("buildings_houses", "Edificação, casa, prédio ou garagem")
    } else if dynamic_info.is_some() {
        ("dynamic_breakable", "Prop dinâmico físico (definido em object.dat)")
    } else {
        ("misc_props", "Objeto / prop de cenário")
    };

    let mut desc = format!("{role} — região {} ({})", m.region, m.macro_zone);
    if let Some(di) = dynamic_info {
        desc.push_str(&format!(" | Físico (massa {:.0}kg, {})", di.mass, di.damage_effect_label));
    }
    (cat, desc)
}

pub fn decode_ide_flags(flags: u32) -> Vec<&'static str> {
    let mut out = Vec::new();
    if flags & 0x0000_0001 != 0 { out.push("WET_ROAD_EFFECT"); }
    if flags & 0x0000_0004 != 0 { out.push("DRAW_LAST_ALPHA"); }
    if flags & 0x0000_0008 != 0 { out.push("ADDITIVE_ALPHA"); }
    if flags & 0x0000_0010 != 0 { out.push("NO_ZBUFFER_WRITE"); }
    if flags & 0x0000_0040 != 0 { out.push("NO_SHADOWS"); }
    if flags & 0x0000_0080 != 0 { out.push("NO_BACKFACE_CULL"); }
    if flags & 0x0000_0100 != 0 { out.push("BREAKABLE_GLASS_LIGHT"); }
    if flags & 0x0000_0200 != 0 { out.push("BREAKABLE_GLASS_STRONG"); }
    if flags & 0x0000_0400 != 0 { out.push("GARAGE_DOOR"); }
    if flags & 0x0000_0800 != 0 { out.push("CLUMP_MULTI_PART"); }
    if flags & 0x0000_4000 != 0 { out.push("IS_TREE_SWAY"); }
    if flags & 0x0000_8000 != 0 { out.push("IS_PALM_SWAY"); }
    if flags & 0x0020_0000 != 0 { out.push("NO_FADE"); }
    out
}

// =========================================================================
// 2. DATA/OBJECT.DAT PARSER (PHYSICAL / BREAKABLE / EXPLOSIVE OBJECTS)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectDatEntry {
    pub model_name: String,
    pub mass: f32,
    pub turn_mass: f32,
    pub air_resistance: f32,
    pub elasticity: f32,
    pub buoyancy: f32,
    pub uproot_limit: f32,
    pub col_damage_multiplier: f32,
    pub col_damage_effect: u32,
    pub damage_effect_label: String,
    pub special_col_response: u32,
    pub camera_avoid: bool,
    pub causes_explosion: bool,
}

fn damage_effect_name(code: u32) -> &'static str {
    match code {
        0 => "Sem efeito especial",
        1 => "Muda modelo ao quebrar",
        20 => "Quebra / despedaça em fragmentos",
        21 => "Quebra e mantém parte fixa",
        200 => "Esmaga / amassa ao impacto",
        202 => "Quebra em estilhaços de vidro",
        _ => "Efeito físico especial",
    }
}

pub fn load_object_dat_map(gta_root: Option<&Path>) -> HashMap<String, ObjectDatEntry> {
    let mut map = HashMap::new();
    let Some(root) = gta_root else {
        return map;
    };
    let path = root.join("data").join("object.dat");
    let Ok(text) = fs::read_to_string(&path) else {
        return map;
    };
    for raw_line in text.lines() {
        let line = raw_line.split(';').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('*') || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line
            .split(|c: char| c == ',' || c.is_ascii_whitespace())
            .filter(|s| !s.is_empty())
            .collect();
        if cols.len() < 11 {
            continue;
        }
        let name = cols[0].to_string();
        let mass = cols[1].parse::<f32>().unwrap_or(0.0);
        let turn_mass = cols[2].parse::<f32>().unwrap_or(0.0);
        let air_resistance = cols[3].parse::<f32>().unwrap_or(0.99);
        let elasticity = cols[4].parse::<f32>().unwrap_or(0.0);
        let buoyancy = cols[5].parse::<f32>().unwrap_or(50.0);
        let uproot_limit = cols[6].parse::<f32>().unwrap_or(0.0);
        let col_damage_multiplier = cols[7].parse::<f32>().unwrap_or(1.0);
        let col_damage_effect = cols[8].parse::<u32>().unwrap_or(0);
        let special_col_response = cols[9].parse::<u32>().unwrap_or(0);
        let camera_avoid = cols[10].parse::<u32>().unwrap_or(0) != 0;
        let causes_explosion = cols.get(11).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0) != 0;

        let entry = ObjectDatEntry {
            model_name: name.clone(),
            mass,
            turn_mass,
            air_resistance,
            elasticity,
            buoyancy,
            uproot_limit,
            col_damage_multiplier,
            col_damage_effect,
            damage_effect_label: if causes_explosion {
                "EXPLOSIVO ao receber dano!".to_string()
            } else {
                damage_effect_name(col_damage_effect).to_string()
            },
            special_col_response,
            camera_avoid,
            causes_explosion,
        };
        map.insert(name.to_ascii_lowercase(), entry);
    }
    map
}

fn nearest_landmark_label(x: f32, y: f32) -> String {
    let mut best = ("San Andreas", f32::INFINITY);
    for loc in DIRECTOR_LOCATIONS {
        let d = (loc.anchor_pos[0] - x).hypot(loc.anchor_pos[1] - y);
        if d < best.1 {
            best = (loc.name, d);
        }
    }
    if best.1 < 350.0 {
        format!("perto de {} (~{:.0}m)", best.0, best.1)
    } else if y > 600.0 && x > 600.0 {
        "Las Venturas".to_string()
    } else if x < -1000.0 && y > -800.0 {
        "San Fierro".to_string()
    } else if y < -800.0 && x > 0.0 {
        "Los Santos".to_string()
    } else if y > 600.0 {
        "Deserto (Bone/Tierra Robada)".to_string()
    } else {
        "Interior / Countryside".to_string()
    }
}

// =========================================================================
// 3. TOOL 1: SEMANTIC SEARCH OVER ALL ~14,800+ GAME OBJECTS
// =========================================================================

pub fn objects_semantic_search(
    session: &EngineSession,
    query: Option<&str>,
    semantic_category: Option<&str>,
    region: Option<&str>,
    only_placed: bool,
    only_dynamic: bool,
    exclude_lod: bool,
    min_instances: usize,
    include_bounds: bool,
    limit: usize,
) -> Value {
    let obj_dat = load_object_dat_map(session.gta_root.as_deref());
    let token_groups = query.map(expand_query_tokens).unwrap_or_default();
    let cat_q = semantic_category.map(|s| s.trim().to_ascii_lowercase());
    let reg_q = region.map(|s| s.trim().to_ascii_lowercase());
    let cap = limit.clamp(1, 200);

    let mut matches: Vec<(i32, Value)> = Vec::new();

    for m in &session.catalog.models {
        let low_name = m.model_name.to_ascii_lowercase();
        let dyn_entry = obj_dat.get(&low_name);
        let (sem_cat, desc_pt) = classify_object_semantics(m, dyn_entry);

        if exclude_lod && sem_cat == "lod_distant" && cat_q.as_deref() != Some("lod_distant") {
            continue;
        }
        if only_placed && m.ipl_instance_count == 0 {
            continue;
        }
        if min_instances > 0 && m.ipl_instance_count < min_instances {
            continue;
        }
        if only_dynamic && dyn_entry.is_none() {
            continue;
        }
        if let Some(ref cq) = cat_q {
            if !cq.is_empty() && cq != "all" && sem_cat != cq.as_str() {
                continue;
            }
        }
        if let Some(ref rq) = reg_q {
            if !rq.is_empty() {
                let reg_hit = m.region.to_ascii_lowercase().contains(rq)
                    || m.macro_zone.to_ascii_lowercase().contains(rq)
                    || m.ipl_regions.iter().any(|r| r.to_ascii_lowercase().contains(rq));
                if !reg_hit {
                    continue;
                }
            }
        }

        // Token-group matching (AND across words, OR across synonyms within each word!)
        let mut score = 0i32;
        if !token_groups.is_empty() {
            let id_str = m.id.to_string();
            let hay = format!(
                "{} {} {} {} {} {} {}",
                id_str,
                low_name,
                m.txd_name.to_ascii_lowercase(),
                m.game_display_name.as_deref().unwrap_or("").to_ascii_lowercase(),
                sem_cat,
                desc_pt.to_ascii_lowercase(),
                m.macro_zone.to_ascii_lowercase()
            );
            let mut all_ok = true;
            for grp in &token_groups {
                if id_str == grp[0] {
                    score += 100;
                    continue;
                }
                if low_name == grp[0] {
                    score += 90;
                    continue;
                }
                if grp.iter().any(|alt| hay.contains(alt.as_str())) {
                    score += if low_name.contains(&grp[0]) { 30 } else { 12 };
                } else {
                    all_ok = false;
                    break;
                }
            }
            if !all_ok {
                continue;
            }
        }

        if m.ipl_instance_count > 0 {
            score += (m.ipl_instance_count.min(40) as i32) / 2;
        }
        if dyn_entry.is_some() {
            score += 5;
        }

        let bounds = if include_bounds && matches.len() < cap {
            session
                .find_entry_bytes(&format!("{}.dff", m.model_name))
                .ok()
                .and_then(|(b, _)| measure_dff_bounds(&b))
        } else {
            None
        };

        matches.push((
            score,
            json!({
                "id": m.id,
                "model_name": m.model_name,
                "txd_name": m.txd_name,
                "display_name": m.game_display_name,
                "ide_category": format!("{:?}", m.category),
                "semantic_category": sem_cat,
                "description_pt": desc_pt,
                "region": m.region,
                "macro_zone": m.macro_zone,
                "source_ide": m.source_ide,
                "draw_distance": m.draw_distance,
                "ipl_instance_count": m.ipl_instance_count,
                "ipl_regions": m.ipl_regions,
                "time_on": m.time_on,
                "time_off": m.time_off,
                "is_dynamic": dyn_entry.is_some(),
                "causes_explosion": dyn_entry.map(|d| d.causes_explosion).unwrap_or(false),
                "bounds_m": bounds,
            }),
        ));
    }

    matches.sort_by(|a, b| b.0.cmp(&a.0));
    let total_matched = matches.len();
    let items: Vec<Value> = matches.into_iter().take(cap).map(|(_, v)| v).collect();

    json!({
        "query": query,
        "semantic_category": semantic_category,
        "region": region,
        "total_matched": total_matched,
        "returned": items.len(),
        "objects": items,
    })
}

// =========================================================================
// 4. TOOL 2: FULL 360° OBJECT DOSSIER (BY ID OR MODEL NAME)
// =========================================================================

pub fn object_dossier(
    session: &EngineSession,
    identifier: &str,
    include_placements: bool,
    max_placements: usize,
) -> Result<Value, String> {
    let q = identifier.trim();
    if q.is_empty() {
        return Err("Informe `identifier` (ID numérico ou nome do modelo).".to_string());
    }
    let id_num = q.parse::<u32>().ok();
    let clean_name = q.strip_suffix(".dff").or_else(|| q.strip_suffix(".DFF")).unwrap_or(q);

    let model = session
        .catalog
        .models
        .iter()
        .find(|m| {
            id_num.map(|id| m.id == id).unwrap_or(false)
                || m.model_name.eq_ignore_ascii_case(clean_name)
        })
        .ok_or_else(|| format!("Objeto '{identifier}' não encontrado no catálogo do GTA."))?;

    let obj_dat = load_object_dat_map(session.gta_root.as_deref());
    let dyn_info = obj_dat.get(&model.model_name.to_ascii_lowercase());
    let (sem_cat, desc_pt) = classify_object_semantics(model, dyn_info);

    let txd_rel = session.resolve_txd_relations(&model.txd_name);

    // DFF inspection + 3D bounds (when workspace is open)
    let (dff_source, dff_insp, bounds_m) = match session.find_entry_bytes(&format!("{}.dff", model.model_name)) {
        Ok((bytes, src)) => (
            Some(src),
            inspect_dff(&bytes).ok(),
            measure_dff_bounds(&bytes),
        ),
        Err(_) => (None, None, None),
    };

    let placements_report = if include_placements && session.gta_root.is_some() {
        object_find_placements(session, &model.model_name, None, max_placements).ok()
    } else {
        None
    };

    Ok(json!({
        "id": model.id,
        "model_name": model.model_name,
        "txd_name": model.txd_name,
        "display_name": model.game_display_name,
        "ide_category": format!("{:?}", model.category),
        "semantic_category": sem_cat,
        "description_pt": desc_pt,
        "source_ide": model.source_ide,
        "region": model.region,
        "macro_zone": model.macro_zone,
        "draw_distance": model.draw_distance,
        "flags_raw": model.flags,
        "flags_decoded": decode_ide_flags(model.flags.unwrap_or(0)),
        "time_on": model.time_on,
        "time_off": model.time_off,
        "ped_type": model.ped_type,
        "veh_type": model.veh_type,
        "veh_class": model.veh_class,
        "handling_id": model.handling_id,
        "anim_file": model.anim_file,
        "anim_group": model.anim_group,
        "physical_object_dat": dyn_info,
        "bounds_3d_meters": bounds_m,
        "dff_source": dff_source,
        "dff_inspection": dff_insp,
        "txd_relations": txd_rel,
        "ipl_summary": {
            "indexed_instance_count": model.ipl_instance_count,
            "ipl_regions": model.ipl_regions,
        },
        "placements": placements_report,
    }))
}

// =========================================================================
// 5. TOOL 3: GLOBAL PLACEMENT FINDER (ALL IPLs: TEXT + BINARY STREAMS)
// =========================================================================

pub fn object_find_placements(
    session: &EngineSession,
    identifier: &str,
    region_filter: Option<&str>,
    limit: usize,
) -> Result<Value, String> {
    let _ = session.require_gta_root()?;
    let q = identifier.trim();
    let id_num = q.parse::<u32>().ok();
    let clean_name = q.strip_suffix(".dff").or_else(|| q.strip_suffix(".DFF")).unwrap_or(q);

    // Resolve canonical ID & name from catalog if present
    let cat_match = session.catalog.models.iter().find(|m| {
        id_num.map(|id| m.id == id).unwrap_or(false)
            || m.model_name.eq_ignore_ascii_case(clean_name)
    });
    let target_id = cat_match.map(|m| m.id).or(id_num);
    let target_name_low = cat_match
        .map(|m| m.model_name.to_ascii_lowercase())
        .unwrap_or_else(|| clean_name.to_ascii_lowercase());

    // Narrow candidate IPLs when we know the model's regions (massive speedup!), unless region_filter overrides
    let all_ipls = map_list_ipls(session, region_filter)?;
    let hint_regions: HashSet<String> = if region_filter.is_some() {
        HashSet::new()
    } else {
        cat_match
            .map(|m| m.ipl_regions.iter().map(|r| r.to_ascii_lowercase()).collect())
            .unwrap_or_default()
    };

    let candidate_ipls: Vec<_> = if !hint_regions.is_empty() {
        let filtered: Vec<_> = all_ipls
            .iter()
            .filter(|src| {
                let r = src.region.to_ascii_lowercase();
                hint_regions.iter().any(|h| r == *h || r.starts_with(h))
            })
            .cloned()
            .collect();
        if filtered.is_empty() { all_ipls } else { filtered }
    } else {
        all_ipls
    };

    let cap = limit.clamp(1, 500);
    let mut total_found = 0usize;
    let mut by_region: BTreeMap<String, usize> = BTreeMap::new();
    let mut placements = Vec::new();

    for src in &candidate_ipls {
        if let Ok((_, insts)) = map_load_ipl(session, &src.key) {
            for inst in insts {
                let hit = target_id.map(|id| inst.id == id).unwrap_or(false)
                    || inst.model_name.eq_ignore_ascii_case(&target_name_low);
                if !hit {
                    continue;
                }
                total_found += 1;
                *by_region.entry(src.region.clone()).or_insert(0) += 1;
                if placements.len() < cap {
                    placements.push(json!({
                        "id": inst.id,
                        "model_name": inst.model_name,
                        "pos": inst.pos,
                        "rot_quat": inst.rot,
                        "interior": inst.interior,
                        "lod_index": inst.lod,
                        "ipl_label": src.label,
                        "ipl_key": src.key,
                        "region": src.region,
                        "macro_zone": src.macro_zone,
                        "location_hint": nearest_landmark_label(inst.pos[0], inst.pos[1]),
                    }));
                }
            }
        }
    }

    Ok(json!({
        "query": identifier,
        "resolved_id": target_id,
        "resolved_model": cat_match.map(|m| m.model_name.as_str()).unwrap_or(clean_name),
        "ipls_scanned": candidate_ipls.len(),
        "total_placements_found": total_found,
        "returned": placements.len(),
        "counts_by_region": by_region,
        "placements": placements,
    }))
}

// =========================================================================
// 6. TOOL 4: WORLD RADIUS SPATIAL SCANNER (WHAT EXISTS AROUND ANY POINT)
// =========================================================================

pub fn world_query_radius(
    session: &EngineSession,
    x: Option<f32>,
    y: Option<f32>,
    landmark: Option<&str>,
    radius: f32,
    region_hint: Option<&str>,
    semantic_category: Option<&str>,
    exclude_lod: bool,
    limit: usize,
) -> Result<Value, String> {
    let _ = session.require_gta_root()?;

    let (cx, cy, resolved_reg, resolved_label) = if let (Some(px), Some(py)) = (x, y) {
        (px, py, region_hint.map(|s| s.to_string()), nearest_landmark_label(px, py))
    } else if let Some(lm) = landmark {
        let q = lm.trim().to_ascii_lowercase();
        let loc = DIRECTOR_LOCATIONS
            .iter()
            .find(|l| {
                l.id.to_ascii_lowercase().contains(&q)
                    || l.name.to_ascii_lowercase().contains(&q)
                    || l.region.to_ascii_lowercase() == q
            })
            .ok_or_else(|| {
                format!("Localidade '{lm}' não reconhecida. Informe coordenadas `(x, y)` ou uma localidade de `gta://director/locations`.")
            })?;
        (
            loc.anchor_pos[0],
            loc.anchor_pos[1],
            region_hint.map(|s| s.to_string()).or_else(|| Some(loc.region.to_string())),
            loc.name.to_string(),
        )
    } else {
        return Err("Informe coordenadas `(x, y)` ou `landmark` (ex.: 'Grove Street', 'Pier 69').".to_string());
    };

    let r = radius.clamp(5.0, 400.0);
    let cap = limit.clamp(1, 300);
    let obj_dat = load_object_dat_map(session.gta_root.as_deref());
    let model_by_id: HashMap<u32, &CatalogModel> =
        session.catalog.models.iter().map(|m| (m.id, m)).collect();

    // Choose IPLs: use region_hint if given, else scan all IPLs in matching macro quadrant
    let ipls = if let Some(ref rh) = resolved_reg {
        let list = map_list_ipls(session, Some(rh))?;
        if list.is_empty() { map_list_ipls(session, None)? } else { list }
    } else {
        // Infer macro prefix from GTA SA coordinates for fast scanning
        let all = map_list_ipls(session, None)?;
        let prefix = if cx < -900.0 && cy > -1200.0 {
            Some("sf")
        } else if cy > 500.0 && cx > 600.0 {
            Some("vegas")
        } else if cy < -600.0 && cx > -200.0 {
            Some("la")
        } else {
            None
        };
        if let Some(pf) = prefix {
            all.into_iter()
                .filter(|s| {
                    let lr = s.region.to_ascii_lowercase();
                    lr.starts_with(pf) || lr.starts_with("count")
                })
                .collect()
        } else {
            all
        }
    };

    let cat_filter = semantic_category.map(|s| s.trim().to_ascii_lowercase());
    let mut hits: Vec<(f32, Value)> = Vec::new();
    let mut category_counts: BTreeMap<&'static str, usize> = BTreeMap::new();

    for src in &ipls {
        if let Ok((_, insts)) = map_load_ipl(session, &src.key) {
            for inst in insts {
                let dist = (inst.pos[0] - cx).hypot(inst.pos[1] - cy);
                if dist > r {
                    continue;
                }
                let cat_m = model_by_id.get(&inst.id).copied();
                let dyn_e = obj_dat.get(&inst.model_name.to_ascii_lowercase());
                let (sem_cat, desc_pt) = if let Some(cm) = cat_m {
                    classify_object_semantics(cm, dyn_e)
                } else if inst.model_name.to_ascii_lowercase().starts_with("lod") {
                    ("lod_distant", "Malha LOD de longa distância".to_string())
                } else {
                    ("misc_props", "Objeto de mapa".to_string())
                };

                if exclude_lod && sem_cat == "lod_distant" {
                    continue;
                }
                if let Some(ref cf) = cat_filter {
                    if !cf.is_empty() && cf != "all" && sem_cat != cf.as_str() {
                        continue;
                    }
                }

                *category_counts.entry(sem_cat).or_insert(0) += 1;
                hits.push((
                    dist,
                    json!({
                        "distance_m": (dist * 10.0).round() / 10.0,
                        "id": inst.id,
                        "model_name": inst.model_name,
                        "txd_name": inst.txd_name,
                        "semantic_category": sem_cat,
                        "description_pt": desc_pt,
                        "pos": inst.pos,
                        "interior": inst.interior,
                        "is_dynamic": dyn_e.is_some(),
                        "causes_explosion": dyn_e.map(|d| d.causes_explosion).unwrap_or(false),
                        "ipl_label": src.label,
                        "region": src.region,
                    }),
                ));
            }
        }
    }

    hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let total_in_radius = hits.len();
    let objects: Vec<Value> = hits.into_iter().take(cap).map(|(_, v)| v).collect();

    Ok(json!({
        "center": [cx, cy],
        "location_label": resolved_label,
        "radius_m": r,
        "ipls_scanned": ipls.len(),
        "total_objects_in_radius": total_in_radius,
        "returned": objects.len(),
        "counts_by_semantic_category": category_counts,
        "objects": objects,
    }))
}

// =========================================================================
// 7. TOOL 5: ENCYCLOPEDIA OVERVIEW STATS & TAXONOMY RESOURCE
// =========================================================================

pub fn objects_encyclopedia_stats(session: &EngineSession) -> Value {
    let obj_dat = load_object_dat_map(session.gta_root.as_deref());
    let mut by_sem_cat: BTreeMap<&'static str, (usize, Vec<String>)> = BTreeMap::new();
    let mut by_macro_zone: BTreeMap<String, usize> = BTreeMap::new();
    let mut placed_models = 0usize;
    let mut dynamic_models = 0usize;
    let mut explosive_models = Vec::new();
    let mut time_objects = 0usize;

    for m in &session.catalog.models {
        let dyn_e = obj_dat.get(&m.model_name.to_ascii_lowercase());
        let (sem_cat, _) = classify_object_semantics(m, dyn_e);
        let entry = by_sem_cat.entry(sem_cat).or_insert_with(|| (0, Vec::new()));
        entry.0 += 1;
        if entry.1.len() < 5 {
            entry.1.push(format!("{} (#{})", m.model_name, m.id));
        }
        *by_macro_zone.entry(m.macro_zone.clone()).or_insert(0) += 1;
        if m.ipl_instance_count > 0 {
            placed_models += 1;
        }
        if let Some(d) = dyn_e {
            dynamic_models += 1;
            if d.causes_explosion {
                explosive_models.push(format!("{} (#{})", m.model_name, m.id));
            }
        }
        if m.category == ModelCategory::TimeObject {
            time_objects += 1;
        }
    }

    let categories_summary: Vec<Value> = OBJECT_SEMANTIC_CATEGORIES
        .iter()
        .map(|c| {
            let (count, samples) = by_sem_cat.get(c.id).cloned().unwrap_or((0, Vec::new()));
            json!({
                "id": c.id,
                "label_pt": c.label_pt,
                "description": c.description,
                "count": count,
                "examples": samples,
            })
        })
        .collect();

    json!({
        "game_name": session.catalog.game_name,
        "total_models_indexed": session.catalog.models.len(),
        "models_placed_on_map": placed_models,
        "object_dat_entries_loaded": obj_dat.len(),
        "dynamic_models_matched": dynamic_models,
        "explosive_objects": explosive_models,
        "time_objects_count": time_objects,
        "counts_by_macro_zone": by_macro_zone,
        "semantic_categories": categories_summary,
    })
}

pub fn objects_taxonomy_doc() -> Value {
    json!({
        "title": "Enciclopédia Semântica de Todos os Objetos do GTA San Andreas",
        "semantic_categories": OBJECT_SEMANTIC_CATEGORIES,
        "region_prefixes": {
            "LAe / LAe2": "East Los Santos (Grove Street, Ganton, Idlewood, Glen Park, Jefferson)",
            "LAn / LAn2": "North & Downtown Los Santos (Vinewood, Mulholland, Centro)",
            "LAs / LAs2": "South Los Santos (Aeroporto LS, Docas, Ocean Docks, El Corona)",
            "LAw / LAw2 / LAwn": "West Los Santos (Santa Maria Beach, Rodeo, Verona Beach, Píer)",
            "SFe": "East San Fierro (Pier 69, Centro Financeiro, Ferry Building)",
            "SFn": "North San Fierro (Bayside, Ponte Gant, Esplanade North)",
            "SFs": "South San Fierro (Ocean Flats, Missionary Hill)",
            "SFse": "Southeast San Fierro (Doherty, Aeroporto SF, Easter Basin, Docas)",
            "SFw": "West San Fierro (Praia, Avispa Country Club)",
            "vegasE / vegasN / vegasS / vegasW": "Las Venturas (The Strip, Cassinos, Aeroporto LV, Prickle Pine)",
            "countryE / countryN / countryS / countryW": "Interior (Red County, Flint County, Whetstone, Monte Chiliad)",
            "countN2": "Deserto (Bone County, Área 69, Verdant Meadows, Tierra Robada)"
        },
        "usage_guide": [
            "Use `gta_objects_encyclopedia_stats` para ver todas as 24 categorias e quantos objetos existem em cada uma.",
            "Use `gta_objects_semantic_search` com termos em português ou inglês (ex.: 'palmeira', 'poste', 'lixeira', 'outdoor', 'barril explosivo', 'sofa') para descobrir os IDs exatos.",
            "Use `gta_object_dossier(identifier=...)` para obter ficha 360° completa (dimensões em metros, física de object.dat, DFF/TXD e onde aparece).",
            "Use `gta_object_find_placements(identifier=...)` para listar TODAS as coordenadas reais de um objeto no mapa inteiro.",
            "Use `gta_world_query_radius(x, y, radius)` ou `(landmark='Pier 69', radius=60)` para inspecionar tudo o que existe em uma área do mapa."
        ]
    })
}
