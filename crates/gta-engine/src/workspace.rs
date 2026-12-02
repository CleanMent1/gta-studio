use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use gta_formats::{CatalogModel, GameCatalog, ImgArchive, ModelCategory, TxdRelationInfo};
use rw_core::{measure_dff_bounds, DffBoundsSummary};
use serde::{Deserialize, Serialize};

use crate::modloader::{get_modloader_status, ModLoaderStatus, DEFAULT_MODLOADER_FOLDER};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceStatus {
    pub gta_root: Option<String>,
    pub game_name: String,
    pub is_offline_fallback: bool,
    pub model_count: usize,
    pub region_count: usize,
    pub img_count: usize,
    pub standalone_txd_count: usize,
    pub ifp_count: usize,
    pub ide_files_loaded: usize,
    pub ipl_files_indexed: usize,
    pub gxt_entries_loaded: usize,
    pub default_mod_folder: String,
    pub allow_direct_write: bool,
    pub modloader: Option<ModLoaderStatus>,
}

/// Pure, GUI-independent GTA Studio workspace session shared by both Tauri and the MCP server.
pub struct EngineSession {
    pub gta_root: Option<PathBuf>,
    pub catalog: GameCatalog,
    pub default_mod_folder: String,
    pub allow_direct_write: bool,
    pub(crate) world_atlas: OnceLock<Arc<crate::world_atlas_service::WorldAtlas>>,
    pub(crate) road_network: OnceLock<Arc<crate::road_network_service::RoadNetwork>>,
}

impl Default for EngineSession {
    fn default() -> Self {
        Self {
            gta_root: None,
            catalog: GameCatalog::empty(),
            default_mod_folder: DEFAULT_MODLOADER_FOLDER.to_string(),
            allow_direct_write: true,
            world_atlas: OnceLock::new(),
            road_network: OnceLock::new(),
        }
    }
}

impl EngineSession {
    pub fn open_gta_folder(&mut self, root: &Path) -> Result<WorkspaceStatus, String> {
        let catalog = GameCatalog::load_from_gta_dir(root)?;
        self.gta_root = Some(root.to_path_buf());
        // Direct writes through `ensure_backup` back up into this GTA folder's store.
        gta_formats::backup_store::set_active_root(Some(root));
        self.catalog = catalog;
        self.world_atlas = OnceLock::new();
        self.road_network = OnceLock::new();
        Ok(self.status())
    }

    pub fn require_gta_root(&self) -> Result<&Path, String> {
        self.gta_root.as_deref().ok_or_else(|| {
            "Nenhuma pasta do GTA San Andreas está aberta. Chame primeiro `gta_workspace_open` com o caminho da pasta do jogo."
                .to_string()
        })
    }

    pub fn effective_mod_folder<'a>(&'a self, override_folder: Option<&'a str>) -> Option<&'a str> {
        override_folder
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(Some(self.default_mod_folder.as_str()))
    }

    pub fn status(&self) -> WorkspaceStatus {
        WorkspaceStatus {
            gta_root: self.gta_root.as_ref().map(|p| p.display().to_string()),
            game_name: self.catalog.game_name.clone(),
            is_offline_fallback: self.catalog.is_offline_fallback,
            model_count: self.catalog.models.len(),
            region_count: self.catalog.regions.len(),
            img_count: self.catalog.img_files.len(),
            standalone_txd_count: self.catalog.standalone_txds.len(),
            ifp_count: self.catalog.ifp_entries.len(),
            ide_files_loaded: self.catalog.ide_files_loaded,
            ipl_files_indexed: self.catalog.ipl_files_indexed,
            gxt_entries_loaded: self.catalog.gxt_entries_loaded,
            default_mod_folder: self.default_mod_folder.clone(),
            allow_direct_write: self.allow_direct_write,
            modloader: self.gta_root.as_deref().map(get_modloader_status),
        }
    }

    pub fn search_catalog(
        &self,
        query: Option<&str>,
        category: Option<&str>,
        region: Option<&str>,
        limit: usize,
    ) -> Vec<CatalogModel> {
        let q = query.unwrap_or("").trim().to_ascii_lowercase();
        let cat_filter = category.map(|c| c.trim().to_ascii_lowercase());
        let reg_filter = region.map(|r| r.trim().to_ascii_lowercase());
        let max_items = if limit == 0 { 50 } else { limit.min(500) };

        let mut out = Vec::new();
        for m in &self.catalog.models {
            if let Some(cf) = &cat_filter {
                let m_cat = match m.category {
                    ModelCategory::Ped => "ped",
                    ModelCategory::Vehicle => "vehicle",
                    ModelCategory::Weapon => "weapon",
                    ModelCategory::VehMod => "vehmod",
                    ModelCategory::Object => "object",
                    ModelCategory::TimeObject => "timeobject",
                    ModelCategory::AnimObject => "animobject",
                    ModelCategory::Hier => "hier",
                };
                if !m_cat.eq_ignore_ascii_case(cf) {
                    continue;
                }
            }
            if let Some(rf) = &reg_filter {
                let match_reg = m.region.to_ascii_lowercase().contains(rf)
                    || m.macro_zone.to_ascii_lowercase().contains(rf)
                    || m.ipl_regions
                        .iter()
                        .any(|r| r.to_ascii_lowercase().contains(rf));
                if !match_reg {
                    continue;
                }
            }
            if !q.is_empty() {
                let id_str = m.id.to_string();
                let matches = id_str == q
                    || m.model_name.to_ascii_lowercase().contains(&q)
                    || m.txd_name.to_ascii_lowercase().contains(&q)
                    || m.game_display_name
                        .as_deref()
                        .map(|g| g.to_ascii_lowercase().contains(&q))
                        .unwrap_or(false);
                if !matches {
                    continue;
                }
            }
            out.push(m.clone());
            if out.len() >= max_items {
                break;
            }
        }
        out
    }

    pub fn resolve_txd_relations(&self, txd_name: &str) -> TxdRelationInfo {
        self.catalog.resolve_txd_relations(txd_name)
    }

    /// Locate raw bytes of an entry (e.g. `infernus.dff`, `infernus.txd`) across loose files or indexed `.img` archives.
    pub fn find_entry_bytes(&self, entry_name: &str) -> Result<(Vec<u8>, String), String> {
        let target = entry_name.trim().to_ascii_lowercase();
        if target.is_empty() {
            return Err("Nome do arquivo/entrada vazio.".to_string());
        }

        // 1. Direct path if user passed an existing file path
        let as_path = Path::new(entry_name);
        if as_path.is_file() {
            let bytes = fs::read(as_path)
                .map_err(|e| format!("Falha ao ler {}: {e}", as_path.display()))?;
            return Ok((bytes, as_path.display().to_string()));
        }

        // 2. Standalone TXDs / loose files under gta_root
        if let Some(root) = &self.gta_root {
            for t in &self.catalog.standalone_txds {
                if t.name.eq_ignore_ascii_case(&target) {
                    let bytes = fs::read(&t.abs_path)
                        .map_err(|e| format!("Falha ao ler {}: {e}", t.abs_path))?;
                    return Ok((bytes, t.abs_path.clone()));
                }
            }
            let loose_models = root.join("models").join(&target);
            if loose_models.is_file() {
                let bytes = fs::read(&loose_models)
                    .map_err(|e| format!("Falha ao ler {}: {e}", loose_models.display()))?;
                return Ok((bytes, loose_models.display().to_string()));
            }
        }

        // 3. Search across indexed IMG archives (prioritizing gta3.img & player.img)
        let mut img_paths = self.catalog.img_paths.clone();
        img_paths.sort_by_key(|p| {
            let low = p.to_ascii_lowercase();
            if low.ends_with("gta3.img") {
                0
            } else if low.ends_with("player.img") {
                1
            } else if low.ends_with("gta_int.img") {
                2
            } else {
                3
            }
        });

        for img_path in img_paths {
            let p = Path::new(&img_path);
            if !p.is_file() {
                continue;
            }
            if let Ok(archive) = ImgArchive::open(p) {
                if let Some(idx) = archive
                    .entries
                    .iter()
                    .position(|e| e.name.eq_ignore_ascii_case(&target))
                {
                    let bytes = archive
                        .read_entry_bytes(idx)
                        .map_err(|e| format!("Falha ao ler '{target}' em {img_path}: {e}"))?;
                    return Ok((bytes, format!("{img_path}::{target}")));
                }
            }
        }

        Err(format!(
            "Arquivo '{entry_name}' não encontrado nos arquivos soltos nem nos .img indexados."
        ))
    }

    pub fn measure_model_bounds(&self, model_name: &str) -> Result<(DffBoundsSummary, String), String> {
        let dff_name = if model_name.to_ascii_lowercase().ends_with(".dff") {
            model_name.to_string()
        } else {
            format!("{model_name}.dff")
        };
        let (bytes, source) = self.find_entry_bytes(&dff_name)?;
        let bounds = measure_dff_bounds(&bytes)
            .ok_or_else(|| format!("Falha ao medir bounds de {dff_name}: geometria vazia ou inválida."))?;
        Ok((bounds, source))
    }
}
