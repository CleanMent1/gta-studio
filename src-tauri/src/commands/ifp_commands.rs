use crate::commands::backup_commands::{before_write_file, before_write_img_entry};
use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{
    current_gta_root, make_file_target, make_img_entry_target, record_change,
};
use crate::commands::img_commands::ImgState;
use crate::commands::txd_commands::ImgOriginDto;
use crate::commands::viewport_commands::CachedTexture;
use gta_formats::{
    export_ifp_anim_to_bvh, import_bvh_to_ifp_anim, IfpAnimation, IfpArchive, IfpVersion,
    ImgArchive,
};
use rw_core::{parse_dff, DffClump, TexDictionary, TxdReadOptions};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::ipc::Response;
use tauri::State;

#[derive(Default)]
pub struct IfpSession {
    pub archive: Option<IfpArchive>,
    pub file_path: Option<PathBuf>,
    pub img_origin: Option<ImgOriginDto>,
    pub dirty: bool,
    // Armed weapon attachment (right-hand bone 24/25)
    pub weapon_name: Option<String>,
    pub weapon_clump: Option<DffClump>,
    pub weapon_textures: HashMap<String, CachedTexture>,
}

#[derive(Default)]
pub struct IfpState {
    pub inner: Mutex<IfpSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpAnimSummaryDto {
    pub index: usize,
    pub name: String,
    pub track_count: usize,
    pub keyframe_count: usize,
    pub duration: f32,
    pub has_translation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeaponSceneDto {
    pub name: String,
    pub clump: DffClump,
    pub found_textures: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpStateDto {
    pub file_name: String,
    pub file_path: Option<String>,
    pub img_origin: Option<ImgOriginDto>,
    pub dirty: bool,
    pub version: IfpVersion,
    pub version_label: String,
    pub internal_name: String,
    pub animations: Vec<IfpAnimSummaryDto>,
    pub weapon: Option<WeaponSceneDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpMergeResultDto {
    pub state: IfpStateDto,
    pub added: usize,
    pub replaced: usize,
}

fn build_weapon_dto(session: &IfpSession) -> Option<WeaponSceneDto> {
    let clump = session.weapon_clump.as_ref()?;
    let name = session.weapon_name.clone().unwrap_or_default();
    let found_textures = clump
        .referenced_textures()
        .into_iter()
        .filter(|t| session.weapon_textures.contains_key(&t.to_ascii_lowercase()))
        .collect();
    Some(WeaponSceneDto {
        name,
        clump: clump.clone(),
        found_textures,
    })
}

fn build_ifp_dto(session: &IfpSession) -> Option<IfpStateDto> {
    let arc = session.archive.as_ref()?;
    let file_name = session
        .img_origin
        .as_ref()
        .map(|o| o.entry_name.clone())
        .or_else(|| {
            session
                .file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| format!("{}.ifp", arc.internal_name));

    let animations = arc
        .animations
        .iter()
        .enumerate()
        .map(|(index, a)| IfpAnimSummaryDto {
            index,
            name: a.name.clone(),
            track_count: a.tracks.len(),
            keyframe_count: a.total_keyframes(),
            duration: a.duration(),
            has_translation: a.has_translation(),
        })
        .collect();

    Some(IfpStateDto {
        file_name,
        file_path: session.file_path.as_ref().map(|p| p.display().to_string()),
        img_origin: session.img_origin.clone(),
        dirty: session.dirty,
        version: arc.version,
        version_label: arc.version.label().to_string(),
        internal_name: arc.internal_name.clone(),
        animations,
        weapon: build_weapon_dto(session),
    })
}

fn load_weapon_textures_from_txd(
    cache: &mut HashMap<String, CachedTexture>,
    txd: &TexDictionary,
    source: &str,
) {
    for tex in &txd.textures {
        let key = tex.name.to_ascii_lowercase();
        if cache.contains_key(&key) {
            continue;
        }
        if let Some(m0) = tex.mipmaps.first() {
            let has_alpha = tex.has_alpha || m0.rgba.chunks_exact(4).any(|px| px[3] < 250);
            cache.insert(
                key,
                CachedTexture {
                    name: tex.name.clone(),
                    source: source.to_string(),
                    width: m0.width,
                    height: m0.height,
                    has_alpha,
                    rgba: m0.rgba.clone(),
                },
            );
        }
    }
}

#[tauri::command]
pub fn ifp_get_state(ifp_state: State<'_, IfpState>) -> Result<Option<IfpStateDto>, String> {
    let guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    Ok(build_ifp_dto(&guard))
}

#[tauri::command]
pub fn ifp_get_weapon(ifp_state: State<'_, IfpState>) -> Result<Option<WeaponSceneDto>, String> {
    let guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    Ok(build_weapon_dto(&guard))
}

#[tauri::command]
pub fn ifp_open_file(
    path: String,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpStateDto, String> {
    let p = PathBuf::from(&path);
    let bytes = std::fs::read(&p).map_err(|e| format!("Falha ao ler IFP: {e}"))?;
    let archive = IfpArchive::from_bytes(&bytes)?;

    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    guard.archive = Some(archive);
    guard.file_path = Some(p);
    guard.img_origin = None;
    guard.dirty = false;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao construir estado IFP.".into())
}

#[tauri::command]
pub fn ifp_open_from_img(
    entry_index: usize,
    ifp_state: State<'_, IfpState>,
    img_state: State<'_, ImgState>,
) -> Result<IfpStateDto, String> {
    let (origin, bytes) = {
        let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = img_guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?;
        let entry = img
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?;
        let bytes = img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?;
        let img_path = img.img_path.display().to_string();
        let img_name = img
            .img_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| img_path.clone());
        (
            ImgOriginDto {
                img_path,
                img_name,
                entry_name: entry.name.clone(),
            },
            bytes,
        )
    };

    let archive = IfpArchive::from_bytes(&bytes)?;
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    guard.archive = Some(archive);
    guard.file_path = None;
    guard.img_origin = Some(origin);
    guard.dirty = false;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao construir estado IFP.".into())
}

#[tauri::command]
pub fn ifp_save(
    ifp_state: State<'_, IfpState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<IfpStateDto, String> {
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let (bytes, anim_count, ver_str) = {
        let arc = guard
            .archive
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
        (arc.to_bytes(), arc.animations.len(), format!("{:?}", arc.version))
    };
    let gta_root = current_gta_root(&cat_state);

    if let Some(ref origin) = guard.img_origin {
        let mut img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let matches_open = img_guard
            .as_ref()
            .map(|i| i.img_path.display().to_string() == origin.img_path)
            .unwrap_or(false);

        if matches_open {
            if let Some(img) = img_guard.as_mut() {
                before_write_img_entry(gta_root.as_deref(), img, &origin.entry_name)?;
                if let Some(idx) = img
                    .entries
                    .iter()
                    .position(|e| e.name.eq_ignore_ascii_case(&origin.entry_name))
                {
                    img.replace_entry(idx, &bytes).map_err(|e| e.to_string())?;
                } else {
                    img.add_entry(&origin.entry_name, &bytes)
                        .map_err(|e| e.to_string())?;
                }
            }
        } else {
            let mut img = ImgArchive::open(Path::new(&origin.img_path))
                .map_err(|e| e.to_string())?;
            before_write_img_entry(gta_root.as_deref(), &img, &origin.entry_name)?;
            if let Some(idx) = img
                .entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(&origin.entry_name))
            {
                img.replace_entry(idx, &bytes).map_err(|e| e.to_string())?;
            } else {
                img.add_entry(&origin.entry_name, &bytes)
                    .map_err(|e| e.to_string())?;
            }
        }
        record_change(
            gta_root.as_deref(),
            "ifp",
            "Salvar IFP no IMG",
            format!("Salvo {} em {}", origin.entry_name, origin.img_name),
            Some(format!("{anim_count} animação(ões) · {ver_str}")),
            false,
            vec![make_img_entry_target(
                Path::new(&origin.img_path),
                &origin.entry_name,
            )],
        );
        guard.dirty = false;
    } else if let Some(ref p) = guard.file_path {
        before_write_file(gta_root.as_deref(), p)?;
        std::fs::write(p, &bytes).map_err(|e| format!("Falha ao salvar IFP: {e}"))?;
        let fname = p
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| p.display().to_string());
        record_change(
            gta_root.as_deref(),
            "ifp",
            "Salvar IFP",
            format!("Salvo {fname}"),
            Some(format!("{anim_count} animação(ões) · {ver_str}")),
            false,
            vec![make_file_target(p)],
        );
        guard.dirty = false;
    } else {
        return Err("Use Salvar Como para escolher o destino do IFP.".into());
    }

    build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".into())
}

#[tauri::command]
pub fn ifp_save_as(
    path: String,
    ifp_state: State<'_, IfpState>,
    cat_state: State<'_, CatalogState>,
) -> Result<IfpStateDto, String> {
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let (bytes, anim_count, ver_str) = {
        let arc = guard
            .archive
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
        (arc.to_bytes(), arc.animations.len(), format!("{:?}", arc.version))
    };
    let p = PathBuf::from(&path);
    before_write_file(current_gta_root(&cat_state).as_deref(), &p)?;
    std::fs::write(&p, &bytes).map_err(|e| format!("Falha ao salvar IFP: {e}"))?;
    let fname = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "ifp",
        "Salvar IFP Como",
        format!("Salvo {fname}"),
        Some(format!("{anim_count} animação(ões) · {ver_str}")),
        false,
        vec![make_file_target(&p)],
    );
    guard.file_path = Some(p);
    guard.img_origin = None;
    guard.dirty = false;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".into())
}

#[tauri::command]
pub fn ifp_get_animation(
    anim_index: usize,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpAnimation, String> {
    let guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_ref()
        .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
    arc.animations
        .get(anim_index)
        .cloned()
        .ok_or_else(|| format!("Animação #{anim_index} inválida."))
}

#[tauri::command]
pub fn ifp_rename_animation(
    anim_index: usize,
    new_name: String,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpStateDto, String> {
    let clean = new_name.trim();
    if clean.is_empty() || clean.len() > 23 {
        return Err("Nome da animação deve ter entre 1 e 23 caracteres.".into());
    }
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_mut()
        .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
    let anim = arc
        .animations
        .get_mut(anim_index)
        .ok_or_else(|| format!("Animação #{anim_index} inválida."))?;
    anim.name = clean.to_string();
    guard.dirty = true;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".into())
}

#[tauri::command]
pub fn ifp_duplicate_animation(
    anim_index: usize,
    new_name: String,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpStateDto, String> {
    let clean = new_name.trim();
    if clean.is_empty() || clean.len() > 23 {
        return Err("Nome da animação deve ter entre 1 e 23 caracteres.".into());
    }
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_mut()
        .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
    let mut copy = arc
        .animations
        .get(anim_index)
        .cloned()
        .ok_or_else(|| format!("Animação #{anim_index} inválida."))?;
    copy.name = clean.to_string();
    arc.animations.insert(anim_index + 1, copy);
    guard.dirty = true;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".into())
}

#[tauri::command]
pub fn ifp_delete_animation(
    anim_index: usize,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpStateDto, String> {
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_mut()
        .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
    if anim_index >= arc.animations.len() {
        return Err(format!("Animação #{anim_index} inválida."));
    }
    arc.animations.remove(anim_index);
    guard.dirty = true;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".into())
}

#[tauri::command]
pub fn ifp_remove_trans_keys(
    anim_index: usize,
    ifp_state: State<'_, IfpState>,
) -> Result<(IfpStateDto, usize), String> {
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_mut()
        .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
    let count = arc.remove_translation_keys(anim_index)?;
    if count > 0 {
        guard.dirty = true;
    }
    let dto = build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".to_string())?;
    Ok((dto, count))
}

#[tauri::command]
pub fn ifp_merge_file(
    path: String,
    replace_existing: bool,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpMergeResultDto, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Falha ao ler IFP de origem: {e}"))?;
    let incoming = IfpArchive::from_bytes(&bytes)?;
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_mut()
        .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
    let (added, replaced) = arc.merge_from(&incoming, replace_existing);
    if added > 0 || replaced > 0 {
        guard.dirty = true;
    }
    let state = build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".to_string())?;
    Ok(IfpMergeResultDto {
        state,
        added,
        replaced,
    })
}

#[tauri::command]
pub fn ifp_convert_version(
    version: IfpVersion,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpStateDto, String> {
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_mut()
        .ok_or_else(|| "Nenhum arquivo IFP aberto.".to_string())?;
    arc.version = version;
    guard.dirty = true;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao atualizar estado IFP.".into())
}

/// Equip a weapon `.dff` from disk onto the pedestrian's right hand bone (`Arm Weapon`).
#[tauri::command]
pub fn ifp_load_weapon_file(
    path: String,
    ifp_state: State<'_, IfpState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<WeaponSceneDto, String> {
    let p = Path::new(&path);
    let bytes = std::fs::read(p).map_err(|e| format!("Falha ao ler DFF da arma: {e}"))?;
    let clump = parse_dff(&bytes).map_err(|e| e.to_string())?;
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut tex_cache = HashMap::new();
    // 1. Check matching <stem>.txd in the same folder
    if let Some(dir) = p.parent() {
        let same_txd = dir.join(format!("{stem}.txd"));
        if same_txd.exists() {
            if let Ok(tb) = std::fs::read(&same_txd) {
                if let Ok(doc) = TexDictionary::from_bytes(&tb, TxdReadOptions::default()) {
                    load_weapon_textures_from_txd(&mut tex_cache, &doc, &format!("Disco:{stem}.txd"));
                }
            }
        }
    }
    // 2. Check open IMG for weapon TXD (via catalog or stem)
    if let Ok(img_guard) = img_state.inner.lock() {
        if let Some(img) = img_guard.as_ref() {
            let mut candidates = vec![stem.to_ascii_lowercase()];
            if let Ok(cat) = cat_state.inner.lock() {
                if let Some(m) = cat
                    .models
                    .iter()
                    .find(|m| m.model_name.eq_ignore_ascii_case(&stem))
                {
                    candidates.insert(0, m.txd_name.to_ascii_lowercase());
                }
            }
            for cand in candidates {
                let target = format!("{cand}.txd");
                if let Some(idx) = img
                    .entries
                    .iter()
                    .position(|e| e.name.to_ascii_lowercase() == target)
                {
                    if let Ok(tb) = img.read_entry_bytes(idx) {
                        if let Ok(doc) = TexDictionary::from_bytes(&tb, TxdReadOptions::default()) {
                            load_weapon_textures_from_txd(
                                &mut tex_cache,
                                &doc,
                                &format!("IMG:{target}"),
                            );
                        }
                    }
                }
            }
        }
    }

    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    guard.weapon_name = Some(name);
    guard.weapon_clump = Some(clump);
    guard.weapon_textures = tex_cache;
    build_weapon_dto(&guard).ok_or_else(|| "Falha ao carregar arma.".into())
}

/// Equip a weapon `.dff` directly from the open `.img` archive (e.g. `ak47.dff`, `m4.dff`, `colt45.dff`).
#[tauri::command]
pub fn ifp_load_weapon_from_img(
    entry_index: usize,
    ifp_state: State<'_, IfpState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<WeaponSceneDto, String> {
    let (name, bytes, tex_cache) = {
        let img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = img_guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?;
        let entry = img
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?;
        let name = entry.name.clone();
        let bytes = img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?;
        let stem = Path::new(&name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        let mut cache = HashMap::new();
        let mut candidates = vec![stem.to_ascii_lowercase()];
        if let Ok(cat) = cat_state.inner.lock() {
            if let Some(m) = cat
                .models
                .iter()
                .find(|m| m.model_name.eq_ignore_ascii_case(&stem))
            {
                candidates.insert(0, m.txd_name.to_ascii_lowercase());
            }
        }
        for cand in candidates {
            let target = format!("{cand}.txd");
            if let Some(idx) = img
                .entries
                .iter()
                .position(|e| e.name.to_ascii_lowercase() == target)
            {
                if let Ok(tb) = img.read_entry_bytes(idx) {
                    if let Ok(doc) = TexDictionary::from_bytes(&tb, TxdReadOptions::default()) {
                        load_weapon_textures_from_txd(&mut cache, &doc, &format!("IMG:{target}"));
                    }
                }
            }
        }
        (name, bytes, cache)
    };

    let clump = parse_dff(&bytes).map_err(|e| e.to_string())?;
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    guard.weapon_name = Some(name);
    guard.weapon_clump = Some(clump);
    guard.weapon_textures = tex_cache;
    build_weapon_dto(&guard).ok_or_else(|| "Falha ao carregar arma.".into())
}

#[tauri::command]
pub fn ifp_open_from_img_path(
    img_path: String,
    entry_name: String,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpStateDto, String> {
    let p = Path::new(&img_path);
    let img = ImgArchive::open(p).map_err(|e| e.to_string())?;
    let idx = img
        .entries
        .iter()
        .position(|e| e.name.eq_ignore_ascii_case(&entry_name))
        .ok_or_else(|| format!("'{entry_name}' não encontrado em {img_path}."))?;
    let real_name = img.entries[idx].name.clone();
    let bytes = img.read_entry_bytes(idx).map_err(|e| e.to_string())?;
    let archive = IfpArchive::from_bytes(&bytes)?;
    let img_name = p
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| img_path.clone());

    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    guard.archive = Some(archive);
    guard.file_path = None;
    guard.img_origin = Some(ImgOriginDto {
        img_path,
        img_name,
        entry_name: real_name,
    });
    guard.dirty = false;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao construir estado IFP.".into())
}

#[tauri::command]
pub fn ifp_load_weapon_by_model(
    model_name: String,
    txd_name: String,
    ifp_state: State<'_, IfpState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<WeaponSceneDto, String> {
    let dff_target = format!("{}.dff", model_name.trim().to_ascii_lowercase());
    let txd_target = format!("{}.txd", txd_name.trim().to_ascii_lowercase());

    let img_paths = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.img_paths.clone()
    };

    let mut dff_found: Option<(String, Vec<u8>)> = None;
    let mut tex_cache = HashMap::new();

    // Helper closure to inspect an archive for the weapon DFF & TXD; returns true when both are found
    let mut scan_arc = |arc: &ImgArchive| -> bool {
        if dff_found.is_none() {
            if let Some(idx) = arc
                .entries
                .iter()
                .position(|e| e.name.to_ascii_lowercase() == dff_target)
            {
                if let Ok(b) = arc.read_entry_bytes(idx) {
                    dff_found = Some((arc.entries[idx].name.clone(), b));
                }
            }
        }
        if tex_cache.is_empty() {
            if let Some(idx) = arc
                .entries
                .iter()
                .position(|e| e.name.to_ascii_lowercase() == txd_target)
            {
                if let Ok(tb) = arc.read_entry_bytes(idx) {
                    if let Ok(doc) = TexDictionary::from_bytes(&tb, TxdReadOptions::default()) {
                        load_weapon_textures_from_txd(
                            &mut tex_cache,
                            &doc,
                            &format!("IMG:{txd_target}"),
                        );
                    }
                }
            }
        }
        dff_found.is_some() && !tex_cache.is_empty()
    };

    let mut both_found = false;
    if let Ok(img_guard) = img_state.inner.lock() {
        if let Some(img) = img_guard.as_ref() {
            both_found = scan_arc(img);
        }
    }
    if !both_found {
        for p in &img_paths {
            if let Ok(arc) = ImgArchive::open(Path::new(p)) {
                if scan_arc(&arc) {
                    break;
                }
            }
        }
    }

    let (real_name, bytes) = dff_found.ok_or_else(|| {
        format!("Arma '{dff_target}' não encontrada nos arquivos IMG da pasta do GTA.")
    })?;
    let clump = parse_dff(&bytes).map_err(|e| e.to_string())?;

    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    guard.weapon_name = Some(real_name);
    guard.weapon_clump = Some(clump);
    guard.weapon_textures = tex_cache;
    build_weapon_dto(&guard).ok_or_else(|| "Falha ao carregar arma.".into())
}

#[tauri::command]
pub fn ifp_clear_weapon(ifp_state: State<'_, IfpState>) -> Result<(), String> {
    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    guard.weapon_name = None;
    guard.weapon_clump = None;
    guard.weapon_textures.clear();
    Ok(())
}

#[tauri::command]
pub fn ifp_get_weapon_texture_rgba(
    name: String,
    ifp_state: State<'_, IfpState>,
) -> Result<Response, String> {
    let guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let tex = guard
        .weapon_textures
        .get(&name.to_ascii_lowercase())
        .ok_or_else(|| format!("Textura de arma '{name}' não encontrada."))?;
    let mut buf = Vec::with_capacity(9 + tex.rgba.len());
    buf.extend_from_slice(&tex.width.to_le_bytes());
    buf.extend_from_slice(&tex.height.to_le_bytes());
    buf.push(u8::from(tex.has_alpha));
    buf.extend_from_slice(&tex.rgba);
    Ok(Response::new(buf))
}

static DIRECTOR_IFP_CACHE: std::sync::OnceLock<Mutex<HashMap<String, IfpArchive>>> =
    std::sync::OnceLock::new();

fn load_cached_ifp(
    file_path: Option<&str>,
    img_path: Option<&str>,
    entry_name: Option<&str>,
) -> Result<IfpArchive, String> {
    let key = if let Some(fp) = file_path.filter(|s| !s.trim().is_empty()) {
        format!("file::{}", fp.to_ascii_lowercase())
    } else if let (Some(ip), Some(en)) = (
        img_path.filter(|s| !s.trim().is_empty()),
        entry_name.filter(|s| !s.trim().is_empty()),
    ) {
        format!("img::{}::{}", ip.to_ascii_lowercase(), en.to_ascii_lowercase())
    } else {
        return Err("Informe file_path ou (img_path + entry_name) para ler IFP.".into());
    };

    let cache = DIRECTOR_IFP_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return Ok(hit.clone());
        }
    }

    let bytes = if let Some(fp) = file_path.filter(|s| !s.trim().is_empty()) {
        std::fs::read(fp).map_err(|e| format!("Falha ao ler IFP '{fp}': {e}"))?
    } else {
        let ip = img_path.unwrap_or("");
        let en = entry_name.unwrap_or("");
        let arc = ImgArchive::open(Path::new(ip))
            .map_err(|e| format!("Falha ao abrir IMG '{ip}': {e}"))?;
        let idx = arc
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(en))
            .ok_or_else(|| format!("Entrada IFP '{en}' não encontrada em '{ip}'."))?;
        arc.read_entry_bytes(idx).map_err(|e| e.to_string())?
    };

    let parsed = IfpArchive::from_bytes(&bytes)?;
    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 24 {
            guard.clear();
        }
        guard.insert(key, parsed.clone());
    }
    Ok(parsed)
}

/// Stateless IFP animation list reader for Modo Diretor (does not mutate IfpStudioView's session).
#[tauri::command]
pub fn ifp_peek_animations(
    file_path: Option<String>,
    img_path: Option<String>,
    entry_name: Option<String>,
) -> Result<Vec<IfpAnimSummaryDto>, String> {
    let arc = load_cached_ifp(file_path.as_deref(), img_path.as_deref(), entry_name.as_deref())?;
    Ok(arc
        .animations
        .iter()
        .enumerate()
        .map(|(index, a)| IfpAnimSummaryDto {
            index,
            name: a.name.clone(),
            track_count: a.tracks.len(),
            keyframe_count: a.total_keyframes(),
            duration: a.duration(),
            has_translation: a.has_translation(),
        })
        .collect())
}

/// Stateless IFP full keyframe reader for Modo Diretor (multi-actor simultaneous playback).
#[tauri::command]
pub fn ifp_read_animation(
    file_path: Option<String>,
    img_path: Option<String>,
    entry_name: Option<String>,
    anim_name: String,
) -> Result<IfpAnimation, String> {
    let arc = load_cached_ifp(file_path.as_deref(), img_path.as_deref(), entry_name.as_deref())?;
    arc.animations
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&anim_name))
        .cloned()
        .ok_or_else(|| format!("Animação '{anim_name}' não encontrada no IFP."))
}

/// Save binary export (PNG screenshot / MP4 / WebM video) from Modo Diretor to disk (supports chunked append for long videos).
#[tauri::command]
pub fn director_write_bytes(path: String, bytes: Vec<u8>, append: Option<bool>) -> Result<(), String> {
    use std::io::Write;
    let p = std::path::Path::new(&path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    if append.unwrap_or(false) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| format!("Falha ao anexar em '{path}': {e}"))?;
        file.write_all(&bytes)
            .map_err(|e| format!("Falha ao gravar chunk em '{path}': {e}"))
    } else {
        std::fs::write(&path, &bytes).map_err(|e| format!("Falha ao salvar '{path}': {e}"))
    }
}

/// The FFmpeg process of the frame-exact recording in progress (one at a time).
static FRAME_ENCODER: std::sync::Mutex<Option<(std::process::Child, String)>> = std::sync::Mutex::new(None);

/// Start a frame-exact Modo Diretor recording: FFmpeg reads JPEG frames on stdin at `fps` and
/// writes `output_path` (`.mp4` H.264 yuv420p + faststart, or `.webm` VP9). Any previous unfinished
/// encoder is killed.
#[tauri::command]
pub fn director_frames_begin(output_path: String, fps: u32) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut guard = FRAME_ENCODER.lock().map_err(|_| "encoder lock poisoned".to_string())?;
    if let Some((mut old, _)) = guard.take() {
        let _ = old.kill();
        let _ = old.wait();
    }
    if let Some(parent) = std::path::Path::new(&output_path).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let fps_s = fps.clamp(1, 120).to_string();
    let webm = output_path.trim().to_ascii_lowercase().ends_with(".webm");
    let mut args: Vec<&str> = vec![
        "-y", "-v", "error", "-f", "image2pipe", "-c:v", "mjpeg", "-framerate", &fps_s, "-i", "-",
        "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-r", &fps_s,
    ];
    if webm {
        args.extend(["-c:v", "libvpx-vp9", "-b:v", "0", "-crf", "30", "-pix_fmt", "yuv420p"]);
    } else {
        args.extend(["-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p", "-movflags", "+faststart"]);
    }
    args.push(&output_path);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(&args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let child = cmd.spawn().map_err(|e| format!("FFmpeg indisponível para gravar quadro a quadro: {e}"))?;
    *guard = Some((child, output_path));
    Ok(())
}

/// Append one encoded JPEG frame (raw IPC body) to the frame-exact recording.
#[tauri::command]
pub fn director_frames_push(request: tauri::ipc::Request<'_>) -> Result<(), String> {
    use std::io::Write;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("director_frames_push espera o quadro JPEG como corpo binário.".into());
    };
    let mut guard = FRAME_ENCODER.lock().map_err(|_| "encoder lock poisoned".to_string())?;
    let (child, _) = guard.as_mut().ok_or("Nenhuma gravação quadro a quadro em andamento.")?;
    let stdin = child.stdin.as_mut().ok_or("FFmpeg sem stdin.")?;
    stdin
        .write_all(bytes)
        .map_err(|e| format!("FFmpeg parou de aceitar quadros: {e}"))
}

/// Finish (or with `cancel`, abort) the frame-exact recording and return the written file.
#[tauri::command]
pub fn director_frames_end(cancel: Option<bool>) -> Result<serde_json::Value, String> {
    use std::io::Read;
    let mut guard = FRAME_ENCODER.lock().map_err(|_| "encoder lock poisoned".to_string())?;
    let (mut child, path) = guard.take().ok_or("Nenhuma gravação quadro a quadro em andamento.")?;
    if cancel.unwrap_or(false) {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(&path);
        return Ok(serde_json::json!({ "cancelled": true }));
    }
    drop(child.stdin.take()); // EOF: FFmpeg flushes and writes the trailer
    let mut stderr = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut stderr);
    }
    let status = child.wait().map_err(|e| format!("FFmpeg: {e}"))?;
    if !status.success() {
        return Err(format!("FFmpeg falhou ao finalizar '{path}': {}", stderr.trim()));
    }
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let format = if path.to_ascii_lowercase().ends_with(".webm") { "webm" } else { "mp4" };
    Ok(serde_json::json!({
        "output_path": path,
        "format": format,
        "method": "frame_exact_ffmpeg",
        "file_size_bytes": size
    }))
}

/// Finalize a recorded Modo Diretor video into `.mp4` (H.264 default, faststart + exact duration) or `.webm`.
/// Uses native MP4 remux (`-c copy`) when WebView2 recorded MP4 natively, or fast H.264 transcoding via FFmpeg when recorded as WebM.
#[tauri::command]
pub fn director_finalize_video(
    temp_path: String,
    final_path: String,
    source_mime: String,
) -> Result<serde_json::Value, String> {
    use std::path::Path;
    use std::process::Command;

    let tmp = Path::new(&temp_path);
    if !tmp.is_file() {
        return Err(format!("Arquivo temporário de gravação não encontrado: '{temp_path}'."));
    }

    let final_p = Path::new(&final_path);
    if let Some(parent) = final_p.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }

    let want_webm = final_path.trim().to_ascii_lowercase().ends_with(".webm");
    let src_is_mp4 = source_mime.trim().to_ascii_lowercase().starts_with("video/mp4");

    let run_ffmpeg = |args: &[&str]| -> Result<(), String> {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(args);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = cmd.output().map_err(|e| format!("FFmpeg indisponível: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr);
            Err(format!("FFmpeg retornou erro: {}", stderr.trim()))
        }
    };

    let move_raw = || -> Result<(), String> {
        if final_p.exists() {
            let _ = std::fs::remove_file(final_p);
        }
        std::fs::rename(tmp, final_p).or_else(|_| {
            std::fs::copy(tmp, final_p)
                .map_err(|e| format!("Falha ao mover vídeo para '{final_path}': {e}"))?;
            let _ = std::fs::remove_file(tmp);
            Ok(())
        })
    };

    let method;
    if !want_webm {
        // Target is MP4 (default!)
        if src_is_mp4 {
            // Fast lossless remux to guarantee moov faststart + exact duration header
            if run_ffmpeg(&[
                "-y",
                "-v",
                "error",
                "-i",
                &temp_path,
                "-c",
                "copy",
                "-movflags",
                "+faststart",
                &final_path,
            ])
            .is_ok()
            {
                let _ = std::fs::remove_file(tmp);
                method = "native_mp4_faststart";
            } else {
                move_raw()?;
                method = "native_mp4_raw";
            }
        } else {
            // WebView2 recorded WebM -> transcode cleanly to universal H.264 MP4 (yuv420p + faststart)
            match run_ffmpeg(&[
                "-y",
                "-v",
                "error",
                "-i",
                &temp_path,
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
                "-movflags",
                "+faststart",
                &final_path,
            ]) {
                Ok(()) => {
                    let _ = std::fs::remove_file(tmp);
                    method = "ffmpeg_h264_mp4";
                }
                Err(e) => {
                    let _ = std::fs::remove_file(tmp);
                    return Err(format!(
                        "Não foi possível converter a gravação WebM para .mp4 ({e}). Instale o FFmpeg no PATH ou salve como .webm."
                    ));
                }
            }
        }
    } else {
        // Target is WebM
        if !src_is_mp4 {
            if run_ffmpeg(&["-y", "-v", "error", "-i", &temp_path, "-c", "copy", &final_path])
                .is_ok()
            {
                let _ = std::fs::remove_file(tmp);
                method = "native_webm_remux";
            } else {
                move_raw()?;
                method = "native_webm_raw";
            }
        } else {
            match run_ffmpeg(&[
                "-y",
                "-v",
                "error",
                "-i",
                &temp_path,
                "-c:v",
                "libvpx-vp9",
                "-b:v",
                "0",
                "-crf",
                "24",
                &final_path,
            ]) {
                Ok(()) => {
                    let _ = std::fs::remove_file(tmp);
                    method = "ffmpeg_vp9_webm";
                }
                Err(e) => {
                    let _ = std::fs::remove_file(tmp);
                    return Err(format!(
                        "Não foi possível converter para .webm ({e}). Salve em .mp4 (padrão) ou instale o FFmpeg."
                    ));
                }
            }
        }
    }

    let size = std::fs::metadata(final_p).map(|m| m.len()).unwrap_or(0);
    Ok(serde_json::json!({
        "output_path": final_path,
        "format": if want_webm { "webm" } else { "mp4" },
        "method": method,
        "source_mime": source_mime,
        "file_size_bytes": size,
    }))
}

/// Read JSON scene project (`.gtascene.json`) from disk in Modo Diretor.
#[tauri::command]
pub fn director_read_text(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Falha ao ler '{path}': {e}"))
}

/// Export an animation from the currently open IFP to `.bvh` (Blender/Mixamo) or `.json`.
#[tauri::command]
pub fn ifp_export_anim(
    anim_index: usize,
    format: String,
    dest_path: String,
    fps: Option<f32>,
    ifp_state: State<'_, IfpState>,
) -> Result<String, String> {
    let guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    let arc = guard
        .archive
        .as_ref()
        .ok_or_else(|| "Nenhum arquivo .ifp aberto.".to_string())?;
    let anim = arc
        .animations
        .get(anim_index)
        .ok_or_else(|| format!("Animação #{anim_index} inválida."))?;

    let text = match format.to_ascii_lowercase().as_str() {
        "bvh" => export_ifp_anim_to_bvh(anim, fps.unwrap_or(30.0)),
        "json" => serde_json::to_string_pretty(anim)
            .map_err(|e| format!("Falha ao serializar JSON: {e}"))?,
        other => return Err(format!("Formato de exportação não suportado: '{other}'. Use 'bvh' ou 'json'.")),
    };

    std::fs::write(&dest_path, text.as_bytes())
        .map_err(|e| format!("Falha ao gravar '{dest_path}': {e}"))?;
    Ok(format!(
        "Animação '{}' exportada em {} ({} ossos) para {dest_path}",
        anim.name,
        format.to_ascii_uppercase(),
        anim.tracks.len()
    ))
}

/// Import a `.bvh` (Blender/Mixamo) or `.json` animation into the open IFP (or create a new ANP3 IFP).
#[tauri::command]
pub fn ifp_import_anim(
    source_path: String,
    anim_name: Option<String>,
    create_new_ifp: bool,
    ifp_state: State<'_, IfpState>,
) -> Result<IfpStateDto, String> {
    let p = PathBuf::from(&source_path);
    let raw = std::fs::read_to_string(&p)
        .map_err(|e| format!("Falha ao ler arquivo de animação '{}': {e}", p.display()))?;
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported_anim")
        .to_string();
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let imported: Vec<IfpAnimation> = if ext == "json" || raw.trim_start().starts_with('{') {
        if let Ok(single) = serde_json::from_str::<IfpAnimation>(&raw) {
            vec![single]
        } else if let Ok(archive) = serde_json::from_str::<IfpArchive>(&raw) {
            if archive.animations.is_empty() {
                return Err("Arquivo JSON de IFP não contém animações.".into());
            }
            archive.animations
        } else {
            return Err("JSON inválido: esperado IfpAnimation ou IfpArchive.".into());
        }
    } else {
        let desired_name = anim_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| stem.clone());
        vec![import_bvh_to_ifp_anim(&raw, &desired_name)?]
    };

    let mut guard = ifp_state.inner.lock().map_err(|e| e.to_string())?;
    if create_new_ifp || guard.archive.is_none() {
        guard.archive = Some(IfpArchive {
            version: IfpVersion::Anp3,
            internal_name: stem.chars().take(23).collect(),
            animations: Vec::new(),
        });
        guard.file_path = None;
        guard.img_origin = None;
    }

    if let Some(ref mut arc) = guard.archive {
        for anim in imported {
            if let Some(existing) = arc
                .animations
                .iter_mut()
                .find(|a| a.name.eq_ignore_ascii_case(&anim.name))
            {
                *existing = anim;
            } else {
                arc.animations.push(anim);
            }
        }
    }
    guard.dirty = true;
    build_ifp_dto(&guard).ok_or_else(|| "Falha ao construir estado IFP.".into())
}
