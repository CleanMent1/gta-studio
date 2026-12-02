use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use gta_formats::{
    ensure_backup_file, parse_carcols_dat, parse_carmods_dat, parse_data_group_file,
    parse_handling_cfg, parse_ped_dat, parse_peds_ide, parse_pedstats_dat, parse_popcycle_dat,
    parse_shopping_dat, parse_vehicles_ide, ped_voice_catalog, serialize_carcols_dat,
    serialize_data_group_file, serialize_handling_cfg, serialize_ped_dat, serialize_peds_ide,
    serialize_pedstats_dat, serialize_popcycle_dat, serialize_shopping_dat, serialize_vehicles_ide,
    CarColsFile, CarmodsFile, DataGroupFile, DataGroupKind, HandlingFile, ImgArchive, MeleeDatFile,
    PedIdeFile, PedRelationsFile, PedStatsFile, PedVoiceInfo, PopCycleFile,
    ShoppingDatFile, VehiclesIdeFile, WeaponDatFile,
};
use rw_core::{TexDictionary, TxdReadOptions};
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::State;

use super::backup_commands::before_write_file;
use super::catalog_commands::CatalogState;
use super::history_commands::{make_file_target, record_change};
use super::img_commands::ImgState;
use super::modloader_commands::{is_modloader_installed, ModLoaderSaveResult};

#[derive(Debug, Clone, Serialize)]
pub struct DataFileInfoDto {
    pub file_name: String,
    pub abs_path: String,
    pub size_bytes: u64,
    pub category: String,
    pub description: String,
    /// Visual editor identifier if available: `"cargrp" | "pedgrp" | null`
    pub editor_kind: Option<String>,
    pub modloader_override_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DataFolderCatalogDto {
    pub gta_root: Option<String>,
    pub data_dir: Option<String>,
    pub files: Vec<DataFileInfoDto>,
}

fn require_gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat.root_dir.clone().ok_or_else(|| {
        "Selecione primeiro a Pasta do GTA no topo para editar os arquivos da pasta data/."
            .to_string()
    })?;
    Ok(PathBuf::from(root))
}

fn find_child_ci(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    let rd = fs::read_dir(dir).ok()?;
    for ent in rd.flatten() {
        if ent.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(ent.path());
        }
    }
    None
}

fn describe_data_file(file_name: &str) -> (&'static str, &'static str, Option<&'static str>) {
    match file_name.to_ascii_lowercase().as_str() {
        "cargrp.dat" => (
            "Cidade",
            "Grupos de veículos da cidade por classe social, gangues, barcos e cheats (limite vanilla: 23/grupo)",
            Some("cargrp"),
        ),
        "pedgrp.dat" => (
            "Cidade",
            "Grupos de pedestres da cidade por região (LS/SF/LV), classe social e gangues (limite vanilla: 21/grupo)",
            Some("pedgrp"),
        ),
        "popcycle.dat" => (
            "Cidade",
            "Ciclo de população e tráfego da cidade por 20 zonas, dias da semana e horários (00h–22h)",
            Some("popcycle"),
        ),
        "handling.cfg" => (
            "Veículos",
            "Física, massa, aceleração, tração, suspensão e freios de todos os veículos",
            Some("handling"),
        ),
        "carcols.dat" => (
            "Veículos",
            "Paleta de cores RGB e combinações de pintura de veículos",
            Some("carcols"),
        ),
        "carmods.dat" => (
            "Veículos",
            "Peças de tuning compatíveis (rodas, spoilers, nitro, para-choques) por veículo",
            None,
        ),
        "vehicles.ide" => (
            "Veículos",
            "Definições de modelos de veículos, TXDs, classes e tamanho de rodas",
            Some("vehicles_ide"),
        ),
        "peds.ide" => (
            "Pedestres & Combate",
            "Editor Unificado de Pedestres: modelos, AnimGroups, veículos permitidos, rádios e vozes SFX",
            Some("peds_ide"),
        ),
        "pedstats.dat" => (
            "Pedestres & Combate",
            "Editor Unificado de Pedestres: medo/covardia, raiva, lei, ataque, defesa, tiro e IA",
            Some("ped_stats"),
        ),
        "ped.dat" => (
            "Pedestres & Combate",
            "Editor Unificado de Pedestres: respeito, simpatia, antipatia e ódio entre classes e gangues",
            Some("ped_relations"),
        ),
        "weapon.dat" => (
            "Armas",
            "Dano, alcance, cadência, recarga, mira e flags de todas as armas",
            Some("weapon_dat"),
        ),
        "melee.dat" => (
            "Armas",
            "Golpes, combos e parâmetros de combate corpo a corpo",
            Some("melee_dat"),
        ),
        "timecyc.dat" | "timecycp.dat" => (
            "Mapa & Clima",
            "Cores do céu, sol, nuvens, iluminação ambiente e neblina por horário e clima",
            None,
        ),
        "water.dat" | "water1.dat" => (
            "Mapa & Clima",
            "Polígonos e alturas dos planos de água de San Andreas",
            None,
        ),
        "object.dat" => (
            "Mapa & Clima",
            "Física de objetos quebráveis, massa, resistência e efeitos ao colidir",
            None,
        ),
        "gta.dat" => (
            "Sistema",
            "Lista mestre de carregamento de IMGs, IDEs, IPLs e COLs do jogo",
            None,
        ),
        "surface.dat" | "surfinfo.dat" | "surfaud.dat" => (
            "Mapa & Clima",
            "Aderência, atrito, partículas e sons de cada tipo de superfície",
            None,
        ),
        "shopping.dat" => (
            "Cidade",
            "Lojas, preços, roupas, tatuagens, lanches e tuning de San Andreas",
            Some("shopping_dat"),
        ),
        "clothes.dat" => (
            "Pedestres & Combate",
            "Catálogo de roupas e respeito/sex appeal do CJ",
            None,
        ),
        "plants.dat" | "procobj.dat" => (
            "Mapa & Clima",
            "Geração procedural de vegetação, grama e pequenos objetos no terreno",
            None,
        ),
        _ => ("Outros", "Arquivo de configuração da pasta data/", None),
    }
}

/// List all files inside `<GTA_ROOT>/data/` with descriptions, visual editor availability, and ModLoader override status.

#[tauri::command]
pub fn data_list_files(cat_state: State<'_, CatalogState>) -> Result<DataFolderCatalogDto, String> {
    let root_opt = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.clone()
    };
    let Some(root_str) = root_opt else {
        return Ok(DataFolderCatalogDto {
            gta_root: None,
            data_dir: None,
            files: Vec::new(),
        });
    };

    let gta_root = PathBuf::from(&root_str);
    let Some(data_dir) = find_child_ci(&gta_root, "data") else {
        return Ok(DataFolderCatalogDto {
            gta_root: Some(root_str),
            data_dir: None,
            files: Vec::new(),
        });
    };

    let ml_data_dir = gta_root.join("modloader").join("gta-studio").join("data");
    let mut files = Vec::new();
    if let Ok(rd) = fs::read_dir(&data_dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if !p.is_file() {
                continue;
            }
            let fname = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            // Skip automatic .bak backup files from cluttering the list
            if fname.to_ascii_lowercase().ends_with(".bak") {
                continue;
            }
            let size_bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let (cat, desc, editor) = describe_data_file(&fname);
            let ml_override = find_child_ci(&ml_data_dir, &fname)
                .filter(|x| x.is_file())
                .map(|x| x.display().to_string());

            files.push(DataFileInfoDto {
                file_name: fname,
                abs_path: p.display().to_string(),
                size_bytes,
                category: cat.to_string(),
                description: desc.to_string(),
                editor_kind: editor.map(|s| s.to_string()),
                modloader_override_path: ml_override,
            });
        }
    }

    // Sort visual-editor files first (`cargrp.dat`, `pedgrp.dat`), then by category & filename
    files.sort_by(|a, b| {
        b.editor_kind
            .is_some()
            .cmp(&a.editor_kind.is_some())
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| {
                a.file_name
                    .to_ascii_lowercase()
                    .cmp(&b.file_name.to_ascii_lowercase())
            })
    });

    Ok(DataFolderCatalogDto {
        gta_root: Some(root_str),
        data_dir: Some(data_dir.display().to_string()),
        files,
    })
}

#[tauri::command]
pub fn data_load_group_file(
    kind: DataGroupKind,
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<DataGroupFile, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let fname = kind.file_name();
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let game_file = find_child_ci(&data_dir, fname)
        .ok_or_else(|| format!("Arquivo data/{fname} não encontrado na pasta do GTA."))?;

    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join(fname);
    let ml_exists = ml_file.is_file();

    let (source_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (game_file.clone(), false)
    };

    let bytes = fs::read(&source_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", source_path.display()))?;
    let raw = String::from_utf8_lossy(&bytes);

    Ok(parse_data_group_file(
        &raw,
        kind,
        game_file.display().to_string(),
        ml_exists.then(|| ml_file.display().to_string()),
        loaded_from_modloader,
    ))
}

#[tauri::command]
pub fn data_save_group_file_direct(
    file: DataGroupFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest = find_child_ci(&data_dir, file.kind.file_name())
        .unwrap_or_else(|| data_dir.join(file.kind.file_name()));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    let content = serialize_data_group_file(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let over_limit = file
        .groups
        .iter()
        .filter(|g| g.members.len() > file.vanilla_limit)
        .count();
    let total_members: usize = file.groups.iter().map(|g| g.members.len()).sum();
    let summary = format!(
        "Salvo data/{} ({} grupos · {} itens; backup .bak garantido)",
        file.kind.file_name(),
        file.groups.len(),
        total_members
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        format!("Salvar {}", file.kind.file_name()).as_str(),
        summary.clone(),
        Some(if over_limit > 0 {
            format!("{over_limit} grupo(s) acima do limite vanilla ({})", file.vanilla_limit)
        } else {
            format!("Todos os grupos dentro do limite vanilla ({})", file.vanilla_limit)
        }),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_group_file_modloader(
    file: DataGroupFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join(file.kind.file_name());
    let content = serialize_data_group_file(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {} no ModLoader: {e}", file.kind.file_name()))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let total_members: usize = file.groups.iter().map(|g| g.members.len()).sum();
    let summary = format!(
        "{} salvo no ModLoader ({} grupos · {} itens): {saved_rel}",
        file.kind.file_name(),
        file.groups.len(),
        total_members
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        format!("Salvar {} no ModLoader", file.kind.file_name()).as_str(),
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}



#[derive(Debug, Clone, Serialize)]
pub struct PedStudioLoadDto {
    pub peds_ide: PedIdeFile,
    pub ped_stats: Option<PedStatsFile>,
    pub ped_relations: Option<PedRelationsFile>,
    pub voices: Vec<PedVoiceInfo>,
    pub ped_types: Vec<String>,
    pub behaviors: Vec<String>,
    pub anim_groups: Vec<String>,
    pub anim_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PedIdeLoadDto {
    pub file: PedIdeFile,
    pub voices: Vec<PedVoiceInfo>,
    pub ped_types: Vec<String>,
    pub behaviors: Vec<String>,
    pub anim_groups: Vec<String>,
    pub anim_files: Vec<String>,
}

const STANDARD_PED_TYPES: &[&str] = &[
    "PLAYER1",
    "CIVMALE",
    "CIVFEMALE",
    "COP",
    "GANG1",
    "GANG2",
    "GANG3",
    "GANG4",
    "GANG5",
    "GANG6",
    "GANG7",
    "GANG8",
    "GANG9",
    "GANG10",
    "DEALER",
    "MEDIC",
    "FIREMAN",
    "CRIMINAL",
    "BUM",
    "PROSTITUTE",
    "SPECIAL",
    "MISSION1",
    "MISSION2",
    "MISSION3",
    "MISSION4",
    "MISSION5",
    "MISSION6",
    "MISSION7",
    "MISSION8",
];

#[tauri::command]
pub fn data_load_ped_studio(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<PedStudioLoadDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let ml_data_dir = gta_root.join("modloader").join("gta-studio").join("data");

    // 1. peds.ide (required)
    let peds_game = find_child_ci(&data_dir, "peds.ide")
        .ok_or_else(|| "Arquivo data/peds.ide não encontrado na pasta do GTA.".to_string())?;
    let peds_ml = ml_data_dir.join("peds.ide");
    let peds_ml_exists = peds_ml.is_file();
    let (peds_src, peds_from_ml) = if prefer_modloader && peds_ml_exists {
        (peds_ml.clone(), true)
    } else {
        (peds_game.clone(), false)
    };
    let peds_bytes = fs::read(&peds_src)
        .map_err(|e| format!("Falha ao ler {}: {e}", peds_src.display()))?;
    let peds_ide = parse_peds_ide(
        &String::from_utf8_lossy(&peds_bytes),
        peds_game.display().to_string(),
        peds_ml_exists.then(|| peds_ml.display().to_string()),
        peds_from_ml,
    );

    // 2. pedstats.dat (optional fallback if missing)
    let ped_stats = if let Some(stats_game) = find_child_ci(&data_dir, "pedstats.dat") {
        let stats_ml = ml_data_dir.join("pedstats.dat");
        let stats_ml_exists = stats_ml.is_file();
        let (src, from_ml) = if prefer_modloader && stats_ml_exists {
            (stats_ml.clone(), true)
        } else {
            (stats_game.clone(), false)
        };
        fs::read(&src).ok().map(|b| {
            parse_pedstats_dat(
                &String::from_utf8_lossy(&b),
                stats_game.display().to_string(),
                stats_ml_exists.then(|| stats_ml.display().to_string()),
                from_ml,
            )
        })
    } else {
        None
    };

    // 3. ped.dat (optional fallback if missing)
    let ped_relations = if let Some(rel_game) = find_child_ci(&data_dir, "ped.dat") {
        let rel_ml = ml_data_dir.join("ped.dat");
        let rel_ml_exists = rel_ml.is_file();
        let (src, from_ml) = if prefer_modloader && rel_ml_exists {
            (rel_ml.clone(), true)
        } else {
            (rel_game.clone(), false)
        };
        fs::read(&src).ok().map(|b| {
            parse_ped_dat(
                &String::from_utf8_lossy(&b),
                rel_game.display().to_string(),
                rel_ml_exists.then(|| rel_ml.display().to_string()),
                from_ml,
            )
        })
    } else {
        None
    };

    let mut ped_types: BTreeSet<String> = STANDARD_PED_TYPES.iter().map(|s| s.to_string()).collect();
    let mut behaviors: BTreeSet<String> = BTreeSet::new();
    let mut anim_groups: BTreeSet<String> = BTreeSet::new();
    let mut anim_files: BTreeSet<String> = BTreeSet::new();
    anim_files.insert("null".to_string());

    for entry in &peds_ide.entries {
        if !entry.default_ped_type.is_empty() {
            ped_types.insert(entry.default_ped_type.clone());
        }
        if !entry.behavior.is_empty() {
            behaviors.insert(entry.behavior.clone());
        }
        if !entry.anim_group.is_empty() {
            anim_groups.insert(entry.anim_group.clone());
        }
        if !entry.anim_file.is_empty() {
            anim_files.insert(entry.anim_file.clone());
        }
    }
    if let Some(stats) = &ped_stats {
        for s in &stats.entries {
            if !s.name.is_empty() {
                behaviors.insert(s.name.clone());
            }
        }
    }

    let voices: Vec<PedVoiceInfo> = ped_voice_catalog()
        .iter()
        .filter(|v| v.audio_ped_type != "PAIN")
        .cloned()
        .collect();

    Ok(PedStudioLoadDto {
        peds_ide,
        ped_stats,
        ped_relations,
        voices,
        ped_types: ped_types.into_iter().collect(),
        behaviors: behaviors.into_iter().collect(),
        anim_groups: anim_groups.into_iter().collect(),
        anim_files: anim_files.into_iter().collect(),
    })
}

#[tauri::command]
pub fn data_save_ped_studio_direct(
    peds_ide: Option<PedIdeFile>,
    ped_stats: Option<PedStatsFile>,
    ped_relations: Option<PedRelationsFile>,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;

    let mut saved_names: Vec<String> = Vec::new();
    let mut targets = Vec::new();

    if let Some(file) = peds_ide {
        let dest = find_child_ci(&data_dir, "peds.ide").unwrap_or_else(|| data_dir.join("peds.ide"));
        ensure_backup_file(&dest)?;
        before_write_file(gta_root.to_str(), &dest)?;
        fs::write(&dest, serialize_peds_ide(&file).as_bytes())
            .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
        saved_names.push(format!("peds.ide ({} peds)", file.entries.len()));
        targets.push(make_file_target(&dest));
    }

    if let Some(file) = ped_stats {
        let dest =
            find_child_ci(&data_dir, "pedstats.dat").unwrap_or_else(|| data_dir.join("pedstats.dat"));
        ensure_backup_file(&dest)?;
        before_write_file(gta_root.to_str(), &dest)?;
        fs::write(&dest, serialize_pedstats_dat(&file).as_bytes())
            .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
        saved_names.push(format!("pedstats.dat ({} perfis)", file.entries.len()));
        targets.push(make_file_target(&dest));
    }

    if let Some(file) = ped_relations {
        let dest = find_child_ci(&data_dir, "ped.dat").unwrap_or_else(|| data_dir.join("ped.dat"));
        ensure_backup_file(&dest)?;
        before_write_file(gta_root.to_str(), &dest)?;
        fs::write(&dest, serialize_ped_dat(&file).as_bytes())
            .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
        saved_names.push(format!("ped.dat ({} classes)", file.groups.len()));
        targets.push(make_file_target(&dest));
    }

    if saved_names.is_empty() {
        return Err("Nenhum arquivo modificado para salvar.".to_string());
    }

    let summary = format!(
        "Salvo em data/: {} (backup .bak garantido)",
        saved_names.join(" · ")
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar Editor de Pedestres",
        summary.clone(),
        Some(saved_names.join(", ")),
        false,
        targets,
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_ped_studio_modloader(
    peds_ide: Option<PedIdeFile>,
    ped_stats: Option<PedStatsFile>,
    ped_relations: Option<PedRelationsFile>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;

    let mut saved_files: Vec<String> = Vec::new();
    let mut saved_labels: Vec<String> = Vec::new();
    let mut targets = Vec::new();

    let push_saved = |dest: &Path,
                      label: String,
                      saved_files: &mut Vec<String>,
                      saved_labels: &mut Vec<String>,
                      targets: &mut Vec<_>| {
        let rel = dest
            .strip_prefix(&gta_root)
            .ok()
            .map(|r| r.display().to_string().replace('\\', "/"))
            .unwrap_or_else(|| dest.display().to_string());
        saved_files.push(rel);
        saved_labels.push(label);
        targets.push(make_file_target(dest));
    };

    if let Some(file) = peds_ide {
        let dest = dest_dir.join("peds.ide");
        fs::write(&dest, serialize_peds_ide(&file).as_bytes())
            .map_err(|e| format!("Falha ao salvar peds.ide no ModLoader: {e}"))?;
        push_saved(
            &dest,
            format!("peds.ide ({} peds)", file.entries.len()),
            &mut saved_files,
            &mut saved_labels,
            &mut targets,
        );
    }

    if let Some(file) = ped_stats {
        let dest = dest_dir.join("pedstats.dat");
        fs::write(&dest, serialize_pedstats_dat(&file).as_bytes())
            .map_err(|e| format!("Falha ao salvar pedstats.dat no ModLoader: {e}"))?;
        push_saved(
            &dest,
            format!("pedstats.dat ({} perfis)", file.entries.len()),
            &mut saved_files,
            &mut saved_labels,
            &mut targets,
        );
    }

    if let Some(file) = ped_relations {
        let dest = dest_dir.join("ped.dat");
        fs::write(&dest, serialize_ped_dat(&file).as_bytes())
            .map_err(|e| format!("Falha ao salvar ped.dat no ModLoader: {e}"))?;
        push_saved(
            &dest,
            format!("ped.dat ({} classes)", file.groups.len()),
            &mut saved_files,
            &mut saved_labels,
            &mut targets,
        );
    }

    if saved_files.is_empty() {
        return Err("Nenhum arquivo modificado para salvar no ModLoader.".to_string());
    }

    let summary = format!(
        "Editor de Pedestres salvo no ModLoader: {}",
        saved_labels.join(" · ")
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar Editor de Pedestres no ModLoader",
        summary.clone(),
        Some(saved_files.join(", ")),
        true,
        targets,
    );

    Ok(ModLoaderSaveResult {
        saved_files,
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

#[tauri::command]
pub fn data_load_peds_ide(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<PedIdeLoadDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let game_file = find_child_ci(&data_dir, "peds.ide")
        .ok_or_else(|| "Arquivo data/peds.ide não encontrado na pasta do GTA.".to_string())?;

    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("peds.ide");
    let ml_exists = ml_file.is_file();

    let (source_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (game_file.clone(), false)
    };

    let bytes = fs::read(&source_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", source_path.display()))?;
    let raw = String::from_utf8_lossy(&bytes);
    let file = parse_peds_ide(
        &raw,
        game_file.display().to_string(),
        ml_exists.then(|| ml_file.display().to_string()),
        loaded_from_modloader,
    );

    let mut ped_types: BTreeSet<String> = STANDARD_PED_TYPES.iter().map(|s| s.to_string()).collect();
    let mut behaviors: BTreeSet<String> = BTreeSet::new();
    let mut anim_groups: BTreeSet<String> = BTreeSet::new();
    let mut anim_files: BTreeSet<String> = BTreeSet::new();
    anim_files.insert("null".to_string());

    for entry in &file.entries {
        if !entry.default_ped_type.is_empty() {
            ped_types.insert(entry.default_ped_type.clone());
        }
        if !entry.behavior.is_empty() {
            behaviors.insert(entry.behavior.clone());
        }
        if !entry.anim_group.is_empty() {
            anim_groups.insert(entry.anim_group.clone());
        }
        if !entry.anim_file.is_empty() {
            anim_files.insert(entry.anim_file.clone());
        }
    }

    // Also pull all STAT_* definitions from data/pedstats.dat if present
    if let Some(pedstats_path) = find_child_ci(&data_dir, "pedstats.dat") {
        if let Ok(ps_bytes) = fs::read(&pedstats_path) {
            for line in String::from_utf8_lossy(&ps_bytes).lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                    continue;
                }
                if let Some(first) = trimmed.split_whitespace().next() {
                    if first.starts_with("STAT_") {
                        behaviors.insert(first.to_string());
                    }
                }
            }
        }
    }

    let voices: Vec<PedVoiceInfo> = ped_voice_catalog()
        .iter()
        .filter(|v| v.audio_ped_type != "PAIN")
        .cloned()
        .collect();

    Ok(PedIdeLoadDto {
        file,
        voices,
        ped_types: ped_types.into_iter().collect(),
        behaviors: behaviors.into_iter().collect(),
        anim_groups: anim_groups.into_iter().collect(),
        anim_files: anim_files.into_iter().collect(),
    })
}

#[tauri::command]
pub fn data_save_peds_ide_direct(
    file: PedIdeFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest = find_child_ci(&data_dir, "peds.ide").unwrap_or_else(|| data_dir.join("peds.ide"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    let content = serialize_peds_ide(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let summary = format!(
        "Salvo data/peds.ide ({} pedestres; backup .bak garantido)",
        file.entries.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar peds.ide",
        summary.clone(),
        Some("Arquivo de definições de pedestres, animações, veículos permitidos e vozes".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_peds_ide_modloader(
    file: PedIdeFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("peds.ide");
    let content = serialize_peds_ide(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar peds.ide no ModLoader: {e}"))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "peds.ide salvo no ModLoader ({} pedestres): {saved_rel}",
        file.entries.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar peds.ide no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}



#[tauri::command]
pub fn data_load_popcycle(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<PopCycleFile, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let game_file = find_child_ci(&data_dir, "popcycle.dat")
        .ok_or_else(|| "Arquivo data/popcycle.dat não encontrado na pasta do GTA.".to_string())?;

    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("popcycle.dat");
    let ml_exists = ml_file.is_file();

    let (source_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (game_file.clone(), false)
    };

    let bytes = fs::read(&source_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", source_path.display()))?;
    let raw = String::from_utf8_lossy(&bytes);

    Ok(parse_popcycle_dat(
        &raw,
        game_file.display().to_string(),
        ml_exists.then(|| ml_file.display().to_string()),
        loaded_from_modloader,
    ))
}

#[tauri::command]
pub fn data_save_popcycle_direct(
    file: PopCycleFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest =
        find_child_ci(&data_dir, "popcycle.dat").unwrap_or_else(|| data_dir.join("popcycle.dat"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    let content = serialize_popcycle_dat(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let summary = format!(
        "Salvo data/popcycle.dat ({} zonas · ciclo de população e tráfego; backup .bak garantido)",
        file.zones.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar popcycle.dat",
        summary.clone(),
        Some("Densidades de pedestres, veículos, gangues, polícia e demografia por zona/horário".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_popcycle_modloader(
    file: PopCycleFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("popcycle.dat");
    let content = serialize_popcycle_dat(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar popcycle.dat no ModLoader: {e}"))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "popcycle.dat salvo no ModLoader ({} zonas): {saved_rel}",
        file.zones.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar popcycle.dat no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}



#[tauri::command]
pub fn data_load_carcols(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<CarColsFile, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let game_file =
        find_child_ci(&data_dir, "carcols.dat").unwrap_or_else(|| data_dir.join("carcols.dat"));

    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("carcols.dat");
    let ml_exists = ml_file.is_file();

    let (source_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (game_file.clone(), false)
    };

    let bytes = fs::read(&source_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", source_path.display()))?;
    let raw = String::from_utf8_lossy(&bytes);

    Ok(parse_carcols_dat(
        &raw,
        game_file.display().to_string(),
        ml_exists.then(|| ml_file.display().to_string()),
        loaded_from_modloader,
    ))
}

#[tauri::command]
pub fn data_save_carcols_direct(
    file: CarColsFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest =
        find_child_ci(&data_dir, "carcols.dat").unwrap_or_else(|| data_dir.join("carcols.dat"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    let content = serialize_carcols_dat(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let summary = format!(
        "Salvo data/carcols.dat ({} cores na paleta, {} veículos configurados; backup .bak garantido)",
        file.colors.len(),
        file.cars.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar carcols.dat",
        summary.clone(),
        Some("Paleta de cores RGB e variações de pintura de veículos".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_carcols_modloader(
    file: CarColsFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("carcols.dat");
    let content = serialize_carcols_dat(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar carcols.dat no ModLoader: {e}"))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "carcols.dat salvo no ModLoader ({} cores, {} veículos): {saved_rel}",
        file.colors.len(),
        file.cars.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar carcols.dat no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}



#[tauri::command]
pub fn data_load_handling(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<HandlingFile, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;

    let direct_path = find_child_ci(&data_dir, "handling.cfg")
        .unwrap_or_else(|| data_dir.join("handling.cfg"));
    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("handling.cfg");
    let ml_exists = ml_file.is_file();

    let (chosen_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (direct_path.clone(), false)
    };

    if !chosen_path.exists() {
        return Err(format!(
            "Arquivo handling.cfg não encontrado em {}",
            chosen_path.display()
        ));
    }

    let bytes = fs::read(&chosen_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", chosen_path.display()))?;
    let content = String::from_utf8_lossy(&bytes);

    let mut parsed = parse_handling_cfg(&content, &direct_path.display().to_string())?;
    parsed.modloader_path = ml_exists.then(|| ml_file.display().to_string());
    parsed.loaded_from_modloader = loaded_from_modloader;
    Ok(parsed)
}

#[tauri::command]
pub fn data_save_handling_direct(
    file: HandlingFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest =
        find_child_ci(&data_dir, "handling.cfg").unwrap_or_else(|| data_dir.join("handling.cfg"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    let content = serialize_handling_cfg(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let summary = format!(
        "Salvo data/handling.cfg ({} veículos, {} motos, {} voo, {} barcos; backup .bak garantido)",
        file.vehicles.len(),
        file.bikes.len(),
        file.flying.len(),
        file.boats.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar handling.cfg",
        summary.clone(),
        Some("Física, motor, transmissão, freios, suspensão e dirigibilidade".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_handling_modloader(
    file: HandlingFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("handling.cfg");
    let content = serialize_handling_cfg(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar handling.cfg no ModLoader: {e}"))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "handling.cfg salvo no ModLoader ({} veículos, {} motos, {} voo, {} barcos): {saved_rel}",
        file.vehicles.len(),
        file.bikes.len(),
        file.flying.len(),
        file.boats.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar handling.cfg no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}



#[tauri::command]
pub fn data_load_vehicles_ide(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<VehiclesIdeFile, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;

    let direct_path = find_child_ci(&data_dir, "vehicles.ide")
        .unwrap_or_else(|| data_dir.join("vehicles.ide"));
    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("vehicles.ide");
    let ml_exists = ml_file.is_file();

    let (chosen_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (direct_path.clone(), false)
    };

    if !chosen_path.exists() {
        return Err(format!(
            "Arquivo vehicles.ide não encontrado em {}",
            chosen_path.display()
        ));
    }

    let bytes = fs::read(&chosen_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", chosen_path.display()))?;
    let content = String::from_utf8_lossy(&bytes);

    let mut parsed = parse_vehicles_ide(&content, &direct_path.display().to_string())?;
    parsed.modloader_path = ml_exists.then(|| ml_file.display().to_string());
    parsed.loaded_from_modloader = loaded_from_modloader;
    Ok(parsed)
}

#[tauri::command]
pub fn data_save_vehicles_ide_direct(
    file: VehiclesIdeFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest =
        find_child_ci(&data_dir, "vehicles.ide").unwrap_or_else(|| data_dir.join("vehicles.ide"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    let content = serialize_vehicles_ide(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let summary = format!(
        "Salvo data/vehicles.ide ({} definições de veículos; backup .bak garantido)",
        file.vehicles.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar vehicles.ide",
        summary.clone(),
        Some("Definições de modelos de veículos, TXDs, classes e tamanho de rodas".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_vehicles_ide_modloader(
    file: VehiclesIdeFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("vehicles.ide");
    let content = serialize_vehicles_ide(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar vehicles.ide no ModLoader: {e}"))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "vehicles.ide salvo no ModLoader ({} definições de veículos): {saved_rel}",
        file.vehicles.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar vehicles.ide no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}



#[tauri::command]
pub fn data_load_weapon_dat(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<WeaponDatFile, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;

    let direct_path = find_child_ci(&data_dir, "weapon.dat")
        .unwrap_or_else(|| data_dir.join("weapon.dat"));
    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("weapon.dat");
    let ml_exists = ml_file.is_file();

    let (chosen_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (direct_path.clone(), false)
    };

    if !chosen_path.exists() {
        return Err(format!(
            "Arquivo weapon.dat não encontrado em {}",
            chosen_path.display()
        ));
    }

    let mut parsed = WeaponDatFile::load_from_file(&chosen_path)?;
    parsed.file_path = direct_path.display().to_string();
    parsed.modloader_path = ml_exists.then(|| ml_file.display().to_string());
    parsed.loaded_from_modloader = loaded_from_modloader;
    Ok(parsed)
}

#[tauri::command]
pub fn data_save_weapon_dat_direct(
    file: WeaponDatFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest = find_child_ci(&data_dir, "weapon.dat").unwrap_or_else(|| data_dir.join("weapon.dat"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    file.save_to_file(&dest)?;

    let summary = format!(
        "Salvo data/weapon.dat ({} armas brancas, {} armas de fogo, {} miras; backup .bak garantido)",
        file.melee_weapons.len(),
        file.gun_weapons.len(),
        file.aim_offsets.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar weapon.dat",
        summary.clone(),
        Some("Dano, alcance, cadência, recarga, mira e flags de todas as armas".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_weapon_dat_modloader(
    file: WeaponDatFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("weapon.dat");
    file.save_to_file(&dest)?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "weapon.dat salvo no ModLoader ({} armas de fogo, {} brancas): {saved_rel}",
        file.gun_weapons.len(),
        file.melee_weapons.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar weapon.dat no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}



#[tauri::command]
pub fn data_load_melee_dat(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<MeleeDatFile, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;

    let direct_path = find_child_ci(&data_dir, "melee.dat")
        .unwrap_or_else(|| data_dir.join("melee.dat"));
    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("melee.dat");
    let ml_exists = ml_file.is_file();

    let (chosen_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (direct_path.clone(), false)
    };

    if !chosen_path.exists() {
        return Err(format!(
            "Arquivo melee.dat não encontrado em {}",
            chosen_path.display()
        ));
    }

    let mut parsed = MeleeDatFile::load_from_file(&chosen_path)?;
    parsed.file_path = direct_path.display().to_string();
    parsed.modloader_path = ml_exists.then(|| ml_file.display().to_string());
    parsed.loaded_from_modloader = loaded_from_modloader;
    Ok(parsed)
}

#[tauri::command]
pub fn data_save_melee_dat_direct(
    file: MeleeDatFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest = find_child_ci(&data_dir, "melee.dat").unwrap_or_else(|| data_dir.join("melee.dat"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    file.save_to_file(&dest)?;

    let summary = format!(
        "Salvo data/melee.dat ({} combos, {} níveis de altura; backup .bak garantido)",
        file.combos.len(),
        file.hit_levels.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar melee.dat",
        summary.clone(),
        Some("Combos de combate corpo a corpo, estilos de luta das academias e armas brancas".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_melee_dat_modloader(
    file: MeleeDatFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("melee.dat");
    file.save_to_file(&dest)?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "melee.dat salvo no ModLoader ({} combos): {saved_rel}",
        file.combos.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar melee.dat no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShoppingDatDto {
    pub file: ShoppingDatFile,
    pub carmods: CarmodsFile,
    pub part_to_vehicles: std::collections::HashMap<String, Vec<String>>,
    pub active_path: String,
    pub source: String,
    pub is_modloader: bool,
}

#[tauri::command]
pub fn data_load_shopping_dat(
    prefer_modloader: bool,
    cat_state: State<'_, CatalogState>,
) -> Result<ShoppingDatDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let direct_path = find_child_ci(&data_dir, "shopping.dat")
        .unwrap_or_else(|| data_dir.join("shopping.dat"));

    let ml_file = gta_root
        .join("modloader")
        .join("gta-studio")
        .join("data")
        .join("shopping.dat");
    let ml_exists = ml_file.is_file();

    let (chosen_path, loaded_from_modloader) = if prefer_modloader && ml_exists {
        (ml_file.clone(), true)
    } else {
        (direct_path.clone(), false)
    };

    if !chosen_path.exists() {
        return Err(format!(
            "Arquivo shopping.dat não encontrado em {}",
            chosen_path.display()
        ));
    }

    let bytes = fs::read(&chosen_path)
        .map_err(|e| format!("Falha ao ler {}: {e}", chosen_path.display()))?;
    let content = String::from_utf8_lossy(&bytes);
    let file = parse_shopping_dat(&content)?;

    // Also load carmods.dat if available
    let carmods_path = find_child_ci(&data_dir, "carmods.dat")
        .unwrap_or_else(|| data_dir.join("carmods.dat"));
    let carmods = if carmods_path.exists() {
        fs::read_to_string(&carmods_path)
            .ok()
            .and_then(|txt| parse_carmods_dat(&txt).ok())
            .unwrap_or_default()
    } else {
        CarmodsFile::default()
    };

    let part_to_vehicles = carmods.build_part_to_vehicles_map();

    Ok(ShoppingDatDto {
        file,
        carmods,
        part_to_vehicles,
        active_path: chosen_path.display().to_string(),
        source: if loaded_from_modloader {
            "modloader".to_string()
        } else {
            "direct".to_string()
        },
        is_modloader: loaded_from_modloader,
    })
}

#[tauri::command]
pub fn data_save_shopping_dat_direct(
    file: ShoppingDatFile,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let data_dir = find_child_ci(&gta_root, "data")
        .ok_or_else(|| "Pasta data/ não encontrada na instalação do GTA.".to_string())?;
    let dest = find_child_ci(&data_dir, "shopping.dat")
        .unwrap_or_else(|| data_dir.join("shopping.dat"));

    ensure_backup_file(&dest)?;

    before_write_file(gta_root.to_str(), &dest)?;
    let content = serialize_shopping_dat(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let summary = format!(
        "Salvo data/shopping.dat ({} itens de preço, {} lojas; backup .bak garantido)",
        file.prices.len(),
        file.shops.len()
    );

    record_change(
        Some(&gta_root.display().to_string()),
        "data",
        "Salvar shopping.dat",
        summary.clone(),
        Some("Preços, lojas, roupas, tatuagens, cortes, lanches e tuning".to_string()),
        false,
        vec![make_file_target(&dest)],
    );

    Ok(summary)
}

#[tauri::command]
pub fn data_save_shopping_dat_modloader(
    file: ShoppingDatFile,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest_dir = gta_root.join("modloader").join("gta-studio").join("data");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    let dest = dest_dir.join("shopping.dat");

    let content = serialize_shopping_dat(&file);
    fs::write(&dest, content.as_bytes())
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!(
        "shopping.dat salvo no ModLoader ({} itens, {} lojas): {saved_rel}",
        file.prices.len(),
        file.shops.len()
    );
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "data",
        "Salvar shopping.dat no ModLoader",
        summary.clone(),
        None,
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

#[tauri::command]
pub fn data_get_tattoo_texture_rgba(
    tattoo_name: String,
    cat_state: State<'_, CatalogState>,
    img_state: State<'_, ImgState>,
) -> Result<Response, String> {
    let clean = tattoo_name
        .trim()
        .trim_end_matches(".txd")
        .trim_end_matches(".TXD")
        .to_ascii_lowercase();
    let target = format!("{clean}.txd");

    // 1. Check open IMG archive
    let mut txd_bytes: Option<Vec<u8>> = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        guard.as_ref().and_then(|arc| {
            let idx = arc.entries.iter().position(|e| e.name.to_ascii_lowercase() == target)?;
            arc.read_entry_bytes(idx).ok()
        })
    };

    // 2. Check player.img directly in GTA root
    if txd_bytes.is_none() {
        if let Ok(cat) = cat_state.inner.lock() {
            if let Some(ref root_str) = cat.root_dir {
                let player_img_path = PathBuf::from(root_str).join("models").join("player.img");
                if player_img_path.is_file() {
                    if let Ok(arc) = ImgArchive::open(&player_img_path) {
                        if let Some(idx) = arc.entries.iter().position(|e| e.name.to_ascii_lowercase() == target) {
                            txd_bytes = arc.read_entry_bytes(idx).ok();
                        }
                    }
                }
            }

            // 3. Check any other indexed IMGs in catalog
            if txd_bytes.is_none() {
                for p_str in &cat.img_paths {
                    if let Ok(arc) = ImgArchive::open(Path::new(p_str)) {
                        if let Some(idx) = arc.entries.iter().position(|e| e.name.to_ascii_lowercase() == target) {
                            txd_bytes = arc.read_entry_bytes(idx).ok();
                            if txd_bytes.is_some() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    let bytes = txd_bytes.ok_or_else(|| format!("Textura de tatuagem '{target}' não encontrada em player.img ou no catálogo."))?;
    let doc = TexDictionary::from_bytes(&bytes, TxdReadOptions::default())
        .map_err(|e| format!("Falha ao decodificar TXD de tatuagem '{target}': {e}"))?;

    let tex = doc
        .textures
        .first()
        .ok_or_else(|| format!("TXD '{target}' não contém nenhuma textura."))?;

    let mip = tex
        .mipmaps
        .first()
        .ok_or_else(|| format!("Textura '{target}' não contém dados de imagem."))?;

    let mut payload = Vec::with_capacity(8 + mip.rgba.len());
    payload.extend_from_slice(&mip.width.to_le_bytes());
    payload.extend_from_slice(&mip.height.to_le_bytes());
    payload.extend_from_slice(&mip.rgba);

    Ok(Response::new(payload))
}

