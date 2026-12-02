use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use gta_formats::file_diff::{compare_game_files, FileDiffCategory, FileIntegrityReport};
use gta_formats::{
    classify_region, compare_img_with_manifest, decompile_ipl, gta_sa_gxt_hash,
    parse_ipl_instances, update_binary_ipl, update_ide_entry, update_text_ipl, DecompiledIpl,
    GxtEntry, GxtFile, IfpArchive, IfpVersion, ImgArchive, ImgVanillaDiffReport, MapInstance,
    MapIplSource, TimecycData,
};
use serde::{Deserialize, Serialize};

use crate::history::{make_file_target, record_change};
use crate::modloader::{
    display_rel, ensure_backup, join_rel, modloader_mod_root, write_modloader_file, SaveTarget,
};
use crate::workspace::EngineSession;

// =========================================================================
// MAP EDITOR (.ipl, .ide, timecyc.dat)
// =========================================================================

pub fn map_list_ipls(
    session: &EngineSession,
    region_filter: Option<&str>,
) -> Result<Vec<MapIplSource>, String> {
    let root = session.require_gta_root()?;
    let mut out = Vec::new();
    let rf = region_filter.map(|s| s.trim().to_ascii_lowercase());

    // 1. Loose .ipl files discovered in catalog
    for ipl_path in &session.catalog.ipl_paths {
        let p = Path::new(ipl_path);
        let rel = display_rel(root, p);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("ipl");
        let (region, macro_zone) = classify_region(stem);
        if let Some(ref f) = rf {
            if !region.to_ascii_lowercase().contains(f)
                && !macro_zone.to_ascii_lowercase().contains(f)
                && !rel.to_ascii_lowercase().contains(f)
            {
                continue;
            }
        }
        let is_binary = fs::read(p)
            .map(|b| b.len() >= 4 && &b[0..4] == b"bnry")
            .unwrap_or(false);
        out.push(MapIplSource {
            key: format!("FILE::{}", p.display()),
            label: rel,
            region,
            macro_zone,
            is_binary,
            file_path: Some(p.display().to_string()),
            img_path: None,
            entry_name: None,
        });
    }

    // 2. Binary stream IPLs inside gta3.img
    for img_path in &session.catalog.img_paths {
        if !img_path.to_ascii_lowercase().ends_with("gta3.img") {
            continue;
        }
        if let Ok(arch) = ImgArchive::open(Path::new(img_path)) {
            for e in &arch.entries {
                if !e.name.to_ascii_lowercase().ends_with(".ipl") {
                    continue;
                }
                let stem = e.name.trim_end_matches(".ipl").trim_end_matches(".IPL");
                let (region, macro_zone) = classify_region(stem);
                if let Some(ref f) = rf {
                    if !region.to_ascii_lowercase().contains(f)
                        && !macro_zone.to_ascii_lowercase().contains(f)
                        && !e.name.to_ascii_lowercase().contains(f)
                    {
                        continue;
                    }
                }
                out.push(MapIplSource {
                    key: format!("IMG::{img_path}::{}", e.name),
                    label: format!("gta3.img/{}", e.name),
                    region,
                    macro_zone,
                    is_binary: true,
                    file_path: None,
                    img_path: Some(img_path.clone()),
                    entry_name: Some(e.name.clone()),
                });
            }
        }
    }

    Ok(out)
}

fn read_ipl_source_bytes(src: &MapIplSource) -> Result<Vec<u8>, String> {
    if let Some(fp) = &src.file_path {
        fs::read(fp).map_err(|e| format!("Falha ao ler IPL {fp}: {e}"))
    } else if let (Some(img_p), Some(entry)) = (&src.img_path, &src.entry_name) {
        let arch = ImgArchive::open(Path::new(img_p))
            .map_err(|e| format!("Falha ao abrir IMG {img_p}: {e}"))?;
        let idx = arch
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(entry))
            .ok_or_else(|| format!("Entrada IPL '{entry}' não encontrada em {img_p}."))?;
        arch.read_entry_bytes(idx)
            .map_err(|e| format!("Falha ao ler IPL '{entry}': {e}"))
    } else {
        Err("MapIplSource inválido: informe file_path ou img_path + entry_name.".to_string())
    }
}

pub fn resolve_ipl_source(session: &EngineSession, ipl_query: &str) -> Result<MapIplSource, String> {
    let list = map_list_ipls(session, None)?;
    let q = ipl_query.trim().to_ascii_lowercase();
    if let Some(found) = list.iter().find(|s| {
        s.key.to_ascii_lowercase() == q
            || s.label.to_ascii_lowercase() == q
            || s.entry_name
                .as_deref()
                .map(|e| e.eq_ignore_ascii_case(&q))
                .unwrap_or(false)
            || s.file_path
                .as_deref()
                .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
                .map(|n| n.eq_ignore_ascii_case(&q))
                .unwrap_or(false)
    }) {
        return Ok(found.clone());
    }
    Err(format!(
        "Arquivo IPL '{ipl_query}' não encontrado. Use `gta_map_list_regions` para listar os IPLs disponíveis."
    ))
}

pub fn map_load_ipl(
    session: &EngineSession,
    ipl_query: &str,
) -> Result<(MapIplSource, Vec<MapInstance>), String> {
    let src = resolve_ipl_source(session, ipl_query)?;
    let bytes = read_ipl_source_bytes(&src)?;
    let mut id_to_name: HashMap<u32, String> = HashMap::new();
    let mut id_to_model = HashMap::new();
    for m in &session.catalog.models {
        id_to_name.insert(m.id, m.model_name.clone());
        id_to_model.insert(m.id, m);
    }
    let mut uid = 0u64;
    let (mut instances, _) = parse_ipl_instances(&bytes, &src.key, &id_to_name, &mut uid)?;
    for inst in &mut instances {
        if let Some(m) = id_to_model.get(&inst.id) {
            inst.txd_name = m.txd_name.clone();
            inst.source_ide = Some(m.source_ide.clone());
            inst.draw_distance = m.draw_distance;
            inst.flags = m.flags;
            inst.time_on = m.time_on;
            inst.time_off = m.time_off;
        }
    }
    Ok((src, instances))
}

pub fn map_decompile_ipl(
    session: &EngineSession,
    ipl_query: &str,
) -> Result<DecompiledIpl, String> {
    let src = resolve_ipl_source(session, ipl_query)?;
    let bytes = read_ipl_source_bytes(&src)?;
    let mut id_to_name: HashMap<u32, String> = HashMap::new();
    for m in &session.catalog.models {
        id_to_name.insert(m.id, m.model_name.clone());
    }
    decompile_ipl(&bytes, &src.label, Some(&id_to_name))
}

#[derive(Debug, Clone, Deserialize)]
pub struct MapInstanceMutation {
    /// `"add" | "update" | "delete"`
    pub action: String,
    /// Instance 0-based index in the IPL (for `update` / `delete`).
    pub index: Option<usize>,
    pub model_id: Option<u32>,
    pub model_name: Option<String>,
    pub pos: Option<[f32; 3]>,
    pub rot: Option<[f32; 4]>,
    pub interior: Option<i32>,
    pub lod: Option<i32>,
}

pub fn map_mutate_ipl(
    session: &EngineSession,
    ipl_query: &str,
    mutations: &[MapInstanceMutation],
    target: &SaveTarget,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta de IPL está desabilitada nesta sessão. Use save_mode='modloader'.".to_string());
    }
    let root = session.require_gta_root()?;
    let (src, mut instances) = map_load_ipl(session, ipl_query)?;
    let orig_bytes = read_ipl_source_bytes(&src)?;

    for m in mutations {
        match m.action.trim().to_ascii_lowercase().as_str() {
            "add" => {
                let (id, name, txd) = if let Some(mid) = m.model_id {
                    let found = session.catalog.models.iter().find(|c| c.id == mid);
                    (
                        mid,
                        m.model_name
                            .clone()
                            .or_else(|| found.map(|f| f.model_name.clone()))
                            .unwrap_or_else(|| format!("model_{mid}")),
                        found.map(|f| f.txd_name.clone()).unwrap_or_default(),
                    )
                } else if let Some(mname) = &m.model_name {
                    let found = session
                        .catalog
                        .models
                        .iter()
                        .find(|c| c.model_name.eq_ignore_ascii_case(mname))
                        .ok_or_else(|| format!("Modelo '{mname}' não encontrado no catálogo IDE."))?;
                    (found.id, found.model_name.clone(), found.txd_name.clone())
                } else {
                    return Err("Informe `model_id` ou `model_name` para action='add'.".to_string());
                };
                let pos = m
                    .pos
                    .ok_or_else(|| "Informe `pos: [x, y, z]` para action='add'.".to_string())?;
                let rot = m.rot.unwrap_or([0.0, 0.0, 0.0, 1.0]);
                instances.push(MapInstance {
                    uid: (instances.len() as u64) + 1,
                    source_key: src.key.clone(),
                    id,
                    model_name: name,
                    txd_name: txd,
                    interior: m.interior.unwrap_or(0),
                    pos,
                    rot,
                    lod: m.lod.unwrap_or(-1),
                    source_ide: None,
                    draw_distance: None,
                    flags: None,
                    time_on: None,
                    time_off: None,
                });
            }
            "update" => {
                let idx = m
                    .index
                    .ok_or_else(|| "Informe `index` (0-based) para action='update'.".to_string())?;
                let inst_len = instances.len();
                let inst = instances
                    .get_mut(idx)
                    .ok_or_else(|| format!("Índice {idx} fora do intervalo (0..{inst_len})."))?;
                if let Some(p) = m.pos {
                    inst.pos = p;
                }
                if let Some(r) = m.rot {
                    inst.rot = r;
                }
                if let Some(i) = m.interior {
                    inst.interior = i;
                }
                if let Some(l) = m.lod {
                    inst.lod = l;
                }
            }
            "delete" => {
                let idx = m
                    .index
                    .ok_or_else(|| "Informe `index` (0-based) para action='delete'.".to_string())?;
                if idx >= instances.len() {
                    return Err(format!("Índice {idx} fora do intervalo (0..{}).", instances.len()));
                }
                instances.remove(idx);
            }
            other => {
                return Err(format!(
                    "action inválido '{other}'. Use 'add', 'update' ou 'delete'."
                ));
            }
        }
    }

    let out_bytes = if src.is_binary {
        update_binary_ipl(&orig_bytes, &instances)
    } else {
        let orig_text = String::from_utf8_lossy(&orig_bytes);
        update_text_ipl(&orig_text, &instances).into_bytes()
    };

    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = if let Some(fp) = &src.file_path {
                let rel = display_rel(root, Path::new(fp));
                join_rel(&ml_root, &rel)
            } else {
                let ename = src.entry_name.as_deref().unwrap_or("stream.ipl");
                ml_root.join("maps-stream").join(ename)
            };
            let rel = write_modloader_file(root, &dest, &out_bytes)?;
            record_change(
                Some(root),
                "map_ipl",
                "Editar Mapa IPL (ModLoader MCP)",
                format!("{} mutação(ões) aplicadas em {} -> {rel}", mutations.len(), src.label),
                None,
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(format!("Salvo em {rel} ({} instâncias totais).", instances.len()))
        }
        SaveTarget::Direct => {
            if let Some(fp) = &src.file_path {
                let p = Path::new(fp);
                let _ = ensure_backup(p)?;
                fs::write(p, &out_bytes)
                    .map_err(|e| format!("Falha ao salvar IPL {fp}: {e}"))?;
                record_change(
                    Some(root),
                    "map_ipl",
                    "Editar Mapa IPL Direto (MCP)",
                    format!("{} mutação(ões) aplicadas em {fp}", mutations.len()),
                    None,
                    false,
                    Some("mcp"),
                    vec![make_file_target(p, None)],
                );
                Ok(format!("Salvo diretamente em {fp} ({} instâncias).", instances.len()))
            } else if let (Some(img_p), Some(entry)) = (&src.img_path, &src.entry_name) {
                let mut arch = ImgArchive::open(Path::new(img_p))
                    .map_err(|e| format!("Falha ao abrir IMG: {e}"))?;
                let idx = arch
                    .entries
                    .iter()
                    .position(|e| e.name.eq_ignore_ascii_case(entry))
                    .ok_or_else(|| format!("Entrada '{entry}' não encontrada no IMG."))?;
                gta_formats::backup_store::before_write_img_entry(
                    gta_formats::backup_store::active_root().as_deref(),
                    &arch,
                    entry,
                )?;
                arch.replace_entry(idx, &out_bytes)
                    .map_err(|e| format!("Falha ao gravar IPL no IMG: {e}"))?;
                record_change(
                    Some(root),
                    "map_ipl",
                    "Editar Stream IPL no IMG (MCP)",
                    format!("Atualizado {entry} em {img_p}"),
                    None,
                    false,
                    Some("mcp"),
                    vec![make_file_target(Path::new(img_p), Some(entry))],
                );
                Ok(format!("Atualizado {entry} em {img_p} ({} instâncias).", instances.len()))
            } else {
                Err("Destino IPL inválido.".to_string())
            }
        }
    }
}

pub fn map_update_ide(
    session: &EngineSession,
    ide_rel_path: &str,
    model_id: u32,
    model_name: &str,
    txd_name: &str,
    draw_distance: f32,
    flags: u32,
    time_on: Option<u8>,
    time_off: Option<u8>,
    target: &SaveTarget,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta de IDE está desabilitada nesta sessão. Use save_mode='modloader'.".to_string());
    }
    let root = session.require_gta_root()?;
    let orig_path = join_rel(root, ide_rel_path);
    let orig_text = fs::read_to_string(&orig_path)
        .map_err(|e| format!("Falha ao ler IDE {}: {e}", orig_path.display()))?;
    let updated_text = update_ide_entry(
        &orig_text,
        model_id,
        model_name,
        txd_name,
        draw_distance,
        flags,
        time_on,
        time_off,
    );

    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = join_rel(&ml_root, ide_rel_path);
            let rel = write_modloader_file(root, &dest, updated_text.as_bytes())?;
            record_change(
                Some(root),
                "map_ide",
                "Editar IDE (ModLoader MCP)",
                format!("Atualizado #{model_id} ({model_name}) em {rel}"),
                None,
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(rel)
        }
        SaveTarget::Direct => {
            let _ = ensure_backup(&orig_path)?;
            fs::write(&orig_path, updated_text.as_bytes())
                .map_err(|e| format!("Falha ao gravar IDE: {e}"))?;
            record_change(
                Some(root),
                "map_ide",
                "Editar IDE Direto (MCP)",
                format!("Atualizado #{model_id} ({model_name}) em {ide_rel_path}"),
                None,
                false,
                Some("mcp"),
                vec![make_file_target(&orig_path, None)],
            );
            Ok(ide_rel_path.to_string())
        }
    }
}

pub fn map_get_timecyc(session: &EngineSession) -> TimecycData {
    if let Some(root) = &session.gta_root {
        return TimecycData::load_from_gta_dir(root);
    }
    TimecycData::default_sa_fallback()
}

// =========================================================================
// IFP ANIMATIONS
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpAnimSummary {
    pub index: usize,
    pub name: String,
    pub bone_count: usize,
    pub duration_secs: f32,
    pub total_keyframes: usize,
    pub has_translation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpInspectResult {
    pub source: String,
    pub version: String,
    pub internal_name: String,
    pub animation_count: usize,
    pub animations: Vec<IfpAnimSummary>,
}

fn load_ifp_archive(session: &EngineSession, ifp_source: &str) -> Result<(IfpArchive, String, String), String> {
    let name = if ifp_source.to_ascii_lowercase().ends_with(".ifp") || Path::new(ifp_source).is_file() {
        ifp_source.to_string()
    } else {
        format!("{ifp_source}.ifp")
    };
    let (bytes, resolved) = session.find_entry_bytes(&name).or_else(|_| {
        if let Some(root) = &session.gta_root {
            let anim_p = root.join("anim").join(&name);
            if anim_p.is_file() {
                let b = fs::read(&anim_p).map_err(|e| e.to_string())?;
                return Ok((b, anim_p.display().to_string()));
            }
        }
        Err(format!("Arquivo IFP '{ifp_source}' não encontrado."))
    })?;
    let archive = IfpArchive::from_bytes(&bytes)?;
    let fname = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("custom.ifp")
        .to_string();
    Ok((archive, resolved, fname))
}

pub fn ifp_inspect(session: &EngineSession, ifp_source: &str) -> Result<IfpInspectResult, String> {
    let (archive, resolved, _) = load_ifp_archive(session, ifp_source)?;
    let animations: Vec<IfpAnimSummary> = archive
        .animations
        .iter()
        .enumerate()
        .map(|(index, a)| IfpAnimSummary {
            index,
            name: a.name.clone(),
            bone_count: a.tracks.len(),
            duration_secs: a.duration(),
            total_keyframes: a.total_keyframes(),
            has_translation: a.has_translation(),
        })
        .collect();
    Ok(IfpInspectResult {
        source: resolved,
        version: archive.version.label().to_string(),
        internal_name: archive.internal_name,
        animation_count: animations.len(),
        animations,
    })
}

pub fn ifp_edit(
    session: &EngineSession,
    ifp_source: &str,
    operation: &str,
    anim_name: Option<&str>,
    new_name: Option<&str>,
    merge_ifp_source: Option<&str>,
    target_version: Option<&str>,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta de IFP está desabilitada nesta sessão. Use save_mode='modloader'.".to_string());
    }
    let (mut archive, _, file_name) = load_ifp_archive(session, ifp_source)?;
    let op = operation.trim().to_ascii_lowercase();

    match op.as_str() {
        "rename" => {
            let old = anim_name.ok_or_else(|| "Informe `anim_name`.".to_string())?;
            let nn = new_name.ok_or_else(|| "Informe `new_name`.".to_string())?;
            let anim = archive
                .animations
                .iter_mut()
                .find(|a| a.name.eq_ignore_ascii_case(old))
                .ok_or_else(|| format!("Animação '{old}' não encontrada."))?;
            anim.name = nn.to_string();
        }
        "duplicate" => {
            let old = anim_name.ok_or_else(|| "Informe `anim_name`.".to_string())?;
            let nn = new_name.ok_or_else(|| "Informe `new_name`.".to_string())?;
            let mut cloned = archive
                .animations
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(old))
                .ok_or_else(|| format!("Animação '{old}' não encontrada."))?
                .clone();
            cloned.name = nn.to_string();
            archive.animations.push(cloned);
        }
        "delete" => {
            let old = anim_name.ok_or_else(|| "Informe `anim_name`.".to_string())?;
            let before = archive.animations.len();
            archive.animations.retain(|a| !a.name.eq_ignore_ascii_case(old));
            if archive.animations.len() == before {
                return Err(format!("Animação '{old}' não encontrada."));
            }
        }
        "remove_trans_keys" => {
            let old = anim_name.ok_or_else(|| "Informe `anim_name`.".to_string())?;
            let anim = archive
                .animations
                .iter_mut()
                .find(|a| a.name.eq_ignore_ascii_case(old))
                .ok_or_else(|| format!("Animação '{old}' não encontrada."))?;
            for track in &mut anim.tracks {
                track.keyframe_type = gta_formats::KeyframeType::Rotation;
                for kf in &mut track.frames {
                    kf.translation = None;
                }
            }
        }
        "convert_version" => {
            archive.version = match target_version.unwrap_or("anp3").to_ascii_lowercase().as_str() {
                "anpk" | "vc" | "gta3" => IfpVersion::Anpk,
                "anp3" | "sa" => IfpVersion::Anp3,
                other => return Err(format!("Versão IFP inválida '{other}'. Use 'anp3' ou 'anpk'.")),
            };
        }
        "merge" => {
            let src2 = merge_ifp_source.ok_or_else(|| "Informe `merge_ifp_source`.".to_string())?;
            let (other_arch, _, _) = load_ifp_archive(session, src2)?;
            for anim in other_arch.animations {
                if let Some(pos) = archive
                    .animations
                    .iter()
                    .position(|a| a.name.eq_ignore_ascii_case(&anim.name))
                {
                    archive.animations[pos] = anim;
                } else {
                    archive.animations.push(anim);
                }
            }
        }
        other => {
            return Err(format!(
                "Operação IFP inválida '{other}'. Use: rename, duplicate, delete, remove_trans_keys, convert_version, merge."
            ));
        }
    }

    let bytes = archive.to_bytes();
    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let root = session.require_gta_root()?;
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = ml_root.join(&file_name);
            let rel = write_modloader_file(root, &dest, &bytes)?;
            record_change(
                Some(root),
                "ifp",
                "Editar IFP (ModLoader MCP)",
                format!("Operação '{op}' em {file_name} -> {rel}"),
                None,
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(rel)
        }
        SaveTarget::Direct => {
            let dest = output_path
                .map(|p| p.to_path_buf())
                .ok_or_else(|| "Informe `output_path` para save_mode='direct' em IFP.".to_string())?;
            let _ = ensure_backup(&dest)?;
            fs::write(&dest, &bytes).map_err(|e| format!("Falha ao gravar IFP: {e}"))?;
            Ok(dest.display().to_string())
        }
    }
}

// =========================================================================
// GXT SUBTITLES / TEXT
// =========================================================================

pub fn gxt_list_languages(session: &EngineSession) -> Result<Vec<String>, String> {
    let root = session.require_gta_root()?;
    let text_dir = root.join("text");
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&text_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file()
                && p.extension()
                    .and_then(|x| x.to_str())
                    .map(|x| x.eq_ignore_ascii_case("gxt"))
                    .unwrap_or(false)
            {
                if let Some(n) = p.file_name().and_then(|x| x.to_str()) {
                    out.push(n.to_string());
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

pub(crate) fn load_gxt_file_public(
    session: &EngineSession,
    gxt_name: &str,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(GxtFile, PathBuf, bool), String> {
    load_gxt_file(session, gxt_name, prefer_modloader, mod_folder)
}

fn load_gxt_file(
    session: &EngineSession,
    gxt_name: &str,
    prefer_modloader: bool,
    mod_folder: Option<&str>,
) -> Result<(GxtFile, PathBuf, bool), String> {
    let root = session.require_gta_root()?;
    let fname = if gxt_name.to_ascii_lowercase().ends_with(".gxt") {
        gxt_name.to_string()
    } else {
        format!("{gxt_name}.gxt")
    };
    let rel = format!("text/{fname}");
    let (path, from_ml) =
        crate::modloader::resolve_data_read_path(root, &rel, prefer_modloader, mod_folder);
    let bytes = fs::read(&path).map_err(|e| format!("Falha ao ler GXT {}: {e}", path.display()))?;
    let gxt = GxtFile::from_bytes(&bytes)?;
    Ok((gxt, path, from_ml))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GxtSearchHit {
    pub table: String,
    pub key_name: Option<String>,
    pub key_hash_hex: String,
    pub text: String,
}

pub fn gxt_search(
    session: &EngineSession,
    gxt_name: &str,
    table_filter: Option<&str>,
    query: Option<&str>,
    limit: usize,
) -> Result<(Vec<String>, Vec<GxtSearchHit>), String> {
    let (gxt, _, _) = load_gxt_file(session, gxt_name, true, None)?;
    let tf = table_filter.map(|s| s.trim().to_ascii_lowercase());
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let max_items = if limit == 0 { 100 } else { limit.min(1000) };

    let table_names: Vec<String> = gxt.tables.iter().map(|t| t.name.clone()).collect();
    let mut hits = Vec::new();
    for table in &gxt.tables {
        if let Some(ref f) = tf {
            if !table.name.to_ascii_lowercase().contains(f) {
                continue;
            }
        }
        for e in &table.entries {
            let hash_hex = format!("{:08X}", e.hash);
            if !q.is_empty() {
                let m_key = e
                    .key_name
                    .as_deref()
                    .map(|k| k.to_ascii_lowercase().contains(&q))
                    .unwrap_or(false);
                let m_hash = hash_hex.to_ascii_lowercase().contains(&q);
                let m_text = e.value.to_ascii_lowercase().contains(&q);
                if !m_key && !m_hash && !m_text {
                    continue;
                }
            }
            hits.push(GxtSearchHit {
                table: table.name.clone(),
                key_name: e.key_name.clone(),
                key_hash_hex: hash_hex,
                text: e.value.clone(),
            });
            if hits.len() >= max_items {
                return Ok((table_names, hits));
            }
        }
    }
    Ok((table_names, hits))
}

#[derive(Debug, Clone, Deserialize)]
pub struct GxtPatchEntry {
    pub table: Option<String>,
    /// Key name (e.g. `"INFERNU"`, `"MAIN_1"`) or 8-hex CRC32 hash (e.g. `"0x1234ABCD"`).
    pub key: String,
    /// New text value; if `None` and `delete == true`, removes the entry.
    pub text: Option<String>,
    #[serde(default)]
    pub delete: bool,
}

pub fn gxt_patch_entries(
    session: &EngineSession,
    gxt_name: &str,
    patches: &[GxtPatchEntry],
    target: &SaveTarget,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta de GXT está desabilitada nesta sessão. Use save_mode='modloader'.".to_string());
    }
    let root = session.require_gta_root()?;
    let (mut gxt, _, _) = load_gxt_file(session, gxt_name, true, Some(target.folder_name()))?;
    let mut applied = 0usize;

    for p in patches {
        let tbl_name = p.table.as_deref().unwrap_or("MAIN");
        let hash = if let Some(hex) = p.key.strip_prefix("0x").or_else(|| p.key.strip_prefix("0X")) {
            u32::from_str_radix(hex, 16)
                .map_err(|_| format!("Hash hex inválido '{}'.", p.key))?
        } else {
            gta_sa_gxt_hash(&p.key)
        };

        let table = gxt
            .tables
            .iter_mut()
            .find(|t| t.name.eq_ignore_ascii_case(tbl_name))
            .ok_or_else(|| format!("Tabela GXT '{tbl_name}' não encontrada."))?;

        if p.delete {
            table.entries.retain(|e| e.hash != hash);
            applied += 1;
            continue;
        }
        let new_text = p
            .text
            .clone()
            .ok_or_else(|| format!("Informe `text` para a chave '{}'.", p.key))?;

        if let Some(existing) = table.entries.iter_mut().find(|e| e.hash == hash) {
            existing.value = new_text;
        } else {
            table.entries.push(GxtEntry {
                hash,
                key_name: if p.key.starts_with("0x") || p.key.starts_with("0X") {
                    None
                } else {
                    Some(p.key.clone())
                },
                value: new_text,
            });
        }
        applied += 1;
    }

    let bytes = gxt.to_bytes();
    let fname = if gxt_name.to_ascii_lowercase().ends_with(".gxt") {
        gxt_name.to_string()
    } else {
        format!("{gxt_name}.gxt")
    };
    let rel = format!("text/{fname}");

    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = join_rel(&ml_root, &rel);
            let saved = write_modloader_file(root, &dest, &bytes)?;
            record_change(
                Some(root),
                "gxt",
                "Editar Legendas GXT (ModLoader MCP)",
                format!("{applied} legenda(s) atualizada(s) em {saved}"),
                None,
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(format!("Salvo em {saved} ({applied} entradas atualizadas)."))
        }
        SaveTarget::Direct => {
            let dest = join_rel(root, &rel);
            let _ = ensure_backup(&dest)?;
            fs::write(&dest, &bytes).map_err(|e| format!("Falha ao gravar GXT: {e}"))?;
            record_change(
                Some(root),
                "gxt",
                "Editar Legendas GXT Direto (MCP)",
                format!("{applied} legenda(s) atualizada(s) em {rel}"),
                None,
                false,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(format!("Salvo diretamente em {rel} ({applied} entradas atualizadas)."))
        }
    }
}

// =========================================================================
// AUDIO (SFX & STREAMS)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioLibrarySummary {
    pub sfx_paks: Vec<String>,
    pub stream_paks: Vec<String>,
    pub total_sfx_banks: usize,
    pub total_stream_tracks: usize,
}

pub fn audio_scan(session: &EngineSession) -> Result<AudioLibrarySummary, String> {
    let root = session.require_gta_root()?;
    let cfg = root.join("audio").join("CONFIG");
    let sfx_paks = fs::read(cfg.join("PakFiles.dat"))
        .map(|b| gta_formats::audio::parse_pak_files(&b))
        .unwrap_or_else(|_| {
            gta_formats::audio::DEFAULT_SFX_PAKS
                .iter()
                .map(|s| s.to_string())
                .collect()
        });
    let stream_paks = fs::read(cfg.join("StrmPaks.dat"))
        .map(|b| gta_formats::audio::parse_strm_paks(&b))
        .unwrap_or_else(|_| {
            gta_formats::audio::DEFAULT_STREAM_PAKS
                .iter()
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect()
        });
    let total_sfx_banks = fs::read(cfg.join("BankLkup.dat"))
        .map(|b| gta_formats::audio::parse_lookup_table(&b).len())
        .unwrap_or(0);
    let total_stream_tracks = fs::read(cfg.join("TrakLkup.dat"))
        .map(|b| gta_formats::audio::parse_lookup_table(&b).len())
        .unwrap_or(0);

    Ok(AudioLibrarySummary {
        sfx_paks,
        stream_paks,
        total_sfx_banks,
        total_stream_tracks,
    })
}

// =========================================================================
// INTEGRITY / VANILLA COMPARATOR
// =========================================================================

pub fn integrity_compare_files(
    session: &EngineSession,
    category: &str,
) -> Result<FileIntegrityReport, String> {
    let root = session.require_gta_root()?;
    let cat = match category.trim().to_ascii_lowercase().as_str() {
        "data" => FileDiffCategory::Data,
        "models_txd" | "txd" => FileDiffCategory::ModelsTxd,
        "audio" => FileDiffCategory::Audio,
        "all" | "" => FileDiffCategory::All,
        other => {
            return Err(format!(
                "Categoria inválida '{other}'. Use 'data', 'models_txd', 'audio' ou 'all'."
            ));
        }
    };
    compare_game_files(root, Some(cat), None)
}

pub fn integrity_compare_img(
    session: &EngineSession,
    img_path: &str,
) -> Result<ImgVanillaDiffReport, String> {
    let p = Path::new(img_path);
    let resolved = if p.is_file() {
        p.to_path_buf()
    } else if let Some(root) = &session.gta_root {
        let m = root.join("models").join(img_path);
        if m.is_file() { m } else { root.join(img_path) }
    } else {
        return Err(format!("Arquivo IMG '{img_path}' não encontrado."));
    };
    let arch = ImgArchive::open(&resolved).map_err(|e| format!("Falha ao abrir IMG: {e}"))?;
    compare_img_with_manifest(&arch, None)
}

/// Extract `.col` collision models (spheres, boxes, mesh face/vertex counts and bounds)
/// for a list of map model names by scanning `models/gta3.img` and `models/coll/*.col`.
pub fn map_get_model_collisions(
    session: &EngineSession,
    model_names: &[String],
) -> Result<serde_json::Value, String> {
    let root = session.require_gta_root()?;
    let mut wanted: std::collections::HashSet<String> = model_names
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if wanted.is_empty() {
        return Ok(serde_json::json!({ "found": 0, "models": {} }));
    }

    let mut found = serde_json::Map::new();

    // 1. Scan models/gta3.img .col entries
    let gta3 = root.join("models").join("gta3.img");
    if let Ok(arch) = ImgArchive::open(&gta3) {
        for (idx, entry) in arch.entries.iter().enumerate() {
            if wanted.is_empty() { break; }
            if !entry.name.to_ascii_lowercase().ends_with(".col") { continue; }
            let Ok(bytes) = arch.read_entry_bytes(idx) else { continue };
            let Ok(models) = gta_formats::parse_col_archive(&bytes) else { continue };
            for m in models {
                let low = m.model_name.to_ascii_lowercase();
                if wanted.remove(&low) {
                    found.insert(
                        low,
                        serde_json::json!({
                            "name": m.model_name,
                            "version": m.version_label,
                            "spheres": m.spheres.len(),
                            "boxes": m.boxes.len(),
                            "vertices": m.mesh_vertices.len() / 3,
                            "faces": m.mesh_indices.len() / 3,
                            "bounds": m.bounds
                        }),
                    );
                }
            }
        }
    }

    // 2. Scan models/coll/*.col if any remain
    if !wanted.is_empty() {
        let coll_dir = root.join("models").join("coll");
        if let Ok(rd) = fs::read_dir(&coll_dir) {
            for e in rd.flatten() {
                if wanted.is_empty() { break; }
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("col")).unwrap_or(false) {
                    if let Ok(bytes) = fs::read(&p) {
                        if let Ok(models) = gta_formats::parse_col_archive(&bytes) {
                            for m in models {
                                let low = m.model_name.to_ascii_lowercase();
                                if wanted.remove(&low) {
                                    found.insert(
                                        low,
                                        serde_json::json!({
                                            "name": m.model_name,
                                            "version": m.version_label,
                                            "spheres": m.spheres.len(),
                                            "boxes": m.boxes.len(),
                                            "vertices": m.mesh_vertices.len() / 3,
                                            "faces": m.mesh_indices.len() / 3,
                                            "bounds": m.bounds
                                        }),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(serde_json::json!({
        "found": found.len(),
        "missing": wanted.into_iter().collect::<Vec<_>>(),
        "models": found
    }))
}
