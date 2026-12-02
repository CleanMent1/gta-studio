use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{
    current_gta_root, make_img_entry_target, record_change,
};
use crate::commands::img_commands::{ImgState, ImgTxdPreviewState};
use crate::commands::txd_commands::AppState;
use rw_core::codecs::{load_external_image, save_external_image, ImportedImage};
use rw_core::{TexDictionary, TxdReadOptions};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;
use tauri::ipc::Response;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtCraftInfoDto {
    pub found: bool,
    pub exe_path: Option<String>,
    pub exe_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtCraftLaunchResult {
    pub exe_path: String,
    pub exe_name: String,
    pub temp_png_path: String,
    pub texture_name: String,
    pub initial_mtime_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtCraftFileStatusDto {
    pub exists: bool,
    pub modified: bool,
    pub mtime_ms: u64,
    pub size_bytes: u64,
}

fn file_mtime_ms(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let dur = modified.duration_since(UNIX_EPOCH).ok()?;
    Some((dur.as_millis() as u64, meta.len()))
}

fn sanitize_filename(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "texture".to_string()
    } else {
        cleaned
    }
}

/// Auto-detect installed ArtCraft / PhotoCraft executable on Windows (checking custom override first).
pub fn find_artcraft_executable(custom_exe: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = custom_exe.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let pf86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();

    // PhotoCraft is the open-source Photoshop app from the ArtCraft suite
    candidates.push(PathBuf::from(&pf).join("PhotoCraft").join("photocraft.exe"));
    candidates.push(PathBuf::from(&pf).join("ArtCraft").join("artcraft.exe"));
    candidates.push(PathBuf::from(&pf).join("ArtCraft").join("ArtCraft.exe"));
    if !local.is_empty() {
        candidates.push(
            PathBuf::from(&local)
                .join("Programs")
                .join("PhotoCraft")
                .join("photocraft.exe"),
        );
        candidates.push(
            PathBuf::from(&local)
                .join("Programs")
                .join("ArtCraft")
                .join("artcraft.exe"),
        );
        candidates.push(
            PathBuf::from(&local)
                .join("PhotoCraft")
                .join("photocraft.exe"),
        );
        candidates.push(PathBuf::from(&local).join("ArtCraft").join("artcraft.exe"));
    }
    candidates.push(
        PathBuf::from(&pf86)
            .join("PhotoCraft")
            .join("photocraft.exe"),
    );
    candidates.push(PathBuf::from(&pf86).join("ArtCraft").join("artcraft.exe"));

    candidates.into_iter().find(|p| p.is_file())
}

fn prepare_temp_png_path(txd_label: &str, tex_name: &str) -> Result<PathBuf, String> {
    let txd_folder = sanitize_filename(
        txd_label
            .trim_end_matches(".txd")
            .trim_end_matches(".TXD"),
    );
    let dir = std::env::temp_dir()
        .join("gta-studio-artcraft")
        .join(txd_folder);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Falha ao criar pasta temporária do ArtCraft: {e}"))?;
    let fname = format!("{}.png", sanitize_filename(tex_name));
    Ok(dir.join(fname))
}

fn launch_artcraft(exe: &Path, png_path: &Path) -> Result<(), String> {
    Command::new(exe)
        .arg(png_path)
        .spawn()
        .map_err(|e| format!("Falha ao abrir {} com {}: {e}", png_path.display(), exe.display()))?;
    Ok(())
}

/// Caminhos padrão da tela de IA, calculados no PC de quem usa: o MCP ao lado do app e a pasta temporária do ArtCraft.
#[tauri::command(async)]
pub fn mcp_default_paths() -> (String, String) {
    let mcp = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("gta-studio-mcp.exe")))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "gta-studio-mcp.exe".to_string());
    let staging = std::env::temp_dir()
        .join("gta-studio-artcraft")
        .join("mcp-workspace");
    (mcp, staging.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn artcraft_detect(custom_exe: Option<String>) -> ArtCraftInfoDto {
    match find_artcraft_executable(custom_exe.as_deref()) {
        Some(p) => ArtCraftInfoDto {
            found: true,
            exe_name: p.file_name().map(|s| s.to_string_lossy().into_owned()),
            exe_path: Some(p.display().to_string()),
        },
        None => ArtCraftInfoDto {
            found: false,
            exe_path: None,
            exe_name: None,
        },
    }
}

/// Export the selected texture from the open TXD Editor as lossless PNG (with alpha)
/// and open it immediately in ArtCraft / PhotoCraft.
#[tauri::command(async)]
pub fn artcraft_open_txd_texture(
    index: usize,
    custom_exe: Option<String>,
    txd_state: State<'_, AppState>,
) -> Result<ArtCraftLaunchResult, String> {
    let exe = find_artcraft_executable(custom_exe.as_deref()).ok_or_else(|| {
        "ArtCraft / PhotoCraft não encontrado automaticamente. Clique no ícone de configuração para selecionar o .exe.".to_string()
    })?;

    let (txd_label, tex_name, width, height, rgba) = {
        let guard = txd_state.inner.lock().map_err(|e| e.to_string())?;
        let doc = guard
            .document
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo TXD está aberto.".to_string())?;
        let tex = doc
            .textures
            .get(index)
            .ok_or_else(|| format!("Textura #{index} inválida."))?;
        let m0 = tex
            .mipmaps
            .first()
            .ok_or_else(|| "Textura sem dados de imagem.".to_string())?;
        let label = guard
            .img_origin
            .as_ref()
            .map(|o| o.entry_name.clone())
            .or_else(|| {
                guard
                    .file_path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "txd".to_string());
        (
            label,
            tex.name.clone(),
            m0.width,
            m0.height,
            m0.rgba.clone(),
        )
    };

    let png_path = prepare_temp_png_path(&txd_label, &tex_name)?;
    save_external_image(&png_path, width, height, &rgba, None).map_err(|e| e.to_string())?;
    let initial_mtime_ms = file_mtime_ms(&png_path).map(|(m, _)| m).unwrap_or(0);
    launch_artcraft(&exe, &png_path)?;

    Ok(ArtCraftLaunchResult {
        exe_name: exe
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "ArtCraft".into()),
        exe_path: exe.display().to_string(),
        temp_png_path: png_path.display().to_string(),
        texture_name: tex_name,
        initial_mtime_ms,
    })
}

/// Export a texture directly from an expanded `.txd` inside the IMG Explorer as PNG
/// and open it immediately in ArtCraft / PhotoCraft.
#[tauri::command(async)]
pub fn artcraft_open_img_texture(
    entry_index: usize,
    tex_index: usize,
    custom_exe: Option<String>,
    img_state: State<'_, ImgState>,
    cache_state: State<'_, ImgTxdPreviewState>,
) -> Result<ArtCraftLaunchResult, String> {
    let exe = find_artcraft_executable(custom_exe.as_deref()).ok_or_else(|| {
        "ArtCraft / PhotoCraft não encontrado automaticamente. Selecione o executável nas opções.".to_string()
    })?;

    let (img_path, entry_name, raw_bytes) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?;
        let entry = img
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?;
        let bytes = img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?;
        (img.img_path.display().to_string(), entry.name.clone(), bytes)
    };

    let doc = {
        let cache = cache_state.inner.lock().map_err(|e| e.to_string())?;
        cache.map.get(&(img_path, entry_index)).cloned()
    }
    .unwrap_or(
        TexDictionary::from_bytes(&raw_bytes, TxdReadOptions::default())
            .map_err(|e| e.to_string())?,
    );

    let tex = doc
        .textures
        .get(tex_index)
        .ok_or_else(|| format!("Textura #{tex_index} não encontrada em {entry_name}."))?;
    let m0 = tex
        .mipmaps
        .first()
        .ok_or_else(|| "Textura sem dados de imagem.".to_string())?;

    let png_path = prepare_temp_png_path(&entry_name, &tex.name)?;
    save_external_image(&png_path, m0.width, m0.height, &m0.rgba, None)
        .map_err(|e| e.to_string())?;
    let initial_mtime_ms = file_mtime_ms(&png_path).map(|(m, _)| m).unwrap_or(0);
    launch_artcraft(&exe, &png_path)?;

    Ok(ArtCraftLaunchResult {
        exe_name: exe
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "ArtCraft".into()),
        exe_path: exe.display().to_string(),
        temp_png_path: png_path.display().to_string(),
        texture_name: tex.name.clone(),
        initial_mtime_ms,
    })
}

/// A TXD rebuilt with one texture replaced by an edited PNG/DDS.
struct EditedTxd {
    bytes: Vec<u8>,
    tex_name: String,
    dims: String,
}

/// Replace texture `tex_index` of the TXD in `raw` with the image at `png_path`,
/// keeping its mipmap count and alpha mask.
fn rebuild_txd_with_image(raw: &[u8], tex_index: usize, png_path: &str) -> Result<EditedTxd, String> {
    let imported = load_external_image(Path::new(png_path)).map_err(|e| e.to_string())?;
    let mut doc =
        TexDictionary::from_bytes(raw, TxdReadOptions::default()).map_err(|e| e.to_string())?;

    let (width, height, rgba, has_alpha) = match imported {
        ImportedImage::Rgba {
            width,
            height,
            rgba,
            has_alpha,
        } => (width, height, rgba, has_alpha),
        ImportedImage::Dds(dds) => {
            let (mw, mh, raw) = dds
                .mipmaps
                .into_iter()
                .next()
                .ok_or_else(|| "DDS vazio.".to_string())?;
            let rgba = if dds.compression != rw_core::Compression::None {
                rw_core::codecs::decompress_dxt(&raw, mw, mh, dds.compression)
                    .map_err(|e| e.to_string())?
            } else {
                raw
            };
            let alpha = rgba.chunks_exact(4).any(|px| px[3] < 255);
            (mw, mh, rgba, alpha)
        }
    };

    let tex = doc
        .textures
        .get_mut(tex_index)
        .ok_or_else(|| format!("Textura #{tex_index} não encontrada."))?;
    let tex_name = tex.name.clone();
    let had_mips = tex.mipmaps.len() > 1;
    let prev_levels = tex.mipmaps.len().min(255) as u8;
    tex.mipmaps = vec![rw_core::MipLevel {
        width,
        height,
        rgba,
    }];
    tex.has_alpha = has_alpha || !tex.mask_name.is_empty();
    if had_mips {
        tex.generate_mipmaps(Some(prev_levels))
            .map_err(|e| e.to_string())?;
    }

    let bytes = doc.to_bytes().map_err(|e| e.to_string())?;
    Ok(EditedTxd {
        bytes,
        tex_name,
        dims: format!("{width}×{height}"),
    })
}

/// Re-import an edited PNG saved from ArtCraft directly back into a `.txd` inside the open `.img`!
#[tauri::command(async)]
pub fn artcraft_reload_img_texture(
    entry_index: usize,
    tex_index: usize,
    png_path: String,
    img_state: State<'_, ImgState>,
    cache_state: State<'_, ImgTxdPreviewState>,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let mut img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
    let img = img_guard
        .as_mut()
        .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?;
    let entry_name = img
        .entries
        .get(entry_index)
        .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?
        .name
        .clone();
    let raw = img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?;
    let EditedTxd {
        bytes: updated_bytes,
        tex_name,
        dims,
    } = rebuild_txd_with_image(&raw, tex_index, &png_path)?;

    crate::commands::backup_commands::before_write_img_entry(
        current_gta_root(&cat_state).as_deref(),
        img,
        &entry_name,
    )?;
    img.replace_entry(entry_index, &updated_bytes)
        .map_err(|e| e.to_string())?;

    let img_path_buf = img.img_path.clone();
    let img_path = img_path_buf.display().to_string();
    let img_name = img_path_buf
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| img_path.clone());
    if let Ok(mut cache) = cache_state.inner.lock() {
        cache.map.remove(&(img_path, entry_index));
    }

    record_change(
        current_gta_root(&cat_state).as_deref(),
        "artcraft",
        "ArtCraft → IMG",
        format!("Textura '{tex_name}' ({dims}) atualizada em {entry_name} ({img_name})"),
        Some("Confirmada edição externa via ArtCraft".into()),
        false,
        vec![make_img_entry_target(&img_path_buf, &entry_name)],
    );

    Ok(format!(
        "Textura '{tex_name}' atualizada do ArtCraft e salva em {entry_name} no IMG!"
    ))
}

/// Save an ArtCraft edit of a texture inside the open `.img` as a loose `.txd` in
/// `modloader/gta-studio/...`, leaving the original `.img` untouched. When that `.txd`
/// already exists in ModLoader it is used as the base, so earlier edits of other
/// textures in the same dictionary are kept.
#[tauri::command(async)]
pub fn artcraft_save_img_texture_to_modloader(
    entry_index: usize,
    tex_index: usize,
    png_path: String,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    use crate::commands::history_commands::make_file_target;
    use crate::commands::modloader_commands::{
        gta_studio_ml_root, join_rel, require_gta_root, resolve_img_entry_modloader_rel,
        write_ml_file,
    };

    let gta_root = require_gta_root(&cat_state)?;
    let (img_name, entry_name, img_raw) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let img = guard
            .as_ref()
            .ok_or_else(|| "Nenhum arquivo IMG aberto.".to_string())?;
        let entry_name = img
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("Entrada IMG #{entry_index} inválida."))?
            .name
            .clone();
        let img_name = img
            .img_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "gta3.img".to_string());
        let raw = img.read_entry_bytes(entry_index).map_err(|e| e.to_string())?;
        (img_name, entry_name, raw)
    };

    let dest = join_rel(
        &gta_studio_ml_root(&gta_root),
        &resolve_img_entry_modloader_rel(&img_name, &entry_name),
    );
    // Prefer the copy already in ModLoader when it still has this texture slot.
    let edited = std::fs::read(&dest)
        .ok()
        .and_then(|ml_raw| rebuild_txd_with_image(&ml_raw, tex_index, &png_path).ok())
        .map(Ok)
        .unwrap_or_else(|| rebuild_txd_with_image(&img_raw, tex_index, &png_path))?;

    let rel = write_ml_file(&gta_root, &dest, &edited.bytes)?;
    let tex_name = &edited.tex_name;
    record_change(
        Some(&gta_root.display().to_string()),
        "artcraft",
        "ArtCraft → ModLoader",
        format!(
            "Textura '{tex_name}' ({}) salva no ModLoader: {rel}",
            edited.dims
        ),
        Some(format!("Origem: {entry_name} ({img_name}); IMG original intacto")),
        true,
        vec![make_file_target(&dest)],
    );

    Ok(format!(
        "Textura '{tex_name}' salva no ModLoader ({rel}). O IMG original não foi alterado."
    ))
}

/// Non-locking metadata check used to detect when the user saves (`Ctrl+S`) in ArtCraft / PhotoCraft.
#[tauri::command(async)]
pub fn artcraft_poll_file_status(
    png_path: String,
    since_mtime_ms: u64,
) -> Result<ArtCraftFileStatusDto, String> {
    let p = Path::new(&png_path);
    match file_mtime_ms(p) {
        Some((mtime_ms, size_bytes)) => Ok(ArtCraftFileStatusDto {
            exists: true,
            modified: mtime_ms > since_mtime_ms && size_bytes > 0,
            mtime_ms,
            size_bytes,
        }),
        None => Ok(ArtCraftFileStatusDto {
            exists: false,
            modified: false,
            mtime_ms: 0,
            size_bytes: 0,
        }),
    }
}

/// Decode an edited PNG saved by ArtCraft into `[width_u32_le, height_u32_le, rgba...]`
/// for live Before/After comparison BEFORE the user confirms importing it into the TXD.
#[tauri::command(async)]
pub fn artcraft_read_png_rgba(png_path: String) -> Result<Response, String> {
    let imported = load_external_image(Path::new(&png_path)).map_err(|e| e.to_string())?;
    let (width, height, rgba) = match imported {
        ImportedImage::Rgba {
            width,
            height,
            rgba,
            ..
        } => (width, height, rgba),
        ImportedImage::Dds(dds) => {
            let (mw, mh, raw) = dds
                .mipmaps
                .into_iter()
                .next()
                .ok_or_else(|| "Imagem vazia.".to_string())?;
            let rgba = if dds.compression != rw_core::Compression::None {
                rw_core::codecs::decompress_dxt(&raw, mw, mh, dds.compression)
                    .map_err(|e| e.to_string())?
            } else {
                raw
            };
            (mw, mh, rgba)
        }
    };

    let mut payload = Vec::with_capacity(8 + rgba.len());
    payload.extend_from_slice(&width.to_le_bytes());
    payload.extend_from_slice(&height.to_le_bytes());
    payload.extend_from_slice(&rgba);
    Ok(Response::new(payload))
}
