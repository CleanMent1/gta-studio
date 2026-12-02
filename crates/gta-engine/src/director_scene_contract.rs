//! Caller-facing contract for Modo Diretor scenes (`.gtascene.json`) sent through `gta-mcp`.
//!
//! Owns three things the live viewport cannot tell an agent on its own:
//! - the coordinate conventions (actors in GTA Z-up, cameras in Three.js Y-up, `rotZ` heading);
//! - normalization of agent-friendly shorthand (camera keyframes in GTA space, missing ids/defaults);
//! - field-by-field validation with a JSON path, so malformed input fails before reaching the viewport
//!   and fields that the renderer ignores are reported instead of silently dropped.

use std::collections::HashSet;

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::director_service::{
    director_effects, DIRECTOR_ATTACH_BONES, DIRECTOR_MAX_DURATION_SECS, DIRECTOR_MIN_DURATION_SECS,
    LEGACY_DIRECTOR_EFFECTS,
};

/// Actor kinds understood by the Modo Diretor viewport.
pub const DIRECTOR_ACTOR_KINDS: &[&str] = &["ped", "vehicle", "prop", "light", "effect"];

/// Keyframe easings understood by the Modo Diretor timeline (`src/utils/directorMath.ts`).
pub const DIRECTOR_EASING_IDS: &[&str] = &[
    "smooth",
    "linear",
    "ease_in",
    "ease_out",
    "ease_in_out_expo",
    "ease_out_back",
    "ease_out_bounce",
    "ease_out_elastic",
    "cut",
    "step",
];

/// Camera easings that interpolate through a Catmull-Rom spline using the neighbouring keyframes.

/// Height the viewport adds above an actor's pivot when a camera keyframe tracks it.
const TRACK_HEIGHT_PED: f64 = 1.15;
const TRACK_HEIGHT_OTHER: f64 = 0.8;

/// Short, caller-visible statement of the scene coordinate conventions.
pub const DIRECTOR_SCENE_CONVENTIONS: &str = "CONVENÇÕES: (1) Atores: `pos` em coordenadas do GTA SA [x, y, z], Z para cima, em metros. Peds: z = chão + 1.0 (pivô na pelve); veículos: z = chão + 0.85 — use `placement_ready` de `gta_director_probe_ground`. (2) `rotZ` = heading em graus: 0 = olhando para +Y (norte), 90 = oeste (−X), 180 = sul (−Y), 270 = leste (+X); vetor frente = (−sin h, cos h). (3) Câmera: por padrão `pos`/`target` usam o espaço Three.js Y-up, que é o ponto do GTA convertido para [x, z, −y]. Passe `space: 'gta'` no keyframe (ou `cameraSpace: 'gta'` na cena/patch) para escrever [x, y, z] do GTA; o MCP converte. (4) `trackActorId` faz a câmera mirar o ator (ped +1.15 m, demais +0.8 m) nesse trecho; com ele, `target` pode ser omitido. (5) `easing` vale do keyframe até o próximo; 'cut'/'step' seguram o keyframe até o próximo (corte seco). Câmeras em 'smooth'/'ease_in'/'ease_out'/'ease_in_out_expo' usam spline Catmull-Rom só com vizinhos do mesmo plano: um corte separa os planos. (6) Ator com `keyframes`: o `pos`/`rot` do ator são ignorados; antes do primeiro keyframe ele fica no primeiro e depois do último fica no último. (7) Aparecer/sumir: `visibilityTrack: [{ time, visible }]` (degrau; antes da primeira chave vale `visible`). Trocar animação no meio da cena: `animTrack: [{ time, animName, ifpName?, animLoop?, animSpeed? }]` (o clipe começa em `time`; `animName: null` volta à pose neutra; use `animLoop: false` em clipes de transição como 'handsup' para segurar a pose final em vez de repetir o movimento). Ocultar partes do modelo: `hiddenTextures: ['nome']` (a parte fica invisível, não branca) e `textureTrack: [{ time, texture, visible }]` (degrau). O flash embutido de toda arma ('muzzle_texture4') começa oculto: mostre só durante os tiros com textureTrack. (8) Ped dentro de veículo: `attachment: { targetActorId: '<id do veículo>', offsetPos: [direita, frente, cima] }` no espaço local do veículo (boneId é ignorado) — o ped acompanha o veículo sem keyframes próprios; use uma animação sentada (ex.: 'CAR_sit' do 'ped.ifp').";

/// Statement of how `gta_director_patch_scene` applies its fields.
pub const DIRECTOR_PATCH_SEMANTICS: &str = "ORDEM DO PATCH: `actors` (substitui o elenco inteiro) → `upsertActors` (mescla campo a campo por `id`; um id novo precisa de `kind`, `modelName` e `pos`) → `removeActorIds`. Um mesmo id em `upsertActors` e `removeActorIds` é rejeitado. `cameraKeyframes` e `subtitles` substituem a lista inteira.";

/// One validation finding, addressed by a JSON path inside the scene or patch.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SceneIssue {
    pub path: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// Result of normalizing and validating a scene or patch.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SceneReport {
    /// Problems that would break rendering or make the request ambiguous; the request is refused.
    pub errors: Vec<SceneIssue>,
    /// Fields that are accepted but have no effect or look suspicious.
    pub warnings: Vec<SceneIssue>,
    /// Changes the MCP applied on the caller's behalf (coordinate conversion, filled defaults).
    pub normalized: Vec<SceneIssue>,
}

impl SceneReport {
    fn err(&mut self, path: impl Into<String>, message: impl Into<String>, hint: Option<&str>) {
        self.errors.push(SceneIssue {
            path: path.into(),
            message: message.into(),
            hint: hint.map(str::to_string),
        });
    }
    fn warn(&mut self, path: impl Into<String>, message: impl Into<String>, hint: Option<&str>) {
        self.warnings.push(SceneIssue {
            path: path.into(),
            message: message.into(),
            hint: hint.map(str::to_string),
        });
    }
    fn note(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.normalized.push(SceneIssue {
            path: path.into(),
            message: message.into(),
            hint: None,
        });
    }

    /// `true` when the request must be refused.
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// Caller-visible JSON summary (`errors`, `warnings`, `normalized`).
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }

    /// Human-readable refusal message listing every error (and warnings) with its path.
    /// `headline` names the refused input, e.g. "Cena inválida".
    pub fn refusal_message(&self, headline: &str) -> String {
        let mut out = format!(
            "{headline}: {} erro(s). Nada foi enviado ao Modo Diretor nem salvo.\n",
            self.errors.len()
        );
        for e in &self.errors {
            out.push_str(&format!("- {}: {}", e.path, e.message));
            if let Some(h) = &e.hint {
                out.push_str(&format!(" (dica: {h})"));
            }
            out.push('\n');
        }
        if !self.warnings.is_empty() {
            out.push_str(&format!("Avisos ({}):\n", self.warnings.len()));
            for w in &self.warnings {
                out.push_str(&format!("- {}: {}\n", w.path, w.message));
            }
        }
        out.push_str(&format!("\n{DIRECTOR_SCENE_CONVENTIONS}"));
        out
    }
}

/// Whether the payload is a complete scene or a live patch.
pub enum SceneInput<'a> {
    /// `gta_director_create_scene` payload.
    Full,
    /// `gta_director_patch_scene` payload; `live_actor_ids` comes from the bridge `status` when reachable.
    Patch {
        live_actor_ids: Option<&'a HashSet<String>>,
    },
}

const FULL_TOP_KEYS: &[&str] = &[
    "version",
    "title",
    "loadedRegions",
    "duration",
    "videoFormat",
    "video_format",
    "timeHours",
    "weatherId",
    "letterbox",
    "vignette",
    "actors",
    "cameraKeyframes",
    "subtitles",
    "cameraSpace",
];
const PATCH_TOP_KEYS: &[&str] = &[
    "title",
    "duration",
    "videoFormat",
    "video_format",
    "timeHours",
    "weatherId",
    "letterbox",
    "vignette",
    "actors",
    "upsertActors",
    "removeActorIds",
    "cameraKeyframes",
    "subtitles",
    "cameraSpace",
];
const COMMON_ACTOR_KEYS: &[&str] = &[
    "id",
    "name",
    "kind",
    "modelName",
    "txdName",
    "assetSource",
    "modFolder",
    "visible",
    "pos",
    "rotX",
    "rotY",
    "rotZ",
    "scale",
    "keyframes",
    "attachment",
    "visibilityTrack",
    "hiddenTextures",
    "textureTrack",
    // Present on every actor in the viewport model (`DirectorActor`), even though only peds animate.
    "animSpeed",
    "animLoop",
    "animStartTime",
    "rootLock",
];
const PED_KEYS: &[&str] = &[
    "ifpName",
    "ifpRef",
    "animName",
    "weaponModel",
    "weaponTxd",
    "cjOutfit",
    "cjOutfitPreset",
    "animTrack",
];
const VISIBILITY_KEY_KEYS: &[&str] = &["time", "visible"];
const TEXTURE_KEY_KEYS: &[&str] = &["time", "texture", "visible"];
const ANIM_KEY_KEYS: &[&str] = &["time", "animName", "ifpName", "ifpRef", "animLoop", "animSpeed"];
const VEHICLE_KEYS: &[&str] = &["color1", "color2", "wheelSpinSpeed", "headlightsOn"];
const LIGHT_KEYS: &[&str] = &["lightColor", "lightIntensity", "lightDistance"];
const EFFECT_KEYS: &[&str] = &[
    "effectType",
    "effectStartTime",
    "effectEndTime",
    "effectLoop",
    "effectTriggers",
];
/// Fields of the former synthetic effects; official FX systems carry their own colours and sizes.
const LEGACY_EFFECT_KEYS: &[&str] = &["effectColor", "effectSecondaryColor", "effectIntensity"];

/// Map a former synthetic effect onto the official system and drop its styling fields.
fn migrate_legacy_effect(a: &mut Map<String, Value>, path: &str, rep: &mut SceneReport) {
    for key in LEGACY_EFFECT_KEYS {
        if a.remove(*key).is_some() {
            rep.warn(
                format!("{path}.{key}"),
                "removido: os efeitos oficiais do effects.fxp têm cor e tamanho próprios",
                None,
            );
        }
    }
    let Some(ty) = a.get("effectType").and_then(Value::as_str).map(str::to_ascii_lowercase) else {
        return;
    };
    if director_effects().iter().any(|e| e.effect_type.eq_ignore_ascii_case(&ty)) {
        return;
    }
    match LEGACY_DIRECTOR_EFFECTS.iter().find(|(old, _)| *old == ty) {
        Some((old, Some(official))) => {
            a.insert("effectType".into(), json!(official));
            if a.get("modelName").and_then(Value::as_str) == Some(*old) {
                a.insert("modelName".into(), json!(official));
            }
            rep.warn(
                format!("{path}.effectType"),
                format!("'{old}' era um efeito sintético do Diretor; trocado pelo sistema oficial '{official}'"),
                Some("liste os sistemas com gta_director_search_assets(category='effects')"),
            );
        }
        Some((old, None)) => rep.err(
            format!("{path}.effectType"),
            format!("'{old}' era um efeito sintético do Diretor e o jogo não tem sistema equivalente"),
            Some("escolha um sistema oficial com gta_director_search_assets(category='effects')"),
        ),
        None => rep.warn(
            format!("{path}.effectType"),
            format!("'{ty}' não está no effects.fxp original; só funciona se o effects.fxp da instalação (mod) o tiver"),
            Some("liste os sistemas com gta_director_search_assets(category='effects')"),
        ),
    }
}
const ACTOR_KF_KEYS: &[&str] = &[
    "id", "time", "pos", "rotX", "rotY", "rotZ", "scale", "easing",
];
const CAMERA_KF_KEYS: &[&str] = &[
    "id",
    "time",
    "pos",
    "target",
    "fov",
    "easing",
    "trackActorId",
    "space",
];
const SUBTITLE_KEYS: &[&str] = &["id", "startTime", "endTime", "speaker", "text"];
const ATTACHMENT_KEYS: &[&str] = &["targetActorId", "boneId", "offsetPos", "offsetRot", "seat"];
/// Vehicle seats resolved from the DFF `ped_frontseat` / `ped_backseat` dummies.
const ATTACHMENT_SEATS: &[&str] = &["driver", "passenger", "rear_left", "rear_right"];

/// Common wrong names agents use, mapped to the real field.
const KEY_ALIASES: &[(&str, &str)] = &[
    ("model", "modelName"),
    ("modelname", "modelName"),
    ("txd", "txdName"),
    ("position", "pos"),
    ("heading", "rotZ"),
    ("rotation", "rotZ"),
    ("anim", "animName"),
    ("animation", "animName"),
    ("ifp", "ifpName"),
    ("weapon", "weaponModel"),
    ("track", "trackActorId"),
    ("trackactor", "trackActorId"),
    ("lookat", "target"),
    ("look_at", "target"),
    ("lookAtActorId", "trackActorId"),
    ("start", "startTime"),
    ("end", "endTime"),
    ("outfit", "cjOutfit"),
    ("preset", "cjOutfitPreset"),
];

fn suggest_key(key: &str, known: &[&str]) -> Option<String> {
    let lower = key.to_ascii_lowercase();
    if let Some((_, real)) = KEY_ALIASES
        .iter()
        .find(|(alias, _)| alias.eq_ignore_ascii_case(key))
    {
        if known.contains(real) {
            return Some((*real).to_string());
        }
    }
    if let Some(k) = known.iter().find(|k| k.to_ascii_lowercase() == lower) {
        return Some((*k).to_string());
    }
    known
        .iter()
        .map(|k| (k, levenshtein(&lower, &k.to_ascii_lowercase())))
        .filter(|(_, d)| *d <= 2)
        .min_by_key(|(_, d)| *d)
        .map(|(k, _)| (*k).to_string())
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

fn check_unknown_keys(obj: &Map<String, Value>, known: &[&str], path: &str, rep: &mut SceneReport) {
    for key in obj.keys() {
        if known.contains(&key.as_str()) {
            continue;
        }
        match suggest_key(key, known) {
            Some(s) => rep.warn(
                format!("{path}.{key}"),
                format!("campo desconhecido, será ignorado; você quis dizer `{s}`?"),
                None,
            ),
            None => rep.warn(
                format!("{path}.{key}"),
                "campo desconhecido, será ignorado",
                None,
            ),
        }
    }
}

fn as_vec3(v: &Value) -> Option<[f64; 3]> {
    let arr = v.as_array()?;
    if arr.len() != 3 {
        return None;
    }
    let mut out = [0.0; 3];
    for (i, item) in arr.iter().enumerate() {
        let n = item.as_f64()?;
        if !n.is_finite() {
            return None;
        }
        out[i] = n;
    }
    Some(out)
}

fn check_vec3(
    obj: &Map<String, Value>,
    key: &str,
    path: &str,
    required: bool,
    rep: &mut SceneReport,
) -> Option<[f64; 3]> {
    match obj.get(key) {
        None | Some(Value::Null) => {
            if required {
                rep.err(
                    format!("{path}.{key}"),
                    "obrigatório: array de 3 números [x, y, z]",
                    None,
                );
            }
            None
        }
        Some(v) => {
            let parsed = as_vec3(v);
            if parsed.is_none() {
                rep.err(
                    format!("{path}.{key}"),
                    format!("deve ser um array de 3 números finitos, recebido {v}"),
                    None,
                );
            }
            parsed
        }
    }
}

fn check_number(
    obj: &Map<String, Value>,
    key: &str,
    path: &str,
    rep: &mut SceneReport,
) -> Option<f64> {
    match obj.get(key) {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_f64().filter(|n| n.is_finite()) {
            Some(n) => Some(n),
            None => {
                rep.err(
                    format!("{path}.{key}"),
                    format!("deve ser um número, recebido {v}"),
                    None,
                );
                None
            }
        },
    }
}

fn check_bool(obj: &Map<String, Value>, key: &str, path: &str, rep: &mut SceneReport) {
    if let Some(v) = obj.get(key) {
        if !v.is_boolean() && !v.is_null() {
            rep.err(
                format!("{path}.{key}"),
                format!("deve ser true/false, recebido {v}"),
                None,
            );
        }
    }
}

fn check_string(
    obj: &Map<String, Value>,
    key: &str,
    path: &str,
    rep: &mut SceneReport,
) -> Option<String> {
    match obj.get(key) {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(v) => {
            rep.err(
                format!("{path}.{key}"),
                format!("deve ser texto, recebido {v}"),
                None,
            );
            None
        }
    }
}

fn check_enum(
    obj: &Map<String, Value>,
    key: &str,
    allowed: &[&str],
    path: &str,
    rep: &mut SceneReport,
) -> Option<String> {
    let s = check_string(obj, key, path, rep)?;
    if allowed.contains(&s.as_str()) {
        Some(s)
    } else {
        rep.err(
            format!("{path}.{key}"),
            format!("valor '{s}' inválido; aceitos: {}", allowed.join(", ")),
            None,
        );
        None
    }
}

fn is_hex_color(s: &str) -> bool {
    let h = s.strip_prefix('#').unwrap_or("");
    (h.len() == 6 || h.len() == 3) && h.chars().all(|c| c.is_ascii_hexdigit())
}

fn check_color(obj: &Map<String, Value>, key: &str, path: &str, rep: &mut SceneReport) {
    if let Some(s) = check_string(obj, key, path, rep) {
        if !is_hex_color(&s) {
            rep.err(
                format!("{path}.{key}"),
                format!("cor '{s}' inválida"),
                Some("use hexadecimal '#RRGGBB', ex.: '#4b5d3b'"),
            );
        }
    }
}

fn gta_to_three(p: [f64; 3]) -> [f64; 3] {
    [p[0], p[2], -p[1]]
}

fn three_to_gta(p: [f64; 3]) -> [f64; 3] {
    [p[0], -p[2], p[1]]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Actor reference data gathered from the scene, used by camera/attachment checks.
#[derive(Clone)]
struct ActorRef {
    kind: String,
    /// GTA position at the start of the timeline (first keyframe or `pos`).
    start_gta: Option<[f64; 3]>,
}

/// Normalize and validate a scene (`SceneInput::Full`) or a live patch (`SceneInput::Patch`) in place.
///
/// `ifp_known` answers whether an `.ifp` name exists in the GTA catalog.
pub fn normalize_and_validate_scene(
    scene: &mut Value,
    input: SceneInput<'_>,
    ifp_known: &dyn Fn(&str) -> bool,
) -> SceneReport {
    let mut rep = SceneReport::default();
    let is_patch = matches!(input, SceneInput::Patch { .. });
    let live_ids = match input {
        SceneInput::Patch { live_actor_ids } => live_actor_ids,
        SceneInput::Full => None,
    };
    let root = if is_patch { "patch" } else { "scene" };

    let Some(obj) = scene.as_object_mut() else {
        rep.err(root, "deve ser um objeto JSON", None);
        return rep;
    };
    check_unknown_keys(
        obj,
        if is_patch {
            PATCH_TOP_KEYS
        } else {
            FULL_TOP_KEYS
        },
        root,
        &mut rep,
    );

    check_string(obj, "title", root, &mut rep);
    if let Some(v) = obj.get("loadedRegions") {
        let ok = v.as_array().is_some_and(|a| a.iter().all(Value::is_string));
        if !ok {
            rep.err(
                format!("{root}.loadedRegions"),
                "deve ser um array de nomes de região (ex.: ['countN2'])",
                None,
            );
        }
    } else if !is_patch {
        rep.warn(
            format!("{root}.loadedRegions"),
            "nenhuma região do mapa será carregada; a cena fica sem cenário",
            Some("informe a região IPL da locação, ex.: ['countN2'] para a Área 69"),
        );
    }
    let duration = check_number(obj, "duration", root, &mut rep);
    if let Some(d) = duration {
        let (lo, hi) = (
            f64::from(DIRECTOR_MIN_DURATION_SECS),
            f64::from(DIRECTOR_MAX_DURATION_SECS),
        );
        if d < lo || d > hi {
            rep.warn(
                format!("{root}.duration"),
                format!("{d}s fora de {lo}..{hi}s; será limitado a esse intervalo"),
                None,
            );
        }
    }
    let timeline_end = duration
        .map(|d| {
            d.clamp(
                f64::from(DIRECTOR_MIN_DURATION_SECS),
                f64::from(DIRECTOR_MAX_DURATION_SECS),
            )
        })
        .or(if is_patch { None } else { Some(15.0) });
    if let Some(fmt) = obj.get("videoFormat").or_else(|| obj.get("video_format")) {
        let ok = fmt.as_str().is_some_and(|s| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "horizontal"
                    | "vertical"
                    | "16:9"
                    | "9:16"
                    | "portrait"
                    | "shorts"
                    | "reels"
                    | "tiktok"
            )
        });
        if !ok {
            rep.err(
                format!("{root}.videoFormat"),
                format!("valor {fmt} inválido; use 'horizontal' (16:9) ou 'vertical' (9:16)"),
                None,
            );
        }
    }
    if let Some(h) = check_number(obj, "timeHours", root, &mut rep) {
        if !(0.0..24.0).contains(&h) {
            rep.err(
                format!("{root}.timeHours"),
                format!("{h} fora de 0..24 (hora do dia, ex.: 19.8 = 19:48)"),
                None,
            );
        }
    }
    match obj.get("weatherId") {
        None | Some(Value::Null) => {}
        Some(v) => match v.as_i64() {
            Some(w) if (0..=45).contains(&w) => {}
            _ => rep.err(
                format!("{root}.weatherId"),
                format!("deve ser um inteiro 0..45 ou null, recebido {v}"),
                None,
            ),
        },
    }
    check_bool(obj, "letterbox", root, &mut rep);
    check_bool(obj, "vignette", root, &mut rep);

    let scene_cam_space = match obj.get("cameraSpace") {
        None | Some(Value::Null) => "threejs".to_string(),
        Some(Value::String(s)) if s == "gta" || s == "threejs" => s.clone(),
        Some(v) => {
            rep.err(
                format!("{root}.cameraSpace"),
                format!("valor {v} inválido; use 'gta' ou 'threejs'"),
                None,
            );
            "threejs".to_string()
        }
    };
    obj.remove("cameraSpace");

    // ---- Actors -------------------------------------------------------------------------------
    let mut known_actors: std::collections::HashMap<String, ActorRef> =
        std::collections::HashMap::new();
    if let Some(ids) = live_ids {
        for id in ids {
            known_actors.insert(
                id.clone(),
                ActorRef {
                    kind: String::new(),
                    start_gta: None,
                },
            );
        }
    }
    let mut removed: HashSet<String> = HashSet::new();
    if let Some(v) = obj.get("removeActorIds") {
        match v.as_array() {
            Some(arr) => {
                for (i, id) in arr.iter().enumerate() {
                    match id.as_str() {
                        Some(s) => {
                            removed.insert(s.to_string());
                        }
                        None => rep.err(
                            format!("{root}.removeActorIds[{i}]"),
                            "deve ser o id (texto) de um ator",
                            None,
                        ),
                    }
                }
            }
            None => rep.err(
                format!("{root}.removeActorIds"),
                "deve ser um array de ids",
                None,
            ),
        }
    }

    for list_key in ["actors", "upsertActors"] {
        if !obj.contains_key(list_key) {
            continue;
        }
        let full_list = list_key == "actors";
        if full_list && is_patch {
            known_actors.clear();
        }
        let Some(arr) = obj.get_mut(list_key).and_then(Value::as_array_mut) else {
            rep.err(
                format!("{root}.{list_key}"),
                "deve ser um array de atores",
                None,
            );
            continue;
        };
        let mut seen: HashSet<String> = HashSet::new();
        for (i, actor) in arr.iter_mut().enumerate() {
            let path = format!("{root}.{list_key}[{i}]");
            let Some(a) = actor.as_object_mut() else {
                rep.err(&path, "deve ser um objeto ator", None);
                continue;
            };
            let id = match a.get("id").and_then(Value::as_str).map(str::trim) {
                Some(s) if !s.is_empty() => s.to_string(),
                _ => {
                    rep.err(
                        format!("{path}.id"),
                        "obrigatório: id único (texto) do ator",
                        None,
                    );
                    continue;
                }
            };
            if !seen.insert(id.clone()) {
                rep.err(
                    format!("{path}.id"),
                    format!("id '{id}' repetido na mesma lista"),
                    None,
                );
            }
            if list_key == "upsertActors" && removed.contains(&id) {
                rep.err(
                    format!("{path}.id"),
                    format!("'{id}' está em upsertActors e em removeActorIds; o patch remove depois de inserir, então o ator sumiria"),
                    Some("tire o id de uma das duas listas"),
                );
            }
            let previous_kind = known_actors
                .get(&id)
                .map(|r| r.kind.clone())
                .filter(|k| !k.is_empty());
            let is_existing = known_actors.contains_key(&id);
            let is_complete = full_list || !is_patch || !is_existing;
            let kind =
                check_enum(a, "kind", DIRECTOR_ACTOR_KINDS, &path, &mut rep).or(previous_kind);
            if is_complete {
                if !a.contains_key("kind") {
                    let why = if list_key == "upsertActors" && live_ids.is_some() {
                        format!("ator '{id}' não existe na cena ao vivo; um ator novo precisa de `kind`")
                    } else {
                        "obrigatório: 'ped' | 'vehicle' | 'prop' | 'light' | 'effect'".to_string()
                    };
                    if list_key == "upsertActors" && live_ids.is_none() {
                        // Live cast unknown: cannot tell new from existing, keep it a partial patch.
                    } else {
                        rep.err(format!("{path}.kind"), why, None);
                    }
                }
                let needs_model = matches!(kind.as_deref(), Some("ped" | "vehicle" | "prop"));
                if needs_model
                    && a.get("modelName")
                        .and_then(Value::as_str)
                        .is_none_or(|s| s.trim().is_empty())
                {
                    if !(list_key == "upsertActors"
                        && live_ids.is_none()
                        && !a.contains_key("kind"))
                    {
                        rep.err(format!("{path}.modelName"), "obrigatório para ped/vehicle/prop (ex.: 'cj', 'truth', 'army', 'patriot')", None);
                    }
                }
                if !a.contains_key("pos") && !a.contains_key("attachment") {
                    if !(list_key == "upsertActors"
                        && live_ids.is_none()
                        && !a.contains_key("kind"))
                    {
                        rep.err(
                            format!("{path}.pos"),
                            "obrigatório: [x, y, z] em coordenadas do GTA (Z para cima)",
                            None,
                        );
                    }
                }
            }
            migrate_legacy_effect(a, &path, &mut rep);
            check_unknown_keys(
                a,
                &[
                    COMMON_ACTOR_KEYS,
                    PED_KEYS,
                    VEHICLE_KEYS,
                    LIGHT_KEYS,
                    EFFECT_KEYS,
                ]
                .concat(),
                &path,
                &mut rep,
            );
            // The viewport reads `name`, `modelName` and `txdName` as strings on every actor (e.g.
            // `actor.txdName.toLowerCase()`); a missing one breaks the live render.
            let has_kind_spec = a.contains_key("kind");
            if is_complete && (has_kind_spec || !is_patch) {
                let mut filled: Vec<&str> = Vec::new();
                if a.get("name").and_then(Value::as_str).is_none() {
                    a.insert("name".into(), json!(id.clone()));
                    filled.push("name");
                }
                if a.get("modelName").and_then(Value::as_str).is_none()
                    && matches!(kind.as_deref(), Some("light" | "effect"))
                {
                    a.insert("modelName".into(), json!(""));
                    filled.push("modelName");
                }
                let model = a
                    .get("modelName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let is_cj = matches!(
                    model.to_ascii_lowercase().as_str(),
                    "cj" | "player" | "carl"
                );
                if a.get("txdName").and_then(Value::as_str).is_none() && !is_cj {
                    a.insert("txdName".into(), json!(model));
                    filled.push("txdName");
                }
                if !filled.is_empty() {
                    rep.note(
                        &path,
                        format!(
                            "campos ausentes preenchidos: {} (txdName = modelName)",
                            filled.join(", ")
                        ),
                    );
                }
            }
            check_string(a, "name", &path, &mut rep);
            check_string(a, "modelName", &path, &mut rep);
            check_string(a, "txdName", &path, &mut rep);
            check_enum(
                a,
                "assetSource",
                &["original", "modloader"],
                &path,
                &mut rep,
            );
            check_bool(a, "visible", &path, &mut rep);
            let pos = check_vec3(a, "pos", &path, false, &mut rep);
            for k in ["rotX", "rotY", "rotZ"] {
                check_number(a, k, &path, &mut rep);
            }
            if let Some(s) = check_number(a, "scale", &path, &mut rep) {
                if s <= 0.0 {
                    rep.err(format!("{path}.scale"), "deve ser maior que 0", None);
                }
            }

            // Fields that only the matching kind renders.
            if let Some(k) = kind.as_deref() {
                let groups: [(&[&str], &str); 4] = [
                    (PED_KEYS, "ped"),
                    (VEHICLE_KEYS, "vehicle"),
                    (LIGHT_KEYS, "light"),
                    (EFFECT_KEYS, "effect"),
                ];
                for (keys, owner) in groups {
                    if owner == k {
                        continue;
                    }
                    for key in keys.iter().filter(|key| a.contains_key(**key)) {
                        rep.warn(
                            format!("{path}.{key}"),
                            format!("só tem efeito em atores kind='{owner}'; este é '{k}', então será ignorado"),
                            None,
                        );
                    }
                }
            }

            // Ped fields.
            if let Some(ifp) = check_string(a, "ifpName", &path, &mut rep) {
                if !ifp_known(&ifp) {
                    rep.err(
                        format!("{path}.ifpName"),
                        format!("'{ifp}' não existe no catálogo .ifp desta instalação; a animação não tocaria"),
                        Some("use gta_director_search_assets(category='animations') ou gta_director_peek_ifp"),
                    );
                }
            }
            if a.get("animName").and_then(Value::as_str).is_some()
                && !a.contains_key("ifpName")
                && !a.contains_key("ifpRef")
                && kind.as_deref() == Some("ped")
                && is_complete
            {
                rep.warn(
                    format!("{path}.animName"),
                    "animName sem ifpName: o viewport não sabe de qual .ifp tirar a animação",
                    Some("informe ifpName, ex.: 'ped.ifp'"),
                );
            }
            check_string(a, "animName", &path, &mut rep);
            if let Some(s) = check_number(a, "animSpeed", &path, &mut rep) {
                if s <= 0.0 {
                    rep.err(format!("{path}.animSpeed"), "deve ser maior que 0", None);
                }
            }
            check_bool(a, "animLoop", &path, &mut rep);
            check_number(a, "animStartTime", &path, &mut rep);
            check_bool(a, "rootLock", &path, &mut rep);

            // Vehicle / light / effect fields.
            check_color(a, "color1", &path, &mut rep);
            check_color(a, "color2", &path, &mut rep);
            check_number(a, "wheelSpinSpeed", &path, &mut rep);
            check_bool(a, "headlightsOn", &path, &mut rep);
            check_color(a, "lightColor", &path, &mut rep);
            check_number(a, "lightIntensity", &path, &mut rep);
            check_number(a, "lightDistance", &path, &mut rep);
            check_string(a, "effectType", &path, &mut rep);
            if let Some(v) = a.get("effectTriggers") {
                match v.as_array() {
                    Some(list) => {
                        for (i, t) in list.iter().enumerate() {
                            if !t.as_f64().is_some_and(|t| t.is_finite() && t >= 0.0) {
                                rep.err(
                                    format!("{path}.effectTriggers[{i}]"),
                                    "deve ser um tempo em segundos >= 0",
                                    None,
                                );
                            }
                        }
                    }
                    None => rep.err(
                        format!("{path}.effectTriggers"),
                        "deve ser uma lista de tempos em segundos, ex.: [10.45, 10.57]",
                        None,
                    ),
                }
            }
            let fx_start = check_number(a, "effectStartTime", &path, &mut rep);
            let fx_end = check_number(a, "effectEndTime", &path, &mut rep);
            if let (Some(s), Some(e)) = (fx_start, fx_end) {
                if e <= s {
                    rep.err(
                        format!("{path}.effectEndTime"),
                        format!("{e}s deve ser maior que effectStartTime ({s}s)"),
                        None,
                    );
                }
            }
            check_bool(a, "effectLoop", &path, &mut rep);
            if kind.as_deref() == Some("effect") && is_complete && fx_end.is_none() {
                if let Some(end) = timeline_end {
                    if end > 6.0 {
                        rep.warn(
                            format!("{path}.effectEndTime"),
                            format!("sem effectEndTime o efeito termina em 6s, antes do fim da cena ({end}s)"),
                            None,
                        );
                    }
                }
            }

            // Keyframes.
            let base_rot = [
                a.get("rotX").and_then(Value::as_f64).unwrap_or(0.0),
                a.get("rotY").and_then(Value::as_f64).unwrap_or(0.0),
                a.get("rotZ").and_then(Value::as_f64).unwrap_or(0.0),
            ];
            let base_scale = a.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
            let mut first_kf: Option<(f64, [f64; 3])> = None;
            if let Some(kv) = a.get_mut("keyframes") {
                match kv.as_array_mut() {
                    None => rep.err(format!("{path}.keyframes"), "deve ser um array", None),
                    Some(kfs) => {
                        let mut filled: Vec<String> = Vec::new();
                        let mut times: Vec<f64> = Vec::new();
                        for (j, kf) in kfs.iter_mut().enumerate() {
                            let kp = format!("{path}.keyframes[{j}]");
                            let Some(k) = kf.as_object_mut() else {
                                rep.err(&kp, "deve ser um objeto keyframe", None);
                                continue;
                            };
                            check_unknown_keys(k, ACTOR_KF_KEYS, &kp, &mut rep);
                            let t = check_number(k, "time", &kp, &mut rep);
                            if !k.contains_key("time") {
                                rep.err(
                                    format!("{kp}.time"),
                                    "obrigatório: instante em segundos",
                                    None,
                                );
                            }
                            let p = check_vec3(k, "pos", &kp, true, &mut rep);
                            check_enum(k, "easing", DIRECTOR_EASING_IDS, &kp, &mut rep);
                            if let Some(t) = t {
                                if t < 0.0 {
                                    rep.err(format!("{kp}.time"), "não pode ser negativo", None);
                                }
                                if let Some(end) = timeline_end {
                                    if t > end + 1e-6 {
                                        rep.warn(
                                            format!("{kp}.time"),
                                            format!("{t}s está depois do fim da cena ({end}s)"),
                                            None,
                                        );
                                    }
                                }
                                if times.iter().any(|x| (x - t).abs() < 1e-6) {
                                    rep.warn(format!("{kp}.time"), format!("outro keyframe já usa {t}s; um deles será ignorado na interpolação"), None);
                                }
                                times.push(t);
                                if let Some(p) = p {
                                    if first_kf.is_none_or(|(ft, _)| t < ft) {
                                        first_kf = Some((t, p));
                                    }
                                }
                            }
                            for (key, default) in [
                                ("rotX", base_rot[0]),
                                ("rotY", base_rot[1]),
                                ("rotZ", base_rot[2]),
                                ("scale", base_scale),
                            ] {
                                match k.get(key) {
                                    None | Some(Value::Null) => {
                                        k.insert(key.into(), json!(default));
                                        filled.push(key.to_string());
                                    }
                                    Some(_) => {
                                        check_number(k, key, &kp, &mut rep);
                                    }
                                }
                            }
                            if k.get("id").and_then(Value::as_str).is_none() {
                                k.insert("id".into(), json!(format!("{id}_kf{j}")));
                                filled.push("id".into());
                            }
                        }
                        if !filled.is_empty() {
                            filled.sort();
                            filled.dedup();
                            rep.note(
                                format!("{path}.keyframes"),
                                format!(
                                    "campos ausentes preenchidos com os valores do ator: {}",
                                    filled.join(", ")
                                ),
                            );
                        }
                    }
                }
            }

            // Visibility and animation tracks.
            if let Some(tv) = a.get("visibilityTrack") {
                let tp = format!("{path}.visibilityTrack");
                match tv.as_array() {
                    None => rep.err(&tp, "deve ser um array de { time, visible }", None),
                    Some(keys) => {
                        for (j, k) in keys.iter().enumerate() {
                            let kp = format!("{tp}[{j}]");
                            let Some(ko) = k.as_object() else {
                                rep.err(&kp, "deve ser um objeto { time, visible }", None);
                                continue;
                            };
                            check_unknown_keys(ko, VISIBILITY_KEY_KEYS, &kp, &mut rep);
                            if check_number(ko, "time", &kp, &mut rep).is_none() {
                                rep.err(format!("{kp}.time"), "obrigatório: instante em segundos", None);
                            }
                            if !ko.get("visible").is_some_and(Value::is_boolean) {
                                rep.err(format!("{kp}.visible"), "obrigatório: true/false", None);
                            }
                        }
                    }
                }
            }
            if let Some(hv) = a.get("hiddenTextures") {
                let hp = format!("{path}.hiddenTextures");
                match hv.as_array() {
                    Some(items) if items.iter().all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())) => {}
                    _ => rep.err(&hp, "deve ser um array de nomes de textura, ex.: [\"muzzle_texture4\"]", None),
                }
            }
            if let Some(tv) = a.get("textureTrack") {
                let tp = format!("{path}.textureTrack");
                match tv.as_array() {
                    None => rep.err(&tp, "deve ser um array de { time, texture, visible }", None),
                    Some(keys) => {
                        for (j, k) in keys.iter().enumerate() {
                            let kp = format!("{tp}[{j}]");
                            let Some(ko) = k.as_object() else {
                                rep.err(&kp, "deve ser um objeto { time, texture, visible }", None);
                                continue;
                            };
                            check_unknown_keys(ko, TEXTURE_KEY_KEYS, &kp, &mut rep);
                            if check_number(ko, "time", &kp, &mut rep).is_none() {
                                rep.err(format!("{kp}.time"), "obrigatório: instante em segundos", None);
                            }
                            if !ko.get("texture").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty()) {
                                rep.err(format!("{kp}.texture"), "obrigatório: nome da textura (ex.: 'muzzle_texture4', o flash da arma)", None);
                            }
                            if !ko.get("visible").is_some_and(Value::is_boolean) {
                                rep.err(format!("{kp}.visible"), "obrigatório: true/false", None);
                            }
                        }
                    }
                }
            }
            if let Some(tv) = a.get("animTrack") {
                let tp = format!("{path}.animTrack");
                match tv.as_array() {
                    None => rep.err(&tp, "deve ser um array de { time, animName, ifpName? }", None),
                    Some(keys) => {
                        let has_base_ifp = a.contains_key("ifpName") || a.contains_key("ifpRef");
                        for (j, k) in keys.iter().enumerate() {
                            let kp = format!("{tp}[{j}]");
                            let Some(ko) = k.as_object() else {
                                rep.err(&kp, "deve ser um objeto { time, animName, ifpName? }", None);
                                continue;
                            };
                            check_unknown_keys(ko, ANIM_KEY_KEYS, &kp, &mut rep);
                            if check_number(ko, "time", &kp, &mut rep).is_none() {
                                rep.err(format!("{kp}.time"), "obrigatório: instante em segundos", None);
                            }
                            match ko.get("animName") {
                                Some(Value::String(_)) | Some(Value::Null) => {}
                                _ => rep.err(format!("{kp}.animName"), "obrigatório: nome da animação (ou null para a pose neutra)", None),
                            }
                            if let Some(ifp) = check_string(ko, "ifpName", &kp, &mut rep) {
                                if !ifp_known(&ifp) {
                                    rep.err(format!("{kp}.ifpName"), format!("'{ifp}' não existe no catálogo .ifp desta instalação"), None);
                                }
                            } else if !has_base_ifp && j == 0 && ko.get("animName").is_some_and(Value::is_string) {
                                rep.warn(format!("{kp}.ifpName"), "sem ifpName aqui nem no ator: o viewport não sabe de qual .ifp tirar a animação", Some("informe ifpName, ex.: 'ped.ifp'"));
                            }
                            if let Some(s) = check_number(ko, "animSpeed", &kp, &mut rep) {
                                if s <= 0.0 {
                                    rep.err(format!("{kp}.animSpeed"), "deve ser maior que 0", None);
                                }
                            }
                            check_bool(ko, "animLoop", &kp, &mut rep);
                        }
                    }
                }
            }

            // Attachment.
            if let Some(att) = a.get_mut("attachment") {
                if !att.is_null() {
                    let ap = format!("{path}.attachment");
                    match att.as_object_mut() {
                        None => rep.err(&ap, "deve ser um objeto { targetActorId, boneId, offsetPos, offsetRot } ou null", None),
                        Some(at) => {
                            check_unknown_keys(at, ATTACHMENT_KEYS, &ap, &mut rep);
                            if at.get("targetActorId").and_then(Value::as_str).is_none() {
                                rep.err(format!("{ap}.targetActorId"), "obrigatório: id do ped (bone) ou veículo/prop (espaço local) que recebe o attach", None);
                            }
                            match at.get("boneId").and_then(Value::as_i64) {
                                // Required only for ped targets; checked once the target kind is known.
                                None => {
                                    at.insert("boneId".into(), json!(0));
                                }
                                Some(0) => {}
                                Some(b) if !DIRECTOR_ATTACH_BONES.iter().any(|x| i64::from(x.bone_id) == b) => rep.warn(
                                    format!("{ap}.boneId"),
                                    format!("bone {b} não está na lista dos 17 bones de attach"),
                                    Some("veja gta_director_search_assets(category='bones')"),
                                ),
                                Some(_) => {}
                            }
                            match at.get("seat") {
                                None | Some(Value::Null) => {}
                                Some(Value::String(s)) if ATTACHMENT_SEATS.contains(&s.as_str()) => {}
                                Some(other) => rep.err(
                                    format!("{ap}.seat"),
                                    format!("assento inválido {other}; use um de {ATTACHMENT_SEATS:?}"),
                                    None,
                                ),
                            }
                            for key in ["offsetPos", "offsetRot"] {
                                if at.get(key).is_none_or(Value::is_null) {
                                    at.insert(key.into(), json!([0.0, 0.0, 0.0]));
                                    rep.note(format!("{ap}.{key}"), "ausente; preenchido com [0, 0, 0]");
                                } else {
                                    check_vec3(at, key, &ap, true, &mut rep);
                                }
                            }
                        }
                    }
                }
            }

            // The viewport reads `pos` on every actor; an attached actor gets its transform from the
            // target, so a placeholder is enough.
            if is_complete
                && a.get("attachment").is_some_and(|v| !v.is_null())
                && a.get("pos").is_none_or(Value::is_null)
            {
                a.insert("pos".into(), json!([0.0, 0.0, 0.0]));
                rep.note(format!("{path}.pos"), "ausente; o attach define a posição (preenchido com [0, 0, 0])");
            }
            let start_gta = first_kf.map(|(_, p)| p).or(pos);
            let entry = known_actors.entry(id.clone()).or_insert(ActorRef {
                kind: String::new(),
                start_gta: None,
            });
            if let Some(k) = kind {
                entry.kind = k;
            }
            if start_gta.is_some() {
                entry.start_gta = start_gta;
            }
        }
    }
    for id in &removed {
        known_actors.remove(id);
    }

    // Attachment targets must exist once the patch/scene is applied.
    for list_key in ["actors", "upsertActors"] {
        let Some(arr) = obj.get(list_key).and_then(Value::as_array) else {
            continue;
        };
        for (i, actor) in arr.iter().enumerate() {
            let Some(target) = actor
                .get("attachment")
                .and_then(|a| a.get("targetActorId"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let resolvable = known_actors.contains_key(target) || (is_patch && live_ids.is_none());
            if !resolvable {
                rep.err(
                    format!("{root}.{list_key}[{i}].attachment.targetActorId"),
                    format!("ator '{target}' não existe na cena"),
                    None,
                );
            } else if let Some(r) = known_actors.get(target) {
                let bone = actor
                    .get("attachment")
                    .and_then(|a| a.get("boneId"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if r.kind == "ped" && bone == 0 {
                    rep.err(
                        format!("{root}.{list_key}[{i}].attachment.boneId"),
                        format!("'{target}' é um ped: informe o bone (ex.: 24 = mão direita, 5 = cabeça)"),
                        Some("veja gta_director_search_assets(category='bones')"),
                    );
                } else if !r.kind.is_empty() && r.kind != "ped" {
                    rep.note(
                        format!("{root}.{list_key}[{i}].attachment"),
                        format!("'{target}' é kind='{}': offsetPos é [direita, frente, cima] no espaço local dele e boneId é ignorado", r.kind),
                    );
                }
                let has_seat = actor
                    .get("attachment")
                    .and_then(|a| a.get("seat"))
                    .is_some_and(|s| !s.is_null());
                if has_seat && !r.kind.is_empty() && r.kind != "vehicle" {
                    rep.err(
                        format!("{root}.{list_key}[{i}].attachment.seat"),
                        format!("'{target}' é kind='{}': seat só vale para alvo veículo", r.kind),
                        None,
                    );
                }
            }
        }
    }

    // ---- Camera keyframes -----------------------------------------------------------------------
    let actor_centroid = {
        let pts: Vec<[f64; 3]> = known_actors.values().filter_map(|r| r.start_gta).collect();
        if pts.is_empty() {
            None
        } else {
            let n = pts.len() as f64;
            Some([
                pts.iter().map(|p| p[0]).sum::<f64>() / n,
                pts.iter().map(|p| p[1]).sum::<f64>() / n,
                pts.iter().map(|p| p[2]).sum::<f64>() / n,
            ])
        }
    };
    if let Some(cv) = obj.get_mut("cameraKeyframes") {
        match cv.as_array_mut() {
            None => rep.err(format!("{root}.cameraKeyframes"), "deve ser um array", None),
            Some(cams) => {
                let mut converted = 0usize;
                let mut times: Vec<(f64, String)> = Vec::new();
                for (j, cam) in cams.iter_mut().enumerate() {
                    let cp = format!("{root}.cameraKeyframes[{j}]");
                    let Some(c) = cam.as_object_mut() else {
                        rep.err(&cp, "deve ser um objeto keyframe de câmera", None);
                        continue;
                    };
                    check_unknown_keys(c, CAMERA_KF_KEYS, &cp, &mut rep);
                    let space = match c.get("space") {
                        None | Some(Value::Null) => scene_cam_space.clone(),
                        Some(Value::String(s)) if s == "gta" || s == "threejs" => s.clone(),
                        Some(v) => {
                            rep.err(
                                format!("{cp}.space"),
                                format!("valor {v} inválido; use 'gta' ou 'threejs'"),
                                None,
                            );
                            scene_cam_space.clone()
                        }
                    };
                    c.remove("space");
                    let t = check_number(c, "time", &cp, &mut rep);
                    if !c.contains_key("time") {
                        rep.err(
                            format!("{cp}.time"),
                            "obrigatório: instante em segundos",
                            None,
                        );
                    }
                    let track =
                        check_string(c, "trackActorId", &cp, &mut rep).filter(|s| !s.is_empty());
                    if let Some(tid) = &track {
                        if !known_actors.contains_key(tid) && !(is_patch && live_ids.is_none()) {
                            rep.err(
                                format!("{cp}.trackActorId"),
                                format!("ator '{tid}' não existe na cena"),
                                None,
                            );
                        }
                    }
                    let mut pos = check_vec3(c, "pos", &cp, true, &mut rep);
                    let mut target = check_vec3(c, "target", &cp, track.is_none(), &mut rep);
                    if space == "gta" {
                        if let Some(p) = pos {
                            let tp = gta_to_three(p);
                            c.insert("pos".into(), json!(tp));
                            pos = Some(tp);
                        }
                        if let Some(p) = target {
                            let tp = gta_to_three(p);
                            c.insert("target".into(), json!(tp));
                            target = Some(tp);
                        }
                        converted += 1;
                    }
                    if target.is_none() {
                        if let Some(r) = track.as_ref().and_then(|tid| known_actors.get(tid)) {
                            if let Some(g) = r.start_gta {
                                let lift = if r.kind == "ped" {
                                    TRACK_HEIGHT_PED
                                } else {
                                    TRACK_HEIGHT_OTHER
                                };
                                let tp = gta_to_three([g[0], g[1], g[2] + lift]);
                                c.insert("target".into(), json!(tp));
                                rep.note(
                                    format!("{cp}.target"),
                                    "ausente; preenchido com a posição inicial do ator rastreado",
                                );
                            }
                        }
                        if !c.contains_key("target") && track.is_some() {
                            if let Some(p) = pos {
                                c.insert("target".into(), json!(p));
                                rep.note(format!("{cp}.target"), "ausente; o rastreio define a mira, preenchido com a própria posição");
                            }
                        }
                    }
                    match check_number(c, "fov", &cp, &mut rep) {
                        Some(f) if !(5.0..=150.0).contains(&f) => {
                            rep.err(
                                format!("{cp}.fov"),
                                format!("{f}° fora de 5..150 (campo de visão vertical em graus)"),
                                None,
                            );
                        }
                        Some(_) => {}
                        None => {
                            c.insert("fov".into(), json!(50.0));
                            rep.note(format!("{cp}.fov"), "ausente; preenchido com 50°");
                        }
                    }
                    let easing = match c.get("easing") {
                        None | Some(Value::Null) => {
                            c.insert("easing".into(), json!("smooth"));
                            "smooth".to_string()
                        }
                        Some(_) => check_enum(c, "easing", DIRECTOR_EASING_IDS, &cp, &mut rep)
                            .unwrap_or_default(),
                    };
                    if c.get("id").and_then(Value::as_str).is_none() {
                        c.insert("id".into(), json!(format!("cam_{j}")));
                    }
                    if !c.contains_key("trackActorId") {
                        c.insert("trackActorId".into(), Value::Null);
                    }
                    if let Some(t) = t {
                        if t < 0.0 {
                            rep.err(format!("{cp}.time"), "não pode ser negativo", None);
                        }
                        if let Some(end) = timeline_end {
                            if t > end + 1e-6 {
                                rep.warn(
                                    format!("{cp}.time"),
                                    format!("{t}s está depois do fim da cena ({end}s)"),
                                    None,
                                );
                            }
                        }
                        times.push((t, easing));
                    }
                    // Likely coordinate-space mistake: the point is far from the cast as given, but close
                    // to it when read in the other space.
                    if let (Some(p), Some(center)) = (pos, actor_centroid) {
                        let as_given = dist(three_to_gta(p), center);
                        let swapped = dist(p, center);
                        if as_given > 400.0 && swapped < 150.0 {
                            rep.warn(
                                format!("{cp}.pos"),
                                format!(
                                    "a câmera fica a {as_given:.0} m dos atores, mas a {swapped:.0} m se este ponto estiver em coordenadas do GTA"
                                ),
                                Some("câmeras usam [x, z, −y] por padrão; adicione space: 'gta' a este keyframe"),
                            );
                        }
                    }
                }
                if converted > 0 {
                    rep.note(
                        format!("{root}.cameraKeyframes"),
                        format!("{converted} keyframe(s) convertidos de coordenadas do GTA [x, y, z] para o espaço da câmera [x, z, −y]"),
                    );
                }
                times.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                for w in times.windows(2) {
                    if (w[1].0 - w[0].0).abs() < 1e-6 {
                        rep.warn(
                            format!("{root}.cameraKeyframes"),
                            format!(
                                "dois keyframes de câmera em {}s; um deles é ignorado",
                                w[0].0
                            ),
                            None,
                        );
                    }
                }
            }
        }
    } else if !is_patch {
        rep.warn(
            format!("{root}.cameraKeyframes"),
            "sem keyframes de câmera; a gravação usa a câmera livre do viewport",
            None,
        );
    }

    // ---- Subtitles --------------------------------------------------------------------------------
    if let Some(sv) = obj.get_mut("subtitles") {
        match sv.as_array_mut() {
            None => rep.err(format!("{root}.subtitles"), "deve ser um array", None),
            Some(subs) => {
                for (j, sub) in subs.iter_mut().enumerate() {
                    let sp = format!("{root}.subtitles[{j}]");
                    let Some(s) = sub.as_object_mut() else {
                        rep.err(&sp, "deve ser um objeto legenda", None);
                        continue;
                    };
                    check_unknown_keys(s, SUBTITLE_KEYS, &sp, &mut rep);
                    if s.get("text").and_then(Value::as_str).is_none() {
                        rep.err(format!("{sp}.text"), "obrigatório: texto da legenda", None);
                    }
                    let start = check_number(s, "startTime", &sp, &mut rep);
                    let end = check_number(s, "endTime", &sp, &mut rep);
                    match (start, end) {
                        (Some(a), Some(b)) if b <= a => {
                            rep.err(
                                format!("{sp}.endTime"),
                                format!("{b}s deve ser maior que startTime ({a}s)"),
                                None,
                            );
                        }
                        (None, _) | (_, None) => {
                            rep.err(&sp, "startTime e endTime são obrigatórios (segundos)", None);
                        }
                        _ => {}
                    }
                    if let (Some(b), Some(endt)) = (end, timeline_end) {
                        if b > endt + 1e-6 {
                            rep.warn(
                                format!("{sp}.endTime"),
                                format!(
                                    "{b}s passa do fim da cena ({endt}s); o final será cortado"
                                ),
                                None,
                            );
                        }
                    }
                    if s.get("id").and_then(Value::as_str).is_none() {
                        s.insert("id".into(), json!(format!("sub_{j}")));
                    }
                    if !s.contains_key("speaker") {
                        s.insert("speaker".into(), json!(""));
                    }
                }
            }
        }
    }

    rep
}

fn vec3_schema(desc: &str) -> Value {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": desc })
}

/// JSON Schema (draft 2020-12 compatible) for one Modo Diretor actor.
pub fn director_actor_json_schema() -> Value {
    let effect_ids: Vec<&str> = director_effects().iter().map(|e| e.effect_type).collect();
    let bone_ids: Vec<i32> = DIRECTOR_ATTACH_BONES.iter().map(|b| b.bone_id).collect();
    let common = json!({
            "id": { "type": "string", "description": "Id único do ator (referenciado por trackActorId, attachment e patches)." },
            "name": { "type": "string" },
            "kind": { "type": "string", "enum": DIRECTOR_ACTOR_KINDS },
            "modelName": { "type": "string", "description": "Modelo .dff (ped/vehicle/prop). 'cj' = Carl Johnson com guarda-roupa; ex.: 'truth', 'army', 'patriot', 'camper'." },
            "txdName": { "type": "string", "description": "TXD do modelo; omitido, o MCP preenche com o modelName (o CJ recebe 'player_torso')." },
            "assetSource": { "type": "string", "enum": ["original", "modloader"] },
            "modFolder": { "type": ["string", "null"] },
            "visible": { "type": "boolean", "default": true },
            "pos": vec3_schema("Coordenadas do GTA SA [x, y, z], Z para cima. Ped: chão + 1.0; veículo: chão + 0.85."),
            "rotZ": { "type": "number", "default": 0, "description": "Heading em graus: 0 = +Y (norte), 90 = oeste, 180 = sul, 270 = leste." },
            "rotX": { "type": "number", "default": 0 },
            "rotY": { "type": "number", "default": 0 },
            "scale": { "type": "number", "exclusiveMinimum": 0, "default": 1 }
    });
    let ped = json!({
            "ifpName": { "type": "string", "description": "Ped: arquivo .ifp do catálogo (ex.: 'ped.ifp'); o MCP resolve o caminho." },
            "animName": { "type": "string", "description": "Ped: animação dentro do ifpName (ex.: 'IDLE_stance', 'run_armed', 'handsup')." },
            "animSpeed": { "type": "number", "exclusiveMinimum": 0, "default": 1 },
            "animLoop": { "type": "boolean", "default": true },
            "animStartTime": { "type": "number", "default": 0 },
            "rootLock": { "type": "boolean", "default": true, "description": "Ped: trava o deslocamento da raiz da animação (o movimento vem dos keyframes)." },
            "weaponModel": { "type": "string", "description": "Ped: arma na mão (ex.: 'm4', 'ak47', 'colt45')." },
            "weaponTxd": { "type": "string" },
            "cjOutfitPreset": { "type": "string", "enum": ["classic_grove", "grove_gangster", "didier_suit", "shirtless_gym", "cop_uniform"] },
            "cjOutfit": { "type": "object", "description": "Slots do CJ (torso, head, legs, feet, hat, glasses, necklace, watch, special); cada um aceita texto (ex.: 'suit1blk'), { dff, txd } ou null." }
    });
    let other = json!({
            "color1": { "type": "string", "description": "Veículo: cor primária '#RRGGBB'." },
            "color2": { "type": "string", "description": "Veículo: cor secundária '#RRGGBB'." },
            "wheelSpinSpeed": { "type": "number", "description": "Veículo: velocidade de giro das rodas (ângulo = tempo × valor × 3)." },
            "headlightsOn": { "type": "boolean" },
            "lightColor": { "type": "string", "description": "Luz: '#RRGGBB'." },
            "lightIntensity": { "type": "number" },
            "lightDistance": { "type": "number" },
            "effectType": {
                "type": "string",
                "description": "Efeito: nome de um sistema oficial de models/effects.fxp (o original tem os listados em examples; um effects.fxp modificado pode ter outros). Liste com gta_director_search_assets(category='effects').",
                "examples": effect_ids
            },
            "effectStartTime": { "type": "number", "default": 0, "description": "Efeito: o sistema começa aqui." },
            "effectEndTime": { "type": "number", "description": "Efeito: a emissão para aqui; partículas vivas terminam a vida. Omitido: início + duração sugerida do sistema." },
            "effectLoop": { "type": "boolean", "default": false, "description": "Efeito one-shot (explosões, gunflash): repete a cada LENGTH do sistema enquanto ativo." },
            "effectTriggers": { "type": "array", "items": { "type": "number", "minimum": 0 }, "description": "Efeito one-shot: tempos extras em que o sistema dispara de novo (ex.: cada tiro de uma rajada)." }
    });
    let mut bone_enum = bone_ids;
    bone_enum.insert(0, 0);
    let tracks = json!({
            "visibilityTrack": {
                "type": "array",
                "description": "Aparece/some durante a cena (degrau). Antes da primeira chave vale `visible`. Ex.: visible=false + [{ time: 4.4, visible: true }] = entra em cena aos 4,4 s.",
                "items": { "type": "object", "required": ["time", "visible"], "properties": { "time": { "type": "number", "minimum": 0 }, "visible": { "type": "boolean" } } }
            },
            "hiddenTextures": {
                "type": "array",
                "description": "Texturas ocultas desde o início: as partes do modelo desenhadas com elas ficam invisíveis (não brancas). O flash de toda arma ('muzzle_texture4') já começa oculto.",
                "items": { "type": "string", "minLength": 1 }
            },
            "textureTrack": {
                "type": "array",
                "description": "Mostra/oculta texturas durante a cena (degrau, aplicado sobre hiddenTextures). Ex.: flash da arma só nos tiros: [{ time: 10.4, texture: 'muzzle_texture4', visible: true }, { time: 12.1, texture: 'muzzle_texture4', visible: false }].",
                "items": {
                    "type": "object",
                    "required": ["time", "texture", "visible"],
                    "properties": {
                        "time": { "type": "number", "minimum": 0 },
                        "texture": { "type": "string", "minLength": 1 },
                        "visible": { "type": "boolean" }
                    }
                }
            },
            "animTrack": {
                "type": "array",
                "description": "Ped: troca de animação durante a cena. O clipe começa em `time`; antes da primeira chave vale ifpName/animName do ator. `animName: null` volta à pose neutra.",
                "items": {
                    "type": "object",
                    "required": ["time", "animName"],
                    "properties": {
                        "time": { "type": "number", "minimum": 0 },
                        "animName": { "type": ["string", "null"] },
                        "ifpName": { "type": "string", "description": "Omitido = o .ifp em uso." },
                        "animLoop": { "type": "boolean", "description": "false = toca uma vez e segura o último quadro (ex.: 'handsup'). Omitido = animLoop do ator." },
                        "animSpeed": { "type": "number", "exclusiveMinimum": 0 }
                    }
                }
            }
    });
    let nested = json!({
            "attachment": {
                "type": ["object", "null"],
                "description": "Prende este ator a outro. Alvo ped: segue o bone `boneId` (offsets no espaço do bone). Alvo veículo/prop: segue o objeto inteiro, `offsetPos` = [direita, frente, cima] no espaço local dele e boneId é ignorado (ex.: ped sentado num carro, sem keyframes próprios).",
                "required": ["targetActorId"],
                "properties": {
                    "targetActorId": { "type": "string" },
                    "boneId": { "type": "integer", "enum": bone_enum, "description": "Obrigatório quando o alvo é ped (ex.: 24 = mão direita). 0 = sem bone (alvo veículo/prop)." },
                    "offsetPos": vec3_schema("Deslocamento local em metros (com `seat`, somado ao ponto do assento)."),
                    "offsetRot": vec3_schema("Rotação local em graus [rotX, rotY, rotZ]."),
                    "seat": {
                        "type": ["string", "null"],
                        "enum": ["driver", "passenger", "rear_left", "rear_right", null],
                        "description": "Só para alvo veículo: senta o ped no assento real do modelo (dummies ped_frontseat/ped_backseat do DFF; motorista à esquerda). Use com animName CAR_sit (motorista) ou CAR_sitp (passageiro); offsetPos vira um ajuste fino."
                    }
                }
            },
            "keyframes": {
                "type": "array",
                "description": "Movimento do ator. Com keyframes, pos/rot do ator são ignorados. rot/scale ausentes herdam do ator.",
                "items": {
                    "type": "object",
                    "required": ["time", "pos"],
                    "properties": {
                        "id": { "type": "string" },
                        "time": { "type": "number", "minimum": 0 },
                        "pos": vec3_schema("Coordenadas do GTA SA [x, y, z]."),
                        "rotZ": { "type": "number" },
                        "rotX": { "type": "number" },
                        "rotY": { "type": "number" },
                        "scale": { "type": "number" },
                        "easing": { "type": "string", "enum": DIRECTOR_EASING_IDS, "description": "Curva deste keyframe até o próximo; 'cut'/'step' teleporta no próximo." }
                    }
                }
            }
    });
    let mut props = Map::new();
    for part in [common, ped, other, tracks, nested] {
        if let Value::Object(m) = part {
            props.extend(m);
        }
    }
    json!({
        "type": "object",
        "required": ["id", "kind"],
        "description": "`pos` é obrigatório, exceto quando o ator tem `attachment`.",
        "properties": Value::Object(props)
    })
}

fn camera_keyframe_json_schema() -> Value {
    json!({
        "type": "object",
        "required": ["time", "pos"],
        "properties": {
            "id": { "type": "string" },
            "time": { "type": "number", "minimum": 0 },
            "space": { "type": "string", "enum": ["threejs", "gta"], "default": "threejs", "description": "'gta' = pos/target em [x, y, z] do GTA (o MCP converte); 'threejs' = [x, z, −y]." },
            "pos": vec3_schema("Posição da câmera no espaço indicado por `space`."),
            "target": vec3_schema("Ponto de mira no espaço indicado por `space`; opcional quando há trackActorId."),
            "fov": { "type": "number", "minimum": 5, "maximum": 150, "default": 50, "description": "Campo de visão vertical em graus." },
            "easing": { "type": "string", "enum": DIRECTOR_EASING_IDS, "default": "smooth" },
            "trackActorId": { "type": ["string", "null"], "description": "Mira o ator neste trecho (ped +1.15 m, demais +0.8 m)." }
        }
    })
}

fn subtitle_json_schema() -> Value {
    json!({
        "type": "object",
        "required": ["startTime", "endTime", "text"],
        "properties": {
            "id": { "type": "string" },
            "startTime": { "type": "number", "minimum": 0 },
            "endTime": { "type": "number" },
            "speaker": { "type": "string" },
            "text": { "type": "string", "description": "Aceita tags de cor do GTA: ~r~ ~g~ ~b~ ~y~ ~p~ ~w~." }
        }
    })
}

fn scene_common_properties() -> Map<String, Value> {
    let mut props = Map::new();
    props.insert("title".into(), json!({ "type": "string" }));
    props.insert("duration".into(), json!({ "type": "number", "minimum": DIRECTOR_MIN_DURATION_SECS, "maximum": DIRECTOR_MAX_DURATION_SECS, "description": "Segundos (3..600)." }));
    props.insert("videoFormat".into(), json!({ "type": "string", "enum": ["horizontal", "vertical"], "description": "'horizontal' 16:9 ou 'vertical' 9:16." }));
    props.insert("timeHours".into(), json!({ "type": "number", "minimum": 0, "maximum": 24, "description": "Hora do dia (19.8 = 19:48)." }));
    props.insert("weatherId".into(), json!({ "type": ["integer", "null"], "minimum": 0, "maximum": 45, "description": "Clima do timecyc (ex.: 0 ensolarado LA, 18 SUNNY_DESERT)." }));
    props.insert("letterbox".into(), json!({ "type": "boolean" }));
    props.insert("vignette".into(), json!({ "type": "boolean" }));
    props.insert("cameraSpace".into(), json!({ "type": "string", "enum": ["threejs", "gta"], "default": "threejs", "description": "Espaço padrão dos keyframes de câmera desta requisição; cada keyframe pode sobrescrever com `space`." }));
    props.insert(
        "actors".into(),
        json!({ "type": "array", "items": director_actor_json_schema() }),
    );
    props.insert(
        "cameraKeyframes".into(),
        json!({ "type": "array", "items": camera_keyframe_json_schema() }),
    );
    props.insert(
        "subtitles".into(),
        json!({ "type": "array", "items": subtitle_json_schema() }),
    );
    props
}

/// JSON Schema for the `scene` argument of `gta_director_create_scene`.
pub fn director_scene_json_schema() -> Value {
    let mut props = scene_common_properties();
    props.insert(
        "version".into(),
        json!({ "type": "integer", "const": 1, "default": 1 }),
    );
    props.insert("loadedRegions".into(), json!({ "type": "array", "items": { "type": "string" }, "description": "Regiões IPL a carregar (ex.: ['countN2'] para a Área 69, ['LAe'] para Ganton)." }));
    json!({
        "type": "object",
        "description": format!("Projeto DirectorSceneProject (.gtascene.json). {DIRECTOR_SCENE_CONVENTIONS}"),
        "properties": Value::Object(props)
    })
}

/// JSON Schema for the `patch` argument of `gta_director_patch_scene`.
pub fn director_patch_json_schema() -> Value {
    let mut props = scene_common_properties();
    let mut partial_actor = director_actor_json_schema();
    if let Some(o) = partial_actor.as_object_mut() {
        o.insert("required".into(), json!(["id"]));
        o.insert("description".into(), json!("Mescla campo a campo com o ator de mesmo id; um id novo precisa de kind, modelName e pos."));
    }
    props.insert(
        "upsertActors".into(),
        json!({ "type": "array", "items": partial_actor }),
    );
    props.insert(
        "removeActorIds".into(),
        json!({ "type": "array", "items": { "type": "string" } }),
    );
    if let Some(a) = props.get_mut("actors") {
        if let Some(o) = a.as_object_mut() {
            o.insert("description".into(), json!("Substitui o elenco inteiro."));
        }
    }
    json!({
        "type": "object",
        "description": format!("Campos opcionais aplicados à cena ao vivo. {DIRECTOR_PATCH_SEMANTICS}"),
        "properties": Value::Object(props)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_ifps(_: &str) -> bool {
        true
    }

    fn base_scene() -> Value {
        json!({
            "title": "t",
            "loadedRegions": ["countN2"],
            "duration": 8,
            "actors": [
                { "id": "cj", "kind": "ped", "modelName": "cj", "pos": [134.0, 1960.0, 19.3], "ifpName": "ped.ifp", "animName": "IDLE_stance" }
            ],
            "cameraKeyframes": [
                { "id": "c0", "time": 0, "pos": [134.0, 21.0, -1966.0], "target": [134.0, 20.0, -1960.0], "fov": 45, "easing": "linear" }
            ],
            "subtitles": []
        })
    }

    #[test]
    fn valid_scene_has_no_errors() {
        let mut s = base_scene();
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
    }

    #[test]
    fn gta_space_camera_is_converted() {
        let mut s = base_scene();
        s["cameraKeyframes"][0] = json!({ "time": 0, "space": "gta", "pos": [134.0, 1966.0, 21.0], "target": [134.0, 1960.0, 20.0] });
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert_eq!(
            s["cameraKeyframes"][0]["pos"],
            json!([134.0, 21.0, -1966.0])
        );
        assert_eq!(
            s["cameraKeyframes"][0]["target"],
            json!([134.0, 20.0, -1960.0])
        );
        assert!(s["cameraKeyframes"][0].get("space").is_none());
        assert_eq!(s["cameraKeyframes"][0]["fov"], json!(50.0));
        assert_eq!(s["cameraKeyframes"][0]["easing"], json!("smooth"));
    }

    #[test]
    fn scene_level_camera_space_applies() {
        let mut s = base_scene();
        s["cameraSpace"] = json!("gta");
        s["cameraKeyframes"][0]["pos"] = json!([134.0, 1966.0, 21.0]);
        s["cameraKeyframes"][0]["target"] = json!([134.0, 1960.0, 20.0]);
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert_eq!(
            s["cameraKeyframes"][0]["pos"],
            json!([134.0, 21.0, -1966.0])
        );
        assert!(s.get("cameraSpace").is_none());
    }

    #[test]
    fn camera_written_in_gta_space_without_flag_is_flagged() {
        let mut s = base_scene();
        s["cameraKeyframes"][0]["pos"] = json!([134.0, 1966.0, 21.0]);
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(
            rep.warnings
                .iter()
                .any(|w| w.path == "scene.cameraKeyframes[0].pos"),
            "{:?}",
            rep.warnings
        );
    }

    #[test]
    fn tracked_camera_without_target_gets_actor_target() {
        let mut s = base_scene();
        s["cameraKeyframes"][0] =
            json!({ "time": 0, "pos": [134.0, 21.0, -1966.0], "trackActorId": "cj" });
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        let t = as_vec3(&s["cameraKeyframes"][0]["target"]).unwrap();
        assert!(
            (t[0] - 134.0).abs() < 1e-9
                && (t[1] - 20.45).abs() < 1e-9
                && (t[2] + 1960.0).abs() < 1e-9,
            "{t:?}"
        );
    }

    #[test]
    fn field_errors_carry_paths() {
        let mut s = base_scene();
        s["actors"][0]["pos"] = json!([1, 2]);
        s["actors"].as_array_mut().unwrap().push(json!({ "id": "van", "kind": "vehicle", "modelName": "camper", "pos": [0, 0, 19], "color1": "green", "animName": "x" }));
        s["cameraKeyframes"][0]["trackActorId"] = json!("ghost");
        s["cameraKeyframes"][0]["easing"] = json!("bouncy");
        s["subtitles"] = json!([{ "startTime": 3, "endTime": 2, "text": "oi" }]);
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        let paths: Vec<&str> = rep.errors.iter().map(|e| e.path.as_str()).collect();
        for p in [
            "scene.actors[0].pos",
            "scene.actors[1].color1",
            "scene.cameraKeyframes[0].trackActorId",
            "scene.cameraKeyframes[0].easing",
            "scene.subtitles[0].endTime",
        ] {
            assert!(paths.contains(&p), "missing {p} in {paths:?}");
        }
        assert!(
            rep.warnings
                .iter()
                .any(|w| w.path == "scene.actors[1].animName"),
            "{:?}",
            rep.warnings
        );
    }

    #[test]
    fn unknown_keys_get_suggestions() {
        let mut s = base_scene();
        s["actors"][0]["heading"] = json!(90);
        s["actors"][0]["modelname"] = json!("cj");
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        let w: Vec<String> = rep.warnings.iter().map(|w| w.message.clone()).collect();
        assert!(w.iter().any(|m| m.contains("`rotZ`")), "{w:?}");
        assert!(w.iter().any(|m| m.contains("`modelName`")), "{w:?}");
    }

    #[test]
    fn unknown_ifp_is_an_error() {
        let mut s = base_scene();
        let rep =
            normalize_and_validate_scene(&mut s, SceneInput::Full, &|n: &str| n == "gangs.ifp");
        assert!(
            rep.errors
                .iter()
                .any(|e| e.path == "scene.actors[0].ifpName"),
            "{:?}",
            rep.errors
        );
    }

    #[test]
    fn missing_txd_and_name_are_filled_except_for_cj() {
        let mut s = base_scene();
        s["actors"].as_array_mut().unwrap().push(
            json!({ "id": "truth", "kind": "ped", "modelName": "truth", "pos": [135, 1960, 19.3] }),
        );
        s["actors"].as_array_mut().unwrap().push(json!({ "id": "fx", "kind": "effect", "effectType": "smoke", "effectEndTime": 8, "pos": [135, 1960, 19.3] }));
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert_eq!(s["actors"][1]["txdName"], json!("truth"));
        assert_eq!(s["actors"][1]["name"], json!("truth"));
        assert_eq!(s["actors"][2]["modelName"], json!(""));
        assert_eq!(s["actors"][2]["txdName"], json!(""));
        // CJ's txd is resolved later by the wardrobe step ('player_torso'), not copied from the model.
        assert!(s["actors"][0].get("txdName").is_none());
    }

    #[test]
    fn texture_visibility_fields_are_validated() {
        let mut s = base_scene();
        s["actors"][0]["hiddenTextures"] = json!(["vest"]);
        s["actors"][0]["textureTrack"] = json!([
            { "time": 10.4, "texture": "muzzle_texture4", "visible": true },
            { "time": 12, "texture": "", "visible": "no" }
        ]);
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        let paths: Vec<&str> = rep.errors.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"scene.actors[0].textureTrack[1].texture"), "{paths:?}");
        assert!(paths.contains(&"scene.actors[0].textureTrack[1].visible"), "{paths:?}");
        assert!(!paths.iter().any(|p| p.contains("textureTrack[0]") || p.contains("hiddenTextures")), "{paths:?}");

        s["actors"][0]["hiddenTextures"] = json!("vest");
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(rep.errors.iter().any(|e| e.path == "scene.actors[0].hiddenTextures"), "{:?}", rep.errors);
    }

    #[test]
    fn synthetic_effects_migrate_to_official_systems() {
        let mut s = base_scene();
        let actors = s["actors"].as_array_mut().expect("actors");
        actors.push(json!({
            "id": "uzi_fx", "kind": "effect", "modelName": "muzzle_flash", "pos": [0, 0, 0],
            "effectType": "muzzle_flash", "effectIntensity": 1.5, "effectColor": "#ffff00",
            "effectStartTime": 10.4, "effectEndTime": 12.9, "effectTriggers": [10.45, 10.57]
        }));
        actors.push(json!({ "id": "party", "kind": "effect", "pos": [0, 0, 0], "effectType": "confetti" }));
        actors.push(json!({ "id": "bad", "kind": "effect", "pos": [0, 0, 0], "effectType": "fire_car", "effectTriggers": [-1, "x"] }));
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        let uzi = &s["actors"][1];
        assert_eq!(uzi["effectType"], json!("gunflash"));
        assert_eq!(uzi["modelName"], json!("gunflash"));
        assert!(uzi.get("effectIntensity").is_none() && uzi.get("effectColor").is_none());
        let errs: Vec<&str> = rep.errors.iter().map(|e| e.path.as_str()).collect();
        assert!(errs.contains(&"scene.actors[2].effectType"), "{errs:?}");
        assert!(errs.contains(&"scene.actors[3].effectTriggers[0]"), "{errs:?}");
        assert!(errs.contains(&"scene.actors[3].effectTriggers[1]"), "{errs:?}");
        assert!(!errs.iter().any(|p| p.starts_with("scene.actors[1]")), "{errs:?}");
    }

    #[test]
    fn keyframe_defaults_inherit_actor_transform() {
        let mut s = base_scene();
        s["actors"][0]["rotZ"] = json!(270);
        s["actors"][0]["keyframes"] = json!([{ "time": 0, "pos": [134, 1960, 19.3] }, { "time": 4, "pos": [140, 1960, 19.3], "rotZ": 180 }]);
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        let k0 = &s["actors"][0]["keyframes"][0];
        assert_eq!(k0["rotZ"], json!(270.0));
        assert_eq!(k0["scale"], json!(1.0));
        assert_eq!(k0["id"], json!("cj_kf0"));
        assert_eq!(s["actors"][0]["keyframes"][1]["rotZ"], json!(180));
    }

    #[test]
    fn visibility_and_anim_tracks_are_validated() {
        let mut s = base_scene();
        s["actors"][0]["visibilityTrack"] = json!([{ "time": 4.4, "visible": true }, { "time": 6, "visible": "yes" }]);
        s["actors"][0]["animTrack"] = json!([
            { "time": 2, "animName": "run_player" },
            { "time": 5, "animName": "handsup", "ifpName": "nope.ifp", "animSpeed": 0 }
        ]);
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &|n: &str| n == "ped.ifp");
        let paths: Vec<&str> = rep.errors.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"scene.actors[0].visibilityTrack[1].visible"), "{paths:?}");
        assert!(paths.contains(&"scene.actors[0].animTrack[1].ifpName"), "{paths:?}");
        assert!(paths.contains(&"scene.actors[0].animTrack[1].animSpeed"), "{paths:?}");
        assert!(!paths.iter().any(|p| p.contains("animTrack[0]")), "{paths:?}");
    }

    #[test]
    fn attach_to_vehicle_needs_no_bone_but_ped_does() {
        let mut s = base_scene();
        s["actors"].as_array_mut().unwrap().push(json!({ "id": "van", "kind": "vehicle", "modelName": "camper", "pos": [134, 1990, 19.2] }));
        s["actors"].as_array_mut().unwrap().push(json!({ "id": "truth", "kind": "ped", "modelName": "truth", "attachment": { "targetActorId": "van", "offsetPos": [0.5, 1.1, 0.1] } }));
        s["actors"].as_array_mut().unwrap().push(json!({ "id": "gun", "kind": "prop", "modelName": "m4", "attachment": { "targetActorId": "cj" } }));
        let rep = normalize_and_validate_scene(&mut s, SceneInput::Full, &all_ifps);
        let paths: Vec<&str> = rep.errors.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, vec!["scene.actors[3].attachment.boneId"], "{:?}", rep.errors);
        assert!(rep.normalized.iter().any(|n| n.path == "scene.actors[2].attachment"));
        assert_eq!(s["actors"][2]["attachment"]["boneId"], json!(0));
    }

    #[test]
    fn patch_rejects_upsert_and_remove_of_same_id() {
        let live: HashSet<String> = ["cj".to_string()].into_iter().collect();
        let mut p =
            json!({ "upsertActors": [{ "id": "cj", "rotZ": 90 }], "removeActorIds": ["cj"] });
        let rep = normalize_and_validate_scene(
            &mut p,
            SceneInput::Patch {
                live_actor_ids: Some(&live),
            },
            &all_ifps,
        );
        assert!(
            rep.errors
                .iter()
                .any(|e| e.path == "patch.upsertActors[0].id"),
            "{:?}",
            rep.errors
        );
    }

    #[test]
    fn patch_new_actor_needs_full_spec_when_live_cast_is_known() {
        let live: HashSet<String> = ["cj".to_string()].into_iter().collect();
        let mut p =
            json!({ "upsertActors": [{ "id": "cj", "rotZ": 90 }, { "id": "soldier", "rotZ": 0 }] });
        let rep = normalize_and_validate_scene(
            &mut p,
            SceneInput::Patch {
                live_actor_ids: Some(&live),
            },
            &all_ifps,
        );
        let paths: Vec<&str> = rep.errors.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"patch.upsertActors[1].kind"), "{paths:?}");
        assert!(
            !paths.iter().any(|p| p.starts_with("patch.upsertActors[0]")),
            "{paths:?}"
        );
    }

    #[test]
    fn patch_partial_without_live_cast_is_accepted() {
        let mut p = json!({ "upsertActors": [{ "id": "cj", "rotZ": 90 }] });
        let rep = normalize_and_validate_scene(
            &mut p,
            SceneInput::Patch {
                live_actor_ids: None,
            },
            &all_ifps,
        );
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    }

    #[test]
    fn schemas_are_objects_with_nested_items() {
        let s = director_scene_json_schema();
        assert_eq!(s["type"], json!("object"));
        assert_eq!(
            s["properties"]["actors"]["items"]["properties"]["kind"]["enum"],
            json!(DIRECTOR_ACTOR_KINDS)
        );
        let p = director_patch_json_schema();
        assert_eq!(
            p["properties"]["upsertActors"]["items"]["required"],
            json!(["id"])
        );
    }
}
