use crate::commands::backup_commands::{before_write_file, before_write_img_entry};
use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{
    current_gta_root, make_file_target, make_img_entry_target, record_change,
};
use crate::commands::img_commands::ImgState;
use gta_formats::{
    classify_region, ensure_backup_file, parse_col_archive, parse_ipl_instances, update_binary_ipl,
    update_ide_entry, update_text_ipl, ColModel, GameCatalog, ImgArchive, MapInstance,
    MapIplSource, TimecycData,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapIdeFileEntry {
    pub rel_path: String,
    pub abs_path: String,
    pub region: String,
    pub macro_zone: String,
    pub model_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapFilesCatalogDto {
    pub root_dir: Option<String>,
    pub ipl_sources: Vec<MapIplSource>,
    pub ide_files: Vec<MapIdeFileEntry>,
}

fn canonicalize_region(stem: &str, canonical_by_lower: &HashMap<String, String>) -> String {
    let low = stem.to_ascii_lowercase();
    let base = low.split("_stream").next().unwrap_or(&low).trim_end_matches('_');
    if let Some(c) = canonical_by_lower.get(base) {
        return c.clone();
    }
    if let Some(c) = canonical_by_lower.get(&low) {
        return c.clone();
    }
    stem.split("_stream").next().unwrap_or(stem).to_string()
}

fn normalize_path_str(p: &str) -> String {
    let raw = std::fs::canonicalize(Path::new(p))
        .map(|c| c.to_string_lossy().into_owned())
        .unwrap_or_else(|_| p.to_string())
        .replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let mut out = String::with_capacity(trimmed.len());
    let mut prev_slash = false;
    for ch in trimmed.chars() {
        if ch == '/' {
            if !prev_slash {
                out.push('/');
            }
            prev_slash = true;
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_slash = false;
        }
    }
    out
}

fn normalized_ipl_source_dedup_key(src: &MapIplSource) -> String {
    if let Some(ref f) = src.file_path {
        format!("file::{}", normalize_path_str(f))
    } else if let (Some(ref img), Some(ref entry)) = (&src.img_path, &src.entry_name) {
        format!("img::{}::{}", normalize_path_str(img), entry.to_ascii_lowercase())
    } else {
        src.key.replace('\\', "/").to_ascii_lowercase()
    }
}

/// List all `.ipl` (disk text/binary + IMG `*_stream*.ipl`) and `.ide` files in the global GTA folder.
#[tauri::command]
pub fn map_list_files(cat_state: State<'_, CatalogState>) -> Result<MapFilesCatalogDto, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat.root_dir.as_deref().map(Path::new);

    let mut canonical_by_lower: HashMap<String, String> = HashMap::new();
    let mut ide_counts: HashMap<String, usize> = HashMap::new();
    for m in &cat.models {
        canonical_by_lower
            .entry(m.region.to_ascii_lowercase())
            .or_insert_with(|| m.region.clone());
        *ide_counts.entry(m.source_ide.clone()).or_insert(0) += 1;
    }

    // 1. Collect unique IDE files from catalog models
    let mut ide_files: Vec<MapIdeFileEntry> = ide_counts
        .into_iter()
        .map(|(rel_path, model_count)| {
            let (region, macro_zone) = classify_region(&rel_path);
            let abs_path = root
                .map(|r| r.join(&rel_path).display().to_string())
                .unwrap_or_else(|| rel_path.clone());
            MapIdeFileEntry {
                rel_path,
                abs_path,
                region,
                macro_zone,
                model_count,
            }
        })
        .collect();
    ide_files.sort_by(|a, b| {
        a.macro_zone
            .cmp(&b.macro_zone)
            .then_with(|| a.rel_path.to_ascii_lowercase().cmp(&b.rel_path.to_ascii_lowercase()))
    });

    // 2. Collect text/disk IPLs listed in gta.dat
    let mut ipl_sources = Vec::new();
    let mut seen_keys = HashSet::new();

    for p_str in &cat.ipl_paths {
        let p = Path::new(p_str);
        let rel = root
            .and_then(|r| p.strip_prefix(r).ok())
            .unwrap_or(p)
            .display()
            .to_string()
            .replace('\\', "/");
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let region = canonicalize_region(&stem, &canonical_by_lower);
        let (_, macro_zone) = classify_region(&rel);
        let is_binary = std::fs::read(p)
            .map(|b| b.starts_with(b"bnry"))
            .unwrap_or(false);
        let dedup_key = format!("file::{}", normalize_path_str(p_str));
        let key = format!("FILE::{p_str}");
        if seen_keys.insert(dedup_key) {
            ipl_sources.push(MapIplSource {
                key,
                label: rel,
                region,
                macro_zone,
                is_binary,
                file_path: Some(p_str.clone()),
                img_path: None,
                entry_name: None,
            });
        }
    }

    // 3. Collect binary stream IPLs inside discovered IMG archives (e.g. `lan_stream0.ipl`)
    let mut seen_img_archives = HashSet::new();
    for img_path in &cat.img_paths {
        let img_norm = normalize_path_str(img_path);
        if !seen_img_archives.insert(img_norm.clone()) {
            continue;
        }
        let Ok(arc) = ImgArchive::open(Path::new(img_path)) else {
            continue;
        };
        let img_name = Path::new(img_path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| img_path.clone());
        for e in &arc.entries {
            if !e.name.to_ascii_lowercase().ends_with(".ipl") {
                continue;
            }
            let stem = Path::new(&e.name)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let region = canonicalize_region(&stem, &canonical_by_lower);
            let (_, macro_zone) = classify_region(&region);
            let dedup_key = format!("img::{img_norm}::{}", e.name.to_ascii_lowercase());
            let key = format!("IMG::{img_path}::{}", e.name);
            if seen_keys.insert(dedup_key) {
                ipl_sources.push(MapIplSource {
                    key,
                    label: format!("{img_name} → {}", e.name),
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

    ipl_sources.sort_by(|a, b| {
        a.macro_zone
            .cmp(&b.macro_zone)
            .then_with(|| a.region.to_ascii_lowercase().cmp(&b.region.to_ascii_lowercase()))
            .then_with(|| a.is_binary.cmp(&b.is_binary))
            .then_with(|| a.label.to_ascii_lowercase().cmp(&b.label.to_ascii_lowercase()))
    });

    Ok(MapFilesCatalogDto {
        root_dir: cat.root_dir.clone(),
        ipl_sources,
        ide_files,
    })
}

/// Load one or more selected `.ipl` files (text disk files and/or binary stream IPLs from IMG)
/// and enrich every `inst` with TXD, IDE path, DrawDistance, Flags, and TOBJ hours from the global catalog.
#[tauri::command]
pub fn map_load_ipls(
    sources: Vec<MapIplSource>,
    cat_state: State<'_, CatalogState>,
) -> Result<Vec<MapInstance>, String> {
    let (mut id_to_name, model_by_id, gta_root) = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        let id_map = cat.id_to_name_map();
        let by_id: HashMap<u32, _> = cat.models.iter().map(|m| (m.id, m.clone())).collect();
        (id_map, by_id, cat.root_dir.clone())
    };
    // A ModLoader `.ipl` usually places objects defined only in ModLoader `.ide` files; resolve
    // those ids too (the catalog's own definitions win when both exist).
    let touches_modloader = sources.iter().any(|s| {
        s.file_path
            .as_deref()
            .is_some_and(|p| p.replace('\\', "/").to_ascii_lowercase().contains("/modloader/"))
    });
    let ml_ids = match (&gta_root, touches_modloader) {
        (Some(root), true) => crate::commands::modloader_browse_commands::modloader_ide_ids(root),
        _ => HashMap::new(),
    };
    for (id, (model, _)) in &ml_ids {
        id_to_name.entry(*id).or_insert_with(|| model.clone());
    }

    let mut all_instances = Vec::new();
    let mut uid_counter = 0u64;
    let mut open_imgs: HashMap<String, ImgArchive> = HashMap::new();
    let mut seen_sources = HashSet::new();

    for src in &sources {
        if !seen_sources.insert(normalized_ipl_source_dedup_key(src)) {
            continue;
        }
        let bytes = if let Some(ref file_path) = src.file_path {
            std::fs::read(file_path)
                .map_err(|e| format!("Falha ao ler IPL {}: {e}", file_path))?
        } else if let (Some(ref img_path), Some(ref entry_name)) = (&src.img_path, &src.entry_name)
        {
            if !open_imgs.contains_key(img_path) {
                let arc = ImgArchive::open(Path::new(img_path)).map_err(|e| e.to_string())?;
                open_imgs.insert(img_path.clone(), arc);
            }
            let arc = open_imgs.get(img_path).unwrap();
            let idx = arc
                .entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(entry_name))
                .ok_or_else(|| format!("'{entry_name}' não encontrado em {img_path}."))?;
            arc.read_entry_bytes(idx).map_err(|e| e.to_string())?
        } else {
            continue;
        };

        let (mut parsed, _) =
            parse_ipl_instances(&bytes, &src.key, &id_to_name, &mut uid_counter)?;
        for inst in &mut parsed {
            if let Some(meta) = model_by_id.get(&inst.id) {
                if inst.model_name.starts_with("model_") || inst.model_name.is_empty() {
                    inst.model_name = meta.model_name.clone();
                }
                inst.txd_name = meta.txd_name.clone();
                inst.source_ide = Some(meta.source_ide.clone());
                inst.draw_distance = meta.draw_distance;
                inst.flags = meta.flags;
                inst.time_on = meta.time_on;
                inst.time_off = meta.time_off;
            } else if let Some((model, txd)) = ml_ids.get(&inst.id) {
                if inst.model_name.starts_with("model_") || inst.model_name.is_empty() {
                    inst.model_name = model.clone();
                }
                inst.txd_name = txd.clone();
                inst.source_ide = Some("modloader".to_string());
            }
        }
        all_instances.extend(parsed);
    }

    Ok(all_instances)
}

/// Save edited map instances back into the exact source `.ipl` (creates `.bak` on disk, or writes directly back into the source `.img` for binary stream IPLs).
#[tauri::command]
pub fn map_save_ipl(
    source: MapIplSource,
    instances: Vec<MapInstance>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = current_gta_root(&cat_state);
    if let Some(ref file_path) = source.file_path {
        let p = Path::new(file_path);
        ensure_backup_file(p)?;
        before_write_file(gta_root.as_deref(), p)?;
        let orig = std::fs::read(p).unwrap_or_default();
        let is_bin = source.is_binary || orig.starts_with(b"bnry");
        if is_bin {
            let new_bytes = update_binary_ipl(&orig, &instances);
            std::fs::write(p, &new_bytes)
                .map_err(|e| format!("Falha ao salvar IPL binário: {e}"))?;
        } else {
            let orig_text = String::from_utf8_lossy(&orig);
            let new_text = update_text_ipl(&orig_text, &instances);
            std::fs::write(p, new_text.as_bytes())
                .map_err(|e| format!("Falha ao salvar IPL texto: {e}"))?;
        }
        record_change(
            gta_root.as_deref(),
            "map_ipl",
            "Salvar IPL",
            format!("Salvo {} ({} instâncias)", source.label, instances.len()),
            Some(format!(
                "Formato: {} · Região: {} · Backup .bak garantido",
                if is_bin { "Binário (bnry)" } else { "Texto" },
                source.region
            )),
            false,
            vec![make_file_target(p)],
        );
        return Ok(format!(
            "Salvo {} ({} instâncias; backup .bak garantido)",
            source.label,
            instances.len()
        ));
    }

    if let (Some(ref img_path), Some(ref entry_name)) = (&source.img_path, &source.entry_name) {
        let mut img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let matches_open = img_guard
            .as_ref()
            .map(|i| i.img_path.display().to_string() == *img_path)
            .unwrap_or(false);

        if matches_open {
            if let Some(img) = img_guard.as_mut() {
                let idx = img
                    .entries
                    .iter()
                    .position(|e| e.name.eq_ignore_ascii_case(entry_name))
                    .ok_or_else(|| format!("'{entry_name}' não encontrado no IMG aberto."))?;
                before_write_img_entry(gta_root.as_deref(), img, entry_name)?;
                let orig = img.read_entry_bytes(idx).map_err(|e| e.to_string())?;
                let updated = update_binary_ipl(&orig, &instances);
                img.replace_entry(idx, &updated)
                    .map_err(|e| e.to_string())?;
            }
        } else {
            let mut img = ImgArchive::open(Path::new(img_path)).map_err(|e| e.to_string())?;
            let idx = img
                .entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(entry_name))
                .ok_or_else(|| format!("'{entry_name}' não encontrado em {img_path}."))?;
            before_write_img_entry(gta_root.as_deref(), &img, entry_name)?;
            let orig = img.read_entry_bytes(idx).map_err(|e| e.to_string())?;
            let updated = update_binary_ipl(&orig, &instances);
            img.replace_entry(idx, &updated)
                .map_err(|e| e.to_string())?;
        }
        record_change(
            gta_root.as_deref(),
            "map_ipl",
            "Salvar IPL no IMG",
            format!(
                "Salvo {} direto no IMG ({} instâncias)",
                entry_name,
                instances.len()
            ),
            Some(format!("Região: {} · Stream binário", source.region)),
            false,
            vec![make_img_entry_target(Path::new(img_path), entry_name)],
        );
        return Ok(format!(
            "Salvo {} direto no IMG ({} instâncias)",
            entry_name,
            instances.len()
        ));
    }

    Err("Origem do IPL inválida.".into())
}

/// Edit (or append) an object definition inside a `.ide` file on disk (with automatic `.bak` backup)
/// and refresh the global `GameCatalog`.
#[tauri::command]
pub fn map_update_ide_model(
    ide_rel_path: String,
    model_id: u32,
    model_name: String,
    txd_name: String,
    draw_distance: f32,
    flags: u32,
    time_on: Option<u8>,
    time_off: Option<u8>,
    cat_state: State<'_, CatalogState>,
) -> Result<GameCatalog, String> {
    let root_dir = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.clone().ok_or_else(|| {
            "Selecione a Pasta do GTA no topo antes de salvar edições em arquivos .ide.".to_string()
        })?
    };

    let ide_path = if Path::new(&ide_rel_path).is_absolute() {
        PathBuf::from(&ide_rel_path)
    } else {
        PathBuf::from(&root_dir).join(&ide_rel_path)
    };
    if !ide_path.exists() {
        return Err(format!("Arquivo IDE não encontrado: {}", ide_path.display()));
    }

    ensure_backup_file(&ide_path)?;
    before_write_file(Some(&root_dir), &ide_path)?;
    let orig_bytes =
        std::fs::read(&ide_path).map_err(|e| format!("Falha ao ler IDE: {e}"))?;
    let orig_text = String::from_utf8_lossy(&orig_bytes);
    let updated = update_ide_entry(
        &orig_text,
        model_id,
        model_name.trim(),
        txd_name.trim(),
        draw_distance,
        flags,
        time_on,
        time_off,
    );
    std::fs::write(&ide_path, updated.as_bytes())
        .map_err(|e| format!("Falha ao salvar IDE: {e}"))?;

    record_change(
        Some(&root_dir),
        "map_ide",
        "Editar IDE",
        format!(
            "Atualizado modelo #{model_id} ({}) em {ide_rel_path}",
            model_name.trim()
        ),
        Some(format!(
            "TXD: {} · DrawDistance: {:.1} · Flags: {}",
            txd_name.trim(),
            draw_distance,
            flags
        )),
        false,
        vec![make_file_target(&ide_path)],
    );

    // Refresh global GameCatalog so every tab sees the updated IDE definition immediately
    let refreshed = GameCatalog::load_from_gta_dir(Path::new(&root_dir))?;
    let mut cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    *cat = refreshed.clone();
    Ok(refreshed)
}

/// Load and parse `data/timecyc.dat` (or `data/timecycp.dat`) from the global GTA folder,
/// falling back to authentic GTA SA TimeCyc sky/lighting curves if no GTA folder is selected.
#[tauri::command]
pub fn map_get_timecyc(cat_state: State<'_, CatalogState>) -> Result<TimecycData, String> {
    let root_dir = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.clone()
    };
    if let Some(root) = root_dir {
        Ok(TimecycData::load_from_gta_dir(Path::new(&root)))
    } else {
        Ok(TimecycData::default_sa_fallback())
    }
}

struct ColIndexCache {
    gta_root: String,
    models: HashMap<String, ColModel>,
}

static COL_INDEX_CACHE: OnceLock<Mutex<Option<ColIndexCache>>> = OnceLock::new();

fn build_col_index(gta_root: &str, img_paths: &[String]) -> HashMap<String, ColModel> {
    let mut map: HashMap<String, ColModel> = HashMap::new();

    // 1. Scan loose .col files in models/coll/
    let coll_dir = Path::new(gta_root).join("models").join("coll");
    if let Ok(rd) = std::fs::read_dir(&coll_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|x| x.to_str())
                    .map(|x| x.eq_ignore_ascii_case("col"))
                    .unwrap_or(false)
            {
                if let Ok(bytes) = std::fs::read(&p) {
                    if let Ok(models) = parse_col_archive(&bytes) {
                        for m in models {
                            map.entry(m.model_name.to_ascii_lowercase()).or_insert(m);
                        }
                    }
                }
            }
        }
    }

    // 2. Scan all .col entries inside catalog IMG archives (gta3.img, etc.)
    for img_str in img_paths {
        let Ok(arc) = ImgArchive::open(Path::new(img_str)) else {
            continue;
        };
        for (idx, e) in arc.entries.iter().enumerate() {
            if !e.name.to_ascii_lowercase().ends_with(".col") {
                continue;
            }
            if let Ok(bytes) = arc.read_entry_bytes(idx) {
                if let Ok(models) = parse_col_archive(&bytes) {
                    for m in models {
                        map.entry(m.model_name.to_ascii_lowercase()).or_insert(m);
                    }
                }
            }
        }
    }

    map
}

/// Resolve `.col` collision models for a batch of map model names (cached per GTA folder).
#[tauri::command]
pub fn map_get_model_collisions(
    model_names: Vec<String>,
    cat_state: State<'_, CatalogState>,
) -> Result<HashMap<String, ColModel>, String> {
    let (gta_root, img_paths) = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        let root = cat.root_dir.clone().ok_or_else(|| {
            "Selecione a Pasta do GTA no topo para carregar colisões .col.".to_string()
        })?;
        (root, cat.img_paths.clone())
    };

    let cell = COL_INDEX_CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().map_err(|e| e.to_string())?;
    let need_rebuild = guard
        .as_ref()
        .map(|c| c.gta_root != gta_root)
        .unwrap_or(true);
    if need_rebuild {
        let models = build_col_index(&gta_root, &img_paths);
        *guard = Some(ColIndexCache { gta_root, models });
    }

    let mut out = HashMap::new();
    if let Some(ref cache) = *guard {
        for raw_name in model_names {
            let key = raw_name.trim().to_ascii_lowercase();
            if let Some(m) = cache.models.get(&key) {
                out.insert(key, m.clone());
            }
        }
    }
    Ok(out)
}
