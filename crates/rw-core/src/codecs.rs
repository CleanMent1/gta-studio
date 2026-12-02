use crate::dds::{dxt_mip_size, read_dds, write_dds, DdsImage};
use crate::error::{RwError, RwResult};
use crate::raster::{d3d_format, Compression, PaletteType, RasterFormat};
use image::imageops::FilterType;
use image::{ImageFormat, RgbaImage};
use std::io::Cursor;
use std::path::Path;

/// Decompress DXT1 / DXT3 / DXT5 blocks into RGBA8 (`width * height * 4` bytes).
pub fn decompress_dxt(
    data: &[u8],
    width: u32,
    height: u32,
    compression: Compression,
) -> RwResult<Vec<u8>> {
    let fmt = match compression {
        Compression::Dxt1 => texpresso::Format::Bc1,
        Compression::Dxt3 => texpresso::Format::Bc2,
        Compression::Dxt5 => texpresso::Format::Bc3,
        Compression::None => return Err(RwError::Codec("Not a compressed format".into())),
    };
    let expected = dxt_mip_size(width, height, compression);
    let mut padded;
    let src = if data.len() < expected {
        padded = vec![0u8; expected];
        padded[..data.len()].copy_from_slice(data);
        &padded[..]
    } else {
        &data[..expected]
    };
    let mut out = vec![0u8; (width as usize) * (height as usize) * 4];
    fmt.decompress(src, width as usize, height as usize, &mut out);
    Ok(out)
}

/// Compress RGBA8 pixels into DXT1 / DXT3 / DXT5 blocks using `texpresso` (libsquish algorithm).
pub fn compress_dxt(
    rgba: &[u8],
    width: u32,
    height: u32,
    compression: Compression,
    high_quality: bool,
) -> RwResult<Vec<u8>> {
    let expected_rgba = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected_rgba {
        return Err(RwError::Codec(format!(
            "RGBA length mismatch: expected {expected_rgba}, got {}",
            rgba.len()
        )));
    }
    let fmt = match compression {
        Compression::Dxt1 => texpresso::Format::Bc1,
        Compression::Dxt3 => texpresso::Format::Bc2,
        Compression::Dxt5 => texpresso::Format::Bc3,
        Compression::None => return Err(RwError::Codec("Cannot compress with Compression::None".into())),
    };
    let params = texpresso::Params {
        algorithm: if high_quality {
            texpresso::Algorithm::ClusterFit
        } else {
            texpresso::Algorithm::RangeFit
        },
        weights: texpresso::COLOUR_WEIGHTS_PERCEPTUAL,
        weigh_colour_by_alpha: compression != Compression::Dxt1,
    };
    let out_size = dxt_mip_size(width, height, compression);
    let mut out = vec![0u8; out_size];
    fmt.compress(rgba, width as usize, height as usize, params, &mut out);
    Ok(out)
}

/// Decode uncompressed PC Direct3D8/9 raster bytes into RGBA8.
pub fn decode_uncompressed_pc(
    data: &[u8],
    width: u32,
    height: u32,
    raster_format: RasterFormat,
    depth: u8,
    d3d_fmt: u32,
) -> RwResult<Vec<u8>> {
    let pixel_count = (width as usize) * (height as usize);
    let mut out = vec![0u8; pixel_count * 4];

    // Special D3D9 formats (A8, V8U8, L8)
    if d3d_fmt == d3d_format::A8 {
        for (i, &a) in data.iter().take(pixel_count).enumerate() {
            let o = i * 4;
            out[o] = 255;
            out[o + 1] = 255;
            out[o + 2] = 255;
            out[o + 3] = a;
        }
        return Ok(out);
    }
    if d3d_fmt == d3d_format::V8U8 {
        for (i, chunk) in data.chunks_exact(2).take(pixel_count).enumerate() {
            let u = (chunk[0] as i8) as i16 + 128;
            let v = (chunk[1] as i8) as i16 + 128;
            let o = i * 4;
            out[o] = u.clamp(0, 255) as u8;
            out[o + 1] = v.clamp(0, 255) as u8;
            out[o + 2] = 255;
            out[o + 3] = 255;
        }
        return Ok(out);
    }

    match (raster_format, depth) {
        (RasterFormat::C8888, 32) | (RasterFormat::Default, 32) => {
            for (i, px) in data.chunks_exact(4).take(pixel_count).enumerate() {
                let o = i * 4;
                out[o] = px[2];     // R
                out[o + 1] = px[1]; // G
                out[o + 2] = px[0]; // B
                out[o + 3] = px[3]; // A
            }
        }
        (RasterFormat::C888, 32) => {
            for (i, px) in data.chunks_exact(4).take(pixel_count).enumerate() {
                let o = i * 4;
                out[o] = px[2];
                out[o + 1] = px[1];
                out[o + 2] = px[0];
                out[o + 3] = 255;
            }
        }
        (RasterFormat::C888, 24) | (RasterFormat::Default, 24) => {
            for (i, px) in data.chunks_exact(3).take(pixel_count).enumerate() {
                let o = i * 4;
                out[o] = px[2];
                out[o + 1] = px[1];
                out[o + 2] = px[0];
                out[o + 3] = 255;
            }
        }
        (RasterFormat::C565, 16) => {
            for (i, px) in data.chunks_exact(2).take(pixel_count).enumerate() {
                let v = u16::from_le_bytes([px[0], px[1]]);
                let r = (((v >> 11) & 0x1F) * 255 / 31) as u8;
                let g = (((v >> 5) & 0x3F) * 255 / 63) as u8;
                let b = ((v & 0x1F) * 255 / 31) as u8;
                let o = i * 4;
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = 255;
            }
        }
        (RasterFormat::C1555, 16) => {
            for (i, px) in data.chunks_exact(2).take(pixel_count).enumerate() {
                let v = u16::from_le_bytes([px[0], px[1]]);
                let a = if (v & 0x8000) != 0 { 255 } else { 0 };
                let r = (((v >> 10) & 0x1F) * 255 / 31) as u8;
                let g = (((v >> 5) & 0x1F) * 255 / 31) as u8;
                let b = ((v & 0x1F) * 255 / 31) as u8;
                let o = i * 4;
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = a;
            }
        }
        (RasterFormat::C555, 16) => {
            for (i, px) in data.chunks_exact(2).take(pixel_count).enumerate() {
                let v = u16::from_le_bytes([px[0], px[1]]);
                let r = (((v >> 10) & 0x1F) * 255 / 31) as u8;
                let g = (((v >> 5) & 0x1F) * 255 / 31) as u8;
                let b = ((v & 0x1F) * 255 / 31) as u8;
                let o = i * 4;
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = 255;
            }
        }
        (RasterFormat::C4444, 16) => {
            for (i, px) in data.chunks_exact(2).take(pixel_count).enumerate() {
                let v = u16::from_le_bytes([px[0], px[1]]);
                let a = (((v >> 12) & 0x0F) * 17) as u8;
                let r = (((v >> 8) & 0x0F) * 17) as u8;
                let g = (((v >> 4) & 0x0F) * 17) as u8;
                let b = ((v & 0x0F) * 17) as u8;
                let o = i * 4;
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = a;
            }
        }
        (RasterFormat::Lum8, 8) | (_, 8) if d3d_fmt == d3d_format::L8 || raster_format == RasterFormat::Lum8 => {
            for (i, &l) in data.iter().take(pixel_count).enumerate() {
                let o = i * 4;
                out[o] = l;
                out[o + 1] = l;
                out[o + 2] = l;
                out[o + 3] = 255;
            }
        }
        _ => {
            return Err(RwError::UnsupportedRasterFormat {
                raster_format: raster_format.to_bits(),
                depth,
                d3d_format: d3d_fmt,
            });
        }
    }

    Ok(out)
}

/// Encode RGBA8 pixels into uncompressed PC Direct3D8/9 raster bytes.
pub fn encode_uncompressed_pc(
    rgba: &[u8],
    raster_format: RasterFormat,
    depth: u8,
) -> RwResult<Vec<u8>> {
    match (raster_format, depth) {
        (RasterFormat::C8888, 32) | (RasterFormat::Default, 32) => {
            let mut out = Vec::with_capacity(rgba.len());
            for px in rgba.chunks_exact(4) {
                out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
            Ok(out)
        }
        (RasterFormat::C888, 32) => {
            let mut out = Vec::with_capacity(rgba.len());
            for px in rgba.chunks_exact(4) {
                out.extend_from_slice(&[px[2], px[1], px[0], 0xFF]);
            }
            Ok(out)
        }
        (RasterFormat::C888, 24) => {
            let mut out = Vec::with_capacity((rgba.len() / 4) * 3);
            for px in rgba.chunks_exact(4) {
                out.extend_from_slice(&[px[2], px[1], px[0]]);
            }
            Ok(out)
        }
        (RasterFormat::C565, 16) => {
            let mut out = Vec::with_capacity((rgba.len() / 4) * 2);
            for px in rgba.chunks_exact(4) {
                let r = (px[0] as u16) >> 3;
                let g = (px[1] as u16) >> 2;
                let b = (px[2] as u16) >> 3;
                let v = (r << 11) | (g << 5) | b;
                out.extend_from_slice(&v.to_le_bytes());
            }
            Ok(out)
        }
        (RasterFormat::C1555, 16) => {
            let mut out = Vec::with_capacity((rgba.len() / 4) * 2);
            for px in rgba.chunks_exact(4) {
                let a = if px[3] >= 128 { 1u16 } else { 0u16 };
                let r = (px[0] as u16) >> 3;
                let g = (px[1] as u16) >> 3;
                let b = (px[2] as u16) >> 3;
                let v = (a << 15) | (r << 10) | (g << 5) | b;
                out.extend_from_slice(&v.to_le_bytes());
            }
            Ok(out)
        }
        (RasterFormat::C555, 16) => {
            let mut out = Vec::with_capacity((rgba.len() / 4) * 2);
            for px in rgba.chunks_exact(4) {
                let r = (px[0] as u16) >> 3;
                let g = (px[1] as u16) >> 3;
                let b = (px[2] as u16) >> 3;
                let v = (r << 10) | (g << 5) | b;
                out.extend_from_slice(&v.to_le_bytes());
            }
            Ok(out)
        }
        (RasterFormat::C4444, 16) => {
            let mut out = Vec::with_capacity((rgba.len() / 4) * 2);
            for px in rgba.chunks_exact(4) {
                let a = (px[3] as u16) >> 4;
                let r = (px[0] as u16) >> 4;
                let g = (px[1] as u16) >> 4;
                let b = (px[2] as u16) >> 4;
                let v = (a << 12) | (r << 8) | (g << 4) | b;
                out.extend_from_slice(&v.to_le_bytes());
            }
            Ok(out)
        }
        (RasterFormat::Lum8, 8) => {
            let mut out = Vec::with_capacity(rgba.len() / 4);
            for px in rgba.chunks_exact(4) {
                let l = ((px[0] as u32 * 299 + px[1] as u32 * 587 + px[2] as u32 * 114) / 1000) as u8;
                out.push(l);
            }
            Ok(out)
        }
        _ => Err(RwError::UnsupportedRasterFormat {
            raster_format: raster_format.to_bits(),
            depth,
            d3d_format: 0,
        }),
    }
}

/// Decode PAL8 or PAL4 indexed pixel data using an RGBA palette (`[R, G, B, A]` entries).
pub fn decode_palettized(
    indices: &[u8],
    palette_rgba: &[u8],
    width: u32,
    height: u32,
    palette_type: PaletteType,
    has_alpha: bool,
) -> RwResult<Vec<u8>> {
    let pixel_count = (width as usize) * (height as usize);
    let color_count = palette_rgba.len() / 4;
    if color_count == 0 {
        return Err(RwError::Codec("Empty palette".into()));
    }
    let mut out = vec![0u8; pixel_count * 4];

    // PAL4 in RW PC can be stored either as 1 byte per pixel (common in D3D8/9) or packed nibbles.
    let packed_nibbles =
        palette_type == PaletteType::Pal4 && indices.len() < pixel_count && indices.len() >= pixel_count.div_ceil(2);

    if packed_nibbles {
        for i in 0..pixel_count {
            let b = indices[i / 2];
            let idx = if i % 2 == 0 { (b & 0x0F) as usize } else { (b >> 4) as usize };
            let c = idx.min(color_count - 1) * 4;
            let o = i * 4;
            out[o] = palette_rgba[c];
            out[o + 1] = palette_rgba[c + 1];
            out[o + 2] = palette_rgba[c + 2];
            out[o + 3] = if has_alpha { palette_rgba[c + 3] } else { 255 };
        }
    } else {
        for (i, &idx) in indices.iter().take(pixel_count).enumerate() {
            let c = (idx as usize).min(color_count - 1) * 4;
            let o = i * 4;
            out[o] = palette_rgba[c];
            out[o + 1] = palette_rgba[c + 1];
            out[o + 2] = palette_rgba[c + 2];
            out[o + 3] = if has_alpha { palette_rgba[c + 3] } else { 255 };
        }
    }
    Ok(out)
}

/// Quantize a stack of RGBA8 mipmap levels into a shared palette (PAL4 = 16 colors, PAL8 = 256 colors)
/// using `imagequant` (same high-quality libimagequant algorithm as Magic.TXD).
pub fn quantize_mipmaps(
    mipmaps: &[(u32, u32, Vec<u8>)],
    palette_type: PaletteType,
) -> RwResult<(Vec<u8>, Vec<Vec<u8>>)> {
    let max_colors = palette_type.max_colors();
    if max_colors == 0 || mipmaps.is_empty() {
        return Err(RwError::Codec("Invalid palette quantization request".into()));
    }

    let mut liq = imagequant::new();
    liq.set_max_colors(max_colors as u32)
        .map_err(|e| RwError::Codec(format!("imagequant max_colors: {e:?}")))?;
    liq.set_speed(4)
        .map_err(|e| RwError::Codec(format!("imagequant speed: {e:?}")))?;

    // Quantize based on mip level 0 (base texture) and remap all mip levels to that shared palette.
    let (w0, h0, ref rgba0) = mipmaps[0];
    let pixels0: Vec<imagequant::RGBA> = rgba0
        .chunks_exact(4)
        .map(|p| imagequant::RGBA::new(p[0], p[1], p[2], p[3]))
        .collect();
    let mut img0 = liq
        .new_image(pixels0, w0 as usize, h0 as usize, 0.0)
        .map_err(|e| RwError::Codec(format!("imagequant new_image: {e:?}")))?;
    let mut res = liq
        .quantize(&mut img0)
        .map_err(|e| RwError::Codec(format!("imagequant quantize: {e:?}")))?;

    let (pal, idx0) = res
        .remapped(&mut img0)
        .map_err(|e| RwError::Codec(format!("imagequant remap mip0: {e:?}")))?;

    // RW PC stores 256 entries (1024 B) for PAL8, or 16 entries (64 B) / 32 entries (128 B) for PAL4.
    // Standard D3D8/D3D9 PAL4 uses 16 * 4 = 64 bytes (or padded to 32 * 4 = 128 in older RW;
    // here we output exact `max_colors` entries).
    let mut palette_rgba = vec![0u8; max_colors * 4];
    for (i, c) in pal.iter().take(max_colors).enumerate() {
        palette_rgba[i * 4] = c.r;
        palette_rgba[i * 4 + 1] = c.g;
        palette_rgba[i * 4 + 2] = c.b;
        palette_rgba[i * 4 + 3] = c.a;
    }

    let mut indexed_mips = Vec::with_capacity(mipmaps.len());
    indexed_mips.push(idx0);

    for (mw, mh, rgba) in mipmaps.iter().skip(1) {
        let pixels: Vec<imagequant::RGBA> = rgba
            .chunks_exact(4)
            .map(|p| imagequant::RGBA::new(p[0], p[1], p[2], p[3]))
            .collect();
        let mut img = liq
            .new_image(pixels, *mw as usize, *mh as usize, 0.0)
            .map_err(|e| RwError::Codec(format!("imagequant mip image: {e:?}")))?;
        let (_, idx) = res
            .remapped(&mut img)
            .map_err(|e| RwError::Codec(format!("imagequant remap mip: {e:?}")))?;
        indexed_mips.push(idx);
    }

    Ok((palette_rgba, indexed_mips))
}

/// Generate a mipmap chain from a base RGBA8 image down to 1x1 (or `max_levels`).
pub fn generate_mipmap_chain(
    base_rgba: &[u8],
    width: u32,
    height: u32,
    max_levels: Option<u8>,
) -> RwResult<Vec<(u32, u32, Vec<u8>)>> {
    let base = RgbaImage::from_raw(width, height, base_rgba.to_vec()).ok_or_else(|| {
        RwError::InvalidDimensions {
            width,
            height,
            reason: "RGBA buffer size mismatch".into(),
        }
    })?;

    let mut chain = vec![(width, height, base_rgba.to_vec())];
    let limit = max_levels.unwrap_or(16).max(1) as usize;
    let mut mw = width;
    let mut mh = height;

    while chain.len() < limit && (mw > 1 || mh > 1) {
        mw = (mw / 2).max(1);
        mh = (mh / 2).max(1);
        let resized = image::imageops::resize(&base, mw, mh, FilterType::Lanczos3);
        chain.push((mw, mh, resized.into_raw()));
    }

    Ok(chain)
}

/// Resize an RGBA8 buffer to target dimensions using Lanczos3 filtering.
pub fn resize_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    new_width: u32,
    new_height: u32,
) -> RwResult<Vec<u8>> {
    if new_width == 0 || new_height == 0 {
        return Err(RwError::InvalidDimensions {
            width: new_width,
            height: new_height,
            reason: "Dimensions must be non-zero".into(),
        });
    }
    let img = RgbaImage::from_raw(width, height, rgba.to_vec()).ok_or_else(|| {
        RwError::InvalidDimensions {
            width,
            height,
            reason: "RGBA buffer size mismatch".into(),
        }
    })?;
    Ok(image::imageops::resize(&img, new_width, new_height, FilterType::Lanczos3).into_raw())
}

/// Flip an RGBA8 buffer vertically (useful for TGA/UV orientation fixes).
pub fn flip_rgba_vertical(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let stride = (width as usize) * 4;
    let mut out = vec![0u8; rgba.len()];
    for y in 0..(height as usize) {
        let src_off = y * stride;
        let dst_off = ((height as usize) - 1 - y) * stride;
        out[dst_off..dst_off + stride].copy_from_slice(&rgba[src_off..src_off + stride]);
    }
    out
}

/// Check if an RGBA8 buffer has any non-opaque pixel (`alpha < 255`).
pub fn rgba_has_transparency(rgba: &[u8]) -> bool {
    rgba.chunks_exact(4).any(|p| p[3] < 255)
}

/// Result of importing an external image file (PNG, BMP, TGA, JPEG, TIFF, DDS).
#[derive(Debug, Clone)]
pub enum ImportedImage {
    Rgba {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        has_alpha: bool,
    },
    Dds(DdsImage),
}

/// Load PNG, BMP, TGA, JPEG, TIFF, or DDS from disk.
pub fn load_external_image(path: &Path) -> RwResult<ImportedImage> {
    let bytes = std::fs::read(path)?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "dds" || (bytes.len() >= 4 && &bytes[0..4] == b"DDS ") {
        let dds = read_dds(&bytes)?;
        return Ok(ImportedImage::Dds(dds));
    }

    let dyn_img = image::load_from_memory(&bytes)
        .map_err(|e| RwError::Image(format!("Failed to decode {}: {e}", path.display())))?;
    let rgba_img = dyn_img.to_rgba8();
    let (width, height) = rgba_img.dimensions();
    let rgba = rgba_img.into_raw();
    let has_alpha = rgba_has_transparency(&rgba);
    Ok(ImportedImage::Rgba {
        width,
        height,
        rgba,
        has_alpha,
    })
}

/// Export an RGBA8 image (or compressed DDS mipmaps) to PNG, BMP, TGA, JPEG, TIFF, or DDS.
pub fn save_external_image(
    path: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
    dds_compressed: Option<(Compression, &[Vec<u8>])>,
) -> RwResult<()> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    if ext == "dds" {
        let bytes = if let Some((comp, mips)) = dds_compressed {
            write_dds(width, height, comp, mips)?
        } else {
            write_dds(width, height, Compression::None, &[rgba.to_vec()])?
        };
        std::fs::write(path, bytes)?;
        return Ok(());
    }

    let img = RgbaImage::from_raw(width, height, rgba.to_vec()).ok_or_else(|| {
        RwError::InvalidDimensions {
            width,
            height,
            reason: "RGBA size mismatch".into(),
        }
    })?;

    let mut out = Cursor::new(Vec::new());
    match ext.as_str() {
        "png" => img
            .write_to(&mut out, ImageFormat::Png)
            .map_err(|e| RwError::Image(e.to_string()))?,
        "tga" => img
            .write_to(&mut out, ImageFormat::Tga)
            .map_err(|e| RwError::Image(e.to_string()))?,
        "bmp" => image::DynamicImage::ImageRgba8(img)
            .to_rgb8()
            .write_to(&mut out, ImageFormat::Bmp)
            .map_err(|e| RwError::Image(e.to_string()))?,
        "jpg" | "jpeg" => image::DynamicImage::ImageRgba8(img)
            .to_rgb8()
            .write_to(&mut out, ImageFormat::Jpeg)
            .map_err(|e| RwError::Image(e.to_string()))?,
        "tif" | "tiff" => img
            .write_to(&mut out, ImageFormat::Tiff)
            .map_err(|e| RwError::Image(e.to_string()))?,
        other => {
            return Err(RwError::Image(format!(
                "Unsupported export image format: .{other}"
            )))
        }
    }

    std::fs::write(path, out.into_inner())?;
    Ok(())
}

/// Extract grayscale alpha channel as an RGB(A) image (for TXD Workshop's Alpha/Mask export).
pub fn extract_alpha_as_grayscale_rgba(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        let a = px[3];
        out.extend_from_slice(&[a, a, a, 255]);
    }
    out
}

/// Inject a grayscale/RGB image into the alpha channel of a target RGBA8 image
/// (for TXD Workshop's separate Alpha/Mask BMP import workflow).
pub fn inject_alpha_channel(target_rgba: &mut [u8], mask_rgba: &[u8]) -> RwResult<()> {
    if target_rgba.len() != mask_rgba.len() {
        return Err(RwError::Codec(
            "Mask dimensions do not match target texture dimensions".into(),
        ));
    }
    for (dst, src) in target_rgba.chunks_exact_mut(4).zip(mask_rgba.chunks_exact(4)) {
        // Use luminance of the mask image as the new alpha byte
        let lum = ((src[0] as u32 * 299 + src[1] as u32 * 587 + src[2] as u32 * 114) / 1000) as u8;
        dst[3] = lum;
    }
    Ok(())
}

/// Replace only the RGB channels of a target RGBA8 image while preserving its existing Alpha channel.
pub fn inject_rgb_channels(target_rgba: &mut [u8], rgb_source: &[u8]) -> RwResult<()> {
    if target_rgba.len() != rgb_source.len() {
        return Err(RwError::Codec(
            "RGB image dimensions do not match target texture dimensions".into(),
        ));
    }
    for (dst, src) in target_rgba.chunks_exact_mut(4).zip(rgb_source.chunks_exact(4)) {
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
    }
    Ok(())
}
