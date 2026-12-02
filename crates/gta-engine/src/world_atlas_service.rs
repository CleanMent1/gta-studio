//! Complete GTA San Andreas Spatial, Semantic & Physical World Atlas (`gta-engine` / `gta-mcp`).
//!
//! Gives AI agents TOTAL knowledge of the entire San Andreas map for both **Modo Diretor**
//! and **Modo Edição de Mapa**:
//! - All ~380 official zones (`DATA/info.zon` + `DATA/map.zon`) translated via `american.gxt`
//! - All ~40,000+ buildings, roads, bridges, trees, props & landmarks from ALL text & binary `.ipl` files
//!   indexed in a 2D spatial hash grid (`128m x 128m`) + inverted model index + per-region bounding boxes
//! - All ~200+ interior entrances/exits (`ENEX`) and garages (`GRGE`) with human-readable PT-BR/EN labels
//! - All ~300+ water polygons from `DATA/water.dat` (ocean, bays, rivers, lakes, pools, Sherman Dam)
//! - Exact 3D vertical raycasting against real `.col` collision meshes (triangles + boxes + spheres)
//!   with GTA SA IPL quaternion transform (`q_inv = [rx, ry, rz, rw]`) & surface material decoding
//! - Automatic clear-ground spot finder for placing characters, vehicles & map structures cleanly
//! - Curated encyclopedia of 65+ iconic San Andreas landmarks across LS, SF, LV, Countryside & Desert

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, RwLock};

use gta_formats::{
    gta_sa_gxt_hash, parse_col_archive, ColModel, ImgArchive, MapIplSource,
};
use serde::Serialize;
use serde_json::{json, Value};

use crate::map_ifp_gxt_audio::{load_gxt_file_public, map_list_ipls, map_load_ipl};
use crate::object_encyclopedia_service::{classify_object_semantics, load_object_dat_map};
use crate::workspace::EngineSession;

const GRID_CELL_SIZE: f32 = 128.0;

// =========================================================================
// 1. CURATED ENCYCLOPEDIA OF 65+ ICONIC SAN ANDREAS LANDMARKS
// =========================================================================

#[derive(Debug, Clone, Serialize)]
pub struct WorldLandmark {
    pub id: &'static str,
    pub name: &'static str,
    pub aliases: &'static str,
    pub category: &'static str,
    pub city: &'static str,
    pub region: &'static str,
    pub pos: [f32; 3],
    pub description: &'static str,
}

pub const WORLD_LANDMARKS: &[WorldLandmark] = &[
    // --- LOS SANTOS ---
    WorldLandmark {
        id: "grove_street",
        name: "Grove Street Cul-de-Sac (Ganton)",
        aliases: "grove street ganton rua do cj familias cul-de-sac bairro cj",
        category: "neighborhood_hq",
        city: "Los Santos",
        region: "LAe2",
        pos: [2495.2, -1672.0, 13.34],
        description: "Rua sem saída icônica da Grove Street Families em Ganton, cercada pelas casas do CJ, Sweet e Ryder.",
    },
    WorldLandmark {
        id: "johnson_house",
        name: "Casa do CJ (Johnson House)",
        aliases: "casa do cj johnson house garagem cj varanda cj safehouse ganton",
        category: "safehouse",
        city: "Los Santos",
        region: "LAe2",
        pos: [2495.33, -1687.4, 13.51],
        description: "Casa da família Johnson na Grove Street com garagem e entrada interior CARLS.",
    },
    WorldLandmark {
        id: "sweet_house",
        name: "Casa do Sweet (Grove Street)",
        aliases: "casa do sweet sweet house grove street",
        category: "character_house",
        city: "Los Santos",
        region: "LAe2",
        pos: [2512.8, -1672.0, 13.5],
        description: "Residência do Sweet ao lado da casa do CJ na curva da Grove Street.",
    },
    WorldLandmark {
        id: "ryder_house",
        name: "Casa do Ryder (Grove Street)",
        aliases: "casa do ryder ryder house quintal ryder grove",
        category: "character_house",
        city: "Los Santos",
        region: "LAe2",
        pos: [2460.2, -1688.0, 13.5],
        description: "Casa do Ryder na Grove Street, onde ficam o Picador e o quintal com armas enterradas.",
    },
    WorldLandmark {
        id: "big_smoke_house",
        name: "Casa do Big Smoke (Idlewood)",
        aliases: "casa do big smoke smoke house idlewood",
        category: "character_house",
        city: "Los Santos",
        region: "LAe",
        pos: [2065.0, -1700.0, 13.5],
        description: "Casa do Big Smoke em Idlewood, próxima à linha do trem e ao território dos Ballas.",
    },
    WorldLandmark {
        id: "ganton_gym",
        name: "Ganton Gym (Academia de Ganton)",
        aliases: "academia ganton gym boxe musculacao treino",
        category: "gym",
        city: "Los Santos",
        region: "LAe2",
        pos: [2229.6, -1721.6, 13.56],
        description: "Academia clássica de Ganton onde o CJ treina musculação e aprende boxe.",
    },
    WorldLandmark {
        id: "binco_ganton",
        name: "Loja Binco de Ganton",
        aliases: "binco loja de roupas ganton clothes",
        category: "shop",
        city: "Los Santos",
        region: "LAe2",
        pos: [2244.5, -1665.4, 15.47],
        description: "Loja de roupas populares Binco em Ganton, a primeira loja de roupas da história.",
    },
    WorldLandmark {
        id: "ten_green_bottles",
        name: "Bar Ten Green Bottles (Ganton)",
        aliases: "bar ten green bottles sinuca ganton pub",
        category: "bar_club",
        city: "Los Santos",
        region: "LAe2",
        pos: [2309.6, -1643.6, 14.82],
        description: "Bar tradicional da Grove Street com mesa de sinuca em Ganton.",
    },
    WorldLandmark {
        id: "idlewood_pizza_barber",
        name: "Pizzaria Well Stacked & Barbearia Old Reece's (Idlewood)",
        aliases: "pizzaria idlewood old reece barbearia posto gas station ballas",
        category: "commercial_hub",
        city: "Los Santos",
        region: "LAe",
        pos: [2088.0, -1798.0, 13.38],
        description: "Esquina icônica de Idlewood com a Well Stacked Pizza, Old Reece's Barber, Tattoo e posto.",
    },
    WorldLandmark {
        id: "cluckin_bell_east_ls",
        name: "Cluckin' Bell (Willowfield / East LS)",
        aliases: "cluckin bell drive thru big smoke numero 9 frango",
        category: "restaurant",
        city: "Los Santos",
        region: "LAe2",
        pos: [2419.9, -1509.8, 24.0],
        description: "Restaurante Cluckin' Bell de East Los Santos famoso pelo pedido do Big Smoke.",
    },
    WorldLandmark {
        id: "glen_park",
        name: "Glen Park (Lago, Ponte & Skate Park)",
        aliases: "glen park parque lago ponte skate park jefferson ballas",
        category: "park",
        city: "Los Santos",
        region: "LAe",
        pos: [1970.0, -1198.0, 20.0],
        description: "Parque urbano com lago central, pontes de pedra e quadra de skate próxima.",
    },
    WorldLandmark {
        id: "alhambra_club",
        name: "Boate Alhambra (Idlewood)",
        aliases: "alhambra boate balada club danca idlewood",
        category: "bar_club",
        city: "Los Santos",
        region: "LAe",
        pos: [1836.9, -1681.8, 13.35],
        description: "Famosa boate e casa noturna de Los Santos com letreiro neon e pista de dança.",
    },
    WorldLandmark {
        id: "jefferson_motel",
        name: "Jefferson Motel",
        aliases: "jefferson motel hotel reuniao familias",
        category: "landmark",
        city: "Los Santos",
        region: "LAe",
        pos: [2232.9, -1159.7, 25.8],
        description: "Motel de dois andares em Jefferson palco da missão Reuniting the Families.",
    },
    WorldLandmark {
        id: "downtown_ls_tower",
        name: "Torre de Los Santos (U.S. Bank / Maze Bank Tower)",
        aliases: "torre mais alta los santos arranha ceu skyscraper maze bank downtown heliporto telhado",
        category: "skyscraper",
        city: "Los Santos",
        region: "LAn",
        pos: [1544.0, -1353.0, 329.47],
        description: "Arranha-céu mais alto de Los Santos com heliporto no topo (Z ≈ 329m) e base na praça em Downtown (Z ≈ 16m).",
    },
    WorldLandmark {
        id: "pershing_square_lspd",
        name: "Pershing Square & Delegacia LSPD HQ",
        aliases: "pershing square delegacia policia lspd prefeitura city hall praca centro",
        category: "civic_landmark",
        city: "Los Santos",
        region: "LAn",
        pos: [1518.0, -1675.0, 13.55],
        description: "Praça cívica central de Los Santos entre a Delegacia Central (LSPD) e a Prefeitura (City Hall).",
    },
    WorldLandmark {
        id: "los_santos_forum",
        name: "Los Santos Forum (Estádio de East Beach)",
        aliases: "estadio stadium forum arena east beach 8-track",
        category: "stadium",
        city: "Los Santos",
        region: "LAe2",
        pos: [2750.0, -1760.0, 12.0],
        description: "Grande estádio circular em East Beach onde ocorrem corridas 8-Track.",
    },
    WorldLandmark {
        id: "santa_maria_beach",
        name: "Santa Maria Beach & Píer da Roda Gigante",
        aliases: "praia santa maria beach pier roda gigante mar oceano areia farol",
        category: "beach_pier",
        city: "Los Santos",
        region: "LAw2",
        pos: [370.0, -1890.0, 2.0],
        description: "Praia mais famosa de Los Santos com faixa de areia, Píer turístico, Roda Gigante, farol e oceano Pacífico.",
    },
    WorldLandmark {
        id: "santa_maria_pier_end",
        name: "Ponta do Píer de Santa Maria (Yacht Harbor & Roda Gigante)",
        aliases: "ponta do pier santa maria roda gigante plataforma mar",
        category: "beach_pier",
        city: "Los Santos",
        region: "LAw2",
        pos: [389.0, -2028.0, 7.83],
        description: "Deck de madeira do Píer de Santa Maria sobre o oceano com vista direta para a Roda Gigante.",
    },
    WorldLandmark {
        id: "verona_beach",
        name: "Verona Beach & Academia ao Ar Livre",
        aliases: "verona beach praia academia ao ar livre calcadao",
        category: "beach_pier",
        city: "Los Santos",
        region: "LAw2",
        pos: [660.0, -1870.0, 5.4],
        description: "Praia vizinha a Santa Maria com calçadão, palmeiras e academia ao ar livre na areia.",
    },
    WorldLandmark {
        id: "vinewood_sign",
        name: "Letreiro de Vinewood",
        aliases: "letreiro vinewood sign hollywood morro colina mulholland",
        category: "landmark",
        city: "Los Santos",
        region: "LAhills",
        pos: [1416.0, -808.0, 85.0],
        description: "Icônico letreiro gigante VINEWOOD nas colinas ao norte de Los Santos.",
    },
    WorldLandmark {
        id: "madd_dogg_mansion",
        name: "Mansão do Madd Dogg (Mulholland)",
        aliases: "mansao madd dogg mansion piscina heliporto mulholland",
        category: "mansion",
        city: "Los Santos",
        region: "LAhills",
        pos: [1259.4, -785.3, 92.03],
        description: "Mansão luxuosa nas colinas de Mulholland com vista panorâmica de Los Santos e piscina.",
    },
    WorldLandmark {
        id: "verdant_bluffs_observatory",
        name: "Observatório de Verdant Bluffs",
        aliases: "observatorio verdant bluffs mirante telescopio morro",
        category: "landmark",
        city: "Los Santos",
        region: "LAs",
        pos: [1172.0, -2036.0, 69.0],
        description: "Observatório astronômico no alto de Verdant Bluffs com vista para o aeroporto e downtown.",
    },
    WorldLandmark {
        id: "ls_airport",
        name: "Aeroporto Internacional de Los Santos (LSX)",
        aliases: "aeroporto los santos lsx pista aviao hangar",
        category: "airport",
        city: "Los Santos",
        region: "LAs",
        pos: [1960.0, -2495.0, 13.54],
        description: "Aeroporto internacional com longas pistas de pouso, terminal, hangares e aviões estacionados.",
    },
    WorldLandmark {
        id: "ocean_docks",
        name: "Ocean Docks (Porto & Navio de Carga)",
        aliases: "ocean docks porto docas containers navio guindaste deposito guarda nacional",
        category: "industrial_port",
        city: "Los Santos",
        region: "LAs2",
        pos: [2620.0, -2450.0, 13.6],
        description: "Zona portuária industrial de Los Santos com galpões, containers, guindastes e pontes.",
    },
    WorldLandmark {
        id: "rodeo_didier_sachs",
        name: "Rodeo & Loja de Luxo Didier Sachs",
        aliases: "rodeo didier sachs victim pro laps bairro rico lojas luxo",
        category: "commercial_hub",
        city: "Los Santos",
        region: "LAw",
        pos: [450.0, -1480.0, 31.0],
        description: "Bairro nobre comercial de Los Santos com boutiques de grife como Didier Sachs, Victim e ProLaps.",
    },
    WorldLandmark {
        id: "market_hospital",
        name: "Hospital All Saints General (Market)",
        aliases: "hospital all saints market ambulancia",
        category: "hospital",
        city: "Los Santos",
        region: "LAn",
        pos: [1178.0, -1324.0, 14.1],
        description: "Principal hospital geral no centro-oeste de Los Santos.",
    },
    // --- COUNTRYSIDE (RED COUNTY / FLINT COUNTY / WHETSTONE) ---
    WorldLandmark {
        id: "mount_chiliad_peak",
        name: "Topo do Mount Chiliad (Ponto Mais Alto do Mapa)",
        aliases: "mount chiliad monte chiliad pico montanha rampa salto whetstone",
        category: "mountain_landmark",
        city: "Whetstone",
        region: "countryS",
        pos: [-2325.0, -1620.0, 483.7],
        description: "Montanha mais alta de San Andreas (~484m) com mirante, rampa de salto e vista panorâmica.",
    },
    WorldLandmark {
        id: "angel_pine",
        name: "Angel Pine (Vila aos Pés do Chiliad)",
        aliases: "angel pine vila cidadezinha interior whetstone trailer",
        category: "town",
        city: "Whetstone",
        region: "countryS",
        pos: [-2160.0, -2400.0, 30.6],
        description: "Cidade madeireira aos pés do Mount Chiliad com posto, delegacia, Cluckin' Bell e parque de trailers.",
    },
    WorldLandmark {
        id: "palomino_creek",
        name: "Palomino Creek (Red County)",
        aliases: "palomino creek cidade interior banco praia fisher lagoon",
        category: "town",
        city: "Red County",
        region: "countrye",
        pos: [2310.0, 60.0, 26.5],
        description: "Vila tranquila em Red County com banco, igreja, pizzaria e o píer de Fisher's Lagoon.",
    },
    WorldLandmark {
        id: "dillimore",
        name: "Dillimore (Delegacia & Pay 'n' Spray)",
        aliases: "dillimore delegacia xerife posto red county",
        category: "town",
        city: "Red County",
        region: "countrye",
        pos: [660.0, -560.0, 16.3],
        description: "Pequena cidade rural ao norte de Los Santos com delegacia do xerife, bar e Pay 'n' Spray.",
    },
    WorldLandmark {
        id: "blueberry",
        name: "Blueberry & Fazenda Blueberry Acres",
        aliases: "blueberry fazenda celeiro fabrica cerveja red county",
        category: "town",
        city: "Red County",
        region: "countrye",
        pos: [210.0, -200.0, 1.8],
        description: "Cidade agrícola central de Red County com fazendas, silos e Ammu-Nation.",
    },
    WorldLandmark {
        id: "montgomery",
        name: "Montgomery",
        aliases: "montgomery vila hospital interior red county",
        category: "town",
        city: "Red County",
        region: "countrye",
        pos: [1300.0, 300.0, 19.5],
        description: "Cidade interiorana com hospital Crippen Memorial, casas de madeira e loja de apostas.",
    },
    WorldLandmark {
        id: "truth_farm",
        name: "Fazenda do The Truth (Leafy Hollow)",
        aliases: "fazenda truth leafy hollow plantacao celeiro camper mothership",
        category: "farm",
        city: "Flint County",
        region: "countryW",
        pos: [-1060.0, -1195.0, 129.2],
        description: "Fazenda isolada do The Truth em Leafy Hollow, cercada por colinas e plantações.",
    },
    WorldLandmark {
        id: "catalina_cabin",
        name: "Cabana da Catalina (Fern Ridge)",
        aliases: "cabana catalina fern ridge casa colina red county",
        category: "character_house",
        city: "Red County",
        region: "countrye",
        pos: [867.0, -28.0, 63.2],
        description: "Cabana de madeira da Catalina no topo da colina em Fern Ridge.",
    },
    WorldLandmark {
        id: "back_o_beyond",
        name: "Floresta Back O' Beyond (Shady Cabin)",
        aliases: "floresta back o beyond shady cabin pe grande bigfoot lago misterio",
        category: "forest",
        city: "Flint County",
        region: "countryS",
        pos: [-1615.0, -2250.0, 29.0],
        description: "Floresta densa de pinheiros, rochas e cabanas isoladas famosa pelos mitos do GTA SA.",
    },
    // --- SAN FIERRO ---
    WorldLandmark {
        id: "doherty_garage",
        name: "Garagem do CJ em Doherty (San Fierro)",
        aliases: "garagem doherty oficina cj san fierro wang cars estacao cranberry",
        category: "safehouse",
        city: "San Fierro",
        region: "SFSe",
        pos: [-2028.0, 155.0, 28.83],
        description: "Oficina e base principal do CJ em San Fierro, em frente à Estação Cranberry e ao lado da Wang Cars.",
    },
    WorldLandmark {
        id: "pier_69",
        name: "Pier 69 (Esplanade North)",
        aliases: "pier 69 esplanade docas san fierro baia t-bone",
        category: "beach_pier",
        city: "San Fierro",
        region: "SFn",
        pos: [-1712.0, 1345.0, 7.18],
        description: "Píer turístico e histórico na orla norte de San Fierro com vista para a baía e a Gant Bridge.",
    },
    WorldLandmark {
        id: "gant_bridge",
        name: "Ponte Gant Bridge (Golden Gate de San Fierro)",
        aliases: "gant bridge ponte vermelha golden gate san fierro bayside",
        category: "bridge",
        city: "San Fierro",
        region: "SFn",
        pos: [-2675.0, 1650.0, 67.5],
        description: "Imensa ponte suspensa vermelha ligando San Fierro a Bayside e Tierra Robada.",
    },
    WorldLandmark {
        id: "garver_bridge",
        name: "Ponte Garver Bridge (San Fierro -> Tierra Robada)",
        aliases: "garver bridge ponte cinza san fierro tierra robada",
        category: "bridge",
        city: "San Fierro",
        region: "SFe",
        pos: [-1350.0, 920.0, 44.0],
        description: "Grande ponte rodoviária cinza cruzando a baía leste de San Fierro.",
    },
    WorldLandmark {
        id: "sf_pointy_tower",
        name: "Big Pointy Building (Torre Piramidal de San Fierro)",
        aliases: "big pointy building transamerica torre piramide financial downtown san fierro",
        category: "skyscraper",
        city: "San Fierro",
        region: "SFe",
        pos: [-1755.0, 885.0, 295.8],
        description: "Arranha-céu piramidal icônico no distrito financeiro de San Fierro (inspirado na Transamerica Pyramid).",
    },
    WorldLandmark {
        id: "chinatown_sf",
        name: "Chinatown (San Fierro / Tríades do Woozie)",
        aliases: "chinatown san fierro woozie triades arco chines",
        category: "neighborhood_hq",
        city: "San Fierro",
        region: "SFn",
        pos: [-2185.0, 660.0, 49.4],
        description: "Bairro chinês em ladeiras íngremes com arcos tradicionais, lanternas e base das Tríades.",
    },
    WorldLandmark {
        id: "hashbury_sf",
        name: "Hashbury (Bairro Hippie de San Fierro)",
        aliases: "hashbury hippie sub urban lojas coloridas san fierro",
        category: "commercial_hub",
        city: "San Fierro",
        region: "SFw",
        pos: [-2470.0, -35.0, 25.6],
        description: "Bairro boêmio e colorido de San Fierro com loja Sub Urban, barbearia e prédios vitorianos.",
    },
    WorldLandmark {
        id: "sf_airport",
        name: "Aeroporto Easter Bay (San Fierro Airport)",
        aliases: "aeroporto san fierro easter bay pista aviao porta avioes",
        category: "airport",
        city: "San Fierro",
        region: "SFSe",
        pos: [-1360.0, -240.0, 14.15],
        description: "Aeroporto de San Fierro construído sobre aterro na baía, ao lado da base naval.",
    },
    WorldLandmark {
        id: "easter_basin_carrier",
        name: "Porta-Aviões da Base Naval (Easter Basin)",
        aliases: "porta avioes navio guerra base naval easter basin hydra",
        category: "military",
        city: "San Fierro",
        region: "SFSe",
        pos: [-1380.0, 495.0, 18.2],
        description: "Porta-aviões militar ancorado na base naval de Easter Basin com convés de pouso.",
    },
    WorldLandmark {
        id: "ocean_flats_beach",
        name: "Ocean Flats (Praia Oeste de San Fierro)",
        aliases: "ocean flats praia san fierro oeste mar",
        category: "beach_pier",
        city: "San Fierro",
        region: "SFw",
        pos: [-2915.0, 120.0, 3.0],
        description: "Faixa costeira oeste de San Fierro voltada para o oceano aberto.",
    },
    WorldLandmark {
        id: "missionary_hill",
        name: "Missionary Hill (Torre de Rádio SF)",
        aliases: "missionary hill torre radio antena morro san fierro",
        category: "landmark",
        city: "San Fierro",
        region: "SFs",
        pos: [-2510.0, -620.0, 132.5],
        description: "Colina sul de San Fierro com grande torre de transmissão e vista de toda a cidade.",
    },
    WorldLandmark {
        id: "bayside_marina",
        name: "Bayside Marina (Tierra Robada)",
        aliases: "bayside marina escola nautica barcos porto norte",
        category: "town",
        city: "Tierra Robada",
        region: "countryN",
        pos: [-2260.0, 2320.0, 4.8],
        description: "Vila costeira charmosa ao norte da Gant Bridge com marina, heliporto e escola náutica.",
    },
    // --- DESERT (TIERRA ROBADA / BONE COUNTY) ---
    WorldLandmark {
        id: "area_69",
        name: "Area 69 (Base Militar Secreta do Deserto)",
        aliases: "area 69 area 51 base militar exercito jetpack deserto bone county",
        category: "military",
        city: "Bone County",
        region: "countn2",
        pos: [215.0, 1915.0, 17.64],
        description: "Base militar ultra-secreta no meio do deserto com torres de vigia, cercas, hangares e complexo subterrâneo.",
    },
    WorldLandmark {
        id: "verdant_meadows",
        name: "Verdant Meadows (Aeroporto Abandonado do CJ)",
        aliases: "verdant meadows cemiterio de avioes pista deserto aeroporto cj",
        category: "airport",
        city: "Bone County",
        region: "countn2",
        pos: [400.0, 2500.0, 16.48],
        description: "Pista de pouso e cemitério de aviões no deserto com hangar gigante e torre de controle.",
    },
    WorldLandmark {
        id: "sherman_dam",
        name: "Represa Sherman Dam (Hoover Dam)",
        aliases: "sherman dam represa barragem usina hidroeletrica deserto agua",
        category: "landmark",
        city: "Tierra Robada",
        region: "countn2",
        pos: [-720.0, 2050.0, 60.38],
        description: "Gigantesca represa hidroelétrica entre Tierra Robada e Bone County.",
    },
    WorldLandmark {
        id: "hunter_quarry",
        name: "Pedreira Hunter Quarry",
        aliases: "hunter quarry pedreira mineracao cratera deserto",
        category: "industrial_port",
        city: "Bone County",
        region: "countn2",
        pos: [615.0, 865.0, -42.9],
        description: "Imensa pedreira escavada abaixo do nível do mar no deserto de Bone County.",
    },
    WorldLandmark {
        id: "big_ear",
        name: "The Big Ear (Antena Parabólica Gigante)",
        aliases: "big ear antena parabolica radar gigante deserto fort carson",
        category: "landmark",
        city: "Bone County",
        region: "countn2",
        pos: [-310.0, 1540.0, 75.56],
        description: "Rádio-telescópio parabólico gigante no alto do desfiladeiro próximo a Fort Carson.",
    },
    WorldLandmark {
        id: "fort_carson",
        name: "Fort Carson",
        aliases: "fort carson cidade deserto bone county",
        category: "town",
        city: "Bone County",
        region: "countn2",
        pos: [-150.0, 1100.0, 19.74],
        description: "Principal cidadezinha do deserto de Bone County, próxima à Area 69.",
    },
    WorldLandmark {
        id: "el_quebrados",
        name: "El Quebrados",
        aliases: "el quebrados vila deserto tierra robada",
        category: "town",
        city: "Tierra Robada",
        region: "countn2",
        pos: [-1470.0, 2610.0, 55.8],
        description: "Vila desértica no noroeste de Tierra Robada com delegacia, hospital e Pay 'n' Spray.",
    },
    WorldLandmark {
        id: "lil_probe_inn",
        name: "Lil' Probe'Inn (Bar dos OVNIs)",
        aliases: "lil probe inn bar ovni ufo disco voador deserto",
        category: "bar_club",
        city: "Bone County",
        region: "countn2",
        pos: [-88.0, 1378.0, 10.27],
        description: "Bar temático de alienígenas na rodovia perto da Area 69 com disco voador giratório na placa.",
    },
    // --- LAS VENTURAS ---
    WorldLandmark {
        id: "the_strip",
        name: "The Strip (Avenida dos Cassinos de Las Venturas)",
        aliases: "the strip las venturas avenida cassinos neon vegas",
        category: "casino_district",
        city: "Las Venturas",
        region: "vegasE",
        pos: [2120.0, 1680.0, 10.82],
        description: "Coração iluminado de Las Venturas repleto de cassinos, neons, fontes e hotéis luxuosos.",
    },
    WorldLandmark {
        id: "four_dragons_casino",
        name: "The Four Dragons Casino (Cassino do Woozie & CJ)",
        aliases: "four dragons casino cassino woozie cj dragoes las venturas",
        category: "casino",
        city: "Las Venturas",
        region: "vegasE",
        pos: [2025.0, 1007.0, 10.82],
        description: "Cassino oriental das Tríades na extremidade sul da Strip em Las Venturas.",
    },
    WorldLandmark {
        id: "caligulas_palace",
        name: "Caligula's Palace Casino",
        aliases: "caligula palace cassino mafia las venturas strip",
        category: "casino",
        city: "Las Venturas",
        region: "vegasE",
        pos: [2195.0, 1677.0, 12.37],
        description: "Majestoso cassino romano da Máfia no centro da Strip, alvo do grande assalto.",
    },
    WorldLandmark {
        id: "the_camels_toe",
        name: "The Camel's Toe (Pirâmide & Esfinge)",
        aliases: "camels toe piramide esfinge luxor egito cassino las venturas",
        category: "casino",
        city: "Las Venturas",
        region: "vegasE",
        pos: [2155.0, 1285.0, 10.82],
        description: "Cassino em forma de pirâmide egípcia gigante com esfinge iluminada na Strip.",
    },
    WorldLandmark {
        id: "pirates_in_mens_pants",
        name: "Pirates in Men's Pants (Navio Pirata da Strip)",
        aliases: "pirates navio pirata lago cassino las venturas strip",
        category: "casino",
        city: "Las Venturas",
        region: "vegasE",
        pos: [2005.0, 1545.0, 13.59],
        description: "Cassino com enorme lago artificial e navio pirata em frente à Strip.",
    },
    WorldLandmark {
        id: "the_visage",
        name: "The Visage Casino & Cachoeira",
        aliases: "visage cassino cachoeira las venturas strip",
        category: "casino",
        city: "Las Venturas",
        region: "vegasE",
        pos: [2020.0, 1915.0, 12.34],
        description: "Hotel-cassino luxuoso com cachoeiras e palmeiras no lado oeste da Strip.",
    },
    WorldLandmark {
        id: "lv_airport",
        name: "Aeroporto de Las Venturas (LVA)",
        aliases: "aeroporto las venturas lva aviao at400 pista hangar",
        category: "airport",
        city: "Las Venturas",
        region: "vegasS",
        pos: [1480.0, 1500.0, 10.82],
        description: "Aeroporto de Las Venturas com enorme hangar do AT-400 e pista central.",
    },
    WorldLandmark {
        id: "lvpd_hq",
        name: "Delegacia LVPD (Roca Escalante)",
        aliases: "delegacia lvpd policia las venturas roca escalante",
        category: "civic_landmark",
        city: "Las Venturas",
        region: "vegasN",
        pos: [2287.0, 2430.0, 10.82],
        description: "Quartel-general da polícia de Las Venturas com estacionamento subterrâneo.",
    },
    WorldLandmark {
        id: "kacc_military_fuels",
        name: "K.A.C.C. Military Fuels",
        aliases: "kacc militar combustivel deposito nordeste las venturas",
        category: "military",
        city: "Las Venturas",
        region: "vegasN",
        pos: [2595.0, 2775.0, 10.82],
        description: "Complexo militar de combustíveis e tanques no extremo nordeste de Las Venturas.",
    },
    WorldLandmark {
        id: "welcome_to_lv_sign",
        name: "Placa Welcome to Fabulous Las Venturas",
        aliases: "placa welcome las venturas entrada rodovia sul",
        category: "landmark",
        city: "Las Venturas",
        region: "vegasS",
        pos: [2088.0, 845.0, 10.82],
        description: "Letreiro clássico de boas-vindas na entrada sul de Las Venturas.",
    },
];

// =========================================================================
// 2. GTA SA SURFACE MATERIAL DECODER (0..178)
// =========================================================================

pub fn surface_material_info(mat_id: u8) -> (&'static str, &'static str, &'static str) {
    // Returns (code, label_pt, surface_group)
    match mat_id {
        0 => ("DEFAULT", "Padrão / Concreto", "concrete"),
        1 => ("TARMAC", "Asfalto (Rua/Estrada)", "road"),
        2 => ("TARMAC_FUCKED", "Asfalto Rachado", "road"),
        3 => ("TARMAC_REALLYFUCKED", "Asfalto Muito Danificado", "road"),
        4 => ("PAVEMENT", "Calçada / Pavimento", "sidewalk"),
        5 => ("PAVEMENT_FUCKED", "Calçada Quebrada", "sidewalk"),
        6 => ("GRAVEL", "Cascalho / Brita", "dirt"),
        7 => ("FUCKED_CONCRETE", "Concreto Danificado", "concrete"),
        8 => ("PAINTED_GROUND", "Chão Pintado / Estacionamento", "concrete"),
        9 => ("GRASS_SHORT_LUSH", "Grama Curta Verde", "grass"),
        10 => ("GRASS_MEDIUM_LUSH", "Grama Média Verde", "grass"),
        11 => ("GRASS_LONG_LUSH", "Grama Alta Verde", "grass"),
        12 => ("GRASS_SHORT_DRY", "Grama Curta Seca", "grass"),
        13 => ("GRASS_MEDIUM_DRY", "Grama Média Seca", "grass"),
        14 => ("GRASS_LONG_DRY", "Grama Alta Seca", "grass"),
        15 => ("GOLFGRASS_ROUGH", "Grama de Golfe", "grass"),
        16 => ("GOLFGRASS_SMOOTH", "Grama de Golfe Lisa", "grass"),
        17 => ("STEEP_SLIDYGRASS", "Encosta de Grama Íngreme", "grass"),
        18 => ("STEEP_CLIFF", "Penhasco / Rocha Íngreme", "rock"),
        19 => ("FLOWERBED", "Canteiro de Flores", "grass"),
        20 => ("MEADOW", "Prado / Campo", "grass"),
        21 => ("WASTEGROUND", "Terreno Baldio", "dirt"),
        22 => ("WOODLANDGROUND", "Chão de Floresta", "dirt"),
        23 => ("VEGETATION", "Vegetação / Arbusto", "grass"),
        24 => ("MUD_WET", "Lama Molhada", "dirt"),
        25 => ("MUD_DRY", "Lama Seca", "dirt"),
        26 => ("DIRT", "Terra Batida", "dirt"),
        27 => ("DIRTTRACK", "Estrada de Terra", "dirt"),
        28 => ("SAND_DEEP", "Areia Fofa / Profunda", "sand"),
        29 => ("SAND_MEDIUM", "Areia Média", "sand"),
        30 => ("SAND_COMPACT", "Areia Compacta", "sand"),
        31 => ("SAND_ARID", "Areia de Deserto", "sand"),
        32 => ("SAND_MORE", "Areia", "sand"),
        33 => ("SAND_BEACH", "Areia de Praia", "sand"),
        34 => ("CONCRETE_BEACH", "Concreto de Praia / Calçadão", "sidewalk"),
        35 => ("ROCK_DRY", "Rocha Seca", "rock"),
        36 => ("ROCK_WET", "Rocha Molhada", "rock"),
        37 => ("ROCK_CLIFF", "Rocha de Penhasco", "rock"),
        38 => ("WATER_RIVERBED", "Leito de Rio / Fundo d'Água", "water"),
        39 => ("WATER_SHALLOW", "Água Rasa", "water"),
        40 => ("CORNFIELD", "Plantação / Campo", "grass"),
        41 => ("HEDGE", "Cerca Viva", "grass"),
        42 => ("WOOD_CRATES", "Madeira (Caixas)", "wood"),
        43 => ("WOOD_SOLID", "Madeira Maciça / Píer", "wood"),
        44 => ("WOOD_THIN", "Madeira Fina", "wood"),
        45 => ("GLASS", "Vidro", "glass"),
        46 => ("GLASS_WINDOWS_LARGE", "Janela de Vidro Grande", "glass"),
        47 => ("GLASS_WINDOWS_SMALL", "Janela de Vidro Pequena", "glass"),
        50..=59 => ("METAL", "Metal / Aço", "metal"),
        63..=65 => ("METALLIC_GATE_FENCE", "Grade / Cerca Metálica", "metal"),
        68..=70 => ("PLASTIC_FABRIC", "Plástico / Lona / Toldo", "misc"),
        71..=74 => ("WOOD_BENCH_POST", "Madeira (Poste/Banco)", "wood"),
        75..=85 => ("INTERIOR_FLOOR", "Piso Interior / Carpete / Azulejo", "interior"),
        86..=95 => ("CONCRETE_WALL_ROOF", "Concreto / Parede / Telhado", "concrete"),
        96..=105 => ("ROOF_TILE", "Telhado / Telha", "roof"),
        106..=119 => ("GRASS_DIRT_EXTRA", "Grama / Terra / Terreno", "grass"),
        120..=134 => ("SAND_DESERT_EXTRA", "Areia / Deserto / Rocha", "sand"),
        135..=145 => ("ROAD_HIGHWAY_EXTRA", "Rodovia / Asfalto / Ponte", "road"),
        146..=165 => ("METAL_INDUSTRIAL", "Estrutura Metálica / Industrial", "metal"),
        166..=178 => ("SPECIAL_SURFACE", "Superfície Especial / Arquitetura", "concrete"),
        _ => ("CONCRETE_MISC", "Concreto / Estrutura", "concrete"),
    }
}

// =========================================================================
// 3. ENEX INTERIOR CODE TRANSLATOR
// =========================================================================

fn describe_enex_code(raw_name: &str) -> (&'static str, String) {
    let up = raw_name.trim().to_ascii_uppercase();
    match up.as_str() {
        "CARLS" => ("safehouse", "Casa do CJ (Johnson House)".to_string()),
        "MDDOGS" | "MADDOGS" => ("safehouse", "Mansão do Madd Dogg".to_string()),
        "FDCHICK" => ("restaurant", "Cluckin' Bell (Fast-Food)".to_string()),
        "FDPIZA" => ("restaurant", "The Well Stacked Pizza Co.".to_string()),
        "FDBURG" => ("restaurant", "Burger Shot (Hamburgueria)".to_string()),
        "DINER1" | "DINER2" => ("restaurant", "Lanchonete / Diner".to_string()),
        "GYM1" => ("gym", "Ganton Gym (Academia)".to_string()),
        "GYM2" => ("gym", "Cobra Marital Arts Gym (San Fierro)".to_string()),
        "GYM3" => ("gym", "Below The Belt Gym (Las Venturas)".to_string()),
        "BARBERS" | "BARBER2" | "BARBER3" => ("barber", "Barbearia (Barber Shop)".to_string()),
        "TATTOO" | "TATTO2" | "TATTO3" => ("tattoo", "Estúdio de Tatuagem".to_string()),
        "CSCHP" => ("clothes_shop", "Binco (Loja de Roupas)".to_string()),
        "CSSPRT" => ("clothes_shop", "ProLaps (Loja Esportiva)".to_string()),
        "LACS1" => ("clothes_shop", "Sub Urban (Loja Streetwear)".to_string()),
        "CLOTHGP" => ("clothes_shop", "ZIP (Loja de Roupas)".to_string()),
        "CSDESGN" => ("clothes_shop", "Victim (Loja de Grife)".to_string()),
        "CSEXL" => ("clothes_shop", "Didier Sachs (Roupas de Luxo)".to_string()),
        "AMMUN1" | "AMMUN2" | "AMMUN3" | "AMMUN4" | "AMMUN5" => {
            ("weapons_shop", "Ammu-Nation (Loja de Armas)".to_string())
        }
        "BAR1" | "BAR2" | "UFOBAR" => ("bar_club", "Bar / Pub / Sinuca".to_string()),
        "LASTRIP" | "STRIP2" => ("bar_club", "Clube Noturno / Strip Club".to_string()),
        "TRICAS" => ("casino", "The Four Dragons Casino".to_string()),
        "MAFCAS" => ("casino", "Caligula's Palace Casino".to_string()),
        "CASINO2" => ("casino", "Cassino de Las Venturas".to_string()),
        "POLICE1" | "POLICE2" | "POLICE3" => ("police", "Delegacia de Polícia".to_string()),
        "GENOTB" => ("betting_shop", "Inside Track (Apostas)".to_string()),
        "AIRPORT" | "AB_SF" | "AB_LV" | "AB_LS" => ("airport", "Terminal de Aeroporto".to_string()),
        "MOTEL1" => ("motel", "Jefferson Motel".to_string()),
        "SEXSHOP" => ("shop", "Sex Shop".to_string()),
        s if s.starts_with("SV") => ("safehouse", format!("Casa Segura / Safehouse ({up})")),
        s if s.starts_with("247") || s.starts_with("X7_11") => {
            ("shop", format!("Mercado 24/7 ({up})"))
        }
        s if s.starts_with("CARMOD") => ("mod_garage", format!("Oficina de Tuning ({up})")),
        s if s.starts_with("BURHOUS") || s.starts_with("BDUPS") => {
            ("house", format!("Residência / Interior ({up})"))
        }
        _ => ("interior", format!("Interior {up}")),
    }
}

fn island_id_to_city(island_id: i32, x: f32, y: f32) -> &'static str {
    match island_id {
        1 => {
            if y < -650.0 && x > 50.0 {
                "Los Santos"
            } else if x < -1100.0 && y < -1100.0 {
                "Whetstone"
            } else if x < 50.0 && y < -300.0 {
                "Flint County"
            } else {
                "Red County"
            }
        }
        2 => {
            if y > 1550.0 {
                "Tierra Robada"
            } else {
                "San Fierro"
            }
        }
        3 => {
            if x > 850.0 && y > 550.0 {
                "Las Venturas"
            } else {
                "Bone County"
            }
        }
        _ => infer_city_from_xy(x, y),
    }
}

pub fn infer_city_from_xy(x: f32, y: f32) -> &'static str {
    if x >= 100.0 && y <= -650.0 {
        "Los Santos"
    } else if x <= -1150.0 && y >= -750.0 && y <= 1550.0 {
        "San Fierro"
    } else if x >= 850.0 && y >= 550.0 {
        "Las Venturas"
    } else if x <= -1100.0 && y < -750.0 {
        "Whetstone"
    } else if x < 100.0 && y < -350.0 {
        "Flint County"
    } else if x < -450.0 && y > 1550.0 {
        "Tierra Robada"
    } else if y > 550.0 && x >= -450.0 && x < 850.0 {
        "Bone County"
    } else {
        "Red County"
    }
}

// =========================================================================
// 4. WORLD ATLAS DATA STRUCTURES & LAZY SPATIAL INDEX
// =========================================================================

#[derive(Debug, Clone, Serialize)]
pub struct WorldZone {
    pub zone_id: String,
    pub gxt_key: String,
    pub display_name: String,
    pub city: String,
    pub island_id: i32,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub center: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct WaterPolygon {
    pub verts: Vec<[f32; 3]>, // 3 (triangle) or 4 (quad in GTA SA water.dat ordering)
    pub flags: u32,
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub avg_z: f32,
}

#[derive(Debug, Clone)]
pub struct WorldInstance {
    pub model_id: u32,
    pub model_name: String,
    pub txd_name: String,
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    pub interior: i32,
    pub lod: i32,
    pub is_lod: bool,
    pub draw_distance: Option<f32>,
    pub ipl_key: String,
    pub ipl_label: String,
    pub region: String,
    pub macro_zone: String,
    pub instance_index: usize,
    pub semantic_category: &'static str,
    pub description_pt: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorldEnex {
    pub name: String,
    pub category: String,
    pub label_pt: String,
    pub enter_pos: [f32; 3],
    pub enter_angle: f32,
    pub exit_pos: [f32; 3],
    pub exit_angle: f32,
    pub target_interior: i32,
    pub flags: i32,
    pub time_on: i32,
    pub time_off: i32,
    pub region: String,
    pub ipl_label: String,
    pub zone_name: String,
    pub city: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorldGarage {
    pub name: String,
    pub garage_type: i32,
    pub label_pt: String,
    pub center: [f32; 3],
    pub min_z: f32,
    pub max_z: f32,
    pub region: String,
    pub ipl_label: String,
    pub zone_name: String,
    pub city: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegionSummary {
    pub region: String,
    pub macro_zone: String,
    pub ipl_count: usize,
    pub instance_count: usize,
    pub non_lod_count: usize,
    pub min_xy: [f32; 2],
    pub max_xy: [f32; 2],
    pub center_xy: [f32; 2],
}

#[derive(Default)]
struct ColRuntimeCache {
    /// Cached collision models by lowercase `model_name`. `None` = known missing.
    models: HashMap<String, Option<Arc<ColModel>>>,
    /// Set of `.col` entry names already parsed from `gta3.img` or `models/coll/`.
    parsed_archives: HashSet<String>,
    /// True once all loose & IMG `.col` archives have been scanned at least once.
    all_scanned: bool,
}

pub struct WorldAtlas {
    pub zones: Vec<WorldZone>,
    pub water_polys: Vec<WaterPolygon>,
    pub instances: Vec<WorldInstance>,
    pub spatial_grid: HashMap<(i32, i32), Vec<usize>>,
    pub by_model_lower: HashMap<String, Vec<usize>>,
    pub regions: BTreeMap<String, RegionSummary>,
    pub enex_entries: Vec<WorldEnex>,
    pub garages: Vec<WorldGarage>,
    col_cache: RwLock<ColRuntimeCache>,
}

fn canonical_region_name(raw: &str) -> String {
    let base = raw.split("_stream").next().unwrap_or(raw).trim();
    match base.to_ascii_lowercase().as_str() {
        "lae" => "LAe".to_string(),
        "lae2" => "LAe2".to_string(),
        "lan" => "LAn".to_string(),
        "lan2" => "LAn2".to_string(),
        "las" => "LAs".to_string(),
        "las2" => "LAs2".to_string(),
        "law" => "LAw".to_string(),
        "law2" => "LAw2".to_string(),
        "lawn" => "LaWn".to_string(),
        "lahills" => "LAhills".to_string(),
        "sfe" => "SFe".to_string(),
        "sfn" => "SFn".to_string(),
        "sfs" => "SFs".to_string(),
        "sfse" => "SFSe".to_string(),
        "sfw" => "SFw".to_string(),
        "vegase" => "vegasE".to_string(),
        "vegasn" => "vegasN".to_string(),
        "vegass" => "vegasS".to_string(),
        "vegasw" => "vegasW".to_string(),
        "countrye" => "countrye".to_string(),
        "countryn" => "countryN".to_string(),
        "countrys" => "countryS".to_string(),
        "countryw" => "countryW".to_string(),
        "countn2" => "countn2".to_string(),
        _ => base.to_string(),
    }
}

fn cell_coord(v: f32) -> i32 {
    (v / GRID_CELL_SIZE).floor() as i32
}

fn parse_zones(gta_root: &Path, gxt_map: &HashMap<u32, String>) -> Vec<WorldZone> {
    let mut zones = Vec::new();
    let info_path = gta_root.join("data").join("info.zon");
    let Ok(text) = fs::read_to_string(&info_path) else {
        return zones;
    };

    let mut in_zone = false;
    for raw_line in text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let low = line.to_ascii_lowercase();
        if low == "zone" {
            in_zone = true;
            continue;
        }
        if low == "end" {
            in_zone = false;
            continue;
        }
        if !in_zone {
            continue;
        }
        let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        if parts.len() < 10 {
            continue;
        }
        let zone_id = parts[0].to_string();
        let Ok(min_x) = parts[2].parse::<f32>() else { continue };
        let Ok(min_y) = parts[3].parse::<f32>() else { continue };
        let Ok(min_z) = parts[4].parse::<f32>() else { continue };
        let Ok(max_x) = parts[5].parse::<f32>() else { continue };
        let Ok(max_y) = parts[6].parse::<f32>() else { continue };
        let Ok(max_z) = parts[7].parse::<f32>() else { continue };
        let island_id = parts[8].parse::<i32>().unwrap_or(0);
        let gxt_key = parts[9].to_string();

        let (x0, x1) = if min_x <= max_x { (min_x, max_x) } else { (max_x, min_x) };
        let (y0, y1) = if min_y <= max_y { (min_y, max_y) } else { (max_y, min_y) };
        let (z0, z1) = if min_z <= max_z { (min_z, max_z) } else { (max_z, min_z) };
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let cz = (z0 + z1) * 0.5;

        let display_name = gxt_map
            .get(&gta_sa_gxt_hash(&gxt_key))
            .or_else(|| gxt_map.get(&gta_sa_gxt_hash(&zone_id)))
            .cloned()
            .unwrap_or_else(|| gxt_key.clone());

        let city = island_id_to_city(island_id, cx, cy).to_string();
        zones.push(WorldZone {
            zone_id,
            gxt_key,
            display_name,
            city,
            island_id,
            min: [x0, y0, z0],
            max: [x1, y1, z1],
            center: [cx, cy, cz],
        });
    }
    zones
}

fn parse_water_dat(gta_root: &Path) -> Vec<WaterPolygon> {
    let mut polys = Vec::new();
    let path = gta_root.join("data").join("water.dat");
    let Ok(text) = fs::read_to_string(&path) else {
        return polys;
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.eq_ignore_ascii_case("processed") {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        // 4 vertices * 7 floats + 1 flag = 29 tokens; 3 vertices * 7 floats + 1 flag = 22 tokens
        let num_verts = if tokens.len() >= 29 {
            4
        } else if tokens.len() >= 22 {
            3
        } else {
            continue;
        };
        let mut verts = Vec::with_capacity(num_verts);
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut sum_z = 0.0f32;
        let mut ok = true;
        for vi in 0..num_verts {
            let base = vi * 7;
            let (Ok(x), Ok(y), Ok(z)) = (
                tokens[base].parse::<f32>(),
                tokens[base + 1].parse::<f32>(),
                tokens[base + 2].parse::<f32>(),
            ) else {
                ok = false;
                break;
            };
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            sum_z += z;
            verts.push([x, y, z]);
        }
        if !ok {
            continue;
        }
        let flags = tokens[num_verts * 7].parse::<u32>().unwrap_or(1);
        polys.push(WaterPolygon {
            verts,
            flags,
            min_x,
            max_x,
            min_y,
            max_y,
            avg_z: sum_z / num_verts as f32,
        });
    }
    polys
}

fn parse_text_ipl_enex_and_grge(
    text: &str,
    src: &MapIplSource,
    zones: &[WorldZone],
    enex_out: &mut Vec<WorldEnex>,
    grge_out: &mut Vec<WorldGarage>,
) {
    let mut section = "";
    for raw_line in text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let low = line.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "inst" | "cull" | "grge" | "enex" | "pick" | "jump" | "tcyc" | "auzo" | "mult" | "cars" | "occl" | "zone"
        ) {
            section = match low.as_str() {
                "enex" => "enex",
                "grge" => "grge",
                _ => "",
            };
            continue;
        }
        if low == "end" {
            section = "";
            continue;
        }

        if section == "enex" {
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if parts.len() < 14 {
                continue;
            }
            let (Ok(ex), Ok(ey), Ok(ez)) = (
                parts[0].parse::<f32>(),
                parts[1].parse::<f32>(),
                parts[2].parse::<f32>(),
            ) else {
                continue;
            };
            let enter_angle = parts[3].parse::<f32>().unwrap_or(0.0);
            let exit_x = parts[7].parse::<f32>().unwrap_or(ex);
            let exit_y = parts[8].parse::<f32>().unwrap_or(ey);
            let exit_z = parts[9].parse::<f32>().unwrap_or(ez);
            let exit_angle = parts[10].parse::<f32>().unwrap_or(0.0);
            let target_interior = parts[11].parse::<i32>().unwrap_or(0);
            let flags = parts[12].parse::<i32>().unwrap_or(0);
            let name = parts[13].trim_matches('"').trim().to_string();
            let time_on = parts.get(16).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
            let time_off = parts.get(17).and_then(|s| s.parse::<i32>().ok()).unwrap_or(24);
            let (cat, label_pt) = describe_enex_code(&name);
            let (zone_name, city) = lookup_zone_name(zones, ex, ey, ez);

            enex_out.push(WorldEnex {
                name,
                category: cat.to_string(),
                label_pt,
                enter_pos: [round2(ex), round2(ey), round2(ez)],
                enter_angle: round2(enter_angle),
                exit_pos: [round2(exit_x), round2(exit_y), round2(exit_z)],
                exit_angle: round2(exit_angle),
                target_interior,
                flags,
                time_on,
                time_off,
                region: src.region.clone(),
                ipl_label: src.label.clone(),
                zone_name,
                city,
            });
        } else if section == "grge" {
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if parts.len() < 11 {
                continue;
            }
            let (Ok(x1), Ok(y1), Ok(z1), Ok(x2), Ok(y2), Ok(x3), Ok(y3), Ok(z2)) = (
                parts[0].parse::<f32>(),
                parts[1].parse::<f32>(),
                parts[2].parse::<f32>(),
                parts[3].parse::<f32>(),
                parts[4].parse::<f32>(),
                parts[5].parse::<f32>(),
                parts[6].parse::<f32>(),
                parts[7].parse::<f32>(),
            ) else {
                continue;
            };
            let gtype = parts[9].parse::<i32>().unwrap_or(0);
            let name = parts[10].trim_matches('"').trim().to_string();
            let cx = (x1 + x2 + x3) / 3.0;
            let cy = (y1 + y2 + y3) / 3.0;
            let label_pt = match gtype {
                5 => format!("Pay 'n' Spray ({name})"),
                7 => format!("Oficina de Bomba ({name})"),
                16..=45 => format!("Garagem de Safehouse / Hangar ({name})"),
                _ => format!("Garagem ({name})"),
            };
            let (zone_name, city) = lookup_zone_name(zones, cx, cy, z1);
            grge_out.push(WorldGarage {
                name,
                garage_type: gtype,
                label_pt,
                center: [round2(cx), round2(cy), round2(z1)],
                min_z: round2(z1.min(z2)),
                max_z: round2(z1.max(z2)),
                region: src.region.clone(),
                ipl_label: src.label.clone(),
                zone_name,
                city,
            });
        }
    }
}

fn lookup_zone_name(zones: &[WorldZone], x: f32, y: f32, z: f32) -> (String, String) {
    // Prefer smallest-area zone containing (x, y, z) (sub-zones override broad zones)
    let mut best: Option<(&WorldZone, f32)> = None;
    for zone in zones {
        if x >= zone.min[0] && x <= zone.max[0] && y >= zone.min[1] && y <= zone.max[1] {
            let z_ok = z >= zone.min[2] - 50.0 && z <= zone.max[2] + 500.0;
            let area = (zone.max[0] - zone.min[0]).max(1.0) * (zone.max[1] - zone.min[1]).max(1.0);
            let score = if z_ok { area } else { area * 10.0 };
            if best.map(|(_, b)| score < b).unwrap_or(true) {
                best = Some((zone, score));
            }
        }
    }
    if let Some((z, _)) = best {
        (z.display_name.clone(), z.city.clone())
    } else {
        let city = infer_city_from_xy(x, y);
        (city.to_string(), city.to_string())
    }
}

impl WorldAtlas {
    pub fn build(session: &EngineSession) -> Result<Self, String> {
        let root = session.require_gta_root()?;

        // 1. Load GXT labels (american.gxt) for official zone display names
        let mut gxt_map: HashMap<u32, String> = HashMap::new();
        if let Ok((gxt, _, _)) = load_gxt_file_public(session, "american", true, None) {
            for table in &gxt.tables {
                for entry in &table.entries {
                    gxt_map.entry(entry.hash).or_insert_with(|| entry.value.clone());
                }
            }
        }

        // 2. Parse zones & water polygons
        let zones = parse_zones(root, &gxt_map);
        let water_polys = parse_water_dat(root);

        // 3. Load all IPLs (text + binary stream IPLs from gta3.img)
        let ipls = map_list_ipls(session, None)?;
        let obj_dat = load_object_dat_map(Some(root));
        let model_by_id: HashMap<u32, &gta_formats::CatalogModel> =
            session.catalog.models.iter().map(|m| (m.id, m)).collect();

        let mut instances: Vec<WorldInstance> = Vec::with_capacity(42_000);
        let mut spatial_grid: HashMap<(i32, i32), Vec<usize>> = HashMap::with_capacity(4096);
        let mut by_model_lower: HashMap<String, Vec<usize>> = HashMap::with_capacity(8192);
        let mut regions: BTreeMap<String, RegionSummary> = BTreeMap::new();
        let mut enex_entries: Vec<WorldEnex> = Vec::new();
        let mut garages: Vec<WorldGarage> = Vec::new();

        for src in &ipls {
            // Skip non-instance auxiliary IPLs (cull, occlu, paths, audiozon, tunnels)
            let lbl_low = src.label.to_ascii_lowercase();
            if lbl_low.contains("paths")
                || lbl_low.contains("occlu")
                || lbl_low.contains("cull.ipl")
                || lbl_low.contains("audiozon")
                || lbl_low.contains("tunnels.ipl")
            {
                continue;
            }

            // Also parse ENEX & GRGE from text IPL files on disk
            if !src.is_binary {
                if let Some(fp) = &src.file_path {
                    if let Ok(txt) = fs::read_to_string(fp) {
                        parse_text_ipl_enex_and_grge(&txt, src, &zones, &mut enex_entries, &mut garages);
                    }
                }
            }

            let Ok((_, loaded)) = map_load_ipl(session, &src.key) else {
                continue;
            };

            let canon_region = canonical_region_name(&src.region);
            let reg_entry = regions.entry(canon_region.clone()).or_insert_with(|| RegionSummary {
                region: canon_region.clone(),
                macro_zone: src.macro_zone.clone(),
                ipl_count: 0,
                instance_count: 0,
                non_lod_count: 0,
                min_xy: [f32::INFINITY, f32::INFINITY],
                max_xy: [f32::NEG_INFINITY, f32::NEG_INFINITY],
                center_xy: [0.0, 0.0],
            });
            reg_entry.ipl_count += 1;

            for (inst_idx, inst) in loaded.into_iter().enumerate() {
                let low_name = inst.model_name.to_ascii_lowercase();
                let is_lod = low_name.starts_with("lod") || low_name.starts_with("islandlod");
                let cat_m = model_by_id.get(&inst.id).copied();
                let dyn_e = obj_dat.get(&low_name);
                let (sem_cat, desc_pt) = if let Some(cm) = cat_m {
                    classify_object_semantics(cm, dyn_e)
                } else if is_lod {
                    ("lod_distant", "Malha LOD de longa distância".to_string())
                } else {
                    ("misc_props", "Estrutura / Objeto de Mapa".to_string())
                };

                reg_entry.instance_count += 1;
                if !is_lod {
                    reg_entry.non_lod_count += 1;
                    // Only accumulate exterior world coordinates in region XY bounds
                    if inst.interior == 0 && inst.pos[0].abs() <= 3500.0 && inst.pos[1].abs() <= 3500.0 {
                        reg_entry.min_xy[0] = reg_entry.min_xy[0].min(inst.pos[0]);
                        reg_entry.min_xy[1] = reg_entry.min_xy[1].min(inst.pos[1]);
                        reg_entry.max_xy[0] = reg_entry.max_xy[0].max(inst.pos[0]);
                        reg_entry.max_xy[1] = reg_entry.max_xy[1].max(inst.pos[1]);
                    }
                }

                let idx = instances.len();
                let cell = (cell_coord(inst.pos[0]), cell_coord(inst.pos[1]));
                spatial_grid.entry(cell).or_default().push(idx);
                by_model_lower.entry(low_name).or_default().push(idx);

                instances.push(WorldInstance {
                    model_id: inst.id,
                    model_name: inst.model_name,
                    txd_name: inst.txd_name,
                    pos: inst.pos,
                    rot: inst.rot,
                    interior: inst.interior,
                    lod: inst.lod,
                    is_lod,
                    draw_distance: inst.draw_distance,
                    ipl_key: src.key.clone(),
                    ipl_label: src.label.clone(),
                    region: canon_region.clone(),
                    macro_zone: src.macro_zone.clone(),
                    instance_index: inst_idx,
                    semantic_category: sem_cat,
                    description_pt: desc_pt,
                });
            }
        }

        // Finalize region centers
        for r in regions.values_mut() {
            if r.min_xy[0].is_finite() && r.max_xy[0].is_finite() {
                r.min_xy = [round1(r.min_xy[0]), round1(r.min_xy[1])];
                r.max_xy = [round1(r.max_xy[0]), round1(r.max_xy[1])];
                r.center_xy = [
                    round1((r.min_xy[0] + r.max_xy[0]) * 0.5),
                    round1((r.min_xy[1] + r.max_xy[1]) * 0.5),
                ];
            } else {
                r.min_xy = [0.0, 0.0];
                r.max_xy = [0.0, 0.0];
            }
        }

        Ok(Self {
            zones,
            water_polys,
            instances,
            spatial_grid,
            by_model_lower,
            regions,
            enex_entries,
            garages,
            col_cache: RwLock::new(ColRuntimeCache::default()),
        })
    }

    /// Retrieve nearby instance indices around `(x, y)` within `radius` using the 2D spatial grid.
    pub fn query_grid_radius(&self, x: f32, y: f32, radius: f32) -> Vec<usize> {
        let min_cx = cell_coord(x - radius);
        let max_cx = cell_coord(x + radius);
        let min_cy = cell_coord(y - radius);
        let max_cy = cell_coord(y + radius);
        let mut out = Vec::new();
        for cx in min_cx..=max_cx {
            for cy in min_cy..=max_cy {
                if let Some(bucket) = self.spatial_grid.get(&(cx, cy)) {
                    out.extend_from_slice(bucket);
                }
            }
        }
        out
    }

    /// Ensure collision `.col` models for `model_names` are loaded into `self.col_cache`.
    /// Prioritizes matching region `.col` files inside `models/gta3.img` for fast loading.
    pub fn ensure_collisions_loaded(
        &self,
        gta_root: &Path,
        model_names: &[String],
        region_hints: &[String],
    ) {
        let missing: HashSet<String> = {
            let guard = self.col_cache.read().unwrap();
            if guard.all_scanned {
                return;
            }
            model_names
                .iter()
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty() && !guard.models.contains_key(s))
                .collect()
        };
        if missing.is_empty() {
            return;
        }

        let mut remaining = missing;
        let mut newly_loaded: HashMap<String, Option<Arc<ColModel>>> = HashMap::new();
        let mut newly_parsed_archives: Vec<String> = Vec::new();

        let already_parsed: HashSet<String> = {
            self.col_cache.read().unwrap().parsed_archives.clone()
        };

        // 1. Scan models/gta3.img .col entries (prioritizing region-matching .col archives!)
        let gta3 = gta_root.join("models").join("gta3.img");
        let region_prefixes: Vec<String> = region_hints
            .iter()
            .map(|r| r.to_ascii_lowercase())
            .collect();

        if let Ok(arch) = ImgArchive::open(&gta3) {
            let mut col_entries: Vec<(usize, String, u8)> = arch
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.name.to_ascii_lowercase().ends_with(".col"))
                .filter(|(_, e)| !already_parsed.contains(&e.name.to_ascii_lowercase()))
                .map(|(idx, e)| {
                    let low = e.name.to_ascii_lowercase();
                    let prio = if region_prefixes.iter().any(|rp| low.starts_with(rp) || low.contains(rp)) {
                        0
                    } else if low.starts_with("generic") || low.starts_with("level") || low.starts_with("seabed") {
                        1
                    } else {
                        2
                    };
                    (idx, low, prio)
                })
                .collect();
            col_entries.sort_by_key(|(_, _, p)| *p);

            for (idx, low_col_name, _) in col_entries {
                if remaining.is_empty() {
                    break;
                }
                if let Ok(bytes) = arch.read_entry_bytes(idx) {
                    if let Ok(models) = parse_col_archive(&bytes) {
                        for m in models {
                            let low_m = m.model_name.to_ascii_lowercase();
                            remaining.remove(&low_m);
                            newly_loaded.entry(low_m).or_insert_with(|| Some(Arc::new(m)));
                        }
                    }
                }
                newly_parsed_archives.push(low_col_name);
            }
        }

        // 2. Scan loose models/coll/*.col if any models remain
        if !remaining.is_empty() {
            let coll_dir = gta_root.join("models").join("coll");
            if let Ok(rd) = fs::read_dir(&coll_dir) {
                for entry in rd.flatten() {
                    if remaining.is_empty() {
                        break;
                    }
                    let p = entry.path();
                    if !p
                        .extension()
                        .and_then(|x| x.to_str())
                        .map(|x| x.eq_ignore_ascii_case("col"))
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    let key = format!("loose::{}", p.file_name().and_then(|n| n.to_str()).unwrap_or(""));
                    if already_parsed.contains(&key) {
                        continue;
                    }
                    if let Ok(bytes) = fs::read(&p) {
                        if let Ok(models) = parse_col_archive(&bytes) {
                            for m in models {
                                let low_m = m.model_name.to_ascii_lowercase();
                                remaining.remove(&low_m);
                                newly_loaded.entry(low_m).or_insert_with(|| Some(Arc::new(m)));
                            }
                        }
                    }
                    newly_parsed_archives.push(key);
                }
            }
        }

        let scanned_everything = !remaining.is_empty();
        // Mark any still-missing names as None so we don't re-scan for them
        for miss in remaining {
            newly_loaded.entry(miss).or_insert(None);
        }

        let mut guard = self.col_cache.write().unwrap();
        for (k, v) in newly_loaded {
            guard.models.entry(k).or_insert(v);
        }
        for a in newly_parsed_archives {
            guard.parsed_archives.insert(a);
        }
        if scanned_everything {
            guard.all_scanned = true;
        }
    }

    pub fn get_cached_col(&self, model_name: &str) -> Option<Arc<ColModel>> {
        let guard = self.col_cache.read().unwrap();
        guard
            .models
            .get(&model_name.to_ascii_lowercase())
            .and_then(|opt| opt.clone())
    }

    /// Check `data/water.dat` polygons at `(x, y)` to know whether there is water and its exact Z.
    pub fn probe_water(&self, x: f32, y: f32) -> Option<(f32, u32)> {
        let mut best: Option<(f32, u32)> = None;
        for poly in &self.water_polys {
            if x < poly.min_x || x > poly.max_x || y < poly.min_y || y > poly.max_y {
                continue;
            }
            // Test triangles: for 4-vert GTA water.dat quad (v0,v1,v2,v3 in row-major order),
            // triangles are (0,1,3) and (0,3,2) — also check (0,1,2) & (1,2,3) for safety.
            let hit_z = if poly.verts.len() == 4 {
                point_in_tri_z(x, y, poly.verts[0], poly.verts[1], poly.verts[3])
                    .or_else(|| point_in_tri_z(x, y, poly.verts[0], poly.verts[3], poly.verts[2]))
                    .or_else(|| point_in_tri_z(x, y, poly.verts[0], poly.verts[1], poly.verts[2]))
                    .or_else(|| point_in_tri_z(x, y, poly.verts[1], poly.verts[2], poly.verts[3]))
            } else if poly.verts.len() == 3 {
                point_in_tri_z(x, y, poly.verts[0], poly.verts[1], poly.verts[2])
            } else {
                None
            };
            if let Some(wz) = hit_z {
                // Ignore interior-only pools (Z > 500) unless caller is in high altitude
                if wz < 450.0 {
                    if best.map(|(bz, _)| wz > bz).unwrap_or(true) {
                        best = Some((wz, poly.flags));
                    }
                }
            }
        }
        best
    }
}

/// Access or lazily build the cached `WorldAtlas` on `EngineSession`.
pub fn get_world_atlas(session: &EngineSession) -> Result<Arc<WorldAtlas>, String> {
    if let Some(atlas) = session.world_atlas.get() {
        return Ok(Arc::clone(atlas));
    }
    let built = Arc::new(WorldAtlas::build(session)?);
    let _ = session.world_atlas.set(Arc::clone(&built));
    Ok(session
        .world_atlas
        .get()
        .map(Arc::clone)
        .unwrap_or(built))
}

// =========================================================================
// 5. 3D MATH & EXACT `.COL` RAYCAST ENGINE (TRIANGLES + BOXES + SPHERES)
// =========================================================================

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-6 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [0.0, 0.0, 1.0]
    }
}

#[inline]
fn quat_normalize(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-6 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Rotate vector `v` by unit quaternion `q = [qx, qy, qz, qw]`.
#[inline]
fn quat_rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[0], q[1], q[2]];
    let s = q[3];
    let t = cross3(u, v);
    let t2 = [t[0] * 2.0, t[1] * 2.0, t[2] * 2.0];
    let ut = cross3(u, t2);
    [
        v[0] + s * t2[0] + ut[0],
        v[1] + s * t2[1] + ut[1],
        v[2] + s * t2[2] + ut[2],
    ]
}

/// Barycentric 2D point-in-triangle test returning interpolated Z if inside.
fn point_in_tri_z(px: f32, py: f32, a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Option<f32> {
    let v0x = c[0] - a[0];
    let v0y = c[1] - a[1];
    let v1x = b[0] - a[0];
    let v1y = b[1] - a[1];
    let v2x = px - a[0];
    let v2y = py - a[1];

    let dot00 = v0x * v0x + v0y * v0y;
    let dot01 = v0x * v1x + v0y * v1y;
    let dot02 = v0x * v2x + v0y * v2y;
    let dot11 = v1x * v1x + v1y * v1y;
    let dot12 = v1x * v2x + v1y * v2y;

    let denom = dot00 * dot11 - dot01 * dot01;
    if denom.abs() < 1e-6 {
        return None;
    }
    let inv = 1.0 / denom;
    let u = (dot11 * dot02 - dot01 * dot12) * inv;
    let v = (dot00 * dot12 - dot01 * dot02) * inv;
    if u >= -1e-4 && v >= -1e-4 && (u + v) <= 1.0001 {
        let w = 1.0 - u - v;
        Some(w * a[2] + v * b[2] + u * c[2])
    } else {
        None
    }
}

/// Möller–Trumbore ray-triangle intersection (double-sided) returning `(t, geometric_normal)`.
fn ray_triangle(
    orig: [f32; 3],
    dir: [f32; 3],
    v0: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
) -> Option<(f32, [f32; 3])> {
    let e1 = sub3(v1, v0);
    let e2 = sub3(v2, v0);
    let pvec = cross3(dir, e2);
    let det = dot3(e1, pvec);
    if det.abs() < 1e-6 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = sub3(orig, v0);
    let u = dot3(tvec, pvec) * inv_det;
    if !(-1e-4..=1.0001).contains(&u) {
        return None;
    }
    let qvec = cross3(tvec, e1);
    let v = dot3(dir, qvec) * inv_det;
    if v < -1e-4 || (u + v) > 1.0001 {
        return None;
    }
    let t = dot3(e2, qvec) * inv_det;
    if t < 0.0 {
        return None;
    }
    let mut n = normalize3(cross3(e1, e2));
    // Ensure normal faces against the downward ray
    if dot3(n, dir) > 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    Some((t, n))
}

/// Ray-AABB slab intersection returning entry `(t, outward_normal)` if hit.
fn ray_aabb(
    orig: [f32; 3],
    dir: [f32; 3],
    bmin: [f32; 3],
    bmax: [f32; 3],
) -> Option<(f32, [f32; 3])> {
    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;
    let mut hit_normal = [0.0f32, 0.0, 1.0];

    for axis in 0..3 {
        if dir[axis].abs() < 1e-7 {
            if orig[axis] < bmin[axis] || orig[axis] > bmax[axis] {
                return None;
            }
        } else {
            let inv_d = 1.0 / dir[axis];
            let mut t1 = (bmin[axis] - orig[axis]) * inv_d;
            let mut t2 = (bmax[axis] - orig[axis]) * inv_d;
            let mut n_sign = -1.0f32;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                n_sign = 1.0;
            }
            if t1 > tmin {
                tmin = t1;
                hit_normal = [0.0, 0.0, 0.0];
                hit_normal[axis] = n_sign;
            }
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    Some((tmin, hit_normal))
}

/// Ray-sphere intersection returning entry `(t, outward_normal)` if hit.
fn ray_sphere(
    orig: [f32; 3],
    dir: [f32; 3],
    center: [f32; 3],
    radius: f32,
) -> Option<(f32, [f32; 3])> {
    if radius <= 0.0 {
        return None;
    }
    let oc = sub3(orig, center);
    let b = dot3(oc, dir);
    let c = dot3(oc, oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t = if -b - sqrt_d >= 0.0 {
        -b - sqrt_d
    } else if -b + sqrt_d >= 0.0 {
        -b + sqrt_d
    } else {
        return None;
    };
    let hit = [orig[0] + dir[0] * t, orig[1] + dir[1] * t, orig[2] + dir[2] * t];
    let n = normalize3(sub3(hit, center));
    Some((t, n))
}

#[derive(Debug, Clone, Serialize)]
pub struct SurfaceHit {
    pub z: f32,
    pub normal: [f32; 3],
    pub slope_deg: f32,
    pub walkable: bool,
    pub material_id: u8,
    pub material_code: &'static str,
    pub material_label_pt: &'static str,
    pub surface_group: &'static str,
    pub model_name: String,
    pub model_id: u32,
    pub semantic_category: &'static str,
    pub region: String,
    pub ipl_label: String,
    pub instance_index: usize,
    pub primitive: &'static str,
}

/// Compute world-space AABB of an instance from its `.col` bounds (or fallback radius).
fn instance_world_bounds(inst: &WorldInstance, col: Option<&ColModel>) -> ([f32; 3], [f32; 3]) {
    let Some(c) = col else {
        return (
            [inst.pos[0] - 2.0, inst.pos[1] - 2.0, inst.pos[2] - 2.0],
            [inst.pos[0] + 2.0, inst.pos[1] + 2.0, inst.pos[2] + 2.0],
        );
    };
    // Local->world rotation is conjugate of GTA SA IPL quaternion: (-rx, -ry, -rz, rw)
    let q_world = quat_normalize([-inst.rot[0], -inst.rot[1], -inst.rot[2], inst.rot[3]]);
    let bmin = c.bounds.min;
    let bmax = c.bounds.max;
    let mut wmin = [f32::INFINITY; 3];
    let mut wmax = [f32::NEG_INFINITY; 3];
    for ix in 0..2 {
        for iy in 0..2 {
            for iz in 0..2 {
                let corner = [
                    if ix == 0 { bmin[0] } else { bmax[0] },
                    if iy == 0 { bmin[1] } else { bmax[1] },
                    if iz == 0 { bmin[2] } else { bmax[2] },
                ];
                let r = quat_rotate(q_world, corner);
                for k in 0..3 {
                    let wp = inst.pos[k] + r[k];
                    wmin[k] = wmin[k].min(wp);
                    wmax[k] = wmax[k].max(wp);
                }
            }
        }
    }
    (wmin, wmax)
}

/// Heights (z) of every exterior `.col` surface hit by a vertical ray at `(x, y)`, highest first.
/// Empty when no GTA folder is open or nothing is hit.
pub(crate) fn surface_heights_at(session: &EngineSession, x: f32, y: f32) -> Vec<f32> {
    let Ok(root) = session.require_gta_root() else {
        return Vec::new();
    };
    let Ok(atlas) = get_world_atlas(session) else {
        return Vec::new();
    };
    raycast_vertical_surfaces(&atlas, root, x, y, Some(0))
        .into_iter()
        .map(|h| h.z)
        .collect()
}

/// Cast a vertical ray downward at `(x, y)` through all nearby `.col` models and return every hit surface.
fn raycast_vertical_surfaces(
    atlas: &WorldAtlas,
    gta_root: &Path,
    x: f32,
    y: f32,
    interior_filter: Option<i32>,
) -> Vec<SurfaceHit> {
    // 180m search radius catches even huge terrain/road/bridge tiles whose pivot is far away
    let cand_indices = atlas.query_grid_radius(x, y, 190.0);
    let mut candidates: Vec<&WorldInstance> = Vec::new();
    let mut model_names: Vec<String> = Vec::new();
    let mut region_hints: HashSet<String> = HashSet::new();

    for idx in cand_indices {
        let inst = &atlas.instances[idx];
        if inst.is_lod {
            continue;
        }
        if let Some(int_f) = interior_filter {
            if inst.interior != int_f {
                continue;
            }
        }
        let dist2d = (inst.pos[0] - x).hypot(inst.pos[1] - y);
        if dist2d > 220.0 {
            continue;
        }
        candidates.push(inst);
        model_names.push(inst.model_name.clone());
        region_hints.insert(inst.region.clone());
    }

    let hints_vec: Vec<String> = region_hints.into_iter().collect();
    atlas.ensure_collisions_loaded(gta_root, &model_names, &hints_vec);

    let ray_origin_z = 1600.0f32;
    let ray_origin_w = [x, y, ray_origin_z];
    let ray_dir_w = [0.0f32, 0.0, -1.0];

    let mut hits: Vec<SurfaceHit> = Vec::new();

    for inst in candidates {
        let Some(col) = atlas.get_cached_col(&inst.model_name) else {
            continue;
        };

        // Fast sphere reject in 2D (sphere_center rotated or conservative radius)
        let max_reach = col.bounds.sphere_radius
            + (col.bounds.sphere_center[0].hypot(col.bounds.sphere_center[1]))
            + 4.0;
        let dist2d = (inst.pos[0] - x).hypot(inst.pos[1] - y);
        if dist2d > max_reach {
            continue;
        }

        // GTA SA IPL quaternion `inst.rot` is already world->local (conjugate of local->world)
        let q_inv = quat_normalize(inst.rot);
        let q_world = [-q_inv[0], -q_inv[1], -q_inv[2], q_inv[3]];

        let rel_origin = sub3(ray_origin_w, inst.pos);
        let orig_l = quat_rotate(q_inv, rel_origin);
        let dir_l = normalize3(quat_rotate(q_inv, ray_dir_w));

        // Fast local AABB bounds test
        if ray_aabb(orig_l, dir_l, col.bounds.min, col.bounds.max).is_none() {
            continue;
        }

        // 1. Test collision mesh triangles
        let num_tris = col.mesh_indices.len() / 3;
        for ti in 0..num_tris {
            let i0 = col.mesh_indices[ti * 3] as usize * 3;
            let i1 = col.mesh_indices[ti * 3 + 1] as usize * 3;
            let i2 = col.mesh_indices[ti * 3 + 2] as usize * 3;
            if i0 + 2 >= col.mesh_vertices.len()
                || i1 + 2 >= col.mesh_vertices.len()
                || i2 + 2 >= col.mesh_vertices.len()
            {
                continue;
            }
            let v0 = [col.mesh_vertices[i0], col.mesh_vertices[i0 + 1], col.mesh_vertices[i0 + 2]];
            let v1 = [col.mesh_vertices[i1], col.mesh_vertices[i1 + 1], col.mesh_vertices[i1 + 2]];
            let v2 = [col.mesh_vertices[i2], col.mesh_vertices[i2 + 1], col.mesh_vertices[i2 + 2]];

            if let Some((t, n_local)) = ray_triangle(orig_l, dir_l, v0, v1, v2) {
                let hit_z = ray_origin_z - t;
                let n_world = normalize3(quat_rotate(q_world, n_local));
                let nz = n_world[2].clamp(-1.0, 1.0);
                let slope_deg = nz.abs().acos().to_degrees();
                let mat_id = col.mesh_materials.get(ti).copied().unwrap_or(0);
                let (mcode, mlabel, mgroup) = surface_material_info(mat_id);
                hits.push(SurfaceHit {
                    z: round2(hit_z),
                    normal: [round2(n_world[0]), round2(n_world[1]), round2(n_world[2])],
                    slope_deg: round1(slope_deg),
                    walkable: nz >= 0.45 && slope_deg <= 55.0,
                    material_id: mat_id,
                    material_code: mcode,
                    material_label_pt: mlabel,
                    surface_group: mgroup,
                    model_name: inst.model_name.clone(),
                    model_id: inst.model_id,
                    semantic_category: inst.semantic_category,
                    region: inst.region.clone(),
                    ipl_label: inst.ipl_label.clone(),
                    instance_index: inst.instance_index,
                    primitive: "triangle",
                });
            }
        }

        // 2. Test collision boxes
        for b in &col.boxes {
            if let Some((t, n_local)) = ray_aabb(orig_l, dir_l, b.min, b.max) {
                let hit_z = ray_origin_z - t;
                let n_world = normalize3(quat_rotate(q_world, n_local));
                let nz = n_world[2].clamp(-1.0, 1.0);
                let slope_deg = nz.abs().acos().to_degrees();
                let (mcode, mlabel, mgroup) = surface_material_info(b.material);
                hits.push(SurfaceHit {
                    z: round2(hit_z),
                    normal: [round2(n_world[0]), round2(n_world[1]), round2(n_world[2])],
                    slope_deg: round1(slope_deg),
                    walkable: nz >= 0.45 && slope_deg <= 55.0,
                    material_id: b.material,
                    material_code: mcode,
                    material_label_pt: mlabel,
                    surface_group: mgroup,
                    model_name: inst.model_name.clone(),
                    model_id: inst.model_id,
                    semantic_category: inst.semantic_category,
                    region: inst.region.clone(),
                    ipl_label: inst.ipl_label.clone(),
                    instance_index: inst.instance_index,
                    primitive: "box",
                });
            }
        }

        // 3. Test collision spheres
        for s in &col.spheres {
            if let Some((t, n_local)) = ray_sphere(orig_l, dir_l, s.center, s.radius) {
                let hit_z = ray_origin_z - t;
                let n_world = normalize3(quat_rotate(q_world, n_local));
                let nz = n_world[2].clamp(-1.0, 1.0);
                let slope_deg = nz.abs().acos().to_degrees();
                let (mcode, mlabel, mgroup) = surface_material_info(s.material);
                hits.push(SurfaceHit {
                    z: round2(hit_z),
                    normal: [round2(n_world[0]), round2(n_world[1]), round2(n_world[2])],
                    slope_deg: round1(slope_deg),
                    walkable: nz >= 0.45 && slope_deg <= 55.0,
                    material_id: s.material,
                    material_code: mcode,
                    material_label_pt: mlabel,
                    surface_group: mgroup,
                    model_name: inst.model_name.clone(),
                    model_id: inst.model_id,
                    semantic_category: inst.semantic_category,
                    region: inst.region.clone(),
                    ipl_label: inst.ipl_label.clone(),
                    instance_index: inst.instance_index,
                    primitive: "sphere",
                });
            }
        }
    }

    // Sort highest Z first & deduplicate coplanar hits within 0.08m from the same model
    hits.sort_by(|a, b| b.z.partial_cmp(&a.z).unwrap_or(std::cmp::Ordering::Equal));
    let mut deduped: Vec<SurfaceHit> = Vec::with_capacity(hits.len());
    for h in hits {
        let is_dup = deduped.iter().any(|prev| {
            (prev.z - h.z).abs() < 0.08 && prev.model_name.eq_ignore_ascii_case(&h.model_name)
        });
        if !is_dup {
            deduped.push(h);
        }
    }
    deduped
}

fn cardinal_direction(dx: f32, dy: f32) -> &'static str {
    let angle = dy.atan2(dx).to_degrees(); // 0=East, 90=North, -90=South, +-180=West
    match angle {
        a if (-22.5..22.5).contains(&a) => "Leste (E)",
        a if (22.5..67.5).contains(&a) => "Nordeste (NE)",
        a if (67.5..112.5).contains(&a) => "Norte (N)",
        a if (112.5..157.5).contains(&a) => "Noroeste (NW)",
        a if (-67.5..-22.5).contains(&a) => "Sudeste (SE)",
        a if (-112.5..-67.5).contains(&a) => "Sul (S)",
        a if (-157.5..-112.5).contains(&a) => "Sudoeste (SW)",
        _ => "Oeste (W)",
    }
}

fn pick_best_ground_hit<'a>(hits: &'a [SurfaceHit], prefer_surface: &str) -> Option<&'a SurfaceHit> {
    if hits.is_empty() {
        return None;
    }
    let walkable: Vec<&SurfaceHit> = hits.iter().filter(|h| h.walkable).collect();
    let pool: Vec<&SurfaceHit> = if !walkable.is_empty() {
        walkable
    } else {
        hits.iter().collect()
    };

    match prefer_surface.trim().to_ascii_lowercase().as_str() {
        "highest" | "roof" | "top" => pool.first().copied(),
        "lowest" | "seabed" => pool.last().copied(),
        _ => {
            // "ground": prefer natural ground/road/sidewalk/sand/grass/pier/bridge over building roofs
            // when there is a walkable surface below a tall building roof, OR pick the highest walkable ground.
            if let Some(best_road_or_ground) = pool.iter().find(|h| {
                matches!(
                    h.surface_group,
                    "road" | "sidewalk" | "sand" | "grass" | "dirt" | "wood"
                ) || matches!(
                    h.semantic_category,
                    "roads_bridges" | "rural_farm" | "beach_water"
                )
            }) {
                Some(*best_road_or_ground)
            } else {
                pool.first().copied()
            }
        }
    }
}

/// Probe a single `(x, y)` point with full 3D `.col` raycast + `water.dat` + zone + placement guide.
fn probe_single_point(
    atlas: &WorldAtlas,
    gta_root: &Path,
    x: f32,
    y: f32,
    prefer_surface: &str,
    model_name: Option<&str>,
    interior_filter: Option<i32>,
) -> Value {
    let surfaces = raycast_vertical_surfaces(atlas, gta_root, x, y, interior_filter);
    let water = atlas.probe_water(x, y);
    let chosen = pick_best_ground_hit(&surfaces, prefer_surface);

    // Where the reported height comes from. Without a `.col` hit or water there is no measurement,
    // and the height stays unknown instead of a placeholder that looks measured.
    let ground_source = if chosen.is_some() {
        "col_raycast"
    } else if water.is_some() {
        "water_surface"
    } else {
        "none"
    };
    let measured_z = chosen.map(|h| h.z).or_else(|| water.map(|(wz, _)| wz));
    // Only used for zone lookup when nothing was measured.
    let surface_z = measured_z.unwrap_or(0.0);

    let highest_z = surfaces.first().map(|h| h.z);

    // Clearance above chosen ground surface (distance to next surface above it, if any)
    let clearance_above_m = chosen.and_then(|g| {
        surfaces
            .iter()
            .filter(|h| h.z > g.z + 0.35)
            .map(|h| round2(h.z - g.z))
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    });

    let (zone_name, city) = lookup_zone_name(&atlas.zones, x, y, surface_z);

    // Determine covering IPL region(s)
    let mut regions_here: Vec<String> = surfaces
        .iter()
        .map(|s| s.region.clone())
        .collect();
    if regions_here.is_empty() {
        for r in atlas.regions.values() {
            if x >= r.min_xy[0] - 50.0
                && x <= r.max_xy[0] + 50.0
                && y >= r.min_xy[1] - 50.0
                && y <= r.max_xy[1] + 50.0
            {
                regions_here.push(r.region.clone());
            }
        }
    }
    regions_here.sort();
    regions_here.dedup();
    let primary_region = chosen
        .map(|h| h.region.clone())
        .or_else(|| regions_here.first().cloned())
        .unwrap_or_else(|| "LAe".to_string());

    // Optional model-specific grounded Z using its real `.col` bounds.min[2]
    let model_grounded_pos = model_name.and_then(|mn| {
        let trim = mn.trim();
        if trim.is_empty() {
            return None;
        }
        atlas.ensure_collisions_loaded(gta_root, &[trim.to_string()], &regions_here);
        let col = atlas.get_cached_col(trim)?;
        let min_z = col.bounds.min[2];
        let pivot_above_bottom = if min_z < 0.0 { -min_z } else { 0.0 };
        Some(json!({
            "model_name": trim,
            "col_bounds_min_z": round2(min_z),
            "col_bounds_max_z": round2(col.bounds.max[2]),
            "model_height_m": round2(col.bounds.max[2] - col.bounds.min[2]),
            "grounded_pos": [round2(x), round2(y), round2(surface_z + pivot_above_bottom)]
        }))
    });

    let is_underwater = water
        .map(|(wz, _)| chosen.map(|g| g.z < wz - 0.15).unwrap_or(true))
        .unwrap_or(false);
    let water_depth = water.and_then(|(wz, _)| chosen.map(|g| round2((wz - g.z).max(0.0))));

    // Nearest iconic landmark for orientation context
    let nearest_lm = WORLD_LANDMARKS
        .iter()
        .map(|lm| (lm, (lm.pos[0] - x).hypot(lm.pos[1] - y)))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

    let placement_ready = match measured_z {
        Some(z) => json!({
            "surface_z": round2(z),
            "ped_pos": [round2(x), round2(y), round2(z + 1.0)],
            "vehicle_pos": [round2(x), round2(y), round2(z + 0.85)],
            "object_base_pos": [round2(x), round2(y), round2(z)],
            "camera_eye_threejs_pos": [round2(x), round2(z + 1.7), round2(-y)],
            "model_grounded": model_grounded_pos,
            "note": if ground_source == "water_surface" {
                "ATENÇÃO: nenhuma colisão encontrada; estas posições estão na SUPERFÍCIE DA ÁGUA, não em chão firme. No Modo Diretor, o pivô de Peds fica ~1.0m acima dos pés e o de veículos ~0.85m acima dos pneus."
            } else {
                "No Modo Diretor, o pivô de Peds fica ~1.0m acima dos pés (use `ped_pos`) e veículos ~0.85m acima dos pneus (use `vehicle_pos`). No Modo Edição de Mapa (.ipl), use `model_grounded.grounded_pos` (ou `object_base_pos`)."
            }
        }),
        None => json!({
            "surface_z": Value::Null,
            "ped_pos": Value::Null,
            "vehicle_pos": Value::Null,
            "object_base_pos": Value::Null,
            "camera_eye_threejs_pos": Value::Null,
            "model_grounded": Value::Null,
            "note": "Altura do chão DESCONHECIDA: nenhuma colisão .col nem água sob este ponto. Não há posição pronta; não use um z inventado."
        }),
    };
    let not_found = (ground_source == "none").then(|| json!({
        "reason": "Nenhum triângulo/caixa/esfera de colisão .col das regiões indexadas cobre este (x, y), e não há água em DATA/water.dat.",
        "likely_causes": [
            "ponto fora do mapa ou no vazio entre ilhas",
            "colisão de um modelo que não está nos IPLs indexados (ex.: interior, mod no ModLoader ainda não indexado)",
            "coordenadas trocadas (ex.: câmera em [x, z, −y] passada como [x, y, z])"
        ],
        "next_steps": "Confira `location.covering_regions`, teste pontos vizinhos (`gta_world_probe_ground` aceita até 64 pontos) ou posicione um ator e confira com `gta_director_capture_frame`."
    }));

    json!({
        "query_xy": [round2(x), round2(y)],
        "ground_found": chosen.is_some(),
        "ground_source": ground_source,
        "ground_z": measured_z.map(round2),
        "ground_not_found": not_found,
        "highest_surface_z": highest_z,
        "surface_material": chosen.map(|h| json!({
            "id": h.material_id,
            "code": h.material_code,
            "label_pt": h.material_label_pt,
            "group": h.surface_group,
            "slope_deg": h.slope_deg,
            "walkable": h.walkable,
            "normal": h.normal,
            "model_name": h.model_name,
            "semantic_category": h.semantic_category,
            "ipl_label": h.ipl_label,
        })),
        "clearance_above_m": clearance_above_m,
        "water": {
            "has_water": water.is_some(),
            "water_z": water.map(|(wz, _)| round2(wz)),
            "water_flags": water.map(|(_, f)| f),
            "is_underwater": is_underwater,
            "water_depth_m": water_depth,
        },
        "location": {
            "zone": zone_name,
            "city": city,
            "primary_region": primary_region,
            "covering_regions": regions_here,
            "nearest_landmark": nearest_lm.map(|(lm, d)| json!({
                "id": lm.id,
                "name": lm.name,
                "distance_m": round1(d),
                "direction_from_landmark": cardinal_direction(x - lm.pos[0], y - lm.pos[1]),
            })),
        },
        "placement_ready": placement_ready,
        "all_surfaces_count": surfaces.len(),
        "all_surfaces": surfaces.into_iter().take(12).collect::<Vec<_>>(),
    })
}

/// Resolve a place name (landmark, zone, ENEX entrance or IPL region) to `(x, y, label)` for other services.
pub(crate) fn resolve_place_xy(session: &EngineSession, query: &str) -> Result<(f32, f32, String), String> {
    let atlas = get_world_atlas(session)?;
    resolve_place_to_xy(&atlas, query).map(|(x, y, label, _)| (x, y, label))
}

/// Resolve a free-text place query (landmark, official zone, ENEX shop/house, or IPL region) to `(x, y, label)`.
fn resolve_place_to_xy(atlas: &WorldAtlas, query: &str) -> Result<(f32, f32, String, String), String> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Err("Informe um nome de local ou coordenadas `(x, y)`.".to_string());
    }
    let tokens: Vec<&str> = q.split_whitespace().collect();

    // 1. Curated landmarks (highest semantic precision)
    let mut best_lm: Option<(&WorldLandmark, usize)> = None;
    for lm in WORLD_LANDMARKS {
        let hay = format!(
            "{} {} {} {} {} {}",
            lm.id, lm.name, lm.aliases, lm.city, lm.region, lm.description
        )
        .to_ascii_lowercase();
        let mut score = 0usize;
        if lm.id == q || lm.name.to_ascii_lowercase() == q {
            score += 100;
        } else if hay.contains(&q) {
            score += 50;
        }
        for t in &tokens {
            if hay.contains(t) {
                score += 10;
            }
        }
        if score > 0 && best_lm.map(|(_, bs)| score > bs).unwrap_or(true) {
            best_lm = Some((lm, score));
        }
    }
    if let Some((lm, score)) = best_lm {
        if score >= 20 {
            return Ok((lm.pos[0], lm.pos[1], lm.name.to_string(), lm.region.to_string()));
        }
    }

    // 2. Official zones (info.zon + GXT display name)
    for z in &atlas.zones {
        if z.display_name.to_ascii_lowercase().contains(&q)
            || z.zone_id.to_ascii_lowercase() == q
            || z.gxt_key.to_ascii_lowercase() == q
        {
            return Ok((
                z.center[0],
                z.center[1],
                format!("{} ({})", z.display_name, z.city),
                String::new(),
            ));
        }
    }

    // 3. ENEX interior entrances (Cluckin' Bell, Burger Shot, Binco, Ammu-Nation, etc.)
    for e in &atlas.enex_entries {
        let hay = format!("{} {} {} {}", e.name, e.label_pt, e.zone_name, e.city).to_ascii_lowercase();
        if tokens.iter().all(|t| hay.contains(t)) {
            return Ok((
                e.enter_pos[0],
                e.enter_pos[1],
                format!("{} — {} ({})", e.label_pt, e.zone_name, e.city),
                e.region.clone(),
            ));
        }
    }

    // 4. IPL Region code directly (e.g. "LAe", "LAw2", "SFn", "vegasE")
    if let Some(r) = atlas
        .regions
        .values()
        .find(|r| r.region.eq_ignore_ascii_case(&q))
    {
        return Ok((
            r.center_xy[0],
            r.center_xy[1],
            format!("Região {} ({})", r.region, r.macro_zone),
            r.region.clone(),
        ));
    }

    // Fallback to lower-scoring landmark match if any
    if let Some((lm, _)) = best_lm {
        return Ok((lm.pos[0], lm.pos[1], lm.name.to_string(), lm.region.to_string()));
    }

    Err(format!(
        "Localidade '{query}' não encontrada no Atlas de San Andreas. Use `gta_world_overview` ou `gta_world_resolve_location` para explorar zonas, bairros e marcos."
    ))
}

// =========================================================================
// 6. PUBLIC MCP SERVICE FUNCTIONS (7 TOOLS + GUIDE RESOURCE)
// =========================================================================

/// Tool 1: Macro overview of the entire San Andreas map (cities, regions, bounds, stats, 65+ landmarks).
pub fn world_overview(session: &EngineSession) -> Result<Value, String> {
    let atlas = get_world_atlas(session)?;

    let mut by_city_zones: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for z in &atlas.zones {
        let entry = by_city_zones.entry(z.city.clone()).or_default();
        if !entry.contains(&z.display_name) {
            entry.push(z.display_name.clone());
        }
    }
    for list in by_city_zones.values_mut() {
        list.sort();
    }

    let mut landmarks_by_city: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for lm in WORLD_LANDMARKS {
        landmarks_by_city.entry(lm.city).or_default().push(json!({
            "id": lm.id,
            "name": lm.name,
            "category": lm.category,
            "region": lm.region,
            "pos": lm.pos,
            "description": lm.description,
        }));
    }

    let mut category_totals: BTreeMap<&str, usize> = BTreeMap::new();
    for inst in &atlas.instances {
        if !inst.is_lod {
            *category_totals.entry(inst.semantic_category).or_insert(0) += 1;
        }
    }

    Ok(json!({
        "map_bounds_gta_sa": {
            "x_range": [-3000.0, 3000.0],
            "y_range": [-3000.0, 3000.0],
            "sea_level_z": 0.0,
            "highest_peak": { "name": "Mount Chiliad", "pos": [-2325.0, -1620.0, 483.7] },
            "coordinate_system": "GTA SA Z-up (+X = Leste, +Y = Norte, +Z = Cima). Para câmeras Three.js do Modo Diretor: (x_3js = x_gta, y_3js = z_gta, z_3js = -y_gta)."
        },
        "indexed_totals": {
            "official_zones": atlas.zones.len(),
            "unique_neighborhoods": by_city_zones.values().map(|v| v.len()).sum::<usize>(),
            "ipl_regions": atlas.regions.len(),
            "total_map_instances": atlas.instances.len(),
            "non_lod_structures": atlas.instances.iter().filter(|i| !i.is_lod).count(),
            "interior_entrances_enex": atlas.enex_entries.len(),
            "garages_grge": atlas.garages.len(),
            "water_polygons": atlas.water_polys.len(),
            "curated_iconic_landmarks": WORLD_LANDMARKS.len(),
        },
        "structures_by_semantic_category": category_totals,
        "regions": atlas.regions.values().collect::<Vec<_>>(),
        "neighborhoods_by_city": by_city_zones,
        "iconic_landmarks_by_city": landmarks_by_city,
    }))
}

/// Tool 2: Forward & reverse geocoding ("Where is X?" OR "What is at (x, y)?") with real `.col` ground height!
pub fn world_resolve_location(
    session: &EngineSession,
    query: Option<&str>,
    x: Option<f32>,
    y: Option<f32>,
    limit: usize,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let atlas = get_world_atlas(session)?;
    let cap = limit.clamp(1, 40);

    // Reverse geocoding mode: (x, y) provided
    if let (Some(px), Some(py)) = (x, y) {
        let ground = probe_single_point(&atlas, root, px, py, "ground", None, Some(0));
        let ground_label = match ground.get("ground_z").and_then(|v| v.as_f64()) {
            Some(z) => format!("chão Z={z:.2}m"),
            None => "altura do chão desconhecida".to_string(),
        };

        let matching_zones: Vec<&WorldZone> = atlas
            .zones
            .iter()
            .filter(|z| px >= z.min[0] && px <= z.max[0] && py >= z.min[1] && py <= z.max[1])
            .collect();

        let mut near_landmarks: Vec<(f32, &WorldLandmark)> = WORLD_LANDMARKS
            .iter()
            .map(|lm| ((lm.pos[0] - px).hypot(lm.pos[1] - py), lm))
            .collect();
        near_landmarks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut near_enex: Vec<(f32, &WorldEnex)> = atlas
            .enex_entries
            .iter()
            .map(|e| ((e.enter_pos[0] - px).hypot(e.enter_pos[1] - py), e))
            .filter(|(d, _)| *d <= 350.0)
            .collect();
        near_enex.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut near_garages: Vec<(f32, &WorldGarage)> = atlas
            .garages
            .iter()
            .map(|g| ((g.center[0] - px).hypot(g.center[1] - py), g))
            .filter(|(d, _)| *d <= 350.0)
            .collect();
        near_garages.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        return Ok(json!({
            "mode": "reverse_geocode",
            "query_xy": [round2(px), round2(py)],
            "ground_probe": ground,
            "zones_at_point": matching_zones.iter().map(|z| json!({
                "zone_id": z.zone_id,
                "name": z.display_name,
                "city": z.city,
                "bounds_xy": [[round1(z.min[0]), round1(z.min[1])], [round1(z.max[0]), round1(z.max[1])]],
            })).collect::<Vec<_>>(),
            "nearest_landmarks": near_landmarks.into_iter().take(6).map(|(d, lm)| json!({
                "id": lm.id,
                "name": lm.name,
                "category": lm.category,
                "region": lm.region,
                "pos": lm.pos,
                "distance_m": round1(d),
                "direction": cardinal_direction(lm.pos[0] - px, lm.pos[1] - py),
                "description": lm.description,
            })).collect::<Vec<_>>(),
            "nearby_interiors_enex": near_enex.into_iter().take(10).map(|(d, e)| json!({
                "name": e.name,
                "label_pt": e.label_pt,
                "category": e.category,
                "enter_pos": e.enter_pos,
                "target_interior": e.target_interior,
                "distance_m": round1(d),
            })).collect::<Vec<_>>(),
            "nearby_garages": near_garages.into_iter().take(5).map(|(d, g)| json!({
                "name": g.name,
                "label_pt": g.label_pt,
                "center": g.center,
                "distance_m": round1(d),
            })).collect::<Vec<_>>(),
            "summary_pt": format!(
                "Ponto ({:.1}, {:.1}, {}) fica em {} ({}).",
                px, py, ground_label,
                ground["location"]["zone"].as_str().unwrap_or("San Andreas"),
                ground["location"]["city"].as_str().unwrap_or("")
            )
        }));
    }

    // Forward text search across Landmarks + Official Zones + ENEX + Garages + Regions
    let q_raw = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Informe `query` (ex.: 'Santa Maria Beach', 'Grove Street', 'Cluckin Bell', 'Area 69') ou coordenadas `x` e `y`.".to_string())?;
    let q = q_raw.to_ascii_lowercase();
    let tokens: Vec<&str> = q.split_whitespace().collect();

    let mut landmark_hits: Vec<(usize, Value)> = Vec::new();
    for lm in WORLD_LANDMARKS {
        let hay = format!("{} {} {} {} {} {}", lm.id, lm.name, lm.aliases, lm.city, lm.region, lm.description).to_ascii_lowercase();
        let mut score = 0usize;
        if lm.id == q || lm.name.to_ascii_lowercase() == q { score += 100; }
        else if hay.contains(&q) { score += 50; }
        for t in &tokens {
            if hay.contains(t) { score += 12; }
        }
        if score > 0 {
            landmark_hits.push((score, json!({
                "kind": "landmark",
                "id": lm.id,
                "name": lm.name,
                "category": lm.category,
                "city": lm.city,
                "region": lm.region,
                "pos": lm.pos,
                "description": lm.description,
            })));
        }
    }
    landmark_hits.sort_by(|a, b| b.0.cmp(&a.0));

    let mut zone_hits: Vec<Value> = Vec::new();
    let mut seen_zones: HashSet<String> = HashSet::new();
    for z in &atlas.zones {
        let hay = format!("{} {} {} {}", z.zone_id, z.gxt_key, z.display_name, z.city).to_ascii_lowercase();
        if tokens.iter().all(|t| hay.contains(t)) {
            let dedup_k = format!("{}|{}", z.display_name, z.city);
            if seen_zones.insert(dedup_k) {
                zone_hits.push(json!({
                    "kind": "official_zone",
                    "zone_id": z.zone_id,
                    "name": z.display_name,
                    "city": z.city,
                    "center": [round1(z.center[0]), round1(z.center[1]), round1(z.center[2])],
                    "bounds_xy": [[round1(z.min[0]), round1(z.min[1])], [round1(z.max[0]), round1(z.max[1])]],
                }));
            }
        }
    }

    let mut enex_hits: Vec<Value> = Vec::new();
    for e in &atlas.enex_entries {
        let hay = format!("{} {} {} {} {}", e.name, e.category, e.label_pt, e.zone_name, e.city).to_ascii_lowercase();
        if tokens.iter().all(|t| hay.contains(t)) {
            enex_hits.push(json!({
                "kind": "interior_enex",
                "name": e.name,
                "label_pt": e.label_pt,
                "category": e.category,
                "enter_pos": e.enter_pos,
                "exit_pos": e.exit_pos,
                "target_interior": e.target_interior,
                "zone": e.zone_name,
                "city": e.city,
                "region": e.region,
            }));
        }
    }

    let mut garage_hits: Vec<Value> = Vec::new();
    for g in &atlas.garages {
        let hay = format!("{} {} {} {}", g.name, g.label_pt, g.zone_name, g.city).to_ascii_lowercase();
        if tokens.iter().all(|t| hay.contains(t)) {
            garage_hits.push(json!({
                "kind": "garage",
                "name": g.name,
                "label_pt": g.label_pt,
                "center": g.center,
                "zone": g.zone_name,
                "city": g.city,
                "region": g.region,
            }));
        }
    }

    // Automatically run an exact 3D `.col` ground probe on the top hit so the AI immediately has ground_z!
    let top_xy: Option<(f32, f32)> = landmark_hits
        .first()
        .and_then(|(_, v)| {
            let p = v.get("pos")?.as_array()?;
            Some((p[0].as_f64()? as f32, p[1].as_f64()? as f32))
        })
        .or_else(|| {
            zone_hits.first().and_then(|v| {
                let p = v.get("center")?.as_array()?;
                Some((p[0].as_f64()? as f32, p[1].as_f64()? as f32))
            })
        })
        .or_else(|| {
            enex_hits.first().and_then(|v| {
                let p = v.get("enter_pos")?.as_array()?;
                Some((p[0].as_f64()? as f32, p[1].as_f64()? as f32))
            })
        });

    let top_ground_probe = top_xy.map(|(tx, ty)| {
        probe_single_point(&atlas, root, tx, ty, "ground", None, Some(0))
    });

    Ok(json!({
        "mode": "forward_search",
        "query": q_raw,
        "top_match_ground_probe": top_ground_probe,
        "landmarks": landmark_hits.into_iter().take(cap).map(|(_, v)| v).collect::<Vec<_>>(),
        "official_zones": zone_hits.into_iter().take(cap).collect::<Vec<_>>(),
        "interiors_enex": enex_hits.into_iter().take(cap).collect::<Vec<_>>(),
        "garages": garage_hits.into_iter().take(cap).collect::<Vec<_>>(),
    }))
}

/// Tool 3: Exact 3D `.col` raycast ground & surface probe for 1 point or a batch of up to 64 points.
pub fn world_probe_ground(
    session: &EngineSession,
    x: Option<f32>,
    y: Option<f32>,
    points: Option<&[[f32; 2]]>,
    prefer_surface: Option<&str>,
    model_name: Option<&str>,
    interior: Option<i32>,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let atlas = get_world_atlas(session)?;
    let pref = prefer_surface.unwrap_or("ground");
    let int_filter = Some(interior.unwrap_or(0));

    if let Some(batch) = points {
        if batch.is_empty() {
            return Err("Lista `points` está vazia.".to_string());
        }
        let mut results = Vec::with_capacity(batch.len().min(64));
        for &[px, py] in batch.iter().take(64) {
            results.push(probe_single_point(&atlas, root, px, py, pref, model_name, int_filter));
        }
        return Ok(json!({
            "mode": "batch_probe",
            "prefer_surface": pref,
            "count": results.len(),
            "results": results,
        }));
    }

    let (px, py) = match (x, y) {
        (Some(a), Some(b)) => (a, b),
        _ => {
            return Err(
                "Informe `x` e `y` (para 1 ponto) ou `points: [[x1,y1], [x2,y2], ...]` (para até 64 pontos em lote)."
                    .to_string(),
            )
        }
    };

    Ok(probe_single_point(
        &atlas,
        root,
        px,
        py,
        pref,
        model_name,
        int_filter,
    ))
}

/// Tool 4: Complete 3D area radar around `(x, y)` or a named `location` with real world bounds, heights,
/// buildings, roads, trees, ENEX doors, garages, water & IPL instance indices for Map Editor + Director Mode!
pub fn world_inspect_area(
    session: &EngineSession,
    x: Option<f32>,
    y: Option<f32>,
    location: Option<&str>,
    radius: f32,
    category: Option<&str>,
    include_lod: bool,
    limit: usize,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let atlas = get_world_atlas(session)?;

    let (cx, cy, place_label) = if let (Some(px), Some(py)) = (x, y) {
        let (zn, ct) = lookup_zone_name(&atlas.zones, px, py, 10.0);
        (px, py, format!("{zn} ({ct})"))
    } else if let Some(loc) = location {
        let (px, py, lbl, _) = resolve_place_to_xy(&atlas, loc)?;
        (px, py, lbl)
    } else {
        return Err("Informe `x` e `y` ou `location` (ex.: 'Grove Street', 'Santa Maria Beach', 'The Strip').".to_string());
    };

    let r = radius.clamp(5.0, 500.0);
    let cap = limit.clamp(1, 250);
    let cat_filter = category.map(|s| s.trim().to_ascii_lowercase());

    let center_ground = probe_single_point(&atlas, root, cx, cy, "ground", None, Some(0));

    let cand_indices = atlas.query_grid_radius(cx, cy, r);
    let mut matched: Vec<(f32, &WorldInstance)> = Vec::new();
    let mut category_counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut regions_in_area: HashSet<String> = HashSet::new();

    for idx in cand_indices {
        let inst = &atlas.instances[idx];
        if !include_lod && inst.is_lod {
            continue;
        }
        let dist = (inst.pos[0] - cx).hypot(inst.pos[1] - cy);
        if dist > r {
            continue;
        }
        if let Some(ref cf) = cat_filter {
            if !cf.is_empty() && cf != "all" && !inst.semantic_category.contains(cf.as_str()) {
                continue;
            }
        }
        *category_counts.entry(inst.semantic_category).or_insert(0) += 1;
        regions_in_area.insert(inst.region.clone());
        matched.push((dist, inst));
    }

    matched.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let total_in_radius = matched.len();

    // Load `.col` bounds for returned objects so AI knows EXACT building footprints & heights!
    let top_models: Vec<String> = matched
        .iter()
        .take(cap)
        .map(|(_, i)| i.model_name.clone())
        .collect();
    let reg_vec: Vec<String> = regions_in_area.iter().cloned().collect();
    atlas.ensure_collisions_loaded(root, &top_models, &reg_vec);

    let objects: Vec<Value> = matched
        .into_iter()
        .take(cap)
        .map(|(dist, inst)| {
            let col = atlas.get_cached_col(&inst.model_name);
            let (wmin, wmax) = instance_world_bounds(inst, col.as_deref());
            let height_m = round1((wmax[2] - wmin[2]).max(0.0));
            let footprint_xy = [round1((wmax[0] - wmin[0]).max(0.0)), round1((wmax[1] - wmin[1]).max(0.0))];
            json!({
                "distance_m": round1(dist),
                "direction": cardinal_direction(inst.pos[0] - cx, inst.pos[1] - cy),
                "model_id": inst.model_id,
                "model_name": inst.model_name,
                "txd_name": inst.txd_name,
                "semantic_category": inst.semantic_category,
                "description_pt": inst.description_pt,
                "pos": [round2(inst.pos[0]), round2(inst.pos[1]), round2(inst.pos[2])],
                "rot": inst.rot,
                "interior": inst.interior,
                "has_collision": col.is_some(),
                "world_bounds_min": [round1(wmin[0]), round1(wmin[1]), round1(wmin[2])],
                "world_bounds_max": [round1(wmax[0]), round1(wmax[1]), round1(wmax[2])],
                "height_m": height_m,
                "footprint_m": footprint_xy,
                "region": inst.region,
                "ipl_label": inst.ipl_label,
                "ipl_key": inst.ipl_key,
                "instance_index": inst.instance_index,
            })
        })
        .collect();

    let nearby_enex: Vec<Value> = atlas
        .enex_entries
        .iter()
        .filter_map(|e| {
            let d = (e.enter_pos[0] - cx).hypot(e.enter_pos[1] - cy);
            if d <= r {
                Some(json!({
                    "distance_m": round1(d),
                    "name": e.name,
                    "label_pt": e.label_pt,
                    "category": e.category,
                    "enter_pos": e.enter_pos,
                    "target_interior": e.target_interior,
                }))
            } else {
                None
            }
        })
        .collect();

    let nearby_garages: Vec<Value> = atlas
        .garages
        .iter()
        .filter_map(|g| {
            let d = (g.center[0] - cx).hypot(g.center[1] - cy);
            if d <= r {
                Some(json!({
                    "distance_m": round1(d),
                    "name": g.name,
                    "label_pt": g.label_pt,
                    "center": g.center,
                }))
            } else {
                None
            }
        })
        .collect();

    let mut reg_sorted: Vec<String> = regions_in_area.into_iter().collect();
    reg_sorted.sort();

    Ok(json!({
        "center_xy": [round2(cx), round2(cy)],
        "location_label": place_label,
        "radius_m": r,
        "regions_in_area": reg_sorted,
        "center_ground_probe": center_ground,
        "total_structures_in_radius": total_in_radius,
        "returned": objects.len(),
        "counts_by_category": category_counts,
        "interiors_enex_in_area": nearby_enex,
        "garages_in_area": nearby_garages,
        "structures": objects,
    }))
}

/// Tool 5: Global map-wide search across ALL ~40,000+ buildings, bridges, towers, shops & props.
pub fn world_find_structures(
    session: &EngineSession,
    query: Option<&str>,
    category: Option<&str>,
    city_or_zone: Option<&str>,
    region: Option<&str>,
    min_height_m: Option<f32>,
    limit: usize,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let atlas = get_world_atlas(session)?;
    let cap = limit.clamp(1, 200);

    let q_low = query.unwrap_or("").trim().to_ascii_lowercase();
    let q_tokens: Vec<&str> = q_low.split_whitespace().collect();
    let cat_low = category.map(|s| s.trim().to_ascii_lowercase());
    let cz_low = city_or_zone.map(|s| s.trim().to_ascii_lowercase());
    let reg_low = region.map(|s| s.trim().to_ascii_lowercase());

    // Pre-expand common PT-BR <-> EN architectural keywords for building/structure searches
    fn expand_tok<'a>(t: &'a str) -> Vec<&'a str> {
        match t {
            "predio" | "prédio" | "edificio" | "edifício" | "arranha-ceu" | "torre" => {
                vec!["tower", "sky", "build", "office", "hotel", "apart", "corp", "plaza", "bank", "prédio", "torre"]
            }
            "casa" | "residencia" | "mansao" | "mansão" => {
                vec!["house", "home", "shack", "mansion", "villa", "bungalow", "motel", "casa"]
            }
            "ponte" | "viaduto" => vec!["bridge", "overpass", "viaduct", "gant", "garver", "ponte"],
            "praia" | "pier" | "cais" => vec!["beach", "pier", "ferris", "dock", "harbor", "praia", "píer"],
            "cassino" => vec!["casino", "dragon", "caligula", "visage", "luxor", "camel", "pirate", "cassino"],
            "hospital" => vec!["hosp", "clinic", "medic", "hospital"],
            "delegacia" | "policia" | "polícia" => vec!["police", "cop", "lspd", "sfpd", "lvpd", "sheriff", "polícia"],
            "aeroporto" | "hangar" => vec!["airp", "hangar", "runway", "control", "radar", "aeroporto"],
            "estadio" | "estádio" => vec!["stad", "forum", "arena", "estádio"],
            "igreja" => vec!["church", "chapel", "igreja"],
            "posto" | "gasolina" => vec!["gas", "petrol", "fuel", "station", "xoomer", "ron"],
            "arvore" | "árvore" | "palmeira" => vec!["tree", "palm", "veg_", "pine", "oak", "árvore", "palmeira"],
            _ => vec![t],
        }
    }

    let mut matched: Vec<&WorldInstance> = Vec::new();
    for inst in &atlas.instances {
        if inst.is_lod {
            continue;
        }
        if let Some(ref rf) = reg_low {
            if !rf.is_empty() && !inst.region.to_ascii_lowercase().contains(rf.as_str()) {
                continue;
            }
        }
        if let Some(ref cf) = cat_low {
            if !cf.is_empty() && cf != "all" && !inst.semantic_category.contains(cf.as_str()) {
                continue;
            }
        }
        if let Some(ref cz) = cz_low {
            if !cz.is_empty() {
                let (zn, ct) = lookup_zone_name(&atlas.zones, inst.pos[0], inst.pos[1], inst.pos[2]);
                let zhay = format!("{zn} {ct} {} {}", inst.region, inst.macro_zone).to_ascii_lowercase();
                if !zhay.contains(cz.as_str()) {
                    continue;
                }
            }
        }
        if !q_tokens.is_empty() {
            let hay = format!(
                "{} {} {} {}",
                inst.model_name, inst.txd_name, inst.description_pt, inst.semantic_category
            )
            .to_ascii_lowercase();
            let all_ok = q_tokens.iter().all(|tok| {
                let alts = expand_tok(tok);
                alts.iter().any(|a| hay.contains(a))
            });
            if !all_ok {
                continue;
            }
        }
        matched.push(inst);
    }

    // If `min_height_m` is requested, measure real `.col` heights and sort tallest-first!
    let mut enriched: Vec<(f32, Value)> = Vec::new();
    let need_heights = min_height_m.is_some();
    let scan_cap = if need_heights { 400 } else { cap };

    let sample_models: Vec<String> = matched
        .iter()
        .take(scan_cap)
        .map(|i| i.model_name.clone())
        .collect();
    let sample_regions: Vec<String> = matched
        .iter()
        .take(scan_cap)
        .map(|i| i.region.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    atlas.ensure_collisions_loaded(root, &sample_models, &sample_regions);

    for inst in matched.iter().take(scan_cap) {
        let col = atlas.get_cached_col(&inst.model_name);
        let (wmin, wmax) = instance_world_bounds(inst, col.as_deref());
        let height_m = round1((wmax[2] - wmin[2]).max(0.0));
        if let Some(mh) = min_height_m {
            if !col.is_some() || height_m < mh {
                continue;
            }
        }
        let (zn, ct) = lookup_zone_name(&atlas.zones, inst.pos[0], inst.pos[1], inst.pos[2]);
        enriched.push((
            height_m,
            json!({
                "model_id": inst.model_id,
                "model_name": inst.model_name,
                "txd_name": inst.txd_name,
                "semantic_category": inst.semantic_category,
                "description_pt": inst.description_pt,
                "pos": [round2(inst.pos[0]), round2(inst.pos[1]), round2(inst.pos[2])],
                "rot": inst.rot,
                "height_m": height_m,
                "top_z": round1(wmax[2]),
                "base_z": round1(wmin[2]),
                "zone": zn,
                "city": ct,
                "region": inst.region,
                "ipl_label": inst.ipl_label,
                "ipl_key": inst.ipl_key,
                "instance_index": inst.instance_index,
            }),
        ));
    }

    if need_heights {
        enriched.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    }

    let total_matches = matched.len();
    let items: Vec<Value> = enriched.into_iter().take(cap).map(|(_, v)| v).collect();

    Ok(json!({
        "query": query,
        "category": category,
        "city_or_zone": city_or_zone,
        "region": region,
        "min_height_m": min_height_m,
        "total_matches": total_matches,
        "returned": items.len(),
        "structures": items,
    }))
}

/// Tool 6: Automatic clear-ground spot finder for Modo Diretor (actors/vehicles) & Map Editor (objects).
#[allow(clippy::too_many_arguments)]
pub fn world_find_clear_spots(
    session: &EngineSession,
    x: Option<f32>,
    y: Option<f32>,
    location: Option<&str>,
    radius: f32,
    count: usize,
    min_spacing_m: f32,
    surface_preference: Option<&str>,
    avoid_water: bool,
    max_slope_deg: f32,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let atlas = get_world_atlas(session)?;

    let (cx, cy, label) = if let (Some(px), Some(py)) = (x, y) {
        let (zn, ct) = lookup_zone_name(&atlas.zones, px, py, 10.0);
        (px, py, format!("{zn} ({ct})"))
    } else if let Some(loc) = location {
        let (px, py, lbl, _) = resolve_place_to_xy(&atlas, loc)?;
        (px, py, lbl)
    } else {
        return Err("Informe `x` e `y` ou `location` (ex.: 'Santa Maria Beach', 'Grove Street').".to_string());
    };

    let r = radius.clamp(4.0, 180.0);
    let want = count.clamp(1, 24);
    let spacing = min_spacing_m.clamp(1.2, 40.0);
    let max_slope = max_slope_deg.clamp(5.0, 60.0);
    let pref_group = surface_preference
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "any");
    let ray_pref = if pref_group.as_deref() == Some("roof") {
        "roof"
    } else {
        "ground"
    };

    // Sample points along golden-angle spiral from center outward so we always find natural well-spaced spots
    let max_samples = (want * 14).clamp(48, 220);
    let golden_angle = 2.3999632f32;
    let mut chosen_spots: Vec<([f32; 2], Value)> = Vec::new();

    for i in 0..max_samples {
        if chosen_spots.len() >= want {
            break;
        }
        let frac = (i as f32 + 0.5) / (max_samples as f32);
        let dist = r * frac.sqrt();
        let theta = (i as f32) * golden_angle;
        let sx = cx + dist * theta.cos();
        let sy = cy + dist * theta.sin();

        if chosen_spots
            .iter()
            .any(|(p, _)| (p[0] - sx).hypot(p[1] - sy) < spacing)
        {
            continue;
        }

        let probe = probe_single_point(&atlas, root, sx, sy, ray_pref, None, Some(0));
        if !probe["ground_found"].as_bool().unwrap_or(false) {
            continue;
        }
        if avoid_water && probe["water"]["is_underwater"].as_bool().unwrap_or(false) {
            continue;
        }
        let slope = probe["surface_material"]["slope_deg"]
            .as_f64()
            .unwrap_or(90.0) as f32;
        if slope > max_slope {
            continue;
        }
        if !probe["surface_material"]["walkable"].as_bool().unwrap_or(false) {
            continue;
        }
        // Require at least 2.4m vertical clearance so characters/cars aren't stuck under low ceilings
        if let Some(clr) = probe["clearance_above_m"].as_f64() {
            if clr < 2.4 {
                continue;
            }
        }
        if let Some(ref pg) = pref_group {
            if pg != "roof" {
                let grp = probe["surface_material"]["group"].as_str().unwrap_or("");
                if grp != pg.as_str() {
                    continue;
                }
            }
        }

        chosen_spots.push((
            [sx, sy],
            json!({
                "index": chosen_spots.len() + 1,
                "xy": [round2(sx), round2(sy)],
                "distance_from_center_m": round1(dist),
                "ground_z": probe["ground_z"],
                "surface_label_pt": probe["surface_material"]["label_pt"],
                "surface_group": probe["surface_material"]["group"],
                "slope_deg": probe["surface_material"]["slope_deg"],
                "clearance_above_m": probe["clearance_above_m"],
                "ped_pos": probe["placement_ready"]["ped_pos"],
                "vehicle_pos": probe["placement_ready"]["vehicle_pos"],
                "object_base_pos": probe["placement_ready"]["object_base_pos"],
                "region": probe["location"]["primary_region"],
            }),
        ));
    }

    Ok(json!({
        "center_xy": [round2(cx), round2(cy)],
        "location_label": label,
        "radius_m": r,
        "requested_count": want,
        "found_count": chosen_spots.len(),
        "min_spacing_m": spacing,
        "surface_preference": surface_preference.unwrap_or("any"),
        "avoid_water": avoid_water,
        "spots": chosen_spots.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
    }))
}

/// Tool 7: Search & list ALL ~200+ interior entrances (`ENEX`) and garages (`GRGE`) in the real map.
pub fn world_list_interiors(
    session: &EngineSession,
    query: Option<&str>,
    category: Option<&str>,
    city_or_zone: Option<&str>,
    include_garages: bool,
    limit: usize,
) -> Result<Value, String> {
    let atlas = get_world_atlas(session)?;
    let cap = limit.clamp(1, 250);
    let q_low = query.unwrap_or("").trim().to_ascii_lowercase();
    let cat_low = category.map(|s| s.trim().to_ascii_lowercase());
    let cz_low = city_or_zone.map(|s| s.trim().to_ascii_lowercase());

    let mut enex_filtered: Vec<&WorldEnex> = Vec::new();
    let mut cat_counts: BTreeMap<String, usize> = BTreeMap::new();
    for e in &atlas.enex_entries {
        if let Some(ref cf) = cat_low {
            if !cf.is_empty() && cf != "all" && !e.category.to_ascii_lowercase().contains(cf.as_str()) {
                continue;
            }
        }
        if let Some(ref cz) = cz_low {
            if !cz.is_empty() {
                let hay = format!("{} {} {}", e.zone_name, e.city, e.region).to_ascii_lowercase();
                if !hay.contains(cz.as_str()) {
                    continue;
                }
            }
        }
        if !q_low.is_empty() {
            let hay = format!("{} {} {} {} {}", e.name, e.label_pt, e.category, e.zone_name, e.city).to_ascii_lowercase();
            if !q_low.split_whitespace().all(|t| hay.contains(t)) {
                continue;
            }
        }
        *cat_counts.entry(e.category.clone()).or_insert(0) += 1;
        enex_filtered.push(e);
    }

    let garages_filtered: Vec<&WorldGarage> = if include_garages {
        atlas
            .garages
            .iter()
            .filter(|g| {
                if let Some(ref cz) = cz_low {
                    if !cz.is_empty() {
                        let hay = format!("{} {} {}", g.zone_name, g.city, g.region).to_ascii_lowercase();
                        if !hay.contains(cz.as_str()) {
                            return false;
                        }
                    }
                }
                if !q_low.is_empty() {
                    let hay = format!("{} {} {} {}", g.name, g.label_pt, g.zone_name, g.city).to_ascii_lowercase();
                    if !q_low.split_whitespace().all(|t| hay.contains(t)) {
                        return false;
                    }
                }
                true
            })
            .take(cap)
            .collect()
    } else {
        Vec::new()
    };

    Ok(json!({
        "total_enex_matching": enex_filtered.len(),
        "counts_by_category": cat_counts,
        "interiors_enex": enex_filtered.into_iter().take(cap).collect::<Vec<_>>(),
        "garages_count": garages_filtered.len(),
        "garages": garages_filtered,
    }))
}

/// Complete Markdown guide exposed as MCP resource `gta://world-atlas-guide`.
pub fn world_atlas_guide_doc() -> String {
    r#"# GTA San Andreas — Atlas Mundial, Geográfico e Espacial 3D (`gta_world_*`)

Este guia ensina o agente de IA a ter **domínio espacial total** sobre o mapa inteiro do GTA San Andreas — tanto para montar cenas perfeitas no **Modo Diretor** quanto para editar/construir no **Modo de Edição de Mapa (`.ipl` / `.ide`)**.

## 1. Sistema de Coordenadas do GTA San Andreas
- **Mundo 3D (GTA SA nativo / `.ipl` / Atores no Modo Diretor):** sistema **Z-up** em metros (`-3000..+3000` em X e Y):
  - `+X` = **Leste** (Los Santos / Las Venturas) | `-X` = **Oeste** (San Fierro / Mount Chiliad)
  - `+Y` = **Norte** (Las Venturas / Deserto / Bayside) | `-Y` = **Sul** (Los Santos / Santa Maria Beach / Aeroporto LSX)
  - `+Z` = **Altura** (`Z = 0.0` é o nível oficial do oceano em `DATA/water.dat`; Mount Chiliad chega a `Z = 483.7m`; Torre mais alta de LS chega a `Z = 329.5m`).
- **Câmeras no Modo Diretor (Three.js Y-up):**
  - `x_threejs = x_gta`
  - `y_threejs = z_gta`
  - `z_threejs = -y_gta`
  - (`gta_world_probe_ground` já retorna `placement_ready.camera_eye_threejs_pos` convertido!)

## 2. Regra de Ouro para Posicionamento no Chão (Zero Flutuação / Zero Enterrar)
Sempre chame **`gta_world_probe_ground`** (aceita 1 ponto ou até **64 pontos em lote**) antes de posicionar qualquer personagem, veículo ou objeto! Ele faz **raycasting 3D real nas malhas `.col` (triângulos, caixas e esferas)** + verifica `DATA/water.dat` e retorna `placement_ready`:
- **Personagens (Peds no Modo Diretor):** use `placement_ready.ped_pos` (`ground_z + 1.00m`), pois o pivô do esqueleto de Peds do GTA SA fica na cintura (`Pelvis`), ~1,0m acima da sola dos pés.
- **Veículos (Modo Diretor):** use `placement_ready.vehicle_pos` (`ground_z + 0.85m`), pois o pivô do chassi fica acima do solo.
- **Objetos / Prédios / Props (Modo de Edição de Mapa `.ipl` ou Props no Diretor):** passe `model_name` para `gta_world_probe_ground` e use `placement_ready.model_grounded.grounded_pos` (calcula automaticamente `ground_z - col.bounds.min.z` para a base do modelo encostar no chão com precisão de 1 cm!).
- **Telhados / Pontes / Viadutos:** use `prefer_surface: "roof"` (ou `"highest"`) para posicionar helicópteros, snipers ou objetos no topo de prédios; use `prefer_surface: "ground"` para a rua/areia/grama embaixo.

## 3. Fluxo Recomendado das 7 Ferramentas `gta_world_*`
1. **`gta_world_overview`** — Visão macro do estado inteiro (cidades, regiões IPL com bounds XY, bairros e 65+ marcos icônicos).
2. **`gta_world_resolve_location`** — Responde *"Onde fica X?"* (busca em marcos, 380 zonas oficiais `info.zon`, 200+ portas `ENEX` e garagens) **OU** *"O que é o ponto `(x, y)`?"* (geocodificação reversa + altura exata do chão).
3. **`gta_world_inspect_area`** — Radar 3D completo ao redor de `(x, y)` ou de um lugar: mostra **todos os prédios, ruas, árvores, muros, portas `ENEX` e garagens** com `world_bounds_min/max`, altura em metros, direção cardeal (N/S/L/O) e **`ipl_key` + `instance_index`** prontos para editar com `gta_map_mutate_ipl`!
4. **`gta_world_probe_ground`** — Raycasting 3D exato em `.col` + `water.dat` (1 ponto ou lote de até 64 pontos) sem precisar saber a região IPL. Identifica o material real do chão (Asfalto, Calçada, Areia de Praia, Grama, Concreto, Madeira/Píer, Telhado, Água), inclinação (`slope_deg`) e espaço livre vertical (`clearance_above_m`).
5. **`gta_world_find_structures`** — Busca global em todos os ~40.000+ prédios, casas, pontes, torres, lojas e estruturas do mapa por nome, sinônimo PT-BR/EN, categoria semântica, cidade/bairro ou altura mínima (`min_height_m`, ex.: achar todos os arranha-céus acima de 80m!).
6. **`gta_world_find_clear_spots`** — Planejador automático de posições livres: encontra `N` coordenadas `[x, y, z]` planas, fora d'água, com espaçamento mínimo e livres de paredes/prédios ao redor de qualquer local (com filtro opcional por tipo de superfície: `road`, `sand`, `grass`, `sidewalk`, `concrete`, `roof`).
7. **`gta_world_list_interiors`** — Lista e filtra todas as ~200+ portas de interiores (`ENEX`: casas do CJ, Cluckin' Bell, Burger Shot, Well Stacked Pizza, Binco, Sub Urban, ProLaps, Didier Sachs, Ammu-Nation, academias, barbearias, cassinos, delegacias, boates) e garagens (`GRGE`).
"#
    .to_string()
}

/// Upgrade helper called by `director_service::director_probe_ground` so legacy calls also get exact `.col` raycasting!
pub fn director_probe_ground_exact(
    session: &EngineSession,
    region_hint: Option<&str>,
    x: f32,
    y: f32,
    radius: f32,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let atlas = get_world_atlas(session)?;
    let probe = probe_single_point(&atlas, root, x, y, "ground", None, Some(0));
    let area = world_inspect_area(
        session,
        Some(x),
        Some(y),
        None,
        radius.clamp(5.0, 120.0),
        None,
        false,
        24,
    )?;

    let ped_pos = probe["placement_ready"]["ped_pos"].clone();

    Ok(json!({
        "region": region_hint.unwrap_or_else(|| probe["location"]["primary_region"].as_str().unwrap_or("LAe")),
        "query_xy": [round2(x), round2(y)],
        "estimated_ground_z": probe["ground_z"],
        "ground_source": probe["ground_source"],
        "exact_col_raycast": probe["ground_found"],
        "ground_not_found": probe["ground_not_found"],
        "surface_material": probe["surface_material"],
        "water": probe["water"],
        "location": probe["location"],
        "recommended_ped_pos": ped_pos,
        "placement_ready": probe["placement_ready"],
        "all_surfaces": probe["all_surfaces"],
        "nearby_objects_count": area["returned"],
        "nearby_objects": area["structures"],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_triangle_vertical_hit() {
        let orig = [1.0, 1.0, 50.0];
        let dir = [0.0, 0.0, -1.0];
        let v0 = [0.0, 0.0, 12.5];
        let v1 = [4.0, 0.0, 12.5];
        let v2 = [0.0, 4.0, 12.5];
        let hit = ray_triangle(orig, dir, v0, v1, v2).expect("must hit horizontal tri");
        assert!((50.0 - hit.0 - 12.5).abs() < 1e-3);
        assert!(hit.1[2] > 0.99);
    }

    #[test]
    fn ray_aabb_top_hit() {
        let orig = [0.0, 0.0, 100.0];
        let dir = [0.0, 0.0, -1.0];
        let hit = ray_aabb(orig, dir, [-5.0, -5.0, 0.0], [5.0, 5.0, 20.0]).expect("must hit box");
        assert!((100.0 - hit.0 - 20.0).abs() < 1e-3);
        assert!(hit.1[2] > 0.99);
    }

    #[test]
    fn water_quad_interpolation() {
        let a = [0.0, 0.0, 0.0];
        let b = [10.0, 0.0, 0.0];
        let c = [0.0, 10.0, 0.0];
        let d = [10.0, 10.0, 0.0];
        assert!(point_in_tri_z(5.0, 5.0, a, b, d).is_some());
        assert!(point_in_tri_z(2.0, 8.0, a, d, c).is_some());
        assert!(point_in_tri_z(15.0, 5.0, a, b, d).is_none());
    }
}
