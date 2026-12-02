//! AI-First Texture Studio & Mod Asset Audit service for `gta-engine` / `gta-mcp`.
//!
//! Phases 1 & 2 of the Autonomous Texture/DFF MCP pipeline:
//! - Multimodal Contact Sheet (`txd_contact_sheet`)
//! - Non-destructive Color Grading & Selective HSL Color Replacement (`txd_color_grade`)
//! - Alpha Channel / Transparency / Chroma-Key Studio (`txd_alpha_edit`)
//! - Multi-Layer Compositor (`txd_compose_layers`: images, shapes, gradients, procedural weathering)
//! - TrueType Typography & Street/Shop Signs (`txd_draw_text_sign` via `ab_glyph` + Windows Fonts)
//! - Procedural / Spec-based TXD Creation (`txd_create_from_spec`)
//! - Batch Region Retexturing to ModLoader (`txd_batch_retexture_region`)
//! - ModLoader Asset Auditor & Auto-Fixer (`mod_audit_assets`)

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use image::{imageops::FilterType, Rgba, RgbaImage};
use rw_core::{
    codecs::{generate_mipmap_chain, rgba_has_transparency},
    inspect_dff, AddressingMode, Compression, FilterMode, MipLevel, PaletteType, Platform,
    RasterFormat, RwVersion, TexDictionary, Texture, TextureHeaderDebug, TxdReadOptions,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::img_txd_service::{
    encode_rgba_png, load_txd_from_source, parse_compression_opt, save_txd_dict,
};
use crate::modloader::{modloader_mod_root, SaveTarget};
use crate::workspace::EngineSession;

// =========================================================================
// COLOR / PIXEL HELPERS
// =========================================================================

fn parse_hex_rgba(s: &str) -> Result<[u8; 4], String> {
    let hex = s.trim().trim_start_matches('#');
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| format!("Cor hex inválida: '{s}'"))?;
            let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| format!("Cor hex inválida: '{s}'"))?;
            let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| format!("Cor hex inválida: '{s}'"))?;
            Ok([r, g, b, 255])
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| format!("Cor hex inválida: '{s}'"))?;
            let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| format!("Cor hex inválida: '{s}'"))?;
            let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| format!("Cor hex inválida: '{s}'"))?;
            let a = u8::from_str_radix(&hex[6..8], 16).map_err(|_| format!("Cor hex inválida: '{s}'"))?;
            Ok([r, g, b, a])
        }
        _ => Err(format!("Cor hex inválida '{s}' (use #RRGGBB ou #RRGGBBAA).")),
    }
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-6)
    } else {
        d / (max + min).max(1e-6)
    };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s <= 1e-6 {
        return (l, l, l);
    }
    let h = h.rem_euclid(360.0) / 360.0;
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| -> f32 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            return p + (q - p) * 6.0 * t;
        }
        if t < 0.5 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
        }
        p
    };
    (
        hue2rgb(h + 1.0 / 3.0).clamp(0.0, 1.0),
        hue2rgb(h).clamp(0.0, 1.0),
        hue2rgb(h - 1.0 / 3.0).clamp(0.0, 1.0),
    )
}

fn hue_distance_deg(a: f32, b: f32) -> f32 {
    let d = (a - b).abs().rem_euclid(360.0);
    if d > 180.0 { 360.0 - d } else { d }
}

fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn build_texture_from_rgba(
    name: String,
    mask_name: String,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    rw_version: RwVersion,
    compression_override: Option<Compression>,
    gen_mipmaps: bool,
) -> Result<Texture, String> {
    let detected_alpha = rgba_has_transparency(&rgba);
    let has_alpha = detected_alpha || !mask_name.is_empty();
    let final_comp = match compression_override {
        Some(c) => c,
        None => {
            if has_alpha {
                Compression::Dxt5
            } else {
                Compression::Dxt1
            }
        }
    };
    let effective_raster = if final_comp == Compression::None {
        if has_alpha {
            RasterFormat::C8888
        } else {
            RasterFormat::C888
        }
    } else if final_comp == Compression::Dxt1 && !has_alpha {
        RasterFormat::C565
    } else if final_comp == Compression::Dxt1 {
        RasterFormat::C1555
    } else {
        RasterFormat::C4444
    };

    let mips: Vec<MipLevel> = if gen_mipmaps && width.is_power_of_two() && height.is_power_of_two()
    {
        generate_mipmap_chain(&rgba, width, height, None)
            .map_err(|e| format!("Falha ao gerar mipmaps: {e}"))?
            .into_iter()
            .map(|(w, h, r)| MipLevel {
                width: w,
                height: h,
                rgba: r,
            })
            .collect()
    } else {
        vec![MipLevel {
            width,
            height,
            rgba,
        }]
    };

    let filter_mode = if mips.len() > 1 {
        FilterMode::LinearMipLinear
    } else {
        FilterMode::Linear
    };

    Ok(Texture {
        name,
        mask_name,
        platform: Platform::D3D9,
        rw_version,
        raster_format: effective_raster,
        depth: effective_raster.default_depth(),
        compression: final_comp,
        palette_type: PaletteType::None,
        has_alpha,
        filter_mode,
        u_addressing: AddressingMode::Wrap,
        v_addressing: AddressingMode::Wrap,
        auto_mipmaps: false,
        raster_type: 0x04,
        d3d9_flags: 0,
        d3d_format: 0,
        sky_mipmap_val: None,
        raw_extensions: Vec::new(),
        mipmaps: mips,
        header_debug: TextureHeaderDebug::default(),
    })
}

fn update_texture_rgba(
    tex: &mut Texture,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    compression_override: Option<Compression>,
    gen_mipmaps: bool,
) -> Result<(), String> {
    let detected_alpha = rgba_has_transparency(&rgba);
    tex.has_alpha = detected_alpha || !tex.mask_name.is_empty();
    if let Some(c) = compression_override {
        tex.compression = c;
    } else if detected_alpha && tex.compression == Compression::Dxt1 {
        // Automatically promote DXT1 -> DXT5 when smooth alpha is introduced
        tex.compression = Compression::Dxt5;
        tex.raster_format = RasterFormat::C4444;
    }

    if gen_mipmaps && width.is_power_of_two() && height.is_power_of_two() {
        let chain = generate_mipmap_chain(&rgba, width, height, None)
            .map_err(|e| format!("Falha ao regenerar mipmaps: {e}"))?;
        tex.mipmaps = chain
            .into_iter()
            .map(|(w, h, r)| MipLevel {
                width: w,
                height: h,
                rgba: r,
            })
            .collect();
        if tex.mipmaps.len() > 1 {
            tex.filter_mode = FilterMode::LinearMipLinear;
        }
    } else {
        tex.mipmaps = vec![MipLevel {
            width,
            height,
            rgba,
        }];
    }
    Ok(())
}

fn resolve_direct_path(txd_source: &str, output_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = output_path {
        return Some(p.to_path_buf());
    }
    let p = Path::new(txd_source);
    if p.is_file() {
        Some(p.to_path_buf())
    } else {
        None
    }
}

pub(crate) fn load_system_font(font_name: Option<&str>) -> Option<FontVec> {
    let requested = font_name.unwrap_or("impact").trim();
    if Path::new(requested).is_file() {
        if let Ok(bytes) = fs::read(requested) {
            if let Ok(f) = FontVec::try_from_vec(bytes) {
                return Some(f);
            }
        }
    }
    let win_fonts = PathBuf::from(r"C:\Windows\Fonts");
    let low = requested.to_ascii_lowercase();
    let candidates: Vec<&str> = match low.as_str() {
        "impact" | "gta" | "sign" | "poster" => vec!["impact.ttf", "arialbd.ttf", "arial.ttf"],
        "arial_bold" | "bold" | "sans_bold" => vec!["arialbd.ttf", "segoeuib.ttf", "verdanab.ttf"],
        "arial" | "sans" => vec!["arial.ttf", "segoeui.ttf", "verdana.ttf"],
        "consolas" | "mono" | "code" => vec!["consolab.ttf", "consola.ttf", "courbd.ttf"],
        "georgia" | "serif" | "classic" => vec!["georgiab.ttf", "georgia.ttf", "timesbd.ttf"],
        "verdana" => vec!["verdanab.ttf", "verdana.ttf", "arialbd.ttf"],
        "tahoma" => vec!["tahomabd.ttf", "tahoma.ttf", "arialbd.ttf"],
        "comic" | "street" => vec!["comicbd.ttf", "comic.ttf", "impact.ttf"],
        _ => vec![requested, "arialbd.ttf", "impact.ttf", "segoeui.ttf", "arial.ttf"],
    };
    for cand in candidates {
        let p = win_fonts.join(cand);
        if p.is_file() {
            if let Ok(bytes) = fs::read(&p) {
                if let Ok(f) = FontVec::try_from_vec(bytes) {
                    return Some(f);
                }
            }
        }
    }
    None
}

fn blend_channel(dst: f32, src: f32, mode: &str) -> f32 {
    match mode {
        "multiply" => dst * src,
        "screen" => 1.0 - (1.0 - dst) * (1.0 - src),
        "overlay" => {
            if dst < 0.5 {
                2.0 * dst * src
            } else {
                1.0 - 2.0 * (1.0 - dst) * (1.0 - src)
            }
        }
        "add" | "linear_dodge" => (dst + src).min(1.0),
        "darken" => dst.min(src),
        "lighten" => dst.max(src),
        _ => src,
    }
}

fn composite_pixel(dst: &mut [u8; 4], src: [u8; 4], opacity: f32, mode: &str) {
    let sa = (src[3] as f32 / 255.0) * opacity.clamp(0.0, 1.0);
    if sa <= 1e-5 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        *dst = [0, 0, 0, 0];
        return;
    }
    let dr = dst[0] as f32 / 255.0;
    let dg = dst[1] as f32 / 255.0;
    let db = dst[2] as f32 / 255.0;
    let sr = src[0] as f32 / 255.0;
    let sg = src[1] as f32 / 255.0;
    let sb = src[2] as f32 / 255.0;

    let br = blend_channel(dr, sr, mode);
    let bg = blend_channel(dg, sg, mode);
    let bb = blend_channel(db, sb, mode);

    let r = (br * sa + dr * da * (1.0 - sa)) / out_a;
    let g = (bg * sa + dg * da * (1.0 - sa)) / out_a;
    let b = (bb * sa + db * da * (1.0 - sa)) / out_a;

    dst[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
    dst[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
    dst[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
    dst[3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
}

pub(crate) fn draw_text_ttf(
    img: &mut RgbaImage,
    font: &FontVec,
    text: &str,
    x: f32,
    y: f32,
    size_px: f32,
    color: [u8; 4],
) {
    let scale = PxScale::from(size_px);
    let scaled = font.as_scaled(scale);
    let ascent = scaled.ascent();
    let mut pen_x = x;
    let baseline_y = y + ascent;
    let mut prev_gid = None;

    for ch in text.chars() {
        let gid = font.glyph_id(ch);
        if let Some(prev) = prev_gid {
            pen_x += scaled.kern(prev, gid);
        }
        prev_gid = Some(gid);

        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, baseline_y));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            let w = img.width() as i32;
            let h = img.height() as i32;
            outlined.draw(|gx, gy, cov| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px >= 0 && px < w && py >= 0 && py < h {
                    let a = (cov.clamp(0.0, 1.0) * (color[3] as f32 / 255.0)).clamp(0.0, 1.0);
                    if a > 0.005 {
                        let p = img.get_pixel_mut(px as u32, py as u32);
                        composite_pixel(&mut p.0, [color[0], color[1], color[2], 255], a, "normal");
                    }
                }
            });
        }
        pen_x += scaled.h_advance(gid);
    }
}

fn measure_text_ttf(font: &FontVec, text: &str, size_px: f32) -> (f32, f32) {
    let scale = PxScale::from(size_px);
    let scaled = font.as_scaled(scale);
    let mut pen_x = 0.0f32;
    let mut prev = None;
    for ch in text.chars() {
        let gid = font.glyph_id(ch);
        if let Some(p) = prev {
            pen_x += scaled.kern(p, gid);
        }
        prev = Some(gid);
        pen_x += scaled.h_advance(gid);
    }
    let line_h = (scaled.ascent() - scaled.descent()).max(size_px);
    (pen_x, line_h)
}

// Minimal 3x5 fallback pixel font for contact sheet labels if no TTF font exists
pub(crate) fn draw_fallback_text(img: &mut RgbaImage, text: &str, x0: i32, y0: i32, scale: i32, color: [u8; 4]) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let mut cx = x0;
    for ch in text.chars() {
        let pat: [u8; 5] = match ch.to_ascii_uppercase() {
            'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
            'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
            'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
            'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
            'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
            'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
            'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
            'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
            'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
            'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
            'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
            'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
            'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
            'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
            'O' | '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
            'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
            'Q' => [0b111, 0b101, 0b101, 0b111, 0b001],
            'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
            'S' | '5' => [0b011, 0b100, 0b010, 0b001, 0b110],
            'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
            'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
            'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
            'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
            'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
            'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
            'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
            '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
            '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
            '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
            '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
            '6' => [0b011, 0b100, 0b111, 0b101, 0b111],
            '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
            '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
            '9' => [0b111, 0b101, 0b111, 0b001, 0b110],
            '_' => [0b000, 0b000, 0b000, 0b000, 0b111],
            '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
            '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
            ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
            _ => [0, 0, 0, 0, 0],
        };
        for (row, bits) in pat.iter().enumerate() {
            for col in 0..3 {
                if (bits >> (2 - col)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cx + (col as i32) * scale + sx;
                            let py = y0 + (row as i32) * scale + sy;
                            if px >= 0 && px < w && py >= 0 && py < h {
                                img.put_pixel(px as u32, py as u32, Rgba(color));
                            }
                        }
                    }
                }
            }
        }
        cx += 4 * scale;
    }
}

// =========================================================================
// 1. CONTACT SHEET (MULTIMODAL TXD OVERVIEW)
// =========================================================================

pub fn txd_contact_sheet(
    session: &EngineSession,
    txd_source: &str,
    columns: usize,
    thumb_size: u32,
    page: usize,
    max_items: usize,
    output_png_path: Option<&Path>,
) -> Result<(Vec<u8>, Value), String> {
    let (dict, resolved, _) = load_txd_from_source(session, txd_source)?;
    let cols = columns.clamp(1, 8);
    let tile = thumb_size.clamp(64, 256);
    let label_h: u32 = 34;
    let pad: u32 = 8;
    let per_page = max_items.clamp(1, 64);
    let total = dict.textures.len();
    let start = page.saturating_mul(per_page);
    let slice: Vec<(usize, &Texture)> = dict
        .textures
        .iter()
        .enumerate()
        .skip(start)
        .take(per_page)
        .collect();

    if slice.is_empty() {
        return Err(format!(
            "TXD '{resolved}' não possui texturas na página {page} (total={total})."
        ));
    }

    let rows = (slice.len() + cols - 1) / cols;
    let cell_w = tile + pad * 2;
    let cell_h = tile + label_h + pad * 2;
    let sheet_w = (cols as u32) * cell_w;
    let sheet_h = (rows as u32) * cell_h;

    let mut canvas = RgbaImage::from_pixel(sheet_w, sheet_h, Rgba([18, 20, 26, 255]));
    let font = load_system_font(Some("consolas")).or_else(|| load_system_font(Some("arial")));

    let mut entries_meta = Vec::with_capacity(slice.len());

    for (slot_i, (orig_idx, tex)) in slice.iter().enumerate() {
        let col = (slot_i % cols) as u32;
        let row = (slot_i / cols) as u32;
        let x0 = col * cell_w + pad;
        let y0 = row * cell_h + pad;

        // Draw checkerboard behind thumbnail so alpha is clearly visible
        for py in 0..tile {
            for px in 0..tile {
                let dark = ((px / 8) + (py / 8)) % 2 == 0;
                let v = if dark { 42 } else { 62 };
                canvas.put_pixel(x0 + px, y0 + py, Rgba([v, v, v + 4, 255]));
            }
        }

        if let Some(mip) = tex.mipmaps.first() {
            if let Some(src_img) = RgbaImage::from_raw(mip.width, mip.height, mip.rgba.clone()) {
                let resized = image::imageops::resize(&src_img, tile, tile, FilterType::Triangle);
                for py in 0..tile {
                    for px in 0..tile {
                        let sp = resized.get_pixel(px, py).0;
                        let dp = canvas.get_pixel_mut(x0 + px, y0 + py);
                        composite_pixel(&mut dp.0, sp, 1.0, "normal");
                    }
                }
            }
        }

        // Border around tile
        let border = if tex.has_alpha { [56, 189, 248, 255] } else { [82, 82, 91, 255] };
        for i in 0..tile {
            canvas.put_pixel(x0 + i, y0, Rgba(border));
            canvas.put_pixel(x0 + i, y0 + tile - 1, Rgba(border));
            canvas.put_pixel(x0, y0 + i, Rgba(border));
            canvas.put_pixel(x0 + tile - 1, y0 + i, Rgba(border));
        }

        // Label bar
        let line1 = if tex.name.len() > 20 {
            format!("{}..", &tex.name[..18])
        } else {
            tex.name.clone()
        };
        let line2 = format!(
            "{}x{} {:?}{}",
            tex.width(),
            tex.height(),
            tex.compression,
            if tex.has_alpha { " [A]" } else { "" }
        );
        if let Some(ref f) = font {
            draw_text_ttf(&mut canvas, f, &line1, (x0 + 2) as f32, (y0 + tile + 3) as f32, 13.0, [244, 244, 245, 255]);
            draw_text_ttf(&mut canvas, f, &line2, (x0 + 2) as f32, (y0 + tile + 18) as f32, 11.0, [161, 161, 170, 255]);
        } else {
            draw_fallback_text(&mut canvas, &line1, (x0 + 2) as i32, (y0 + tile + 4) as i32, 2, [244, 244, 245, 255]);
            draw_fallback_text(&mut canvas, &line2, (x0 + 2) as i32, (y0 + tile + 18) as i32, 1, [161, 161, 170, 255]);
        }

        entries_meta.push(json!({
            "index": orig_idx,
            "name": tex.name,
            "mask_name": tex.mask_name,
            "width": tex.width(),
            "height": tex.height(),
            "compression": format!("{:?}", tex.compression),
            "has_alpha": tex.has_alpha,
            "mipmaps": tex.mipmaps.len(),
            "is_power_of_two": tex.is_power_of_two(),
        }));
    }

    let png_bytes = encode_rgba_png(canvas.as_raw(), sheet_w, sheet_h)?;
    let saved = if let Some(out) = output_png_path {
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(out, &png_bytes)
            .map_err(|e| format!("Falha ao gravar contact sheet em '{}': {e}", out.display()))?;
        Some(out.display().to_string())
    } else {
        None
    };

    let meta = json!({
        "source": resolved,
        "total_textures": total,
        "page": page,
        "shown_count": entries_meta.len(),
        "sheet_size": [sheet_w, sheet_h],
        "saved_png": saved,
        "textures": entries_meta,
    });
    Ok((png_bytes, meta))
}

// =========================================================================
// 2. COLOR GRADING & SELECTIVE HSL COLOR REPLACEMENT
// =========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReplaceColorSpec {
    pub from_hex: String,
    pub to_hex: String,
    #[serde(default = "default_hue_tol")]
    pub hue_tolerance: f32,
    #[serde(default = "default_sat_min")]
    pub min_saturation: f32,
    #[serde(default = "default_true")]
    pub preserve_luminance: bool,
    #[serde(default = "default_one")]
    pub strength: f32,
}

fn default_hue_tol() -> f32 {
    35.0
}
fn default_sat_min() -> f32 {
    0.15
}
fn default_true() -> bool {
    true
}
fn default_one() -> f32 {
    1.0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ColorGradeSpec {
    #[serde(default)]
    pub hue_shift: f32,
    #[serde(default = "default_one")]
    pub saturation: f32,
    #[serde(default)]
    pub brightness: f32,
    #[serde(default = "default_one")]
    pub contrast: f32,
    #[serde(default = "default_one")]
    pub gamma: f32,
    pub tint_color: Option<String>,
    #[serde(default)]
    pub tint_strength: f32,
    #[serde(default)]
    pub grayscale: bool,
    #[serde(default)]
    pub sepia: bool,
    #[serde(default)]
    pub invert: bool,
    pub posterize_levels: Option<u8>,
    #[serde(default)]
    pub sharpen: f32,
    #[serde(default)]
    pub blur_radius: f32,
    #[serde(default)]
    pub replace_colors: Vec<ReplaceColorSpec>,
}

pub fn apply_color_grade_to_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    spec: &ColorGradeSpec,
) -> Result<Vec<u8>, String> {
    let mut img = RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| format!("Buffer RGBA inválido para {width}x{height}"))?;

    if spec.blur_radius > 0.05 {
        img = image::imageops::blur(&img, spec.blur_radius.min(16.0));
    }

    let tint_rgb = if let Some(ref tc) = spec.tint_color {
        let c = parse_hex_rgba(tc)?;
        Some([c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0])
    } else {
        None
    };

    let mut parsed_replaces = Vec::with_capacity(spec.replace_colors.len());
    for rc in &spec.replace_colors {
        let fc = parse_hex_rgba(&rc.from_hex)?;
        let tc = parse_hex_rgba(&rc.to_hex)?;
        let fh = rgb_to_hsl(fc[0] as f32 / 255.0, fc[1] as f32 / 255.0, fc[2] as f32 / 255.0);
        let th = rgb_to_hsl(tc[0] as f32 / 255.0, tc[1] as f32 / 255.0, tc[2] as f32 / 255.0);
        parsed_replaces.push((fh, th, rc.hue_tolerance.clamp(1.0, 180.0), rc.min_saturation.clamp(0.0, 1.0), rc.preserve_luminance, rc.strength.clamp(0.0, 1.0)));
    }

    let inv_gamma = if spec.gamma > 0.05 { 1.0 / spec.gamma } else { 1.0 };

    for p in img.pixels_mut() {
        let mut r = p.0[0] as f32 / 255.0;
        let mut g = p.0[1] as f32 / 255.0;
        let mut b = p.0[2] as f32 / 255.0;

        // 1. Selective HSL color replacements
        for &(fh, th, tol, min_sat, keep_l, strength) in &parsed_replaces {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            if s >= min_sat {
                let dist = hue_distance_deg(h, fh.0);
                if dist <= tol {
                    let w = (1.0 - dist / tol) * strength;
                    let target_l = if keep_l { l } else { l * (1.0 - w) + th.2 * w };
                    let target_s = s * (1.0 - w) + (th.1 * (s / fh.1.max(0.25)).clamp(0.4, 1.3)).clamp(0.0, 1.0) * w;
                    let (nr, ng, nb) = hsl_to_rgb(th.0, target_s, target_l);
                    r = r * (1.0 - w) + nr * w;
                    g = g * (1.0 - w) + ng * w;
                    b = b * (1.0 - w) + nb * w;
                }
            }
        }

        // 2. Hue shift & saturation
        if spec.hue_shift.abs() > 0.01 || (spec.saturation - 1.0).abs() > 0.005 {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let (nr, ng, nb) = hsl_to_rgb(h + spec.hue_shift, (s * spec.saturation).clamp(0.0, 1.0), l);
            r = nr;
            g = ng;
            b = nb;
        }

        // 3. Grayscale / Sepia
        if spec.grayscale {
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            r = lum;
            g = lum;
            b = lum;
        }
        if spec.sepia {
            let nr = (r * 0.393 + g * 0.769 + b * 0.189).min(1.0);
            let ng = (r * 0.349 + g * 0.686 + b * 0.168).min(1.0);
            let nb = (r * 0.272 + g * 0.534 + b * 0.131).min(1.0);
            r = nr;
            g = ng;
            b = nb;
        }

        // 4. Brightness, contrast, gamma
        r = ((r - 0.5) * spec.contrast + 0.5 + spec.brightness).clamp(0.0, 1.0);
        g = ((g - 0.5) * spec.contrast + 0.5 + spec.brightness).clamp(0.0, 1.0);
        b = ((b - 0.5) * spec.contrast + 0.5 + spec.brightness).clamp(0.0, 1.0);
        if (spec.gamma - 1.0).abs() > 0.005 {
            r = r.powf(inv_gamma);
            g = g.powf(inv_gamma);
            b = b.powf(inv_gamma);
        }

        // 5. Tint overlay
        if let Some(tr) = tint_rgb {
            let ts = spec.tint_strength.clamp(0.0, 1.0);
            r = r * (1.0 - ts) + tr[0] * ts;
            g = g * (1.0 - ts) + tr[1] * ts;
            b = b * (1.0 - ts) + tr[2] * ts;
        }

        // 6. Invert & posterize
        if spec.invert {
            r = 1.0 - r;
            g = 1.0 - g;
            b = 1.0 - b;
        }
        if let Some(lv) = spec.posterize_levels {
            let steps = lv.max(2) as f32 - 1.0;
            r = (r * steps).round() / steps;
            g = (g * steps).round() / steps;
            b = (b * steps).round() / steps;
        }

        p.0[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        p.0[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        p.0[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    // 7. Unsharp mask sharpen
    if spec.sharpen > 0.02 {
        let amt = spec.sharpen.clamp(0.0, 3.0);
        let blurred = image::imageops::blur(&img, 1.0);
        for (p, bp) in img.pixels_mut().zip(blurred.pixels()) {
            for c in 0..3 {
                let v = p.0[c] as f32 + amt * (p.0[c] as f32 - bp.0[c] as f32);
                p.0[c] = v.clamp(0.0, 255.0).round() as u8;
            }
        }
    }

    Ok(img.into_raw())
}

pub fn txd_color_grade(
    session: &EngineSession,
    txd_source: &str,
    texture_name: Option<&str>,
    spec: &ColorGradeSpec,
    compression: Option<&str>,
    gen_mipmaps: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (mut dict, _, file_name) = load_txd_from_source(session, txd_source)?;
    let comp = parse_compression_opt(compression);
    let mut edited = Vec::new();

    for tex in &mut dict.textures {
        if let Some(want) = texture_name {
            if !tex.name.eq_ignore_ascii_case(want) {
                continue;
            }
        }
        let Some(m0) = tex.mipmaps.first() else {
            continue;
        };
        let (w, h) = (m0.width, m0.height);
        let new_rgba = apply_color_grade_to_rgba(&m0.rgba, w, h, spec)?;
        update_texture_rgba(tex, new_rgba, w, h, comp, gen_mipmaps)?;
        edited.push(tex.name.clone());
    }

    if edited.is_empty() {
        return Err(format!(
            "Nenhuma textura correspondente ({:?}) encontrada em '{file_name}'.",
            texture_name
        ));
    }

    let direct_p = resolve_direct_path(txd_source, output_path);
    let saved_to = save_txd_dict(
        session,
        &dict,
        &file_name,
        direct_p.as_deref(),
        target,
        format!("Color grade em {} textura(s) de {file_name}", edited.len()),
    )?;

    Ok(json!({
        "saved_path": saved_to,
        "edited_count": edited.len(),
        "edited_textures": edited,
    }))
}

// =========================================================================
// 3. ALPHA CHANNEL / TRANSPARENCY / CHROMA-KEY STUDIO
// =========================================================================

pub fn txd_alpha_edit(
    session: &EngineSession,
    txd_source: &str,
    texture_name: &str,
    action: &str,
    chroma_hex: Option<&str>,
    tolerance: f32,
    softness: f32,
    opacity: f32,
    mask_image_path: Option<&Path>,
    output_png_path: Option<&Path>,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<(Option<Vec<u8>>, Value), String> {
    let (mut dict, _, file_name) = load_txd_from_source(session, txd_source)?;
    let tex = dict
        .textures
        .iter_mut()
        .find(|t| t.name.eq_ignore_ascii_case(texture_name))
        .ok_or_else(|| format!("Textura '{texture_name}' não encontrada em '{file_name}'."))?;
    let m0 = tex
        .mipmaps
        .first()
        .ok_or_else(|| format!("Textura '{texture_name}' sem mipmap nível 0."))?;
    let (w, h) = (m0.width, m0.height);

    match action.trim().to_ascii_lowercase().as_str() {
        "extract_alpha_png" => {
            let mut gray_rgba = vec![255u8; (w * h * 4) as usize];
            for i in 0..(w * h) as usize {
                let a = m0.rgba[i * 4 + 3];
                gray_rgba[i * 4 + 0] = a;
                gray_rgba[i * 4 + 1] = a;
                gray_rgba[i * 4 + 2] = a;
                gray_rgba[i * 4 + 3] = 255;
            }
            let png = encode_rgba_png(&gray_rgba, w, h)?;
            if let Some(out) = output_png_path {
                if let Some(parent) = out.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                fs::write(out, &png)
                    .map_err(|e| format!("Falha ao gravar máscara alfa '{}': {e}", out.display()))?;
            }
            return Ok((
                Some(png),
                json!({
                    "action": "extract_alpha_png",
                    "texture": texture_name,
                    "width": w,
                    "height": h,
                    "output_png": output_png_path.map(|p| p.display().to_string()),
                }),
            ));
        }
        "chroma_key" => {
            let key = parse_hex_rgba(chroma_hex.unwrap_or("#00ff00"))?;
            let tol = tolerance.clamp(0.01, 1.0);
            let soft = softness.clamp(0.0, 0.5);
            let mut rgba = m0.rgba.clone();
            let mut keyed_pixels = 0u64;
            for px in rgba.chunks_exact_mut(4) {
                let dr = (px[0] as f32 - key[0] as f32) / 255.0;
                let dg = (px[1] as f32 - key[1] as f32) / 255.0;
                let db = (px[2] as f32 - key[2] as f32) / 255.0;
                let dist = (dr * dr + dg * dg + db * db).sqrt() / 1.732_050_8;
                if dist <= tol {
                    px[3] = 0;
                    keyed_pixels += 1;
                } else if soft > 0.0 && dist <= tol + soft {
                    let k = (dist - tol) / soft;
                    px[3] = ((px[3] as f32) * k).round().clamp(0.0, 255.0) as u8;
                    keyed_pixels += 1;
                }
            }
            if tex.mask_name.is_empty() {
                tex.mask_name = format!("{}_a", tex.name).chars().take(31).collect();
            }
            update_texture_rgba(tex, rgba, w, h, Some(Compression::Dxt5), true)?;
            let saved = save_txd_dict(
                session,
                &dict,
                &file_name,
                resolve_direct_path(txd_source, output_path).as_deref(),
                target,
                format!("Chroma-key em '{texture_name}' ({file_name})"),
            )?;
            Ok((
                None,
                json!({
                    "action": "chroma_key",
                    "saved_path": saved,
                    "texture": texture_name,
                    "keyed_pixels": keyed_pixels,
                    "compression": "Dxt5"
                }),
            ))
        }
        "apply_alpha_mask" => {
            let mp = mask_image_path
                .ok_or_else(|| "Informe `mask_image_path` para action='apply_alpha_mask'.".to_string())?;
            let mask_img = image::open(mp)
                .map_err(|e| format!("Falha ao abrir imagem de máscara '{}': {e}", mp.display()))?
                .resize_exact(w, h, FilterType::Triangle)
                .to_rgba8();
            let mut rgba = m0.rgba.clone();
            for i in 0..(w * h) as usize {
                let p = mask_img.as_raw();
                let lum = (0.299 * p[i * 4] as f32 + 0.587 * p[i * 4 + 1] as f32 + 0.114 * p[i * 4 + 2] as f32).round();
                rgba[i * 4 + 3] = lum.clamp(0.0, 255.0) as u8;
            }
            if tex.mask_name.is_empty() {
                tex.mask_name = format!("{}_a", tex.name).chars().take(31).collect();
            }
            update_texture_rgba(tex, rgba, w, h, Some(Compression::Dxt5), true)?;
            let saved = save_txd_dict(
                session,
                &dict,
                &file_name,
                resolve_direct_path(txd_source, output_path).as_deref(),
                target,
                format!("Máscara alfa aplicada em '{texture_name}' ({file_name})"),
            )?;
            Ok((
                None,
                json!({ "action": "apply_alpha_mask", "saved_path": saved, "texture": texture_name, "compression": "Dxt5" }),
            ))
        }
        "set_opacity" => {
            let op = opacity.clamp(0.0, 1.0);
            let mut rgba = m0.rgba.clone();
            for px in rgba.chunks_exact_mut(4) {
                px[3] = ((px[3] as f32) * op).round().clamp(0.0, 255.0) as u8;
            }
            let comp = if op < 0.999 { Some(Compression::Dxt5) } else { None };
            update_texture_rgba(tex, rgba, w, h, comp, true)?;
            let saved = save_txd_dict(
                session,
                &dict,
                &file_name,
                resolve_direct_path(txd_source, output_path).as_deref(),
                target,
                format!("Opacidade {op:.2} em '{texture_name}' ({file_name})"),
            )?;
            Ok((
                None,
                json!({ "action": "set_opacity", "saved_path": saved, "texture": texture_name, "opacity": op }),
            ))
        }
        other => Err(format!(
            "action inválido '{other}'. Use 'extract_alpha_png', 'chroma_key', 'apply_alpha_mask' ou 'set_opacity'."
        )),
    }
}

// =========================================================================
// 4. MULTI-LAYER COMPOSITOR (HEADLESS PHOTOSHOP)
// =========================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct ComposeLayerSpec {
    pub kind: String, // "image" | "rect" | "circle" | "gradient" | "weathering"
    #[serde(default = "default_blend")]
    pub blend_mode: String,
    #[serde(default = "default_one")]
    pub opacity: f32,
    // Image layer
    pub image_path: Option<String>,
    // Positioning (in pixels; if omitted on image/gradient/weathering, fills full canvas)
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    #[serde(default)]
    pub rotation_deg: f32,
    // Shape / gradient / weathering params
    pub color: Option<String>,
    pub color_end: Option<String>,
    pub border_color: Option<String>,
    #[serde(default)]
    pub border_width: u32,
    pub direction: Option<String>, // "vertical" | "horizontal" | "diagonal"
    pub cx: Option<f32>,
    pub cy: Option<f32>,
    pub radius: Option<f32>,
    pub style: Option<String>, // "grunge" | "rust" | "noise" | "vignette"
    #[serde(default = "default_one")]
    pub intensity: f32,
    #[serde(default = "default_seed")]
    pub seed: u32,
}

fn default_blend() -> String {
    "normal".to_string()
}
fn default_seed() -> u32 {
    42
}

pub fn txd_compose_layers(
    session: &EngineSession,
    txd_source: &str,
    texture_name: &str,
    base_color: Option<&str>,
    canvas_width: Option<u32>,
    canvas_height: Option<u32>,
    layers: &[ComposeLayerSpec],
    compression: Option<&str>,
    gen_mipmaps: bool,
    create_if_missing: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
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

    let existing_pos = dict
        .textures
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(texture_name));

    let mut canvas = if let Some(bc) = base_color {
        let c = parse_hex_rgba(bc)?;
        let w = canvas_width.unwrap_or_else(|| existing_pos.map(|i| dict.textures[i].width()).unwrap_or(512).max(16));
        let h = canvas_height.unwrap_or_else(|| existing_pos.map(|i| dict.textures[i].height()).unwrap_or(512).max(16));
        RgbaImage::from_pixel(w, h, Rgba(c))
    } else if let Some(idx) = existing_pos {
        let m0 = dict.textures[idx]
            .mipmaps
            .first()
            .ok_or_else(|| format!("Textura '{texture_name}' sem mipmap nível 0."))?;
        let mut img = RgbaImage::from_raw(m0.width, m0.height, m0.rgba.clone())
            .ok_or_else(|| "Buffer RGBA inválido.".to_string())?;
        if let (Some(w), Some(h)) = (canvas_width, canvas_height) {
            if w != img.width() || h != img.height() {
                img = image::imageops::resize(&img, w, h, FilterType::Lanczos3);
            }
        }
        img
    } else {
        let w = canvas_width.unwrap_or(512).clamp(16, 4096);
        let h = canvas_height.unwrap_or(512).clamp(16, 4096);
        RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]))
    };

    let cw = canvas.width();
    let ch = canvas.height();

    for layer in layers {
        let mode = layer.blend_mode.to_ascii_lowercase();
        let op = layer.opacity.clamp(0.0, 1.0);
        match layer.kind.trim().to_ascii_lowercase().as_str() {
            "image" => {
                let p = layer
                    .image_path
                    .as_deref()
                    .ok_or_else(|| "Camada 'image' exige `image_path`.".to_string())?;
                let src = image::open(p)
                    .map_err(|e| format!("Falha ao abrir imagem da camada '{p}': {e}"))?
                    .to_rgba8();
                let target_w = layer.width.unwrap_or(cw as f32).max(1.0).round() as u32;
                let target_h = layer.height.unwrap_or(ch as f32).max(1.0).round() as u32;
                let resized = image::imageops::resize(&src, target_w, target_h, FilterType::Lanczos3);
                let lx = layer.x.unwrap_or(0.0);
                let ly = layer.y.unwrap_or(0.0);
                let rad = -layer.rotation_deg.to_radians();
                let (sin_r, cos_r) = rad.sin_cos();
                let cx_l = lx + target_w as f32 * 0.5;
                let cy_l = ly + target_h as f32 * 0.5;

                if layer.rotation_deg.abs() < 0.01 {
                    for sy in 0..target_h {
                        let dy = ly.round() as i32 + sy as i32;
                        if dy < 0 || dy >= ch as i32 {
                            continue;
                        }
                        for sx in 0..target_w {
                            let dx = lx.round() as i32 + sx as i32;
                            if dx < 0 || dx >= cw as i32 {
                                continue;
                            }
                            let sp = resized.get_pixel(sx, sy).0;
                            let dp = canvas.get_pixel_mut(dx as u32, dy as u32);
                            composite_pixel(&mut dp.0, sp, op, &mode);
                        }
                    }
                } else {
                    for dy in 0..ch {
                        for dx in 0..cw {
                            let rx = dx as f32 - cx_l;
                            let ry = dy as f32 - cy_l;
                            let ux = rx * cos_r - ry * sin_r + target_w as f32 * 0.5;
                            let uy = rx * sin_r + ry * cos_r + target_h as f32 * 0.5;
                            if ux >= 0.0 && uy >= 0.0 && (ux as u32) < target_w && (uy as u32) < target_h {
                                let sp = resized.get_pixel(ux as u32, uy as u32).0;
                                let dp = canvas.get_pixel_mut(dx, dy);
                                composite_pixel(&mut dp.0, sp, op, &mode);
                            }
                        }
                    }
                }
            }
            "rect" | "stripe" => {
                let col = parse_hex_rgba(layer.color.as_deref().unwrap_or("#ffffff"))?;
                let bcol = layer.border_color.as_deref().map(parse_hex_rgba).transpose()?;
                let lx = layer.x.unwrap_or(0.0);
                let ly = layer.y.unwrap_or(0.0);
                let rw = layer.width.unwrap_or(cw as f32);
                let rh = layer.height.unwrap_or(ch as f32);
                let bw = layer.border_width as f32;
                let rad = -layer.rotation_deg.to_radians();
                let (sin_r, cos_r) = rad.sin_cos();
                let cx_l = lx + rw * 0.5;
                let cy_l = ly + rh * 0.5;

                for dy in 0..ch {
                    for dx in 0..cw {
                        let (ux, uy) = if layer.rotation_deg.abs() < 0.01 {
                            (dx as f32 - lx, dy as f32 - ly)
                        } else {
                            let rx = dx as f32 - cx_l;
                            let ry = dy as f32 - cy_l;
                            (rx * cos_r - ry * sin_r + rw * 0.5, rx * sin_r + ry * cos_r + rh * 0.5)
                        };
                        if ux >= 0.0 && uy >= 0.0 && ux < rw && uy < rh {
                            let is_border = bcol.is_some()
                                && bw > 0.0
                                && (ux < bw || uy < bw || ux >= rw - bw || uy >= rh - bw);
                            let src_c = if is_border { bcol.unwrap() } else { col };
                            let dp = canvas.get_pixel_mut(dx, dy);
                            composite_pixel(&mut dp.0, src_c, op, &mode);
                        }
                    }
                }
            }
            "circle" => {
                let col = parse_hex_rgba(layer.color.as_deref().unwrap_or("#ffffff"))?;
                let cx_l = layer.cx.unwrap_or(cw as f32 * 0.5);
                let cy_l = layer.cy.unwrap_or(ch as f32 * 0.5);
                let rad = layer.radius.unwrap_or((cw.min(ch) as f32) * 0.25).max(1.0);
                for dy in 0..ch {
                    for dx in 0..cw {
                        let d = (dx as f32 - cx_l).hypot(dy as f32 - cy_l);
                        if d <= rad + 1.0 {
                            let edge = (rad + 1.0 - d).clamp(0.0, 1.0);
                            let dp = canvas.get_pixel_mut(dx, dy);
                            composite_pixel(&mut dp.0, col, op * edge, &mode);
                        }
                    }
                }
            }
            "gradient" => {
                let c0 = parse_hex_rgba(layer.color.as_deref().unwrap_or("#000000"))?;
                let c1 = parse_hex_rgba(layer.color_end.as_deref().unwrap_or("#ffffff"))?;
                let dir = layer.direction.as_deref().unwrap_or("vertical").to_ascii_lowercase();
                for dy in 0..ch {
                    for dx in 0..cw {
                        let u = match dir.as_str() {
                            "horizontal" => dx as f32 / (cw.max(1) - 1).max(1) as f32,
                            "diagonal" => {
                                (dx as f32 / cw.max(1) as f32 + dy as f32 / ch.max(1) as f32) * 0.5
                            }
                            _ => dy as f32 / (ch.max(1) - 1).max(1) as f32,
                        }
                        .clamp(0.0, 1.0);
                        let sc = [
                            (c0[0] as f32 * (1.0 - u) + c1[0] as f32 * u).round() as u8,
                            (c0[1] as f32 * (1.0 - u) + c1[1] as f32 * u).round() as u8,
                            (c0[2] as f32 * (1.0 - u) + c1[2] as f32 * u).round() as u8,
                            (c0[3] as f32 * (1.0 - u) + c1[3] as f32 * u).round() as u8,
                        ];
                        let dp = canvas.get_pixel_mut(dx, dy);
                        composite_pixel(&mut dp.0, sc, op, &mode);
                    }
                }
            }
            "weathering" => {
                let style = layer.style.as_deref().unwrap_or("grunge").to_ascii_lowercase();
                let tint = parse_hex_rgba(
                    layer.color.as_deref().unwrap_or(match style.as_str() {
                        "rust" => "#7c2d12",
                        "vignette" => "#09090b",
                        _ => "#3f3f46",
                    }),
                )?;
                let inten = layer.intensity.clamp(0.1, 2.0);
                for dy in 0..ch {
                    for dx in 0..cw {
                        let n = match style.as_str() {
                            "vignette" => {
                                let nx = (dx as f32 / cw.max(1) as f32) * 2.0 - 1.0;
                                let ny = (dy as f32 / ch.max(1) as f32) * 2.0 - 1.0;
                                ((nx * nx + ny * ny).sqrt() - 0.55).max(0.0) * 1.3 * inten
                            }
                            "rust" => {
                                let cell = hash_u32((dx / 6).wrapping_mul(374_761_393) ^ (dy / 6).wrapping_mul(668_265_263) ^ layer.seed);
                                let fine = hash_u32(dx.wrapping_mul(1_597_334_677) ^ dy.wrapping_mul(3_812_015_801) ^ layer.seed);
                                ((cell * 0.7 + fine * 0.3 - 0.45).max(0.0) * 1.9 * inten).clamp(0.0, 1.0)
                            }
                            "noise" => hash_u32(dx.wrapping_mul(73_856_093) ^ dy.wrapping_mul(19_349_663) ^ layer.seed) * 0.6 * inten,
                            _ => {
                                // grunge blotches
                                let coarse = hash_u32((dx / 12).wrapping_mul(374_761_393) ^ (dy / 12).wrapping_mul(668_265_263) ^ layer.seed);
                                let fine = hash_u32((dx / 3).wrapping_mul(2_246_822_519) ^ (dy / 3).wrapping_mul(3_266_489_917) ^ layer.seed);
                                ((coarse * 0.6 + fine * 0.4 - 0.35).max(0.0) * 1.4 * inten).clamp(0.0, 1.0)
                            }
                        };
                        if n > 0.01 {
                            let dp = canvas.get_pixel_mut(dx, dy);
                            composite_pixel(&mut dp.0, tint, (op * n).clamp(0.0, 1.0), &mode);
                        }
                    }
                }
            }
            other => {
                return Err(format!(
                    "Tipo de camada inválido '{other}'. Use 'image', 'rect', 'circle', 'gradient' ou 'weathering'."
                ));
            }
        }
    }

    let comp = parse_compression_opt(compression);
    let raw = canvas.into_raw();
    if let Some(idx) = existing_pos {
        update_texture_rgba(&mut dict.textures[idx], raw, cw, ch, comp, gen_mipmaps)?;
    } else {
        let new_tex = build_texture_from_rgba(
            texture_name.to_string(),
            String::new(),
            raw,
            cw,
            ch,
            dict.rw_version,
            comp,
            gen_mipmaps,
        )?;
        dict.textures.push(new_tex);
    }

    let saved = save_txd_dict(
        session,
        &dict,
        &file_name,
        resolve_direct_path(txd_source, output_path).as_deref(),
        target,
        format!("Composição de {} camada(s) em '{texture_name}' ({file_name})", layers.len()),
    )?;

    Ok(json!({
        "saved_path": saved,
        "texture": texture_name,
        "width": cw,
        "height": ch,
        "layers_applied": layers.len(),
    }))
}

// =========================================================================
// 5. TRUETYPE TEXT & SIGN GENERATOR
// =========================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct DrawTextSignSpec {
    pub text: String,
    pub font: Option<String>,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default = "default_white")]
    pub color: String,
    pub stroke_color: Option<String>,
    #[serde(default)]
    pub stroke_width: i32,
    pub shadow_color: Option<String>,
    #[serde(default)]
    pub shadow_offset: [i32; 2],
    pub bg_color: Option<String>,
    #[serde(default = "default_pad")]
    pub padding: i32,
    #[serde(default = "default_align")]
    pub align: String, // "center" | "left" | "right"
    pub x: Option<f32>,
    pub y: Option<f32>,
    #[serde(default)]
    pub wear: f32, // 0.0..1.0 subtle sign weathering
}

fn default_font_size() -> f32 {
    48.0
}
fn default_white() -> String {
    "#ffffff".to_string()
}
fn default_pad() -> i32 {
    12
}
fn default_align() -> String {
    "center".to_string()
}

pub fn txd_draw_text_sign(
    session: &EngineSession,
    txd_source: &str,
    texture_name: &str,
    spec: &DrawTextSignSpec,
    compression: Option<&str>,
    gen_mipmaps: bool,
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    let (mut dict, _, file_name) = load_txd_from_source(session, txd_source)?;
    let tex = dict
        .textures
        .iter_mut()
        .find(|t| t.name.eq_ignore_ascii_case(texture_name))
        .ok_or_else(|| format!("Textura '{texture_name}' não encontrada em '{file_name}'."))?;
    let m0 = tex
        .mipmaps
        .first()
        .ok_or_else(|| format!("Textura '{texture_name}' sem mipmap nível 0."))?;
    let (w, h) = (m0.width, m0.height);
    let mut canvas = RgbaImage::from_raw(w, h, m0.rgba.clone())
        .ok_or_else(|| "Buffer RGBA inválido.".to_string())?;

    let font = load_system_font(spec.font.as_deref());
    let fg = parse_hex_rgba(&spec.color)?;
    let stroke_col = spec.stroke_color.as_deref().map(parse_hex_rgba).transpose()?;
    let shadow_col = spec.shadow_color.as_deref().map(parse_hex_rgba).transpose()?;
    let bg_col = spec.bg_color.as_deref().map(parse_hex_rgba).transpose()?;

    let lines: Vec<&str> = spec.text.split('\n').collect();
    let line_h = spec.font_size * 1.15;
    let total_h = line_h * lines.len().max(1) as f32;

    let max_line_w: f32 = lines
        .iter()
        .map(|ln| {
            if let Some(ref f) = font {
                measure_text_ttf(f, ln, spec.font_size).0
            } else {
                (ln.chars().count() as f32) * (spec.font_size * 0.55)
            }
        })
        .fold(0.0f32, f32::max);

    let start_y = spec.y.unwrap_or(((h as f32) - total_h) * 0.5);
    let anchor_x = spec.x.unwrap_or(match spec.align.as_str() {
        "left" => spec.padding as f32,
        "right" => (w as f32) - spec.padding as f32,
        _ => (w as f32) * 0.5,
    });

    // Optional sign background panel
    if let Some(bg) = bg_col {
        let bx0 = match spec.align.as_str() {
            "left" => (anchor_x - spec.padding as f32).floor() as i32,
            "right" => (anchor_x - max_line_w - spec.padding as f32).floor() as i32,
            _ => (anchor_x - max_line_w * 0.5 - spec.padding as f32).floor() as i32,
        };
        let by0 = (start_y - spec.padding as f32).floor() as i32;
        let bx1 = (bx0 as f32 + max_line_w + (spec.padding * 2) as f32).ceil() as i32;
        let by1 = (by0 as f32 + total_h + (spec.padding * 2) as f32).ceil() as i32;
        for py in by0.max(0)..by1.min(h as i32) {
            for px in bx0.max(0)..bx1.min(w as i32) {
                let dp = canvas.get_pixel_mut(px as u32, py as u32);
                composite_pixel(&mut dp.0, bg, 1.0, "normal");
            }
        }
    }

    let mut text_layer = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    for (idx, line) in lines.iter().enumerate() {
        let lw = if let Some(ref f) = font {
            measure_text_ttf(f, line, spec.font_size).0
        } else {
            (line.chars().count() as f32) * (spec.font_size * 0.55)
        };
        let lx = match spec.align.as_str() {
            "left" => anchor_x,
            "right" => anchor_x - lw,
            _ => anchor_x - lw * 0.5,
        };
        let ly = start_y + (idx as f32) * line_h;

        if let Some(ref f) = font {
            if let Some(sc) = shadow_col {
                draw_text_ttf(
                    &mut text_layer,
                    f,
                    line,
                    lx + spec.shadow_offset[0] as f32,
                    ly + spec.shadow_offset[1] as f32,
                    spec.font_size,
                    sc,
                );
            }
            if let Some(st) = stroke_col {
                let sw = spec.stroke_width.clamp(1, 8);
                for oy in -sw..=sw {
                    for ox in -sw..=sw {
                        if ox * ox + oy * oy <= sw * sw && (ox != 0 || oy != 0) {
                            draw_text_ttf(&mut text_layer, f, line, lx + ox as f32, ly + oy as f32, spec.font_size, st);
                        }
                    }
                }
            }
            draw_text_ttf(&mut text_layer, f, line, lx, ly, spec.font_size, fg);
        } else {
            let sc = (spec.font_size / 8.0).round().max(1.0) as i32;
            draw_fallback_text(&mut text_layer, line, lx as i32, ly as i32, sc, fg);
        }
    }

    // Optional sign weathering (chips off tiny flecks of paint)
    let wear = spec.wear.clamp(0.0, 1.0);
    for py in 0..h {
        for px in 0..w {
            let mut tp = text_layer.get_pixel(px, py).0;
            if tp[3] == 0 {
                continue;
            }
            if wear > 0.01 {
                let n = hash_u32((px / 2).wrapping_mul(374_761_393) ^ (py / 2).wrapping_mul(668_265_263));
                if n < wear * 0.38 {
                    tp[3] = ((tp[3] as f32) * 0.2).round() as u8;
                }
            }
            let dp = canvas.get_pixel_mut(px, py);
            composite_pixel(&mut dp.0, tp, 1.0, "normal");
        }
    }

    let comp = parse_compression_opt(compression);
    update_texture_rgba(tex, canvas.into_raw(), w, h, comp, gen_mipmaps)?;

    let saved = save_txd_dict(
        session,
        &dict,
        &file_name,
        resolve_direct_path(txd_source, output_path).as_deref(),
        target,
        format!("Letreiro desenhado em '{texture_name}' ({file_name})"),
    )?;

    Ok(json!({
        "saved_path": saved,
        "texture": texture_name,
        "width": w,
        "height": h,
        "font_loaded": font.is_some(),
        "lines": lines.len(),
    }))
}

// =========================================================================
// 6. CREATE NEW TXD FROM SPEC
// =========================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct CreateTextureItemSpec {
    pub name: String,
    #[serde(default)]
    pub mask_name: String,
    pub image_path: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fill_color: Option<String>,
    pub secondary_color: Option<String>,
    pub pattern: Option<String>, // "solid" | "gradient" | "checker" | "stripes" | "bricks" | "asphalt"
    pub compression: Option<String>,
    #[serde(default = "default_true")]
    pub generate_mipmaps: bool,
}

pub fn txd_create_from_spec(
    session: &EngineSession,
    txd_name: &str,
    items: &[CreateTextureItemSpec],
    output_path: Option<&Path>,
    target: &SaveTarget,
) -> Result<Value, String> {
    if items.is_empty() {
        return Err("Informe pelo menos 1 textura em `textures`.".to_string());
    }
    let file_name = if txd_name.to_ascii_lowercase().ends_with(".txd") {
        Path::new(txd_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("custom.txd")
            .to_string()
    } else {
        format!("{txd_name}.txd")
    };

    let mut dict = TexDictionary::new(Platform::D3D9, RwVersion::GTASA_PC);
    let mut created = Vec::new();

    for it in items {
        let comp = parse_compression_opt(it.compression.as_deref());
        let tex = if let Some(ref ip) = it.image_path {
            let img = image::open(ip)
                .map_err(|e| format!("Falha ao abrir imagem '{ip}': {e}"))?
                .to_rgba8();
            let (mut w, mut h) = img.dimensions();
            let img = if let (Some(tw), Some(th)) = (it.width, it.height) {
                w = tw;
                h = th;
                image::imageops::resize(&img, tw, th, FilterType::Lanczos3)
            } else {
                img
            };
            build_texture_from_rgba(
                it.name.clone(),
                it.mask_name.clone(),
                img.into_raw(),
                w,
                h,
                dict.rw_version,
                comp,
                it.generate_mipmaps,
            )?
        } else {
            let w = it.width.unwrap_or(256).clamp(16, 2048);
            let h = it.height.unwrap_or(256).clamp(16, 2048);
            let c1 = parse_hex_rgba(it.fill_color.as_deref().unwrap_or("#3f3f46"))?;
            let c2 = parse_hex_rgba(it.secondary_color.as_deref().unwrap_or("#18181b"))?;
            let pat = it.pattern.as_deref().unwrap_or("solid").to_ascii_lowercase();
            let mut img = RgbaImage::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    let px = match pat.as_str() {
                        "checker" => {
                            if ((x / 32) + (y / 32)) % 2 == 0 { c1 } else { c2 }
                        }
                        "stripes" => {
                            if (x / 24) % 2 == 0 { c1 } else { c2 }
                        }
                        "gradient" => {
                            let u = y as f32 / (h.max(1) - 1).max(1) as f32;
                            [
                                (c1[0] as f32 * (1.0 - u) + c2[0] as f32 * u).round() as u8,
                                (c1[1] as f32 * (1.0 - u) + c2[1] as f32 * u).round() as u8,
                                (c1[2] as f32 * (1.0 - u) + c2[2] as f32 * u).round() as u8,
                                255,
                            ]
                        }
                        "bricks" => {
                            let row = y / 24;
                            let ox = if row % 2 == 0 { 0 } else { 24 };
                            let mortar = (y % 24) < 3 || ((x + ox) % 48) < 3;
                            if mortar { c2 } else { c1 }
                        }
                        "asphalt" => {
                            let n = (hash_u32(x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) - 0.5) * 32.0;
                            [
                                (c1[0] as f32 + n).clamp(0.0, 255.0) as u8,
                                (c1[1] as f32 + n).clamp(0.0, 255.0) as u8,
                                (c1[2] as f32 + n).clamp(0.0, 255.0) as u8,
                                255,
                            ]
                        }
                        _ => c1,
                    };
                    img.put_pixel(x, y, Rgba(px));
                }
            }
            build_texture_from_rgba(
                it.name.clone(),
                it.mask_name.clone(),
                img.into_raw(),
                w,
                h,
                dict.rw_version,
                comp,
                it.generate_mipmaps,
            )?
        };
        created.push(json!({
            "name": tex.name,
            "width": tex.width(),
            "height": tex.height(),
            "compression": format!("{:?}", tex.compression),
            "mipmaps": tex.mipmaps.len(),
        }));
        dict.textures.push(tex);
    }

    let saved = save_txd_dict(
        session,
        &dict,
        &file_name,
        output_path,
        target,
        format!("Criado TXD '{file_name}' com {} textura(s)", created.len()),
    )?;

    Ok(json!({
        "saved_path": saved,
        "texture_count": created.len(),
        "textures": created,
    }))
}

// =========================================================================
// 7. BATCH RETEXTURE REGION / TXD LIST
// =========================================================================

pub fn txd_batch_retexture_region(
    session: &EngineSession,
    region: Option<&str>,
    txd_names: Option<&[String]>,
    name_filter: Option<&str>,
    color_grade: &ColorGradeSpec,
    max_resolution: Option<u32>,
    compression: Option<&str>,
    gen_mipmaps: bool,
    limit: usize,
    target: &SaveTarget,
) -> Result<Value, String> {
    let mut txd_set: Vec<String> = Vec::new();
    let mut seen = HashSet::new();

    if let Some(names) = txd_names {
        for n in names {
            let low = n.trim().to_ascii_lowercase();
            if !low.is_empty() && seen.insert(low.clone()) {
                txd_set.push(low);
            }
        }
    }

    if let Some(reg) = region {
        let rq = reg.trim().to_ascii_lowercase();
        for m in &session.catalog.models {
            if m.region.to_ascii_lowercase() == rq
                || m.ipl_regions.iter().any(|ir| ir.to_ascii_lowercase() == rq)
            {
                let t = m.txd_name.trim().to_ascii_lowercase();
                if !t.is_empty() && seen.insert(t.clone()) {
                    txd_set.push(t);
                }
            }
        }
    }

    if let Some(nf) = name_filter {
        let q = nf.trim().to_ascii_lowercase();
        if !q.is_empty() {
            txd_set.retain(|t| t.contains(&q));
        }
    }

    if txd_set.is_empty() {
        return Err("Nenhum TXD encontrado para os critérios informados (`region` / `txd_names` / `name_filter`).".to_string());
    }

    let cap = limit.clamp(1, 200);
    let total_matched = txd_set.len();
    txd_set.truncate(cap);

    let comp = parse_compression_opt(compression);
    let mut processed = Vec::new();
    let mut failed = Vec::new();

    for txd in &txd_set {
        let res = (|| -> Result<Value, String> {
            let (mut dict, _, file_name) = load_txd_from_source(session, txd)?;
            let mut tex_count = 0usize;
            for tex in &mut dict.textures {
                let Some(m0) = tex.mipmaps.first() else {
                    continue;
                };
                let (mut w, mut h) = (m0.width, m0.height);
                let mut rgba = apply_color_grade_to_rgba(&m0.rgba, w, h, color_grade)?;
                if let Some(max_r) = max_resolution {
                    if w > max_r || h > max_r {
                        let scale = (max_r as f32 / w.max(h) as f32).min(1.0);
                        let nw = ((w as f32 * scale) as u32).max(16).next_power_of_two().min(max_r);
                        let nh = ((h as f32 * scale) as u32).max(16).next_power_of_two().min(max_r);
                        if let Some(im) = RgbaImage::from_raw(w, h, rgba.clone()) {
                            rgba = image::imageops::resize(&im, nw, nh, FilterType::Lanczos3).into_raw();
                            w = nw;
                            h = nh;
                        }
                    }
                }
                update_texture_rgba(tex, rgba, w, h, comp, gen_mipmaps)?;
                tex_count += 1;
            }
            let saved = save_txd_dict(
                session,
                &dict,
                &file_name,
                None,
                target,
                format!("Retexturização em lote ({file_name}, {tex_count} texturas)"),
            )?;
            Ok(json!({ "txd": file_name, "textures": tex_count, "saved_path": saved }))
        })();

        match res {
            Ok(v) => processed.push(v),
            Err(e) => failed.push(json!({ "txd": txd, "error": e })),
        }
    }

    Ok(json!({
        "region": region,
        "total_matched": total_matched,
        "processed_count": processed.len(),
        "failed_count": failed.len(),
        "processed": processed,
        "failed": failed,
    }))
}

// =========================================================================
// 8. MODLOADER ASSET AUDITOR & AUTO-FIXER
// =========================================================================

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            collect_files_recursive(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn nearest_pot(v: u32) -> u32 {
    if v <= 16 {
        return 16;
    }
    let next = v.next_power_of_two().min(4096);
    let prev = (next / 2).max(16);
    if next - v <= v - prev { next } else { prev }
}

pub fn mod_audit_assets(
    session: &EngineSession,
    mod_folder: Option<&str>,
    dir_path: Option<&Path>,
    auto_fix: bool,
) -> Result<Value, String> {
    let target_dir = if let Some(dp) = dir_path {
        dp.to_path_buf()
    } else {
        let root = session.require_gta_root()?;
        modloader_mod_root(root, mod_folder)?
    };

    if !target_dir.is_dir() {
        return Err(format!("Pasta de mod não encontrada: '{}'.", target_dir.display()));
    }

    let mut files = Vec::new();
    collect_files_recursive(&target_dir, &mut files);

    let mut txd_files = Vec::new();
    let mut dff_files = Vec::new();
    for f in files {
        match f.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("txd") => txd_files.push(f),
            Some("dff") => dff_files.push(f),
            _ => {}
        }
    }

    let mut issues = Vec::new();
    let mut fixes_applied = Vec::new();
    let mut total_vram_bytes: u64 = 0;
    let mut local_txd_textures: HashMap<String, HashSet<String>> = HashMap::new();

    for txd_p in &txd_files {
        let bytes = match fs::read(txd_p) {
            Ok(b) => b,
            Err(e) => {
                issues.push(json!({ "severity": "error", "file": txd_p.display().to_string(), "issue": format!("Falha ao ler TXD: {e}") }));
                continue;
            }
        };
        let mut dict = match TexDictionary::from_bytes(&bytes, TxdReadOptions { tolerant_block_lengths: true }) {
            Ok(d) => d,
            Err(e) => {
                issues.push(json!({ "severity": "error", "file": txd_p.display().to_string(), "issue": format!("TXD corrompido: {e}") }));
                continue;
            }
        };

        let stem = txd_p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let mut names_here = HashSet::new();
        let mut dirty = false;

        for tex in &mut dict.textures {
            names_here.insert(tex.name.to_ascii_lowercase());
            let w = tex.width();
            let h = tex.height();

            // Estimate GPU VRAM footprint
            let bpp: f64 = match tex.compression {
                Compression::Dxt1 => 0.5,
                Compression::Dxt3 | Compression::Dxt5 => 1.0,
                Compression::None => 4.0,
            };
            let mip_mult = if tex.mipmaps.len() > 1 { 1.333 } else { 1.0 };
            total_vram_bytes += ((w as f64) * (h as f64) * bpp * mip_mult) as u64;

            if tex.name.len() > 31 {
                issues.push(json!({
                    "severity": "error",
                    "file": txd_p.display().to_string(),
                    "texture": tex.name,
                    "issue": format!("Nome excede limite RenderWare de 31 caracteres ({} chars).", tex.name.len())
                }));
            }

            if !tex.is_power_of_two() && w > 0 && h > 0 {
                issues.push(json!({
                    "severity": "error",
                    "file": txd_p.display().to_string(),
                    "texture": tex.name,
                    "issue": format!("Dimensão {w}x{h} não é potência de 2 (causa crash/blur no GTA SA).")
                }));
                if auto_fix {
                    let nw = nearest_pot(w);
                    let nh = nearest_pot(h);
                    if tex.resize(nw, nh).is_ok() {
                        dirty = true;
                        fixes_applied.push(format!("{}: '{}' redimensionada {w}x{h} -> {nw}x{nh}", txd_p.display(), tex.name));
                    }
                }
            }

            if tex.mipmaps.len() <= 1 && tex.width() >= 32 && tex.height() >= 32 {
                issues.push(json!({
                    "severity": "warning",
                    "file": txd_p.display().to_string(),
                    "texture": tex.name,
                    "issue": "Sem mipmaps (gera serrilhado/shimmering à distância)."
                }));
                if auto_fix && tex.generate_mipmaps(None).is_ok() {
                    dirty = true;
                    fixes_applied.push(format!("{}: mipmaps gerados para '{}'", txd_p.display(), tex.name));
                }
            }

            if let Some(m0) = tex.mipmaps.first() {
                let real_alpha = rgba_has_transparency(&m0.rgba);
                if real_alpha && tex.compression == Compression::Dxt1 {
                    issues.push(json!({
                        "severity": "warning",
                        "file": txd_p.display().to_string(),
                        "texture": tex.name,
                        "issue": "Textura possui transparência real mas usa DXT1 (causa bordas pretas; recomendado DXT5)."
                    }));
                    if auto_fix {
                        tex.compression = Compression::Dxt5;
                        tex.has_alpha = true;
                        tex.raster_format = RasterFormat::C4444;
                        dirty = true;
                        fixes_applied.push(format!("{}: '{}' promovida DXT1 -> DXT5", txd_p.display(), tex.name));
                    }
                }
            }
        }

        if dirty {
            if let Ok(out_bytes) = dict.to_bytes() {
                let _ = fs::write(txd_p, out_bytes);
            }
        }

        local_txd_textures.insert(stem, names_here);
    }

    // Check DFF missing textures against local TXDs + game catalog
    for dff_p in &dff_files {
        let Ok(bytes) = fs::read(dff_p) else {
            continue;
        };
        let Ok(insp) = inspect_dff(&bytes) else {
            issues.push(json!({ "severity": "error", "file": dff_p.display().to_string(), "issue": "Falha ao ler estrutura DFF." }));
            continue;
        };
        let stem = dff_p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let mut available: HashSet<String> = local_txd_textures.get(&stem).cloned().unwrap_or_default();

        // Also check catalog TXD & txdp parent chain if workspace is open
        if let Some(model) = session.catalog.models.iter().find(|m| m.model_name.eq_ignore_ascii_case(&stem)) {
            if let Some(local_m) = local_txd_textures.get(&model.txd_name.to_ascii_lowercase()) {
                available.extend(local_m.iter().cloned());
            }
            let rel = session.resolve_txd_relations(&model.txd_name);
            for txd_chain_name in &rel.parent_chain {
                if let Ok((d, _, _)) = load_txd_from_source(session, txd_chain_name) {
                    for t in d.textures {
                        available.insert(t.name.to_ascii_lowercase());
                    }
                }
            }
        }

        let mut missing = Vec::new();
        for mat_tex in &insp.diffuse_textures {
            let low = mat_tex.to_ascii_lowercase();
            if !low.is_empty() && !available.contains(&low) {
                missing.push(mat_tex.clone());
            }
        }
        if !missing.is_empty() {
            issues.push(json!({
                "severity": "error",
                "file": dff_p.display().to_string(),
                "issue": format!("DFF referencia {} textura(s) não encontrada(s): {}", missing.len(), missing.join(", "))
            }));
        }
    }

    Ok(json!({
        "audited_dir": target_dir.display().to_string(),
        "txd_files_count": txd_files.len(),
        "dff_files_count": dff_files.len(),
        "estimated_vram_mb": ((total_vram_bytes as f64) / (1024.0 * 1024.0) * 100.0).round() / 100.0,
        "issues_count": issues.len(),
        "issues": issues,
        "auto_fix": auto_fix,
        "fixes_applied": fixes_applied,
        "healthy": issues.is_empty(),
    }))
}

// =========================================================================
// 9. GTA SA TXD CONVENTIONS KNOWLEDGE RESOURCE
// =========================================================================

pub fn txd_conventions_doc() -> Value {
    json!({
        "title": "Guia Oficial de Texturas (.TXD) e RenderWare 3.6 para GTA San Andreas",
        "rules": [
            "Dimensões SEMPRE em potência de 2 (64, 128, 256, 512, 1024, 2048). Texturas fora de potência de 2 causam blur ou crash.",
            "Limite rígido de 31 caracteres ASCII para `name` e `mask_name` dentro do .txd.",
            "Compressão recomendada: DXT1 para texturas 100% opacas (menor VRAM), DXT5 para transparência suave/decalques/vidros/folhagens, RGBA32 ('none') apenas para HUD/fontes/mapas críticos sem artefatos.",
            "Sempre gerar Mipmaps para texturas do mundo 3D (prédios, ruas, carros, roupas) — evita serrilhado à distância. NÃO gerar mipmaps para elementos 2D de HUD/menu se quiser nitidez absoluta.",
            "Nunca salvar direto sobrescrevendo gta3.img sem necessidade: prefira `save_mode: 'modloader'` em uma pasta isolada `modloader/<nome_do_mod>/`.",
            "Cadeia de herança `txdp`: muitos prédios herdam texturas compartilhadas de TXDs pais (ex.: `generic.txd`, `vehicle.txd`). Use `gta_catalog_txd_relations` antes de editar.",
            "Paintjobs de carros usam nomes `remap*` (ex.: `elegy1body256`, `remapelegybody128`) e modelos usam texturas globais de `models/generic/vehicle.txd` (`vehiclelights128`, `vehicletyres128`, `vehiclegrunge256`).",
            "Roupas e corpo do CJ ficam em `models/player.img`, enquanto pedestres/carros/mapa ficam em `models/gta3.img`."
        ],
        "recommended_ai_workflow": [
            "1. Localize os modelos/TXDs com `gta_catalog_search` e `gta_catalog_txd_relations`.",
            "2. Inspecione todas as texturas de uma vez com `gta_txd_contact_sheet` (visual multimodal!).",
            "3. Aplique edições com `gta_txd_color_grade`, `gta_txd_compose_layers`, `gta_txd_draw_text_sign`, `gta_txd_alpha_edit` ou `gta_txd_batch_retexture_region`, sempre em `save_mode: 'modloader'`.",
            "4. Revise o resultado visualmente chamando `gta_txd_contact_sheet` ou `gta_txd_export_png` no arquivo salvo no ModLoader.",
            "5. Finalize executando `gta_mod_audit_assets(mod_folder=..., auto_fix=true)` para garantir 0 erros de DXT/mipmaps/VRAM."
        ]
    })
}
