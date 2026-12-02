use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::map_ifp_gxt_audio::load_gxt_file_public;
use crate::workspace::EngineSession;

const RAW_CATALOG_JSON: &str = include_str!("../../../src/data/gxtCatalogOrder.json");
const RAW_AUDIO_MAP_JSON: &str = include_str!("../../../src/data/gxtAudioMap.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum GxtAudioRef {
    #[serde(rename = "sfx")]
    Sfx {
        /// 1-based bank index in `audio/SFX/SCRIPT`
        b: u32,
        /// 1-based sound index inside the bank
        s: u32,
    },
    #[serde(rename = "cut")]
    Cutscene {
        /// 1-based track index in `audio/streams/CUTSCENE`
        tr: u32,
        /// Cutscene internal name (e.g. `SWEET3A`)
        cn: String,
        /// Start timestamp in milliseconds
        ms: u32,
        /// Duration in milliseconds
        dur: u32,
    },
}

#[derive(Debug, Clone, Deserialize)]
struct GxtAudioMapFile {
    by_hash: HashMap<String, GxtAudioRef>,
}

static GXT_AUDIO_MAP: OnceLock<HashMap<u32, GxtAudioRef>> = OnceLock::new();

pub fn get_gxt_audio_map() -> &'static HashMap<u32, GxtAudioRef> {
    GXT_AUDIO_MAP.get_or_init(|| {
        let parsed: GxtAudioMapFile = serde_json::from_str(RAW_AUDIO_MAP_JSON)
            .expect("Embedded gxtAudioMap.json must be valid JSON");
        let mut out = HashMap::with_capacity(parsed.by_hash.len());
        for (k, v) in parsed.by_hash {
            if let Ok(h) = k.parse::<u32>() {
                out.insert(h, v);
            }
        }
        out
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtSpeakerCatalogItem {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub model: String,
    pub txd: String,
    pub fallback_model: String,
    pub fallback_txd: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtOrderedEntryMeta {
    /// CRC32 (JAMCRC) hash matching GxtEntry.hash
    pub h: u32,
    /// 1-based chronological sequence order
    pub o: u32,
    /// Context: cutscene | ingame | objective | tip | fail | ui
    pub c: String,
    /// Speaker ID in `speakers` map
    #[serde(default)]
    pub s: Option<String>,
    /// Raw speaker name from transcript if not in `speakers`
    #[serde(default)]
    pub sn: Option<String>,
    /// Scene / section description
    #[serde(default)]
    pub sc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtMissionCatalogItem {
    pub table: String,
    pub title: String,
    pub giver: String,
    #[serde(default)]
    pub wiki_slug: Option<String>,
    #[serde(default)]
    pub wiki_matched: Option<usize>,
    #[serde(default)]
    pub total_entries: Option<usize>,
    #[serde(default)]
    pub ordered_entries: Vec<GxtOrderedEntryMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtMissionGroup {
    pub id: String,
    pub title: String,
    pub tables: Vec<GxtMissionCatalogItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtMainSubgroupItem {
    pub id: String,
    pub title: String,
    pub key_prefixes: Vec<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtCatalogStats {
    pub total_mission_entries: usize,
    pub wiki_scripts_found: usize,
    pub wiki_lines_matched: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtCatalogData {
    pub version: u32,
    #[serde(default)]
    pub generated_at: Option<String>,
    #[serde(default)]
    pub speakers: HashMap<String, GxtSpeakerCatalogItem>,
    pub groups: Vec<GxtMissionGroup>,
    #[serde(default)]
    pub main_subgroups: Vec<GxtMainSubgroupItem>,
    #[serde(default)]
    pub stats: Option<GxtCatalogStats>,
}

static GXT_CATALOG: OnceLock<GxtCatalogData> = OnceLock::new();

pub fn get_gxt_catalog() -> &'static GxtCatalogData {
    GXT_CATALOG.get_or_init(|| {
        serde_json::from_str(RAW_CATALOG_JSON)
            .expect("Embedded gxtCatalogOrder.json must be valid JSON")
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct GxtMissionSummary {
    pub table: String,
    pub title: String,
    pub giver: String,
    pub total_entries: usize,
    pub wiki_matched: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GxtGroupSummary {
    pub id: String,
    pub title: String,
    pub missions: Vec<GxtMissionSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GxtMissionListResult {
    pub total_groups: usize,
    pub total_missions: usize,
    pub stats: Option<GxtCatalogStats>,
    pub groups: Vec<GxtGroupSummary>,
    pub main_subgroups: Vec<GxtMainSubgroupItem>,
    pub speakers: Vec<GxtSpeakerCatalogItem>,
}

pub fn gxt_list_missions(
    group_filter: Option<&str>,
    query: Option<&str>,
) -> GxtMissionListResult {
    let cat = get_gxt_catalog();
    let gf = group_filter.map(|s| s.trim().to_ascii_lowercase());
    let q = query.unwrap_or("").trim().to_ascii_lowercase();

    let mut groups_out = Vec::new();
    let mut total_missions = 0usize;

    for grp in &cat.groups {
        if let Some(ref f) = gf {
            if !f.is_empty()
                && !grp.id.to_ascii_lowercase().contains(f)
                && !grp.title.to_ascii_lowercase().contains(f)
            {
                continue;
            }
        }
        let mut missions = Vec::new();
        for m in &grp.tables {
            if !q.is_empty()
                && !m.title.to_ascii_lowercase().contains(&q)
                && !m.table.to_ascii_lowercase().contains(&q)
                && !m.giver.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            missions.push(GxtMissionSummary {
                table: m.table.clone(),
                title: m.title.clone(),
                giver: m.giver.clone(),
                total_entries: m.total_entries.unwrap_or(0),
                wiki_matched: m.wiki_matched.unwrap_or(0),
            });
        }
        if !missions.is_empty() {
            total_missions += missions.len();
            groups_out.push(GxtGroupSummary {
                id: grp.id.clone(),
                title: grp.title.clone(),
                missions,
            });
        }
    }

    let mut speakers: Vec<GxtSpeakerCatalogItem> = cat.speakers.values().cloned().collect();
    speakers.sort_by(|a, b| a.id.cmp(&b.id));

    GxtMissionListResult {
        total_groups: groups_out.len(),
        total_missions,
        stats: cat.stats.clone(),
        groups: groups_out,
        main_subgroups: cat.main_subgroups.clone(),
        speakers,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GxtScriptLine {
    pub order: u32,
    pub key_name: Option<String>,
    pub key_hash_hex: String,
    pub context: String,
    pub speaker_id: Option<String>,
    pub speaker_name: Option<String>,
    pub speaker_model: Option<String>,
    pub speaker_txd: Option<String>,
    pub scene: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<GxtAudioRef>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GxtMissionScriptResult {
    pub gxt_name: String,
    pub from_modloader: bool,
    pub table: String,
    pub title: String,
    pub giver: String,
    pub group_id: Option<String>,
    pub group_title: Option<String>,
    pub wiki_matched: usize,
    pub total_lines: usize,
    pub returned_lines: usize,
    pub lines: Vec<GxtScriptLine>,
}

fn resolve_npc_fallback_model(raw_name: &str) -> Option<&'static str> {
    let low = raw_name.to_ascii_lowercase();
    if low.contains("pizza") {
        Some("wmypizz")
    } else if low.contains("cluckin") || low.contains("voice comm") || low.contains("drive-thru") {
        Some("wmybell")
    } else if low.contains("balla") {
        Some("ballas1")
    } else if low.contains("vagos") || low.contains("vago") {
        Some("lsv1")
    } else if low.contains("azteca") || low.contains("jose") || low.contains("josé") {
        Some("vla1")
    } else if low.contains("grove") || low.contains("homie") {
        Some("fam1")
    } else if low.contains("crack") || low.contains("dealer") {
        Some("bmydrug")
    } else if low.contains("triad") {
        Some("triada")
    } else if low.contains("da nang") {
        Some("dnb1")
    } else if low.contains("mafia") || low.contains("leone") || low.contains("sindacco") || low.contains("forelli") {
        Some("maffa")
    } else if low.contains("sfpd") {
        Some("sfpd1")
    } else if low.contains("lvpd") {
        Some("lvpd1")
    } else if low.contains("fbi") || low.contains("agent") {
        Some("fbi")
    } else if low.contains("cop") || low.contains("police") || low.contains("officer") {
        Some("lapd1")
    } else if low.contains("army") || low.contains("soldier") || low.contains("colonel") {
        Some("army")
    } else if low.contains("bouncer") || low.contains("guard") || low.contains("security") {
        Some("bmyboun")
    } else if low.contains("mechanic") || low.contains("loco owner") {
        Some("wmymech")
    } else if low.contains("barber") {
        Some("bmobar")
    } else if low.contains("pimp") {
        Some("bmypimp")
    } else if low.contains("prostitute") || low.contains("girl") || low.contains("woman") {
        Some("hfyst")
    } else if low.contains("clerk") || low.contains("cashier") || low.contains("manager") {
        Some("wmyclot")
    } else if low.contains("pilot") {
        Some("wmyplt")
    } else {
        None
    }
}

fn classify_fallback_context(text: &str) -> &'static str {
    let t = text.trim();
    if t.contains("~z~") {
        "ingame"
    } else if t.contains("~k~~") {
        "tip"
    } else if t.starts_with("~r~") {
        "fail"
    } else if t.starts_with("~s~") || t.contains("~y~") || t.contains("~b~") || t.contains("~g~") {
        "objective"
    } else {
        "ui"
    }
}

fn context_rank(ctx: &str) -> u8 {
    match ctx {
        "cutscene" => 0,
        "ingame" => 1,
        "objective" => 2,
        "tip" => 3,
        "fail" => 4,
        _ => 5,
    }
}

pub fn gxt_get_mission_script(
    session: &EngineSession,
    gxt_name: &str,
    mission_query: &str,
    context_filter: Option<&str>,
    speaker_filter: Option<&str>,
    main_subgroup: Option<&str>,
    limit: usize,
) -> Result<GxtMissionScriptResult, String> {
    let cat = get_gxt_catalog();
    let q_trim = mission_query.trim();
    if q_trim.is_empty() {
        return Err("Informe `mission` (nome da tabela GXT como 'INTRO1'/'SWEET3' ou título da missão como 'Drive-Thru').".to_string());
    }
    let q_low = q_trim.to_ascii_lowercase();

    // Resolve mission metadata (exact table match first, then title substring)
    let mut matched_meta: Option<(&GxtMissionGroup, &GxtMissionCatalogItem)> = None;
    for grp in &cat.groups {
        for m in &grp.tables {
            if m.table.eq_ignore_ascii_case(q_trim) {
                matched_meta = Some((grp, m));
                break;
            }
        }
        if matched_meta.is_some() {
            break;
        }
    }
    if matched_meta.is_none() {
        for grp in &cat.groups {
            for m in &grp.tables {
                if m.title.to_ascii_lowercase().contains(&q_low) {
                    matched_meta = Some((grp, m));
                    break;
                }
            }
            if matched_meta.is_some() {
                break;
            }
        }
    }

    let target_table_name = matched_meta
        .map(|(_, m)| m.table.as_str())
        .unwrap_or(q_trim);

    let (gxt, _path, from_ml) = load_gxt_file_public(session, gxt_name, true, None)?;
    let table = gxt
        .tables
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(target_table_name))
        .ok_or_else(|| {
            format!(
                "Tabela/missão '{target_table_name}' não encontrada em '{gxt_name}'. Use gta_gxt_list_missions para ver as missões disponíveis."
            )
        })?;

    // Build hash -> ordered metadata map
    let mut order_map: HashMap<u32, &GxtOrderedEntryMeta> = HashMap::new();
    if let Some((_, meta)) = matched_meta {
        for oe in &meta.ordered_entries {
            order_map.insert(oe.h, oe);
        }
    }

    // Optional MAIN subgroup prefix filter
    let subgroup_prefixes: Option<&[String]> = if table.name.eq_ignore_ascii_case("MAIN") {
        main_subgroup.and_then(|sub_id| {
            let sub_low = sub_id.trim().to_ascii_lowercase();
            cat.main_subgroups
                .iter()
                .find(|s| {
                    s.id.eq_ignore_ascii_case(&sub_low)
                        || s.title.to_ascii_lowercase().contains(&sub_low)
                })
                .map(|s| s.key_prefixes.as_slice())
        })
    } else {
        None
    };

    let ctx_f = context_filter.map(|s| s.trim().to_ascii_lowercase());
    let sp_f = speaker_filter.map(|s| s.trim().to_ascii_lowercase());

    let mut lines: Vec<GxtScriptLine> = Vec::with_capacity(table.entries.len());
    for (idx, e) in table.entries.iter().enumerate() {
        if let Some(prefixes) = subgroup_prefixes {
            let key_up = e.key_name.as_deref().unwrap_or("").to_ascii_uppercase();
            if !prefixes
                .iter()
                .any(|p| key_up.starts_with(&p.to_ascii_uppercase()))
            {
                continue;
            }
        }

        let meta = order_map.get(&e.hash).copied();
        let context = meta
            .map(|m| m.c.clone())
            .unwrap_or_else(|| classify_fallback_context(&e.value).to_string());
        let order = meta.map(|m| m.o).unwrap_or(100_000 + idx as u32);

        let speaker_obj = meta
            .and_then(|m| m.s.as_deref())
            .and_then(|sid| cat.speakers.get(sid));

        let speaker_id = speaker_obj.map(|s| s.id.clone());
        let speaker_name = speaker_obj
            .map(|s| s.name.clone())
            .or_else(|| meta.and_then(|m| m.sn.clone()));
        let npc_model = if speaker_obj.is_none() {
            meta.and_then(|m| m.sn.as_deref())
                .and_then(resolve_npc_fallback_model)
        } else {
            None
        };
        let speaker_model = speaker_obj
            .map(|s| s.model.clone())
            .or_else(|| npc_model.map(|m| m.to_string()));
        let speaker_txd = speaker_obj
            .map(|s| s.txd.clone())
            .or_else(|| npc_model.map(|m| m.to_string()));
        let scene = meta.and_then(|m| m.sc.clone());

        if let Some(ref cf) = ctx_f {
            if !cf.is_empty() && cf != "all" && !context.eq_ignore_ascii_case(cf) {
                continue;
            }
        }

        if let Some(ref sf) = sp_f {
            if !sf.is_empty() {
                let m_id = speaker_id
                    .as_deref()
                    .map(|s| s.to_ascii_lowercase().contains(sf))
                    .unwrap_or(false);
                let m_name = speaker_name
                    .as_deref()
                    .map(|s| s.to_ascii_lowercase().contains(sf))
                    .unwrap_or(false);
                if !m_id && !m_name {
                    continue;
                }
            }
        }

        let audio = get_gxt_audio_map().get(&e.hash).cloned();

        lines.push(GxtScriptLine {
            order,
            key_name: e.key_name.clone(),
            key_hash_hex: format!("0x{:08X}", e.hash),
            context,
            speaker_id,
            speaker_name,
            speaker_model,
            speaker_txd,
            scene,
            audio,
            text: e.value.clone(),
        });
    }

    lines.sort_by(|a, b| {
        if a.order != b.order && (a.order < 100_000 || b.order < 100_000) {
            return a.order.cmp(&b.order);
        }
        context_rank(&a.context)
            .cmp(&context_rank(&b.context))
            .then_with(|| {
                let ka = a.key_name.as_deref().unwrap_or(&a.key_hash_hex);
                let kb = b.key_name.as_deref().unwrap_or(&b.key_hash_hex);
                ka.cmp(kb)
            })
    });

    let total_lines = lines.len();
    let max_items = if limit == 0 { 400 } else { limit.min(1000) };
    lines.truncate(max_items);

    Ok(GxtMissionScriptResult {
        gxt_name: gxt_name.to_string(),
        from_modloader: from_ml,
        table: table.name.clone(),
        title: matched_meta
            .map(|(_, m)| m.title.clone())
            .unwrap_or_else(|| table.name.clone()),
        giver: matched_meta
            .map(|(_, m)| m.giver.clone())
            .unwrap_or_else(|| "Custom".to_string()),
        group_id: matched_meta.map(|(g, _)| g.id.clone()),
        group_title: matched_meta.map(|(g, _)| g.title.clone()),
        wiki_matched: matched_meta.and_then(|(_, m)| m.wiki_matched).unwrap_or(0),
        total_lines,
        returned_lines: lines.len(),
        lines,
    })
}

static EMBEDDED_VOICE_MAP_JSON: &str = include_str!("../../../src/data/gxtAudioMap.json");

/// Query the embedded GXT voice/dubbing audio map (`SFX/SCRIPT` banks + cutscene `cuts.img` timings).
pub fn gxt_get_voice_map(
    table_filter: Option<&str>,
    key_filter: Option<&str>,
    limit: usize,
) -> Result<serde_json::Value, String> {
    let root: serde_json::Value = serde_json::from_str(EMBEDDED_VOICE_MAP_JSON)
        .map_err(|e| format!("Falha ao ler gxtAudioMap.json embutido: {e}"))?;

    let t_f = table_filter.map(|s| s.trim().to_ascii_uppercase());
    let k_f = key_filter.map(|s| s.trim().to_ascii_uppercase());
    let max_items = if limit == 0 { 150 } else { limit.min(1000) };

    let mut hits = Vec::new();
    if let Some(entries) = root.get("entries").and_then(|v| v.as_object()) {
        for (full_key, val) in entries {
            let up = full_key.to_ascii_uppercase();
            if let Some(ref tf) = t_f {
                if !tf.is_empty() && !up.starts_with(&format!("{tf}:")) && !up.contains(tf) {
                    continue;
                }
            }
            if let Some(ref kf) = k_f {
                if !kf.is_empty() && !up.contains(kf) {
                    continue;
                }
            }
            hits.push(serde_json::json!({
                "key": full_key,
                "audio": val
            }));
            if hits.len() >= max_items {
                break;
            }
        }
    }

    Ok(serde_json::json!({
        "stats": root.get("stats").cloned().unwrap_or(serde_json::Value::Null),
        "returned": hits.len(),
        "entries": hits
    }))
}
