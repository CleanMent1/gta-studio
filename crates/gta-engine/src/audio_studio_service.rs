//! Complete GTA San Andreas Audio Encyclopedia, Extraction & Director Sound Design Service (`gta-engine` / `gta-mcp`).
//!
//! Gives AI agents TOTAL knowledge of the game's real audio archives (`audio/SFX/*` and `audio/streams/*`)
//! and full multitrack cinematic audio mixing into Modo Diretor `.mp4` / `.webm` videos:
//! - Semantic PT-BR/EN search across ALL SFX banks (`GENRL`, `FEET`, `PAIN_A`, `SCRIPT`, `SPC_*`)
//!   and ALL Streams (`AMBIENCE`, `BEATS`, `CUTSCENE`, `AA`, `ADVERTS`, and all 11 official radios)
//! - Curated encyclopedia of 55+ Director Sound Design cues (sirens, engines, guns, explosions,
//!   footsteps by surface, rain/thunder, fire, beach/club/casino ambience, police radio, UI, melee)
//! - Automatic vehicle-model -> GENRL engine bank lookup (cars, bikes, helicopters, planes, boats)
//! - Binary inspection of any SFX bank (duration, sample rate, loopable flag, descriptions)
//! - Extraction of any game SFX sound to `.wav` or Stream track to `.ogg`
//! - Intelligent scene Sound Design planner (`audio_suggest_for_scene`)
//! - Multitrack FFmpeg audio mixer (`director_mix_audio`) combining real GTA SA SFX/Streams + external files
//!   with timeline `start_time`, `duration`, `loop`, `volume`, `fade_in`, `fade_out`, `trim_start`, `speed`!

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use gta_formats::audio::{
    encode_wav_pcm16_mono, extract_stream_track_ogg, find_ffmpeg_exe, parse_lookup_table,
    parse_pak_files, parse_strm_paks, read_sfx_bank_header, read_sfx_sound_pcm, LookupEntry,
    DEFAULT_SFX_PAKS, DEFAULT_STREAM_PAKS,
};
use gta_formats::audio_metadata::{
    sfx_archive_description, sfx_bank_description, sfx_sound_description,
    stream_archive_description, stream_metadata, stream_track_description,
};
use gta_formats::peds_ide::ped_voice_catalog;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::workspace::EngineSession;

// =========================================================================
// 1. CURATED DIRECTOR SOUND DESIGN CUES (55+ CANONICAL GTA SA SOUNDS)
// =========================================================================

#[derive(Debug, Clone, Serialize)]
pub struct DirectorSoundCue {
    pub id: &'static str,
    pub category: &'static str,
    pub label_pt: &'static str,
    pub aliases: &'static str,
    /// `"sfx"` or `"stream"`
    pub source_kind: &'static str,
    pub archive: &'static str,
    /// 1-based bank (for SFX) or 1-based track (for Stream)
    pub bank_or_track: u32,
    /// 1-based sound index inside bank (for SFX; `None` means browse bank sounds with `gta_audio_inspect_bank`)
    pub sound: Option<u32>,
    pub loop_recommended: bool,
    pub recommended_volume: f32,
    pub when_to_use: &'static str,
}

pub const DIRECTOR_SOUND_CUES: &[DirectorSoundCue] = &[
    // --- EMERGÊNCIA, POLÍCIA & BUZINAS ---
    DirectorSoundCue {
        id: "police_siren_main",
        category: "emergency_siren",
        label_pt: "Sirene Principal (Polícia / Ambulância / Bombeiros)",
        aliases: "sirene policia viatura perseguicao ambulancia bombeiro copcar giroflex emergencia",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 68,
        sound: Some(11),
        loop_recommended: true,
        recommended_volume: 0.72,
        when_to_use: "Perseguições policiais, chegada de viaturas, cenas com giroflex ou carros de emergência.",
    },
    DirectorSoundCue {
        id: "police_siren_horn",
        category: "emergency_siren",
        label_pt: "Sirene Alternativa / Buzina de Emergência (Airhorn)",
        aliases: "sirene alternativa buzina policia alerta emergencia horn",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 68,
        sound: Some(12),
        loop_recommended: false,
        recommended_volume: 0.80,
        when_to_use: "Toque curto de alerta ao cruzar cruzamento, bloquear fuga ou anunciar chegada da polícia.",
    },
    DirectorSoundCue {
        id: "police_radio_static",
        category: "emergency_siren",
        label_pt: "Estática / Clique de Rádio Policial",
        aliases: "radio policia estatica walkie talkie comunicacao despacho cop",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(11),
        loop_recommended: false,
        recommended_volume: 0.65,
        when_to_use: "Logo antes ou depois de uma fala de policial pelo rádio ou corte para a delegacia.",
    },
    DirectorSoundCue {
        id: "police_scanner_dispatch",
        category: "emergency_siren",
        label_pt: "Rádio Scanner da Polícia (Despachos 10-codes)",
        aliases: "scanner policia despacho central 10-4 perseguicao radio cop",
        source_kind: "stream",
        archive: "AA",
        bank_or_track: 1,
        sound: None,
        loop_recommended: false,
        recommended_volume: 0.55,
        when_to_use: "Fundo de rádio policial durante perseguição ou dentro da viatura/delegacia.",
    },
    DirectorSoundCue {
        id: "car_horn_1",
        category: "vehicle_fx",
        label_pt: "Buzina de Carro Padrão",
        aliases: "buzina carro transito trafego horn alerta",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 68,
        sound: Some(1),
        loop_recommended: false,
        recommended_volume: 0.78,
        when_to_use: "Trânsito, motorista chamando alguém na rua ou fechada no trânsito.",
    },
    DirectorSoundCue {
        id: "truck_horn",
        category: "vehicle_fx",
        label_pt: "Buzina Grave de Caminhão / Ônibus",
        aliases: "buzina caminhao onibus carreta truck bus horn",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 68,
        sound: Some(4),
        loop_recommended: false,
        recommended_volume: 0.82,
        when_to_use: "Caminhões em rodovias, comboios pesados ou susto ao cruzar a pista.",
    },
    // --- ARMAS, TIROS, RECARGAS & EXPLOSÕES ---
    DirectorSoundCue {
        id: "gun_pistol_9mm",
        category: "weapons_gunfire",
        label_pt: "Tiro de Pistola 9mm (Colt 45)",
        aliases: "tiro pistola 9mm colt45 arma disparo gun shot",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(7),
        loop_recommended: false,
        recommended_volume: 0.95,
        when_to_use: "Disparo de pistola 9mm sincronizado com o efeito `gunflash` e animação de tiro.",
    },
    DirectorSoundCue {
        id: "gun_silenced_pistol",
        category: "weapons_gunfire",
        label_pt: "Tiro de Pistola Silenciada",
        aliases: "tiro silenciada silenced stealth espionagem disparo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(25),
        loop_recommended: false,
        recommended_volume: 0.85,
        when_to_use: "Cenas furtivas/stealth, invasões noturnas ou missões secretas.",
    },
    DirectorSoundCue {
        id: "gun_desert_eagle",
        category: "weapons_gunfire",
        label_pt: "Tiro de Desert Eagle (Calibre Pesado)",
        aliases: "tiro desert eagle deagle pistola pesada disparo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(27),
        loop_recommended: false,
        recommended_volume: 1.0,
        when_to_use: "Disparo dramático de alto impacto em confrontos e duelos.",
    },
    DirectorSoundCue {
        id: "gun_uzi_tec9",
        category: "weapons_gunfire",
        label_pt: "Tiro de Uzi / Tec-9 (Drive-By)",
        aliases: "tiro uzi tec9 micro smg drive by rajada gangue ballas grove",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(1),
        loop_recommended: false,
        recommended_volume: 0.92,
        when_to_use: "Rajadas rápidas de drive-by ou guerra de gangues (repita em intervalos de 0.10–0.14s).",
    },
    DirectorSoundCue {
        id: "gun_mp5",
        category: "weapons_gunfire",
        label_pt: "Tiro de MP5 (Submetralhadora Tática)",
        aliases: "tiro mp5 smg swat tatico disparo rajada",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(18),
        loop_recommended: false,
        recommended_volume: 0.92,
        when_to_use: "Operações da SWAT, assaltos a cassino ou tiroteios táticos.",
    },
    DirectorSoundCue {
        id: "gun_ak47_m4",
        category: "weapons_gunfire",
        label_pt: "Tiro de Fuzil AK-47 / M4",
        aliases: "tiro ak47 ak-47 m4 fuzil rifle rajada guerra disparo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(4),
        loop_recommended: false,
        recommended_volume: 0.98,
        when_to_use: "Confrontos pesados de fuzil sincronizados com o efeito `gunflash`.",
    },
    DirectorSoundCue {
        id: "gun_shotgun",
        category: "weapons_gunfire",
        label_pt: "Tiro de Escopeta / Shotgun",
        aliases: "tiro escopeta shotgun 12 disparo pesado",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(22),
        loop_recommended: false,
        recommended_volume: 1.0,
        when_to_use: "Disparo de escopeta seguido de `gun_shotgun_pump` ~0.35s depois.",
    },
    DirectorSoundCue {
        id: "gun_shotgun_pump",
        category: "weapons_gunfire",
        label_pt: "Engatilhar Escopeta (Shotgun Pump)",
        aliases: "pump escopeta shotgun engatilhar recarga intimidacao",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(73),
        loop_recommended: false,
        recommended_volume: 0.85,
        when_to_use: "Momento de tensão antes de um confronto ou logo após disparo de escopeta.",
    },
    DirectorSoundCue {
        id: "gun_minigun_fire",
        category: "weapons_gunfire",
        label_pt: "Disparo de Minigun",
        aliases: "minigun metralhadora giratoria disparo pesado",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(12),
        loop_recommended: true,
        recommended_volume: 0.95,
        when_to_use: "Rajada contínua de Minigun ou helicóptero Hunter.",
    },
    DirectorSoundCue {
        id: "gun_rpg_launch",
        category: "weapons_gunfire",
        label_pt: "Lançamento de Foguete / RPG (Bazuca)",
        aliases: "rpg bazuca foguete missil lancamento rocket",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(69),
        loop_recommended: false,
        recommended_volume: 1.0,
        when_to_use: "Disparo de RPG/Bazuca seguido de `explosion_heavy` após o tempo de voo.",
    },
    DirectorSoundCue {
        id: "gun_reload_cock",
        category: "weapons_gunfire",
        label_pt: "Recarga / Ferrolho de Arma (Slide/Clip)",
        aliases: "recarga arma pente carregador ferrolho reload clique",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(32),
        loop_recommended: false,
        recommended_volume: 0.80,
        when_to_use: "Preparação antes de ação, troca de pente ou close-up na arma.",
    },
    DirectorSoundCue {
        id: "gun_distant_echo",
        category: "weapons_gunfire",
        label_pt: "Eco de Tiro Distante",
        aliases: "eco tiro distante cidade tiroteio longe",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(9),
        loop_recommended: false,
        recommended_volume: 0.55,
        when_to_use: "Ambientação de guerra de gangues em Los Santos ou eco após tiro em plano aberto.",
    },
    DirectorSoundCue {
        id: "bullet_ricochet",
        category: "weapons_gunfire",
        label_pt: "Impacto de Bala / Ricochete / Cápsula",
        aliases: "bala ricochete impacto capsula metal tiro parede",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 21,
        sound: Some(1),
        loop_recommended: false,
        recommended_volume: 0.78,
        when_to_use: "Balas batendo em carros, paredes ou chão durante tiroteios (bancos 21..25).",
    },
    DirectorSoundCue {
        id: "explosion_heavy",
        category: "explosion_fire",
        label_pt: "Explosão Pesada (Carro / Bomba / Foguete)",
        aliases: "explosao bomba carro explodindo detonacao boom c4",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(6),
        loop_recommended: false,
        recommended_volume: 1.0,
        when_to_use: "Sincronize no instante exato (`effectStartTime`) do VFX `explosion`!",
    },
    DirectorSoundCue {
        id: "explosion_distant",
        category: "explosion_fire",
        label_pt: "Explosão Distante",
        aliases: "explosao longe distante estrondo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(3),
        loop_recommended: false,
        recommended_volume: 0.75,
        when_to_use: "Explosões ao fundo, planos aéreos ou cena de guerra distante.",
    },
    DirectorSoundCue {
        id: "fire_loop",
        category: "explosion_fire",
        label_pt: "Fogo Contínuo / Fogueira / Incêndio",
        aliases: "fogo fogueira chamas incendio queimando fire campfire",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 46,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.45,
        when_to_use: "Fogueira na praia, carro em chamas ou incêndio sincronizado com VFX `fire`.",
    },
    // --- COMBATE CORPO A CORPO & AÇÕES ---
    DirectorSoundCue {
        id: "melee_punch",
        category: "melee_action",
        label_pt: "Soco / Chute — Impacto no Corpo",
        aliases: "soco chute briga porrada luta impacto punch kick",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(37),
        loop_recommended: false,
        recommended_volume: 0.90,
        when_to_use: "Brigas de rua, treino na academia ou cenas de luta.",
    },
    DirectorSoundCue {
        id: "melee_bat_hit",
        category: "melee_action",
        label_pt: "Impacto de Taco / Arma Branca",
        aliases: "taco beisebol cassetete arma branca pancada bat",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(40),
        loop_recommended: false,
        recommended_volume: 0.90,
        when_to_use: "Golpe com taco de beisebol, pá ou cassetete policial.",
    },
    DirectorSoundCue {
        id: "melee_knife_slash",
        category: "melee_action",
        label_pt: "Faca / Katana — Corte no Ar",
        aliases: "faca katana espada corte golpe slash",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(82),
        loop_recommended: false,
        recommended_volume: 0.85,
        when_to_use: "Ataque com faca ou katana.",
    },
    DirectorSoundCue {
        id: "spray_can",
        category: "melee_action",
        label_pt: "Lata de Spray / Pichação (Grafite)",
        aliases: "spray pichacao grafite tag muro tinta",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(29),
        loop_recommended: true,
        recommended_volume: 0.70,
        when_to_use: "CJ pichando tag da Grove Street em muros.",
    },
    DirectorSoundCue {
        id: "camera_shutter",
        category: "melee_action",
        label_pt: "Clique de Câmera Fotográfica",
        aliases: "camera foto clique flash paparazzi",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 137,
        sound: Some(46),
        loop_recommended: false,
        recommended_volume: 0.80,
        when_to_use: "Cena de fotografia, paparazzi ou transição de flash.",
    },
    // --- MOTORES DE VEÍCULOS, PORTAS & AERONAVES ---
    DirectorSoundCue {
        id: "engine_supercar",
        category: "vehicle_engine",
        label_pt: "Motor Superesportivo (Infernus / Buffalo / Hotring)",
        aliases: "motor carro esportivo supercarro infernus buffalo corrida roncando aceleracao",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 32,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.62,
        when_to_use: "Aceleração e corrida com superesportivos (use Bank 31 para marcha lenta / desaceleração).",
    },
    DirectorSoundCue {
        id: "engine_exotic_supercar",
        category: "vehicle_engine",
        label_pt: "Motor Superesportivo V8/V12 (Banshee / Cheetah / Turismo / Comet)",
        aliases: "motor banshee cheetah turismo comet supergt esportivo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 97,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.62,
        when_to_use: "Carros de luxo/corrida em alta velocidade (Bank 96 = marcha lenta).",
    },
    DirectorSoundCue {
        id: "engine_tuner_jdm",
        category: "vehicle_engine",
        label_pt: "Motor Tuner / JDM (Elegy / ZR-350 / Uranus / Euros)",
        aliases: "motor elegy zr350 uranus euros drift tuner jdm corrida",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 2,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.60,
        when_to_use: "Cenas de drift, racha de rua ou tuners em San Fierro (Bank 1 = marcha lenta).",
    },
    DirectorSoundCue {
        id: "engine_muscle_lowrider",
        category: "vehicle_engine",
        label_pt: "Motor Muscle / Lowrider (Savanna / Sabre / Blade / Voodoo)",
        aliases: "motor muscle lowrider savanna blade sabre voodoo cesar gangue v8",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 40,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.60,
        when_to_use: "Lowriders da Grove/Aztecas e muscle cars clássicos (Bank 39 = marcha lenta).",
    },
    DirectorSoundCue {
        id: "engine_sedan_police",
        category: "vehicle_engine",
        label_pt: "Motor Sedan / Viatura Policial (Police Car / Premier / Taxi / Sentinel)",
        aliases: "motor viatura policia copcar sedan taxi premier sentinel",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 81,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.55,
        when_to_use: "Viaturas policiais, táxis e carros urbanos comuns (Bank 80 = marcha lenta).",
    },
    DirectorSoundCue {
        id: "engine_classic_greenwood",
        category: "vehicle_engine",
        label_pt: "Motor Clássico / Greenwood do Sweet",
        aliases: "motor greenwood sweet bobcat tampa virgo classico sedan",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 89,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.55,
        when_to_use: "Greenwood do Sweet e carros clássicos dos anos 80/90 (Bank 88 = marcha lenta).",
    },
    DirectorSoundCue {
        id: "engine_sport_bike",
        category: "vehicle_engine",
        label_pt: "Motor Moto Superesportiva (NRG-500 / PCJ-600 / BF-400)",
        aliases: "motor moto nrg500 pcj600 bf400 motocicleta corrida",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 119,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.62,
        when_to_use: "Perseguições e acrobacias de moto esportiva (Bank 118 = desaceleração).",
    },
    DirectorSoundCue {
        id: "engine_dirt_bike",
        category: "vehicle_engine",
        label_pt: "Motor Moto Cross / Trilha (Sanchez / Quad)",
        aliases: "motor sanchez quad trilha motocross offroad campo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 42,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.60,
        when_to_use: "Trilhas no Mount Chiliad, deserto ou perseguição no campo.",
    },
    DirectorSoundCue {
        id: "engine_heavy_truck",
        category: "vehicle_engine",
        label_pt: "Motor Caminhão Pesado / Blindado (SWAT / Barracks / Enforcer / Rhino)",
        aliases: "motor caminhao blindado swat tanque barracks enforcer diesel",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 75,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.62,
        when_to_use: "Caminhões pesados, comboios militares ou furgões da SWAT.",
    },
    DirectorSoundCue {
        id: "engine_helicopter_light",
        category: "vehicle_engine",
        label_pt: "Helicóptero Leve / Polícia (Maverick / Police Maverick)",
        aliases: "helicoptero maverick helice rotor policia aereo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 79,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.68,
        when_to_use: "Helicóptero sobrevoando cena, perseguição policial aérea ou pouso em heliporto.",
    },
    DirectorSoundCue {
        id: "engine_helicopter_heavy",
        category: "vehicle_engine",
        label_pt: "Helicóptero Militar Pesado (Hunter / Cargobob / Leviathan)",
        aliases: "helicoptero militar hunter cargobob leviathan exercito",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 6,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.72,
        when_to_use: "Ataques militares, Area 69 ou resgate pesado.",
    },
    DirectorSoundCue {
        id: "engine_airplane_prop",
        category: "vehicle_engine",
        label_pt: "Avião a Hélice (Rustler / Stuntplane / Dodo)",
        aliases: "aviao helice rustler stuntplane dodo voo aeroporto",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 47,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.62,
        when_to_use: "Decolagem, voo rasante ou acrobacias aéreas.",
    },
    DirectorSoundCue {
        id: "engine_boat",
        category: "vehicle_engine",
        label_pt: "Motor de Lancha / Barco (Speeder / Jetmax / Squalo)",
        aliases: "barco lancha motor mar agua speeder jetmax pier",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 16,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.58,
        when_to_use: "Perseguição marítima ou passeio de lancha perto do píer.",
    },
    DirectorSoundCue {
        id: "vehicle_hydraulics_door",
        category: "vehicle_fx",
        label_pt: "Suspensão Hidráulica & Portas de Veículo",
        aliases: "hidraulica lowrider porta carro abrir fechar tranca",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 132,
        sound: Some(1),
        loop_recommended: false,
        recommended_volume: 0.75,
        when_to_use: "Lowriders pulando ou personagens entrando/saindo de carros.",
    },
    DirectorSoundCue {
        id: "garage_door",
        category: "vehicle_fx",
        label_pt: "Porta de Garagem / Portão Mecânico",
        aliases: "garagem porta portao abrir fechar mecanismo",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 45,
        sound: Some(1),
        loop_recommended: false,
        recommended_volume: 0.75,
        when_to_use: "Abertura de garagem da casa do CJ ou oficina de Doherty.",
    },
    // --- PASSOS POR SUPERFÍCIE (FEET) ---
    DirectorSoundCue {
        id: "footsteps_concrete",
        category: "footsteps",
        label_pt: "Passos em Concreto / Asfalto / Calçada",
        aliases: "passos andando correndo asfalto concreto calcada rua feet",
        source_kind: "sfx",
        archive: "FEET",
        bank_or_track: 1,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.45,
        when_to_use: "Personagens caminhando/correndo em ruas, calçadas ou telhados.",
    },
    DirectorSoundCue {
        id: "footsteps_sand_grass",
        category: "footsteps",
        label_pt: "Passos em Areia de Praia / Grama / Terra",
        aliases: "passos areia praia grama terra parque campo feet",
        source_kind: "sfx",
        archive: "FEET",
        bank_or_track: 2,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.45,
        when_to_use: "Caminhada na areia de Santa Maria Beach, parques (Glen Park) ou interior.",
    },
    DirectorSoundCue {
        id: "footsteps_wood_pier",
        category: "footsteps",
        label_pt: "Passos em Madeira / Píer / Metal",
        aliases: "passos madeira pier cais metal deck feet",
        source_kind: "sfx",
        archive: "FEET",
        bank_or_track: 3,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.48,
        when_to_use: "Caminhada sobre o Píer de Santa Maria, Pier 69 ou estruturas metálicas.",
    },
    DirectorSoundCue {
        id: "footsteps_water_splash",
        category: "footsteps",
        label_pt: "Passos e Respingos na Água",
        aliases: "passos agua respingo mar praia piscina feet splash",
        source_kind: "sfx",
        archive: "FEET",
        bank_or_track: 4,
        sound: Some(1),
        loop_recommended: false,
        recommended_volume: 0.55,
        when_to_use: "Personagem entrando na água rasa na beira da praia ou poças.",
    },
    // --- CLIMA, NATUREZA & AMBIENTES ---
    DirectorSoundCue {
        id: "weather_rain_thunder",
        category: "weather_ambience",
        label_pt: "Chuva Forte, Trovões e Tempestade",
        aliases: "chuva trovao tempestade relampago clima noite rain thunder",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 99,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.50,
        when_to_use: "Cenas dramáticas noturnas ou climáticas com tempo chuvoso (`weatherId` tempestade).",
    },
    DirectorSoundCue {
        id: "water_ocean_deep",
        category: "weather_ambience",
        label_pt: "Água / Mar / Natação",
        aliases: "agua mar oceano ondas praia natacao mergulho",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 122,
        sound: Some(1),
        loop_recommended: true,
        recommended_volume: 0.40,
        when_to_use: "Fundo sutil de água/mar em cenas costeiras, praias e píeres.",
    },
    DirectorSoundCue {
        id: "ambience_beach_party",
        category: "music_ambience",
        label_pt: "Ambiente: Festa na Praia (Life's a Beach)",
        aliases: "praia festa musica santa maria beach party",
        source_kind: "stream",
        archive: "AMBIENCE",
        bank_or_track: 6,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.30,
        when_to_use: "Festa na areia em Santa Maria Beach / Verona Beach (abaixe o volume para 0.25–0.35 sob diálogos).",
    },
    DirectorSoundCue {
        id: "ambience_dance_club",
        category: "music_ambience",
        label_pt: "Ambiente: Boate / Balada (Alhambra Club)",
        aliases: "boate balada alhambra festa danca musica eletronica club",
        source_kind: "stream",
        archive: "AMBIENCE",
        bank_or_track: 13,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.35,
        when_to_use: "Cenas de festa noturna, boate Alhambra ou personagens dançando.",
    },
    DirectorSoundCue {
        id: "ambience_casino_vegas",
        category: "music_ambience",
        label_pt: "Ambiente: Cassino de Las Venturas",
        aliases: "cassino las venturas strip four dragons caligula musica funk",
        source_kind: "stream",
        archive: "AMBIENCE",
        bank_or_track: 12,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.32,
        when_to_use: "Cenas em Las Venturas, Four Dragons ou Caligula's Palace.",
    },
    DirectorSoundCue {
        id: "ambience_fast_food",
        category: "music_ambience",
        label_pt: "Ambiente: Restaurante Fast-Food (Cluckin' Bell / Burger Shot)",
        aliases: "restaurante fast food cluckin bell burger shot pizzaria ambiente",
        source_kind: "stream",
        archive: "AMBIENCE",
        bank_or_track: 18,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.35,
        when_to_use: "Cenas em lanchonetes, pizzaria de Idlewood ou drive-thru do Big Smoke.",
    },
    DirectorSoundCue {
        id: "ambience_lowrider_hood",
        category: "music_ambience",
        label_pt: "Ambiente: Festa Lowrider / Hip-Hop de Rua (Grove Street)",
        aliases: "lowrider festa rua hip hop grove street rap ice cube",
        source_kind: "stream",
        archive: "AMBIENCE",
        bank_or_track: 28,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.30,
        when_to_use: "Encontro de carros lowrider, churrasco na Grove Street ou clima West Coast.",
    },
    DirectorSoundCue {
        id: "ambience_area69_military",
        category: "music_ambience",
        label_pt: "Ambiente: Base Militar / Area 69 (Zumbido Tenso)",
        aliases: "area 69 base militar tensao suspense laboratorio bunker",
        source_kind: "stream",
        archive: "AMBIENCE",
        bank_or_track: 4,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.42,
        when_to_use: "Suspense noturno na Area 69, bunker ou invasão secreta.",
    },
    // --- RÁDIOS, UI & DOR ---
    DirectorSoundCue {
        id: "radio_los_santos_track1",
        category: "radio_music",
        label_pt: "Radio Los Santos (West Coast Hip-Hop — Trilha Clássica)",
        aliases: "radio los santos hip hop rap west coast musica carro grove",
        source_kind: "stream",
        archive: "MH",
        bank_or_track: 1,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.28,
        when_to_use: "Trilha sonora de fundo para cenas em Los Santos ou som vindo do rádio de carros (explore faixas com `gta_audio_list_streams(stream='MH')`).",
    },
    DirectorSoundCue {
        id: "radio_kdst_track1",
        category: "radio_music",
        label_pt: "K-DST (Classic Rock — Estrada / Deserto / Praia)",
        aliases: "k-dst kdst rock estrada deserto viagem praia musica",
        source_kind: "stream",
        archive: "CR",
        bank_or_track: 1,
        sound: None,
        loop_recommended: true,
        recommended_volume: 0.28,
        when_to_use: "Road trips no deserto, pôr do sol na praia ou voos panorâmicos (explore com `gta_audio_list_streams(stream='CR')`).",
    },
    DirectorSoundCue {
        id: "ui_menu_confirm",
        category: "ui_fx",
        label_pt: "Som Clássico de Interface GTA SA (Confirmar / Missão)",
        aliases: "menu interface ui clique selecionar confirmacao gta",
        source_kind: "sfx",
        archive: "GENRL",
        bank_or_track: 54,
        sound: Some(1),
        loop_recommended: false,
        recommended_volume: 0.65,
        when_to_use: "Transições estilizadas de tela, abertura ou aparição de título na tela.",
    },
];

// =========================================================================
// 2. VEHICLE MODEL -> EXACT GENRL ENGINE BANK MAPPER
// =========================================================================

pub fn vehicle_engine_banks(model_name: &str) -> Option<(u32, u32, &'static str)> {
    // Returns (idle_decel_bank, accel_bank, group_label) in GENRL
    match model_name.trim().to_ascii_lowercase().as_str() {
        "infernus" | "buffalo" | "hotring" | "hotrina" | "hotrinb" | "alpha" => {
            Some((31, 32, "Esportivo de Alta Performance"))
        }
        "banshee" | "cheetah" | "comet" | "supergt" | "turismo" => {
            Some((96, 97, "Superesportivo"))
        }
        "elegy" | "euros" | "uranus" | "zr350" | "bravura" | "merit" | "mesa" | "primo"
        | "cadrona" | "nebula" | "previon" | "solair" => Some((1, 2, "Tuner / Esportivo JDM")),
        "blista" | "blistac" | "club" | "jester" | "flash" | "stratum" | "feltzer" | "tahoma"
        | "majestic" | "sultan" => Some((86, 87, "Hatchback / Esportivo Compacto")),
        "savanna" | "blade" | "buccaneer" | "clover" | "sabre" | "stallion" | "voodoo" => {
            Some((39, 40, "Muscle Car / Lowrider de Gangue"))
        }
        "broadway" | "hermes" | "remington" => Some((28, 29, "Lowrider Clássico")),
        "bullet" | "glendale" | "oceanic" | "tornado" => Some((10, 11, "Clássico / Esportivo")),
        "phoenix" | "windsor" => Some((94, 95, "Coupé Esportivo")),
        "hotknife" | "hustler" | "bfinject" | "slamvan" => Some((69, 70, "Hotrod / Custom")),
        "copcarla" | "copcarsf" | "copcarvg" | "copcarru" | "admiral" | "sentinel" | "taxi"
        | "premier" | "elegant" | "emperor" => Some((80, 81, "Viatura Policial / Sedan Padrão")),
        "greenwoo" | "greenwood" | "bobcat" | "manana" | "moonbeam" | "peren" | "regina"
        | "romero" | "sadler" | "tampa" | "virgo" | "washing" => {
            Some((88, 89, "Sedan / Perua Clássica"))
        }
        "yosemite" | "cabbie" | "fortune" | "intruder" | "picador" | "sunrise" | "vincent"
        | "willard" => Some((19, 20, "Utilitário / Picape / Sedan")),
        "fbiranch" | "huntley" | "landstal" | "patriot" | "rancher" | "rnchlure" | "sandking" => {
            Some((92, 93, "SUV / 4x4 Militar"))
        }
        "ambulan" | "mule" | "burrito" | "pony" | "securica" | "towtruck" | "utility" => {
            Some((130, 131, "Van / Ambulância / Utilitário"))
        }
        "boxville" | "camper" | "hotdog" | "rumpo" | "yankee" => Some((135, 136, "Furgão / Camper")),
        "enforcer" | "fbitruck" | "swatvan" | "barracks" | "trash" | "flatbed" | "dune" => {
            Some((74, 75, "Caminhão Pesado / Blindado"))
        }
        "firetruck" | "firela" | "rhino" | "packer" | "tanker" | "benson" | "cement" | "dumper"
        | "linerun" | "rdtrain" => Some((77, 78, "Caminhão Comercial / Bombeiro / Tanque")),
        "bus" | "coach" | "dft30" => Some((26, 27, "Ônibus / Caminhão Pesado")),
        "monster" | "monstera" | "monsterb" | "bloodra" => Some((64, 65, "Monster Truck")),
        "nrg500" | "pcj600" | "bf400" => Some((118, 119, "Moto Superesportiva")),
        "fcr900" | "bandito" => Some((108, 109, "Moto Esportiva / Buggy")),
        "sanchez" | "quad" => Some((41, 42, "Moto Cross / Quadriciclo")),
        "copbike" | "wayfarer" => Some((34, 35, "Moto Policial / Touring")),
        "freeway" => Some((133, 134, "Moto Cruiser Pesada")),
        "faggio" | "pizzaboy" => Some((112, 113, "Scooter / Moto de Entrega")),
        "bmx" | "bike" | "mtbike" => Some((12, 13, "Bicicleta")),
        "maverick" | "polmav" | "vcnmav" => Some((79, 79, "Helicóptero Leve / Polícia")),
        "hunter" | "cargobob" | "leviathn" | "raindanc" => Some((6, 7, "Helicóptero Pesado")),
        "sparrow" | "seaspar" => Some((98, 98, "Helicóptero Ultra-Leve")),
        "rustler" | "stunt" => Some((47, 48, "Avião a Hélice")),
        "dodo" | "cropdust" | "skimmer" => Some((114, 114, "Avião Monomotor")),
        "beagle" | "nevada" => Some((128, 129, "Avião Bimotor")),
        "hydra" | "shamal" | "at400" | "androm" => Some((3, 3, "Jato / Avião a Reação")),
        "speeder" | "jetmax" | "squalo" | "tropic" | "predator" | "dinghy" | "marquis"
        | "reefer" | "coastg" | "launch" => Some((15, 16, "Barco / Lancha")),
        "freight" | "streak" => Some((125, 126, "Trem")),
        "tram" => Some((127, 127, "Bonde de San Fierro")),
        _ => None,
    }
}

// =========================================================================
// 3. FILE RESOLUTION HELPERS (CASE-INSENSITIVE AUDIO SUBPATHS)
// =========================================================================

fn resolve_audio_subpath(gta_root: &Path, parts: &[&str]) -> Option<PathBuf> {
    let mut cur = gta_root.to_path_buf();
    for seg in parts {
        let direct = cur.join(seg);
        if direct.exists() {
            cur = direct;
            continue;
        }
        let mut matched = None;
        if let Ok(rd) = fs::read_dir(&cur) {
            for entry in rd.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.eq_ignore_ascii_case(seg) {
                        matched = Some(entry.path());
                        break;
                    }
                }
            }
        }
        cur = matched?;
    }
    Some(cur)
}

fn load_sfx_lookup(gta_root: &Path) -> Result<(Vec<String>, Vec<LookupEntry>), String> {
    let bank_lkup_path = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "BankLkup.dat"])
        .ok_or_else(|| "audio/CONFIG/BankLkup.dat não encontrado.".to_string())?;
    let pak_files_path = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "PakFiles.dat"]);
    let pak_names = pak_files_path
        .and_then(|p| fs::read(p).ok())
        .map(|b| parse_pak_files(&b))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_SFX_PAKS.iter().map(|s| (*s).to_string()).collect());
    let lkup_bytes = fs::read(&bank_lkup_path)
        .map_err(|e| format!("Falha ao ler BankLkup.dat: {e}"))?;
    let lkup = parse_lookup_table(&lkup_bytes);
    Ok((pak_names, lkup))
}

fn load_stream_lookup(gta_root: &Path) -> Result<(Vec<String>, Vec<LookupEntry>), String> {
    let trak_lkup_path = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "TrakLkup.dat"])
        .ok_or_else(|| "audio/CONFIG/TrakLkup.dat não encontrado.".to_string())?;
    let strm_paks_path = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "StrmPaks.dat"]);
    let strm_names = strm_paks_path
        .and_then(|p| fs::read(p).ok())
        .map(|b| parse_strm_paks(&b))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_STREAM_PAKS.iter().map(|s| (*s).to_string()).collect());
    let lkup_bytes = fs::read(&trak_lkup_path)
        .map_err(|e| format!("Falha ao ler TrakLkup.dat: {e}"))?;
    let lkup = parse_lookup_table(&lkup_bytes);
    Ok((strm_names, lkup))
}

fn resolve_sfx_bank(
    gta_root: &Path,
    archive_name: &str,
    bank_1based: u32,
) -> Result<(PathBuf, LookupEntry), String> {
    let (pak_names, lkup) = load_sfx_lookup(gta_root)?;
    let pak_idx = pak_names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(archive_name))
        .ok_or_else(|| format!("Arquivo SFX '{archive_name}' não encontrado em PakFiles.dat."))?
        as u8;
    let mut banks: Vec<LookupEntry> = lkup.into_iter().filter(|e| e.pak_index == pak_idx).collect();
    banks.sort_by_key(|e| e.offset);
    let idx = bank_1based
        .checked_sub(1)
        .ok_or_else(|| "Índice de banco deve ser >= 1 (1-based).".to_string())? as usize;
    let entry = banks
        .get(idx)
        .cloned()
        .ok_or_else(|| format!("Bank_{bank_1based:03} não encontrado em {archive_name} (total: {}).", banks.len()))?;
    let sfx_path = resolve_audio_subpath(gta_root, &["audio", "SFX", archive_name])
        .ok_or_else(|| format!("Arquivo audio/SFX/{archive_name} não encontrado."))?;
    Ok((sfx_path, entry))
}

fn resolve_stream_track(
    gta_root: &Path,
    stream_name: &str,
    track_1based: u32,
) -> Result<(PathBuf, LookupEntry), String> {
    let (strm_names, lkup) = load_stream_lookup(gta_root)?;
    let pak_idx = strm_names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(stream_name))
        .ok_or_else(|| format!("Stream '{stream_name}' não encontrado em StrmPaks.dat."))?
        as u8;
    let mut tracks: Vec<LookupEntry> = lkup.into_iter().filter(|e| e.pak_index == pak_idx).collect();
    tracks.sort_by_key(|e| e.offset);
    let idx = track_1based
        .checked_sub(1)
        .ok_or_else(|| "Índice de faixa deve ser >= 1 (1-based).".to_string())? as usize;
    let entry = tracks
        .get(idx)
        .cloned()
        .ok_or_else(|| format!("Track_{track_1based:03} não encontrada em {stream_name} (total: {}).", tracks.len()))?;
    let stream_path = resolve_audio_subpath(gta_root, &["audio", "streams", stream_name])
        .ok_or_else(|| format!("Arquivo audio/streams/{stream_name} não encontrado."))?;
    Ok((stream_path, entry))
}

// =========================================================================
// 4. PUBLIC MCP SERVICE FUNCTIONS (6 TOOLS + GUIDE RESOURCE)
// =========================================================================

fn expand_audio_synonym(tok: &str) -> Vec<&str> {
    match tok {
        "sirene" | "sirenes" | "giroflex" => vec!["sirene", "siren", "policia", "polícia", "emergencia", "emergência", "viatura"],
        "policia" | "polícia" | "viatura" | "cop" => vec!["policia", "polícia", "sirene", "viatura", "cop", "swat", "scanner"],
        "tiro" | "tiros" | "disparo" | "disparos" | "arma" | "armas" => vec!["tiro", "disparo", "arma", "gun", "pistola", "ak", "m4", "uzi", "shotgun", "escopeta", "rifle", "minigun"],
        "motor" | "motores" | "carro" | "carros" => vec!["motor", "carro", "esportivo", "sedan", "muscle", "lowrider", "caminhão", "caminhao", "engine"],
        "moto" | "motos" => vec!["moto", "motocicleta", "nrg", "pcj", "sanchez", "scooter", "freeway"],
        "explosao" | "explosão" | "bomba" | "boom" => vec!["explosão", "explosao", "bomba", "foguete", "rpg", "fogo"],
        "fogo" | "fogueira" | "chamas" => vec!["fogo", "fogueira", "chamas", "incêndio", "fire"],
        "passos" | "andar" | "correr" | "pe" | "pé" => vec!["passos", "feet", "areia", "concreto", "grama", "madeira", "água"],
        "praia" | "mar" | "oceano" | "ondas" => vec!["praia", "beach", "mar", "oceano", "água", "agua", "areia"],
        "chuva" | "trovao" | "trovão" | "tempestade" => vec!["chuva", "trovões", "tempestade", "rain", "thunder"],
        "helicoptero" | "helicóptero" => vec!["helicóptero", "helicoptero", "rotor", "maverick", "hunter"],
        "aviao" | "avião" => vec!["avião", "aviao", "hélice", "jet", "plane", "dodo", "rustler"],
        "barco" | "lancha" => vec!["barco", "lancha", "speeder", "jetmax", "boat"],
        "buzina" | "horn" => vec!["buzina", "horn"],
        "soco" | "briga" | "luta" | "porrada" => vec!["soco", "chute", "briga", "taco", "arma branca", "faca", "tapa"],
        "radio" | "rádio" | "musica" | "música" => vec!["rádio", "radio", "música", "musica", "beats", "hip-hop", "rock", "funk", "medley"],
        "boate" | "balada" | "festa" | "danca" | "dança" => vec!["boate", "balada", "festa", "dança", "dance", "club", "party", "beats"],
        "cassino" | "vegas" => vec!["cassino", "casino", "vegas"],
        "cj" | "voz" | "fala" | "falas" => vec!["cj", "carl", "voz", "vozes", "fala", "falas", "spc_pa", "diálogo"],
        _ => vec![tok],
    }
}

/// Tool 1: Semantic PT-BR/EN search across ALL game audio (Curated Cues, SFX banks/sounds, Ped Voices, Streams/Radios).
pub fn audio_search(
    session: &EngineSession,
    query: &str,
    scope: Option<&str>,
    limit: usize,
) -> Result<Value, String> {
    let q_raw = query.trim();
    if q_raw.is_empty() {
        return Err("Informe `query` (ex.: 'sirene', 'tiro ak47', 'motor infernus', 'explosao', 'praia', 'passos areia', 'radio los santos').".to_string());
    }
    let strict = audio_search_pass(session, q_raw, scope, limit, true)?;
    let total = |v: &Value| {
        ["director_cues_count", "sfx_matches_count", "stream_matches_count"]
            .iter()
            .map(|k| v.get(*k).and_then(Value::as_u64).unwrap_or(0))
            .sum::<u64>()
            + u64::from(v.get("vehicle_engine_match").is_some_and(|m| !m.is_null()))
    };
    if total(&strict) > 0 || q_raw.split_whitespace().count() < 2 {
        return Ok(with_audio_no_match_note(strict, total));
    }
    // Multi-word query with no result needing every word: fall back to results matching any word.
    let mut partial = audio_search_pass(session, q_raw, scope, limit, false)?;
    if let Some(o) = partial.as_object_mut() {
        o.insert(
            "match_mode".into(),
            json!("partial: nenhum resultado continha todas as palavras; listando os que contêm alguma delas"),
        );
    }
    Ok(with_audio_no_match_note(partial, total))
}

/// Adds an explicit explanation when the curated audio catalogue has nothing for the query.
fn with_audio_no_match_note(mut v: Value, total: impl Fn(&Value) -> u64) -> Value {
    if total(&v) == 0 {
        if let Some(o) = v.as_object_mut() {
            o.insert(
                "no_match".into(),
                json!("Nada no catálogo de áudio documentado corresponde à busca. Esse som pode existir no jogo sem descrição catalogada (os bancos GENRL sem descrição não são pesquisáveis por texto). Liste os bancos com `gta_audio_inspect_bank(archive='GENRL')` e ouça/inspecione os não documentados, ou use um som próximo (ex.: 'impacto', 'explosao', 'buzina', 'motor', 'chuva', 'passos')."),
            );
        }
    }
    v
}

/// One search pass; `all_tokens` requires every query word (with synonyms) to match.
fn audio_search_pass(
    session: &EngineSession,
    q_raw: &str,
    scope: Option<&str>,
    limit: usize,
    all_tokens: bool,
) -> Result<Value, String> {
    let q_low = q_raw.to_ascii_lowercase();
    let tokens: Vec<&str> = q_low.split_whitespace().collect();
    let cap = limit.clamp(1, 100);
    let sc = scope.unwrap_or("all").trim().to_ascii_lowercase();

    let matches_tokens = |hay: &str| -> bool {
        let h = hay.to_ascii_lowercase();
        let hit = |tok: &&str| expand_audio_synonym(tok).iter().any(|alt| h.contains(alt));
        if all_tokens {
            tokens.iter().all(hit)
        } else {
            tokens.iter().any(hit)
        }
    };

    // 1. Direct vehicle model match (e.g. query="infernus" or "motor savanna")
    let mut vehicle_engine_match: Option<Value> = None;
    for tok in &tokens {
        if let Some((idle_b, accel_b, label)) = vehicle_engine_banks(tok) {
            vehicle_engine_match = Some(json!({
                "vehicle_model": tok,
                "group": label,
                "archive": "GENRL",
                "idle_decel_bank": idle_b,
                "accel_bank": accel_b,
                "hint": format!("Use `gta_audio_inspect_bank(archive='GENRL', bank={accel_b})` para ver os sons de aceleração ou `bank={idle_b}` para marcha lenta.")
            }));
            break;
        }
    }

    // 2. Curated Director Sound Design Cues (highest relevance for Modo Diretor!)
    let mut cues = Vec::new();
    if sc == "all" || sc == "cues" || sc == "director" {
        for cue in DIRECTOR_SOUND_CUES {
            let hay = format!(
                "{} {} {} {} {} {}",
                cue.id, cue.category, cue.label_pt, cue.aliases, cue.archive, cue.when_to_use
            );
            if matches_tokens(&hay) {
                cues.push(json!(cue));
            }
        }
    }

    // 3. Individual GENRL named sounds + SFX bank descriptions (`GENRL`, `FEET`, `PAIN_A`, `SPC_*`)
    let mut sfx_hits = Vec::new();
    if sc == "all" || sc == "sfx" {
        // Check individual documented GENRL sounds (Bank 54, 68, 137)
        for bank in [54u32, 68, 137] {
            for snd in 1u32..=95 {
                if let Some(desc) = sfx_sound_description("GENRL", bank, snd) {
                    let bank_desc = sfx_bank_description("GENRL", bank).unwrap_or("");
                    let hay = format!("GENRL bank {bank} sound {snd} {desc} {bank_desc}");
                    if matches_tokens(&hay) {
                        sfx_hits.push(json!({
                            "kind": "sfx_sound",
                            "archive": "GENRL",
                            "bank": bank,
                            "sound": snd,
                            "description": desc,
                            "bank_description": bank_desc,
                        }));
                    }
                }
            }
        }
        // Check all GENRL banks (1..=137) and FEET banks (1..=5)
        for (arch, max_b) in [("GENRL", 137u32), ("FEET", 5u32)] {
            for bank in 1..=max_b {
                if let Some(desc) = sfx_bank_description(arch, bank) {
                    let hay = format!("{arch} bank {bank} {desc}");
                    if matches_tokens(&hay) {
                        sfx_hits.push(json!({
                            "kind": "sfx_bank",
                            "archive": arch,
                            "bank": bank,
                            "description": desc,
                            "hint": format!("Inspecione os sons individuais com `gta_audio_inspect_bank(archive='{arch}', bank={bank})`.")
                        }));
                    }
                }
            }
        }
        // Check Ped Voices (`SPC_PA`, `SPC_GA`, `SPC_EA`, `SPC_FA`, `SPC_NA`, `PAIN_A`)
        for v in ped_voice_catalog() {
            let hay = format!(
                "{} {} {} {} {}",
                v.voice_name, v.category_label, v.sfx_archive, v.bank_1based, v.audio_ped_type
            );
            if matches_tokens(&hay) {
                sfx_hits.push(json!({
                    "kind": "ped_voice_bank",
                    "archive": v.sfx_archive,
                    "bank": v.bank_1based,
                    "voice_name": v.voice_name,
                    "description": v.category_label,
                    "audio_ped_type": v.audio_ped_type,
                }));
            }
        }
    }

    // 4. Streams & Radio tracks (`AMBIENCE`, `BEATS`, `CUTSCENE`, `AA`, `ADVERTS`, 11 radios)
    let mut stream_hits = Vec::new();
    if sc == "all" || sc == "streams" || sc == "music" || sc == "radio" {
        let meta = stream_metadata();
        let mut entries: Vec<(&(String, u32), &String)> = meta.track_names.iter().collect();
        entries.sort_by(|a, b| a.0.cmp(b.0));
        for ((strm, track_idx), title) in entries {
            let st_desc = stream_archive_description(strm).unwrap_or_default();
            let hay = format!("{strm} {st_desc} track {track_idx} {title}");
            if matches_tokens(&hay) {
                stream_hits.push(json!({
                    "kind": "stream_track",
                    "stream": strm,
                    "station": st_desc,
                    "track": track_idx,
                    "title": title,
                }));
                if stream_hits.len() >= cap {
                    break;
                }
            }
        }
    }

    // Also report whether live GTA audio folder is currently opened
    let has_live_audio = session
        .gta_root
        .as_deref()
        .and_then(|r| resolve_audio_subpath(r, &["audio", "CONFIG", "BankLkup.dat"]))
        .is_some();

    Ok(json!({
        "query": q_raw,
        "scope": sc,
        "live_audio_available": has_live_audio,
        "vehicle_engine_match": vehicle_engine_match,
        "director_cues_count": cues.len(),
        "director_cues": cues.into_iter().take(cap).collect::<Vec<_>>(),
        "sfx_matches_count": sfx_hits.len(),
        "sfx_matches": sfx_hits.into_iter().take(cap).collect::<Vec<_>>(),
        "stream_matches_count": stream_hits.len(),
        "stream_matches": stream_hits.into_iter().take(cap).collect::<Vec<_>>(),
    }))
}

/// Tool 2: Inspect a real SFX archive & bank from disk (`GENRL`, `FEET`, `PAIN_A`, `SCRIPT`, `SPC_*`)
/// returning every sound's exact 1-based index, duration, sample rate, loopable flag and description.
pub fn audio_inspect_bank(
    session: &EngineSession,
    archive: &str,
    bank: Option<u32>,
    limit: usize,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let arch_up = archive.trim().to_ascii_uppercase();
    let cap = limit.clamp(1, 300);

    // If `bank` is omitted, list all banks in this SFX archive with their descriptions!
    let Some(bank_num) = bank else {
        let (pak_names, lkup) = load_sfx_lookup(root)?;
        let pak_idx = pak_names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(&arch_up))
            .ok_or_else(|| format!("Arquivo SFX '{arch_up}' não encontrado. Disponíveis: {}", pak_names.join(", ")))?
            as u8;
        let mut banks: Vec<LookupEntry> = lkup.into_iter().filter(|e| e.pak_index == pak_idx).collect();
        banks.sort_by_key(|e| e.offset);
        let list: Vec<Value> = banks
            .iter()
            .enumerate()
            .take(cap)
            .map(|(i, e)| {
                let b1 = (i + 1) as u32;
                json!({
                    "bank": b1,
                    "byte_length": e.length,
                    "description": sfx_bank_description(&arch_up, b1),
                })
            })
            .collect();
        return Ok(json!({
            "archive": arch_up,
            "archive_description": sfx_archive_description(&arch_up),
            "total_banks": banks.len(),
            "returned": list.len(),
            "banks": list,
        }));
    };

    let (sfx_path, bank_entry) = resolve_sfx_bank(root, &arch_up, bank_num)?;
    let sounds = read_sfx_bank_header(&sfx_path, bank_entry.offset, bank_entry.length)?;
    let items: Vec<Value> = sounds
        .iter()
        .take(cap)
        .map(|s| {
            let s1 = (s.index + 1) as u32;
            json!({
                "sound": s1,
                "duration_secs": (s.duration_secs * 1000.0).round() / 1000.0,
                "sample_rate_hz": s.sample_rate,
                "byte_len": s.byte_len,
                "loopable": s.loop_offset >= 0,
                "loop_offset": s.loop_offset,
                "description": sfx_sound_description(&arch_up, bank_num, s1),
            })
        })
        .collect();

    Ok(json!({
        "archive": arch_up,
        "archive_description": sfx_archive_description(&arch_up),
        "bank": bank_num,
        "bank_description": sfx_bank_description(&arch_up, bank_num),
        "total_sounds": sounds.len(),
        "returned": items.len(),
        "sounds": items,
    }))
}

/// Tool 3: List all Streams or inspect all tracks of a specific Stream (`AMBIENCE`, `BEATS`, `MH`, `CR`, `AA`, `CUTSCENE`, etc.).
pub fn audio_list_streams(
    session: &EngineSession,
    stream: Option<&str>,
    query: Option<&str>,
    limit: usize,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let (strm_names, lkup) = load_stream_lookup(root)?;
    let cap = limit.clamp(1, 300);

    let Some(strm_raw) = stream.map(str::trim).filter(|s| !s.is_empty()) else {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for e in &lkup {
            *counts.entry(e.pak_index as usize).or_insert(0) += 1;
        }
        let stations: Vec<Value> = strm_names
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.trim().is_empty())
            .map(|(idx, name)| {
                json!({
                    "stream": name,
                    "description": stream_archive_description(name),
                    "track_count": counts.get(&idx).copied().unwrap_or(0),
                })
            })
            .collect();
        return Ok(json!({
            "total_streams": stations.len(),
            "streams": stations,
        }));
    };

    let strm_up = strm_raw.to_ascii_uppercase();
    let pak_idx = strm_names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(&strm_up))
        .ok_or_else(|| format!("Stream '{strm_up}' não encontrado. Disponíveis: {}", strm_names.join(", ")))?
        as u8;
    let mut tracks: Vec<LookupEntry> = lkup.into_iter().filter(|e| e.pak_index == pak_idx).collect();
    tracks.sort_by_key(|e| e.offset);

    let q_low = query.unwrap_or("").trim().to_ascii_lowercase();
    let mut out = Vec::new();
    for (i, e) in tracks.iter().enumerate() {
        let t1 = (i + 1) as u32;
        let title = stream_track_description(&strm_up, t1);
        if !q_low.is_empty() {
            let hay = format!("track {t1} {}", title.as_deref().unwrap_or("")).to_ascii_lowercase();
            if !q_low.split_whitespace().all(|tok| hay.contains(tok)) {
                continue;
            }
        }
        out.push(json!({
            "track": t1,
            "title": title,
            "byte_length": e.length,
            "approx_duration_secs": ((e.length as f64) / 14_000.0 * 10.0).round() / 10.0,
        }));
        if out.len() >= cap {
            break;
        }
    }

    Ok(json!({
        "stream": strm_up,
        "description": stream_archive_description(&strm_up),
        "total_tracks": tracks.len(),
        "returned": out.len(),
        "tracks": out,
    }))
}

/// Tool 4: Extract any real GTA SA SFX sound (`.wav`) or Stream track (`.ogg`) to disk.
pub fn audio_extract(
    session: &EngineSession,
    kind: &str,
    archive: &str,
    bank_or_track: u32,
    sound: Option<u32>,
    output_path: &str,
) -> Result<Value, String> {
    let root = session.require_gta_root()?;
    let out_p = Path::new(output_path);
    if let Some(parent) = out_p.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    match kind.trim().to_ascii_lowercase().as_str() {
        "sfx" => {
            let s_num = sound.unwrap_or(1);
            if s_num == 0 {
                return Err("`sound` deve ser >= 1 (1-based).".to_string());
            }
            let (sfx_path, bank_entry) = resolve_sfx_bank(root, archive, bank_or_track)?;
            let (pcm, meta) = read_sfx_sound_pcm(
                &sfx_path,
                bank_entry.offset,
                bank_entry.length,
                (s_num - 1) as usize,
            )?;
            let wav = encode_wav_pcm16_mono(&pcm, meta.sample_rate);
            fs::write(out_p, &wav).map_err(|e| format!("Falha ao salvar WAV em '{output_path}': {e}"))?;
            Ok(json!({
                "extracted": true,
                "kind": "sfx",
                "archive": archive.to_ascii_uppercase(),
                "bank": bank_or_track,
                "sound": s_num,
                "output_path": output_path,
                "format": "wav",
                "sample_rate_hz": meta.sample_rate,
                "duration_secs": (meta.duration_secs * 1000.0).round() / 1000.0,
                "loopable": meta.loop_offset >= 0,
                "file_size_bytes": wav.len(),
                "description": sfx_sound_description(archive, bank_or_track, s_num)
                    .or_else(|| sfx_bank_description(archive, bank_or_track)),
            }))
        }
        "stream" => {
            let (stream_path, track_entry) = resolve_stream_track(root, archive, bank_or_track)?;
            let ogg = extract_stream_track_ogg(&stream_path, track_entry.offset, track_entry.length)?;
            fs::write(out_p, &ogg).map_err(|e| format!("Falha ao salvar OGG em '{output_path}': {e}"))?;
            Ok(json!({
                "extracted": true,
                "kind": "stream",
                "stream": archive.to_ascii_uppercase(),
                "track": bank_or_track,
                "output_path": output_path,
                "format": "ogg",
                "file_size_bytes": ogg.len(),
                "title": stream_track_description(archive, bank_or_track),
            }))
        }
        other => Err(format!("`kind` inválido: '{other}'. Use 'sfx' ou 'stream'.")),
    }
}

/// Tool 5: Intelligent Sound Design Planner for Modo Diretor scenes!
/// Analyzes a scene JSON or descriptive parameters (location, vehicles, weapons, VFX effects, weather, surface, mood)
/// and returns ready-to-mix GTA SA audio track entries for `gta_director_mix_audio`.
#[allow(clippy::too_many_arguments)]
pub fn audio_suggest_for_scene(
    scene: Option<&Value>,
    location: Option<&str>,
    vehicles: &[String],
    weapons: &[String],
    effects: &[String],
    weather: Option<&str>,
    surface_group: Option<&str>,
    mood: Option<&str>,
    duration_secs: f32,
) -> Value {
    let dur = scene
        .and_then(|s| s.get("duration").and_then(|v| v.as_f64()))
        .map(|d| d as f32)
        .unwrap_or(duration_secs)
        .clamp(3.0, 600.0);

    let mut suggestions: Vec<Value> = Vec::new();
    let mut ready_tracks: Vec<Value> = Vec::new();

    // Extract extra context if a full `scene` JSON was provided
    let mut all_vehicles: Vec<String> = vehicles.to_vec();
    let mut all_weapons: Vec<String> = weapons.to_vec();
    let mut all_effects: Vec<(String, f32, f32)> = effects
        .iter()
        .map(|e| (e.to_ascii_lowercase(), 0.0, dur))
        .collect();
    let mut loc_text = location.unwrap_or("").to_ascii_lowercase();
    if let Some(sc) = scene {
        if let Some(t) = sc.get("title").and_then(|v| v.as_str()) {
            loc_text.push(' ');
            loc_text.push_str(&t.to_ascii_lowercase());
        }
        if let Some(regs) = sc.get("loadedRegions").and_then(|v| v.as_array()) {
            for r in regs {
                if let Some(rs) = r.as_str() {
                    loc_text.push(' ');
                    loc_text.push_str(&rs.to_ascii_lowercase());
                }
            }
        }
        if let Some(actors) = sc.get("actors").and_then(|v| v.as_array()) {
            for a in actors {
                let kind = a.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                let model = a.get("modelName").and_then(|v| v.as_str()).unwrap_or("");
                if kind == "vehicle" && !model.is_empty() {
                    all_vehicles.push(model.to_string());
                }
                if let Some(w) = a.get("weaponModel").and_then(|v| v.as_str()) {
                    if !w.is_empty() {
                        all_weapons.push(w.to_string());
                    }
                }
                if kind == "effect" {
                    let et = a
                        .get("effectType")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let st = a
                        .get("effectStartTime")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as f32;
                    let en = a
                        .get("effectEndTime")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(dur as f64) as f32;
                    if !et.is_empty() {
                        all_effects.push((et, st, en));
                    }
                }
            }
        }
    }

    // 1. Ambience & Music bed based on location / mood
    let mood_low = mood.unwrap_or("").to_ascii_lowercase();
    if loc_text.contains("praia") || loc_text.contains("beach") || loc_text.contains("santa maria") || loc_text.contains("law2") || loc_text.contains("pier") {
        let tr = json!({
            "label": "Água/Mar de Fundo (Praia)",
            "sfx": { "archive": "GENRL", "bank": 122, "sound": 1 },
            "start_time": 0.0,
            "duration": dur,
            "loop": true,
            "volume": 0.30,
            "fade_in": 1.5,
            "fade_out": 2.0
        });
        suggestions.push(json!({ "reason": "Cenário costeiro / praia detectado", "track": tr }));
        ready_tracks.push(tr);

        let party = json!({
            "label": "Música Ambiente Praia (AMBIENCE Track 6)",
            "stream": { "name": "AMBIENCE", "track": 6 },
            "start_time": 0.0,
            "duration": dur,
            "loop": true,
            "volume": 0.22,
            "fade_in": 2.0,
            "fade_out": 2.5
        });
        suggestions.push(json!({ "reason": "Clima descontraído/festa na praia (volume baixo sob legendas)", "track": party }));
        ready_tracks.push(party);
    } else if loc_text.contains("vegas") || loc_text.contains("strip") || loc_text.contains("cassino") || loc_text.contains("casino") {
        let tr = json!({
            "label": "Ambiente Cassino Las Venturas",
            "stream": { "name": "AMBIENCE", "track": 12 },
            "start_time": 0.0,
            "duration": dur,
            "loop": true,
            "volume": 0.28,
            "fade_in": 1.5,
            "fade_out": 2.0
        });
        suggestions.push(json!({ "reason": "Cenário de Las Venturas / Cassino", "track": tr }));
        ready_tracks.push(tr);
    } else if loc_text.contains("area 69") || loc_text.contains("militar") || mood_low.contains("suspense") {
        let tr = json!({
            "label": "Zumbido Tenso Area 69 / Suspense",
            "stream": { "name": "AMBIENCE", "track": 4 },
            "start_time": 0.0,
            "duration": dur,
            "loop": true,
            "volume": 0.38,
            "fade_in": 1.5,
            "fade_out": 2.0
        });
        suggestions.push(json!({ "reason": "Atmosfera militar/suspense", "track": tr }));
        ready_tracks.push(tr);
    } else if loc_text.contains("alhambra") || loc_text.contains("boate") || loc_text.contains("club") || mood_low.contains("festa") {
        let tr = json!({
            "label": "Música de Boate / Festa (Dance Club Medley)",
            "stream": { "name": "AMBIENCE", "track": 13 },
            "start_time": 0.0,
            "duration": dur,
            "loop": true,
            "volume": 0.32,
            "fade_in": 1.0,
            "fade_out": 2.0
        });
        suggestions.push(json!({ "reason": "Cena de boate / festa", "track": tr }));
        ready_tracks.push(tr);
    } else if loc_text.contains("grove") || loc_text.contains("ganton") || loc_text.contains("lae") {
        let tr = json!({
            "label": "Radio Los Santos / Clima West Coast",
            "stream": { "name": "AMBIENCE", "track": 28 },
            "start_time": 0.0,
            "duration": dur,
            "loop": true,
            "volume": 0.24,
            "fade_in": 1.5,
            "fade_out": 2.0
        });
        suggestions.push(json!({ "reason": "Atmosfera clássica de Grove Street / Los Santos", "track": tr }));
        ready_tracks.push(tr);
    }

    // 2. Weather SFX
    if let Some(w) = weather {
        let wl = w.to_ascii_lowercase();
        if wl.contains("chuva") || wl.contains("rain") || wl.contains("storm") || wl.contains("tempestade") {
            let tr = json!({
                "label": "Chuva Forte & Trovões",
                "sfx": { "archive": "GENRL", "bank": 99, "sound": 1 },
                "start_time": 0.0,
                "duration": dur,
                "loop": true,
                "volume": 0.45,
                "fade_in": 1.0,
                "fade_out": 1.5
            });
            suggestions.push(json!({ "reason": "Clima chuvoso/tempestade", "track": tr }));
            ready_tracks.push(tr);
        }
    }

    // 3. VFX Effects -> Synchronized GTA SA SFX!
    for (et, st, en) in &all_effects {
        let span = (en - st).max(1.5);
        match et.as_str() {
            "siren" => {
                let tr = json!({
                    "label": "Sirene Policial",
                    "sfx": { "archive": "GENRL", "bank": 68, "sound": 11 },
                    "start_time": st,
                    "duration": span,
                    "loop": true,
                    "volume": 0.68,
                    "fade_in": 0.4,
                    "fade_out": 0.8
                });
                suggestions.push(json!({ "reason": "Sirene pedida para a cena", "track": tr }));
                ready_tracks.push(tr);
            }
            e if e.starts_with("explosion") || e == "tank_fire" || e == "wallbust" => {
                let tr = json!({
                    "label": format!("Explosão Pesada (Sincronizada com o efeito {e})"),
                    "sfx": { "archive": "GENRL", "bank": 137, "sound": 6 },
                    "start_time": st,
                    "volume": 1.0
                });
                suggestions.push(json!({ "reason": format!("Efeito `{e}` detectado na cena"), "track": tr }));
                ready_tracks.push(tr);
            }
            e if e.starts_with("fire") || e == "molotov_flame" || e == "flame" => {
                let tr = json!({
                    "label": format!("Fogo / Fogueira (Sincronizado com o efeito {e})"),
                    "sfx": { "archive": "GENRL", "bank": 46, "sound": 1 },
                    "start_time": st,
                    "duration": span,
                    "loop": true,
                    "volume": 0.35,
                    "fade_in": 0.6,
                    "fade_out": 1.0
                });
                suggestions.push(json!({ "reason": format!("Efeito `{e}` detectado na cena"), "track": tr }));
                ready_tracks.push(tr);
            }
            "gunflash" => {
                let tr = json!({
                    "label": "Disparo de Arma (Sincronizado com o efeito gunflash)",
                    "sfx": { "archive": "GENRL", "bank": 137, "sound": 4 },
                    "start_time": st,
                    "volume": 0.95
                });
                suggestions.push(json!({ "reason": "Efeito `gunflash` detectado (um disparo por effectTriggers; ajuste sound para arma exata: 7=9mm, 1=Uzi, 4=AK47/M4, 22=Shotgun, 27=Deagle)", "track": tr }));
                ready_tracks.push(tr);
            }
            _ => {}
        }
    }

    // 4. Vehicles -> Exact Engine Banks (+ Police Siren if copcar!)
    let mut seen_banks = std::collections::HashSet::new();
    for v in &all_vehicles {
        let vl = v.to_ascii_lowercase();
        if let Some((idle_b, accel_b, grp)) = vehicle_engine_banks(&vl) {
            if seen_banks.insert(accel_b) {
                let tr = json!({
                    "label": format!("Motor de {v} ({grp})"),
                    "sfx": { "archive": "GENRL", "bank": accel_b, "sound": 1 },
                    "start_time": 0.0,
                    "duration": dur.min(12.0),
                    "loop": true,
                    "volume": 0.42,
                    "fade_in": 0.5,
                    "fade_out": 1.0
                });
                suggestions.push(json!({
                    "reason": format!("Veículo `{v}` mapeado para GENRL Bank {accel_b} (aceleração) / Bank {idle_b} (marcha lenta)"),
                    "track": tr
                }));
                ready_tracks.push(tr);
            }
        }
        if vl.starts_with("copcar") || vl == "enforcer" || vl == "fbiranch" || vl == "fbitruck" || vl == "ambulan" || vl.starts_with("fire") {
            let already_siren = ready_tracks.iter().any(|t| {
                t.get("sfx").and_then(|s| s.get("bank")).and_then(|b| b.as_u64()) == Some(68)
            });
            if !already_siren {
                let tr = json!({
                    "label": format!("Sirene de Emergência ({v})"),
                    "sfx": { "archive": "GENRL", "bank": 68, "sound": 11 },
                    "start_time": 0.5,
                    "duration": dur.min(15.0),
                    "loop": true,
                    "volume": 0.65,
                    "fade_in": 0.5,
                    "fade_out": 1.0
                });
                suggestions.push(json!({ "reason": format!("Veículo de emergência `{v}` presente"), "track": tr }));
                ready_tracks.push(tr);
            }
        }
    }

    // 5. Weapons -> Exact GENRL Bank 137 sound IDs
    for w in &all_weapons {
        let wl = w.to_ascii_lowercase();
        let (snd, label) = if wl.contains("ak47") || wl.contains("m4") {
            (4u32, "Disparo AK-47 / M4")
        } else if wl.contains("deagle") || wl.contains("desert") {
            (27, "Disparo Desert Eagle")
        } else if wl.contains("shotg") || wl.contains("chromegun") || wl.contains("sawnoff") || wl.contains("spas") {
            (22, "Disparo Shotgun / Escopeta")
        } else if wl.contains("mp5") {
            (18, "Disparo MP5")
        } else if wl.contains("uzi") || wl.contains("tec9") || wl.contains("micro") {
            (1, "Disparo Uzi / Tec-9")
        } else if wl.contains("silenced") {
            (25, "Disparo Pistola Silenciada")
        } else if wl.contains("minigun") {
            (12, "Disparo Minigun")
        } else if wl.contains("rocket") || wl.contains("rpg") || wl.contains("heatseek") {
            (69, "Lançamento RPG / Bazuca")
        } else {
            (7, "Disparo Pistola 9mm")
        };
        let tr = json!({
            "label": format!("{label} ({w})"),
            "sfx": { "archive": "GENRL", "bank": 137, "sound": snd },
            "start_time": 2.0,
            "volume": 0.95
        });
        suggestions.push(json!({ "reason": format!("Arma `{w}` detectada na cena"), "track": tr }));
        ready_tracks.push(tr);
    }

    // 6. Footsteps by terrain surface_group (integrates with gta_world_probe_ground!)
    if let Some(sg) = surface_group {
        let (fbank, flabel) = match sg.trim().to_ascii_lowercase().as_str() {
            "sand" | "grass" | "dirt" => (2u32, "Passos em Areia / Grama / Terra"),
            "wood" | "metal" => (3, "Passos em Madeira / Píer / Metal"),
            "water" => (4, "Passos / Respingos na Água"),
            _ => (1, "Passos em Concreto / Asfalto"),
        };
        let tr = json!({
            "label": flabel,
            "sfx": { "archive": "FEET", "bank": fbank, "sound": 1 },
            "start_time": 0.5,
            "duration": dur.min(8.0),
            "loop": true,
            "volume": 0.42
        });
        suggestions.push(json!({ "reason": format!("Superfície `{sg}` detectada no terreno"), "track": tr }));
        ready_tracks.push(tr);
    }

    json!({
        "duration_secs": dur,
        "suggestions_count": suggestions.len(),
        "suggestions": suggestions,
        "ready_tracks_for_mix": ready_tracks,
        "usage_tip": "Passe `ready_tracks_for_mix` (ajustando `start_time`, `duration` e `volume` ao ritmo da cena) diretamente para `gta_director_mix_audio(video_path=..., output_path='.../final.mp4', tracks=...)`!"
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct MixSfxRef {
    pub archive: String,
    pub bank: u32,
    #[serde(default = "default_one")]
    pub sound: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MixStreamRef {
    pub name: String,
    pub track: u32,
}

fn default_one() -> u32 {
    1
}
fn default_volume() -> f32 {
    1.0
}
fn default_speed() -> f32 {
    1.0
}

#[derive(Debug, Clone, Deserialize)]
pub struct DirectorAudioTrackSpec {
    pub label: Option<String>,
    pub sfx: Option<MixSfxRef>,
    pub stream: Option<MixStreamRef>,
    pub file_path: Option<String>,
    #[serde(default)]
    pub start_time: f32,
    pub duration: Option<f32>,
    #[serde(default)]
    pub trim_start: f32,
    #[serde(default, rename = "loop")]
    pub loop_audio: bool,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub fade_in: f32,
    #[serde(default)]
    pub fade_out: f32,
    #[serde(default = "default_speed")]
    pub speed: f32,
}

/// Tool 6: Multitrack Cinematic Audio Mixer for Modo Diretor Videos!
/// Extracts referenced GTA SA SFX/Stream clips automatically and mixes all timeline tracks into the video via FFmpeg.
pub fn director_mix_audio(
    session: &EngineSession,
    video_path: &str,
    output_path: &str,
    tracks: &[DirectorAudioTrackSpec],
    keep_existing_audio: bool,
) -> Result<Value, String> {
    let video_p = Path::new(video_path);
    if !video_p.is_file() {
        return Err(format!("Vídeo de entrada não encontrado: '{video_path}'."));
    }
    if tracks.is_empty() {
        return Err("Informe ao menos 1 faixa em `tracks`.".to_string());
    }
    let ffmpeg = find_ffmpeg_exe().ok_or_else(|| {
        "FFmpeg não encontrado no PATH do sistema. Instale o FFmpeg para mixar áudio nos vídeos do Modo Diretor."
            .to_string()
    })?;

    let trimmed_out = output_path.trim();
    let lower_out = trimmed_out.to_ascii_lowercase();
    let final_out_str = if lower_out.ends_with(".mp4") || lower_out.ends_with(".webm") {
        trimmed_out.to_string()
    } else {
        format!("{trimmed_out}.mp4")
    };
    let final_out = Path::new(&final_out_str);
    if let Some(parent) = final_out.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    // Temporary staging directory for extracted GTA SA SFX (.wav) and Stream (.ogg) clips
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tmp_dir = std::env::temp_dir().join(format!("gta_studio_mix_{stamp}"));
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Falha ao criar pasta temporária de mixagem: {e}"))?;

    let mut input_files: Vec<(PathBuf, &DirectorAudioTrackSpec, String)> = Vec::new();
    for (idx, tr) in tracks.iter().enumerate() {
        if let Some(sfx) = &tr.sfx {
            let clip_path = tmp_dir.join(format!("track_{idx:02}_{}_b{}_s{}.wav", sfx.archive, sfx.bank, sfx.sound));
            let res = audio_extract(
                session,
                "sfx",
                &sfx.archive,
                sfx.bank,
                Some(sfx.sound),
                &clip_path.display().to_string(),
            );
            if let Err(e) = res {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err(format!("Track #{idx} SFX ({}/b{}/s{}): {e}", sfx.archive, sfx.bank, sfx.sound));
            }
            let desc = tr
                .label
                .clone()
                .unwrap_or_else(|| format!("SFX {}:Bank_{:03}/sound_{:03}", sfx.archive, sfx.bank, sfx.sound));
            input_files.push((clip_path, tr, desc));
        } else if let Some(strm) = &tr.stream {
            let clip_path = tmp_dir.join(format!("track_{idx:02}_{}_t{}.ogg", strm.name, strm.track));
            let res = audio_extract(
                session,
                "stream",
                &strm.name,
                strm.track,
                None,
                &clip_path.display().to_string(),
            );
            if let Err(e) = res {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err(format!("Track #{idx} Stream ({}/t{}): {e}", strm.name, strm.track));
            }
            let desc = tr
                .label
                .clone()
                .unwrap_or_else(|| format!("Stream {}:Track_{:03}", strm.name, strm.track));
            input_files.push((clip_path, tr, desc));
        } else if let Some(fp) = &tr.file_path {
            let p = PathBuf::from(fp);
            if !p.is_file() {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err(format!("Track #{idx} arquivo externo não encontrado: '{fp}'."));
            }
            let desc = tr.label.clone().unwrap_or_else(|| fp.clone());
            input_files.push((p, tr, desc));
        } else {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "Track #{idx} inválida: informe `sfx` ({{archive, bank, sound}}), `stream` ({{name, track}}) ou `file_path`."
            ));
        }
    }

    // Build FFmpeg command & filter_complex
    let mut cmd = Command::new(&ffmpeg);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.args(["-y", "-v", "error", "-i", video_path]);

    for (path, tr, _) in &input_files {
        if tr.loop_audio {
            cmd.args(["-stream_loop", "-1"]);
        }
        cmd.arg("-i").arg(path);
    }

    let mut filter_parts: Vec<String> = Vec::new();
    let mut mix_labels: Vec<String> = Vec::new();

    if keep_existing_audio {
        filter_parts.push("[0:a]aformat=sample_rates=48000:channel_layouts=stereo[a_orig]".to_string());
        mix_labels.push("[a_orig]".to_string());
    }

    for (i, (_, tr, _)) in input_files.iter().enumerate() {
        let in_idx = i + 1;
        let out_lbl = format!("[a{i}]");
        let mut chain: Vec<String> = vec![
            "aformat=sample_rates=48000:channel_layouts=stereo".to_string(),
        ];

        let trim_s = tr.trim_start.max(0.0);
        let dur_opt = tr.duration.map(|d| d.max(0.05));
        if trim_s > 0.0 || dur_opt.is_some() {
            if let Some(d) = dur_opt {
                chain.push(format!("atrim=start={trim_s:.3}:duration={d:.3}"));
            } else {
                chain.push(format!("atrim=start={trim_s:.3}"));
            }
            chain.push("asetpts=PTS-STARTPTS".to_string());
        } else if tr.loop_audio {
            // Prevent infinite stream if user enabled `loop` without `duration`
            chain.push("atrim=duration=600.0".to_string());
            chain.push("asetpts=PTS-STARTPTS".to_string());
        }

        let spd = tr.speed.clamp(0.5, 2.0);
        if (spd - 1.0).abs() > 0.01 {
            chain.push(format!("atempo={spd:.3}"));
        }

        let vol = tr.volume.clamp(0.0, 3.0);
        if (vol - 1.0).abs() > 0.005 {
            chain.push(format!("volume={vol:.3}"));
        }

        if tr.fade_in > 0.01 {
            chain.push(format!("afade=t=in:st=0:d={:.3}", tr.fade_in.min(30.0)));
        }
        if tr.fade_out > 0.01 {
            if let Some(d) = dur_opt {
                let fo = tr.fade_out.min(d);
                let st_fo = (d - fo).max(0.0);
                chain.push(format!("afade=t=out:st={st_fo:.3}:d={fo:.3}"));
            }
        }

        let delay_ms = (tr.start_time.max(0.0) * 1000.0).round() as u64;
        if delay_ms > 0 {
            chain.push(format!("adelay={delay_ms}|{delay_ms}"));
        }

        filter_parts.push(format!("[{in_idx}:a]{}{out_lbl}", chain.join(",")));
        mix_labels.push(out_lbl);
    }

    if mix_labels.len() == 1 {
        filter_parts.push(format!("{}alimiter=limit=0.95[aout]", mix_labels[0]));
    } else {
        filter_parts.push(format!(
            "{}amix=inputs={}:duration=longest:dropout_transition=0:normalize=0,alimiter=limit=0.95[aout]",
            mix_labels.join(""),
            mix_labels.len()
        ));
    }

    let filter_complex = filter_parts.join(";");
    let want_webm = final_out_str.to_ascii_lowercase().ends_with(".webm");
    let src_is_mp4 = video_path.trim().to_ascii_lowercase().ends_with(".mp4");

    cmd.args(["-filter_complex", &filter_complex, "-map", "0:v:0", "-map", "[aout]"]);

    if want_webm {
        if !src_is_mp4 {
            cmd.args(["-c:v", "copy", "-c:a", "libopus", "-b:a", "160k"]);
        } else {
            cmd.args(["-c:v", "libvpx-vp9", "-b:v", "0", "-crf", "24", "-c:a", "libopus", "-b:a", "160k"]);
        }
    } else {
        // Default MP4 H.264 + AAC 192k + faststart
        if src_is_mp4 {
            cmd.args(["-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]);
        } else {
            cmd.args([
                "-vf",
                "scale=trunc(iw/2)*2:trunc(ih/2)*2",
                "-c:v",
                "libx264",
                "-preset",
                "fast",
                "-crf",
                "18",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-movflags",
                "+faststart",
            ]);
        }
    }

    cmd.args(["-shortest", &final_out_str]);

    let out = cmd.output();
    let _ = fs::remove_dir_all(&tmp_dir);

    let out = out.map_err(|e| format!("Falha ao executar FFmpeg: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("FFmpeg falhou ao mixar áudio: {}", stderr.trim()));
    }

    let file_size = fs::metadata(final_out).map(|m| m.len()).unwrap_or(0);
    let summary: Vec<Value> = input_files
        .iter()
        .map(|(_, tr, desc)| {
            json!({
                "label": desc,
                "start_time": tr.start_time,
                "duration": tr.duration,
                "loop": tr.loop_audio,
                "volume": tr.volume,
            })
        })
        .collect();

    Ok(json!({
        "mixed": true,
        "video_input": video_path,
        "output_path": final_out_str,
        "format": if want_webm { "webm" } else { "mp4" },
        "tracks_mixed": summary.len(),
        "tracks": summary,
        "file_size_bytes": file_size,
    }))
}

/// Complete Markdown Sound Design Guide exposed as MCP resource `gta://docs/audio-sound-design`.
pub fn audio_sound_design_guide_doc() -> String {
    r#"# GTA San Andreas — Enciclopédia Total de Áudio & Sound Design no Modo Diretor

Este guia capacita o agente de IA a conhecer **TODOS os sons reais do GTA San Andreas** (`audio/SFX/*` e `audio/streams/*`) e saber **exatamente quando e como aplicá-los** nas produções do **Modo Diretor**.

## 1. Estrutura Oficial de Áudio do GTA San Andreas
- **`audio/SFX/` (Efeitos Sonoros PCM Mono — extraídos como `.wav`):**
  - **`GENRL`** (137 bancos): **motores de todos os veículos** (cada carro tem 2 bancos: ímpar/primeiro = marcha lenta/desaceleração, par/segundo = aceleração), **sirenes e buzinas (`Bank 68`)**, **todas as armas, tiros, recargas, explosões e combate (`Bank 137`)**, **fogo contínuo (`Bank 46`)**, **chuva e trovões (`Bank 99`)**, **água/mar (`Bank 122`)**, **portas de garagem (`Bank 45`)**, **hidráulica e portas de carro (`Bank 132`)**, **ricochetes de bala (`Banks 21–25`)** e **UI/Menu (`Bank 54`)**.
  - **`FEET`** (5 bancos): passos por superfície — `Bank 1` Concreto/Asfalto, `Bank 2` Grama/Terra/Areia de Praia, `Bank 3` Madeira/Píer/Metal, `Bank 4` Água/Respingos, `Bank 5` Cascalho/Folhas.
  - **`PAIN_A`**: gritos de dor, impactos e esforço do CJ.
  - **`SPC_PA`**: falas do protagonista **CJ**.
  - **`SPC_EA`, `SPC_FA`, `SPC_GA`, `SPC_NA`**: falas de policiais, paramédicos, gangues (Grove, Ballas, Vagos), lojistas e pedestres (consulte `gta://docs/ped-voices` ou `gta_audio_search`).
  - **`SCRIPT`**: diálogos e efeitos especiais de missões.
- **`audio/streams/` (Músicas, Ambientes e Rádios Ogg Vorbis — extraídos como `.ogg`):**
  - **`AMBIENCE`**: ambientes prontos para o Modo Diretor — `Track 6` Festa na Praia, `Track 12` Cassino de Las Venturas, `Track 13` Boate/Alhambra, `Track 18` Restaurante Fast-Food, `Track 23` Lowrider Challenge, `Track 28` Festa de Rua West Coast, `Track 4` Area 69 (Suspense), `Track 14` Sherman Dam.
  - **`BEATS`**: batidas de boate e dança.
  - **`AA`**: rádio scanner da polícia (despachos 10-codes).
  - **`CUTSCENE`**: áudio completo de todas as cutscenes das missões.
  - **11 Rádios Oficiais**: `MH` (Radio Los Santos), `CR` (K-DST), `CH` (Playback FM), `CO` (K-Rose), `DS` (Bounce FM), `HC` (SF-UR), `MR` (Radio X), `NJ` (CSR 103.9), `RE` (K-Jah West), `RG` (Master Sounds 98.3), `TK` (WCTR).

## 2. Quando Colocar Cada Som no Modo Diretor (Tabela Rápida)
| Evento na Cena | Arquivo / Banco / Som | Loop? | Volume Ideal | Dica de Sincronização |
|---|---|---|---|---|
| **Viatura Policial / giroflex** | `GENRL` Bank `68`, Sound `11` (ou `12` airhorn) | `true` | `0.65–0.75` | Ative quando a viatura entra em cena, com `fade_in: 0.5` |
| **Motor de Carro / Moto / Heli** | Use `gta_audio_search(query="motor <modelo>")` | `true` | `0.40–0.60` | Ex.: Infernus=`31/32`, Savanna=`39/40`, Police=`80/81`, NRG-500=`118/119`, Maverick=`79` |
| **Tiros / efeito `gunflash`** | `GENRL` Bank `137`: `7`=9mm, `1`=Uzi, `4`=AK47/M4, `18`=MP5, `22`=Shotgun, `27`=Deagle, `25`=Silenciada, `69`=RPG | `false` | `0.90–1.00` | Dispare em cada tempo de `effectTriggers` do `gunflash` (rajadas: repita a cada `0.11s`) |
| **Explosão / VFX `explosion`** | `GENRL` Bank `137`, Sound `6` (pesada) ou `3` (distante) | `false` | `1.00` | Sincronize no `effectStartTime` da explosão + adicione fogo (`Bank 46`) depois |
| **Fogueira / VFX `fire`** | `GENRL` Bank `46`, Sound `1` | `true` | `0.30–0.45` | Mantenha suave em loop durante toda a duração do VFX `fire` |
| **Passos (Andando / Correndo)** | `FEET` Bank `1` (asfalto), `2` (areia/grama), `3` (píer/madeira), `4` (água) | `true` | `0.40–0.50` | Combine com `surface_material.group` retornado por `gta_world_probe_ground`! |
| **Chuva / Tempestade** | `GENRL` Bank `99`, Sound `1` | `true` | `0.45–0.55` | Use em cenas noturnas/tempestade com `fade_in: 1.0` |
| **Praia / Oceano** | `GENRL` Bank `122`, Sound `1` + `AMBIENCE` Track `6` | `true` | `0.22–0.32` | Deixe baixo (`~0.25`) para não abafar o clima dos diálogos/legendas |
| **Música de Fundo / Rádio** | `AMBIENCE` / `BEATS` / `MH` / `CR` / etc. | `true` | `0.20–0.32` | Use `fade_in: 1.5` e `fade_out: 2.5` no início e fim do vídeo |

## 3. Fluxo Completo de Sound Design no MCP
1. **`gta_audio_suggest_for_scene`**: passe o JSON da cena (ou lista de `location`, `vehicles`, `weapons`, `effects`, `weather`, `surface_group`) e receba sugestões prontas com `ready_tracks_for_mix`.
2. **`gta_audio_search`** / **`gta_audio_inspect_bank`** / **`gta_audio_list_streams`**: explore sons específicos, verifique durações reais em segundos e escolha variações.
3. **`gta_director_record_take`**: grave o vídeo em **`.mp4` (padrão)**.
4. **`gta_director_mix_audio`**: passe o vídeo gravado + `tracks` referenciando diretamente os `sfx` (`{archive, bank, sound}`) e `stream` (`{name, track}`) do jogo (além de narrações/falas externas se houver) para gerar o **`.mp4` final completo com áudio H.264 + AAC 192 kbps**!
"#
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vehicle_engine_bank_lookup_covers_key_vehicles() {
        assert_eq!(vehicle_engine_banks("infernus").unwrap().1, 32);
        assert_eq!(vehicle_engine_banks("savanna").unwrap().1, 40);
        assert_eq!(vehicle_engine_banks("copcarla").unwrap().1, 81);
        assert_eq!(vehicle_engine_banks("nrg500").unwrap().1, 119);
        assert_eq!(vehicle_engine_banks("maverick").unwrap().1, 79);
    }

    #[test]
    fn scene_sound_suggester_detects_police_chase_and_beach() {
        let chase = audio_suggest_for_scene(
            None,
            Some("Grove Street"),
            &["copcarla".into(), "infernus".into()],
            &["ak47".into()],
            &["siren".into(), "explosion_large".into()],
            Some("chuva"),
            Some("road"),
            Some("acao"),
            30.0,
        );
        let tracks = chase["ready_tracks_for_mix"].as_array().unwrap();
        assert!(tracks.len() >= 6, "expected siren, explosion, engines, gun, rain, footsteps");
    }
}
