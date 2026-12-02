use crate::gxt::GxtTable;
use crate::img::ImgArchive;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelCategory {
    Ped,
    Vehicle,
    Weapon,
    VehMod,
    Object,
    TimeObject,
    AnimObject,
    Hier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GtaGame {
    GtaSa,
    GtaVc,
    Gta3,
    Unknown,
}

impl GtaGame {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::GtaSa => "GTA San Andreas",
            Self::GtaVc => "GTA Vice City",
            Self::Gta3 => "GTA III",
            Self::Unknown => "GTA Desconhecido",
        }
    }
}

/// Unified model catalog record covering all 8 GTA IDE sections (`objs`, `tobj`, `anim`, `cars`, `peds`, `weap`, `hier`, `txdp`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogModel {
    pub id: u32,
    pub category: ModelCategory,
    pub model_name: String,
    pub txd_name: String,
    pub game_display_name: Option<String>,
    pub source_ide: String,
    /// Map region code derived from the defining `.ide` (e.g. `LAn`, `LAe`, `SFn`, `vegasE`, `vehicles`).
    pub region: String,
    /// Macro geographic zone (e.g. `Los Santos (LA)`, `San Fierro (SF)`, `Las Venturas (Vegas)`).
    pub macro_zone: String,
    /// Regions where this model is placed/instantiated via `.ipl` (text & binary `*_stream*.ipl`).
    pub ipl_regions: Vec<String>,
    /// Total placement instances observed across `.ipl` files.
    pub ipl_instance_count: usize,
    // Optional category-specific metadata
    pub draw_distance: Option<f32>,
    pub flags: Option<u32>,
    pub time_on: Option<u8>,
    pub time_off: Option<u8>,
    pub anim_file: Option<String>,
    pub anim_group: Option<String>,
    pub ped_type: Option<String>,
    pub veh_type: Option<String>,
    pub handling_id: Option<String>,
    pub veh_class: Option<String>,
    pub wheel_scale: Option<f32>,
}

/// TXD usage entry inside a map region.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionTxdEntry {
    pub txd_name: String,
    pub dff_count: usize,
}

/// Summary of a GTA map/asset region aggregated from `.ide` and `.ipl` files (e.g. `LAn`, `LAe`, `SFn`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionSummary {
    pub id: String,
    pub label: String,
    pub macro_zone: String,
    pub source_ide: Option<String>,
    /// Models defined directly in this region's `.ide`.
    pub ide_model_count: usize,
    /// Distinct models placed in this region's `.ipl` (text + binary stream IPLs).
    pub ipl_model_count: usize,
    /// Total unique DFFs belonging to this region (IDE ∪ IPL).
    pub total_unique_models: usize,
    /// Unique TXDs referenced by models in this region, sorted by DFF count desc then name.
    pub txds: Vec<RegionTxdEntry>,
}

/// Standalone file discovered in the global GTA game folder (`.img`, `.txd` outside IMGs, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameFileEntry {
    pub name: String,
    pub rel_path: String,
    pub abs_path: String,
    pub size_bytes: u64,
}

/// Animation `.ifp` archive discovered either directly in the GTA folder (`anim/ped.ifp`)
/// or inside one of the game's `.img` archives (`anim/anim.img`, `models/gta3.img`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameIfpEntry {
    pub name: String,
    pub source_label: String,
    pub file_path: Option<String>,
    pub img_path: Option<String>,
    pub entry_name: Option<String>,
    pub size_bytes: u64,
}

/// Complete indexed catalog (either dynamically loaded from a GTA folder or built-in offline SA database).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameCatalog {
    pub game: GtaGame,
    pub game_name: String,
    pub is_offline_fallback: bool,
    pub root_dir: Option<String>,
    pub models: Vec<CatalogModel>,
    /// Aggregated map/asset regions from `.ide` and `.ipl` files.
    pub regions: Vec<RegionSummary>,
    /// `txdp` inheritance map: `child_txd_lower -> parent_txd_name`.
    pub txd_parents: HashMap<String, String>,
    /// Discovered `.img` archive paths (relative or absolute when loaded from a GTA folder).
    pub img_paths: Vec<String>,
    /// Rich `.img` file entries discovered in the global GTA game folder (for IMG Explorer root view).
    pub img_files: Vec<GameFileEntry>,
    /// Loose `.txd` files located outside `.img` archives (e.g. `models/hud.txd`, `models/generic/vehicle.txd`).
    pub standalone_txds: Vec<GameFileEntry>,
    /// All `.ifp` animation archives available in the game (both loose `anim/ped.ifp` and inside `anim/anim.img`/`gta3.img`).
    pub ifp_entries: Vec<GameIfpEntry>,
    /// Discovered `.col` file paths.
    pub col_paths: Vec<String>,
    /// Discovered `.ipl` file paths.
    pub ipl_paths: Vec<String>,
    pub ide_files_loaded: usize,
    pub ipl_files_indexed: usize,
    pub gxt_entries_loaded: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxdRelationInfo {
    pub txd_name: String,
    /// Full inheritance chain starting at `txd_name` -> `txdp` parents -> shared fallbacks (`vehicle`, `generic`, `particle`).
    pub parent_chain: Vec<String>,
    /// All models in the catalog that reference this TXD directly.
    pub referencing_models: Vec<CatalogModel>,
}

impl GameCatalog {
    /// Empty catalog used until the user connects a GTA San Andreas folder. GTA Studio ships no
    /// game data of its own: every model, name and text comes from the user's installed copy.
    pub fn empty() -> Self {
        Self {
            game: GtaGame::GtaSa,
            game_name: "GTA San Andreas (pasta do jogo não conectada)".to_string(),
            is_offline_fallback: true,
            root_dir: None,
            models: Vec::new(),
            regions: Vec::new(),
            txd_parents: HashMap::new(),
            img_paths: Vec::new(),
            img_files: Vec::new(),
            standalone_txds: Vec::new(),
            ifp_entries: Vec::new(),
            col_paths: Vec::new(),
            ipl_paths: Vec::new(),
            ide_files_loaded: 0,
            ipl_files_indexed: 0,
            gxt_entries_loaded: 0,
        }
    }

    /// Auto-detect and dynamically index a full GTA III / Vice City / San Andreas installation folder
    /// following Sanny Builder 4's exact manifest rule (`default.dat` + `gta.dat` + `american.gxt`).
    pub fn load_from_gta_dir(root: &Path) -> Result<Self, String> {
        let data_dir = root.join("data");
        let (game, dat_files, direct_ides): (GtaGame, Vec<PathBuf>, Vec<PathBuf>) =
            if data_dir.join("gta.dat").exists() {
                (
                    GtaGame::GtaSa,
                    vec![data_dir.join("default.dat"), data_dir.join("gta.dat")],
                    vec![],
                )
            } else if data_dir.join("gta_vc.dat").exists() {
                (
                    GtaGame::GtaVc,
                    vec![data_dir.join("default.dat"), data_dir.join("gta_vc.dat")],
                    vec![data_dir.join("default.ide")],
                )
            } else if data_dir.join("gta3.dat").exists() {
                (
                    GtaGame::Gta3,
                    vec![data_dir.join("default.dat"), data_dir.join("gta3.dat")],
                    vec![data_dir.join("default.ide")],
                )
            } else {
                return Err(format!(
                    "Pasta GTA inválida: não encontrado data/gta.dat, data/gta_vc.dat nem data/gta3.dat em {}",
                    root.display()
                ));
            };

        let gxt_path = root.join("text").join("american.gxt");
        let gxt = if gxt_path.exists() {
            GxtTable::from_file(&gxt_path).unwrap_or_default()
        } else {
            GxtTable::default()
        };

        let mut ide_paths = Vec::new();
        let mut img_paths = Vec::new();
        let mut col_paths = Vec::new();
        let mut ipl_paths = Vec::new();
        let mut seen_ides = HashSet::new();
        let mut seen_img_keys = HashSet::new();
        let mut seen_col_keys = HashSet::new();
        let mut seen_ipl_keys = HashSet::new();

        for p in direct_ides {
            if p.exists() && seen_ides.insert(normalize_path_key(&p)) {
                ide_paths.push(p);
            }
        }

        // Standard default GTA IMG archives (including anim/anim.img & anim/cuts.img!)
        for std_img in [
            "models/gta3.img",
            "models/gta_int.img",
            "models/player.img",
            "models/cutscene.img",
            "models/txd.img",
            "anim/anim.img",
            "anim/cuts.img",
        ] {
            let p = join_rel_normalized(root, std_img);
            if p.exists() && seen_img_keys.insert(normalize_path_key(&p)) {
                img_paths.push(p.display().to_string());
            }
        }

        for dat in dat_files {
            if !dat.exists() {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&dat) else {
                continue;
            };
            for raw_line in text.lines() {
                let line = raw_line.split('#').next().unwrap_or("").trim();
                if line.is_empty() {
                    continue;
                }
                let mut parts = line.splitn(2, char::is_whitespace);
                let Some(directive) = parts.next() else {
                    continue;
                };
                let Some(rel_raw) = parts.next().map(str::trim) else {
                    continue;
                };
                let resolved = join_rel_normalized(root, rel_raw);

                match directive.to_ascii_uppercase().as_str() {
                    "IDE" => {
                        if resolved.exists() && seen_ides.insert(normalize_path_key(&resolved)) {
                            ide_paths.push(resolved);
                        }
                    }
                    "IMG" => {
                        if resolved.exists() && seen_img_keys.insert(normalize_path_key(&resolved)) {
                            img_paths.push(resolved.display().to_string());
                        }
                    }
                    "COLFILE" => {
                        // Format: `COLFILE 0 MODELS\COLL\GENERIC.COL`
                        let col_rel = rel_raw
                            .split_whitespace()
                            .last()
                            .unwrap_or(rel_raw);
                        let col_p = join_rel_normalized(root, col_rel);
                        if col_p.exists() && seen_col_keys.insert(normalize_path_key(&col_p)) {
                            col_paths.push(col_p.display().to_string());
                        }
                    }
                    "IPL" => {
                        if resolved.exists() && seen_ipl_keys.insert(normalize_path_key(&resolved)) {
                            ipl_paths.push(resolved.display().to_string());
                        }
                    }
                    _ => {}
                }
            }
        }

        let mut models = Vec::with_capacity(4096);
        let mut txd_parents = HashMap::new();
        let mut ide_loaded = 0usize;

        for ide_path in &ide_paths {
            let Ok(bytes) = std::fs::read(ide_path) else {
                continue;
            };
            let content = String::from_utf8_lossy(&bytes);
            let rel_label = ide_path
                .strip_prefix(root)
                .unwrap_or(ide_path)
                .display()
                .to_string()
                .replace('\\', "/");
            let is_veh_mods = rel_label.to_ascii_lowercase().contains("veh_mods");
            parse_ide_content(
                &content,
                &rel_label,
                is_veh_mods,
                &gxt,
                &mut models,
                &mut txd_parents,
            );
            ide_loaded += 1;
        }

        models.sort_by_key(|m| m.id);

        // Discover extra loose `.img`, `.txd`, and `.ifp` files inside standard GTA subfolders
        let mut standalone_txds = Vec::new();
        let mut ifp_entries = Vec::new();
        let mut seen_txd_keys = HashSet::new();
        let mut seen_ifp_keys = HashSet::new();

        for sub in ["models", "anim", "txd", "data"] {
            let sub_dir = root.join(sub);
            if sub_dir.exists() {
                scan_game_assets_recursive(
                    root,
                    &sub_dir,
                    &mut img_paths,
                    &mut seen_img_keys,
                    &mut standalone_txds,
                    &mut seen_txd_keys,
                    &mut ifp_entries,
                    &mut seen_ifp_keys,
                );
            }
        }

        // Build rich metadata list for all discovered `.img` archives + index `.ifp` inside IMGs
        let mut img_files = Vec::new();
        for p_str in &img_paths {
            let p = Path::new(p_str);
            let name = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| p_str.clone());
            let rel_path = p
                .strip_prefix(root)
                .unwrap_or(p)
                .display()
                .to_string()
                .replace('\\', "/");
            let size_bytes = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            img_files.push(GameFileEntry {
                name: name.clone(),
                rel_path: rel_path.clone(),
                abs_path: p_str.clone(),
                size_bytes,
            });

            // Also list `.ifp` files inside this IMG (e.g. anim/anim.img, models/gta3.img)
            if let Ok(arc) = ImgArchive::open(p) {
                for e in &arc.entries {
                    if e.name.to_ascii_lowercase().ends_with(".ifp") {
                        ifp_entries.push(GameIfpEntry {
                            name: e.name.clone(),
                            source_label: format!("IMG:{rel_path}"),
                            file_path: None,
                            img_path: Some(p_str.clone()),
                            entry_name: Some(e.name.clone()),
                            size_bytes: e.size_bytes,
                        });
                    }
                }
            }
        }

        img_files.sort_by(|a, b| a.rel_path.to_ascii_lowercase().cmp(&b.rel_path.to_ascii_lowercase()));
        standalone_txds.sort_by(|a, b| a.rel_path.to_ascii_lowercase().cmp(&b.rel_path.to_ascii_lowercase()));
        // Put loose `ped.ifp` / disk IFPs first, then IMG IFPs alphabetically
        ifp_entries.sort_by(|a, b| {
            let a_disk = a.file_path.is_some();
            let b_disk = b.file_path.is_some();
            b_disk
                .cmp(&a_disk)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });

        // Index text IPLs from gta.dat + binary stream IPLs (`*_stream*.ipl`) inside discovered IMGs
        let ipl_files_indexed = index_ipl_regions(&mut models, &ipl_paths, &img_paths);
        let regions = build_region_summaries(&models);

        Ok(Self {
            game,
            game_name: game.display_name().to_string(),
            is_offline_fallback: false,
            root_dir: Some(root.display().to_string()),
            models,
            regions,
            txd_parents,
            img_paths,
            img_files,
            standalone_txds,
            ifp_entries,
            col_paths,
            ipl_paths,
            ide_files_loaded: ide_loaded,
            ipl_files_indexed,
            gxt_entries_loaded: gxt.len(),
        })
    }

    /// Resolve `txdp` parent chain + all models referencing `txd_name`.
    pub fn resolve_txd_relations(&self, txd_name: &str) -> TxdRelationInfo {
        let clean = txd_name
            .trim()
            .trim_end_matches(".txd")
            .trim_end_matches(".TXD")
            .to_string();
        let lower = clean.to_ascii_lowercase();

        let mut parent_chain = vec![clean.clone()];
        let mut cursor = lower.clone();
        let mut visited = HashSet::new();
        visited.insert(cursor.clone());

        while let Some(parent) = self.txd_parents.get(&cursor) {
            let pl = parent.to_ascii_lowercase();
            if !visited.insert(pl.clone()) {
                break;
            }
            parent_chain.push(parent.clone());
            cursor = pl;
        }

        let referencing_models: Vec<CatalogModel> = self
            .models
            .iter()
            .filter(|m| m.txd_name.eq_ignore_ascii_case(&clean))
            .cloned()
            .collect();

        TxdRelationInfo {
            txd_name: clean,
            parent_chain,
            referencing_models,
        }
    }

    /// Build an `id -> model_name` lookup table (used to enrich binary IPL decompilation!).
    pub fn id_to_name_map(&self) -> HashMap<u32, String> {
        self.models
            .iter()
            .map(|m| (m.id, m.model_name.clone()))
            .collect()
    }
}

fn join_rel_normalized(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for seg in rel.split(['/', '\\']) {
        if !seg.is_empty() && seg != "." {
            out.push(seg);
        }
    }
    out
}

fn normalize_path_key(p: &Path) -> String {
    let raw = std::fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let mut collapsed = String::with_capacity(trimmed.len());
    let mut prev_slash = false;
    for ch in trimmed.chars() {
        if ch == '/' {
            if !prev_slash {
                collapsed.push('/');
            }
            prev_slash = true;
        } else {
            collapsed.push(ch.to_ascii_lowercase());
            prev_slash = false;
        }
    }
    collapsed
}

fn scan_game_assets_recursive(
    root: &Path,
    dir: &Path,
    img_paths: &mut Vec<String>,
    seen_img_keys: &mut HashSet<String>,
    standalone_txds: &mut Vec<GameFileEntry>,
    seen_txd_keys: &mut HashSet<String>,
    ifp_entries: &mut Vec<GameIfpEntry>,
    seen_ifp_keys: &mut HashSet<String>,
) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            scan_game_assets_recursive(
                root,
                &p,
                img_paths,
                seen_img_keys,
                standalone_txds,
                seen_txd_keys,
                ifp_entries,
                seen_ifp_keys,
            );
            continue;
        }
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        if !matches!(ext.as_str(), "img" | "txd" | "ifp") {
            continue;
        }

        let key = normalize_path_key(&p);
        let abs_path = p.display().to_string();
        let name = p
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| abs_path.clone());
        let rel_path = p
            .strip_prefix(root)
            .unwrap_or(&p)
            .display()
            .to_string()
            .replace('\\', "/");
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);

        match ext.as_str() {
            "img" => {
                if seen_img_keys.insert(key) {
                    img_paths.push(abs_path);
                }
            }
            "txd" => {
                if seen_txd_keys.insert(key) {
                    standalone_txds.push(GameFileEntry {
                        name,
                        rel_path,
                        abs_path,
                        size_bytes,
                    });
                }
            }
            "ifp" => {
                if seen_ifp_keys.insert(key) {
                    ifp_entries.push(GameIfpEntry {
                        name,
                        source_label: rel_path,
                        file_path: Some(abs_path),
                        img_path: None,
                        entry_name: None,
                        size_bytes,
                    });
                }
            }
            _ => {}
        }
    }
}

pub fn classify_region(source_ide: &str) -> (String, String) {
    let norm = source_ide.replace('\\', "/");
    let file_stem = Path::new(&norm)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| norm.clone());
    let lower_path = norm.to_ascii_lowercase();
    let lower_stem = file_stem.to_ascii_lowercase();

    let macro_zone = if lower_path.contains("/la/")
        || lower_stem.starts_with("lan")
        || lower_stem.starts_with("lae")
        || lower_stem.starts_with("las")
        || lower_stem.starts_with("law")
        || lower_stem.starts_with("lahills")
        || lower_stem.starts_with("laxref")
    {
        "Los Santos (LA)"
    } else if lower_path.contains("/sf/")
        || lower_stem.starts_with("sfn")
        || lower_stem.starts_with("sfe")
        || lower_stem.starts_with("sfs")
        || lower_stem.starts_with("sfw")
        || lower_stem.starts_with("sfxref")
    {
        "San Fierro (SF)"
    } else if lower_path.contains("/vegas/")
        || lower_stem.starts_with("vegas")
        || lower_stem.starts_with("vegaxref")
    {
        "Las Venturas (Vegas)"
    } else if lower_path.contains("/country/")
        || lower_stem.starts_with("country")
        || lower_stem.starts_with("countn")
        || lower_stem.starts_with("counxref")
    {
        "Country / Deserto"
    } else if lower_path.contains("/interior/")
        || lower_stem.starts_with("int_")
        || lower_stem.starts_with("gen_int")
        || lower_stem == "props"
        || lower_stem == "props2"
        || lower_stem == "interior"
    {
        "Interiores"
    } else if lower_path.contains("/generic/") || lower_path.contains("/leveldes/") {
        "Genéricos & Mapa"
    } else if matches!(
        lower_stem.as_str(),
        "peds" | "vehicles" | "default" | "veh_mods"
    ) {
        "Base (Peds / Veículos / Armas)"
    } else if lower_path.contains("/maps/") {
        // GTA III / Vice City / Custom Maps: derive from parent folder under data/maps/<zone>/
        let parts: Vec<&str> = norm.split('/').collect();
        if let Some(pos) = parts.iter().position(|p| p.eq_ignore_ascii_case("maps")) {
            if let Some(sub) = parts.get(pos + 1) {
                if !sub.contains('.') {
                    return (file_stem, format!("Mapa ({sub})"));
                }
            }
        }
        "Mapa"
    } else {
        "Outros"
    };

    (file_stem, macro_zone.to_string())
}

fn friendly_region_label(region_id: &str) -> String {
    match region_id.to_ascii_lowercase().as_str() {
        "lan" => "LAn — Los Santos Norte".into(),
        "lan2" => "LAn2 — Los Santos Norte 2".into(),
        "lae" => "LAe — Los Santos Leste".into(),
        "lae2" => "LAe2 — Los Santos Leste 2".into(),
        "las" => "LAs — Los Santos Sul".into(),
        "las2" => "LAs2 — Los Santos Sul 2".into(),
        "law" => "LAw — Los Santos Oeste".into(),
        "law2" => "LAw2 — Los Santos Oeste 2".into(),
        "lahills" => "LAhills — Vinewood / Hills".into(),
        "laxref" => "LAxref — Referências LA".into(),
        "sfn" => "SFn — San Fierro Norte".into(),
        "sfe" => "SFe — San Fierro Leste".into(),
        "sfse" => "SFSe — San Fierro Sudeste".into(),
        "sfw" => "SFw — San Fierro Oeste".into(),
        "sfxref" => "SFxref — Referências SF".into(),
        "vegasn" => "vegasN — Las Venturas Norte".into(),
        "vegase" => "vegasE — Las Venturas Leste".into(),
        "vegass" => "vegasS — Las Venturas Sul".into(),
        "vegasw" => "vegasW — Las Venturas Oeste".into(),
        "vegaxref" => "vegaxref — Referências Vegas".into(),
        "countryn" => "countryN — Deserto / Bone County".into(),
        "countn2" => "countn2 — Tierra Robada / Norte".into(),
        "countrys" => "countryS — Flint / Whetstone".into(),
        "countrye" => "countryE — Red County Leste".into(),
        "countryw" => "countryW — Whetstone / Angel Pine".into(),
        "counxref" => "counxref — Referências Country".into(),
        "vehicles" => "vehicles — Veículos".into(),
        "peds" => "peds — Pedestres".into(),
        "default" => "default — Armas & Base".into(),
        "veh_mods" => "veh_mods — Peças de Tuning".into(),
        _ => region_id.to_string(),
    }
}

/// Extract `model_id`s from a text IPL's `inst` section.
fn extract_text_ipl_model_ids(content: &str, out_counts: &mut HashMap<u32, usize>) {
    let mut in_inst = false;
    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower == "inst" {
            in_inst = true;
            continue;
        }
        if lower == "end" {
            in_inst = false;
            continue;
        }
        if in_inst {
            if let Some(first) = line.split(',').next() {
                if let Ok(id) = first.trim().parse::<u32>() {
                    *out_counts.entry(id).or_insert(0) += 1;
                }
            }
        }
    }
}

/// Extract `model_id`s from a binary IPL (`bnry`) `inst` block (40 bytes per instance, model_id at offset +28).
fn extract_binary_ipl_model_ids(bytes: &[u8], out_counts: &mut HashMap<u32, usize>) {
    if bytes.len() < 76 || &bytes[0..4] != b"bnry" {
        return;
    }
    let num_inst = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let inst_off = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]) as usize;
    for i in 0..num_inst {
        let base = inst_off.saturating_add(i * 40);
        if base + 32 > bytes.len() {
            break;
        }
        let id = u32::from_le_bytes([
            bytes[base + 28],
            bytes[base + 29],
            bytes[base + 30],
            bytes[base + 31],
        ]);
        *out_counts.entry(id).or_insert(0) += 1;
    }
}

/// Normalize an IPL filename (e.g. `lan_stream0.ipl`, `LAn.ipl`) to its canonical IDE region ID (e.g. `LAn`).
fn canonical_ipl_region_name(file_stem: &str, canonical_by_lower: &HashMap<String, String>) -> String {
    let lower = file_stem.to_ascii_lowercase();
    let base = lower
        .split("_stream")
        .next()
        .unwrap_or(&lower)
        .trim_end_matches('_');
    if let Some(canon) = canonical_by_lower.get(base) {
        return canon.clone();
    }
    if let Some(canon) = canonical_by_lower.get(&lower) {
        return canon.clone();
    }
    // Preserve original casing if not matched to an IDE region
    file_stem
        .split("_stream")
        .next()
        .unwrap_or(file_stem)
        .to_string()
}

fn index_ipl_regions(
    models: &mut [CatalogModel],
    ipl_paths: &[String],
    img_paths: &[String],
) -> usize {
    let mut canonical_by_lower: HashMap<String, String> = HashMap::new();
    for m in models.iter() {
        canonical_by_lower
            .entry(m.region.to_ascii_lowercase())
            .or_insert_with(|| m.region.clone());
    }

    // region_id -> (model_id -> placement_count)
    let mut region_placements: HashMap<String, HashMap<u32, usize>> = HashMap::new();
    let mut indexed_files = 0usize;

    // 1. Text / binary IPL files referenced by gta.dat
    for p_str in ipl_paths {
        let p = Path::new(p_str);
        let Ok(bytes) = std::fs::read(p) else {
            continue;
        };
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem.is_empty() {
            continue;
        }
        let region_id = canonical_ipl_region_name(&stem, &canonical_by_lower);
        let map = region_placements.entry(region_id).or_default();
        if bytes.starts_with(b"bnry") {
            extract_binary_ipl_model_ids(&bytes, map);
        } else {
            let text = String::from_utf8_lossy(&bytes);
            extract_text_ipl_model_ids(&text, map);
        }
        indexed_files += 1;
    }

    // 2. Binary stream IPLs (`*_stream*.ipl`) inside discovered IMGs (e.g. `gta3.img`, `gta_int.img`)
    for img_path in img_paths {
        let Ok(archive) = ImgArchive::open(Path::new(img_path)) else {
            continue;
        };
        for (idx, entry) in archive.entries.iter().enumerate() {
            if !entry.name.to_ascii_lowercase().ends_with(".ipl") {
                continue;
            }
            let Ok(bytes) = archive.read_entry_bytes(idx) else {
                continue;
            };
            let stem = Path::new(&entry.name)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let region_id = canonical_ipl_region_name(&stem, &canonical_by_lower);
            let map = region_placements.entry(region_id).or_default();
            if bytes.starts_with(b"bnry") {
                extract_binary_ipl_model_ids(&bytes, map);
            } else {
                let text = String::from_utf8_lossy(&bytes);
                extract_text_ipl_model_ids(&text, map);
            }
            indexed_files += 1;
        }
    }

    // Map placements back onto each CatalogModel
    let mut model_regions: HashMap<u32, BTreeSet<String>> = HashMap::new();
    let mut model_totals: HashMap<u32, usize> = HashMap::new();
    for (region_id, counts) in region_placements {
        for (id, cnt) in counts {
            model_regions.entry(id).or_default().insert(region_id.clone());
            *model_totals.entry(id).or_insert(0) += cnt;
        }
    }

    for m in models.iter_mut() {
        if let Some(regs) = model_regions.get(&m.id) {
            m.ipl_regions = regs.iter().cloned().collect();
        }
        if let Some(&tot) = model_totals.get(&m.id) {
            m.ipl_instance_count = tot;
        }
    }

    indexed_files
}

fn build_region_summaries(models: &[CatalogModel]) -> Vec<RegionSummary> {
    struct Acc {
        id: String,
        macro_zone: String,
        source_ide: Option<String>,
        ide_ids: HashSet<u32>,
        ipl_ids: HashSet<u32>,
        all_ids: HashSet<u32>,
        txd_counts: HashMap<String, (String, HashSet<u32>)>,
    }

    let mut by_region: BTreeMap<String, Acc> = BTreeMap::new();

    // First register all IDE-defined regions
    for m in models {
        let key = m.region.to_ascii_lowercase();
        let entry = by_region.entry(key).or_insert_with(|| Acc {
            id: m.region.clone(),
            macro_zone: m.macro_zone.clone(),
            source_ide: Some(m.source_ide.clone()),
            ide_ids: HashSet::new(),
            ipl_ids: HashSet::new(),
            all_ids: HashSet::new(),
            txd_counts: HashMap::new(),
        });
        entry.ide_ids.insert(m.id);
        entry.all_ids.insert(m.id);
        let txd_l = m.txd_name.to_ascii_lowercase();
        entry
            .txd_counts
            .entry(txd_l)
            .or_insert_with(|| (m.txd_name.clone(), HashSet::new()))
            .1
            .insert(m.id);
    }

    // Also aggregate IPL placements into each target region
    for m in models {
        for ipl_reg in &m.ipl_regions {
            let key = ipl_reg.to_ascii_lowercase();
            let entry = by_region.entry(key).or_insert_with(|| {
                let (reg_id, zone) = classify_region(ipl_reg);
                Acc {
                    id: reg_id,
                    macro_zone: zone,
                    source_ide: None,
                    ide_ids: HashSet::new(),
                    ipl_ids: HashSet::new(),
                    all_ids: HashSet::new(),
                    txd_counts: HashMap::new(),
                }
            });
            entry.ipl_ids.insert(m.id);
            entry.all_ids.insert(m.id);
            let txd_l = m.txd_name.to_ascii_lowercase();
            entry
                .txd_counts
                .entry(txd_l)
                .or_insert_with(|| (m.txd_name.clone(), HashSet::new()))
                .1
                .insert(m.id);
        }
    }

    let mut summaries: Vec<RegionSummary> = by_region
        .into_values()
        .map(|acc| {
            let mut txds: Vec<RegionTxdEntry> = acc
                .txd_counts
                .into_values()
                .map(|(name, ids)| RegionTxdEntry {
                    txd_name: name,
                    dff_count: ids.len(),
                })
                .collect();
            txds.sort_by(|a, b| {
                b.dff_count
                    .cmp(&a.dff_count)
                    .then_with(|| a.txd_name.to_ascii_lowercase().cmp(&b.txd_name.to_ascii_lowercase()))
            });

            RegionSummary {
                label: friendly_region_label(&acc.id),
                id: acc.id,
                macro_zone: acc.macro_zone,
                source_ide: acc.source_ide,
                ide_model_count: acc.ide_ids.len(),
                ipl_model_count: acc.ipl_ids.len(),
                total_unique_models: acc.all_ids.len(),
                txds,
            }
        })
        .collect();

    summaries.sort_by(|a, b| {
        a.macro_zone
            .cmp(&b.macro_zone)
            .then_with(|| a.id.to_ascii_lowercase().cmp(&b.id.to_ascii_lowercase()))
    });
    summaries
}

fn parse_ide_content(
    content: &str,
    source_ide: &str,
    is_veh_mods: bool,
    gxt: &GxtTable,
    out_models: &mut Vec<CatalogModel>,
    txd_parents: &mut HashMap<String, String>,
) {
    let mut section = "";
    let (region, macro_zone) = classify_region(source_ide);

    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        match lower.as_str() {
            "objs" | "tobj" | "anim" | "cars" | "peds" | "weap" | "hier" | "txdp" | "2dfx"
            | "path" => {
                section = match lower.as_str() {
                    "objs" => "objs",
                    "tobj" => "tobj",
                    "anim" => "anim",
                    "cars" => "cars",
                    "peds" => "peds",
                    "weap" => "weap",
                    "hier" => "hier",
                    "txdp" => "txdp",
                    _ => "ignored",
                };
                continue;
            }
            "end" => {
                section = "";
                continue;
            }
            _ => {}
        }

        if section.is_empty() || section == "ignored" {
            continue;
        }

        let cols: Vec<&str> = line
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();

        if section == "txdp" {
            if cols.len() >= 2 {
                txd_parents.insert(cols[0].to_ascii_lowercase(), cols[1].to_string());
            }
            continue;
        }

        if cols.len() < 3 {
            continue;
        }
        let Ok(id) = cols[0].parse::<u32>() else {
            continue;
        };
        let model_name = cols[1].to_string();
        let txd_name = cols[2].to_string();

        match section {
            "objs" => {
                // GTA SA `objs`: id, model, txd, draw_dist, flags  (GTA III/VC: id, model, txd, mesh_cnt, draw_dist..., flags)
                let (draw_dist, flags) = if cols.len() == 5 {
                    (cols[3].parse::<f32>().ok(), cols[4].parse::<u32>().ok())
                } else {
                    (
                        cols.get(4).and_then(|s| s.parse::<f32>().ok()),
                        cols.last().and_then(|s| s.parse::<u32>().ok()),
                    )
                };
                out_models.push(CatalogModel {
                    id,
                    category: if is_veh_mods {
                        ModelCategory::VehMod
                    } else {
                        ModelCategory::Object
                    },
                    model_name,
                    txd_name,
                    game_display_name: None,
                    source_ide: source_ide.to_string(),
                    region: region.clone(),
                    macro_zone: macro_zone.clone(),
                    ipl_regions: Vec::new(),
                    ipl_instance_count: 0,
                    draw_distance: draw_dist,
                    flags,
                    time_on: None,
                    time_off: None,
                    anim_file: None,
                    anim_group: None,
                    ped_type: None,
                    veh_type: None,
                    handling_id: None,
                    veh_class: None,
                    wheel_scale: None,
                });
            }
            "tobj" => {
                let len = cols.len();
                let time_on = cols.get(len.saturating_sub(2)).and_then(|s| s.parse::<u8>().ok());
                let time_off = cols.get(len.saturating_sub(1)).and_then(|s| s.parse::<u8>().ok());
                let flags = cols.get(len.saturating_sub(3)).and_then(|s| s.parse::<u32>().ok());
                let draw_dist = cols.get(3).and_then(|s| s.parse::<f32>().ok());
                out_models.push(CatalogModel {
                    id,
                    category: ModelCategory::TimeObject,
                    model_name,
                    txd_name,
                    game_display_name: None,
                    source_ide: source_ide.to_string(),
                    region: region.clone(),
                    macro_zone: macro_zone.clone(),
                    ipl_regions: Vec::new(),
                    ipl_instance_count: 0,
                    draw_distance: draw_dist,
                    flags,
                    time_on,
                    time_off,
                    anim_file: None,
                    anim_group: None,
                    ped_type: None,
                    veh_type: None,
                    handling_id: None,
                    veh_class: None,
                    wheel_scale: None,
                });
            }
            "anim" => {
                let anim_file = cols.get(3).map(|s| (*s).to_string());
                let draw_dist = cols.get(4).and_then(|s| s.parse::<f32>().ok());
                let flags = cols.get(5).and_then(|s| s.parse::<u32>().ok());
                out_models.push(CatalogModel {
                    id,
                    category: ModelCategory::AnimObject,
                    model_name,
                    txd_name,
                    game_display_name: None,
                    source_ide: source_ide.to_string(),
                    region: region.clone(),
                    macro_zone: macro_zone.clone(),
                    ipl_regions: Vec::new(),
                    ipl_instance_count: 0,
                    draw_distance: draw_dist,
                    flags,
                    time_on: None,
                    time_off: None,
                    anim_file,
                    anim_group: None,
                    ped_type: None,
                    veh_type: None,
                    handling_id: None,
                    veh_class: None,
                    wheel_scale: None,
                });
            }
            "peds" => {
                // SA: id, model, txd, pedtype, stattype, animgroup, carsmask, flags, animfile, r1, r2, ...
                let ped_type = cols.get(3).map(|s| (*s).to_string());
                let anim_group = cols.get(5).map(|s| (*s).to_string());
                let anim_file = cols
                    .get(8)
                    .filter(|s| !s.eq_ignore_ascii_case("null"))
                    .map(|s| (*s).to_string());
                out_models.push(CatalogModel {
                    id,
                    category: ModelCategory::Ped,
                    model_name,
                    txd_name,
                    game_display_name: None,
                    source_ide: source_ide.to_string(),
                    region: region.clone(),
                    macro_zone: macro_zone.clone(),
                    ipl_regions: Vec::new(),
                    ipl_instance_count: 0,
                    draw_distance: None,
                    flags: None,
                    time_on: None,
                    time_off: None,
                    anim_file,
                    anim_group,
                    ped_type,
                    veh_type: None,
                    handling_id: None,
                    veh_class: None,
                    wheel_scale: None,
                });
            }
            "cars" => {
                // SA: id, model, txd, type, handling, gamename, anims, class, frq, flags, comprules, wheelid, wheelscale_f, wheelscale_r
                let veh_type = cols.get(3).map(|s| (*s).to_string());
                let handling_id = cols.get(4).map(|s| (*s).to_string());
                let gxt_key = cols.get(5).copied().unwrap_or("");
                let game_display_name = gxt
                    .lookup(gxt_key)
                    .map(|s| s.to_string())
                    .or_else(|| (!gxt_key.is_empty()).then(|| gxt_key.to_string()));
                let anim_file = cols
                    .get(6)
                    .filter(|s| !s.eq_ignore_ascii_case("null"))
                    .map(|s| (*s).to_string());
                let veh_class = cols.get(7).map(|s| (*s).to_string());
                let wheel_scale = cols.get(12).and_then(|s| s.parse::<f32>().ok());
                out_models.push(CatalogModel {
                    id,
                    category: ModelCategory::Vehicle,
                    model_name,
                    txd_name,
                    game_display_name,
                    source_ide: source_ide.to_string(),
                    region: region.clone(),
                    macro_zone: macro_zone.clone(),
                    ipl_regions: Vec::new(),
                    ipl_instance_count: 0,
                    draw_distance: None,
                    flags: cols.get(9).and_then(|s| s.parse::<u32>().ok()),
                    time_on: None,
                    time_off: None,
                    anim_file,
                    anim_group: None,
                    ped_type: None,
                    veh_type,
                    handling_id,
                    veh_class,
                    wheel_scale,
                });
            }
            "weap" => {
                // id, model, txd, animfile, meshcnt, drawdist, flags
                let anim_file = cols
                    .get(3)
                    .filter(|s| !s.eq_ignore_ascii_case("null"))
                    .map(|s| (*s).to_string());
                let draw_dist = cols.get(5).and_then(|s| s.parse::<f32>().ok());
                let flags = cols.get(6).and_then(|s| s.parse::<u32>().ok());
                out_models.push(CatalogModel {
                    id,
                    category: ModelCategory::Weapon,
                    model_name,
                    txd_name,
                    game_display_name: None,
                    source_ide: source_ide.to_string(),
                    region: region.clone(),
                    macro_zone: macro_zone.clone(),
                    ipl_regions: Vec::new(),
                    ipl_instance_count: 0,
                    draw_distance: draw_dist,
                    flags,
                    time_on: None,
                    time_off: None,
                    anim_file,
                    anim_group: None,
                    ped_type: None,
                    veh_type: None,
                    handling_id: None,
                    veh_class: None,
                    wheel_scale: None,
                });
            }
            "hier" => {
                out_models.push(CatalogModel {
                    id,
                    category: ModelCategory::Hier,
                    model_name,
                    txd_name,
                    game_display_name: None,
                    source_ide: source_ide.to_string(),
                    region: region.clone(),
                    macro_zone: macro_zone.clone(),
                    ipl_regions: Vec::new(),
                    ipl_instance_count: 0,
                    draw_distance: None,
                    flags: None,
                    time_on: None,
                    time_off: None,
                    anim_file: None,
                    anim_group: None,
                    ped_type: None,
                    veh_type: None,
                    handling_id: None,
                    veh_class: None,
                    wheel_scale: None,
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_catalog_has_no_game_data() {
        let cat = GameCatalog::empty();
        assert!(cat.is_offline_fallback);
        assert!(cat.root_dir.is_none());
        assert!(cat.models.is_empty());
    }

    #[test]
    fn region_names_are_classified() {
        assert_eq!(classify_region("DATA/MAPS/LA/LAn.ide"), ("LAn".into(), "Los Santos (LA)".into()));
        assert_eq!(classify_region("DATA/MAPS/SF/SFn.ide"), ("SFn".into(), "San Fierro (SF)".into()));
        assert_eq!(classify_region("DATA/MAPS/vegas/vegasE.ide"), ("vegasE".into(), "Las Venturas (Vegas)".into()));
        let mut canon = HashMap::new();
        canon.insert("lan".to_string(), "LAn".to_string());
        assert_eq!(canonical_ipl_region_name("lan_stream0", &canon), "LAn");
    }

    /// Real-game check: needs `GTA_SA_DIR` pointing at an installed, unmodded GTA San Andreas
    /// (the repository ships no Rockstar files). Skipped when unset.
    #[test]
    fn installed_sa_catalog_loads_all_core_categories() {
        let Some(root) = std::env::var_os("GTA_SA_DIR") else {
            eprintln!("skipped: set GTA_SA_DIR to an installed GTA San Andreas folder");
            return;
        };
        let cat = GameCatalog::load_from_gta_dir(Path::new(&root)).expect("load GTA_SA_DIR");
        let peds = cat.models.iter().filter(|m| m.category == ModelCategory::Ped).count();
        let vehs = cat.models.iter().filter(|m| m.category == ModelCategory::Vehicle).count();
        let mods = cat.models.iter().filter(|m| m.category == ModelCategory::VehMod).count();
        let weaps = cat.models.iter().filter(|m| m.category == ModelCategory::Weapon).count();

        assert!(peds >= 276);
        assert!(vehs >= 212);
        assert!(mods >= 194);
        assert!(weaps >= 40);

        let infernus = cat.models.iter().find(|m| m.id == 411).unwrap();
        assert_eq!(infernus.model_name, "infernus");
        assert_eq!(infernus.txd_name, "infernus");
        assert_eq!(infernus.game_display_name.as_deref(), Some("Infernus"));

        // Reverse TXD lookup: `sultan` TXD is shared by Sultan car + its veh_mods tuning parts!
        let sultan_rel = cat.resolve_txd_relations("sultan");
        assert!(sultan_rel.referencing_models.len() > 5);
        assert!(cat.regions.len() >= 4);
    }

    #[test]
    fn load_from_gta_dir_deduplicates_imgs_across_separators_and_casing() {
        let tmp = std::env::temp_dir().join(format!(
            "gta_studio_dedup_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("data")).unwrap();
        std::fs::create_dir_all(tmp.join("models")).unwrap();
        std::fs::create_dir_all(tmp.join("anim")).unwrap();

        std::fs::write(
            tmp.join("data").join("gta.dat"),
            "IMG MODELS\\GTA3.IMG\nIMG MODELS\\PLAYER.IMG\nIMG models/custom.img\n",
        )
        .unwrap();
        // Minimal empty VER2 IMG header (8 bytes)
        let ver2_empty = b"VER2\x00\x00\x00\x00";
        std::fs::write(tmp.join("models").join("gta3.img"), ver2_empty).unwrap();
        std::fs::write(tmp.join("models").join("player.img"), ver2_empty).unwrap();
        std::fs::write(tmp.join("models").join("custom.img"), ver2_empty).unwrap();
        std::fs::write(tmp.join("anim").join("anim.img"), ver2_empty).unwrap();

        let cat = GameCatalog::load_from_gta_dir(&tmp).unwrap();
        let _ = std::fs::remove_dir_all(&tmp);

        assert_eq!(cat.img_files.len(), 4);
        assert_eq!(cat.img_paths.len(), 4);
        let rels: Vec<String> = cat
            .img_files
            .iter()
            .map(|f| f.rel_path.to_ascii_lowercase())
            .collect();
        assert_eq!(
            rels,
            vec![
                "anim/anim.img",
                "models/custom.img",
                "models/gta3.img",
                "models/player.img",
            ]
        );
    }
}
