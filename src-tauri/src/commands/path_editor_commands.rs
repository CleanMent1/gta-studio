//! Path editor: load the whole San Andreas path network (`nodes0.dat` … `nodes63.dat`) from the
//! sources the game uses, and write edited areas back to `models/gta3.img` or to ModLoader.

use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{make_file_target, make_img_entry_target, record_change};
use crate::commands::img_commands::ImgState;
use crate::commands::modloader_browse_commands::{
    invalidate_modloader_index, modloader_files_named, read_asset_bytes,
};
use crate::commands::modloader_commands::{
    gta_studio_ml_root, is_modloader_installed, join_rel, resolve_img_entry_modloader_rel,
    write_ml_file,
};
use gta_formats::{
    parse_nodes_dat, path_key, write_nodes_dat, ImgArchive, NodesFile, PathGraph, PATH_AREA_COUNT,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

/// Where one area's nodes file was read from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathAreaSource {
    pub area: u16,
    /// `modloader`, `img` (models/gta3.img), `loose` (data/Paths, ignored by the game) or `missing`.
    pub kind: String,
    pub label: String,
    /// File path, or `archive.img::entry`.
    pub location: Option<String>,
    pub node_count: usize,
}

struct PathSession {
    root: PathBuf,
    originals: Vec<Option<NodesFile>>,
    original_bytes: Vec<Option<Vec<u8>>>,
    raw_unknown: HashMap<u32, [u8; 10]>,
    sources: Vec<PathAreaSource>,
}

/// Loaded path network shared by the path editor commands.
#[derive(Default)]
pub struct PathEditorState {
    inner: Mutex<Option<PathSession>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PathEditorLoadDto {
    pub graph: PathGraph,
    pub areas: Vec<PathAreaSource>,
    pub total_nodes: usize,
    pub vehicle_nodes: usize,
    pub ped_nodes: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PathEditorSaveDto {
    /// Files written (relative to the GTA folder, or `gta3.img → nodesN.dat`).
    pub written: Vec<String>,
    pub changed_areas: Vec<u16>,
    pub warnings: Vec<String>,
    pub summary: String,
    pub modloader_installed: bool,
    /// The network as saved, with final ids (keys of new items are renumbered).
    pub reloaded: PathEditorLoadDto,
}

fn gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    cat.root_dir
        .clone()
        .map(PathBuf::from)
        .ok_or_else(|| "Selecione a Pasta do GTA no topo para abrir o editor de paths.".to_string())
}

fn read_area(root: &Path, img: Option<&ImgArchive>, area: usize) -> (PathAreaSource, Option<Vec<u8>>) {
    let name = format!("nodes{area}.dat");
    let root_str = root.display().to_string();
    if let Some(winner) = modloader_files_named(&root_str, &name).into_iter().next() {
        if let Ok(bytes) = read_asset_bytes(&winner.location) {
            return (
                PathAreaSource {
                    area: area as u16,
                    kind: "modloader".into(),
                    label: format!("ModLoader · {} · {name}", winner.mod_folder),
                    location: Some(winner.location),
                    node_count: 0,
                },
                Some(bytes),
            );
        }
    }
    if let Some(img) = img {
        if let Some(idx) = img.find_by_name(&name) {
            if let Ok(bytes) = img.read_entry_bytes(idx) {
                return (
                    PathAreaSource {
                        area: area as u16,
                        kind: "img".into(),
                        label: format!("gta3.img → {name}"),
                        location: Some(format!("{}::{}", img.img_path.display(), img.entries[idx].name)),
                        node_count: 0,
                    },
                    Some(bytes),
                );
            }
        }
    }
    let loose = root.join("data").join("Paths").join(format!("NODES{area}.DAT"));
    if let Ok(bytes) = std::fs::read(&loose) {
        return (
            PathAreaSource {
                area: area as u16,
                kind: "loose".into(),
                label: format!("data/Paths/NODES{area}.DAT"),
                location: Some(loose.display().to_string()),
                node_count: 0,
            },
            Some(bytes),
        );
    }
    (
        PathAreaSource {
            area: area as u16,
            kind: "missing".into(),
            label: format!("{name} não encontrado"),
            location: None,
            node_count: 0,
        },
        None,
    )
}

fn session_dto(s: &PathSession) -> PathEditorLoadDto {
    let graph = PathGraph::from_files(&s.originals);
    let vehicle_nodes = graph.nodes.iter().filter(|n| n.is_vehicle).count();
    PathEditorLoadDto {
        total_nodes: graph.nodes.len(),
        vehicle_nodes,
        ped_nodes: graph.nodes.len() - vehicle_nodes,
        graph,
        areas: s.sources.clone(),
    }
}

fn raw_unknown_of(files: &[Option<NodesFile>]) -> HashMap<u32, [u8; 10]> {
    let mut m = HashMap::new();
    for (a, f) in files.iter().enumerate() {
        if let Some(f) = f {
            for (i, n) in f.nodes.iter().enumerate() {
                m.insert(path_key(a as u16, i as u16), n.raw_unknown);
            }
        }
    }
    m
}

/// Load all 64 path areas the way the game resolves them (ModLoader, then gta3.img, then the
/// loose data/Paths copies the game ignores).
#[tauri::command]
pub fn path_editor_load(
    cat_state: State<'_, CatalogState>,
    state: State<'_, PathEditorState>,
) -> Result<PathEditorLoadDto, String> {
    let root = gta_root(&cat_state)?;
    let img = ImgArchive::open(&root.join("models").join("gta3.img")).ok();
    let mut originals = Vec::with_capacity(PATH_AREA_COUNT);
    let mut original_bytes = Vec::with_capacity(PATH_AREA_COUNT);
    let mut sources = Vec::with_capacity(PATH_AREA_COUNT);
    let mut errors = Vec::new();
    for area in 0..PATH_AREA_COUNT {
        let (mut src, bytes) = read_area(&root, img.as_ref(), area);
        let parsed = match &bytes {
            Some(b) => match parse_nodes_dat(b) {
                Ok(f) => Some(f),
                Err(e) => {
                    errors.push(format!("{}: {e}", src.label));
                    None
                }
            },
            None => None,
        };
        src.node_count = parsed.as_ref().map_or(0, |f| f.nodes.len());
        originals.push(parsed);
        original_bytes.push(bytes);
        sources.push(src);
    }
    if originals.iter().all(Option::is_none) {
        return Err(format!(
            "Nenhum nodes*.dat foi lido (ModLoader, models/gta3.img ou data/Paths).{}",
            if errors.is_empty() { String::new() } else { format!(" Erros: {}", errors.join("; ")) }
        ));
    }
    let session = PathSession {
        raw_unknown: raw_unknown_of(&originals),
        root,
        originals,
        original_bytes,
        sources,
    };
    let dto = session_dto(&session);
    *state.inner.lock().map_err(|e| e.to_string())? = Some(session);
    Ok(dto)
}

fn backup_dir(root: &Path) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    root.join("gta-studio-backups").join("paths").join(stamp.to_string())
}

/// Write the edited network. Only areas whose bytes changed are written. `target` is `img`
/// (replace the entries in models/gta3.img, after backing up the old ones) or `modloader`
/// (modloader/gta-studio/gta3.img/nodesN.dat).
#[tauri::command]
pub fn path_editor_save(
    graph: PathGraph,
    target: String,
    state: State<'_, PathEditorState>,
    img_state: State<'_, ImgState>,
) -> Result<PathEditorSaveDto, String> {
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Abra o editor de paths antes de salvar.".to_string())?;
    let to_img = match target.as_str() {
        "img" => true,
        "modloader" => false,
        other => return Err(format!("Destino desconhecido '{other}' (use img ou modloader).")),
    };

    let mut graph = graph;
    graph.normalize_flood_fill();
    let files = graph.to_files(&session.originals, &session.raw_unknown)?;
    let mut changed: Vec<(usize, Vec<u8>)> = Vec::new();
    for (area, f) in files.iter().enumerate() {
        if f.nodes.is_empty() && session.originals[area].is_none() {
            continue;
        }
        let bytes = write_nodes_dat(f).map_err(|e| format!("nodes{area}.dat: {e}"))?;
        if session.original_bytes[area].as_deref() != Some(bytes.as_slice()) {
            changed.push((area, bytes));
        }
    }
    if changed.is_empty() {
        return Ok(PathEditorSaveDto {
            written: Vec::new(),
            changed_areas: Vec::new(),
            warnings: Vec::new(),
            summary: "Nenhuma alteração para salvar.".into(),
            modloader_installed: is_modloader_installed(&session.root),
            reloaded: session_dto(session),
        });
    }

    let root = session.root.clone();
    let root_str = root.display().to_string();
    let mut written = Vec::new();
    let mut warnings = Vec::new();
    let mut targets = Vec::new();

    if to_img {
        let img_path = root.join("models").join("gta3.img");
        let backups = backup_dir(&root);
        std::fs::create_dir_all(&backups)
            .map_err(|e| format!("Falha ao criar a pasta de backup {}: {e}", backups.display()))?;
        // Use the IMG Explorer's handle when it has gta3.img open, so its entry table stays valid.
        let mut img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let shared = img_guard
            .as_ref()
            .is_some_and(|a| a.img_path == img_path);
        let mut own = if shared {
            None
        } else {
            Some(ImgArchive::open(&img_path).map_err(|e| format!("Falha ao abrir {}: {e}", img_path.display()))?)
        };
        let archive: &mut ImgArchive = match own.as_mut() {
            Some(a) => a,
            None => img_guard.as_mut().ok_or_else(|| "gta3.img não está aberto.".to_string())?,
        };
        for (area, bytes) in &changed {
            let name = format!("nodes{area}.dat");
            crate::commands::backup_commands::before_write_img_entry(Some(&root_str), archive, &name)?;
            if let Some(idx) = archive.find_by_name(&name) {
                let old = archive.read_entry_bytes(idx).map_err(|e| e.to_string())?;
                std::fs::write(backups.join(&name), &old)
                    .map_err(|e| format!("Falha ao fazer backup de {name}: {e}"))?;
                archive.replace_entry(idx, bytes).map_err(|e| e.to_string())?;
            } else {
                archive.add_entry(&name, bytes).map_err(|e| e.to_string())?;
            }
            written.push(format!("gta3.img → {name}"));
            if targets.len() < 12 {
                targets.push(make_img_entry_target(&img_path, &name));
            }
            if session.sources[*area].kind == "modloader" {
                warnings.push(format!(
                    "{name}: o jogo usa a versão do ModLoader ({}), então a mudança no gta3.img só vale sem esse mod.",
                    session.sources[*area].label
                ));
            }
        }
        warnings.push(format!("Backup dos arquivos originais em {}", backups.display()));
    } else {
        let ml_root = gta_studio_ml_root(&root);
        for (area, bytes) in &changed {
            let name = format!("nodes{area}.dat");
            let dest = join_rel(&ml_root, &resolve_img_entry_modloader_rel("gta3.img", &name));
            written.push(write_ml_file(&root, &dest, bytes)?);
            if targets.len() < 12 {
                targets.push(make_file_target(&dest));
            }
        }
        invalidate_modloader_index();
        // A higher-priority mod may still win over modloader/gta-studio.
        for (area, _) in &changed {
            let name = format!("nodes{area}.dat");
            if let Some(winner) = modloader_files_named(&root_str, &name).into_iter().next() {
                if !winner.mod_folder.eq_ignore_ascii_case("gta-studio") {
                    warnings.push(format!(
                        "{name}: o mod '{}' tem prioridade maior e continua sendo o usado pelo jogo.",
                        winner.mod_folder
                    ));
                }
            }
        }
        if !is_modloader_installed(&root) {
            warnings.push("O ModLoader não está instalado nesta pasta do GTA: o jogo não vai ler esses arquivos.".into());
        }
    }

    // The saved state becomes the new baseline.
    let ml_dest_root = gta_studio_ml_root(&root);
    for (area, bytes) in &changed {
        let f = parse_nodes_dat(bytes).map_err(|e| format!("nodes{area}.dat gravado não relê: {e}"))?;
        session.originals[*area] = Some(f);
        session.original_bytes[*area] = Some(bytes.clone());
        let name = format!("nodes{area}.dat");
        let src = &mut session.sources[*area];
        if to_img {
            if src.kind != "modloader" {
                src.kind = "img".into();
                src.label = format!("gta3.img → {name}");
            }
        } else {
            src.kind = "modloader".into();
            src.label = format!("ModLoader · gta-studio · {name}");
            src.location = Some(
                join_rel(&ml_dest_root, &resolve_img_entry_modloader_rel("gta3.img", &name))
                    .display()
                    .to_string(),
            );
        }
        src.node_count = session.originals[*area].as_ref().map_or(0, |f| f.nodes.len());
    }
    session.raw_unknown = raw_unknown_of(&session.originals);

    let changed_areas: Vec<u16> = changed.iter().map(|(a, _)| *a as u16).collect();
    let summary = format!(
        "{} área(s) de paths salvas {}",
        changed_areas.len(),
        if to_img { "no gta3.img" } else { "no ModLoader (modloader/gta-studio/gta3.img/)" }
    );
    record_change(
        Some(&root_str),
        "paths",
        if to_img { "Salvar paths no gta3.img" } else { "Salvar paths no ModLoader" },
        summary.clone(),
        Some(written.join(", ")),
        !to_img,
        targets,
    );
    Ok(PathEditorSaveDto {
        written,
        changed_areas,
        warnings,
        summary,
        modloader_installed: is_modloader_installed(&root),
        reloaded: session_dto(session),
    })
}
