use crate::img::ImgArchive;
use rayon::prelude::*;
use rw_core::codecs::save_external_image;
use rw_core::{
    AddressingMode, Compression, FilterMode, PaletteType, Platform, RasterFormat, RwVersion,
    TexDictionary, Texture, TxdReadOptions,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MassExportLayout {
    TextureNameOnly,
    PrefixedWithTxd,
    SeparateFolders,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MassExportOptions {
    pub input_root: String,
    pub output_root: String,
    pub format_ext: String,
    pub layout: MassExportLayout,
    pub include_img_archives: bool,
    pub tolerant_block_lengths: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MassConvertOptions {
    pub input_root: String,
    pub output_root: String,
    pub target_platform_id: u32,
    pub target_rw_version: String,
    pub compress_textures: bool,
    pub prefer_dxt5_for_alpha: bool,
    pub generate_mipmaps: bool,
    pub clear_mipmaps: bool,
    pub max_mip_levels: Option<u8>,
    pub improve_filtering: bool,
    pub reconstruct_img_archives: bool,
    pub tolerant_block_lengths: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MassBuildOptions {
    pub input_root: String,
    pub output_root: String,
    pub target_platform_id: u32,
    pub target_rw_version: String,
    pub compress_textures: bool,
    pub prefer_dxt5_for_alpha: bool,
    pub palettized: bool,
    pub palette_type: PaletteType,
    pub generate_mipmaps: bool,
    pub max_mip_levels: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatchSummary {
    pub files_processed: usize,
    pub textures_processed: usize,
    pub img_archives_processed: usize,
    pub errors: Vec<String>,
}

fn sanitize_filename(name: &str, fallback: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn export_txd_textures(
    txd_stem: &str,
    dict: &TexDictionary,
    out_root: &Path,
    ext: &str,
    layout: MassExportLayout,
) -> Result<usize, String> {
    let mut exported = 0usize;
    let folder = match layout {
        MassExportLayout::SeparateFolders => {
            let sub = out_root.join(sanitize_filename(txd_stem, "txd"));
            std::fs::create_dir_all(&sub).map_err(|e| e.to_string())?;
            sub
        }
        _ => out_root.to_path_buf(),
    };

    for (i, tex) in dict.textures.iter().enumerate() {
        let Some(base) = tex.mipmaps.first() else {
            continue;
        };
        let tex_safe = sanitize_filename(&tex.name, &format!("tex_{i}"));
        let file_name = match layout {
            MassExportLayout::TextureNameOnly | MassExportLayout::SeparateFolders => {
                format!("{tex_safe}.{ext}")
            }
            MassExportLayout::PrefixedWithTxd => {
                format!("{}_{}.{ext}", sanitize_filename(txd_stem, "txd"), tex_safe)
            }
        };
        let dest = folder.join(file_name);
        if ext == "dds" && tex.compression != Compression::None {
            let encoded = tex.encode_dxt_mipmaps().map_err(|e| e.to_string())?;
            save_external_image(
                &dest,
                base.width,
                base.height,
                &base.rgba,
                Some((tex.compression, &encoded)),
            )
            .map_err(|e| e.to_string())?;
        } else {
            save_external_image(&dest, base.width, base.height, &base.rgba, None)
                .map_err(|e| e.to_string())?;
        }
        exported += 1;
    }
    Ok(exported)
}

/// Mass Export all textures from `.txd` files (and optionally `.img` archives) under `input_root`.
pub fn run_mass_export(opts: &MassExportOptions) -> Result<BatchSummary, String> {
    let in_root = PathBuf::from(&opts.input_root);
    let out_root = PathBuf::from(&opts.output_root);
    std::fs::create_dir_all(&out_root).map_err(|e| e.to_string())?;
    let ext = opts.format_ext.trim_start_matches('.').to_ascii_lowercase();
    let read_opts = TxdReadOptions {
        tolerant_block_lengths: opts.tolerant_block_lengths,
    };

    let mut txd_files = Vec::new();
    let mut img_files = Vec::new();
    for entry in WalkDir::new(&in_root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let p = entry.path().to_path_buf();
        match p
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("txd") => txd_files.push(p),
            Some("img") if opts.include_img_archives => img_files.push(p),
            _ => {}
        }
    }

    let txd_results: Vec<Result<usize, String>> = txd_files
        .par_iter()
        .map(|p| {
            let bytes = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
            let dict = TexDictionary::from_bytes(&bytes, read_opts)
                .map_err(|e| format!("{}: {e}", p.display()))?;
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("txd");
            export_txd_textures(stem, &dict, &out_root, &ext, opts.layout)
        })
        .collect();

    let mut summary = BatchSummary::default();
    for res in txd_results {
        match res {
            Ok(n) => {
                summary.files_processed += 1;
                summary.textures_processed += n;
            }
            Err(e) => summary.errors.push(e),
        }
    }

    for img_path in img_files {
        match ImgArchive::open(&img_path) {
            Ok(archive) => {
                summary.img_archives_processed += 1;
                for entry in &archive.entries {
                    if entry.ext != "txd" {
                        continue;
                    }
                    match archive
                        .read_entry_bytes(entry.index)
                        .map_err(|e| e.to_string())
                        .and_then(|b| TexDictionary::from_bytes(&b, read_opts).map_err(|e| e.to_string()))
                    {
                        Ok(dict) => {
                            let stem = Path::new(&entry.name)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or(&entry.name);
                            match export_txd_textures(stem, &dict, &out_root, &ext, opts.layout) {
                                Ok(n) => {
                                    summary.files_processed += 1;
                                    summary.textures_processed += n;
                                }
                                Err(e) => summary.errors.push(format!("{}/{}: {e}", img_path.display(), entry.name)),
                            }
                        }
                        Err(e) => summary.errors.push(format!("{}/{}: {e}", img_path.display(), entry.name)),
                    }
                }
            }
            Err(e) => summary.errors.push(format!("{}: {e}", img_path.display())),
        }
    }

    Ok(summary)
}

fn convert_dictionary(
    dict: &mut TexDictionary,
    platform: Platform,
    rw_version: RwVersion,
    opts: &MassConvertOptions,
) -> Result<usize, String> {
    dict.set_version(platform, rw_version);
    for tex in &mut dict.textures {
        if opts.clear_mipmaps {
            tex.clear_mipmaps();
        } else if opts.generate_mipmaps && tex.is_power_of_two() {
            tex.generate_mipmaps(opts.max_mip_levels)
                .map_err(|e| e.to_string())?;
        }
        if opts.improve_filtering {
            tex.filter_mode = if tex.mipmaps.len() > 1 {
                FilterMode::LinearMipLinear
            } else {
                FilterMode::Linear
            };
        }
        if opts.compress_textures && tex.is_power_of_two() {
            tex.palette_type = PaletteType::None;
            if tex.has_alpha {
                tex.compression = if opts.prefer_dxt5_for_alpha {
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
    }
    Ok(dict.textures.len())
}

/// Mass Convert `.txd` hierarchies (and optionally reconstruct `.img` archives) in parallel (Magic.TXD TxdGen workflow).
pub fn run_mass_convert(opts: &MassConvertOptions) -> Result<BatchSummary, String> {
    let in_root = PathBuf::from(&opts.input_root);
    let out_root = PathBuf::from(&opts.output_root);
    std::fs::create_dir_all(&out_root).map_err(|e| e.to_string())?;

    let platform = Platform::from_id(opts.target_platform_id);
    let rw_version = RwVersion::parse_str(&opts.target_rw_version, 0xFFFF)
        .ok_or_else(|| format!("Invalid RW version '{}'", opts.target_rw_version))?;
    let read_opts = TxdReadOptions {
        tolerant_block_lengths: opts.tolerant_block_lengths,
    };

    let mut txd_files = Vec::new();
    let mut img_files = Vec::new();
    for entry in WalkDir::new(&in_root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let p = entry.path().to_path_buf();
        match p
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("txd") => txd_files.push(p),
            Some("img") if opts.reconstruct_img_archives => img_files.push(p),
            _ => {}
        }
    }

    let txd_results: Vec<Result<usize, String>> = txd_files
        .par_iter()
        .map(|src| {
            let rel = src.strip_prefix(&in_root).unwrap_or(src);
            let dst = out_root.join(rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let bytes = std::fs::read(src).map_err(|e| format!("{}: {e}", src.display()))?;
            let mut dict = TexDictionary::from_bytes(&bytes, read_opts)
                .map_err(|e| format!("{}: {e}", src.display()))?;
            let count = convert_dictionary(&mut dict, platform, rw_version, opts)?;
            let out_bytes = dict
                .to_bytes()
                .map_err(|e| format!("{}: {e}", src.display()))?;
            std::fs::write(&dst, out_bytes).map_err(|e| format!("{}: {e}", dst.display()))?;
            Ok(count)
        })
        .collect();

    let mut summary = BatchSummary::default();
    for res in txd_results {
        match res {
            Ok(n) => {
                summary.files_processed += 1;
                summary.textures_processed += n;
            }
            Err(e) => summary.errors.push(e),
        }
    }

    // Reconstruct IMG archives with all contained TXDs converted cleanly
    for src_img in img_files {
        let rel = src_img.strip_prefix(&in_root).unwrap_or(&src_img);
        let dst_img = out_root.join(rel);
        if let Some(parent) = dst_img.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match ImgArchive::open(&src_img) {
            Ok(src_archive) => {
                match ImgArchive::create_new(&dst_img, src_archive.version) {
                    Ok(mut dst_archive) => {
                        for entry in &src_archive.entries {
                            match src_archive.read_entry_bytes(entry.index) {
                                Ok(raw) => {
                                    if entry.ext == "txd" {
                                        match TexDictionary::from_bytes(&raw, read_opts) {
                                            Ok(mut dict) => {
                                                match convert_dictionary(&mut dict, platform, rw_version, opts)
                                                    .and_then(|n| dict.to_bytes().map(|b| (n, b)).map_err(|e| e.to_string()))
                                                {
                                                    Ok((n, converted)) => {
                                                        if let Err(e) = dst_archive.add_entry(&entry.name, &converted) {
                                                            summary.errors.push(format!("{}/{}: {e}", dst_img.display(), entry.name));
                                                        } else {
                                                            summary.files_processed += 1;
                                                            summary.textures_processed += n;
                                                        }
                                                    }
                                                    Err(e) => {
                                                        summary.errors.push(format!("{}/{}: {e}", src_img.display(), entry.name));
                                                        let _ = dst_archive.add_entry(&entry.name, &raw);
                                                    }
                                                }
                                            }
                                            Err(e) => {
                                                summary.errors.push(format!("{}/{}: {e}", src_img.display(), entry.name));
                                                let _ = dst_archive.add_entry(&entry.name, &raw);
                                            }
                                        }
                                    } else if let Err(e) = dst_archive.add_entry(&entry.name, &raw) {
                                        summary.errors.push(format!("{}/{}: {e}", dst_img.display(), entry.name));
                                    }
                                }
                                Err(e) => summary.errors.push(format!("{}/{}: {e}", src_img.display(), entry.name)),
                            }
                        }
                        summary.img_archives_processed += 1;
                    }
                    Err(e) => summary.errors.push(format!("{}: {e}", dst_img.display())),
                }
            }
            Err(e) => summary.errors.push(format!("{}: {e}", src_img.display())),
        }
    }

    Ok(summary)
}

#[derive(Default)]
struct FolderBuildOverrides {
    compressed: Option<bool>,
    palettized: Option<bool>,
    gen_mipmaps: Option<bool>,
    u_addr: Option<AddressingMode>,
    v_addr: Option<AddressingMode>,
    filtering: Option<FilterMode>,
}

fn parse_folder_build_ini(dir: &Path) -> FolderBuildOverrides {
    let mut ov = FolderBuildOverrides::default();
    let ini_path = ["build.ini", "txdbuild.ini"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.exists());
    let Some(path) = ini_path else {
        return ov;
    };
    let Ok(content) = std::fs::read_to_string(path) else {
        return ov;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') || trimmed.starts_with('[') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().to_ascii_lowercase();
        let as_bool = matches!(val.as_str(), "1" | "true" | "yes");
        match key.as_str() {
            "compressed" => ov.compressed = Some(as_bool),
            "palettized" => ov.palettized = Some(as_bool),
            "genmipmaps" | "generatemipmaps" => ov.gen_mipmaps = Some(as_bool),
            "uaddress" | "u_address" | "uaddressing" => {
                ov.u_addr = Some(match val.as_str() {
                    "clamp" => AddressingMode::Clamp,
                    "mirror" => AddressingMode::Mirror,
                    "border" => AddressingMode::Border,
                    _ => AddressingMode::Wrap,
                });
            }
            "vaddress" | "v_address" | "vaddressing" => {
                ov.v_addr = Some(match val.as_str() {
                    "clamp" => AddressingMode::Clamp,
                    "mirror" => AddressingMode::Mirror,
                    "border" => AddressingMode::Border,
                    _ => AddressingMode::Wrap,
                });
            }
            "filtering" => {
                ov.filtering = Some(match val.as_str() {
                    "point" | "nearest" => FilterMode::Nearest,
                    "linear" => FilterMode::Linear,
                    "point_mip_point" => FilterMode::MipNearest,
                    "point_mip_linear" => FilterMode::MipLinear,
                    "linear_mip_point" => FilterMode::LinearMipNearest,
                    _ => FilterMode::LinearMipLinear,
                });
            }
            _ => {}
        }
    }
    ov
}

const BUILD_IMAGE_EXTS: &[&str] = &["png", "dds", "tga", "bmp", "jpg", "jpeg", "tif", "tiff"];

/// Mass Build `.txd` files from folder hierarchies of images (Magic.TXD Mass Build workflow with optional `build.ini`).
pub fn run_mass_build(opts: &MassBuildOptions) -> Result<BatchSummary, String> {
    let in_root = PathBuf::from(&opts.input_root);
    let out_root = PathBuf::from(&opts.output_root);
    std::fs::create_dir_all(&out_root).map_err(|e| e.to_string())?;

    let platform = Platform::from_id(opts.target_platform_id);
    let rw_version = RwVersion::parse_str(&opts.target_rw_version, 0xFFFF)
        .ok_or_else(|| format!("Invalid RW version '{}'", opts.target_rw_version))?;

    // Group images by parent directory -> each directory containing images becomes one `<dir_name>.txd`
    let mut dirs: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for entry in WalkDir::new(&in_root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let p = entry.path();
        let is_img = p
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| BUILD_IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()));
        if is_img {
            if let Some(parent) = p.parent() {
                dirs.entry(parent.to_path_buf()).or_default().push(p.to_path_buf());
            }
        }
    }

    let tasks: Vec<(PathBuf, Vec<PathBuf>)> = dirs.into_iter().collect();
    let results: Vec<Result<usize, String>> = tasks
        .par_iter()
        .map(|(dir, imgs)| {
            let ov = parse_folder_build_ini(dir);
            let compressed = ov.compressed.unwrap_or(opts.compress_textures);
            let palettized = ov.palettized.unwrap_or(opts.palettized);
            let gen_mips = ov.gen_mipmaps.unwrap_or(opts.generate_mipmaps);

            let mut dict = TexDictionary::new(platform, rw_version);
            let mut sorted = imgs.clone();
            sorted.sort();

            for img_path in sorted {
                let name = img_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("texture")
                    .chars()
                    .take(31)
                    .collect::<String>();

                let comp = if compressed {
                    if opts.prefer_dxt5_for_alpha {
                        Compression::Dxt5
                    } else {
                        Compression::Dxt1
                    }
                } else {
                    Compression::None
                };
                let pal = if !compressed && palettized {
                    opts.palette_type
                } else {
                    PaletteType::None
                };

                let mut tex = Texture::from_image_file(
                    &img_path,
                    name,
                    String::new(),
                    platform,
                    rw_version,
                    comp,
                    RasterFormat::C8888,
                    pal,
                    gen_mips,
                    opts.max_mip_levels,
                )
                .map_err(|e| format!("{}: {e}", img_path.display()))?;

                // Downgrade DXT5 to DXT1 when the loaded image is opaque
                if compressed && !tex.has_alpha && tex.compression == Compression::Dxt5 {
                    tex.compression = Compression::Dxt1;
                    tex.raster_format = RasterFormat::C565;
                    tex.depth = 16;
                }
                if !tex.is_power_of_two() && tex.compression != Compression::None {
                    tex.compression = Compression::None;
                    tex.raster_format = if tex.has_alpha {
                        RasterFormat::C8888
                    } else {
                        RasterFormat::C888
                    };
                    tex.depth = 32;
                }
                if let Some(u) = ov.u_addr {
                    tex.u_addressing = u;
                }
                if let Some(v) = ov.v_addr {
                    tex.v_addressing = v;
                }
                if let Some(f) = ov.filtering {
                    tex.filter_mode = f;
                }
                dict.textures.push(tex);
            }

            let txd_name = dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("output");
            let rel_parent = dir
                .parent()
                .and_then(|p| p.strip_prefix(&in_root).ok())
                .unwrap_or(Path::new(""));
            let out_dir = out_root.join(rel_parent);
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let out_txd = out_dir.join(format!("{txd_name}.txd"));
            let bytes = dict
                .to_bytes()
                .map_err(|e| format!("{}: {e}", out_txd.display()))?;
            std::fs::write(&out_txd, bytes).map_err(|e| format!("{}: {e}", out_txd.display()))?;
            Ok(dict.textures.len())
        })
        .collect();

    let mut summary = BatchSummary::default();
    for res in results {
        match res {
            Ok(n) => {
                summary.files_processed += 1;
                summary.textures_processed += n;
            }
            Err(e) => summary.errors.push(e),
        }
    }

    Ok(summary)
}
