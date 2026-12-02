use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use gta_formats::{
    backup_store, parse_col_archive, run_mass_build, run_mass_convert, run_mass_export, BatchSummary, ColModel,
    ImgArchive, ImgIntegrityReport, MassBuildOptions, MassConvertOptions, MassExportLayout,
    MassExportOptions,
};
use image::{ImageFormat, RgbaImage};
use rw_core::{
    flip_dff_uvs, inspect_dff, Compression, DffInspection, PaletteType, Platform, RasterFormat,
    RwVersion, TexDictionary, Texture, TxdReadOptions,
};
use serde::{Deserialize, Serialize};

use crate::history::{make_file_target, record_change};
use crate::modloader::{
    display_rel, ensure_backup, modloader_mod_root, write_modloader_file, SaveTarget,
};
use crate::workspace::EngineSession;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgEntryInfo {
    pub index: usize,
    pub name: String,
    pub offset_bytes: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgListResult {
    pub img_path: String,
    pub version: String,
    pub total_entries: usize,
    pub matched_entries: usize,
    pub entries: Vec<ImgEntryInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxdTextureSummary {
    pub index: usize,
    pub name: String,
    pub mask_name: String,
    pub width: u32,
    pub height: u32,
    pub mipmap_count: usize,
    pub compression: String,
    pub has_alpha: bool,
    pub is_power_of_two: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxdInspectResult {
    pub source: String,
    pub rw_version: String,
    pub texture_count: usize,
    pub textures: Vec<TxdTextureSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DffCheckResult {
    pub source: String,
    pub inspection: DffInspection,
    pub missing_textures: Vec<String>,
    pub resolved_txds: Vec<String>,
}

fn resolve_img_path(session: &EngineSession, img_path_or_name: &str) -> Result<PathBuf, String> {
    let direct = Path::new(img_path_or_name);
    if direct.is_file() {
        return Ok(direct.to_path_buf());
    }
    if let Some(root) = &session.gta_root {
        let rel = root.join(img_path_or_name);
        if rel.is_file() {
            return Ok(rel);
        }
        let models = root.join("models").join(img_path_or_name);
        if models.is_file() {
            return Ok(models);
        }
    }
    for p in &session.catalog.img_paths {
        let cand = Path::new(p);
        if cand
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case(img_path_or_name))
            .unwrap_or(false)
        {
            return Ok(cand.to_path_buf());
        }
    }
    Err(format!(
        "Arquivo .img '{img_path_or_name}' não encontrado."
    ))
}

pub fn img_list(
    session: &EngineSession,
    img_path: &str,
    query: Option<&str>,
    extension: Option<&str>,
    limit: usize,
) -> Result<ImgListResult, String> {
    let path = resolve_img_path(session, img_path)?;
    let archive = ImgArchive::open(&path).map_err(|e| format!("Falha ao abrir IMG: {e}"))?;
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let ext = extension
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let max_items = if limit == 0 { 100 } else { limit.min(1000) };

    let mut matched = Vec::new();
    for (index, e) in archive.entries.iter().enumerate() {
        let low = e.name.to_ascii_lowercase();
        if let Some(ref ex) = ext {
            if !low.ends_with(&format!(".{ex}")) {
                continue;
            }
        }
        if !q.is_empty() && !low.contains(&q) {
            continue;
        }
        matched.push(ImgEntryInfo {
            index,
            name: e.name.clone(),
            offset_bytes: e.offset_bytes,
            size_bytes: e.size_bytes,
        });
    }
    let matched_entries = matched.len();
    matched.truncate(max_items);

    Ok(ImgListResult {
        img_path: path.display().to_string(),
        version: format!("{:?}", archive.version),
        total_entries: archive.entries.len(),
        matched_entries,
        entries: matched,
    })
}

pub fn img_check_integrity(
    session: &EngineSession,
    img_path: &str,
) -> Result<ImgIntegrityReport, String> {
    let path = resolve_img_path(session, img_path)?;
    let archive = ImgArchive::open(&path).map_err(|e| format!("Falha ao abrir IMG: {e}"))?;
    archive
        .check_integrity()
        .map_err(|e| format!("Falha ao checar integridade do IMG: {e}"))
}

pub fn img_extract_entries(
    session: &EngineSession,
    img_path: &str,
    entry_names: &[String],
    output_dir: &Path,
) -> Result<Vec<String>, String> {
    let path = resolve_img_path(session, img_path)?;
    let archive = ImgArchive::open(&path).map_err(|e| format!("Falha ao abrir IMG: {e}"))?;
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("Falha ao criar pasta {}: {e}", output_dir.display()))?;

    let mut extracted = Vec::new();
    for name in entry_names {
        let idx = archive
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("Entrada '{name}' não encontrada em {}", path.display()))?;
        let bytes = archive
            .read_entry_bytes(idx)
            .map_err(|e| format!("Falha ao extrair '{name}': {e}"))?;
        let out_path = output_dir.join(&archive.entries[idx].name);
        fs::write(&out_path, &bytes)
            .map_err(|e| format!("Falha ao salvar {}: {e}", out_path.display()))?;
        extracted.push(out_path.display().to_string());
    }
    Ok(extracted)
}

/// Add or replace files either into ModLoader (safe default: loose files in `modloader/<mod_folder>/`)
/// or directly inside the `.img` archive (when `target` is `SaveTarget::Direct`).
pub fn img_upsert_files(
    session: &EngineSession,
    img_path: &str,
    file_paths: &[String],
    target: &SaveTarget,
) -> Result<Vec<String>, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err(
            "Escrita direta em .img está desabilitada nesta sessão. Use save_mode='modloader'."
                .to_string(),
        );
    }

    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let root = session.require_gta_root()?;
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let mut saved = Vec::new();
            let mut targets = Vec::new();
            for fp in file_paths {
                let src = Path::new(fp);
                let fname = src
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| format!("Caminho inválido: {fp}"))?;
                let bytes =
                    fs::read(src).map_err(|e| format!("Falha ao ler {}: {e}", src.display()))?;
                let dest = ml_root.join(fname);
                let rel = write_modloader_file(root, &dest, &bytes)?;
                saved.push(rel);
                targets.push(make_file_target(&dest, None));
            }
            record_change(
                Some(root),
                "img",
                "Adicionar/Substituir arquivos (ModLoader MCP)",
                format!("{} arquivo(s) gravados no ModLoader", saved.len()),
                None,
                true,
                Some("mcp"),
                targets,
            );
            Ok(saved)
        }
        SaveTarget::Direct => {
            let path = resolve_img_path(session, img_path)?;
            let mut archive =
                ImgArchive::open(&path).map_err(|e| format!("Falha ao abrir IMG: {e}"))?;
            let mut updated = Vec::new();
            for fp in file_paths {
                let src = Path::new(fp);
                let fname = src
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| format!("Caminho inválido: {fp}"))?;
                let bytes =
                    fs::read(src).map_err(|e| format!("Falha ao ler {}: {e}", src.display()))?;
                backup_store::before_write_img_entry(backup_store::active_root().as_deref(), &archive, fname)?;
                if let Some(idx) = archive
                    .entries
                    .iter()
                    .position(|e| e.name.eq_ignore_ascii_case(fname))
                {
                    archive
                        .replace_entry(idx, &bytes)
                        .map_err(|e| format!("Falha ao substituir '{fname}': {e}"))?;
                } else {
                    archive
                        .add_entry(fname, &bytes)
                        .map_err(|e| format!("Falha ao adicionar '{fname}': {e}"))?;
                }
                updated.push(fname.to_string());
            }
            record_change(
                session.gta_root.as_deref(),
                "img",
                "Adicionar/Substituir no IMG (MCP)",
                format!("{} arquivo(s) gravados em {}", updated.len(), path.display()),
                None,
                false,
                Some("mcp"),
                vec![make_file_target(&path, None)],
            );
            Ok(updated)
        }
    }
}

pub fn img_remove_or_rename(
    session: &EngineSession,
    img_path: &str,
    remove_names: &[String],
    rename_pair: Option<(&str, &str)>,
) -> Result<String, String> {
    if !session.allow_direct_write {
        return Err("Escrita direta em .img está desabilitada nesta sessão.".to_string());
    }
    let path = resolve_img_path(session, img_path)?;
    let mut archive = ImgArchive::open(&path).map_err(|e| format!("Falha ao abrir IMG: {e}"))?;

    if let Some((old_name, new_name)) = rename_pair {
        let idx = archive
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(old_name))
            .ok_or_else(|| format!("Entrada '{old_name}' não encontrada."))?;
        let root = backup_store::active_root();
        backup_store::before_write_img_entry(root.as_deref(), &archive, old_name)?;
        backup_store::before_write_img_entry(root.as_deref(), &archive, new_name)?;
        archive
            .rename_entry(idx, new_name)
            .map_err(|e| format!("Falha ao renomear: {e}"))?;
        record_change(
            session.gta_root.as_deref(),
            "img",
            "Renomear no IMG (MCP)",
            format!("{old_name} -> {new_name}"),
            None,
            false,
            Some("mcp"),
            vec![make_file_target(&path, Some(new_name))],
        );
        return Ok(format!("Renomeado '{old_name}' para '{new_name}'."));
    }

    let mut indices: Vec<usize> = Vec::new();
    for name in remove_names {
        if let Some(idx) = archive
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(name))
        {
            indices.push(idx);
        }
    }
    if indices.is_empty() {
        return Err("Nenhuma das entradas informadas foi encontrada no .img.".to_string());
    }
    indices.sort_unstable_by(|a, b| b.cmp(a));
    indices.dedup();
    let count = indices.len();
    let root = backup_store::active_root();
    for &idx in &indices {
        if let Some(name) = archive.entries.get(idx).map(|e| e.name.clone()) {
            backup_store::before_write_img_entry(root.as_deref(), &archive, &name)?;
        }
    }
    for idx in indices {
        archive
            .remove_entry(idx)
            .map_err(|e| format!("Falha ao remover entrada #{idx}: {e}"))?;
    }
    record_change(
        session.gta_root.as_deref(),
        "img",
        "Remover do IMG (MCP)",
        format!("Removidas {count} entrada(s) de {}", path.display()),
        None,
        false,
        Some("mcp"),
        vec![make_file_target(&path, None)],
    );
    Ok(format!("Removidas {count} entrada(s)."))
}

pub fn img_rebuild(session: &EngineSession, img_path: &str) -> Result<String, String> {
    if !session.allow_direct_write {
        return Err("Escrita direta em .img está desabilitada nesta sessão.".to_string());
    }
    let path = resolve_img_path(session, img_path)?;
    let mut archive = ImgArchive::open(&path).map_err(|e| format!("Falha ao abrir IMG: {e}"))?;
    archive
        .rebuild()
        .map_err(|e| format!("Falha ao reconstruir IMG: {e}"))?;
    record_change(
        session.gta_root.as_deref(),
        "img",
        "Rebuild IMG (MCP)",
        format!("Reconstruído {}", path.display()),
        None,
        false,
        Some("mcp"),
        vec![make_file_target(&path, None)],
    );
    Ok(format!(
        "Arquivo {} reconstruído e desfragmentado com sucesso ({} entradas).",
        path.display(),
        archive.entries.len()
    ))
}

pub fn img_batch_process(
    action: &str,
    input_dir: &Path,
    output_dir: &Path,
    format: Option<&str>,
    compression: Option<&str>,
    gen_mipmaps: bool,
) -> Result<BatchSummary, String> {
    let compress_textures = !matches!(
        compression.map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("none") | Some("rgba") | Some("rgba32")
    );
    let prefer_dxt5 = matches!(
        compression.map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("dxt5") | Some("bc3")
    );
    match action.trim().to_ascii_lowercase().as_str() {
        "export" => {
            let fmt = format.unwrap_or("png").to_ascii_lowercase();
            let opts = MassExportOptions {
                input_root: input_dir.display().to_string(),
                output_root: output_dir.display().to_string(),
                format_ext: fmt,
                layout: MassExportLayout::SeparateFolders,
                include_img_archives: true,
                tolerant_block_lengths: true,
            };
            run_mass_export(&opts)
        }
        "convert" => {
            let opts = MassConvertOptions {
                input_root: input_dir.display().to_string(),
                output_root: output_dir.display().to_string(),
                target_platform_id: Platform::D3D9.to_id(),
                target_rw_version: "3.6.0.3".to_string(),
                compress_textures,
                prefer_dxt5_for_alpha: prefer_dxt5,
                generate_mipmaps: gen_mipmaps,
                clear_mipmaps: false,
                max_mip_levels: None,
                improve_filtering: true,
                reconstruct_img_archives: false,
                tolerant_block_lengths: true,
            };
            run_mass_convert(&opts)
        }
        "build" => {
            let opts = MassBuildOptions {
                input_root: input_dir.display().to_string(),
                output_root: output_dir.display().to_string(),
                target_platform_id: Platform::D3D9.to_id(),
                target_rw_version: "3.6.0.3".to_string(),
                compress_textures,
                prefer_dxt5_for_alpha: prefer_dxt5,
                palettized: false,
                palette_type: PaletteType::None,
                generate_mipmaps: gen_mipmaps,
                max_mip_levels: None,
            };
            run_mass_build(&opts)
        }
        other => Err(format!(
            "Ação batch inválida '{other}'. Use 'export', 'convert' ou 'build'."
        )),
    }
}

// =========================================================================
// TXD OPERATIONS
// =========================================================================

pub(crate) fn parse_compression_opt(s: Option<&str>) -> Option<Compression> {
    match s.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("dxt1") | Some("bc1") => Some(Compression::Dxt1),
        Some("dxt3") | Some("bc2") => Some(Compression::Dxt3),
        Some("dxt5") | Some("bc3") => Some(Compression::Dxt5),
        Some("none") | Some("rgba") | Some("rgba32") => Some(Compression::None),
        _ => None,
    }
}

pub(crate) fn load_txd_from_source(
    session: &EngineSession,
    txd_source: &str,
) -> Result<(TexDictionary, String, String), String> {
    let txd_name = if txd_source.to_ascii_lowercase().ends_with(".txd")
        || Path::new(txd_source).is_file()
    {
        txd_source.to_string()
    } else {
        format!("{txd_source}.txd")
    };
    let (bytes, resolved) = session.find_entry_bytes(&txd_name)?;
    let dict = TexDictionary::from_bytes(&bytes, TxdReadOptions { tolerant_block_lengths: true })
        .map_err(|e| format!("Falha ao decodificar TXD '{resolved}': {e}"))?;
    let file_name = Path::new(&txd_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output.txd")
        .to_string();
    Ok((dict, resolved, file_name))
}

pub(crate) fn save_txd_dict(
    session: &EngineSession,
    dict: &TexDictionary,
    file_name: &str,
    direct_path: Option<&Path>,
    target: &SaveTarget,
    summary: String,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta está desabilitada nesta sessão. Use save_mode='modloader'.".to_string());
    }
    let bytes = dict
        .to_bytes()
        .map_err(|e| format!("Falha ao serializar TXD: {e}"))?;

    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let root = session.require_gta_root()?;
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = ml_root.join(file_name);
            let rel = write_modloader_file(root, &dest, &bytes)?;
            record_change(
                Some(root),
                "txd",
                "Salvar TXD no ModLoader (MCP)",
                summary,
                None,
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(rel)
        }
        SaveTarget::Direct => {
            let dest = direct_path
                .map(|p| p.to_path_buf())
                .ok_or_else(|| "Para save_mode='direct' em TXD, informe `output_path` ou abra um arquivo .txd em disco.".to_string())?;
            let _ = ensure_backup(&dest)?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Falha ao criar pasta {}: {e}", parent.display()))?;
            }
            fs::write(&dest, &bytes)
                .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
            let shown = session
                .gta_root
                .as_deref()
                .map(|r| display_rel(r, &dest))
                .unwrap_or_else(|| dest.display().to_string());
            record_change(
                session.gta_root.as_deref(),
                "txd",
                "Salvar TXD Direto (MCP)",
                summary,
                None,
                false,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(shown)
        }
    }
}

pub fn txd_inspect(session: &EngineSession, txd_source: &str) -> Result<TxdInspectResult, String> {
    let (dict, resolved, _) = load_txd_from_source(session, txd_source)?;
    let textures = dict
        .textures
        .iter()
        .enumerate()
        .map(|(index, t)| TxdTextureSummary {
            index,
            name: t.name.clone(),
            mask_name: t.mask_name.clone(),
            width: t.width(),
            height: t.height(),
            mipmap_count: t.mipmaps.len(),
            compression: format!("{:?}", t.compression),
            has_alpha: t.has_alpha,
            is_power_of_two: t.is_power_of_two(),
        })
        .collect();
    Ok(TxdInspectResult {
        source: resolved,
        rw_version: format!("{:?}", dict.rw_version),
        texture_count: dict.textures.len(),
        textures,
    })
}

pub fn encode_rgba_png(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let img = RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| format!("Buffer RGBA incompatível para {width}x{height}."))?;
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| format!("Falha ao codificar PNG: {e}"))?;
    Ok(out.into_inner())
}

pub fn txd_export_texture_png(
    session: &EngineSession,
    txd_source: &str,
    texture_name: &str,
    output_png_path: Option<&Path>,
) -> Result<(Vec<u8>, u32, u32, Option<String>), String> {
    let (dict, _, _) = load_txd_from_source(session, txd_source)?;
    let tex = dict
        .textures
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(texture_name))
        .ok_or_else(|| format!("Textura '{texture_name}' não encontrada em '{txd_source}'."))?;
    let mip = tex
        .mipmaps
        .first()
        .ok_or_else(|| format!("Textura '{texture_name}' não possui mipmap nível 0."))?;
    let png_bytes = encode_rgba_png(&mip.rgba, mip.width, mip.height)?;
    let saved_path = if let Some(out) = output_png_path {
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Falha ao criar pasta {}: {e}", parent.display()))?;
        }
        fs::write(out, &png_bytes)
            .map_err(|e| format!("Falha ao gravar PNG {}: {e}", out.display()))?;
        Some(out.display().to_string())
    } else {
        None
    };
    Ok((png_bytes, mip.width, mip.height, saved_path))
}

pub fn txd_upsert_texture(
    session: &EngineSession,
    txd_source: &str,
    texture_name: &str,
    image_path: &Path,
    compression: Option<&str>,
    gen_mipmaps: bool,
    create_if_missing: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<String, String> {
    let (mut dict, file_name) = match load_txd_from_source(session, txd_source) {
        Ok((d, _, fname)) => (d, fname),
        Err(_) if create_if_missing => {
            let fname = if txd_source.to_ascii_lowercase().ends_with(".txd") {
                Path::new(txd_source)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("custom.txd")
                    .to_string()
            } else {
                format!("{txd_source}.txd")
            };
            (TexDictionary::new(Platform::D3D9, RwVersion::GTASA_PC), fname)
        }
        Err(e) => return Err(e),
    };

    let comp = parse_compression_opt(compression).unwrap_or(Compression::Dxt1);
    let new_tex = Texture::from_image_file(
        image_path,
        texture_name.to_string(),
        String::new(),
        Platform::D3D9,
        dict.rw_version,
        comp,
        RasterFormat::Default,
        PaletteType::None,
        gen_mipmaps,
        None,
    )
    .map_err(|e| format!("Falha ao importar imagem {}: {e}", image_path.display()))?;

    if let Some(pos) = dict
        .textures
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(texture_name))
    {
        dict.textures[pos] = new_tex;
    } else {
        dict.textures.push(new_tex);
    }

    let direct_p = output_path.or_else(|| {
        let p = Path::new(txd_source);
        if p.is_file() { Some(p) } else { None }
    });

    save_txd_dict(
        session,
        &dict,
        &file_name,
        direct_p,
        target,
        format!("Upsert textura '{texture_name}' em {file_name}"),
    )
}

pub fn txd_transform(
    session: &EngineSession,
    txd_source: &str,
    operation: &str,
    texture_name: Option<&str>,
    width: Option<u32>,
    height: Option<u32>,
    compression: Option<&str>,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<String, String> {
    let (mut dict, _, file_name) = load_txd_from_source(session, txd_source)?;
    let op = operation.trim().to_ascii_lowercase();

    match op.as_str() {
        "remove" => {
            let name = texture_name.ok_or_else(|| "Informe `texture_name` para remover.".to_string())?;
            let before = dict.textures.len();
            dict.textures.retain(|t| !t.name.eq_ignore_ascii_case(name));
            if dict.textures.len() == before {
                return Err(format!("Textura '{name}' não encontrada em {file_name}."));
            }
        }
        "resize" => {
            let name = texture_name.ok_or_else(|| "Informe `texture_name` para resize.".to_string())?;
            let w = width.ok_or_else(|| "Informe `width`.".to_string())?;
            let h = height.ok_or_else(|| "Informe `height`.".to_string())?;
            let tex = dict
                .textures
                .iter_mut()
                .find(|t| t.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| format!("Textura '{name}' não encontrada."))?;
            tex.resize(w, h)
                .map_err(|e| format!("Falha ao redimensionar: {e}"))?;
        }
        "flip_vertical" => {
            let name = texture_name.ok_or_else(|| "Informe `texture_name`.".to_string())?;
            let tex = dict
                .textures
                .iter_mut()
                .find(|t| t.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| format!("Textura '{name}' não encontrada."))?;
            for mip in &mut tex.mipmaps {
                let row_bytes = (mip.width as usize) * 4;
                if row_bytes > 0 && mip.height > 1 {
                    let h = mip.height as usize;
                    for y in 0..(h / 2) {
                        let top = y * row_bytes;
                        let bot = (h - 1 - y) * row_bytes;
                        for x in 0..row_bytes {
                            mip.rgba.swap(top + x, bot + x);
                        }
                    }
                }
            }
        }
        "generate_mipmaps" => {
            for tex in &mut dict.textures {
                if texture_name.is_none() || texture_name.is_some_and(|n| tex.name.eq_ignore_ascii_case(n)) {
                    tex.generate_mipmaps(None)
                        .map_err(|e| format!("Falha ao gerar mipmaps: {e}"))?;
                }
            }
        }
        "clear_mipmaps" => {
            for tex in &mut dict.textures {
                if texture_name.is_none() || texture_name.is_some_and(|n| tex.name.eq_ignore_ascii_case(n)) {
                    tex.clear_mipmaps();
                }
            }
        }
        "compress" => {
            let comp = parse_compression_opt(compression).unwrap_or(Compression::Dxt1);
            for tex in &mut dict.textures {
                if texture_name.is_none() || texture_name.is_some_and(|n| tex.name.eq_ignore_ascii_case(n)) {
                    tex.compression = if comp == Compression::Dxt1 && tex.has_alpha {
                        Compression::Dxt3
                    } else {
                        comp
                    };
                }
            }
        }
        "decompress" => {
            for tex in &mut dict.textures {
                if texture_name.is_none() || texture_name.is_some_and(|n| tex.name.eq_ignore_ascii_case(n)) {
                    tex.compression = Compression::None;
                    tex.raster_format = if tex.has_alpha {
                        RasterFormat::C8888
                    } else {
                        RasterFormat::C888
                    };
                    tex.depth = 32;
                }
            }
        }
        "zmodeler_rename_alphas" => {
            for tex in &mut dict.textures {
                if tex.has_alpha && tex.mask_name.is_empty() {
                    tex.mask_name = format!("{}a", tex.name);
                }
            }
        }
        other => {
            return Err(format!(
                "Operação TXD inválida '{other}'. Use: remove, resize, flip_vertical, generate_mipmaps, clear_mipmaps, compress, decompress, zmodeler_rename_alphas."
            ));
        }
    }

    let direct_p = output_path.or_else(|| {
        let p = Path::new(txd_source);
        if p.is_file() { Some(p) } else { None }
    });

    save_txd_dict(
        session,
        &dict,
        &file_name,
        direct_p,
        target,
        format!("Transformação TXD '{op}' em {file_name}"),
    )
}

// =========================================================================
// DFF & COL OPERATIONS
// =========================================================================

pub fn dff_inspect_and_check(
    session: &EngineSession,
    dff_source: &str,
) -> Result<DffCheckResult, String> {
    let name = if dff_source.to_ascii_lowercase().ends_with(".dff") || Path::new(dff_source).is_file() {
        dff_source.to_string()
    } else {
        format!("{dff_source}.dff")
    };
    let (bytes, resolved) = session.find_entry_bytes(&name)?;
    let inspection = inspect_dff(&bytes).map_err(|e| format!("Falha ao inspecionar DFF: {e}"))?;

    // Check missing textures against the model's associated TXD chain if known in catalog
    let stem = Path::new(&name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let txd_base = session
        .catalog
        .models
        .iter()
        .find(|m| m.model_name.eq_ignore_ascii_case(&stem))
        .map(|m| m.txd_name.clone())
        .unwrap_or_else(|| stem.clone());

    let rel = session.resolve_txd_relations(&txd_base);
    let mut available_tex = std::collections::HashSet::new();
    let mut resolved_txds = Vec::new();
    for txd_name in &rel.parent_chain {
        if let Ok((dict, src, _)) = load_txd_from_source(session, txd_name) {
            resolved_txds.push(src);
            for t in &dict.textures {
                available_tex.insert(t.name.to_ascii_lowercase());
            }
        }
    }

    let missing_textures = inspection
        .diffuse_textures
        .iter()
        .filter(|t| !available_tex.contains(&t.to_ascii_lowercase()))
        .cloned()
        .collect();

    Ok(DffCheckResult {
        source: resolved,
        inspection,
        missing_textures,
        resolved_txds,
    })
}

pub fn dff_flip_uvs_save(
    session: &EngineSession,
    dff_source: &str,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<String, String> {
    if !target.is_modloader() && !session.allow_direct_write {
        return Err("Escrita direta está desabilitada nesta sessão. Use save_mode='modloader'.".to_string());
    }
    let name = if dff_source.to_ascii_lowercase().ends_with(".dff") || Path::new(dff_source).is_file() {
        dff_source.to_string()
    } else {
        format!("{dff_source}.dff")
    };
    let (bytes, _) = session.find_entry_bytes(&name)?;
    let (flipped, count) = flip_dff_uvs(&bytes).map_err(|e| format!("Falha ao inverter UVs: {e}"))?;
    let file_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("flipped.dff");

    match target {
        SaveTarget::ModLoader { mod_folder } => {
            let root = session.require_gta_root()?;
            let ml_root = modloader_mod_root(root, mod_folder.as_deref())?;
            let dest = ml_root.join(file_name);
            let rel = write_modloader_file(root, &dest, &flipped)?;
            record_change(
                Some(root),
                "dff",
                "Inverter UVs DFF (MCP)",
                format!("UVs invertidas ({count} coords) em {file_name}"),
                None,
                true,
                Some("mcp"),
                vec![make_file_target(&dest, None)],
            );
            Ok(format!("{rel} ({count} UVs invertidas)"))
        }
        SaveTarget::Direct => {
            let dest = output_path
                .map(|p| p.to_path_buf())
                .ok_or_else(|| "Informe `output_path` para save_mode='direct'.".to_string())?;
            let _ = ensure_backup(&dest)?;
            fs::write(&dest, &flipped)
                .map_err(|e| format!("Falha ao salvar {}: {e}", dest.display()))?;
            Ok(format!("{} ({count} UVs invertidas)", dest.display()))
        }
    }
}

pub fn col_inspect(session: &EngineSession, col_source: &str) -> Result<Vec<ColModel>, String> {
    let name = if col_source.to_ascii_lowercase().ends_with(".col") || Path::new(col_source).is_file() {
        col_source.to_string()
    } else {
        format!("{col_source}.col")
    };
    let (bytes, _) = session.find_entry_bytes(&name)?;
    parse_col_archive(&bytes).map_err(|e| format!("Falha ao decodificar COL: {e}"))
}
