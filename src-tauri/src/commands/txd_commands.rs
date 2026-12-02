use crate::commands::backup_commands::{before_write_file, before_write_img_entry, reference_content};
use crate::commands::catalog_commands::CatalogState;
use crate::commands::history_commands::{
    current_gta_root, make_file_target, make_img_entry_target, record_change,
};
use crate::commands::img_commands::ImgState;
use gta_formats::ImgArchive;
use rw_core::codecs::{
    extract_alpha_as_grayscale_rgba, flip_rgba_vertical, inject_alpha_channel, inject_rgb_channels,
    load_external_image, resize_rgba, rgba_has_transparency, save_external_image, ImportedImage,
};
use rw_core::{
    pc_version_presets, AddressingMode, Compression, FilterMode, GameVersionPreset, PaletteType,
    Platform, RasterFormat, RwVersion, TexDictionary, Texture, TextureHeaderDebug, TxdReadOptions,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::ipc::Response;
use tauri::State;

const MAX_UNDO_HISTORY: usize = 30;

/// Origin of an open TXD that was loaded directly from inside a GTA `.img` archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgOriginDto {
    pub img_path: String,
    pub img_name: String,
    pub entry_name: String,
}

/// Application state owning the currently open TXD document and Undo/Redo stack.
#[derive(Default)]
pub struct AppState {
    pub inner: Mutex<TxdSession>,
}

#[derive(Default)]
pub struct TxdSession {
    pub document: Option<TexDictionary>,
    pub file_path: Option<PathBuf>,
    pub img_origin: Option<ImgOriginDto>,
    pub dirty: bool,
    pub undo_stack: Vec<TexDictionary>,
    pub redo_stack: Vec<TexDictionary>,
}

impl TxdSession {
    fn snapshot_for_undo(&mut self) {
        if let Some(doc) = &self.document {
            self.undo_stack.push(doc.clone());
            if self.undo_stack.len() > MAX_UNDO_HISTORY {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
            self.dirty = true;
        }
    }

    pub(crate) fn summary(&self) -> Option<TxdStateDto> {
        let doc = self.document.as_ref()?;
        let platform_id = doc.platform.to_id();
        Some(TxdStateDto {
            file_path: self.file_path.as_ref().map(|p| p.display().to_string()),
            file_name: self
                .img_origin
                .as_ref()
                .map(|o| o.entry_name.clone())
                .or_else(|| {
                    self.file_path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| "untitled.txd".to_string()),
            img_origin: self.img_origin.clone(),
            dirty: self.dirty,
            platform_id,
            platform_name: doc.platform.display_name().to_string(),
            rw_version: doc.rw_version.display_string(),
            rw_version_hex: format!("0x{:08X}", doc.rw_version.to_raw()),
            game_preset: doc.rw_version.guess_game_preset(platform_id).to_string(),
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            warnings: doc.warnings.clone(),
            textures: doc
                .textures
                .iter()
                .enumerate()
                .map(|(index, t)| TextureMetaDto::from_texture(index, t))
                .collect(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextureMetaDto {
    pub index: usize,
    pub name: String,
    pub mask_name: String,
    pub width: u32,
    pub height: u32,
    pub mipmap_count: usize,
    pub mip_dimensions: Vec<(u32, u32)>,
    pub depth: u8,
    pub raster_format: RasterFormat,
    pub raster_label: String,
    pub compression: Compression,
    pub palette_type: PaletteType,
    pub has_alpha: bool,
    pub is_power_of_two: bool,
    pub filter_mode: FilterMode,
    pub u_addressing: AddressingMode,
    pub v_addressing: AddressingMode,
    pub auto_mipmaps: bool,
    pub sky_mipmap_val: Option<u32>,
    pub header_debug: TextureHeaderDebug,
}

impl TextureMetaDto {
    pub(crate) fn from_texture(index: usize, t: &Texture) -> Self {
        Self {
            index,
            name: t.name.clone(),
            mask_name: t.mask_name.clone(),
            width: t.width(),
            height: t.height(),
            mipmap_count: t.mipmaps.len(),
            mip_dimensions: t.mipmaps.iter().map(|m| (m.width, m.height)).collect(),
            depth: t.depth,
            raster_format: t.raster_format,
            raster_label: t.raster_format.label().to_string(),
            compression: t.compression,
            palette_type: t.palette_type,
            has_alpha: t.has_alpha,
            is_power_of_two: t.is_power_of_two(),
            filter_mode: t.filter_mode,
            u_addressing: t.u_addressing,
            v_addressing: t.v_addressing,
            auto_mipmaps: t.auto_mipmaps,
            sky_mipmap_val: t.sky_mipmap_val,
            header_debug: t.header_debug.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxdStateDto {
    pub file_path: Option<String>,
    pub file_name: String,
    pub img_origin: Option<ImgOriginDto>,
    pub dirty: bool,
    pub platform_id: u32,
    pub platform_name: String,
    pub rw_version: String,
    pub rw_version_hex: String,
    pub game_preset: String,
    pub can_undo: bool,
    pub can_redo: bool,
    pub warnings: Vec<String>,
    pub textures: Vec<TextureMetaDto>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTexturePropsInput {
    pub index: usize,
    pub name: String,
    pub mask_name: String,
    pub has_alpha: bool,
    pub compression: Compression,
    pub raster_format: RasterFormat,
    pub palette_type: PaletteType,
    pub filter_mode: FilterMode,
    pub u_addressing: AddressingMode,
    pub v_addressing: AddressingMode,
    pub auto_mipmaps: bool,
}

#[derive(Debug, Deserialize)]
pub struct AddTextureInput {
    pub path: String,
    pub name: Option<String>,
    pub mask_name: Option<String>,
    pub compression: Compression,
    pub raster_format: RasterFormat,
    pub palette_type: PaletteType,
    pub gen_mipmaps: bool,
    pub max_mip_levels: Option<u8>,
}

fn parse_version(ver_str: &str) -> Result<RwVersion, String> {
    RwVersion::parse_str(ver_str, 0xFFFF)
        .ok_or_else(|| format!("Invalid RenderWare version '{ver_str}' (expected e.g. 3.6.0.3)"))
}

#[tauri::command(async)]
pub fn get_version_presets() -> Vec<GameVersionPreset> {
    pc_version_presets()
}

#[tauri::command(async)]
pub fn get_txd_state(state: State<'_, AppState>) -> Result<Option<TxdStateDto>, String> {
    let sess = state.inner.lock().map_err(|e| e.to_string())?;
    Ok(sess.summary())
}

#[tauri::command(async)]
pub fn new_txd(
    state: State<'_, AppState>,
    platform_id: u32,
    rw_version: String,
) -> Result<TxdStateDto, String> {
    let platform = Platform::from_id(platform_id);
    let version = parse_version(&rw_version)?;
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    sess.document = Some(TexDictionary::new(platform, version));
    sess.file_path = None;
    sess.img_origin = None;
    sess.dirty = false;
    sess.undo_stack.clear();
    sess.redo_stack.clear();
    sess.summary()
        .ok_or_else(|| "Failed to create TXD".to_string())
}

#[tauri::command(async)]
pub fn open_txd(
    state: State<'_, AppState>,
    path: String,
    tolerant_block_lengths: bool,
) -> Result<TxdStateDto, String> {
    let pb = PathBuf::from(&path);
    let bytes = std::fs::read(&pb).map_err(|e| format!("Failed to read {path}: {e}"))?;
    let dict = TexDictionary::from_bytes(
        &bytes,
        TxdReadOptions {
            tolerant_block_lengths,
        },
    )
    .map_err(|e| e.to_string())?;

    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    sess.document = Some(dict);
    sess.file_path = Some(pb);
    sess.img_origin = None;
    sess.dirty = false;
    sess.undo_stack.clear();
    sess.redo_stack.clear();
    sess.summary()
        .ok_or_else(|| "Failed to summarize opened TXD".to_string())
}

/// Open a `.txd` directly from the currently loaded `.img` archive (TXD Workshop in-place IMG editing, upgraded!).
#[tauri::command(async)]
pub fn open_txd_from_img(
    txd_state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    entry_index: usize,
    tolerant_block_lengths: bool,
) -> Result<TxdStateDto, String> {
    let (bytes, origin) = {
        let guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let archive = guard
            .as_ref()
            .ok_or_else(|| "No IMG archive is open".to_string())?;
        let entry = archive
            .entries
            .get(entry_index)
            .ok_or_else(|| format!("IMG entry index {entry_index} out of range"))?;
        let raw = archive
            .read_entry_bytes(entry_index)
            .map_err(|e| e.to_string())?;
        let img_name = archive
            .img_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive.img".to_string());
        (
            raw,
            ImgOriginDto {
                img_path: archive.img_path.display().to_string(),
                img_name,
                entry_name: entry.name.clone(),
            },
        )
    };

    let dict = TexDictionary::from_bytes(
        &bytes,
        TxdReadOptions {
            tolerant_block_lengths,
        },
    )
    .map_err(|e| e.to_string())?;

    let mut sess = txd_state.inner.lock().map_err(|e| e.to_string())?;
    sess.document = Some(dict);
    sess.file_path = None;
    sess.img_origin = Some(origin);
    sess.dirty = false;
    sess.undo_stack.clear();
    sess.redo_stack.clear();
    sess.summary()
        .ok_or_else(|| "Failed to summarize TXD from IMG".to_string())
}

#[tauri::command(async)]
pub fn save_txd(
    state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<TxdStateDto, String> {
    let (bytes, file_path, img_origin, tex_count, rw_ver) = {
        let sess = state.inner.lock().map_err(|e| e.to_string())?;
        let doc = sess
            .document
            .as_ref()
            .ok_or_else(|| "No TXD is open".to_string())?;
        let bytes = doc.to_bytes().map_err(|e| e.to_string())?;
        (
            bytes,
            sess.file_path.clone(),
            sess.img_origin.clone(),
            doc.textures.len(),
            doc.rw_version.display_string(),
        )
    };

    let gta_root = current_gta_root(&cat_state);
    if let Some(origin) = img_origin {
        // Save directly back into the source IMG archive (works even if user opened another IMG!)
        let mut img_guard = img_state.inner.lock().map_err(|e| e.to_string())?;
        let matches_loaded = img_guard
            .as_ref()
            .is_some_and(|a| a.img_path.display().to_string() == origin.img_path);

        if matches_loaded {
            let archive = img_guard.as_mut().unwrap();
            before_write_img_entry(gta_root.as_deref(), archive, &origin.entry_name)?;
            if let Some(idx) = archive.find_by_name(&origin.entry_name) {
                archive
                    .replace_entry(idx, &bytes)
                    .map_err(|e| e.to_string())?;
            } else {
                archive
                    .add_entry(&origin.entry_name, &bytes)
                    .map_err(|e| e.to_string())?;
            }
        } else {
            let mut archive =
                ImgArchive::open(std::path::Path::new(&origin.img_path)).map_err(|e| e.to_string())?;
            before_write_img_entry(gta_root.as_deref(), &archive, &origin.entry_name)?;
            if let Some(idx) = archive.find_by_name(&origin.entry_name) {
                archive
                    .replace_entry(idx, &bytes)
                    .map_err(|e| e.to_string())?;
            } else {
                archive
                    .add_entry(&origin.entry_name, &bytes)
                    .map_err(|e| e.to_string())?;
            }
        }
        record_change(
            gta_root.as_deref(),
            "txd",
            "Salvar TXD no IMG",
            format!("Salvo {} dentro de {}", origin.entry_name, origin.img_name),
            Some(format!("{tex_count} textura(s) · RW {rw_ver} · {} bytes", bytes.len())),
            false,
            vec![make_img_entry_target(
                std::path::Path::new(&origin.img_path),
                &origin.entry_name,
            )],
        );
    } else if let Some(path) = file_path {
        let size = bytes.len();
        before_write_file(gta_root.as_deref(), &path)?;
        std::fs::write(&path, bytes)
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
        let fname = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        record_change(
            gta_root.as_deref(),
            "txd",
            "Salvar TXD",
            format!("Salvo {fname}"),
            Some(format!("{tex_count} textura(s) · RW {rw_ver} · {size} bytes")),
            false,
            vec![make_file_target(&path)],
        );
    } else {
        return Err("No target path set; use Save As".to_string());
    }

    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    sess.dirty = false;
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn save_txd_as(
    state: State<'_, AppState>,
    cat_state: State<'_, CatalogState>,
    path: String,
) -> Result<TxdStateDto, String> {
    let pb = PathBuf::from(&path);
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let doc = sess
        .document
        .as_ref()
        .ok_or_else(|| "No TXD is open".to_string())?;
    let bytes = doc.to_bytes().map_err(|e| e.to_string())?;
    let tex_count = doc.textures.len();
    let rw_ver = doc.rw_version.display_string();
    let size = bytes.len();
    before_write_file(current_gta_root(&cat_state).as_deref(), &pb)?;
    std::fs::write(&pb, bytes).map_err(|e| format!("Failed to write {path}: {e}"))?;
    let fname = pb
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "txd",
        "Salvar TXD Como",
        format!("Salvo {fname}"),
        Some(format!("{tex_count} textura(s) · RW {rw_ver} · {size} bytes")),
        false,
        vec![make_file_target(&pb)],
    );
    sess.file_path = Some(pb);
    sess.img_origin = None;
    sess.dirty = false;
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn close_txd(state: State<'_, AppState>) -> Result<(), String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    sess.document = None;
    sess.file_path = None;
    sess.img_origin = None;
    sess.dirty = false;
    sess.undo_stack.clear();
    sess.redo_stack.clear();
    Ok(())
}

/// Binary IPC command returning `[width: u32 LE, height: u32 LE, rgba_bytes...]` for zero-overhead canvas rendering.
/// `view_mode`: `"mixed"` (RGBA), `"rgb"` (opaque RGB), `"alpha"` (grayscale alpha mask).
#[tauri::command(async)]
pub fn get_texture_rgba(
    state: State<'_, AppState>,
    index: usize,
    mip_level: usize,
    view_mode: String,
) -> Result<Response, String> {
    let sess = state.inner.lock().map_err(|e| e.to_string())?;
    let doc = sess
        .document
        .as_ref()
        .ok_or_else(|| "No TXD is open".to_string())?;
    let tex = doc
        .textures
        .get(index)
        .ok_or_else(|| format!("Texture index {index} out of range"))?;
    let mip = tex
        .mipmaps
        .get(mip_level)
        .or_else(|| tex.mipmaps.first())
        .ok_or_else(|| "Texture has no mipmap data".to_string())?;

    let mut payload = Vec::with_capacity(8 + mip.rgba.len());
    payload.extend_from_slice(&mip.width.to_le_bytes());
    payload.extend_from_slice(&mip.height.to_le_bytes());

    match view_mode.as_str() {
        "rgb" => {
            for px in mip.rgba.chunks_exact(4) {
                payload.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        "alpha" => {
            payload.extend_from_slice(&extract_alpha_as_grayscale_rgba(&mip.rgba));
        }
        _ => {
            payload.extend_from_slice(&mip.rgba);
        }
    }

    Ok(Response::new(payload))
}

#[tauri::command(async)]
pub fn add_texture(
    state: State<'_, AppState>,
    input: AddTextureInput,
) -> Result<TxdStateDto, String> {
    let pb = PathBuf::from(&input.path);
    let default_name = pb
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "texture".to_string());
    let tex_name = input
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_name);
    let mask_name = input.mask_name.unwrap_or_default();

    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        sess.document = Some(TexDictionary::new(Platform::D3D9, RwVersion::GTASA_PC));
    }
    let (platform, rw_version) = {
        let doc = sess.document.as_ref().unwrap();
        (doc.platform, doc.rw_version)
    };

    let tex = Texture::from_image_file(
        &pb,
        tex_name,
        mask_name,
        platform,
        rw_version,
        input.compression,
        input.raster_format,
        input.palette_type,
        input.gen_mipmaps,
        input.max_mip_levels,
    )
    .map_err(|e| e.to_string())?;

    sess.snapshot_for_undo();
    sess.document.as_mut().unwrap().textures.push(tex);
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

/// Replace an existing texture's full image, RGB channel only, or Alpha/Mask channel only (TXD Workshop workflow!).
#[tauri::command(async)]
pub fn replace_texture_image(
    state: State<'_, AppState>,
    index: usize,
    path: String,
    channel_mode: String,
) -> Result<TxdStateDto, String> {
    let pb = PathBuf::from(&path);
    let imported = load_external_image(&pb).map_err(|e| e.to_string())?;

    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let has_idx = sess
        .document
        .as_ref()
        .is_some_and(|d| index < d.textures.len());
    if !has_idx {
        return Err(format!("Texture index {index} out of range"));
    }

    sess.snapshot_for_undo();
    let tex = &mut sess.document.as_mut().unwrap().textures[index];
    let had_mips = tex.mipmaps.len() > 1;
    let prev_levels = tex.mipmaps.len().min(255) as u8;

    let (src_w, src_h, src_rgba) = match imported {
        ImportedImage::Rgba {
            width,
            height,
            rgba,
            ..
        } => (width, height, rgba),
        ImportedImage::Dds(dds) => {
            let (mw, mh, raw) = dds.mipmaps.into_iter().next().unwrap();
            let rgba = if dds.compression != Compression::None {
                rw_core::codecs::decompress_dxt(&raw, mw, mh, dds.compression)
                    .map_err(|e| e.to_string())?
            } else {
                raw
            };
            (mw, mh, rgba)
        }
    };

    match channel_mode.as_str() {
        "alpha" => {
            let base = tex
                .mipmaps
                .first_mut()
                .ok_or_else(|| "Target texture has no base mipmap".to_string())?;
            let mask_resized = if src_w != base.width || src_h != base.height {
                resize_rgba(&src_rgba, src_w, src_h, base.width, base.height)
                    .map_err(|e| e.to_string())?
            } else {
                src_rgba
            };
            inject_alpha_channel(&mut base.rgba, &mask_resized).map_err(|e| e.to_string())?;
            tex.has_alpha = true;
            if tex.mask_name.is_empty() {
                tex.apply_zmodeler_alpha_name();
            }
            if tex.raster_format == RasterFormat::C888 || tex.raster_format == RasterFormat::C565 {
                tex.raster_format = RasterFormat::C8888;
            }
            if had_mips {
                tex.generate_mipmaps(Some(prev_levels))
                    .map_err(|e| e.to_string())?;
            }
        }
        "rgb" => {
            let base = tex
                .mipmaps
                .first_mut()
                .ok_or_else(|| "Target texture has no base mipmap".to_string())?;
            let rgb_resized = if src_w != base.width || src_h != base.height {
                resize_rgba(&src_rgba, src_w, src_h, base.width, base.height)
                    .map_err(|e| e.to_string())?
            } else {
                src_rgba
            };
            inject_rgb_channels(&mut base.rgba, &rgb_resized).map_err(|e| e.to_string())?;
            if had_mips {
                tex.generate_mipmaps(Some(prev_levels))
                    .map_err(|e| e.to_string())?;
            }
        }
        _ => {
            let has_alpha = rgba_has_transparency(&src_rgba);
            tex.mipmaps = vec![rw_core::MipLevel {
                width: src_w,
                height: src_h,
                rgba: src_rgba,
            }];
            tex.has_alpha = has_alpha || !tex.mask_name.is_empty();
            if had_mips {
                tex.generate_mipmaps(Some(prev_levels))
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn remove_texture(state: State<'_, AppState>, index: usize) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let valid = sess
        .document
        .as_ref()
        .is_some_and(|d| index < d.textures.len());
    if !valid {
        return Err(format!("Texture index {index} out of range"));
    }
    sess.snapshot_for_undo();
    sess.document.as_mut().unwrap().textures.remove(index);
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn duplicate_texture(state: State<'_, AppState>, index: usize) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let valid = sess
        .document
        .as_ref()
        .is_some_and(|d| index < d.textures.len());
    if !valid {
        return Err(format!("Texture index {index} out of range"));
    }
    sess.snapshot_for_undo();
    let doc = sess.document.as_mut().unwrap();
    let mut cloned = doc.textures[index].clone();
    cloned.name = format!("{}_copy", cloned.name);
    doc.textures.insert(index + 1, cloned);
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn reorder_texture(
    state: State<'_, AppState>,
    from_index: usize,
    to_index: usize,
) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let len = sess
        .document
        .as_ref()
        .map(|d| d.textures.len())
        .unwrap_or(0);
    if from_index >= len || to_index >= len {
        return Err("Reorder index out of range".to_string());
    }
    if from_index == to_index {
        return sess
            .summary()
            .ok_or_else(|| "Missing document".to_string());
    }
    sess.snapshot_for_undo();
    let doc = sess.document.as_mut().unwrap();
    let item = doc.textures.remove(from_index);
    doc.textures.insert(to_index, item);
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn resize_texture(
    state: State<'_, AppState>,
    index: usize,
    width: u32,
    height: u32,
) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let valid = sess
        .document
        .as_ref()
        .is_some_and(|d| index < d.textures.len());
    if !valid {
        return Err(format!("Texture index {index} out of range"));
    }
    sess.snapshot_for_undo();
    sess.document.as_mut().unwrap().textures[index]
        .resize(width, height)
        .map_err(|e| e.to_string())?;
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn flip_texture_vertical(
    state: State<'_, AppState>,
    index: usize,
) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let valid = sess
        .document
        .as_ref()
        .is_some_and(|d| index < d.textures.len());
    if !valid {
        return Err(format!("Texture index {index} out of range"));
    }
    sess.snapshot_for_undo();
    let tex = &mut sess.document.as_mut().unwrap().textures[index];
    for mip in &mut tex.mipmaps {
        mip.rgba = flip_rgba_vertical(&mip.rgba, mip.width, mip.height);
    }
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn update_texture_properties(
    state: State<'_, AppState>,
    input: UpdateTexturePropsInput,
) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let valid = sess
        .document
        .as_ref()
        .is_some_and(|d| input.index < d.textures.len());
    if !valid {
        return Err(format!("Texture index {} out of range", input.index));
    }
    sess.snapshot_for_undo();
    let tex = &mut sess.document.as_mut().unwrap().textures[input.index];
    tex.name = input.name.trim().to_string();
    tex.mask_name = if input.has_alpha {
        input.mask_name.trim().to_string()
    } else {
        String::new()
    };
    tex.has_alpha = input.has_alpha;
    tex.compression = input.compression;
    tex.raster_format = input.raster_format;
    tex.palette_type = if input.compression != Compression::None {
        PaletteType::None
    } else {
        input.palette_type
    };
    tex.filter_mode = input.filter_mode;
    tex.u_addressing = input.u_addressing;
    tex.v_addressing = input.v_addressing;
    tex.auto_mipmaps = input.auto_mipmaps;
    tex.depth = match (tex.compression, tex.palette_type) {
        (Compression::Dxt1, _) => 16,
        (Compression::Dxt3 | Compression::Dxt5, _) => 32,
        (_, PaletteType::Pal8) => 8,
        (_, PaletteType::Pal4) => 4,
        (Compression::None, PaletteType::None) => tex.raster_format.default_depth(),
    };
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn generate_mipmaps(
    state: State<'_, AppState>,
    index: usize,
    max_levels: Option<u8>,
) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let valid = sess
        .document
        .as_ref()
        .is_some_and(|d| index < d.textures.len());
    if !valid {
        return Err(format!("Texture index {index} out of range"));
    }
    sess.snapshot_for_undo();
    sess.document.as_mut().unwrap().textures[index]
        .generate_mipmaps(max_levels)
        .map_err(|e| e.to_string())?;
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn clear_mipmaps(state: State<'_, AppState>, index: usize) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let valid = sess
        .document
        .as_ref()
        .is_some_and(|d| index < d.textures.len());
    if !valid {
        return Err(format!("Texture index {index} out of range"));
    }
    sess.snapshot_for_undo();
    sess.document.as_mut().unwrap().textures[index].clear_mipmaps();
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn generate_all_mipmaps(
    state: State<'_, AppState>,
    suggested_only: bool,
    max_levels: Option<u8>,
) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("No TXD is open".to_string());
    }
    sess.snapshot_for_undo();
    for tex in &mut sess.document.as_mut().unwrap().textures {
        if !suggested_only || tex.is_suggested_for_mipmaps() {
            tex.generate_mipmaps(max_levels)
                .map_err(|e| e.to_string())?;
        }
    }
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn clear_all_mipmaps(state: State<'_, AppState>) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("No TXD is open".to_string());
    }
    sess.snapshot_for_undo();
    for tex in &mut sess.document.as_mut().unwrap().textures {
        tex.clear_mipmaps();
    }
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn compress_all_textures(
    state: State<'_, AppState>,
    prefer_dxt5_for_alpha: bool,
) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("No TXD is open".to_string());
    }
    sess.snapshot_for_undo();
    for tex in &mut sess.document.as_mut().unwrap().textures {
        if !tex.is_power_of_two() {
            continue;
        }
        tex.palette_type = PaletteType::None;
        if tex.has_alpha {
            tex.compression = if prefer_dxt5_for_alpha {
                Compression::Dxt5
            } else {
                Compression::Dxt3
            };
            tex.raster_format = RasterFormat::C4444;
            tex.depth = 32;
        } else {
            tex.compression = Compression::Dxt1;
            tex.raster_format = RasterFormat::C565;
            tex.depth = 16;
        }
    }
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn decompress_all_textures(state: State<'_, AppState>) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("No TXD is open".to_string());
    }
    sess.snapshot_for_undo();
    for tex in &mut sess.document.as_mut().unwrap().textures {
        tex.compression = Compression::None;
        tex.palette_type = PaletteType::None;
        tex.raster_format = if tex.has_alpha {
            RasterFormat::C8888
        } else {
            RasterFormat::C888
        };
        tex.depth = 32;
    }
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn zmodeler_rename_alphas(state: State<'_, AppState>) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("No TXD is open".to_string());
    }
    sess.snapshot_for_undo();
    for tex in &mut sess.document.as_mut().unwrap().textures {
        tex.apply_zmodeler_alpha_name();
    }
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn set_txd_version(
    state: State<'_, AppState>,
    platform_id: u32,
    rw_version: String,
) -> Result<TxdStateDto, String> {
    let platform = Platform::from_id(platform_id);
    let version = parse_version(&rw_version)?;
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("No TXD is open".to_string());
    }
    sess.snapshot_for_undo();
    sess.document
        .as_mut()
        .unwrap()
        .set_version(platform, version);
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn export_texture(
    state: State<'_, AppState>,
    cat_state: State<'_, CatalogState>,
    index: usize,
    path: String,
    channel_mode: String,
) -> Result<(), String> {
    let sess = state.inner.lock().map_err(|e| e.to_string())?;
    let doc = sess
        .document
        .as_ref()
        .ok_or_else(|| "No TXD is open".to_string())?;
    let tex = doc
        .textures
        .get(index)
        .ok_or_else(|| format!("Texture index {index} out of range"))?;
    let base = tex
        .mipmaps
        .first()
        .ok_or_else(|| "Texture has no image data".to_string())?;
    let pb = PathBuf::from(&path);

    let res = if channel_mode == "alpha" {
        let mask = extract_alpha_as_grayscale_rgba(&base.rgba);
        save_external_image(&pb, base.width, base.height, &mask, None).map_err(|e| e.to_string())
    } else {
        let is_dds = pb
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dds"));
        if is_dds && tex.compression != Compression::None {
            let encoded = tex.encode_dxt_mipmaps().map_err(|e| e.to_string())?;
            save_external_image(
                &pb,
                base.width,
                base.height,
                &base.rgba,
                Some((tex.compression, &encoded)),
            )
            .map_err(|e| e.to_string())
        } else {
            save_external_image(&pb, base.width, base.height, &base.rgba, None)
                .map_err(|e| e.to_string())
        }
    };
    res?;
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "txd",
        "Exportar Textura",
        format!("Exportada textura '{}' ({}×{})", tex.name, base.width, base.height),
        Some(format!("Modo: {channel_mode}")),
        false,
        vec![make_file_target(&pb)],
    );
    Ok(())
}

#[tauri::command(async)]
pub fn export_all_textures(
    state: State<'_, AppState>,
    cat_state: State<'_, CatalogState>,
    dir_path: String,
    format_ext: String,
) -> Result<usize, String> {
    let sess = state.inner.lock().map_err(|e| e.to_string())?;
    let doc = sess
        .document
        .as_ref()
        .ok_or_else(|| "No TXD is open".to_string())?;
    let dir = PathBuf::from(&dir_path);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let ext = format_ext.trim_start_matches('.').to_ascii_lowercase();
    let mut exported = 0usize;
    for (i, tex) in doc.textures.iter().enumerate() {
        let Some(base) = tex.mipmaps.first() else {
            continue;
        };
        let safe_name: String = if tex.name.is_empty() {
            format!("texture_{i}")
        } else {
            tex.name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
                .collect()
        };
        let out_path = dir.join(format!("{safe_name}.{ext}"));
        if ext == "dds" && tex.compression != Compression::None {
            let encoded = tex.encode_dxt_mipmaps().map_err(|e| e.to_string())?;
            save_external_image(
                &out_path,
                base.width,
                base.height,
                &base.rgba,
                Some((tex.compression, &encoded)),
            )
            .map_err(|e| e.to_string())?;
        } else {
            save_external_image(&out_path, base.width, base.height, &base.rgba, None)
                .map_err(|e| e.to_string())?;
        }
        exported += 1;
    }
    record_change(
        current_gta_root(&cat_state).as_deref(),
        "txd",
        "Exportar Todas Texturas",
        format!("{exported} textura(s) exportadas em .{ext}"),
        None,
        false,
        vec![make_file_target(&dir)],
    );
    Ok(exported)
}

#[tauri::command(async)]
pub fn undo(state: State<'_, AppState>) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let prev = sess
        .undo_stack
        .pop()
        .ok_or_else(|| "Nothing to undo".to_string())?;
    if let Some(curr) = sess.document.replace(prev) {
        sess.redo_stack.push(curr);
    }
    sess.dirty = true;
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}

#[tauri::command(async)]
pub fn redo(state: State<'_, AppState>) -> Result<TxdStateDto, String> {
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    let next = sess
        .redo_stack
        .pop()
        .ok_or_else(|| "Nothing to redo".to_string())?;
    if let Some(curr) = sess.document.replace(next) {
        sess.undo_stack.push(curr);
    }
    sess.dirty = true;
    sess.summary()
        .ok_or_else(|| "Missing document".to_string())
}


// ---------------------------------------------------------------------------------------------
// "Restaurar padrão": compare the open TXD with the game's own version and restore textures.
// ---------------------------------------------------------------------------------------------

/// Which textures of the open TXD differ from the game's version of the same file.
#[derive(Debug, Clone, Serialize)]
pub struct TxdOriginalDiffDto {
    /// `"original"`: version stored before GTA Studio first changed this file;
    /// `"disco"`: the file on disk (never changed by GTA Studio); `"criado"`: the file did not
    /// exist in the game; `"nenhum"`: the TXD has no file of origin yet.
    pub reference: String,
    /// Lower-case names of textures whose pixels, size or format differ from the reference.
    pub changed: Vec<String>,
    /// Textures that the reference does not have.
    pub added: Vec<String>,
    /// Textures that only the reference has (deleted in the open TXD).
    pub removed: Vec<String>,
}

fn same_texture(a: &rw_core::Texture, b: &rw_core::Texture) -> bool {
    let ma = a.mipmaps.first().map(|m| (m.width, m.height, &m.rgba));
    let mb = b.mipmaps.first().map(|m| (m.width, m.height, &m.rgba));
    ma == mb
        && a.compression == b.compression
        && a.has_alpha == b.has_alpha
        && a.mipmaps.len() == b.mipmaps.len()
        && a.mask_name.eq_ignore_ascii_case(&b.mask_name)
}

/// Reference dictionary of the open TXD: `(reference kind, dictionary)`.
fn txd_reference(
    state: &State<'_, AppState>,
    img_state: &State<'_, ImgState>,
    cat_state: &State<'_, CatalogState>,
) -> Result<(String, Option<TexDictionary>), String> {
    let (file_path, origin) = {
        let sess = state.inner.lock().map_err(|e| e.to_string())?;
        (sess.file_path.clone(), sess.img_origin.clone())
    };
    let (path, entry) = match (&origin, &file_path) {
        (Some(o), _) => (PathBuf::from(&o.img_path), Some(o.entry_name.clone())),
        (None, Some(p)) => (p.clone(), None),
        (None, None) => return Ok(("nenhum".into(), None)),
    };
    let root = current_gta_root(cat_state);
    let (bytes, from_original) =
        reference_content(root.as_deref(), img_state, &path, entry.as_deref())?;
    let Some(bytes) = bytes else {
        return Ok((if from_original { "criado" } else { "nenhum" }.into(), None));
    };
    let doc = TexDictionary::from_bytes(&bytes, TxdReadOptions::default())
        .map_err(|e| format!("Falha ao ler a versão original do TXD: {e}"))?;
    Ok((if from_original { "original" } else { "disco" }.into(), Some(doc)))
}

#[tauri::command(async)]
pub fn txd_original_diff(
    state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<TxdOriginalDiffDto, String> {
    let (reference, ref_doc) = txd_reference(&state, &img_state, &cat_state)?;
    let sess = state.inner.lock().map_err(|e| e.to_string())?;
    let doc = sess.document.as_ref().ok_or_else(|| "Nenhum TXD aberto.".to_string())?;
    let mut changed = Vec::new();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    match &ref_doc {
        Some(r) => {
            for t in &doc.textures {
                match r.textures.iter().find(|o| o.name.eq_ignore_ascii_case(&t.name)) {
                    Some(o) if !same_texture(o, t) => changed.push(t.name.to_ascii_lowercase()),
                    Some(_) => {}
                    None => added.push(t.name.to_ascii_lowercase()),
                }
            }
            for o in &r.textures {
                if !doc.textures.iter().any(|t| t.name.eq_ignore_ascii_case(&o.name)) {
                    removed.push(o.name.to_ascii_lowercase());
                }
            }
        }
        None if reference == "criado" => {
            added = doc.textures.iter().map(|t| t.name.to_ascii_lowercase()).collect();
        }
        None => {}
    }
    Ok(TxdOriginalDiffDto { reference, changed, added, removed })
}

/// Put back the game's version of one texture (undoable; saving writes it to the file).
#[tauri::command(async)]
pub fn txd_restore_texture_original(
    name: String,
    state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<TxdStateDto, String> {
    let (_, ref_doc) = txd_reference(&state, &img_state, &cat_state)?;
    let original = ref_doc
        .and_then(|r| r.textures.into_iter().find(|t| t.name.eq_ignore_ascii_case(&name)))
        .ok_or_else(|| format!("A textura '{name}' não existe na versão original deste TXD."))?;
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("Nenhum TXD aberto.".into());
    }
    sess.snapshot_for_undo();
    let doc = sess.document.as_mut().ok_or("Nenhum TXD aberto.")?;
    match doc.textures.iter().position(|t| t.name.eq_ignore_ascii_case(&name)) {
        Some(i) => doc.textures[i] = original,
        None => doc.textures.push(original),
    }
    sess.summary().ok_or_else(|| "Missing document".to_string())
}

/// Replace the whole open TXD by the game's version (undoable; saving writes it to the file).
#[tauri::command(async)]
pub fn txd_restore_all_original(
    state: State<'_, AppState>,
    img_state: State<'_, ImgState>,
    cat_state: State<'_, CatalogState>,
) -> Result<TxdStateDto, String> {
    let (_, ref_doc) = txd_reference(&state, &img_state, &cat_state)?;
    let original = ref_doc.ok_or_else(|| "Este TXD não tem versão original no jogo.".to_string())?;
    let mut sess = state.inner.lock().map_err(|e| e.to_string())?;
    if sess.document.is_none() {
        return Err("Nenhum TXD aberto.".into());
    }
    sess.snapshot_for_undo();
    sess.document = Some(original);
    sess.summary().ok_or_else(|| "Missing document".to_string())
}