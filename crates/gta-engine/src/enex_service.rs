//! ENEX (entrances/exits) for the MCP server: list them with their destination, savegame state and
//! the entry limit; create, edit, move and delete them, in ModLoader or in the game files.
//! Uses the same scan and writer as the desktop Map Editor (`gta_formats::enex`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use gta_formats::enex::{
    enex_ml_copy, enex_rel_of, replace_ipl_enex, scan_enex, EnexEntry, EnexScan, ENEX_FLAG_NAMES,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::history::{make_file_target, record_change};
use crate::modloader::{ensure_backup, modloader_mod_root, write_modloader_file, SaveTarget};
use crate::savegame_service::savegame_load;
use crate::workspace::EngineSession;

/// Height of the player's origin above the floor, used when a position is given at ground level.
const PED_ABOVE_GROUND: f32 = 1.0;

fn ml_root_for(session: &EngineSession, root: &Path, mod_folder: Option<&str>) -> Result<PathBuf, String> {
    modloader_mod_root(root, session.effective_mod_folder(mod_folder))
}

fn scan(session: &EngineSession, mod_folder: Option<&str>) -> Result<(PathBuf, PathBuf, EnexScan), String> {
    let root = session.require_gta_root()?.to_path_buf();
    let ml_root = ml_root_for(session, &root, mod_folder)?;
    let s = scan_enex(&root, &session.catalog.ipl_paths, &ml_root);
    Ok((root, ml_root, s))
}

fn flag_names(flags: i32) -> Vec<&'static str> {
    ENEX_FLAG_NAMES.iter().filter(|(b, _)| flags & b != 0).map(|(_, n)| *n).collect()
}

/// Unit vector the player faces for a GTA heading (degrees, 0 = north, counter-clockwise).
fn facing(deg: f32) -> [f32; 2] {
    let r = deg.to_radians();
    [(-r.sin() * 1000.0).round() / 1000.0, (r.cos() * 1000.0).round() / 1000.0]
}

fn compass(deg: f32) -> &'static str {
    // Heading counter-clockwise from north: 90 = west, 180 = south, 270 = east.
    const NAMES: [&str; 8] = ["norte", "noroeste", "oeste", "sudoeste", "sul", "sudeste", "leste", "nordeste"];
    let i = ((deg.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8;
    NAMES[i]
}

/// Markers linked to `e`: same name, others first in other interiors (as the game pairs them).
fn linked<'a>(e: &EnexEntry, all: &'a [EnexEntry]) -> Vec<&'a EnexEntry> {
    let mut v: Vec<&EnexEntry> = all.iter().filter(|o| o.uid != e.uid && o.name.eq_ignore_ascii_case(&e.name)).collect();
    v.sort_by_key(|o| (o.interior == e.interior) as u8);
    v
}

fn entry_json(e: &EnexEntry, all: &[EnexEntry], labels: &BTreeMap<String, String>, save_state: Option<&Vec<Option<bool>>>) -> Value {
    let dest: Vec<Value> = linked(e, all)
        .into_iter()
        .map(|d| {
            json!({
                "uid": d.uid,
                "interior": d.interior,
                "appear_at": d.exit_pos,
                "heading_deg": d.exit_angle,
                "facing_vector_xy": facing(d.exit_angle),
                "facing": compass(d.exit_angle),
            })
        })
        .collect();
    let mut v = json!({
        "uid": e.uid,
        "name": e.name,
        "file": labels.get(&e.source_file).cloned().unwrap_or_else(|| e.source_file.clone()),
        "interior": e.interior,
        "marker_pos": e.enter_pos,
        "marker_rot_rad": e.enter_rot,
        "size": e.size,
        "exit_pos": e.exit_pos,
        "exit_heading_deg": e.exit_angle,
        "exit_facing": compass(e.exit_angle),
        "flags": e.flags,
        "flag_names": flag_names(e.flags),
        "sky": e.sky,
        "num_peds": e.num_peds,
        "time_on": e.time_on,
        "time_off": e.time_off,
        "field7": e.unknown,
        "on_enter_goes_to": dest,
    });
    if dest_is_empty(&v) {
        v["warning"] = json!("Sem marcador com o mesmo nome: entrar aqui não leva a lugar nenhum.");
    }
    if let Some(state) = save_state {
        // Entry i (uid i+1, load order) is slot i of the savegame's entry/exit block.
        let slot = (e.uid as usize).saturating_sub(1);
        v["savegame_enabled"] = match state.get(slot).copied().flatten() {
            Some(b) => json!(b),
            None => Value::Null,
        };
    }
    v
}

fn dest_is_empty(v: &Value) -> bool {
    v["on_enter_goes_to"].as_array().is_some_and(|a| a.is_empty())
}

fn limit_json(s: &EnexScan, total: usize) -> Value {
    let eff = s.limit.effective();
    json!({
        "total": total,
        "vanilla_limit": s.limit.vanilla,
        "limit_adjuster": s.limit.adjuster.as_ref().map(|a| json!({ "value": a.value, "file": a.file, "line": a.line })),
        "effective_limit": eff,
        "over_limit": total > eff,
    })
}

fn labels_of(s: &EnexScan) -> BTreeMap<String, String> {
    s.files.iter().map(|f| (f.path.clone(), f.label.clone())).collect()
}

/// Filters for [`enex_list`].
#[derive(Debug, Default)]
pub struct EnexListFilter<'a> {
    pub query: Option<&'a str>,
    pub interior: Option<i32>,
    /// `[x, y, radius]` (2D, around the marker or exit point).
    pub near: Option<[f32; 3]>,
    pub file: Option<&'a str>,
    pub uids: Option<Vec<u64>>,
    pub savegame: Option<&'a str>,
    pub savegame_dir: Option<&'a str>,
    pub mod_folder: Option<&'a str>,
}

/// List ENEX markers with destination, savegame state and limit info.
pub fn enex_list(session: &EngineSession, f: &EnexListFilter) -> Result<Value, String> {
    let (root, ml_root, s) = scan(session, f.mod_folder)?;
    let labels = labels_of(&s);
    let save_state: Option<Vec<Option<bool>>> = match f.savegame {
        Some(save) => {
            let data = savegame_load(save, f.savegame_dir)?;
            let mut v = vec![None; data.entry_exits.len()];
            for ee in &data.entry_exits {
                if let Some(slot) = v.get_mut(ee.index) {
                    *slot = Some(ee.unlocked);
                }
            }
            Some(v)
        }
        None => None,
    };
    let q = f.query.map(|q| q.trim().to_ascii_lowercase()).filter(|q| !q.is_empty());
    let file_q = f.file.map(|q| q.trim().to_ascii_lowercase().replace('\\', "/")).filter(|q| !q.is_empty());
    let hits: Vec<Value> = s
        .entries
        .iter()
        .filter(|e| q.as_ref().is_none_or(|q| e.name.to_ascii_lowercase().contains(q)))
        .filter(|e| f.interior.is_none_or(|i| e.interior == i))
        .filter(|e| f.uids.as_ref().is_none_or(|u| u.contains(&e.uid)))
        .filter(|e| {
            file_q.as_ref().is_none_or(|fq| {
                labels.get(&e.source_file).is_some_and(|l| l.to_ascii_lowercase().ends_with(fq.as_str()))
            })
        })
        .filter(|e| {
            f.near.is_none_or(|[x, y, r]| {
                [e.enter_pos, e.exit_pos].iter().any(|p| (p[0] - x).powi(2) + (p[1] - y).powi(2) <= r * r)
            })
        })
        .map(|e| entry_json(e, &s.entries, &labels, save_state.as_ref()))
        .collect();
    let script_slots = save_state.as_ref().map(|st| st.len().saturating_sub(s.entries.len()));
    Ok(json!({
        "limit": limit_json(&s, s.entries.len()),
        "matched": hits.len(),
        "entries": hits,
        "files_with_enex": s.files.iter().filter(|f| f.count > 0).map(|f| json!({
            "file": f.label, "count": f.count,
            "read_from_modloader": f.modloader_path.as_ref().map(|p| enex_rel_of(&root, Path::new(p))),
        })).collect::<Vec<_>>(),
        "modloader_folder": enex_rel_of(&root, &ml_root),
        "marker_model": s.marker_dff.as_ref().map(|p| enex_rel_of(&root, Path::new(p))),
        "savegame_note": save_state.as_ref().map(|_| format!(
            "savegame_enabled vem do bloco 25 do save (flag 0x4000). Os {} slots além dos ENEX dos arquivos são criados por scripts.",
            script_slots.unwrap_or(0)
        )),
        "notes": [
            "Entrar no marcador leva ao exit_pos/heading/interior do outro marcador com o mesmo nome (on_enter_goes_to).",
            "`interior` é o interior onde o próprio marcador fica (0 = mundo aberto).",
            "Heading em graus: 0 = norte, 90 = oeste, 180 = sul, 270 = leste (anti-horário).",
        ],
    }))
}

/// Fields that can be set on a marker (all optional).
#[derive(Debug, Default, Clone, Deserialize)]
pub struct EnexFields {
    pub name: Option<String>,
    pub marker_pos: Option<[f32; 3]>,
    pub marker_rot_rad: Option<f32>,
    pub size: Option<[f32; 2]>,
    pub exit_pos: Option<[f32; 3]>,
    pub exit_heading_deg: Option<f32>,
    pub interior: Option<i32>,
    pub flags: Option<i32>,
    pub sky: Option<i32>,
    pub num_peds: Option<i32>,
    pub time_on: Option<i32>,
    pub time_off: Option<i32>,
    pub field7: Option<f32>,
    /// `.ipl` (relative path or file name) to store a new marker in.
    pub file: Option<String>,
}

/// One change for [`enex_edit`].
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum EnexOp {
    /// Change fields of an existing marker (`uid` from `gta_enex_list`).
    Update {
        uid: u64,
        #[serde(flatten)]
        set: EnexFields,
    },
    /// Move a marker or its exit point by an offset.
    Move {
        uid: u64,
        #[serde(default)]
        part: Option<String>,
        offset: [f32; 3],
    },
    Delete { uid: u64 },
    /// Add one marker.
    Create {
        #[serde(flatten)]
        set: EnexFields,
        #[serde(default)]
        ground_level: bool,
    },
    /// Add a linked entrance + exit pair (same name): entering one leads to the other.
    CreatePair {
        #[serde(default)]
        name: Option<String>,
        entrance: EnexFields,
        exit: EnexFields,
        #[serde(default)]
        ground_level: bool,
    },
}

fn apply(e: &mut EnexEntry, f: &EnexFields) {
    if let Some(v) = &f.name { e.name = v.trim().replace('"', ""); }
    if let Some(v) = f.marker_pos { e.enter_pos = v; }
    if let Some(v) = f.marker_rot_rad { e.enter_rot = v; }
    if let Some(v) = f.size { e.size = v; }
    if let Some(v) = f.exit_pos { e.exit_pos = v; }
    if let Some(v) = f.exit_heading_deg { e.exit_angle = v; }
    if let Some(v) = f.interior { e.interior = v; }
    if let Some(v) = f.flags { e.flags = v; }
    if let Some(v) = f.sky { e.sky = v; }
    if let Some(v) = f.num_peds { e.num_peds = v; }
    if let Some(v) = f.time_on { e.time_on = v; }
    if let Some(v) = f.time_off { e.time_off = v; }
    if let Some(v) = f.field7 { e.unknown = v; }
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// File for a new marker: the requested one, else the file of the nearest marker in the same
/// interior (interiors live in their own `.ipl`), else the nearest marker's file.
fn pick_file(s: &EnexScan, entries: &[EnexEntry], root: &Path, want: Option<&str>, pos: [f32; 3], interior: i32) -> Result<String, String> {
    if let Some(w) = want.map(|w| w.trim().to_ascii_lowercase().replace('\\', "/")).filter(|w| !w.is_empty()) {
        return s
            .files
            .iter()
            .find(|f| f.label.to_ascii_lowercase() == w || f.label.to_ascii_lowercase().ends_with(&format!("/{w}")))
            .map(|f| f.path.clone())
            .or_else(|| {
                session_ipl_match(root, &s.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), &w)
            })
            .ok_or_else(|| format!("'{w}' não é um .ipl de texto carregado pelo gta.dat."));
    }
    let nearest = |same_interior: bool| {
        entries
            .iter()
            .filter(|e| !same_interior || e.interior == interior)
            .min_by(|a, b| dist2(a.enter_pos, pos).total_cmp(&dist2(b.enter_pos, pos)))
            .map(|e| e.source_file.clone())
    };
    nearest(interior != 0)
        .or_else(|| nearest(false))
        .or_else(|| s.files.first().map(|f| f.path.clone()))
        .ok_or_else(|| "Nenhum .ipl de texto encontrado no gta.dat.".to_string())
}

fn session_ipl_match(root: &Path, paths: &[String], w: &str) -> Option<String> {
    paths.iter().find(|p| enex_rel_of(root, Path::new(p)).to_ascii_lowercase().ends_with(w)).cloned()
}

fn unique_name(entries: &[EnexEntry]) -> String {
    let names: BTreeSet<String> = entries.iter().map(|e| e.name.to_ascii_uppercase()).collect();
    (1..).map(|i| format!("NEWENX{i:02}")).find(|n| !names.contains(n)).unwrap_or_default()
}

fn new_entry(uid: u64, file: String, pos: [f32; 3], interior: i32) -> EnexEntry {
    EnexEntry {
        uid,
        source_file: file,
        enter_pos: pos,
        enter_rot: 0.0,
        size: [2.0, 2.0],
        unknown: 8.0,
        exit_pos: [pos[0], pos[1] - 2.0, pos[2]],
        exit_angle: 180.0,
        interior,
        flags: if interior != 0 { 0 } else { 4 },
        name: String::new(),
        sky: 0,
        num_peds: 2,
        time_on: 0,
        time_off: 24,
        raw: None,
    }
}

fn lift(p: Option<[f32; 3]>, ground: bool) -> Option<[f32; 3]> {
    p.map(|p| if ground { [p[0], p[1], p[2] + PED_ABOVE_GROUND] } else { p })
}

/// Apply `ops` and save every changed `.ipl` to `target`.
pub fn enex_edit(session: &EngineSession, ops: &[EnexOp], target: &SaveTarget) -> Result<Value, String> {
    if ops.is_empty() {
        return Err("Informe ao menos uma operação em `operations`.".into());
    }
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta está desabilitada nesta sessão. Use save_mode='modloader'.".into());
    }
    let mod_folder = match target {
        SaveTarget::ModLoader { mod_folder } => mod_folder.as_deref(),
        SaveTarget::Direct => None,
    };
    let (root, ml_root, s) = scan(session, mod_folder)?;
    let mut entries = s.entries.clone();
    let mut next_uid = entries.iter().map(|e| e.uid).max().unwrap_or(0) + 1;
    let mut dirty: BTreeSet<String> = BTreeSet::new();
    let mut done: Vec<String> = Vec::new();
    let mut created: Vec<String> = Vec::new();
    let find = |entries: &mut Vec<EnexEntry>, uid: u64| -> Result<usize, String> {
        entries.iter().position(|e| e.uid == uid).ok_or_else(|| format!("ENEX uid {uid} não existe (liste de novo com gta_enex_list)."))
    };

    for op in ops {
        match op {
            EnexOp::Update { uid, set } => {
                let i = find(&mut entries, *uid)?;
                let old_file = entries[i].source_file.clone();
                apply(&mut entries[i], set);
                if let Some(f) = set.file.as_deref() {
                    let nf = pick_file(&s, &entries, &root, Some(f), entries[i].enter_pos, entries[i].interior)?;
                    entries[i].source_file = nf.clone();
                    dirty.insert(nf);
                }
                dirty.insert(old_file);
                done.push(format!("uid {uid} ({}) atualizado", entries[i].name));
            }
            EnexOp::Move { uid, part, offset } => {
                let i = find(&mut entries, *uid)?;
                let e = &mut entries[i];
                let exit = matches!(part.as_deref(), Some("exit"));
                let p = if exit { &mut e.exit_pos } else { &mut e.enter_pos };
                for k in 0..3 {
                    p[k] += offset[k];
                }
                dirty.insert(e.source_file.clone());
                done.push(format!("uid {uid} ({}): {} movido para {:?}", e.name, if exit { "ponto de saída" } else { "marcador" }, p));
            }
            EnexOp::Delete { uid } => {
                let i = find(&mut entries, *uid)?;
                let e = entries.remove(i);
                dirty.insert(e.source_file.clone());
                done.push(format!("uid {uid} ({}) excluído", e.name));
            }
            EnexOp::Create { set, ground_level } => {
                let pos = lift(set.marker_pos, *ground_level)
                    .ok_or("`create` precisa de `marker_pos: [x, y, z]`.")?;
                let interior = set.interior.unwrap_or(0);
                let file = pick_file(&s, &entries, &root, set.file.as_deref(), pos, interior)?;
                let mut e = new_entry(next_uid, file.clone(), pos, interior);
                next_uid += 1;
                let mut set = set.clone();
                set.marker_pos = Some(pos);
                set.exit_pos = lift(set.exit_pos, *ground_level);
                apply(&mut e, &set);
                if e.name.is_empty() {
                    e.name = unique_name(&entries);
                }
                dirty.insert(file);
                created.push(e.name.clone());
                done.push(format!("ENEX \"{}\" criado no interior {}", e.name, e.interior));
                entries.push(e);
            }
            EnexOp::CreatePair { name, entrance, exit, ground_level } => {
                let a_pos = lift(entrance.marker_pos, *ground_level).ok_or("`entrance.marker_pos` é obrigatório.")?;
                let b_pos = lift(exit.marker_pos, *ground_level).ok_or("`exit.marker_pos` é obrigatório.")?;
                let name = name
                    .as_deref()
                    .map(|n| n.trim().replace('"', ""))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| unique_name(&entries));
                let a_int = entrance.interior.unwrap_or(0);
                let b_int = exit.interior.ok_or("`exit.interior` é obrigatório (ID do interior do outro lado; 0 = mundo aberto).")?;
                let fa = pick_file(&s, &entries, &root, entrance.file.as_deref(), a_pos, a_int)?;
                let fb = pick_file(&s, &entries, &root, exit.file.as_deref(), b_pos, b_int)?;
                let mut a = new_entry(next_uid, fa.clone(), a_pos, a_int);
                let mut b = new_entry(next_uid + 1, fb.clone(), b_pos, b_int);
                next_uid += 2;
                b.exit_pos = [b_pos[0], b_pos[1] + 2.0, b_pos[2]];
                b.exit_angle = 0.0;
                b.flags = 0;
                for (e, f) in [(&mut a, entrance), (&mut b, exit)] {
                    let mut f = f.clone();
                    f.marker_pos = Some(e.enter_pos);
                    f.exit_pos = lift(f.exit_pos, *ground_level);
                    apply(e, &f);
                    e.name = name.clone();
                }
                dirty.insert(fa);
                dirty.insert(fb);
                created.push(name.clone());
                done.push(format!(
                    "Par \"{name}\" criado: entrada no interior {a_int} -> aparece em {:?} (interior {b_int}); voltar -> aparece em {:?}",
                    b.exit_pos, a.exit_pos
                ));
                entries.push(a);
                entries.push(b);
            }
        }
    }

    // Save every changed file.
    let mut saved = Vec::new();
    let root_s = root.as_path();
    for file in &dirty {
        let game = PathBuf::from(file);
        let label = enex_rel_of(root_s, &game);
        let mine: Vec<EnexEntry> = entries.iter().filter(|e| &e.source_file == file).cloned().collect();
        let ml = enex_ml_copy(root_s, &ml_root, &game);
        if target.is_modloader() {
            let base = fs::read(if ml.is_file() { &ml } else { &game }).map_err(|e| format!("Falha ao ler {label}: {e}"))?;
            if base.starts_with(b"bnry") {
                return Err(format!("{label} é binário; ENEX só existem em .ipl de texto."));
            }
            let out = replace_ipl_enex(&String::from_utf8_lossy(&base), &mine);
            let rel = write_modloader_file(root_s, &ml, out.as_bytes())?;
            record_change(Some(root_s), "map_enex", "Salvar ENEX no ModLoader (MCP)", format!("{} ENEX em {label} -> {rel}", mine.len()), None, true, Some("mcp"), vec![make_file_target(&ml, None)]);
            saved.push(rel);
        } else {
            let base = fs::read(&game).map_err(|e| format!("Falha ao ler {label}: {e}"))?;
            if base.starts_with(b"bnry") {
                return Err(format!("{label} é binário; ENEX só existem em .ipl de texto."));
            }
            let _ = ensure_backup(&game)?;
            let out = replace_ipl_enex(&String::from_utf8_lossy(&base), &mine);
            fs::write(&game, out.as_bytes()).map_err(|e| format!("Falha ao salvar {label}: {e}"))?;
            record_change(Some(root_s), "map_enex", "Salvar ENEX (MCP)", format!("{} ENEX em {label}", mine.len()), None, false, Some("mcp"), vec![make_file_target(&game, None)]);
            saved.push(if ml.is_file() {
                format!("{label} (atenção: existe uma cópia no ModLoader e o jogo usa a cópia)")
            } else {
                label
            });
        }
    }

    // Re-read so the reported uids are the ones a new listing will show.
    let (_, _, after) = scan(session, mod_folder)?;
    let labels = labels_of(&after);
    let created_entries: Vec<Value> = after
        .entries
        .iter()
        .filter(|e| created.iter().any(|n| n.eq_ignore_ascii_case(&e.name)))
        .map(|e| entry_json(e, &after.entries, &labels, None))
        .collect();
    let limit = limit_json(&after, after.entries.len());
    let warning = limit["over_limit"].as_bool().unwrap_or(false).then(|| {
        if after.limit.adjuster.is_some() {
            format!("Total de {} ENEX passa do limite configurado no limit adjuster ({}). O jogo pode travar ou ignorar entradas.", after.entries.len(), after.limit.effective())
        } else {
            format!("Total de {} ENEX passa do limite de {} do jogo original. Sem um limit adjuster que aumente o limite de ENEX, o jogo pode travar ou ignorar entradas.", after.entries.len(), after.limit.vanilla)
        }
    });
    Ok(json!({
        "applied": done,
        "saved_files": saved,
        "save_mode": if target.is_modloader() { "modloader" } else { "direct" },
        "created": created_entries,
        "limit": limit,
        "limit_warning": warning,
        "note": "Os uids seguem a ordem de carga; depois de criar ou excluir, use os uids desta resposta ou de uma nova gta_enex_list.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compass_follows_gta_heading() {
        assert_eq!(compass(0.0), "norte");
        assert_eq!(compass(90.0), "oeste");
        assert_eq!(compass(-180.0), "sul");
        assert_eq!(compass(270.0), "leste");
        assert_eq!(facing(90.0), [-1.0, 0.0]);
    }

    #[test]
    fn ops_parse() {
        let ops: Vec<EnexOp> = serde_json::from_value(json!([
            { "op": "update", "uid": 3, "exit_heading_deg": 90 },
            { "op": "move", "uid": 3, "part": "exit", "offset": [1, 0, 0] },
            { "op": "create_pair", "name": "TEST", "entrance": { "marker_pos": [0, 0, 3] }, "exit": { "marker_pos": [1, 1, 1001], "interior": 3 } },
            { "op": "delete", "uid": 4 }
        ]))
        .unwrap();
        assert_eq!(ops.len(), 4);
        assert!(matches!(&ops[0], EnexOp::Update { set, .. } if set.exit_heading_deg == Some(90.0)));
    }
}
