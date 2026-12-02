//! Autonomous AI Cinema Director service for GTA Studio (`gta-mcp` <-> `Modo Diretor`).
//!
//! Provides:
//! - Complete semantic knowledge of GTA SA locations, IFP animation intents, and 17 attach bones
//! - 3D spatial ground probing (`.ipl` + `.col`) so AI actors stand cleanly on streets/rooftops
//! - Pure-stdlib localhost HTTP/1.1 bridge (`127.0.0.1:47892`) to drive the live 3D Modo Diretor
//! - Multimodal frame capture (returns PNG bytes directly to AI agents for visual self-review!)
//! - Automated 60fps take recording & multi-scene episode assembly (via FFmpeg when available)

use crate::search_match::QueryMatcher;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use gta_formats::{gta_sa_gxt_hash, IfpArchive, ImgArchive, ModelCategory, ShoppingItemKind};
use serde::Serialize;
use serde_json::{json, Value};

use std::collections::HashSet;

use crate::data_service::load_shopping_dat;
use crate::director_scene_contract::{
    normalize_and_validate_scene, SceneInput, SceneIssue, SceneReport,
};
use crate::map_ifp_gxt_audio::{
    load_gxt_file_public, map_get_model_collisions, map_list_ipls, map_load_ipl,
};
use crate::workspace::EngineSession;

pub const DIRECTOR_BRIDGE_ADDR: &str = "127.0.0.1:47892";

#[derive(Debug, Clone, Serialize)]
pub struct DirectorLocation {
    pub id: &'static str,
    pub name: &'static str,
    pub region: &'static str,
    pub macro_zone: &'static str,
    pub anchor_pos: [f32; 3],
    pub description: &'static str,
    pub suggested_cam_pos: [f32; 3],
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectorAnimClipHint {
    pub ifp: &'static str,
    pub anim: &'static str,
    pub note: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectorAnimIntent {
    pub intent: &'static str,
    pub label: &'static str,
    pub clips: &'static [DirectorAnimClipHint],
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectorAttachBone {
    pub bone_id: i32,
    pub name: &'static str,
    pub label: &'static str,
    pub use_case: &'static str,
}

/// One official particle system of the vanilla `models/effects.fxp`, as the Director plays it.
#[derive(Debug, Clone, Serialize)]
pub struct DirectorEffectDef {
    /// System name in `effects.fxp` (the `effectType` of an effect actor).
    pub effect_type: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    /// PLAYMODE 0: plays once per trigger (explosions, gunflash); otherwise it emits while active.
    pub one_shot: bool,
    /// System LENGTH in seconds (the loop period for continuous systems).
    pub length: f32,
    /// Window the Director suggests when the caller omits `effectEndTime`.
    pub default_duration: f32,
}

/// Official systems of the vanilla `effects.fxp`, in file order.
pub fn director_effects() -> Vec<DirectorEffectDef> {
    gta_formats::fx_project::VANILLA_FX_SYSTEMS
        .iter()
        .map(|&(name, play_mode, length)| {
            let (label, category) = gta_formats::fx_project::fx_system_label(name);
            let one_shot = play_mode == 0;
            DirectorEffectDef {
                effect_type: name,
                label,
                category,
                one_shot,
                length,
                default_duration: if one_shot { length.clamp(0.5, 4.0) } else { 6.0 },
            }
        })
        .collect()
}

/// Effect types of the Director's former synthetic effects, mapped to the closest official system.
/// `None` = the game has no equivalent particle system.
pub const LEGACY_DIRECTOR_EFFECTS: &[(&str, Option<&str>)] = &[
    ("explosion", Some("explosion_medium")),
    ("smoke", Some("smoke30m")),
    ("bubbles", Some("prt_bubble")),
    ("sparks", Some("prt_spark")),
    ("muzzle_flash", Some("gunflash")),
    ("blood", Some("prt_blood")),
    ("steam", Some("vent")),
    ("confetti", None),
    ("siren_flare", None),
];

#[derive(Debug, Clone, Serialize)]
pub struct DirectorEasingDef {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub best_for: &'static str,
}

pub const DIRECTOR_EASINGS: &[DirectorEasingDef] = &[
    DirectorEasingDef {
        id: "smooth",
        label: "Suave (Ease In-Out)",
        description: "Acelera e desacelera suavemente (Cubic Hermite / Smoothstep).",
        best_for: "Travellings de câmera, caminhadas e movimentos naturais.",
    },
    DirectorEasingDef {
        id: "linear",
        label: "Linear (Velocidade Constante)",
        description: "Movimento contínuo em velocidade uniforme do início ao fim.",
        best_for: "Carros em velocidade constante, panorâmicas mecânicas.",
    },
    DirectorEasingDef {
        id: "ease_in",
        label: "Ease-In (Acelerar)",
        description: "Começa devagar e acelera progressivamente (t^3).",
        best_for: "Arrancadas de veículos, aproximações dramáticas.",
    },
    DirectorEasingDef {
        id: "ease_out",
        label: "Ease-Out (Desacelerar)",
        description: "Começa rápido e freia suavemente ao chegar (1 - (1-t)^3).",
        best_for: "Freadas de carros, câmera estacionando em close-up.",
    },
    DirectorEasingDef {
        id: "ease_in_out_expo",
        label: "Dramático (Exponencial)",
        description: "Começo muito lento, pico veloz no meio e freada cinematográfica.",
        best_for: "Zooms/whip-pans épicos e transições de alto impacto.",
    },
    DirectorEasingDef {
        id: "ease_out_back",
        label: "Overshoot (Passa e Volta)",
        description: "Passa levemente do alvo e assenta de volta.",
        best_for: "Impactos de câmera, objetos pousando com peso.",
    },
    DirectorEasingDef {
        id: "ease_out_bounce",
        label: "Quique (Bounce)",
        description: "Quica múltiplas vezes ao atingir o destino.",
        best_for: "Objetos caindo no chão, caixas, impactos físicos.",
    },
    DirectorEasingDef {
        id: "ease_out_elastic",
        label: "Mola (Elastic)",
        description: "Oscila como mola ao assentar no ponto final.",
        best_for: "Efeitos estilizados, vibração de câmera ou props.",
    },
    DirectorEasingDef {
        id: "cut",
        label: "Corte Seco (Hold / Cut)",
        description: "Mantém a posição fixa e pula instantaneamente no próximo keyframe.",
        best_for: "Cortes de câmera entre planos (plano/contraplano) e teleportes.",
    },
];

pub const DIRECTOR_LOCATIONS: &[DirectorLocation] = &[
    DirectorLocation {
        id: "grove_street",
        name: "Grove Street Cul-de-Sac (Ganton)",
        region: "LAe",
        macro_zone: "Los Santos",
        anchor_pos: [2495.2, -1672.0, 13.3],
        description: "Rua sem saída icônica da Grove Street em frente à casa do CJ e do Sweet.",
        suggested_cam_pos: [2480.0, 16.5, 1664.0],
    },
    DirectorLocation {
        id: "johnson_house",
        name: "Casa do CJ (Varanda / Garagem)",
        region: "LAe",
        macro_zone: "Los Santos",
        anchor_pos: [2495.3, -1687.4, 13.6],
        description: "Entrada e garagem da casa da família Johnson na Grove Street.",
        suggested_cam_pos: [2488.0, 16.2, 1675.0],
    },
    DirectorLocation {
        id: "idlewood_gas",
        name: "Posto & Barbearia de Idlewood",
        region: "LAe",
        macro_zone: "Los Santos",
        anchor_pos: [2072.0, -1779.0, 13.5],
        description: "Esquina movimentada de Idlewood (Old Reece, Pizzaria e territórios Ballas/Grove).",
        suggested_cam_pos: [2058.0, 17.0, 1770.0],
    },
    DirectorLocation {
        id: "glen_park",
        name: "Glen Park (Lago & Ponte)",
        region: "LAe",
        macro_zone: "Los Santos",
        anchor_pos: [1972.0, -1202.0, 20.0],
        description: "Parque urbano com lago e ponte de madeira, território clássico dos Ballas.",
        suggested_cam_pos: [1956.0, 24.0, 1190.0],
    },
    DirectorLocation {
        id: "madd_dogg_mansion",
        name: "Mansão do Madd Dogg (Mulholland)",
        region: "LAhills",
        macro_zone: "Los Santos",
        anchor_pos: [1261.1, -785.4, 92.1],
        description: "Mansão de luxo nas colinas de Vinewood com vista panorâmica de Los Santos.",
        suggested_cam_pos: [1246.0, 96.0, 774.0],
    },
    DirectorLocation {
        id: "vinewood_sign",
        name: "Letreiro de Vinewood",
        region: "LAhills",
        macro_zone: "Los Santos",
        anchor_pos: [1415.0, -808.0, 85.0],
        description: "Colina do letreiro gigante VINEWOOD.",
        suggested_cam_pos: [1415.0, 92.0, 835.0],
    },
    DirectorLocation {
        id: "pershing_square",
        name: "Pershing Square & Delegacia LSPD",
        region: "LAn",
        macro_zone: "Los Santos",
        anchor_pos: [1544.0, -1675.0, 13.6],
        description: "Praça central em frente à delegacia de Los Santos e prefeitura.",
        suggested_cam_pos: [1528.0, 18.0, 1665.0],
    },
    DirectorLocation {
        id: "downtown_ls",
        name: "Centro Financeiro / Arranha-céus LS",
        region: "LAn2",
        macro_zone: "Los Santos",
        anchor_pos: [1481.0, -1480.0, 13.5],
        description: "Avenida com prédios altos no centro de Los Santos.",
        suggested_cam_pos: [1465.0, 20.0, 1465.0],
    },
    DirectorLocation {
        id: "ls_airport",
        name: "Aeroporto Internacional de Los Santos",
        region: "LAs",
        macro_zone: "Los Santos",
        anchor_pos: [1957.0, -2183.5, 13.6],
        description: "Pista principal e hangares do aeroporto de Los Santos.",
        suggested_cam_pos: [1940.0, 18.0, 2170.0],
    },
    DirectorLocation {
        id: "unity_station",
        name: "Estação Unity & Encontro Lowrider",
        region: "LAs",
        macro_zone: "Los Santos",
        anchor_pos: [1786.0, -1910.0, 13.4],
        description: "Estação ferroviária de El Corona onde acontecem encontros de Lowriders.",
        suggested_cam_pos: [1770.0, 17.0, 1898.0],
    },
    DirectorLocation {
        id: "santa_maria_pier",
        name: "Píer de Santa Maria Beach (Roda Gigante)",
        region: "LAw",
        macro_zone: "Los Santos",
        anchor_pos: [375.0, -2035.0, 7.8],
        description: "Píer turístico à beira-mar com roda gigante e pôr do sol cinematográfico.",
        suggested_cam_pos: [365.0, 12.0, 2018.0],
    },
    DirectorLocation {
        id: "observatory",
        name: "Observatório de Verdant Bluffs",
        region: "LAs2",
        macro_zone: "Los Santos",
        anchor_pos: [1220.0, -2037.0, 59.9],
        description: "Mirante elevado em Verdant Bluffs com vista para o mar e centro.",
        suggested_cam_pos: [1206.0, 63.0, 2026.0],
    },
    DirectorLocation {
        id: "doherty_garage",
        name: "Garagem Doherty (San Fierro)",
        region: "SFs",
        macro_zone: "San Fierro",
        anchor_pos: [-2027.0, 156.5, 28.9],
        description: "Oficina do CJ, Cesar e Truth em Doherty, San Fierro.",
        suggested_cam_pos: [-2042.0, 32.5, -145.0],
    },
    DirectorLocation {
        id: "chinatown_sf",
        name: "Chinatown (San Fierro)",
        region: "SFe",
        macro_zone: "San Fierro",
        anchor_pos: [-2193.5, 710.0, 53.9],
        description: "Ruas com lanternas vermelhas e território dos Triads em San Fierro.",
        suggested_cam_pos: [-2205.0, 58.0, -696.0],
    },
    DirectorLocation {
        id: "gant_bridge",
        name: "Ponte Gant (Golden Gate de San Fierro)",
        region: "SFn",
        macro_zone: "San Fierro",
        anchor_pos: [-2680.0, 1595.0, 55.5],
        description: "Ponte suspensa vermelha icônica ligando San Fierro a Tierra Robada.",
        suggested_cam_pos: [-2665.0, 62.0, -1575.0],
    },
    DirectorLocation {
        id: "four_dragons",
        name: "Cassino Four Dragons (Las Venturas)",
        region: "vegasS",
        macro_zone: "Las Venturas",
        anchor_pos: [2022.5, 1007.5, 10.9],
        description: "Entrada neon do cassino do Woozie e CJ na Strip de Las Venturas.",
        suggested_cam_pos: [2038.0, 15.0, -996.0],
    },
    DirectorLocation {
        id: "caligulas_strip",
        name: "Cassino Caligula's & The Strip",
        region: "vegasE",
        macro_zone: "Las Venturas",
        anchor_pos: [2190.0, 1677.0, 12.4],
        description: "Coração iluminado da Strip em frente ao Cassino Caligula's.",
        suggested_cam_pos: [2170.0, 17.5, -1665.0],
    },
    DirectorLocation {
        id: "verdant_meadows",
        name: "Pista Abandonada Verdant Meadows (Deserto)",
        region: "countN2",
        macro_zone: "Desert",
        anchor_pos: [416.5, 2536.0, 16.6],
        description: "Cemitério de aviões e pista de pouso no deserto de Bone County.",
        suggested_cam_pos: [400.0, 21.0, -2520.0],
    },
    DirectorLocation {
        id: "area_69",
        name: "Área 69 (Base Militar Secreta)",
        region: "countN2",
        macro_zone: "Desert",
        anchor_pos: [134.0, 1941.0, 19.3],
        description: "Entrada fortificada da base militar secreta no deserto.",
        suggested_cam_pos: [120.0, 24.0, -1926.0],
    },
    DirectorLocation {
        id: "mount_chiliad",
        name: "Topo do Monte Chiliad",
        region: "countryW",
        macro_zone: "Countryside",
        anchor_pos: [-2328.0, -1637.0, 484.0],
        description: "Pico mais alto de San Andreas com rampa de salto e vista épica.",
        suggested_cam_pos: [-2342.0, 488.0, 1625.0],
    },
    DirectorLocation {
        id: "palomino_creek",
        name: "Palomino Creek (Interior / Red County)",
        region: "countryE",
        macro_zone: "Countryside",
        anchor_pos: [2231.5, 162.5, 27.3],
        description: "Cidade pacata do interior em Red County.",
        suggested_cam_pos: [2218.0, 31.0, -150.0],
    },
    DirectorLocation {
        id: "pier_69",
        name: "Pier 69 (San Fierro)",
        region: "SFe",
        macro_zone: "San Fierro",
        anchor_pos: [-1665.0, 1387.0, 7.62],
        description: "Icônico píer comercial de San Fierro palco do confronto final contra o Loco Syndicate.",
        suggested_cam_pos: [-1665.8, 8.2, -1382.2],
    },
];

pub const DIRECTOR_ANIM_INTENTS: &[DirectorAnimIntent] = &[
    DirectorAnimIntent {
        intent: "idle",
        label: "Parado / Pose Neutra",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "IDLE_stance", note: "Parado relaxado padrão" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "IDLE_armed", note: "Parado segurando arma" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "IDLE_tired", note: "Cansado / ofegante" },
            DirectorAnimClipHint { ifp: "cop_ambient.ifp", anim: "Coplook_loop", note: "Policial em guarda observando" },
        ],
    },
    DirectorAnimIntent {
        intent: "talking",
        label: "Conversando / Discutindo",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "IDLE_chat", note: "Conversa casual gesticulando" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "prtial_gngtlkA", note: "Gíria / diálogo de gangue A" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "prtial_gngtlkB", note: "Diálogo de gangue enfático B" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "prtial_gngtlkC", note: "Discussão de gangue C" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "prtial_gngtlkD", note: "Conversa de gangue D" },
        ],
    },
    DirectorAnimIntent {
        intent: "handshake",
        label: "Cumprimento / Sinais de Gangue",
        clips: &[
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "hndshkfa", note: "Aperto de mão / cumprimento de rua" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "hndshkaa", note: "Cumprimento rápido de gangue" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "Invite_Yes", note: "Aceno positivo" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "Invite_No", note: "Negativa com a mão" },
        ],
    },
    DirectorAnimIntent {
        intent: "walking",
        label: "Caminhando",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "WALK_civi", note: "Caminhada civil padrão" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "WALK_gang1", note: "Andar estiloso de gangue 1" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "WALK_gang2", note: "Andar estiloso de gangue 2" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "WALK_player", note: "Caminhada padrão do CJ" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "WALK_armed", note: "Caminhando armado" },
        ],
    },
    DirectorAnimIntent {
        intent: "running",
        label: "Correndo / Fuga",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "run_civi", note: "Corrida civil" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "run_player", note: "Corrida do CJ" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "sprint_civi", note: "Sprint em pânico / fuga" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "run_armed", note: "Correndo armado" },
        ],
    },
    DirectorAnimIntent {
        intent: "shooting",
        label: "Mirando / Atirando",
        clips: &[
            DirectorAnimClipHint { ifp: "rifle.ifp", anim: "RIFLE_fire", note: "Atirando com fuzil (AK-47 / M4)" },
            DirectorAnimClipHint { ifp: "colt45.ifp", anim: "colt45_fire", note: "Atirando com pistola" },
            DirectorAnimClipHint { ifp: "uzi.ifp", anim: "UZI_fire", note: "Atirando com Micro SMG / Uzi" },
            DirectorAnimClipHint { ifp: "shotgun.ifp", anim: "shotgun_fire", note: "Atirando com escopeta" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "GUN_STAND", note: "Em posição de tiro" },
        ],
    },
    DirectorAnimIntent {
        intent: "fighting",
        label: "Luta / Combate Corpo a Corpo",
        clips: &[
            DirectorAnimClipHint { ifp: "fight_b.ifp", anim: "FightB_1", note: "Jab de Boxe" },
            DirectorAnimClipHint { ifp: "fight_b.ifp", anim: "FightB_G", note: "Guarda de Boxe" },
            DirectorAnimClipHint { ifp: "fight_c.ifp", anim: "FightC_1", note: "Golpe de Kung Fu" },
            DirectorAnimClipHint { ifp: "fight_d.ifp", anim: "FightD_1", note: "Joelhada / Muay Thai" },
        ],
    },
    DirectorAnimIntent {
        intent: "surrender",
        label: "Rendição / Medo / Queda",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "handsup", note: "Mãos para o alto (rendido)" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "cower", note: "Agachado com medo" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "KO_shot_front", note: "Baleado / caindo para trás" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "FLOOR_hit", note: "Caído no chão" },
        ],
    },
    DirectorAnimIntent {
        intent: "smoking",
        label: "Fumando / Encostado",
        clips: &[
            DirectorAnimClipHint { ifp: "smoking.ifp", anim: "M_smklean_loop", note: "Encostado fumando" },
            DirectorAnimClipHint { ifp: "smoking.ifp", anim: "M_smkstnd_loop", note: "Em pé fumando" },
            DirectorAnimClipHint { ifp: "gangs.ifp", anim: "leanIDLE", note: "Encostado na parede relaxado" },
        ],
    },
    DirectorAnimIntent {
        intent: "dancing",
        label: "Dançando / Festa",
        clips: &[
            DirectorAnimClipHint { ifp: "dancing.ifp", anim: "dance_loop", note: "Dança de festa em loop" },
            DirectorAnimClipHint { ifp: "dancing.ifp", anim: "DAN_Loop_A", note: "Passo de dança A" },
            DirectorAnimClipHint { ifp: "dancing.ifp", anim: "dnce_M_a", note: "Dança masculina A" },
            DirectorAnimClipHint { ifp: "dancing.ifp", anim: "dnce_M_b", note: "Dança masculina B" },
        ],
    },
    DirectorAnimIntent {
        intent: "sitting",
        label: "Sentado / Descansando",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "SEAT_idle", note: "Sentado em banco/cadeira" },
            DirectorAnimClipHint { ifp: "beach.ifp", anim: "ParkSit_M_loop", note: "Sentado relaxado na praça/praia" },
            DirectorAnimClipHint { ifp: "beach.ifp", anim: "Lay_Bac_Loop", note: "Deitado olhando para cima" },
        ],
    },
    DirectorAnimIntent {
        intent: "in_vehicle",
        label: "Dentro do Veículo / Drive-by",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "CAR_sit", note: "Motorista sentado dirigindo (use attachment.seat='driver')" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "CAR_sitp", note: "Passageiro sentado (use attachment.seat='passenger')" },
            DirectorAnimClipHint { ifp: "drivebys.ifp", anim: "Gang_DrivebyLHS", note: "Drive-by atirando pela janela esquerda (motorista)" },
            DirectorAnimClipHint { ifp: "drivebys.ifp", anim: "Gang_DrivebyRHS", note: "Drive-by atirando pela janela direita (passageiro)" },
            DirectorAnimClipHint { ifp: "drivebys.ifp", anim: "Gang_DrivebyTop_LHS", note: "Drive-by sentado na janela, por cima do teto" },
        ],
    },
    DirectorAnimIntent {
        intent: "take_cover",
        label: "Abaixar / Se Proteger / Agachar",
        clips: &[
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "cower", note: "Agachado protegendo a cabeça (tiroteio, susto)" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "handsup", note: "Mãos para o alto" },
            DirectorAnimClipHint { ifp: "ped.ifp", anim: "FLOOR_hit", note: "Caído / jogado no chão" },
        ],
    },
    DirectorAnimIntent {
        intent: "drinking",
        label: "Bebendo / Bar",
        clips: &[
            DirectorAnimClipHint { ifp: "bar.ifp", anim: "dnk_stndM_loop", note: "Bebendo em pé no bar" },
            DirectorAnimClipHint { ifp: "bar.ifp", anim: "Barserve_loop", note: "Bartender servindo" },
        ],
    },
];

pub const DIRECTOR_ATTACH_BONES: &[DirectorAttachBone] = &[
    DirectorAttachBone { bone_id: 24, name: "R Hand", label: "Mão Direita", use_case: "Segurar armas, garrafas, malas, celulares" },
    DirectorAttachBone { bone_id: 34, name: "L Hand", label: "Mão Esquerda", use_case: "Segurar objetos na mão esquerda, lanterna" },
    DirectorAttachBone { bone_id: 5, name: "Head", label: "Cabeça", use_case: "Chapéus, capacetes, máscaras, óculos" },
    DirectorAttachBone { bone_id: 4, name: "Neck", label: "Pescoço", use_case: "Correntes, lenços, colares" },
    DirectorAttachBone { bone_id: 3, name: "Spine1", label: "Costas / Peito", use_case: "Mochilas, jetpack, armas nas costas" },
    DirectorAttachBone { bone_id: 2, name: "Spine", label: "Coluna", use_case: "Coletes, acessórios de torso" },
    DirectorAttachBone { bone_id: 1, name: "Pelvis", label: "Quadril / Cintura", use_case: "Coldre, cinto, bolsa de cintura" },
    DirectorAttachBone { bone_id: 22, name: "R UpperArm", label: "Braço Direito", use_case: "Braçadeira / escudo" },
    DirectorAttachBone { bone_id: 23, name: "R Forearm", label: "Antebraço Direito", use_case: "Relógio / acessório de pulso" },
    DirectorAttachBone { bone_id: 32, name: "L UpperArm", label: "Braço Esquerdo", use_case: "Braçadeira esquerda" },
    DirectorAttachBone { bone_id: 33, name: "L Forearm", label: "Antebraço Esquerdo", use_case: "Relógio / acessório esquerdo" },
    DirectorAttachBone { bone_id: 41, name: "L Thigh", label: "Coxa Esquerda", use_case: "Coldre de perna" },
    DirectorAttachBone { bone_id: 42, name: "L Calf", label: "Panturrilha Esquerda", use_case: "Caneleira" },
    DirectorAttachBone { bone_id: 43, name: "L Foot", label: "Pé Esquerdo", use_case: "Calçado / efeito no pé" },
    DirectorAttachBone { bone_id: 51, name: "R Thigh", label: "Coxa Direita", use_case: "Coldre de perna direita" },
    DirectorAttachBone { bone_id: 52, name: "R Calf", label: "Panturrilha Direita", use_case: "Caneleira direita" },
    DirectorAttachBone { bone_id: 53, name: "R Foot", label: "Pé Direito", use_case: "Calçado / efeito no pé" },
];

#[derive(Debug, Clone, Serialize)]
pub struct DirectorVideoFormatDef {
    pub id: &'static str,
    pub aspect_ratio: &'static str,
    pub label: &'static str,
    pub best_for: &'static str,
    pub viewport_guide: &'static str,
    pub camera_framing_tips: &'static str,
}

pub const DIRECTOR_VIDEO_FORMATS: &[DirectorVideoFormatDef] = &[
    DirectorVideoFormatDef {
        id: "horizontal",
        aspect_ratio: "16:9",
        label: "Horizontal (16:9 Widescreen / Cinema)",
        best_for: "YouTube tradicional, episódios longos, filmes, planos abertos com vários personagens lado a lado e letterbox 21:9.",
        viewport_guide: "Usa toda a largura do viewport 3D (com opção de barras pretas 21:9 e grade Regra dos Terços).",
        camera_framing_tips: "FOV 38°–52° ideal para diálogos em grupo e panorâmicas; atores podem ficar espaçados lateralmente em 1.5m–4m.",
    },
    DirectorVideoFormatDef {
        id: "vertical",
        aspect_ratio: "9:16",
        label: "Vertical (9:16 Shorts / Reels / TikTok)",
        best_for: "YouTube Shorts, Instagram Reels, TikTok e vídeos mobile em tela cheia.",
        viewport_guide: "Exibe automaticamente na tela uma moldura central 9:16 com grade 3x3 e laterais escurecidas mostrando EXATAMENTE o que será gravado (recorte central 9:16 automático no .webm/.png e quebra automática de legendas dentro da moldura!).",
        camera_framing_tips: "Mantenha os personagens mais próximos do centro (0.8m–1.8m entre si) ou use plano/contraplano (cut) alternando close-ups; FOV 42°–58° e distância ~3.5m–5.5m para mostrar corpo inteiro ou ~2m para close-up.",
    },
];

pub const DIRECTOR_MIN_DURATION_SECS: f32 = 3.0;
pub const DIRECTOR_MAX_DURATION_SECS: f32 = 600.0;
pub const DIRECTOR_DURATION_PRESETS_SECS: &[u32] = &[15, 30, 60, 180];

fn normalize_video_format(raw: Option<&str>) -> &'static str {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("vertical") | Some("9:16") | Some("shorts") | Some("reels") | Some("tiktok")
        | Some("portrait") => "vertical",
        _ => "horizontal",
    }
}

/// Unified search across Director locations, IFP animation intents, attach bones, video formats, peds, vehicles, weapons & props.
pub fn director_search_assets(
    session: &EngineSession,
    category: Option<&str>,
    query: Option<&str>,
    limit: usize,
) -> Value {
    let cat = category.unwrap_or("all").trim().to_ascii_lowercase();
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let qm = QueryMatcher::new(&q);
    let cap = limit.clamp(1, 200);

    let mut out = serde_json::Map::new();

    if cat == "all" || cat == "locations" || cat == "location" {
        let mut locs: Vec<&DirectorLocation> = qm.rank(DIRECTOR_LOCATIONS.iter(), |l| {
            vec![l.id.into(), l.name.into(), l.region.into(), l.macro_zone.into(), l.description.into()]
        });
        locs.truncate(cap);
        out.insert("locations".into(), json!(locs));
    }

    if cat == "all" || cat == "animations" || cat == "animation" || cat == "ifp" {
        let intents: Vec<&DirectorAnimIntent> = qm.rank(DIRECTOR_ANIM_INTENTS.iter(), |it| {
            let mut f: Vec<String> = vec![it.intent.into(), it.label.into()];
            for c in it.clips {
                f.extend([c.ifp.to_string(), c.anim.to_string(), c.note.to_string()]);
            }
            f
        });
        out.insert("animation_intents".into(), json!(intents));

        let ifp_files: Vec<Value> = qm
            .rank(session.catalog.ifp_entries.iter(), |e| vec![e.name.clone()])
            .into_iter()
            .take(40)
            .map(|e| {
                json!({
                    "name": e.name,
                    "source_label": e.source_label,
                    "file_path": e.file_path,
                    "img_path": e.img_path,
                    "entry_name": e.entry_name
                })
            })
            .collect();
        out.insert("ifp_files".into(), json!(ifp_files));
    }

    if cat == "all" || cat == "bones" || cat == "attach" {
        out.insert("attach_bones".into(), json!(DIRECTOR_ATTACH_BONES));
    }

    if cat == "all" || cat == "effects" || cat == "effect" || cat == "vfx" {
        let all = director_effects();
        let fx: Vec<&DirectorEffectDef> = qm.rank(all.iter(), |e| {
            vec![e.effect_type.into(), e.label.into(), e.category.into()]
        });
        out.insert("effects".into(), json!(fx));
        out.insert(
            "effects_note".into(),
            json!("Sistemas oficiais de models/effects.fxp (texturas de models/effectsPC.txd). one_shot=true: toca uma vez por disparo — use effectTriggers [t...] (ex.: cada tiro) ou effectLoop; os demais emitem durante toda a janela effectStartTime→effectEndTime."),
        );
    }

    if cat == "all" || cat == "easings" || cat == "easing" || cat == "transitions" {
        let ea: Vec<&DirectorEasingDef> = DIRECTOR_EASINGS
            .iter()
            .filter(|e| {
                q.is_empty()
                    || e.id.to_ascii_lowercase().contains(&q)
                    || e.label.to_ascii_lowercase().contains(&q)
                    || e.description.to_ascii_lowercase().contains(&q)
                    || e.best_for.to_ascii_lowercase().contains(&q)
            })
            .collect();
        out.insert("easings".into(), json!(ea));
    }

    if cat == "modloader" {
        if let Ok(ml) = director_list_modloader_assets(session, query, None, None, cap) {
            out.insert("modloader_assets".into(), ml);
        }
    }

    if cat == "cj_wardrobe" || cat == "wardrobe" || cat == "clothes" {
        out.insert(
            "cj_wardrobe".into(),
            director_cj_wardrobe(session, query, None, None, None, None, false, cap),
        );
    }

    let filter_models = |wanted: &[ModelCategory]| -> Vec<Value> {
        qm.rank(
            session.catalog.models.iter().filter(|m| wanted.contains(&m.category)),
            |m| {
                vec![
                    m.model_name.clone(),
                    m.game_display_name.clone().unwrap_or_default(),
                    m.id.to_string(),
                ]
            },
        )
        .into_iter()
            .take(cap)
            .map(|m| {
                json!({
                    "id": m.id,
                    "model_name": m.model_name,
                    "txd_name": m.txd_name,
                    "display_name": m.game_display_name,
                    "ped_type": m.ped_type,
                    "veh_type": m.veh_type,
                    "region": m.region
                })
            })
            .collect()
    };

    if cat == "all" || cat == "peds" || cat == "ped" {
        let mut peds = filter_models(&[ModelCategory::Ped]);
        if q.is_empty()
            || "cj carl johnson player protagonista".contains(&q)
            || q == "0"
        {
            peds.insert(
                0,
                json!({
                    "id": 0,
                    "model_name": "cj",
                    "txd_name": "player_torso",
                    "display_name": "CJ (Carl Johnson — Guarda-Roupa completo via cjOutfit / gta_director_cj_wardrobe!)",
                    "ped_type": "PLAYER1",
                    "veh_type": null,
                    "region": "player.img",
                    "supports_cj_wardrobe": true
                }),
            );
            peds.truncate(cap);
        }
        out.insert("peds".into(), json!(peds));
    }
    if cat == "all" || cat == "vehicles" || cat == "vehicle" {
        out.insert("vehicles".into(), json!(filter_models(&[ModelCategory::Vehicle])));
    }
    if cat == "all" || cat == "weapons" || cat == "weapon" {
        out.insert("weapons".into(), json!(filter_models(&[ModelCategory::Weapon])));
    }
    if cat == "all" || cat == "props" || cat == "prop" || cat == "objects" {
        out.insert(
            "props".into(),
            json!(filter_models(&[
                ModelCategory::Object,
                ModelCategory::TimeObject,
                ModelCategory::AnimObject
            ])),
        );
    }

    if cat == "all" || cat == "video_formats" || cat == "formats" || cat == "format" || cat == "duration" {
        out.insert(
            "video_formats".into(),
            json!({
                "formats": DIRECTOR_VIDEO_FORMATS,
                "duration_limits_secs": {
                    "min": DIRECTOR_MIN_DURATION_SECS,
                    "max": DIRECTOR_MAX_DURATION_SECS,
                    "presets": DIRECTOR_DURATION_PRESETS_SECS,
                    "note": "Defina `duration` (em segundos, de 3s até 600s = 10 minutos) e `videoFormat` ('horizontal' ou 'vertical') em `gta_director_create_scene`, `gta_director_patch_scene` ou `gta_director_record_take`."
                }
            }),
        );
    }

    Value::Object(out)
}

/// Peek animation names inside any `.ifp` from the open GTA catalog (so AI can inspect custom IFPs too).
pub fn director_peek_ifp(session: &EngineSession, ifp_name: &str) -> Result<Value, String> {
    let entry = session
        .catalog
        .ifp_entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case(ifp_name))
        .ok_or_else(|| format!("Arquivo IFP '{ifp_name}' não encontrado no catálogo do GTA."))?;

    let bytes = if let Some(ref fp) = entry.file_path {
        std::fs::read(fp).map_err(|e| format!("Falha ao ler IFP '{fp}': {e}"))?
    } else if let (Some(ref ip), Some(ref en)) = (&entry.img_path, &entry.entry_name) {
        let arc = ImgArchive::open(Path::new(ip)).map_err(|e| e.to_string())?;
        let idx = arc
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(en))
            .ok_or_else(|| format!("Entrada '{en}' não encontrada em '{ip}'."))?;
        arc.read_entry_bytes(idx).map_err(|e| e.to_string())?
    } else {
        return Err(format!("Origem do IFP '{ifp_name}' indisponível."));
    };

    let arc = IfpArchive::from_bytes(&bytes)?;
    let anims: Vec<Value> = arc
        .animations
        .iter()
        .map(|a| {
            json!({
                "name": a.name,
                "duration": (a.duration() * 100.0).round() / 100.0,
                "tracks": a.tracks.len()
            })
        })
        .collect();

    Ok(json!({
        "ifp_name": entry.name,
        "source_label": entry.source_label,
        "animation_count": anims.len(),
        "animations": anims
    }))
}

/// Exact 3D spatial ground probe using real `.col` collision mesh raycasting + `DATA/water.dat` + spatial IPL grid.
pub fn director_probe_ground(
    session: &EngineSession,
    region: &str,
    x: f32,
    y: f32,
    radius: f32,
) -> Result<Value, String> {
    let reg_opt = if region.trim().is_empty() {
        None
    } else {
        Some(region.trim())
    };
    crate::world_atlas_service::director_probe_ground_exact(session, reg_opt, x, y, radius)
}

#[allow(dead_code)]
fn _legacy_director_probe_ground_unused(
    session: &EngineSession,
    region: &str,
    x: f32,
    y: f32,
    radius: f32,
) -> Result<Value, String> {
    let ipls = map_list_ipls(session, Some(region))?;
    if ipls.is_empty() {
        return Err(format!("Nenhum IPL encontrado para a região '{region}'."));
    }

    let r = radius.clamp(5.0, 120.0);
    let mut nearby = Vec::new();
    for src in ipls.iter().take(18) {
        if let Ok((_src, insts)) = map_load_ipl(session, &src.key) {
            for inst in insts {
                if inst.model_name.to_ascii_lowercase().starts_with("lod") {
                    continue;
                }
                let dist = (inst.pos[0] - x).hypot(inst.pos[1] - y);
                if dist <= r {
                    nearby.push((dist, inst));
                }
            }
        }
    }

    nearby.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    nearby.truncate(24);

    let model_names: Vec<String> = nearby
        .iter()
        .map(|(_, i)| i.model_name.clone())
        .collect();
    let cols = map_get_model_collisions(session, &model_names).unwrap_or_else(|_| json!({}));

    let mut ground_candidates: Vec<f32> = Vec::new();
    let mut obstacles = Vec::new();

    for (dist, inst) in &nearby {
        let col_info = cols.get(&inst.model_name.to_ascii_lowercase());
        let z_base = inst.pos[2];
        let max_z_local = col_info
            .and_then(|c| c.get("bounds_max"))
            .and_then(|arr| arr.as_array())
            .and_then(|a| a.get(2))
            .and_then(|v| v.as_f64())
            .map(|v| v as f32);
        let min_z_local = col_info
            .and_then(|c| c.get("bounds_min"))
            .and_then(|arr| arr.as_array())
            .and_then(|a| a.get(2))
            .and_then(|v| v.as_f64())
            .map(|v| v as f32);

        if *dist <= 28.0 {
            if let Some(min_z) = min_z_local {
                ground_candidates.push(z_base + min_z);
            } else {
                ground_candidates.push(z_base);
            }
        }

        obstacles.push(json!({
            "model_name": inst.model_name,
            "distance_m": (dist * 10.0).round() / 10.0,
            "pos": inst.pos,
            "est_top_z": max_z_local.map(|mz| ((z_base + mz) * 10.0).round() / 10.0)
        }));
    }

    ground_candidates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let estimated_ground_z = if !ground_candidates.is_empty() {
        ground_candidates[ground_candidates.len() / 2]
    } else if let Some(loc) = DIRECTOR_LOCATIONS
        .iter()
        .find(|l| l.region.eq_ignore_ascii_case(region))
    {
        loc.anchor_pos[2]
    } else {
        13.5
    };

    Ok(json!({
        "region": region,
        "query_xy": [x, y],
        "estimated_ground_z": (estimated_ground_z * 100.0).round() / 100.0,
        "recommended_ped_pos": [x, y, (estimated_ground_z * 100.0).round() / 100.0],
        "nearby_objects_count": obstacles.len(),
        "nearby_objects": obstacles
    }))
}

/// Pure-stdlib HTTP/1.1 POST client to communicate with the live GTA Studio Modo Diretor bridge (`127.0.0.1:47892`).
pub fn director_bridge_call(
    command: &str,
    payload: Value,
    timeout_secs: u64,
) -> Result<Value, String> {
    let addr: SocketAddr = DIRECTOR_BRIDGE_ADDR
        .parse()
        .map_err(|e| format!("Endereço bridge inválido: {e}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|_| {
        "O aplicativo GTA Studio (Modo Diretor) não está aberto ou não respondeu na ponte local 127.0.0.1:47892. Abra o gta-studio.exe para controlar o Modo Diretor ao vivo!".to_string()
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(timeout_secs.max(5))));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let body = serde_json::to_vec(&json!({
        "command": command,
        "payload": payload
    }))
    .map_err(|e| format!("Falha ao serializar comando bridge: {e}"))?;

    let req = format!(
        "POST /command HTTP/1.1\r\nHost: {DIRECTOR_BRIDGE_ADDR}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.write_all(&body))
        .map_err(|e| format!("Falha ao enviar comando para o Modo Diretor: {e}"))?;

    let mut raw_resp = Vec::new();
    stream
        .read_to_end(&mut raw_resp)
        .map_err(|e| format!("Timeout ou erro aguardando resposta do Modo Diretor: {e}"))?;

    let sep = raw_resp
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Resposta HTTP inválida da ponte do Modo Diretor.".to_string())?;
    let resp_body = &raw_resp[sep + 4..];
    let parsed: Value = serde_json::from_slice(resp_body)
        .map_err(|e| format!("JSON inválido retornado pelo Modo Diretor: {e}"))?;

    if parsed.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        let err = parsed
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Erro desconhecido no Modo Diretor.");
        return Err(err.to_string());
    }
    Ok(parsed.get("data").cloned().unwrap_or(parsed))
}

/// Resolve `ifpRef` strings (e.g. `"ped.ifp"` or `"gangs.ifp"`) against the live GTA catalog so AI doesn't need raw disk paths!
/// When `is_partial_patch` is true (from `director_patch_scene`), existing fields of partial `upsertActors`
/// patches are NOT overwritten with defaults (unless the actor payload defines a brand-new actor with `kind` + `pos`).
fn enrich_scene_ifp_refs(session: &EngineSession, scene: &mut Value, is_partial_patch: bool) {
    let actors = if let Some(arr) = scene.get_mut("actors").and_then(|v| v.as_array_mut()) {
        arr
    } else if let Some(arr) = scene.get_mut("upsertActors").and_then(|v| v.as_array_mut()) {
        arr
    } else {
        return;
    };
    for actor in actors {
        let Some(obj) = actor.as_object_mut() else { continue };
        // Allow AI to pass either `ifpName: "gangs.ifp"` OR `ifpRef: { name: "gangs.ifp" }`
        let wanted_ifp = obj
            .get("ifpName")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                obj.get("ifpRef")
                    .and_then(|r| r.get("name"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            });
        if let Some(ifp_name) = wanted_ifp {
            if let Some(entry) = session
                .catalog
                .ifp_entries
                .iter()
                .find(|e| e.name.eq_ignore_ascii_case(&ifp_name))
            {
                obj.insert(
                    "ifpRef".into(),
                    json!({
                        "name": entry.name,
                        "filePath": entry.file_path,
                        "imgPath": entry.img_path,
                        "entryName": entry.entry_name
                    }),
                );
            }
        }
        // Same resolution for each `animTrack` key that names its own .ifp.
        if let Some(track) = obj.get_mut("animTrack").and_then(|v| v.as_array_mut()) {
            for key in track.iter_mut() {
                let Some(k) = key.as_object_mut() else { continue };
                let Some(name) = k.get("ifpName").and_then(|v| v.as_str()).map(str::to_string) else { continue };
                if let Some(entry) = session.catalog.ifp_entries.iter().find(|e| e.name.eq_ignore_ascii_case(&name)) {
                    k.insert(
                        "ifpRef".into(),
                        json!({ "name": entry.name, "filePath": entry.file_path, "imgPath": entry.img_path, "entryName": entry.entry_name }),
                    );
                }
            }
        }
        // If AI passes a modFolder, automatically activate assetSource: "modloader"
        if obj.get("modFolder").and_then(|v| v.as_str()).is_some_and(|s| !s.trim().is_empty()) {
            obj.entry("assetSource").or_insert(json!("modloader"));
        }
        // Resolve CJ wardrobe shorthand strings & presets (`cjOutfitPreset` / `cjOutfit`)
        normalize_actor_cj_outfit(session, obj, is_partial_patch);
        // Only inject default transform/animation fields on full scenes or complete new-actor payloads
        let is_new_actor_spec = !is_partial_patch || (obj.contains_key("kind") && obj.contains_key("pos"));
        if is_new_actor_spec {
            obj.entry("visible").or_insert(json!(true));
            obj.entry("rotX").or_insert(json!(0.0));
            obj.entry("rotY").or_insert(json!(0.0));
            obj.entry("rotZ").or_insert(json!(0.0));
            obj.entry("scale").or_insert(json!(1.0));
            obj.entry("animSpeed").or_insert(json!(1.0));
            obj.entry("animLoop").or_insert(json!(true));
            obj.entry("animStartTime").or_insert(json!(0.0));
            obj.entry("rootLock").or_insert(json!(true));
            obj.entry("keyframes").or_insert(json!([]));
            if obj.get("kind").and_then(|v| v.as_str()) == Some("effect") {
                obj.entry("effectType").or_insert(json!("fire"));
                let ty = obj.get("effectType").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
                let span = director_effects()
                    .iter()
                    .find(|e| e.effect_type.eq_ignore_ascii_case(&ty))
                    .map_or(6.0, |e| e.default_duration);
                let start = obj.get("effectStartTime").and_then(Value::as_f64).unwrap_or(0.0);
                obj.entry("effectStartTime").or_insert(json!(start));
                obj.entry("effectEndTime").or_insert(json!(start + f64::from(span)));
                obj.entry("effectLoop").or_insert(json!(false));
            }
        }
    }
}

/// Create/save a `.gtascene.json` project and optionally push it live into the open Modo Diretor!
pub fn director_create_scene(
    session: &EngineSession,
    mut scene: Value,
    save_path: Option<&str>,
    send_live: bool,
) -> Result<Value, String> {
    let ifp_known = |name: &str| ifp_in_catalog(session, name);
    let mut report = normalize_and_validate_scene(&mut scene, SceneInput::Full, &ifp_known);
    normalize_loaded_regions(session, &mut scene, &mut report);
    if report.has_errors() {
        return Err(report.refusal_message("Cena inválida"));
    }
    if let Some(obj) = scene.as_object_mut() {
        obj.entry("version").or_insert(json!(1));
        obj.entry("title").or_insert(json!("Cena IA"));
        obj.entry("loadedRegions").or_insert(json!([]));
        let dur_clamped = obj
            .get("duration")
            .and_then(|v| v.as_f64())
            .map(|d| (d as f32).clamp(DIRECTOR_MIN_DURATION_SECS, DIRECTOR_MAX_DURATION_SECS))
            .unwrap_or(15.0);
        obj.insert("duration".into(), json!(dur_clamped));
        let raw_fmt = obj
            .get("videoFormat")
            .or_else(|| obj.get("video_format"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let norm_fmt = normalize_video_format(raw_fmt.as_deref());
        obj.insert("videoFormat".into(), json!(norm_fmt));
        obj.remove("video_format");
        obj.entry("timeHours").or_insert(json!(17.5));
        obj.entry("weatherId").or_insert(Value::Null);
        obj.entry("letterbox").or_insert(json!(norm_fmt == "horizontal"));
        obj.entry("vignette").or_insert(json!(true));
        obj.entry("actors").or_insert(json!([]));
        obj.entry("cameraKeyframes").or_insert(json!([]));
        obj.entry("subtitles").or_insert(json!([]));
    }
    enrich_scene_ifp_refs(session, &mut scene, false);

    let mut saved_to = None;
    if let Some(sp) = save_path.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(sp);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let pretty = serde_json::to_string_pretty(&scene)
            .map_err(|e| format!("Falha ao serializar cena: {e}"))?;
        std::fs::write(&p, pretty.as_bytes())
            .map_err(|e| format!("Falha ao gravar cena em '{}': {e}", p.display()))?;
        saved_to = Some(p.display().to_string());
    }

    let live_result = if send_live {
        match director_bridge_call("load_scene", scene.clone(), 45) {
            Ok(data) => json!({ "connected": true, "response": data }),
            Err(err) => json!({ "connected": false, "note": err }),
        }
    } else {
        json!({ "connected": false, "note": "send_live=false" })
    };

    Ok(json!({
        "saved_path": saved_to,
        "live_bridge": live_result,
        "duration": scene.get("duration"),
        "video_format": scene.get("videoFormat"),
        "actors_count": scene.get("actors").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        "camera_keyframes_count": scene.get("cameraKeyframes").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        "subtitles_count": scene.get("subtitles").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        "validation": report.to_json()
    }))
}

/// Rewrite `loadedRegions` to the catalog's exact region ids. The viewport matches region ids
/// case-sensitively, so `countn2` would load no map at all while `countN2` loads it.
fn normalize_loaded_regions(session: &EngineSession, scene: &mut Value, report: &mut SceneReport) {
    let known = &session.catalog.regions;
    // The offline fallback catalog has no map regions to check against.
    if known.is_empty() || session.catalog.is_offline_fallback || session.gta_root.is_none() {
        return;
    }
    let Some(list) = scene.get_mut("loadedRegions").and_then(|v| v.as_array_mut()) else {
        return;
    };
    for (i, item) in list.iter_mut().enumerate() {
        let Some(raw) = item.as_str().map(|s| s.trim().to_string()) else { continue };
        let path = format!("scene.loadedRegions[{i}]");
        match known.iter().find(|r| r.id.eq_ignore_ascii_case(&raw)) {
            Some(r) if r.id != raw => {
                report.normalized.push(SceneIssue {
                    path,
                    message: format!("'{raw}' corrigido para '{}' (o viewport diferencia maiúsculas)", r.id),
                    hint: None,
                });
                *item = json!(r.id);
            }
            Some(_) => {}
            None => {
                let sample: Vec<&str> = known.iter().take(12).map(|r| r.id.as_str()).collect();
                report.errors.push(SceneIssue {
                    path,
                    message: format!("região '{raw}' não existe nesta instalação; o mapa não carregaria"),
                    hint: Some(format!("exemplos de regiões: {}", sample.join(", "))),
                });
            }
        }
    }
}

/// `true` when `name` is an `.ifp` of this installation's catalog (or the catalog is unavailable to check).
fn ifp_in_catalog(session: &EngineSession, name: &str) -> bool {
    let entries = &session.catalog.ifp_entries;
    entries.is_empty() || entries.iter().any(|e| e.name.eq_ignore_ascii_case(name.trim()))
}

/// Actor ids of the scene currently open in the live Modo Diretor, when the bridge answers.
fn live_actor_ids() -> Option<HashSet<String>> {
    let status = director_bridge_call("status", json!({}), 5).ok()?;
    let actors = status.get("actors")?.as_array()?;
    Some(
        actors
            .iter()
            .filter_map(|a| a.get("id").and_then(|v| v.as_str()).map(str::to_string))
            .collect(),
    )
}

/// Patch the currently live scene in Modo Diretor without reloading the map region.
pub fn director_patch_scene(session: &EngineSession, mut patch: Value) -> Result<Value, String> {
    let live_ids = live_actor_ids();
    let ifp_known = |name: &str| ifp_in_catalog(session, name);
    let report = normalize_and_validate_scene(
        &mut patch,
        SceneInput::Patch { live_actor_ids: live_ids.as_ref() },
        &ifp_known,
    );
    if report.has_errors() {
        return Err(report.refusal_message("Patch inválido"));
    }
    if let Some(obj) = patch.as_object_mut() {
        if let Some(d) = obj.get("duration").and_then(|v| v.as_f64()) {
            obj.insert(
                "duration".into(),
                json!((d as f32).clamp(DIRECTOR_MIN_DURATION_SECS, DIRECTOR_MAX_DURATION_SECS)),
            );
        }
        let raw_fmt = obj
            .get("videoFormat")
            .or_else(|| obj.get("video_format"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        if let Some(rf) = raw_fmt {
            obj.insert("videoFormat".into(), json!(normalize_video_format(Some(&rf))));
            obj.remove("video_format");
        }
    }
    enrich_scene_ifp_refs(session, &mut patch, true);
    let live = director_bridge_call("patch_scene", patch, 20)?;
    Ok(json!({
        "live_bridge": live,
        "live_cast_checked": live_ids.is_some(),
        "validation": report.to_json()
    }))
}

/// Request a multimodal PNG frame capture from the live Modo Diretor at `time_secs`.
pub fn director_capture_frame(
    time_secs: f32,
    use_movie_cam: bool,
    video_format_override: Option<&str>,
) -> Result<(Vec<u8>, Value), String> {
    let mut payload = json!({
        "time": time_secs,
        "use_movie_cam": use_movie_cam
    });
    if let Some(vf) = video_format_override.filter(|s| !s.trim().is_empty()) {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("video_format".into(), json!(normalize_video_format(Some(vf))));
        }
    }
    let data = director_bridge_call("capture_frame", payload, 30)?;

    let b64 = data
        .get("png_base64")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Modo Diretor não retornou `png_base64`.".to_string())?;
    let bytes = decode_base64(b64)?;

    let meta = json!({
        "time": time_secs,
        "width": data.get("width"),
        "height": data.get("height"),
        "video_format": data.get("video_format"),
        "loaded_regions": data.get("loaded_regions"),
        "actors_count": data.get("actors_count")
    });
    Ok((bytes, meta))
}

/// Measure where every actor lands in the output frame at one or more timeline instants
/// (on-screen box, part inside the frame, cut edges, line-of-sight occlusion by the map).
pub fn director_check_framing(times: &[f32], video_format_override: Option<&str>) -> Result<Value, String> {
    if times.is_empty() || times.len() > 24 {
        return Err("Informe de 1 a 24 instantes em `times` (segundos).".into());
    }
    let mut payload = json!({ "times": times });
    if let Some(vf) = video_format_override.filter(|s| !s.trim().is_empty()) {
        payload["video_format"] = json!(normalize_video_format(Some(vf)));
    }
    let mut data = director_bridge_call("check_framing", payload, 20 + 3 * times.len() as u64)?;
    // One-line verdict per instant so the caller sees problems without reading every box.
    if let Some(frames) = data.get_mut("frames").and_then(|v| v.as_array_mut()) {
        for f in frames {
            let mut issues: Vec<String> = Vec::new();
            for a in f.get("actors").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let status = a.get("status").and_then(|v| v.as_str()).unwrap_or("");
                if matches!(status, "ok" | "hidden") {
                    continue;
                }
                let id = a.get("id").and_then(|v| v.as_str()).unwrap_or("?");
                let mut s = format!("{id}: {status}");
                if let Some(cut) = a.get("cut").and_then(|v| v.as_object()) {
                    let edges: Vec<&str> = ["left", "right", "top", "bottom"]
                        .into_iter()
                        .filter(|e| cut.get(*e).and_then(|v| v.as_bool()) == Some(true))
                        .collect();
                    if !edges.is_empty() {
                        s.push_str(&format!(" (cortado: {})", edges.join(", ")));
                    }
                }
                if let Some(o) = a.get("occluder").and_then(|v| v.as_str()) {
                    s.push_str(&format!(" (atrás de {o})"));
                }
                issues.push(s);
            }
            f["issues"] = json!(issues);
        }
    }
    Ok(data)
}

/// Record a take in the live Modo Diretor at native 1080p/720p.
///
/// `mode` = `"frame_exact"` (default) renders every frame at `t = i / fps` and encodes it with
/// FFmpeg, so the video never drops frames however heavy the map is (it just takes longer than
/// real time); `"realtime"` captures the live viewport with MediaRecorder (fast, but the frame
/// rate depends on how fast the machine renders).
pub fn director_record_take(
    output_path: &str,
    duration_override: Option<f32>,
    video_format_override: Option<&str>,
    resolution_override: Option<&str>,
    mode: Option<&str>,
    fps: Option<u32>,
) -> Result<Value, String> {
    let clamped_dur = duration_override
        .map(|d| d.clamp(DIRECTOR_MIN_DURATION_SECS, DIRECTOR_MAX_DURATION_SECS));
    let realtime = mode.is_some_and(|m| m.trim().eq_ignore_ascii_case("realtime"));
    let fps = fps.unwrap_or(30).clamp(12, 60);
    let wait_secs = if realtime {
        clamped_dur.unwrap_or(60.0).ceil() as u64 + 120
    } else {
        // Budget ~1 s per rendered frame for a heavy map, plus encoder start/finish.
        (clamped_dur.unwrap_or(DIRECTOR_MAX_DURATION_SECS) * fps as f32).ceil() as u64 + 180
    };
    let trimmed = output_path.trim();
    let lower = trimmed.to_ascii_lowercase();
    let normalized_path = if lower.ends_with(".mp4") || lower.ends_with(".webm") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.mp4")
    };
    let mut payload = json!({
        "output_path": normalized_path,
        "duration_override": clamped_dur,
        "mode": if realtime { "realtime" } else { "frame_exact" },
        "fps": fps
    });
    if let Some(vf) = video_format_override.filter(|s| !s.trim().is_empty()) {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("video_format".into(), json!(normalize_video_format(Some(vf))));
        }
    }
    if let Some(res) = resolution_override.filter(|s| !s.trim().is_empty()) {
        let norm_res = if res.trim().eq_ignore_ascii_case("720p") {
            "720p"
        } else {
            "1080p"
        };
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("resolution".into(), json!(norm_res));
        }
    }
    let requested_duration = clamped_dur;
    let mut res = director_bridge_call("record_take", payload, wait_secs)?;
    // Measure the file actually written, so the caller sees real size/duration/fps, not intent.
    let out = res.get("output_path").and_then(|v| v.as_str()).map(str::to_string);
    let measured = out.as_deref().map(probe_video_file);
    if let Some(m) = &measured {
        let mut warnings: Vec<String> = Vec::new();
        let target_dur = requested_duration
            .map(f64::from)
            .or_else(|| res.get("duration").and_then(|v| v.as_f64()));
        if let (Some(real), Some(want)) = (m.get("duration_s").and_then(|v| v.as_f64()), target_dur) {
            if (real - want).abs() > 0.2 {
                warnings.push(format!("o vídeo tem {real:.2}s, a cena pedia {want:.2}s"));
            }
        }
        for (key, real_key) in [("width", "width"), ("height", "height")] {
            if let (Some(w), Some(r)) = (res.get(key).and_then(|v| v.as_u64()), m.get(real_key).and_then(|v| v.as_u64())) {
                if w != r {
                    warnings.push(format!("{key} real {r} ≠ pedido {w}"));
                }
            }
        }
        let composited_fps = match (
            res.get("frames_composited").and_then(|v| v.as_f64()),
            m.get("duration_s").and_then(|v| v.as_f64()),
        ) {
            (Some(f), Some(d)) if d > 0.0 => Some((f / d * 10.0).round() / 10.0),
            _ => None,
        };
        if realtime && composited_fps.is_some_and(|f| f < 45.0) {
            warnings.push(format!(
                "só {:.0} quadros/s renderizados durante a gravação (meta 60): o movimento pode sair travado; feche outros apps ou grave em 720p",
                composited_fps.unwrap_or(0.0)
            ));
        }
        if let Some(obj) = res.as_object_mut() {
            obj.insert("composited_fps".into(), json!(composited_fps));
            obj.insert("measured".into(), m.clone());
            obj.insert("warnings".into(), json!(warnings));
        }
    }
    Ok(res)
}

/// Width, height, duration and frame rate of a video file via `ffprobe` (null fields when unavailable).
fn probe_video_file(path: &str) -> Value {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,avg_frame_rate,nb_frames:format=duration",
            "-of",
            "json",
            path,
        ])
        .output();
    let Ok(out) = output else {
        return json!({ "available": false, "note": "ffprobe não encontrado no PATH; medidas reais indisponíveis." });
    };
    let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) else {
        return json!({ "available": false, "note": String::from_utf8_lossy(&out.stderr).trim().to_string() });
    };
    let stream = &v["streams"][0];
    let fps = stream["avg_frame_rate"].as_str().and_then(|r| {
        let (n, d) = r.split_once('/')?;
        let (n, d) = (n.parse::<f64>().ok()?, d.parse::<f64>().ok()?);
        (d > 0.0).then(|| (n / d * 100.0).round() / 100.0)
    });
    // MediaRecorder WebM reports its 1 kHz timebase as the frame rate; that is not a real fps.
    let (fps, fps_note) = match fps {
        Some(f) if f > 240.0 => (None, Some("taxa de quadros variável (WebM do MediaRecorder); veja composited_fps")),
        other => (other, None),
    };
    json!({
        "available": true,
        "width": stream["width"],
        "height": stream["height"],
        "fps": fps,
        "fps_note": fps_note,
        "frames": stream["nb_frames"].as_str().and_then(|s| s.parse::<u64>().ok()),
        "duration_s": v["format"]["duration"].as_str().and_then(|s| s.parse::<f64>().ok()),
    })
}

/// Concatenate multiple recorded takes (`.webm` / `.mp4`) + optional audio track into a final episode using FFmpeg.
pub fn director_assemble_episode(
    takes: &[String],
    output_path: &str,
    audio_path: Option<&str>,
) -> Result<Value, String> {
    if takes.is_empty() {
        return Err("Informe pelo menos 1 arquivo em `takes`.".into());
    }
    for t in takes {
        if !Path::new(t).is_file() {
            return Err(format!("Take não encontrado: '{t}'."));
        }
    }
    let out_p = PathBuf::from(output_path);
    if let Some(parent) = out_p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let list_path = out_p.with_extension("concat.txt");
    let mut concat_txt = String::new();
    for t in takes {
        let clean = t.replace('\\', "/").replace('\'', "'\\''");
        concat_txt.push_str(&format!("file '{clean}'\n"));
    }
    std::fs::write(&list_path, concat_txt.as_bytes())
        .map_err(|e| format!("Falha ao criar lista concat: {e}"))?;

    let mut cmd = Command::new("ffmpeg");
    cmd.arg("-y")
        .arg("-f")
        .arg("concat")
        .arg("-safe")
        .arg("0")
        .arg("-i")
        .arg(&list_path);

    if let Some(ap) = audio_path.filter(|s| !s.trim().is_empty()) {
        cmd.arg("-i").arg(ap).arg("-shortest");
    }

    let is_mp4 = out_p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("mp4"))
        .unwrap_or(false);

    if is_mp4 {
        cmd.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18"]);
        if audio_path.is_some() {
            cmd.args(["-c:a", "aac", "-b:a", "192k"]);
        }
    } else if audio_path.is_none()
        && takes.iter().all(|t| t.to_ascii_lowercase().ends_with(".webm"))
    {
        // Fast lossless stream copy when concatenating identical VP9 WebM takes
        cmd.args(["-c", "copy"]);
    } else {
        cmd.args(["-c:v", "libvpx-vp9", "-b:v", "6M"]);
    }
    cmd.arg(&out_p);

    match cmd.output() {
        Ok(res) if res.status.success() => {
            let size = std::fs::metadata(&out_p).map(|m| m.len()).unwrap_or(0);
            Ok(json!({
                "assembled": true,
                "output_path": out_p.display().to_string(),
                "takes_merged": takes.len(),
                "file_size_bytes": size,
                "concat_manifest": list_path.display().to_string()
            }))
        }
        Ok(res) => {
            let stderr = String::from_utf8_lossy(&res.stderr);
            Err(format!("FFmpeg falhou ao montar episódio: {stderr}"))
        }
        Err(_) => Ok(json!({
            "assembled": false,
            "ffmpeg_missing": true,
            "concat_manifest": list_path.display().to_string(),
            "note": "FFmpeg não encontrado no PATH do Windows. A lista de concatenação foi salva; instale o FFmpeg (`winget install Gyan.FFmpeg`) ou rode `ffmpeg -f concat -safe 0 -i <manifest> -c:v libx264 <output.mp4>`."
        })),
    }
}

/// List all `.dff` and `.txd` models available in `<gta_root>/modloader/` grouped by mod folder & model name,
/// so the AI Director knows exactly which modded peds, vehicles, weapons, or props can be toggled with `assetSource: "modloader"`.
pub fn director_list_modloader_assets(
    session: &EngineSession,
    query: Option<&str>,
    mod_folder_filter: Option<&str>,
    kind_filter: Option<&str>,
    limit: usize,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let ml_dir = root.join("modloader");
    if !ml_dir.is_dir() {
        return Ok(json!({
            "modloader_dir": ml_dir.display().to_string(),
            "exists": false,
            "total_assets": 0,
            "assets": []
        }));
    }

    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.is_file() {
                out.push(p);
            }
        }
    }

    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let mf_q = mod_folder_filter.map(|s| s.trim().to_ascii_lowercase());
    let kf_q = kind_filter.map(|s| s.trim().to_ascii_lowercase());
    let cap = limit.clamp(1, 300);

    // Map model_name -> catalog kind for automatic ped/vehicle/weapon/prop classification
    let mut cat_kind: std::collections::HashMap<String, &'static str> = std::collections::HashMap::new();
    for m in &session.catalog.models {
        let k = match m.category {
            ModelCategory::Ped => "ped",
            ModelCategory::Vehicle => "vehicle",
            ModelCategory::Weapon => "weapon",
            _ => "prop",
        };
        cat_kind.insert(m.model_name.to_ascii_lowercase(), k);
        cat_kind.entry(m.txd_name.to_ascii_lowercase()).or_insert(k);
    }

    let Ok(rd) = std::fs::read_dir(&ml_dir) else {
        return Err(format!("Falha ao ler pasta '{}'.", ml_dir.display()));
    };
    let mut subdirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subdirs.sort();

    let mut items: Vec<Value> = Vec::new();
    let mut folders_seen = Vec::new();

    for sub in subdirs {
        let folder_name = sub.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        if folder_name.is_empty() || folder_name.starts_with('.') {
            continue;
        }
        if let Some(ref mf) = mf_q {
            if !mf.is_empty() && !folder_name.to_ascii_lowercase().contains(mf) {
                continue;
            }
        }
        folders_seen.push(folder_name.clone());

        let mut files = Vec::new();
        walk(&sub, &mut files);
        // Group by lowercase stem inside this mod folder
        let mut by_stem: std::collections::BTreeMap<String, (Option<String>, Option<String>)> =
            std::collections::BTreeMap::new();
        for f in files {
            let Some(ext) = f.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()) else {
                continue;
            };
            if ext != "dff" && ext != "txd" {
                continue;
            }
            let Some(stem) = f.file_stem().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()) else {
                continue;
            };
            let entry = by_stem.entry(stem).or_insert((None, None));
            if ext == "dff" && entry.0.is_none() {
                entry.0 = Some(f.display().to_string());
            } else if ext == "txd" && entry.1.is_none() {
                entry.1 = Some(f.display().to_string());
            }
        }

        for (stem, (dff_p, txd_p)) in by_stem {
            let kind = cat_kind.get(&stem).copied().unwrap_or(if dff_p.is_some() { "prop" } else { "txd_only" });
            if let Some(ref kf) = kf_q {
                if !kf.is_empty() && kf != "all" && kind != kf.as_str() {
                    continue;
                }
            }
            if !q.is_empty()
                && !stem.contains(&q)
                && !folder_name.to_ascii_lowercase().contains(&q)
                && !kind.contains(&q)
            {
                continue;
            }
            items.push(json!({
                "model_name": stem,
                "mod_folder": folder_name,
                "kind": kind,
                "has_dff": dff_p.is_some(),
                "has_txd": txd_p.is_some(),
                "dff_path": dff_p,
                "txd_path": txd_p,
            }));
        }
    }

    let total = items.len();
    items.truncate(cap);
    Ok(json!({
        "modloader_dir": ml_dir.display().to_string(),
        "exists": true,
        "folders_scanned": folders_seen,
        "total_assets": total,
        "returned": items.len(),
        "assets": items,
    }))
}

// ============================================================================
// CJ WARDROBE TOTAL ENCYCLOPEDIA (player.img + shopping.dat + american.gxt)
// ============================================================================

fn cj_body_part_to_slot(bp: u32, include_tattoos: bool) -> Option<(&'static str, &'static str)> {
    match bp {
        0 => Some(("torso", "Camisa / Torso")),
        1 => Some(("head", "Cabelo / Cabeça")),
        2 => Some(("legs", "Calça / Shorts")),
        3 => Some(("feet", "Tênis / Sapatos")),
        4 if include_tattoos => Some(("tattoo", "Tatuagem (Braço Sup. Esq.)")),
        5 if include_tattoos => Some(("tattoo", "Tatuagem (Braço Inf. Esq.)")),
        6 if include_tattoos => Some(("tattoo", "Tatuagem (Braço Sup. Dir.)")),
        7 if include_tattoos => Some(("tattoo", "Tatuagem (Braço Inf. Dir.)")),
        8 if include_tattoos => Some(("tattoo", "Tatuagem (Costas)")),
        9 if include_tattoos => Some(("tattoo", "Tatuagem (Peito Esq.)")),
        10 if include_tattoos => Some(("tattoo", "Tatuagem (Peito Dir.)")),
        11 if include_tattoos => Some(("tattoo", "Tatuagem (Barriga)")),
        12 if include_tattoos => Some(("tattoo", "Tatuagem (Lombar)")),
        13 => Some(("necklace", "Corrente / Colar")),
        14 => Some(("watch", "Relógio")),
        15 => Some(("glasses", "Óculos")),
        16 => Some(("hat", "Chapéu / Boné")),
        17 => Some(("special", "Roupa Especial")),
        _ => None,
    }
}

fn friendly_shop_name(raw: &str) -> &'static str {
    let l = raw.to_ascii_lowercase();
    if l == "cschp" || l.contains("binco") {
        "Binco"
    } else if l == "cssprt" || l.contains("prolaps") {
        "ProLaps"
    } else if l == "lacs1" || l.contains("suburb") {
        "Sub Urban"
    } else if l == "clothgp" || l.contains("zip") {
        "ZIP"
    } else if l == "csdesgn" || l.contains("victim") {
        "Victim"
    } else if l == "csexl" || l.contains("didier") || l.contains("sachs") {
        "Didier Sachs"
    } else if l.contains("uniform") {
        "Uniformes"
    } else if l.contains("barber") || l.contains("hair") {
        "Barbearia"
    } else if l.contains("tatto") {
        "Estúdio de Tatuagem"
    } else {
        "Outra Loja"
    }
}

fn cj_stores_directory_json() -> Value {
    json!([
        { "store": "Binco", "code": "CSchp", "tier": "Popular / Barato", "vibe": "Roupas básicas de rua, regatas clássicas (White Tank), jeans, shorts, chinelos, tênis simples e bandanas." },
        { "store": "ProLaps", "code": "CSsprt", "tier": "Esportivo / Academia", "vibe": "Camisas de time/basquete/hóquei, bermudas de boxe/corrida, agasalhos, bonés esportivos, capacetes e óculos escuros esportivos." },
        { "store": "Sub Urban", "code": "LACS1", "tier": "Streetwear / Hip-Hop / Gangues", "vibe": "Moletons Grove Street (hoodies), camisetas largas, calças largas/cargo, bonés em 5 posições, bandanas e tênis streetwear." },
        { "store": "ZIP", "code": "clothgp", "tier": "Casual / Social Médio", "vibe": "Camisas polo, camisas xadrez/havaianas, jaquetas jeans, chinos, óculos casuais e relógios." },
        { "store": "Victim", "code": "Csdesgn", "tier": "Grife Urbana / Couro / Estilo", "vibe": "Jaquetas de couro, calças de couro, paletós modernos, botas de moto, óculos escuros estilosos e correntes." },
        { "store": "Didier Sachs", "code": "Csexl", "tier": "Alta Costura / Luxo / Máfia", "vibe": "Ternos completos (preto, cinza, vermelho, azul, amarelo, verde), tuxedo, sapatos sociais, chapéus elegantes, correntes de ouro e relógios Crowex." },
        { "store": "Barbearia", "code": "barber", "tier": "Cabelo & Barba", "vibe": "Todos os cortes de cabelo do CJ (Cesar, Afro, Tranças/Cornrows, Moicano, Careca, Elvis, Jheri Curl, colorido) com ou sem barba/bigode/cavanhaque." },
        { "store": "Uniformes", "code": "uniform", "tier": "Roupas Especiais (Slot 17)", "vibe": "Fardas e fantasias completas: Policial (policetr), Paramédico (medictr), Manobrista (valet), Cafetão/Pimp, Gimp, Caipira (countrytr), Crupiê e Piloto." },
        { "store": "Estúdio de Tatuagem", "code": "tattoo", "tier": "Tatuagens (Slots 4..12)", "vibe": "Tatuagens de Los Santos, San Fierro e Las Venturas aplicadas nos braços, peito, costas, barriga e lombar." }
    ])
}

/// Strip GTA SA GXT control codes like `~r~`, `~w~`, `~n~` so official display names are clean text.
fn strip_gta_gxt_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '~' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '~') {
                i += rel_end + 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out.trim().to_string()
}

/// Load `MAIN` table from `text/american.gxt` (respecting ModLoader) into a fast `hash -> clean_text` map.
fn load_gxt_main_lookup(session: &EngineSession) -> std::collections::HashMap<u32, String> {
    let mut map = std::collections::HashMap::new();
    let Ok((gxt, _, _)) = load_gxt_file_public(session, "american.gxt", true, None) else {
        return map;
    };
    for table in &gxt.tables {
        if table.name.eq_ignore_ascii_case("MAIN") {
            for entry in &table.entries {
                map.insert(entry.hash, strip_gta_gxt_tags(&entry.value));
            }
            break;
        }
    }
    map
}

/// Exact semantic garment classifier using slot + official GXT name + dff + txd.
/// Distinguishes shorts vs jeans vs suit trousers, sunglasses vs reading glasses, cap orientations, etc.
fn classify_cj_garment(
    slot: &str,
    txd: &str,
    dff: &str,
    official_name: Option<&str>,
) -> (&'static str, &'static str, &'static str) {
    let hay = format!(
        "{} {} {}",
        txd.to_ascii_lowercase(),
        dff.to_ascii_lowercase(),
        official_name.unwrap_or("").to_ascii_lowercase()
    );

    match slot {
        "torso" => {
            if hay.contains("tuxedo") || hay.contains("suit1") || hay.contains("suit2") || hay.contains("blazer") || hay.contains("suit ") {
                ("terno", "Paletó / Terno", "Suit Jacket / Tuxedo")
            } else if hay.contains("hoody") || hay.contains("hoodie") || hay.contains("sweat") || hay.contains("rockstar") {
                ("moletom", "Moletom / Hoodie", "Hoodie / Sweatshirt")
            } else if hay.contains("vest") || hay.contains("tank") || hay.contains("bballjack") && false {
                ("regata", "Regata / Tank Top", "Tank Top / Vest")
            } else if hay.contains("jacket") || hay.contains("leather") || hay.contains("denim") || hay.contains("coach") || hay.contains("varsity") || hay.contains("field") || hay.contains("madd") || hay.contains("bomber") || hay.contains("coat") {
                ("jaqueta", "Jaqueta / Casaco", "Jacket / Coat")
            } else if hay.contains("jersey") || hay.contains("tracky") || hay.contains("shellsuit") || hay.contains("bball") || hay.contains("football") || hay.contains("hockey") || hay.contains("baseball") || hay.contains("sport") || hay.contains("track top") {
                ("camisa_esportiva", "Camisa Esportiva / Agasalho", "Sports Jersey / Track Top")
            } else if hay.contains("tshirt") || hay.contains("t-shirt") || hay.contains("tee") {
                ("camiseta", "Camiseta", "T-Shirt")
            } else if hay.contains("shirt") || hay.contains("polo") || hay.contains("hawai") || hay.contains("plaid") || hay.contains("flannel") || hay.contains("zip") {
                ("camisa_social", "Camisa / Polo", "Button Shirt / Polo")
            } else if hay.contains("torso") {
                ("sem_camisa", "Sem Camisa (Corpo Base)", "Shirtless / Bare Torso")
            } else {
                ("camisa_casual", "Blusa / Camisa Casual", "Casual Top")
            }
        }
        "legs" => {
            if hay.contains("boxer") || hay.contains("brief") || hay.contains("under") {
                ("cueca_boxer", "Cueca / Boxer", "Boxer Shorts")
            } else if hay.contains("short") || hay.contains("trunk") || hay.contains("swim") || hay.contains("boxing") || hay.contains("bball") {
                ("shorts_bermuda", "Shorts / Bermuda", "Shorts / Trunks")
            } else if hay.contains("suit1tr") || hay.contains("tuxedo") || hay.contains("slacks") || hay.contains("suit") {
                ("calca_social", "Calça Social / Terno", "Suit Trousers / Slacks")
            } else if hay.contains("jeans") || hay.contains("denim") {
                ("calca_jeans", "Calça Jeans", "Denim Jeans")
            } else if hay.contains("leather") {
                ("calca_couro", "Calça de Couro", "Leather Pants")
            } else if hay.contains("tracktr") || hay.contains("sweat") || hay.contains("jog") {
                ("calca_moletom_esportiva", "Calça de Moletom / Esportiva", "Track / Sweat Pants")
            } else if hay.contains("worktr") || hay.contains("cargo") || hay.contains("camo") || hay.contains("chinos") || hay.contains("khaki") || hay.contains("fatigue") {
                ("calca_cargo_trabalho", "Calça Cargo / Chino / Camuflada", "Cargo / Chinos / Work Pants")
            } else {
                ("calca", "Calça", "Pants / Trousers")
            }
        }
        "feet" => {
            if hay.contains("sandal") || hay.contains("flipflop") || hay.contains("flip-flop") || hay.contains("slide") || hay.contains("sock") {
                ("chinelo_sandalia", "Chinelo / Sandália", "Sandals / Flip-Flops")
            } else if hay.contains("boot") || hay.contains("cowboy") || hay.contains("timber") || hay.contains("biker") || hay.contains("work") {
                ("bota", "Bota / Coturno", "Boots")
            } else if hay.contains("dress") || hay.contains("loafer") || hay.contains("oxford") || hay.contains("shoe") && !hay.contains("sneaker") && !hay.contains("bask") {
                ("sapato_social", "Sapato Social / Mocassim", "Dress Shoes / Loafers")
            } else {
                ("tenis", "Tênis / Cano Alto", "Sneakers / Hi-Tops")
            }
        }
        "head" => {
            if hay.contains("bald") {
                if hay.contains("beard") || hay.contains("goatee") || hay.contains("tash") || hay.contains("stash") {
                    ("careca_com_barba", "Careca com Barba / Bigode", "Bald with Beard/Mustache")
                } else {
                    ("careca", "Careca / Cabeça Raspada", "Bald Head")
                }
            } else if hay.contains("afro") {
                ("afro", "Cabelo Afro / Black Power", "Afro Hairstyle")
            } else if hay.contains("cornrow") {
                ("trancas", "Tranças / Cornrows", "Cornrows")
            } else if hay.contains("mohawk") {
                ("moicano", "Moicano / Mohawk", "Mohawk")
            } else if hay.contains("beard") || hay.contains("goatee") || hay.contains("tash") || hay.contains("stash") || hay.contains("mustache") {
                ("cabelo_com_barba", "Cabelo com Barba / Bigode", "Haircut with Beard/Goatee")
            } else {
                ("corte_cabelo", "Corte de Cabelo", "Haircut")
            }
        }
        "hat" => {
            if hay.contains("helmet") || hay.contains("moto") || hay.contains("boxing") || hay.contains("hockey") || hay.contains("gasmask") || hay.contains("ski") {
                ("capacete_mascara", "Capacete / Máscara", "Helmet / Mask")
            } else if hay.contains("band") || hay.contains("rag") || hay.contains("zorro") || hay.contains("mask") {
                ("bandana", "Bandana / Lenço / Máscara", "Bandana / Do-Rag / Mask")
            } else if hay.contains("skully") || hay.contains("beanie") || hay.contains("watchcap") || hay.contains("knit") {
                ("touca", "Touca / Gorro", "Beanie / Skully")
            } else if hay.contains("capback") || hay.contains("back") && hay.contains("cap") {
                ("bone_tras", "Boné (Aba para Trás)", "Cap (Backwards)")
            } else if hay.contains("capside") || hay.contains("side") && hay.contains("cap") {
                ("bone_lado", "Boné (De Lado)", "Cap (Sideways)")
            } else if hay.contains("overeye") || hay.contains("over eye") || hay.contains("capgangover") || hay.contains("over") && hay.contains("cap") {
                ("bone_aba_baixa", "Boné (Aba Baixa)", "Cap (Over Eye)")
            } else if hay.contains("rimup") || hay.contains("rim up") || hay.contains("up") && hay.contains("cap") {
                ("bone_aba_cima", "Boné (Aba Levantada)", "Cap (Rim Up)")
            } else if hay.contains("cap") || hay.contains("trucker") {
                ("bone_frente", "Boné (Aba para Frente)", "Cap (Forward)")
            } else {
                ("chapeu", "Chapéu / Boina / Fedora", "Hat / Beret / Cowboy / Fedora")
            }
        }
        "glasses" => {
            if hay.contains("bandmask") || hay.contains("bandred") || hay.contains("bandblue") || hay.contains("bandgang") || hay.contains("bandblack") || hay.contains(" rag") {
                ("bandana_rosto", "Bandana de Rosto / Máscara de Gangue", "Face Bandana / Gang Mask")
            } else if hay.contains("patch") || hay.contains("eyepatch") || hay.contains("joke") || hay.contains("groucho") || hay.contains("zorro") || hay.contains("clown") || hay.contains("novelty") || hay.contains("fake") {
                ("tapa_olho_mascara", "Tapa-Olho / Máscara / Óculos Fantasia", "Eyepatch / Joke Mask / Novelty Glasses")
            } else if hay.contains("rim") || hay.contains("clear") || hay.contains("nerd") {
                ("oculos_grau", "Óculos de Grau / Armação Clara", "Clear / Rim Glasses")
            } else {
                ("oculos_de_sol", "Óculos de Sol / Escuros", "Sunglasses / Shades / Tinted")
            }
        }
        "necklace" => {
            if hay.contains("dogtag") || hay.contains("cross") || hay.contains("africa") || hay.contains("saint") || hay.contains("dollar") || hay.contains("hash") || hay.contains("crown") || hay.contains("leaf") {
                ("colar_pingente", "Colar com Pingente / Dog Tag", "Pendant Necklace / Dog Tags")
            } else {
                ("corrente", "Corrente", "Chain Necklace")
            }
        }
        "watch" => {
            if hay.contains("gold") || hay.contains("silver") || hay.contains("crowex") || hay.contains("gno") || hay.contains("cro") || hay.contains("zip") {
                ("relogio_luxo", "Relógio de Luxo (Ouro/Prata)", "Luxury Watch")
            } else {
                ("relogio_esportivo", "Relógio Casual / Esportivo", "Casual / Sport Watch")
            }
        }
        "special" => {
            if hay.contains("police") || hay.contains("cop") {
                ("uniforme_policial", "Uniforme Policial LSPD", "Police Uniform")
            } else if hay.contains("medic") {
                ("uniforme_medico", "Uniforme Paramédico", "Paramedic Uniform")
            } else if hay.contains("valet") {
                ("uniforme_valet", "Uniforme de Manobrista (Valet)", "Valet Uniform")
            } else if hay.contains("pimp") {
                ("fantasia_pimp", "Terno de Cafetão (Pimp Suit)", "Pimp Suit")
            } else if hay.contains("gimp") {
                ("fantasia_gimp", "Roupa Gimp", "Gimp Suit")
            } else if hay.contains("country") || hay.contains("rural") {
                ("roupa_rural", "Roupa Caipira / Rural", "Rural Outfit")
            } else if hay.contains("croup") || hay.contains("casino") {
                ("uniforme_crupie", "Uniforme de Crupiê (Cassino)", "Croupier Uniform")
            } else if hay.contains("race") || hay.contains("overall") || hay.contains("mech") {
                ("macacao_piloto", "Macacão de Corrida / Mecânico", "Racing / Mechanic Suit")
            } else {
                ("uniforme_especial", "Uniforme / Roupa Especial", "Special Outfit")
            }
        }
        "tattoo" => ("tatuagem", "Tatuagem", "Tattoo"),
        _ => ("outro", "Peça de Vestuário", "Clothing Item"),
    }
}

fn extract_cj_colors(txd: &str, official_name: Option<&str>) -> Vec<&'static str> {
    let hay = format!(
        "{} {}",
        txd.to_ascii_lowercase(),
        official_name.unwrap_or("").to_ascii_lowercase()
    );
    let mut colors: Vec<&'static str> = Vec::new();
    let checks: &[(&str, &[&str])] = &[
        ("preto", &["black", "blk", "dark", "charcoal"]),
        ("branco", &["white", "wht"]),
        ("verde", &["green", "grn", "olive", "lime", "gang", "grove"]),
        ("azul", &["blue", "blu", "navy", "denim", "cyan", "aqua"]),
        ("vermelho", &["red", "crimson", "burgundy", "maroon"]),
        ("amarelo", &["yellow", "yel"]),
        ("cinza", &["grey", "gray", "gry"]),
        ("marrom", &["brown", "brn", "tan", "khaki", "beige"]),
        ("laranja", &["orange", "org"]),
        ("roxo", &["purple", "violet", "lilac"]),
        ("rosa", &["pink", "magenta"]),
        ("dourado", &["gold", "gld"]),
        ("prata", &["silver", "slv", "chrome"]),
        ("camuflado", &["camo", "fatigue"]),
        ("xadrez", &["plaid", "check", "tartan"]),
        ("listrado", &["stripe"]),
    ];
    for (pt_color, needles) in checks {
        if needles.iter().any(|n| hay.contains(n)) {
            colors.push(pt_color);
        }
    }
    colors
}

fn infer_cj_style_tags(
    slot: &str,
    garment_type: &str,
    shops: &[String],
    colors: &[&str],
) -> Vec<&'static str> {
    let mut tags: Vec<&'static str> = Vec::new();
    if shops.iter().any(|s| s == "Didier Sachs")
        || matches!(garment_type, "terno" | "calca_social" | "sapato_social" | "relogio_luxo")
    {
        tags.push("social_luxo");
    }
    if shops.iter().any(|s| s == "ProLaps")
        || matches!(garment_type, "camisa_esportiva" | "calca_moletom_esportiva" | "shorts_bermuda" | "capacete_mascara")
    {
        tags.push("esportivo_academia");
    }
    if shops.iter().any(|s| s == "Sub Urban")
        || matches!(garment_type, "moletom" | "bandana" | "bone_tras" | "bone_lado" | "bone_aba_baixa" | "bone_aba_cima")
    {
        tags.push("streetwear_hiphop");
    }
    if colors.contains(&"verde")
        && matches!(slot, "torso" | "hat" | "legs" | "feet")
    {
        tags.push("grove_street");
    }
    if shops.iter().any(|s| s == "Victim") || matches!(garment_type, "jaqueta" | "calca_couro" | "bota") {
        tags.push("urbano_couro");
    }
    if shops.iter().any(|s| s == "Binco" || s == "ZIP") {
        tags.push("casual");
    }
    if slot == "special" {
        tags.push("uniforme_missao");
    }
    if matches!(garment_type, "chinelo_sandalia" | "shorts_bermuda" | "oculos_de_sol" | "regata") {
        tags.push("verao_praia");
    }
    tags
}

/// Curated, verified CJ outfit presets ready for both Modo Diretor UI and MCP tools.
pub fn cj_outfit_presets_json() -> Value {
    json!({
        "classic_grove": {
            "label": "CJ Clássico (Grove Street)",
            "description": "Regata branca clássica (White Tank), calça jeans azul (Blue Jeans) e tênis preto da Binco.",
            "outfit": {
                "torso": { "dff": "vest", "txd": "vest" },
                "head": { "dff": "head", "txd": "player_face" },
                "legs": { "dff": "jeans", "txd": "jeansdenim" },
                "feet": { "dff": "sneaker", "txd": "sneakerbincblk" },
                "necklace": null, "watch": null, "glasses": null, "hat": null, "special": null
            }
        },
        "grove_gangster": {
            "label": "Grove Gangster",
            "description": "Moletom verde Grove Street, boné verde, óculos de sol escuros, calça jeans e tênis.",
            "outfit": {
                "torso": { "dff": "hoodyA", "txd": "hoodyAgreen" },
                "head": { "dff": "head", "txd": "player_face" },
                "legs": { "dff": "jeans", "txd": "jeansdenim" },
                "feet": { "dff": "sneaker", "txd": "sneakerbincblk" },
                "hat": { "dff": "cap", "txd": "capgang" },
                "glasses": { "dff": "glasses04", "txd": "glasses04dark" },
                "necklace": null, "watch": null, "special": null
            }
        },
        "didier_suit": {
            "label": "Terno Mafioso (Didier Sachs)",
            "description": "Paletó preto, calça social preta, sapato social e óculos de sol escuros.",
            "outfit": {
                "torso": { "dff": "suit1", "txd": "suit1blk" },
                "head": { "dff": "head", "txd": "player_face" },
                "legs": { "dff": "suit1tr", "txd": "suit1trblk" },
                "feet": { "dff": "shoe", "txd": "shoedressblk" },
                "glasses": { "dff": "glasses03", "txd": "glasses03dark" },
                "hat": null, "necklace": null, "watch": null, "special": null
            }
        },
        "shirtless_gym": {
            "label": "Sem Camisa (Academia)",
            "description": "CJ sem camisa (player_torso) com calça jeans e tênis.",
            "outfit": {
                "torso": { "dff": "torso", "txd": "player_torso" },
                "head": { "dff": "head", "txd": "player_face" },
                "legs": { "dff": "jeans", "txd": "jeansdenim" },
                "feet": { "dff": "sneaker", "txd": "sneakerbincblk" },
                "hat": null, "glasses": null, "necklace": null, "watch": null, "special": null
            }
        },
        "cop_uniform": {
            "label": "Uniforme Policial LSPD",
            "description": "Farda especial da polícia de San Andreas (slot special).",
            "outfit": {
                "head": { "dff": "head", "txd": "player_face" },
                "special": { "dff": "policetr", "txd": "policetr" }
            }
        }
    })
}

fn expand_pt_br_wardrobe_synonyms(q: &str) -> Vec<&'static str> {
    let mut terms: Vec<&'static str> = Vec::new();
    let pairs: &[(&str, &[&str])] = &[
        ("terno", &["suit", "tuxedo", "terno"]),
        ("paleto", &["suit", "terno"]),
        ("jaqueta", &["jacket", "leather", "coach", "denim", "jaqueta"]),
        ("moletom", &["hoody", "hoodie", "sweat", "moletom"]),
        ("regata", &["vest", "tank", "regata"]),
        ("camisa", &["shirt", "tshirt", "polo", "jersey", "vest", "hoody", "camisa"]),
        ("camiseta", &["tshirt", "t-shirt", "camiseta"]),
        ("calca", &["jeans", "chinos", "suit1tr", "worktr", "tracktr", "leathertr", "calca"]),
        ("shorts", &["short", "trunk", "boxing", "shorts_bermuda"]),
        ("short", &["short", "trunk", "boxing", "shorts_bermuda"]),
        ("bermuda", &["short", "trunk", "boxing", "shorts_bermuda"]),
        ("cueca", &["boxer", "cueca_boxer"]),
        ("tenis", &["sneaker", "bask", "hitop", "tenis"]),
        ("sapato", &["shoe", "dress", "loafer", "sapato_social"]),
        ("chinelo", &["sandal", "flipflop", "chinelo_sandalia"]),
        ("sandalia", &["sandal", "flipflop", "chinelo_sandalia"]),
        ("bota", &["boot", "cowboy", "bota"]),
        ("bone", &["cap", "trucker", "bone_"]),
        ("chapeu", &["hat", "beret", "boater", "cowboy", "fedora", "chapeu"]),
        ("touca", &["skully", "beanie", "touca"]),
        ("capacete", &["helmet", "moto", "capacete_mascara"]),
        ("bandana", &["band", "bandana"]),
        ("oculos de sol", &["oculos_de_sol", "shade", "sun", "dark"]),
        ("oculos escuro", &["oculos_de_sol", "shade", "sun", "dark"]),
        ("oculos de grau", &["oculos_grau"]),
        ("oculos", &["glasses", "shades", "oculos"]),
        ("corrente", &["neck", "chain", "corrente"]),
        ("colar", &["neck", "chain", "dogtag", "cross", "colar_pingente"]),
        ("relogio", &["watch", "relogio"]),
        ("cabelo", &["hair", "afro", "cornrow", "mohawk", "flattop", "jheri", "bald", "cesar", "corte_cabelo"]),
        ("tranca", &["cornrow", "trancas"]),
        ("moicano", &["mohawk", "moicano"]),
        ("careca", &["bald", "careca"]),
        ("barba", &["beard", "goatee", "stash", "tash", "cabelo_com_barba"]),
        ("policial", &["police", "cop", "uniforme_policial"]),
        ("medico", &["medic", "uniforme_medico"]),
        ("manobrista", &["valet", "uniforme_valet"]),
        ("tatuagem", &["tatto", "tatuagem"]),
        ("verde", &["green", "grn", "gang", "grove", "verde"]),
        ("preto", &["blk", "black", "dark", "preto"]),
        ("preta", &["blk", "black", "dark", "preto"]),
        ("branco", &["wht", "white", "branco"]),
        ("branca", &["wht", "white", "branco"]),
        ("vermelho", &["red", "vermelho"]),
        ("vermelha", &["red", "vermelho"]),
        ("azul", &["blue", "blu", "denim", "azul"]),
        ("amarelo", &["yellow", "yel", "amarelo"]),
        ("amarela", &["yellow", "yel", "amarelo"]),
        ("cinza", &["grey", "gray", "cinza"]),
        ("marrom", &["brown", "marrom"]),
        ("dourado", &["gold", "dourado"]),
        ("prata", &["silver", "prata"]),
        ("camuflado", &["camo", "camuflado"]),
    ];
    for (pt, en_list) in pairs {
        if q.contains(pt) {
            terms.extend_from_slice(en_list);
        }
    }
    terms
}

/// Complete, omniscient CJ Wardrobe Encyclopedia search across `data/shopping.dat` + `text/american.gxt`.
/// Resolves every piece's official in-game display name, exact garment sub-type (shorts vs jeans, sunglasses vs
/// reading glasses, cap orientation, hoodie vs tank top, etc.), colors, store(s), price, respect/sexy stats,
/// and ready-to-use `cjOutfit` entry.
#[allow(clippy::too_many_arguments)]
pub fn director_cj_wardrobe(
    session: &EngineSession,
    query: Option<&str>,
    slot_filter: Option<&str>,
    garment_type_filter: Option<&str>,
    color_filter: Option<&str>,
    shop_filter: Option<&str>,
    include_tattoos: bool,
    limit: usize,
) -> Value {
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let sf = slot_filter.map(|s| s.trim().to_ascii_lowercase());
    let gtf = garment_type_filter.map(|s| s.trim().to_ascii_lowercase());
    let cf = color_filter.map(|s| s.trim().to_ascii_lowercase());
    let shf = shop_filter.map(|s| s.trim().to_ascii_lowercase());
    let want_tattoos = include_tattoos || sf.as_deref() == Some("tattoo") || shf.as_deref() == Some("tattoo");
    let cap = limit.clamp(1, 400);
    let syn_terms = expand_pt_br_wardrobe_synonyms(&q);

    let gxt_main = load_gxt_main_lookup(session);
    let mut gxt_resolved_count = 0usize;
    let mut total_wardrobe = 0usize;
    let mut matched: Vec<Value> = Vec::new();
    let mut source_path: Option<String> = None;

    let mut counts_by_slot: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut counts_by_garment: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut counts_by_shop: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();

    if let Some(root) = session.gta_root.as_deref() {
        if let Ok((shop_file, path, _from_ml)) =
            load_shopping_dat(root, true, session.effective_mod_folder(None))
        {
            source_path = Some(path.display().to_string());
            let mut item_shops: std::collections::HashMap<String, Vec<String>> =
                std::collections::HashMap::new();
            for sh in &shop_file.shops {
                let friendly = friendly_shop_name(&sh.name).to_string();
                for it_name in &sh.items {
                    let entry = item_shops.entry(it_name.to_ascii_lowercase()).or_default();
                    if !entry.contains(&friendly) {
                        entry.push(friendly.clone());
                    }
                }
            }

            for it in &shop_file.prices {
                let is_haircut = matches!(it.kind, ShoppingItemKind::Haircut);
                let is_tattoo = matches!(it.kind, ShoppingItemKind::Tattoo);
                if !matches!(
                    it.kind,
                    ShoppingItemKind::Cloth | ShoppingItemKind::Haircut | ShoppingItemKind::Tattoo
                ) {
                    continue;
                }
                if is_tattoo && !want_tattoos {
                    continue;
                }
                let bp = it
                    .item_type_id
                    .unwrap_or(if is_haircut { 1 } else if is_tattoo { 4 } else { 0 });
                if bp < 0 {
                    continue;
                }
                let Some((slot_key, slot_label)) = cj_body_part_to_slot(bp as u32, want_tattoos) else {
                    continue;
                };
                total_wardrobe += 1;

                let mut shops = item_shops
                    .get(&it.name.to_ascii_lowercase())
                    .cloned()
                    .unwrap_or_default();
                if shops.is_empty() && is_haircut {
                    shops.push("Barbearia".to_string());
                } else if shops.is_empty() && is_tattoo {
                    shops.push("Estúdio de Tatuagem".to_string());
                }

                let dff = it.model_name.as_deref().unwrap_or(&it.name);
                let official_name = if !it.nametag.is_empty() {
                    let h = gta_sa_gxt_hash(&it.nametag);
                    gxt_main.get(&h).cloned()
                } else {
                    None
                };
                if official_name.is_some() {
                    gxt_resolved_count += 1;
                }

                let (garment_type, garment_label_pt, garment_label_en) =
                    classify_cj_garment(slot_key, &it.name, dff, official_name.as_deref());
                let colors = extract_cj_colors(&it.name, official_name.as_deref());
                let style_tags = infer_cj_style_tags(slot_key, garment_type, &shops, &colors);

                *counts_by_slot.entry(slot_key.to_string()).or_insert(0) += 1;
                *counts_by_garment.entry(garment_type.to_string()).or_insert(0) += 1;
                for sh_name in &shops {
                    *counts_by_shop.entry(sh_name.clone()).or_insert(0) += 1;
                }

                if let Some(ref wanted_slot) = sf {
                    if !wanted_slot.is_empty() && wanted_slot != "all" && slot_key != wanted_slot {
                        continue;
                    }
                }
                if let Some(ref wanted_gt) = gtf {
                    if !wanted_gt.is_empty()
                        && wanted_gt != "all"
                        && !garment_type.contains(wanted_gt.as_str())
                        && !garment_label_pt.to_ascii_lowercase().contains(wanted_gt.as_str())
                    {
                        continue;
                    }
                }
                if let Some(ref wanted_col) = cf {
                    if !wanted_col.is_empty()
                        && wanted_col != "all"
                        && !colors.iter().any(|c| c.contains(wanted_col.as_str()))
                    {
                        continue;
                    }
                }
                if let Some(ref wanted_shop) = shf {
                    if !wanted_shop.is_empty() && wanted_shop != "all" {
                        let norm = wanted_shop.replace('_', " ");
                        let hit_shop = shops.iter().any(|s| {
                            let sl = s.to_ascii_lowercase();
                            sl.contains(&norm) || sl.replace(' ', "").contains(&norm.replace(' ', ""))
                        });
                        if !hit_shop {
                            continue;
                        }
                    }
                }

                if !q.is_empty() {
                    let hay = format!(
                        "{} {} {} {} {} {} {} {} {} {} {}",
                        it.name,
                        dff,
                        it.nametag,
                        official_name.as_deref().unwrap_or(""),
                        slot_key,
                        slot_label,
                        garment_type,
                        garment_label_pt,
                        garment_label_en,
                        colors.join(" "),
                        shops.join(" ")
                    )
                    .to_ascii_lowercase();
                    let words: Vec<&str> = q.split_whitespace().collect();
                    let direct_hit = hay.contains(&q)
                        || (words.len() > 1 && words.iter().all(|w| hay.contains(w)));
                    let syn_hit = !syn_terms.is_empty() && syn_terms.iter().any(|t| hay.contains(t));
                    if !direct_hit && !syn_hit {
                        continue;
                    }
                }

                let color_str = if colors.is_empty() {
                    "padrão".to_string()
                } else {
                    colors.join(", ")
                };
                let shop_str = if shops.is_empty() {
                    "Especial / Desbloqueável".to_string()
                } else {
                    shops.join(", ")
                };
                let title = official_name.as_deref().unwrap_or(&it.name);
                let description_pt = format!(
                    "{title} — {garment_label_pt} ({slot_label}) | Cor: {color_str} | Loja: {shop_str} (${})",
                    it.price
                );

                matched.push(json!({
                    "official_name": official_name,
                    "description_pt": description_pt,
                    "slot": slot_key,
                    "slot_label": slot_label,
                    "body_part_id": bp,
                    "garment_type": garment_type,
                    "garment_label_pt": garment_label_pt,
                    "garment_label_en": garment_label_en,
                    "colors": colors,
                    "style_tags": style_tags,
                    "txd": it.name,
                    "dff": dff,
                    "nametag": it.nametag,
                    "shops": shops,
                    "price": it.price,
                    "respect": if it.stat1_name.eq_ignore_ascii_case("respect") { Some(it.stat1_val) } else if it.stat2_name.eq_ignore_ascii_case("respect") { Some(it.stat2_val) } else { None },
                    "sexy": if it.stat1_name.eq_ignore_ascii_case("sexy") { Some(it.stat1_val) } else if it.stat2_name.eq_ignore_ascii_case("sexy") { Some(it.stat2_val) } else { None },
                    "cjOutfit_entry": if slot_key != "tattoo" {
                        json!({ slot_key: { "dff": dff, "txd": it.name } })
                    } else {
                        Value::Null
                    }
                }));
            }
        }
    }

    let matched_count = matched.len();
    matched.truncate(cap);

    json!({
        "shopping_dat": source_path,
        "total_wardrobe_items": total_wardrobe,
        "gxt_names_resolved": gxt_resolved_count,
        "matched_count": matched_count,
        "returned": matched.len(),
        "taxonomy_summary": {
            "by_slot": counts_by_slot,
            "by_garment_type": counts_by_garment,
            "by_shop": counts_by_shop
        },
        "stores_directory": cj_stores_directory_json(),
        "items": matched,
        "presets": cj_outfit_presets_json(),
        "slots_reference": {
            "torso": "Camisa / Jaqueta / Terno / Moletom / Regata (padrão nu: torso / player_torso)",
            "head": "Cabelo / Barba / Cabeça (padrão: head / player_face)",
            "legs": "Calça Jeans / Calça Social / Cargo / Moletom / Shorts / Bermuda / Boxer (padrão: legs / player_legs)",
            "feet": "Tênis / Sapato Social / Bota / Chinelo (padrão: feet / feet)",
            "hat": "Boné (frente/trás/lado/aba baixa/aba cima) / Bandana / Touca / Chapéu / Capacete (opcional; null remove)",
            "glasses": "Óculos de Sol / Óculos de Grau / Tapa-Olho (opcional; null remove)",
            "necklace": "Corrente / Colar com Pingente / Dog Tag (opcional; null remove)",
            "watch": "Relógio de Luxo / Esportivo (opcional; null remove)",
            "special": "Roupa Especial completa ex.: policetr, valet, medictr, pimp, gimpleg, countrytr, croupier (sobrescreve torso/legs/feet; null volta ao normal)"
        },
        "usage_tip": "Para vestir o CJ no Modo Diretor, use `modelName: 'cj'` e informe `cjOutfitPreset` OU `cjOutfit: { torso: 'suit1blk', legs: 'shortsgrey', glasses: 'glasses04dark', hat: 'capgang' }` em `gta_director_create_scene` ou `gta_director_patch_scene`!"
    })
}

/// Live omniscient resource (`gta://director/cj-wardrobe`) combining store directory, garment taxonomy,
/// presets AND a compact index of EVERY single CJ wearable item resolved from `shopping.dat` + `american.gxt`!
pub fn director_cj_wardrobe_doc(session: &EngineSession) -> Value {
    let full = director_cj_wardrobe(session, None, None, None, None, None, false, 400);
    let compact_catalog: Vec<Value> = full
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|it| {
                    json!({
                        "txd": it["txd"],
                        "dff": it["dff"],
                        "name": it["official_name"],
                        "slot": it["slot"],
                        "type": it["garment_type"],
                        "type_pt": it["garment_label_pt"],
                        "colors": it["colors"],
                        "shops": it["shops"],
                        "price": it["price"]
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    json!({
        "title": "Enciclopédia Total do Guarda-Roupa do CJ (player.img + shopping.dat + american.gxt)",
        "total_items_indexed": compact_catalog.len(),
        "gxt_names_resolved": full["gxt_names_resolved"],
        "stores_directory": cj_stores_directory_json(),
        "taxonomy_summary": full["taxonomy_summary"],
        "how_to_spawn_or_dress_cj": {
            "kind": "ped",
            "modelName": "cj",
            "txdName": "player_torso",
            "cjOutfitPreset": "classic_grove | grove_gangster | didier_suit | shirtless_gym | cop_uniform (opcional)",
            "cjOutfit": {
                "torso": "string (ex.: 'hoodyAgreen') OU { dff: 'hoodyA', txd: 'hoodyAgreen' }",
                "head": "string (ex.: 'afro') OU { dff: 'head', txd: 'player_face' }",
                "legs": "string (ex.: 'shortsgrey' ou 'jeansdenim') OU { dff, txd }",
                "feet": "string (ex.: 'sneakerbincblk') OU { dff, txd }",
                "hat": "string (ex.: 'capgang') OU null para remover",
                "glasses": "string (ex.: 'glasses04dark') OU null para remover",
                "necklace": "string (ex.: 'neckgold') OU null para remover",
                "watch": "string (ex.: 'watchgno') OU null para remover",
                "special": "string (ex.: 'policetr') OU null para roupa normal"
            }
        },
        "presets": cj_outfit_presets_json(),
        "complete_wardrobe_index": compact_catalog
    })
}

/// Resolves `cjOutfitPreset` and shorthand string values inside `cjOutfit` (e.g. `{ torso: "suit1blk" }` -> `{ torso: { dff: "suit1", txd: "suit1blk" } }`)
/// using the live `data/shopping.dat` catalog.
fn normalize_actor_cj_outfit(
    session: &EngineSession,
    obj: &mut serde_json::Map<String, Value>,
    is_partial_patch: bool,
) {
    let is_cj = obj
        .get("modelName")
        .and_then(|v| v.as_str())
        .map(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "cj" | "player" | "carl"))
        .unwrap_or(false)
        || obj.contains_key("cjOutfit")
        || obj.contains_key("cjOutfitPreset");

    if !is_cj {
        return;
    }

    if !is_partial_patch {
        obj.entry("txdName").or_insert(json!("player_torso"));
    }

    // 1. Expand `cjOutfitPreset` if provided
    let presets = cj_outfit_presets_json();
    if let Some(preset_key) = obj
        .get("cjOutfitPreset")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
    {
        if let Some(preset_outfit) = presets
            .get(&preset_key)
            .and_then(|p| p.get("outfit"))
            .and_then(|o| o.as_object())
        {
            let mut merged = preset_outfit.clone();
            if let Some(explicit) = obj.get("cjOutfit").and_then(|v| v.as_object()) {
                for (k, v) in explicit {
                    merged.insert(k.clone(), v.clone());
                }
            }
            obj.insert("cjOutfit".into(), Value::Object(merged));
        }
    }

    // 2. If full scene spawn for CJ without any cjOutfit, apply classic_grove default
    if !is_partial_patch && !obj.contains_key("cjOutfit") {
        if let Some(def_outfit) = presets.get("classic_grove").and_then(|p| p.get("outfit")) {
            obj.insert("cjOutfit".into(), def_outfit.clone());
        }
        return;
    }

    // 3. Resolve shorthand strings inside `cjOutfit` (e.g. `torso: "hoodyAgreen"`) against shopping.dat
    let Some(outfit_map) = obj.get_mut("cjOutfit").and_then(|v| v.as_object_mut()) else {
        return;
    };

    let needs_lookup = outfit_map.values().any(|v| v.is_string());
    let mut name_to_dff: std::collections::HashMap<String, (String, String)> =
        std::collections::HashMap::new();

    if needs_lookup {
        if let Some(root) = session.gta_root.as_deref() {
            if let Ok((shop_file, _, _)) =
                load_shopping_dat(root, true, session.effective_mod_folder(None))
            {
                for it in shop_file.prices {
                    let dff = it.model_name.unwrap_or_else(|| it.name.clone());
                    name_to_dff.insert(it.name.to_ascii_lowercase(), (dff, it.name));
                }
            }
        }
        // Always include bare base CJ defaults in lookup table
        name_to_dff.insert("player_torso".into(), ("torso".into(), "player_torso".into()));
        name_to_dff.insert("torso".into(), ("torso".into(), "player_torso".into()));
        name_to_dff.insert("player_face".into(), ("head".into(), "player_face".into()));
        name_to_dff.insert("head".into(), ("head".into(), "player_face".into()));
        name_to_dff.insert("player_legs".into(), ("legs".into(), "player_legs".into()));
        name_to_dff.insert("legs".into(), ("legs".into(), "player_legs".into()));
        name_to_dff.insert("feet".into(), ("feet".into(), "feet".into()));
    }

    for (_slot, val) in outfit_map.iter_mut() {
        if let Some(raw_str) = val.as_str() {
            let trimmed = raw_str.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") || trimmed.eq_ignore_ascii_case("null") {
                *val = Value::Null;
            } else if let Some((dff, txd)) = name_to_dff.get(&trimmed.to_ascii_lowercase()) {
                *val = json!({ "dff": dff, "txd": txd });
            } else {
                *val = json!({ "dff": trimmed, "txd": trimmed });
            }
        }
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.len() % 4 != 0 {
        return Err("Base64 inválido.".into());
    }
    let val = |c: u8| -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("Caractere Base64 inválido.".into()),
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}
