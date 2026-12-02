use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{make_file_target, record_change};
use crate::commands::ifp_commands::IfpState;
use crate::commands::img_commands::ImgState;
use crate::commands::txd_commands::AppState;
use crate::commands::viewport_commands::ViewportState;
use gta_formats::{
    update_binary_ipl, update_ide_entry, update_text_ipl, ImgArchive, MapInstance, MapIplSource,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::State;

const MODLOADER_FOLDER_NAME: &str = "gta-studio";
const MODLOADER_OFFICIAL_ZIP_URL: &str =
    "https://github.com/thelink2012/modloader/releases/latest/download/modloader.zip";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderStatusDto {
    pub gta_root: Option<String>,
    pub modloader_installed: bool,
    pub modloader_dir_exists: bool,
    pub gta_studio_dir: Option<String>,
    pub asi_loader_detected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderSaveResult {
    pub saved_files: Vec<String>,
    pub summary: String,
    pub modloader_installed: bool,
    pub gta_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModLoaderInstallResult {
    pub installed: bool,
    pub gta_root: String,
    pub modloader_asi_path: String,
    pub asi_loader_detected: bool,
    pub message: String,
}

/// Check if `modloader.asi` is installed in the GTA root (or `scripts/modloader.asi`).
pub fn is_modloader_installed(gta_root: &Path) -> bool {
    gta_root.join("modloader.asi").is_file()
        || gta_root.join("scripts").join("modloader.asi").is_file()
}

/// Check if a common GTA SA ASI Loader DLL is present alongside the game executable.
pub fn is_asi_loader_present(gta_root: &Path) -> bool {
    for dll in [
        "vorbisFile.dll",
        "vorbisHooked.dll",
        "dinput8.dll",
        "d3d9.dll",
        "dsound.dll",
        "msvcr100.dll",
    ] {
        // Note: vanilla GTA SA ships vorbisFile.dll (~53 KB), Ultimate ASI Loader replaces it or uses dinput8/vorbisHooked
        if dll == "vorbisFile.dll" {
            if gta_root.join("vorbisHooked.dll").is_file() {
                return true;
            }
        } else if gta_root.join(dll).is_file() {
            return true;
        }
    }
    false
}

pub(crate) fn require_gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat.root_dir.clone().ok_or_else(|| {
        "Selecione primeiro a Pasta do GTA no topo antes de salvar no ModLoader.".to_string()
    })?;
    Ok(PathBuf::from(root))
}

pub(crate) fn gta_studio_ml_root(gta_root: &Path) -> PathBuf {
    gta_root.join("modloader").join(MODLOADER_FOLDER_NAME)
}

pub(crate) fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for seg in rel.split(['/', '\\']) {
        if !seg.is_empty() && seg != "." && seg != ".." {
            out.push(seg);
        }
    }
    out
}

fn display_ml_rel(gta_root: &Path, abs: &Path) -> String {
    abs.strip_prefix(gta_root)
        .unwrap_or(abs)
        .display()
        .to_string()
        .replace('\\', "/")
}

pub(crate) fn write_ml_file(gta_root: &Path, dest: &Path, bytes: &[u8]) -> Result<String, String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta {}: {e}", parent.display()))?;
    }
    std::fs::write(dest, bytes)
        .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
    Ok(display_ml_rel(gta_root, dest))
}

/// Append a unique line (e.g. `IMG ...`, `COLFILE 0 ...`, `IPL ...`, `IDE ...`) to a ModLoader readme `.txt`
/// (kept well below ModLoader's 60 KB `.txt` limit, never editing `data/gta.dat`).
fn ensure_modloader_txt_line(txt_path: &Path, line: &str) -> Result<(), String> {
    let existing = std::fs::read_to_string(txt_path).unwrap_or_default();
    let needle = line.trim().to_ascii_lowercase();
    if existing
        .lines()
        .any(|l| l.trim().to_ascii_lowercase() == needle)
    {
        return Ok(());
    }
    let mut next = existing;
    if !next.is_empty() && !next.ends_with('\n') {
        next.push_str("\r\n");
    }
    next.push_str(line.trim());
    next.push_str("\r\n");
    if let Some(parent) = txt_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(txt_path, next.as_bytes()).map_err(|e| e.to_string())
}

/// Official ModLoader v0.3.7+ routing rule for `.txd` files:
/// - `models/txd/*` (sprite TXDs) -> `modloader/gta-studio/txd/<name>.txd`
/// - `player.img` entries (clothes / `coach.txd`) -> `modloader/gta-studio/player.img/<name>.txd`
/// - `models/generic/*` (e.g. `vehicle.txd`) -> `modloader/gta-studio/models/generic/<name>.txd`
/// - loose `models/*` (e.g. `hud.txd`, `particle.txd`) -> `modloader/gta-studio/models/<name>.txd`
/// - ALL other model/IMG TXDs (`gta3.img`, `gta_int.img`, etc.) -> `modloader/gta-studio/modelos/<name>.txd`
///   (CRITICAL: NEVER inside a folder named `txd`, which ModLoader treats as sprites!)
pub fn resolve_txd_modloader_rel(
    file_name: &str,
    img_name: Option<&str>,
    disk_rel_path: Option<&str>,
) -> String {
    let clean_name = Path::new(file_name)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "custom.txd".to_string());

    if let Some(img) = img_name {
        if img.eq_ignore_ascii_case("player.img") {
            return format!("player.img/{clean_name}");
        }
        return format!("modelos/{clean_name}");
    }

    if let Some(rel) = disk_rel_path {
        let low = rel.replace('\\', "/").to_ascii_lowercase();
        if low.starts_with("models/txd/") || low.contains("/models/txd/") {
            return format!("txd/{clean_name}");
        }
        if low.starts_with("models/generic/") || low.contains("/models/generic/") {
            return format!("models/generic/{clean_name}");
        }
        if low.starts_with("models/") {
            return format!("models/{clean_name}");
        }
    }

    format!("modelos/{clean_name}")
}

/// Official ModLoader v0.3.7+ routing rule for entries extracted/saved from an `.img` archive:
/// - `player.img` -> `player.img/<entry>` (required for new clothes & `coach.dff`/`coach.txd`)
/// - `nodes*.dat` -> `<img_name>/<entry>` (required by ModLoader `std.stream`)
/// - `.ipl` -> `maps-stream/<entry>`
/// - `.ifp` -> `animacoes/<entry>`
/// - `.col` -> `colisoes/<entry>`
/// - `.dff`, `.txd`, others -> `modelos/<entry>` (NEVER named `txd`!)
pub fn resolve_img_entry_modloader_rel(img_name: &str, entry_name: &str) -> String {
    let clean_entry = Path::new(entry_name)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| entry_name.to_string());
    let low_entry = clean_entry.to_ascii_lowercase();
    let low_img = img_name.to_ascii_lowercase();

    if low_img == "player.img" {
        return format!("player.img/{clean_entry}");
    }
    if low_entry.starts_with("nodes") && low_entry.ends_with(".dat") {
        let clean_img = Path::new(img_name)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "gta3.img".to_string());
        return format!("{clean_img}/{clean_entry}");
    }
    if low_entry.ends_with(".ipl") {
        return format!("maps-stream/{clean_entry}");
    }
    if low_entry.ends_with(".ifp") {
        return format!("animacoes/{clean_entry}");
    }
    if low_entry.ends_with(".col") {
        return format!("colisoes/{clean_entry}");
    }
    format!("modelos/{clean_entry}")
}

/// Check current ModLoader installation status for the active global GTA folder.
#[tauri::command(async)]
pub fn modloader_check_status(cat_state: State<'_, CatalogState>) -> Result<ModLoaderStatusDto, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let Some(ref root_str) = cat.root_dir else {
        return Ok(ModLoaderStatusDto {
            gta_root: None,
            modloader_installed: false,
            modloader_dir_exists: false,
            gta_studio_dir: None,
            asi_loader_detected: false,
        });
    };
    let root = Path::new(root_str);
    let ml_dir = root.join("modloader");
    let studio_dir = gta_studio_ml_root(root);
    Ok(ModLoaderStatusDto {
        gta_root: Some(root_str.clone()),
        modloader_installed: is_modloader_installed(root),
        modloader_dir_exists: ml_dir.is_dir(),
        gta_studio_dir: Some(studio_dir.display().to_string()),
        asi_loader_detected: is_asi_loader_present(root),
    })
}

/// Download and install the official ModLoader release (`modloader.zip`) from
/// `https://github.com/thelink2012/modloader` directly into the global GTA folder.
#[tauri::command]
pub async fn modloader_install_from_github(
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderInstallResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let root_clone = gta_root.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let tmp_zip = std::env::temp_dir().join(format!(
            "gta_studio_modloader_install_{}.zip",
            std::process::id()
        ));

        let ps_script = format!(
            "$ErrorActionPreference = 'Stop'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing -TimeoutSec 60; \
             Expand-Archive -Path '{}' -DestinationPath '{}' -Force; \
             Remove-Item -Path '{}' -Force -ErrorAction SilentlyContinue",
            MODLOADER_OFFICIAL_ZIP_URL,
            tmp_zip.display().to_string().replace('\'', "''"),
            tmp_zip.display().to_string().replace('\'', "''"),
            root_clone.display().to_string().replace('\'', "''"),
            tmp_zip.display().to_string().replace('\'', "''"),
        );

        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
            .output()
            .map_err(|e| format!("Falha ao executar PowerShell para baixar ModLoader: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!(
                "Falha ao baixar/instalar ModLoader do GitHub oficial: {stderr}"
            ));
        }

        // Ensure `modloader/gta-studio` exists
        let _ = std::fs::create_dir_all(gta_studio_ml_root(&root_clone));

        let asi_path = root_clone.join("modloader.asi");
        let installed = is_modloader_installed(&root_clone);
        let asi_loader = is_asi_loader_present(&root_clone);
        if !installed {
            return Err(
                "O arquivo foi extraído, mas modloader.asi não foi encontrado na raiz do jogo."
                    .into(),
            );
        }

        let extra_note = if asi_loader {
            ""
        } else {
            " Lembre-se de ter um ASI Loader (ex.: Ultimate ASI Loader) instalado na pasta do GTA."
        };

        let root_str = root_clone.display().to_string();
        record_change(
            Some(&root_str),
            "modloader",
            "Instalar ModLoader",
            "ModLoader oficial instalado na raiz do jogo (thelink2012/modloader)",
            Some(if asi_loader {
                "ASI Loader detectado".into()
            } else {
                "Nenhum ASI Loader detectado automaticamente".into()
            }),
            true,
            vec![make_file_target(&asi_path)],
        );

        Ok(ModLoaderInstallResult {
            installed: true,
            gta_root: root_str,
            modloader_asi_path: asi_path.display().to_string(),
            asi_loader_detected: asi_loader,
            message: format!(
                "ModLoader oficial (thelink2012/modloader) instalado com sucesso em {}!{extra_note}",
                root_clone.display()
            ),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Save the currently open TXD in Editor TXD to `modloader/gta-studio/...` following ModLoader rules.
#[tauri::command(async)]
pub fn modloader_save_txd(
    txd_state: State<'_, AppState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let (bytes, file_name, img_name, disk_rel) = {
        let sess = txd_state.inner.lock().map_err(|e| e.to_string())?;
        let doc = sess
            .document
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo TXD está aberto.".to_string())?;
        let bytes = doc.to_bytes().map_err(|e| e.to_string())?;
        let (fname, iname, drel) = if let Some(ref origin) = sess.img_origin {
            (origin.entry_name.clone(), Some(origin.img_name.clone()), None)
        } else if let Some(ref p) = sess.file_path {
            let name = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "untitled.txd".to_string());
            let rel = p
                .strip_prefix(&gta_root)
                .ok()
                .map(|r| r.display().to_string().replace('\\', "/"));
            (name, None, rel)
        } else {
            ("untitled.txd".to_string(), None, None)
        };
        (bytes, fname, iname, drel)
    };

    let sub_rel = resolve_txd_modloader_rel(&file_name, img_name.as_deref(), disk_rel.as_deref());
    let dest = join_rel(&gta_studio_ml_root(&gta_root), &sub_rel);
    let saved_rel = write_ml_file(&gta_root, &dest, &bytes)?;

    // Mark TXD clean only if user considers ModLoader save complete? Keep dirty false so user sees saved feedback cleanly
    if let Ok(mut sess) = txd_state.inner.lock() {
        sess.dirty = false;
    }

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "txd",
        "Salvar TXD no ModLoader",
        format!("Salvo {saved_rel}"),
        Some(format!("{} bytes · rota: {sub_rel}", bytes.len())),
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel.clone()],
        summary: format!("TXD salvo no ModLoader: {saved_rel}"),
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

/// Export one or more entries from the open IMG archive into `modloader/gta-studio/...`
/// respecting all ModLoader rules (`player.img/`, `<img_name>/nodes#.dat`, `modelos/`, `animacoes/`, `maps-stream/`, `colisoes/`).
#[tauri::command(async)]
pub fn modloader_save_img_entries(
    indices: Vec<usize>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    if indices.is_empty() {
        return Err("Nenhum arquivo selecionado no IMG.".into());
    }
    let gta_root = require_gta_root(&cat_state)?;
    let ml_root = gta_studio_ml_root(&gta_root);

    let (img_name, payloads) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?;
        let img_name = img
            .img_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "gta3.img".to_string());
        let mut items = Vec::with_capacity(indices.len());
        for idx in indices {
            let entry = img
                .entries
                .get(idx)
                .ok_or_else(|| format!("Entrada IMG #{idx} inválida."))?;
            let raw = img.read_entry_bytes(idx).map_err(|e| e.to_string())?;
            items.push((entry.name.clone(), raw));
        }
        (img_name, items)
    };

    let mut saved_files = Vec::with_capacity(payloads.len());
    let mut targets = Vec::with_capacity(payloads.len().min(12));
    for (entry_name, bytes) in payloads {
        let sub_rel = resolve_img_entry_modloader_rel(&img_name, &entry_name);
        let dest = join_rel(&ml_root, &sub_rel);
        let rel = write_ml_file(&gta_root, &dest, &bytes)?;
        if targets.len() < 12 {
            targets.push(make_file_target(&dest));
        }
        saved_files.push(rel);
    }

    let summary = if saved_files.len() == 1 {
        format!("Salvo no ModLoader: {}", saved_files[0])
    } else {
        format!(
            "{} arquivo(s) salvos no ModLoader (modloader/gta-studio/)",
            saved_files.len()
        )
    };

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "img",
        "Salvar Itens do IMG no ModLoader",
        summary.clone(),
        Some(format!("Origem: {img_name}")),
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

/// Copy the entire open `.img` archive into `modloader/gta-studio/img/<name>.img`.
/// If it is a non-default custom `.img`, automatically registers `IMG ...` via a ModLoader `.txt` file (without touching `data/gta.dat`).
#[tauri::command(async)]
pub fn modloader_save_full_img(
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_root = gta_studio_ml_root(&gta_root);

    let (src_path, img_name) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?;
        let name = img
            .img_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "custom.img".to_string());
        (img.img_path.clone(), name)
    };

    let dest_dir = ml_root.join("img");
    std::fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let dest = dest_dir.join(&img_name);
    std::fs::copy(&src_path, &dest)
        .map_err(|e| format!("Falha ao copiar IMG para ModLoader: {e}"))?;

    let saved_rel = display_ml_rel(&gta_root, &dest);
    let mut saved_files = vec![saved_rel.clone()];

    // If custom (non-standard) IMG, add a `.txt` line so ModLoader registers it without editing `data/gta.dat`
    let low = img_name.to_ascii_lowercase();
    let is_standard_img = matches!(
        low.as_str(),
        "gta3.img"
            | "gta_int.img"
            | "player.img"
            | "cutscene.img"
            | "txd.img"
            | "anim.img"
            | "cuts.img"
    );
    let mut targets = vec![make_file_target(&dest)];
    if !is_standard_img {
        let txt_path = dest_dir.join("gta-studio-imgs.txt");
        let line = format!("IMG {}", saved_rel.replace('/', "\\"));
        ensure_modloader_txt_line(&txt_path, &line)?;
        saved_files.push(display_ml_rel(&gta_root, &txt_path));
        targets.push(make_file_target(&txt_path));
    }

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "img",
        "Salvar IMG no ModLoader",
        format!("Arquivo IMG salvo no ModLoader: {saved_rel}"),
        Some(if is_standard_img {
            "IMG padrão do jogo".into()
        } else {
            "IMG customizado registrado automaticamente em gta-studio-imgs.txt".into()
        }),
        true,
        targets,
    );

    Ok(ModLoaderSaveResult {
        saved_files,
        summary: format!("Arquivo IMG salvo no ModLoader: {saved_rel}"),
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

/// Save an edited Map Editor `.ipl` (text disk IPL OR binary `*_stream*.ipl`) into `modloader/gta-studio/`
/// WITHOUT modifying the original game files or `gta3.img`!
#[tauri::command(async)]
pub fn modloader_save_map_ipl(
    source: MapIplSource,
    instances: Vec<MapInstance>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_root = gta_studio_ml_root(&gta_root);

    if let Some(ref file_path) = source.file_path {
        let p = Path::new(file_path);
        let rel_from_gta = p
            .strip_prefix(&gta_root)
            .ok()
            .map(|r| r.display().to_string().replace('\\', "/"))
            .unwrap_or_else(|| {
                let fname = p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "custom.ipl".to_string());
                format!("data/maps/{fname}")
            });
        let dest = join_rel(&ml_root, &rel_from_gta);
        // Prefer existing ModLoader copy as base if already edited there, else original game file
        let orig = if dest.is_file() {
            std::fs::read(&dest).unwrap_or_default()
        } else {
            std::fs::read(p).unwrap_or_default()
        };

        let out_bytes = if source.is_binary || orig.starts_with(b"bnry") {
            update_binary_ipl(&orig, &instances)
        } else {
            let orig_text = String::from_utf8_lossy(&orig);
            update_text_ipl(&orig_text, &instances).into_bytes()
        };
        let saved_rel = write_ml_file(&gta_root, &dest, &out_bytes)?;
        let root_str = gta_root.display().to_string();
        let summary = format!(
            "IPL salvo no ModLoader ({} instâncias): {saved_rel}",
            instances.len()
        );
        record_change(
            Some(&root_str),
            "map_ipl",
            "Salvar IPL no ModLoader",
            summary.clone(),
            Some(format!("Região: {}", source.region)),
            true,
            vec![make_file_target(&dest)],
        );

        return Ok(ModLoaderSaveResult {
            saved_files: vec![saved_rel],
            summary,
            modloader_installed: is_modloader_installed(&gta_root),
            gta_root: root_str,
        });
    }

    if let (Some(ref img_path), Some(ref entry_name)) = (&source.img_path, &source.entry_name) {
        let dest = ml_root.join("maps-stream").join(entry_name);
        let orig = if dest.is_file() {
            std::fs::read(&dest).unwrap_or_default()
        } else {
            let img = ImgArchive::open(Path::new(img_path)).map_err(|e| e.to_string())?;
            let idx = img
                .entries
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(entry_name))
                .ok_or_else(|| format!("'{entry_name}' não encontrado em {img_path}."))?;
            img.read_entry_bytes(idx).map_err(|e| e.to_string())?
        };
        let updated = update_binary_ipl(&orig, &instances);
        let saved_rel = write_ml_file(&gta_root, &dest, &updated)?;
        let root_str = gta_root.display().to_string();
        let summary = format!(
            "IPL binário salvo no ModLoader ({} instâncias): {saved_rel}",
            instances.len()
        );
        record_change(
            Some(&root_str),
            "map_ipl",
            "Salvar IPL no ModLoader",
            summary.clone(),
            Some(format!("Região: {} · Stream binário", source.region)),
            true,
            vec![make_file_target(&dest)],
        );

        return Ok(ModLoaderSaveResult {
            saved_files: vec![saved_rel],
            summary,
            modloader_installed: is_modloader_installed(&gta_root),
            gta_root: root_str,
        });
    }

    Err("Origem do IPL inválida.".into())
}

/// Save an edited `.ide` model definition into `modloader/gta-studio/<ide_rel_path>`
/// WITHOUT modifying the original game `.ide` file!
#[tauri::command(async)]
pub fn modloader_save_map_ide(
    ide_rel_path: String,
    model_id: u32,
    model_name: String,
    txd_name: String,
    draw_distance: f32,
    flags: u32,
    time_on: Option<u8>,
    time_off: Option<u8>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_root = gta_studio_ml_root(&gta_root);

    let orig_ide_path = if Path::new(&ide_rel_path).is_absolute() {
        PathBuf::from(&ide_rel_path)
    } else {
        join_rel(&gta_root, &ide_rel_path)
    };
    let clean_rel = orig_ide_path
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| ide_rel_path.replace('\\', "/"));

    let dest = join_rel(&ml_root, &clean_rel);
    let source_to_read = if dest.is_file() {
        dest.clone()
    } else if orig_ide_path.is_file() {
        orig_ide_path
    } else {
        return Err(format!("Arquivo IDE não encontrado: {clean_rel}"));
    };

    let orig_bytes =
        std::fs::read(&source_to_read).map_err(|e| format!("Falha ao ler IDE: {e}"))?;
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
    let saved_rel = write_ml_file(&gta_root, &dest, updated.as_bytes())?;
    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "map_ide",
        "Salvar IDE no ModLoader",
        format!(
            "Definição #{model_id} ({}) salva em {saved_rel}",
            model_name.trim()
        ),
        Some(format!(
            "TXD: {} · DrawDistance: {:.1} · Flags: {}",
            txd_name.trim(),
            draw_distance,
            flags
        )),
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel.clone()],
        summary: format!("Definição #{model_id} salva no ModLoader: {saved_rel}"),
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

/// Save the currently open `.ifp` animation archive into `modloader/gta-studio/anim/` or `modloader/gta-studio/animacoes/`.
#[tauri::command(async)]
pub fn modloader_save_ifp(
    ifp_state: State<'_, IfpState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_root = gta_studio_ml_root(&gta_root);

    let (bytes, sub_rel) = {
        let sess = ifp_state.inner.lock().map_err(|e| e.to_string())?;
        let arc = sess
            .archive
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IFP está aberto.".to_string())?;
        let bytes = arc.to_bytes();
        let sub = if let Some(ref origin) = sess.img_origin {
            format!("animacoes/{}", origin.entry_name)
        } else if let Some(ref p) = sess.file_path {
            let fname = p
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "ped.ifp".to_string());
            let low = p.display().to_string().replace('\\', "/").to_ascii_lowercase();
            if low.contains("/anim/") {
                format!("anim/{fname}")
            } else {
                format!("animacoes/{fname}")
            }
        } else {
            let base = if arc.internal_name.trim().is_empty() {
                "custom"
            } else {
                arc.internal_name.trim()
            };
            format!("animacoes/{base}.ifp")
        };
        (bytes, sub)
    };

    let dest = join_rel(&ml_root, &sub_rel);
    let saved_rel = write_ml_file(&gta_root, &dest, &bytes)?;
    if let Ok(mut sess) = ifp_state.inner.lock() {
        sess.dirty = false;
    }

    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "ifp",
        "Salvar IFP no ModLoader",
        format!("IFP salvo no ModLoader: {saved_rel}"),
        Some(format!("{} bytes", bytes.len())),
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel.clone()],
        summary: format!("IFP salvo no ModLoader: {saved_rel}"),
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

/// Save the currently viewed `.dff` (and standalone `.col`, if loaded from file) in Viewport 3D to `modloader/gta-studio/`.
#[tauri::command(async)]
pub fn modloader_save_viewport_dff(
    viewport_state: State<'_, ViewportState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let ml_root = gta_studio_ml_root(&gta_root);

    let (dff_name, dff_source_path) = {
        let sess = viewport_state.inner.lock().map_err(|e| e.to_string())?;
        let name = sess
            .dff_name
            .clone()
            .ok_or_else(|| "Nenhum modelo DFF carregado no Viewport 3D.".to_string())?;
        (name, sess.dff_source_path.clone())
    };

    // Resolve raw DFF bytes from disk file, open IMG, or catalog IMGs
    let mut raw_bytes: Option<(Vec<u8>, Option<String>)> = None;

    if let Some(ref src) = dff_source_path {
        let p = Path::new(src);
        if p.is_file() {
            let b = std::fs::read(p).map_err(|e| format!("Falha ao ler {src}: {e}"))?;
            raw_bytes = Some((b, None));
        }
    }

    if raw_bytes.is_none() {
        if let Ok(guard) = img_state.inner.lock() {
            if let Some(ref img) = *guard {
                if let Some(idx) = img.find_by_name(&dff_name) {
                    if let Ok(b) = img.read_entry_bytes(idx) {
                        let img_name = img
                            .img_path
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned());
                        raw_bytes = Some((b, img_name));
                    }
                }
            }
        }
    }

    if raw_bytes.is_none() {
        let img_paths = {
            let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
            cat.img_paths.clone()
        };
        for ip in img_paths {
            if let Ok(img) = ImgArchive::open(Path::new(&ip)) {
                if let Some(idx) = img.find_by_name(&dff_name) {
                    if let Ok(b) = img.read_entry_bytes(idx) {
                        let img_name = Path::new(&ip)
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned());
                        raw_bytes = Some((b, img_name));
                        break;
                    }
                }
            }
        }
    }

    let (bytes, origin_img_name) = raw_bytes
        .ok_or_else(|| format!("Não foi possível localizar os bytes originais de '{dff_name}'."))?;

    let sub_rel = if let Some(ref iname) = origin_img_name {
        resolve_img_entry_modloader_rel(iname, &dff_name)
    } else {
        format!("modelos/{dff_name}")
    };
    let dest = join_rel(&ml_root, &sub_rel);
    let saved_rel = write_ml_file(&gta_root, &dest, &bytes)?;
    let root_str = gta_root.display().to_string();
    record_change(
        Some(&root_str),
        "dff",
        "Salvar DFF no ModLoader",
        format!("DFF salvo no ModLoader: {saved_rel}"),
        Some(format!("{} bytes · rota: {sub_rel}", bytes.len())),
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel.clone()],
        summary: format!("DFF salvo no ModLoader: {saved_rel}"),
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modloader_routing_follows_mixmods_rules() {
        // Model TXDs from gta3.img MUST NOT go in a folder named "txd"!
        assert_eq!(
            resolve_txd_modloader_rel("infernus.txd", Some("gta3.img"), None),
            "modelos/infernus.txd"
        );
        // Player clothing MUST go in "player.img/"
        assert_eq!(
            resolve_txd_modloader_rel("coach.txd", Some("player.img"), None),
            "player.img/coach.txd"
        );
        // Sprite TXDs from models/txd/ MUST go in "txd/"
        assert_eq!(
            resolve_txd_modloader_rel("LOADSCS.TXD", None, Some("models/txd/LOADSCS.TXD")),
            "txd/LOADSCS.TXD"
        );
        // Generic vehicle.txd
        assert_eq!(
            resolve_txd_modloader_rel("vehicle.txd", None, Some("models/generic/vehicle.txd")),
            "models/generic/vehicle.txd"
        );
        // nodes*.dat MUST go inside "<img_name>/"
        assert_eq!(
            resolve_img_entry_modloader_rel("gta3.img", "nodes0.dat"),
            "gta3.img/nodes0.dat"
        );
        // Stream IPL
        assert_eq!(
            resolve_img_entry_modloader_rel("gta3.img", "lae_stream0.ipl"),
            "maps-stream/lae_stream0.ipl"
        );
        // Player clothing DFF
        assert_eq!(
            resolve_img_entry_modloader_rel("player.img", "vest.dff"),
            "player.img/vest.dff"
        );
    }
}
