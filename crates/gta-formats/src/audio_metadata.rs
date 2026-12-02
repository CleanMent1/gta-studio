use std::collections::HashMap;
use std::sync::OnceLock;

const SAAT_STREAMS_METADATA_INI: &str = include_str!("data/saat_streams_metadata.ini");

#[derive(Debug, Clone)]
pub struct StreamMetaCatalog {
    pub station_names: HashMap<String, String>,
    pub track_names: HashMap<(String, u32), String>,
}

static STREAM_META_CACHE: OnceLock<StreamMetaCatalog> = OnceLock::new();

pub fn stream_metadata() -> &'static StreamMetaCatalog {
    STREAM_META_CACHE.get_or_init(|| parse_saat_stream_metadata(SAAT_STREAMS_METADATA_INI))
}

fn parse_saat_stream_metadata(raw: &str) -> StreamMetaCatalog {
    let mut station_names: HashMap<String, String> = HashMap::new();
    let mut track_titles: HashMap<(String, u32), String> = HashMap::new();
    let mut track_artists: HashMap<(String, u32), String> = HashMap::new();
    let mut stream_default_artist: HashMap<String, String> = HashMap::new();

    let mut cur_stream = String::new();
    let mut pending_station = String::new();
    let mut pending_default_artist = String::new();
    let mut pending_titles: Vec<(u32, String)> = Vec::new();
    let mut pending_artists: Vec<(u32, String)> = Vec::new();

    let flush = |stream: &mut String,
                 station: &mut String,
                 def_artist: &mut String,
                 titles: &mut Vec<(u32, String)>,
                 artists: &mut Vec<(u32, String)>,
                 station_names: &mut HashMap<String, String>,
                 stream_default_artist: &mut HashMap<String, String>,
                 track_titles: &mut HashMap<(String, u32), String>,
                 track_artists: &mut HashMap<(String, u32), String>| {
        if !stream.is_empty() {
            let key = stream.to_ascii_uppercase();
            if !station.is_empty() {
                station_names.insert(key.clone(), station.clone());
            }
            if !def_artist.is_empty() {
                stream_default_artist.insert(key.clone(), def_artist.clone());
            }
            for (idx, t) in titles.drain(..) {
                track_titles.insert((key.clone(), idx), t);
            }
            for (idx, a) in artists.drain(..) {
                track_artists.insert((key.clone(), idx), a);
            }
        } else {
            titles.clear();
            artists.clear();
        }
        stream.clear();
        station.clear();
        def_artist.clear();
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            flush(
                &mut cur_stream,
                &mut pending_station,
                &mut pending_default_artist,
                &mut pending_titles,
                &mut pending_artists,
                &mut station_names,
                &mut stream_default_artist,
                &mut track_titles,
                &mut track_artists,
            );
            let sec = trimmed[1..trimmed.len() - 1].trim();
            if !sec.eq_ignore_ascii_case("global") && sec.len() <= 16 {
                cur_stream = sec.to_ascii_uppercase();
            }
            continue;
        }

        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("stream") {
                cur_stream = val.to_ascii_uppercase();
            } else if key.eq_ignore_ascii_case("station") {
                pending_station = val.to_string();
            } else if key.eq_ignore_ascii_case("defaultartist") {
                pending_default_artist = val.to_string();
            } else if let Some(rest) = key.strip_prefix("track") {
                if let Some((num_s, field)) = rest.split_once('.') {
                    if let Ok(num) = num_s.parse::<u32>() {
                        if field.eq_ignore_ascii_case("title") {
                            pending_titles.push((num, val.to_string()));
                        } else if field.eq_ignore_ascii_case("artist") {
                            pending_artists.push((num, val.to_string()));
                        }
                    }
                }
            }
        }
    }

    flush(
        &mut cur_stream,
        &mut pending_station,
        &mut pending_default_artist,
        &mut pending_titles,
        &mut pending_artists,
        &mut station_names,
        &mut stream_default_artist,
        &mut track_titles,
        &mut track_artists,
    );

    let mut track_names = HashMap::new();
    for ((stream_key, idx), title) in track_titles {
        let artist = track_artists
            .get(&(stream_key.clone(), idx))
            .cloned()
            .or_else(|| stream_default_artist.get(&stream_key).cloned());
        let combined = match artist {
            Some(a) if !a.is_empty() && !a.eq_ignore_ascii_case("Rockstar North") => {
                format!("{a} — {title}")
            }
            _ => title,
        };
        track_names.insert((stream_key, idx), combined);
    }

    StreamMetaCatalog {
        station_names,
        track_names,
    }
}

/// Community description for each GTA San Andreas SFX archive (`audio/SFX/*`).
pub fn sfx_archive_description(name: &str) -> Option<&'static str> {
    match name.to_ascii_uppercase().as_str() {
        "FEET" => Some("Passos do jogador e superfícies (concreto, grama, água, madeira)"),
        "GENRL" => Some("Geral: motores de veículos, armas, sirenes, buzinas, portas, explosões e interface"),
        "PAIN_A" => Some("Reações de dor, dano, queda e esforço (CJ)"),
        "SCRIPT" => Some("Diálogos de missões, telefone, eventos de script e alertas"),
        "SPC_EA" => Some("Vozes e falas de serviços de emergência e pedestres (EA)"),
        "SPC_FA" => Some("Vozes de pedestres, lojistas, fast-food e namoradas (FA)"),
        "SPC_GA" => Some("Vozes gerais de pedestres, gangues e multidões (GA)"),
        "SPC_NA" => Some("Diálogos de pedestres e interações urbanas (NA)"),
        "SPC_PA" => Some("Vozes e falas principais do protagonista Carl Johnson (CJ)"),
        _ => None,
    }
}

/// Community description for each GTA San Andreas Stream archive (`audio/streams/*`).
pub fn stream_archive_description(name: &str) -> Option<String> {
    let key = name.to_ascii_uppercase();
    let known = match key.as_str() {
        "AA" => Some("Rádio da Polícia (Despachos 10-codes e Rebelião)"),
        "ADVERTS" => Some("Comerciais de Rádio"),
        "AMBIENCE" => Some("Sons de Ambiente, Interiores e Eventos"),
        "BEATS" => Some("Músicas de Boate, Dança e Desafio Lowrider"),
        "CH" => Some("Playback FM (Classic Hip-Hop)"),
        "CO" => Some("K-Rose (Country)"),
        "CR" => Some("K-DST (Classic Rock)"),
        "CUTSCENE" => Some("Áudio de Cutscenes das Missões"),
        "DS" => Some("Bounce FM (Funk)"),
        "HC" => Some("SF-UR (House / Eletrônica)"),
        "MH" => Some("Radio Los Santos (West Coast Hip-Hop)"),
        "MR" => Some("Radio X (Alternative Rock / Grunge)"),
        "NJ" => Some("CSR 103.9 (New Jack Swing / R&B)"),
        "RE" => Some("K-Jah West (Reggae / Dub)"),
        "RG" => Some("Master Sounds 98.3 (Rare Groove / Soul)"),
        "TK" => Some("WCTR (West Coast Talk Radio)"),
        _ => None,
    };
    if let Some(s) = known {
        return Some(s.to_string());
    }
    stream_metadata().station_names.get(&key).cloned()
}

/// Community track title/artist for a 1-based track index inside a Stream archive.
pub fn stream_track_description(stream_name: &str, track_index_1based: u32) -> Option<String> {
    stream_metadata()
        .track_names
        .get(&(stream_name.to_ascii_uppercase(), track_index_1based))
        .cloned()
}

/// Community bank description for GTA San Andreas SFX banks (1-based bank index).
pub fn sfx_bank_description(archive_name: &str, bank_1based: u32) -> Option<&'static str> {
    match archive_name.to_ascii_uppercase().as_str() {
        "GENRL" => match bank_1based {
            1 => Some("Motor (Desaceleração/Marcha Lenta): Bravura, Elegy, Euros, Uranus, Merit, Mesa, Primo, Cadrona, Nebula, Previon, Solair, ZR-350"),
            2 => Some("Motor (Aceleração): Bravura, Elegy, Euros, Uranus, Merit, Mesa, Primo, Cadrona, Nebula, Previon, Solair, ZR-350"),
            3 => Some("Aviões / Motor Aéreo Genérico"),
            4 | 5 => Some("Veículos Utilitários de Aeroporto (Tug, Baggage)"),
            6 => Some("Helicópteros Pesados (Cargobob, Hunter, Leviathan, Raindance)"),
            7 => Some("Helicópteros (Variante / Rotor)"),
            8 | 9 => Some("Motores de Veículos (Beta / Variantes)"),
            10 | 11 => Some("Carros Clássicos (Bullet, Glendale, Oceanic, Tornado)"),
            12 | 13 => Some("Bicicletas (BMX, Bike, Mountain Bike)"),
            15 | 16 => Some("Barcos e Lanchas (Coastguard, Dinghy, Jetmax, Launch, Marquis, Predator, Reefer, Speeder, Squalo, Tropic)"),
            19 | 20 => Some("Carros Utilitários/Sedans (Yosemite, Cabbie, Fortune, Intruder, Picador, Sunrise, Vincent, Willard)"),
            21..=25 => Some("Impactos de Projéteis, Ricochetes e Cápsulas"),
            26 | 27 => Some("Ônibus e Caminhões Pesados (Bus, Coach, DFT-30)"),
            28 | 29 => Some("Lowriders e Clássicos (Broadway, Hermes, Remington)"),
            30 => Some("Veículo RC (RC Bandit) / Motosserra"),
            31 | 32 => Some("Esportivos de Alta Performance (Infernus, Buffalo, Hotring, Alpha)"),
            33 => Some("Ambiente Interno / Lojas"),
            34 | 35 => Some("Motos Touring & Polícia (Wayfarer, HPV-1000)"),
            39 | 40 => Some("Muscle Cars & Gangues (Blade, Buccaneer, Clover, Sabre, Savanna, Stallion, Voodoo)"),
            41 | 42 => Some("Motos Off-Road & Quadriciclo (Sanchez, Quad)"),
            45 => Some("Portas de Garagem, Portas de Casas e Mecanismos"),
            46 => Some("Fogo Contínuo e Grandes Explosões"),
            47 | 48 => Some("Aviões a Hélice (Rustler, Stuntplane)"),
            51 | 52 => Some("Empilhadeira / Veículos Industriais (Forklift)"),
            54 => Some("Interface de Menu, HUD e Cliques do Sistema"),
            55 | 56 => Some("Cortador de Grama (Mower) e Kart"),
            57 | 58 => Some("Carrinho de Golfe (Caddy)"),
            59 => Some("Partida e Parada de Rotor de Helicóptero"),
            60 | 61 => Some("Barbearia (Tesoura e Máquina de Cortar Cabelo)"),
            62 | 63 => Some("Colheitadeira Agrícola (Combine Harvester)"),
            64 | 65 => Some("Monster Trucks e Bloodring Banger"),
            68 => Some("Buzinas de Veículos e Sirenes de Emergência (Polícia/Ambulância/Bombeiros)"),
            69 | 70 => Some("Hotrods e Clássicos Custom (Hotknife, Hustler, BF Injection, Slamvan)"),
            71 | 72 => Some("Hovercraft Anfíbio (Vortex) / Mr. Whoopee"),
            73 => Some("Caminhão de Sorvete (Mr. Whoopee — Motor & Melodia)"),
            74 | 75 => Some("Caminhões Pesados e Blindados (SWAT, Trashmaster, Barracks, Dune, Enforcer, FBI Truck, Flatbed)"),
            76 => Some("Transições e Clipes de Missão"),
            77 | 78 => Some("Caminhões Comerciais e Tanque (Packer, Tanker, Benson, Cement, Dumper, Firetruck, Linerunner, Roadtrain, Rhino)"),
            79 => Some("Helicópteros Leves (Maverick, News Chopper, Police Maverick)"),
            80 | 81 => Some("Sedans Padrão & Polícia (Admiral, Police Car, Sentinel, Taxi, Premier, Elegant, Emperor)"),
            86 | 87 => Some("Hatchbacks e Esportivos Compactos (Blista Compact, Club, Jester, Flash, Stratum, Feltzer, Tahoma, Majestic)"),
            88 | 89 => Some("Sedans e Peruas Clássicas (Bobcat, Greenwood, Manana, Moonbeam, Perennial, Regina, Romero, Sadler, Tampa, Virgo, Washington)"),
            92 | 93 => Some("SUVs e 4x4 (FBI Rancher, Huntley, Landstalker, Patriot, Rancher, Ranger, Sandking)"),
            94 | 95 => Some("Coupés Esportivos (Phoenix, Windsor, Hotring B)"),
            96 | 97 => Some("Superesportivos (Banshee, Cheetah, Comet, Super GT, Turismo)"),
            98 => Some("Helicópteros Ultra-Leves (Sparrow, Sea Sparrow)"),
            99 => Some("Chuva Forte, Trovões e Tempestade"),
            100 | 101 => Some("Avião RC (RC Baron)"),
            102 | 103 => Some("Helicópteros RC (RC Goblin, RC Raider)"),
            106 | 107 => Some("Tanque RC (RC Tiger)"),
            108 | 109 => Some("Motos Esportivas & Buggy (FCR-900, Bandito)"),
            112 | 113 => Some("Scooters e Motos de Entrega (Faggio, Pizzaboy)"),
            114 => Some("Aviões Monomotor (Cropduster, Dodo, Skimmer)"),
            118 | 119 => Some("Motos Superesportivas (NRG-500, PCJ-600, BF-400)"),
            120 | 121 => Some("Varredor de Rua (Sweeper)"),
            122 => Some("Água Profunda / Natação"),
            125 | 126 => Some("Trens (Freight, Brown Streak)"),
            127 => Some("Bonde de San Fierro (Tram)"),
            128 | 129 => Some("Aviões Bimotor (Beagle, Nevada)"),
            130 | 131 => Some("Vans e Utilitários (Ambulance, Mule, Burrito, Pony, Securicar, Towtruck, Utility Van)"),
            132 => Some("Suspensão Hidráulica e Trancas/Portas de Veículos"),
            133 | 134 => Some("Moto Cruiser Pesada (Freeway, Wayfarer)"),
            135 | 136 => Some("Furgões e Campers (Boxville, Camper, Hotdog, Rumpo, Yankee)"),
            137 => Some("Armas, Tiros, Explosões, Recargas e Combate Corpo a Corpo"),
            _ => None,
        },
        "FEET" => match bank_1based {
            1 => Some("Passos em Concreto / Asfalto"),
            2 => Some("Passos em Grama / Terra / Areia"),
            3 => Some("Passos em Madeira / Metal / Superfícies Ocas"),
            4 => Some("Passos e Respingos na Água"),
            5 => Some("Passos em Folhas / Cascalho / Neve"),
            _ => None,
        },
        "PAIN_A" | "SPC_EA" | "SPC_FA" | "SPC_GA" | "SPC_NA" | "SPC_PA" => {
            crate::peds_ide::lookup_voice_by_sfx_bank(archive_name, bank_1based)
                .map(|v| v.voice_name.as_str())
        }
        "SCRIPT" => Some("Áudio de Script / Missão"),
        _ => None,
    }
}

/// Community individual sound names for well-documented GTA SA SFX sounds (1-based bank & sound).
pub fn sfx_sound_description(
    archive_name: &str,
    bank_1based: u32,
    sound_1based: u32,
) -> Option<&'static str> {
    if !archive_name.eq_ignore_ascii_case("GENRL") {
        return None;
    }
    match (bank_1based, sound_1based) {
        // Bank 068 — Buzinas e Sirenes
        (68, 1) => Some("Buzina de Carro #1"),
        (68, 2) => Some("Buzina de Carro #2"),
        (68, 3) => Some("Buzina de Carro #3"),
        (68, 4) => Some("Buzina de Caminhão / Ônibus"),
        (68, 11) => Some("Sirene Principal (Polícia / Ambulância / Bombeiros)"),
        (68, 12) => Some("Sirene Alternativa / Buzina de Emergência (Horn)"),
        // Bank 054 — Interface / Menu
        (54, 1) => Some("Menu: Selecionar / Confirmar"),
        (54, 2) => Some("Menu: Voltar / Cancelar"),
        (54, 3) => Some("Menu: Navegar / Mover Cursor"),
        // Bank 137 — Armas, Tiros, Explosões e Combate (pdescobar / GTAForums / MixMods)
        (137, 1) => Some("Uzi / Tec-9 — Disparo #1"),
        (137, 2) => Some("Uzi / Tec-9 — Disparo #2"),
        (137, 3) => Some("Explosão Distante #1"),
        (137, 4) => Some("AK-47 / M4 — Disparo #1"),
        (137, 5) => Some("AK-47 / M4 — Disparo #2"),
        (137, 6) => Some("Explosão Pesada / Foguete"),
        (137, 7) => Some("Pistola 9mm (Colt 45) — Disparo #1"),
        (137, 8) => Some("Pistola 9mm (Colt 45) — Disparo #2"),
        (137, 9) => Some("Eco de Tiro Distante"),
        (137, 10) => Some("Extintor de Incêndio (Jato)"),
        (137, 11) => Some("Estática de Rádio Policial"),
        (137, 12) => Some("Minigun — Disparo #1"),
        (137, 13) => Some("Minigun — Disparo #2"),
        (137, 14) => Some("Minigun — Disparo #3"),
        (137, 15) => Some("Minigun — Rotação dos Canos (Loop #1)"),
        (137, 16) => Some("Minigun — Rotação dos Canos (Loop #2)"),
        (137, 17) => Some("Minigun — Parada dos Canos"),
        (137, 18) => Some("MP5 — Disparo #1"),
        (137, 19) => Some("MP5 — Disparo #2"),
        (137, 20) => Some("Queda Livre / Vento de Paraquedas #1"),
        (137, 21) => Some("Queda Livre / Vento de Paraquedas #2"),
        (137, 22) => Some("Shotgun / Escopeta — Disparo #1"),
        (137, 23) => Some("Shotgun / Escopeta — Disparo #2"),
        (137, 24) => Some("Explosão Distante #2"),
        (137, 25) => Some("Pistola Silenciada — Disparo #1"),
        (137, 26) => Some("Pistola Silenciada — Disparo #2"),
        (137, 27) => Some("Desert Eagle — Disparo #1"),
        (137, 28) => Some("Desert Eagle — Disparo #2"),
        (137, 29) => Some("Lata de Spray (Pichação)"),
        (137, 30) => Some("Recarga de Arma — Clique #1"),
        (137, 31) => Some("Recarga de Arma — Clique #2"),
        (137, 32) => Some("Recarga de Arma — Ferrolho / Slide"),
        (137, 33) => Some("Recarga de Arma — Pente / Carregador"),
        (137, 34) => Some("Recarga / Gatilho Vazio"),
        (137, 37) => Some("Soco / Chute — Impacto no Corpo #1"),
        (137, 38) => Some("Soco / Chute — Impacto no Corpo #2"),
        (137, 39) => Some("Soco / Chute — Impacto no Corpo #3"),
        (137, 40) => Some("Arma Branca (Soco Inglês / Taco) — Impacto #1"),
        (137, 41) => Some("Arma Branca (Taco / Cassetete) — Impacto #2"),
        (137, 42) => Some("Arma Branca — Impacto #3"),
        (137, 43) => Some("Arma Branca — Impacto #4"),
        (137, 44) => Some("Arma Branca — Impacto #5"),
        (137, 46) => Some("Câmera Fotográfica — Clique / Flash"),
        (137, 48) => Some("Golpe no Ar (Taco / Katana / Cassetete)"),
        (137, 50) => Some("Satchel Charge / Bomba C4 — Bipe"),
        (137, 57) => Some("Faca / Katana — Impacto em Metal #1"),
        (137, 58) => Some("Faca / Katana — Impacto em Metal #2"),
        (137, 60) => Some("Impacto em Cerca / Grade #1"),
        (137, 61) => Some("Impacto em Cerca / Grade #2"),
        (137, 62) => Some("Tapa — Impacto #1"),
        (137, 63) => Some("Tapa — Impacto #2"),
        (137, 65) => Some("Óculos Térmico / Visão Noturna — Ativação"),
        (137, 66) => Some("Paraquedas — Abertura"),
        (137, 69) => Some("Bazuca / RPG — Lançamento de Foguete"),
        (137, 73) => Some("Shotgun / Escopeta — Pump / Recarga"),
        (137, 76) => Some("Pá — Impacto"),
        (137, 82) => Some("Faca — Corte no Ar"),
        (137, 84) => Some("Lança-Chamas — Ignição"),
        (137, 87) => Some("Arma Branca — Golpe no Ar #1"),
        (137, 88) => Some("Arma Branca — Golpe no Ar #2"),
        (137, 89) => Some("Arma Branca — Golpe no Ar #3"),
        _ => None,
    }
}
