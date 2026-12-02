use crate::codecs::{
    compress_dxt, decompress_dxt, generate_mipmap_chain, load_external_image, resize_rgba,
    rgba_has_transparency, ImportedImage,
};
use crate::error::{RwError, RwResult};
use crate::platform::platform_codec;
use crate::raster::{AddressingMode, Compression, FilterMode, PaletteType, Platform, RasterFormat};
use crate::stream::{chunk_id, RwReader, RwWriter};
use crate::version::RwVersion;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A single decoded mipmap surface (RGBA8 canonical in-memory representation).
#[derive(Debug, Clone)]
pub struct MipLevel {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Preserved unknown RenderWare extension chunk attached to a texture or dictionary.
#[derive(Debug, Clone)]
pub struct RawExtensionChunk {
    pub chunk_type: u32,
    pub rw_version_raw: u32,
    pub payload: Vec<u8>,
}

/// Raw header snapshot for the TXD Workshop-style Header Debugger & 32-bit Flags Inspector.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TextureHeaderDebug {
    pub platform_id: u32,
    pub filter_flags: u32,
    pub raster_format_raw: u32,
    pub d3d_format_or_alpha: u32,
    pub depth: u8,
    pub mipmap_count: u8,
    pub raster_type: u8,
    pub compression_or_flags: u8,
}

/// RenderWare Texture entry inside a `.txd` dictionary.
#[derive(Debug, Clone)]
pub struct Texture {
    pub name: String,
    pub mask_name: String,
    pub platform: Platform,
    pub rw_version: RwVersion,
    pub raster_format: RasterFormat,
    pub depth: u8,
    pub compression: Compression,
    pub palette_type: PaletteType,
    pub has_alpha: bool,
    pub filter_mode: FilterMode,
    pub u_addressing: AddressingMode,
    pub v_addressing: AddressingMode,
    pub auto_mipmaps: bool,
    pub raster_type: u8,
    pub d3d9_flags: u8,
    pub d3d_format: u32,
    pub sky_mipmap_val: Option<u32>,
    pub raw_extensions: Vec<RawExtensionChunk>,
    pub mipmaps: Vec<MipLevel>,
    pub header_debug: TextureHeaderDebug,
}

impl Texture {
    pub fn width(&self) -> u32 {
        self.mipmaps.first().map(|m| m.width).unwrap_or(0)
    }

    pub fn height(&self) -> u32 {
        self.mipmaps.first().map(|m| m.height).unwrap_or(0)
    }

    pub fn is_power_of_two(&self) -> bool {
        let w = self.width();
        let h = self.height();
        w > 0 && h > 0 && w.is_power_of_two() && h.is_power_of_two()
    }

    /// Create a texture from an external image file (PNG, BMP, TGA, JPEG, TIFF, DDS).
    pub fn from_image_file(
        path: &Path,
        name: String,
        mask_name: String,
        platform: Platform,
        rw_version: RwVersion,
        compression: Compression,
        raster_format: RasterFormat,
        palette_type: PaletteType,
        gen_mipmaps: bool,
        max_mip_levels: Option<u8>,
    ) -> RwResult<Self> {
        let imported = load_external_image(path)?;
        let (mipmaps, detected_alpha, final_comp) = match imported {
            ImportedImage::Rgba {
                width,
                height,
                rgba,
                has_alpha,
            } => {
                let mips = if gen_mipmaps {
                    generate_mipmap_chain(&rgba, width, height, max_mip_levels)?
                } else {
                    vec![(width, height, rgba)]
                };
                (
                    mips.into_iter()
                        .map(|(w, h, r)| MipLevel {
                            width: w,
                            height: h,
                            rgba: r,
                        })
                        .collect(),
                    has_alpha,
                    compression,
                )
            }
            ImportedImage::Dds(dds) => {
                let mut mips = Vec::with_capacity(dds.mipmaps.len());
                for (mw, mh, data) in dds.mipmaps {
                    let rgba = if dds.compression != Compression::None {
                        decompress_dxt(&data, mw, mh, dds.compression)?
                    } else {
                        data
                    };
                    mips.push(MipLevel {
                        width: mw,
                        height: mh,
                        rgba,
                    });
                }
                if gen_mipmaps && mips.len() == 1 {
                    let base = &mips[0];
                    let chain = generate_mipmap_chain(&base.rgba, base.width, base.height, max_mip_levels)?;
                    mips = chain
                        .into_iter()
                        .map(|(w, h, r)| MipLevel {
                            width: w,
                            height: h,
                            rgba: r,
                        })
                        .collect();
                }
                let has_alpha = dds.has_alpha || mips.first().is_some_and(|m| rgba_has_transparency(&m.rgba));
                (mips, has_alpha, compression)
            }
        };

        let has_alpha = detected_alpha || !mask_name.is_empty() || raster_format.has_alpha_channel();
        let effective_raster = if final_comp == Compression::None && raster_format == RasterFormat::Default {
            if has_alpha {
                RasterFormat::C8888
            } else {
                RasterFormat::C888
            }
        } else if final_comp != Compression::None {
            if final_comp == Compression::Dxt1 && !has_alpha {
                RasterFormat::C565
            } else if final_comp == Compression::Dxt1 {
                RasterFormat::C1555
            } else {
                RasterFormat::C4444
            }
        } else {
            raster_format
        };

        let filter_mode = if mipmaps.len() > 1 {
            FilterMode::LinearMipLinear
        } else {
            FilterMode::Linear
        };

        Ok(Self {
            name,
            mask_name,
            platform,
            rw_version,
            raster_format: effective_raster,
            depth: effective_raster.default_depth(),
            compression: final_comp,
            palette_type,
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
            mipmaps,
            header_debug: TextureHeaderDebug::default(),
        })
    }

    /// Generate or regenerate the mipmap chain from level 0.
    pub fn generate_mipmaps(&mut self, max_levels: Option<u8>) -> RwResult<()> {
        let Some(base) = self.mipmaps.first() else {
            return Ok(());
        };
        let chain = generate_mipmap_chain(&base.rgba, base.width, base.height, max_levels)?;
        self.mipmaps = chain
            .into_iter()
            .map(|(w, h, r)| MipLevel {
                width: w,
                height: h,
                rgba: r,
            })
            .collect();
        if self.mipmaps.len() > 1 && matches!(self.filter_mode, FilterMode::Linear | FilterMode::Nearest) {
            self.filter_mode = FilterMode::LinearMipLinear;
        }
        Ok(())
    }

    /// Remove all mipmaps beyond level 0.
    pub fn clear_mipmaps(&mut self) {
        if self.mipmaps.len() > 1 {
            self.mipmaps.truncate(1);
        }
        self.auto_mipmaps = false;
        if matches!(
            self.filter_mode,
            FilterMode::MipNearest
                | FilterMode::MipLinear
                | FilterMode::LinearMipNearest
                | FilterMode::LinearMipLinear
        ) {
            self.filter_mode = FilterMode::Linear;
        }
    }

    /// Resize base texture (and regenerate mipmaps if the texture had them).
    pub fn resize(&mut self, new_width: u32, new_height: u32) -> RwResult<()> {
        let had_mips = self.mipmaps.len() > 1;
        let prev_levels = self.mipmaps.len().min(255) as u8;
        let Some(base) = self.mipmaps.first() else {
            return Ok(());
        };
        let resized = resize_rgba(&base.rgba, base.width, base.height, new_width, new_height)?;
        self.mipmaps = vec![MipLevel {
            width: new_width,
            height: new_height,
            rgba: resized,
        }];
        if had_mips {
            self.generate_mipmaps(Some(prev_levels))?;
        }
        Ok(())
    }

    /// Encode compressed DXT mip buffers on demand (e.g. for DDS export).
    pub fn encode_dxt_mipmaps(&self) -> RwResult<Vec<Vec<u8>>> {
        let mut out = Vec::with_capacity(self.mipmaps.len());
        for m in &self.mipmaps {
            out.push(compress_dxt(&m.rgba, m.width, m.height, self.compression, true)?);
        }
        Ok(out)
    }

    /// Apply TXD Workshop's ZModeler-compatible alpha naming convention.
    pub fn apply_zmodeler_alpha_name(&mut self) {
        if !self.has_alpha {
            return;
        }
        let lower = self.name.to_ascii_lowercase();
        self.mask_name = match lower.as_str() {
            "white128a" => "crackedglass128a".to_string(),
            "white64" | "black64" => "scratcha64".to_string(),
            _ => format!("{}a", self.name),
        };
    }

    /// Heuristic matching TXD Workshop's "Add mipmaps to suggested images" (world power-of-2 textures >= 64px).
    pub fn is_suggested_for_mipmaps(&self) -> bool {
        self.is_power_of_two() && self.width() >= 64 && self.height() >= 64
    }
}

/// Complete RenderWare Texture Dictionary (`.txd`).
#[derive(Debug, Clone)]
pub struct TexDictionary {
    pub rw_version: RwVersion,
    pub platform: Platform,
    pub device_id: u16,
    pub textures: Vec<Texture>,
    pub raw_extensions: Vec<RawExtensionChunk>,
    pub warnings: Vec<String>,
}

/// Parser options (including Magic.TXD's "Deserialize without blocklengths").
#[derive(Debug, Clone, Copy, Default)]
pub struct TxdReadOptions {
    pub tolerant_block_lengths: bool,
}

impl TexDictionary {
    /// Create a new empty TXD with the chosen platform and RenderWare version.
    pub fn new(platform: Platform, rw_version: RwVersion) -> Self {
        let device_id = match platform {
            Platform::D3D8 => 1,
            Platform::D3D9 => 2,
            _ => 0,
        };
        Self {
            rw_version,
            platform,
            device_id,
            textures: Vec::new(),
            raw_extensions: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Parse a `.txd` binary stream.
    pub fn from_bytes(bytes: &[u8], opts: TxdReadOptions) -> RwResult<Self> {
        let mut reader = RwReader::new(bytes);
        let dict_hdr = reader.expect_chunk(chunk_id::TEX_DICTIONARY)?;
        let rw_version = dict_hdr.rw_version();
        let dict_slice = reader.read_chunk_slice(dict_hdr.chunk_size, opts.tolerant_block_lengths)?;
        let mut dict_reader = RwReader::new(dict_slice);

        let struct_hdr = dict_reader.expect_chunk(chunk_id::STRUCT)?;
        let struct_slice = dict_reader.read_chunk_slice(struct_hdr.chunk_size, opts.tolerant_block_lengths)?;
        let mut sr = RwReader::new(struct_slice);

        let (tex_count, device_id) = if struct_slice.len() >= 4 {
            let c = sr.read_u16()? as usize;
            let dev = sr.read_u16()?;
            (c, dev)
        } else {
            return Err(RwError::UnexpectedEof {
                offset: 0,
                needed: 4,
                remaining: struct_slice.len(),
            });
        };

        let mut warnings = Vec::new();
        let mut textures = Vec::with_capacity(tex_count);
        let mut detected_platform = if device_id == 2 || rw_version.minor >= 6 {
            Platform::D3D9
        } else {
            Platform::D3D8
        };

        for idx in 0..tex_count {
            if dict_reader.remaining() < 12 {
                warnings.push(format!(
                    "TXD declared {tex_count} textures, but stream ended after {idx}"
                ));
                break;
            }
            let tex_hdr = dict_reader.expect_chunk(chunk_id::TEXTURE_NATIVE)?;
            let tex_slice = dict_reader.read_chunk_slice(tex_hdr.chunk_size, opts.tolerant_block_lengths)?;
            let mut tr = RwReader::new(tex_slice);

            let tex_struct_hdr = tr.expect_chunk(chunk_id::STRUCT)?;
            let tex_struct_slice = tr.read_chunk_slice(tex_struct_hdr.chunk_size, opts.tolerant_block_lengths)?;
            if tex_struct_slice.len() < 4 {
                return Err(RwError::UnexpectedEof {
                    offset: tr.pos(),
                    needed: 4,
                    remaining: tex_struct_slice.len(),
                });
            }
            let platform_id = u32::from_le_bytes([
                tex_struct_slice[0],
                tex_struct_slice[1],
                tex_struct_slice[2],
                tex_struct_slice[3],
            ]);
            let platform = Platform::from_id(platform_id);
            if idx == 0 {
                detected_platform = platform;
            }

            let codec = platform_codec(platform)?;
            let mut tsr = RwReader::new(tex_struct_slice);
            let mut texture = codec.read_struct(&mut tsr, tex_hdr.rw_version(), &mut warnings)?;

            // Read texture EXTENSION chunk if present
            if tr.remaining() >= 12 {
                if let Ok(ext_hdr) = tr.expect_chunk(chunk_id::EXTENSION) {
                    if let Ok(ext_slice) = tr.read_chunk_slice(ext_hdr.chunk_size, opts.tolerant_block_lengths) {
                        let mut er = RwReader::new(ext_slice);
                        while er.remaining() >= 12 {
                            let Ok(sub) = er.read_chunk_header() else {
                                break;
                            };
                            let Ok(payload) = er.read_chunk_slice(sub.chunk_size, opts.tolerant_block_lengths) else {
                                break;
                            };
                            if sub.chunk_type == chunk_id::SKY_MIPMAP_VAL && payload.len() >= 4 {
                                texture.sky_mipmap_val = Some(u32::from_le_bytes([
                                    payload[0], payload[1], payload[2], payload[3],
                                ]));
                            } else {
                                texture.raw_extensions.push(RawExtensionChunk {
                                    chunk_type: sub.chunk_type,
                                    rw_version_raw: sub.rw_version_raw,
                                    payload: payload.to_vec(),
                                });
                            }
                        }
                    }
                }
            }

            textures.push(texture);
        }

        // Read TXD-level EXTENSION chunk if present
        let mut raw_extensions = Vec::new();
        if dict_reader.remaining() >= 12 {
            if let Ok(ext_hdr) = dict_reader.expect_chunk(chunk_id::EXTENSION) {
                if let Ok(ext_slice) = dict_reader.read_chunk_slice(ext_hdr.chunk_size, opts.tolerant_block_lengths) {
                    let mut er = RwReader::new(ext_slice);
                    while er.remaining() >= 12 {
                        let Ok(sub) = er.read_chunk_header() else {
                            break;
                        };
                        let Ok(payload) = er.read_chunk_slice(sub.chunk_size, opts.tolerant_block_lengths) else {
                            break;
                        };
                        raw_extensions.push(RawExtensionChunk {
                            chunk_type: sub.chunk_type,
                            rw_version_raw: sub.rw_version_raw,
                            payload: payload.to_vec(),
                        });
                    }
                }
            }
        }

        Ok(Self {
            rw_version,
            platform: detected_platform,
            device_id,
            textures,
            raw_extensions,
            warnings,
        })
    }

    /// Serialize this dictionary into a standard RenderWare `.txd` binary stream.
    pub fn to_bytes(&self) -> RwResult<Vec<u8>> {
        let mut writer = RwWriter::with_capacity(64 * 1024);
        let ver_raw = self.rw_version.to_raw();
        let dev_id = match self.platform {
            Platform::D3D8 => 1u16,
            Platform::D3D9 => 2u16,
            _ => self.device_id,
        };

        writer.write_chunk(chunk_id::TEX_DICTIONARY, ver_raw, |w| {
            // Dictionary STRUCT
            w.write_chunk(chunk_id::STRUCT, ver_raw, |sw| {
                sw.write_u16(self.textures.len() as u16);
                sw.write_u16(dev_id);
                Ok(())
            })?;

            // TEXTURE_NATIVE entries
            for tex in &self.textures {
                let target_platform = self.platform;
                let codec = platform_codec(target_platform)?;
                w.write_chunk(chunk_id::TEXTURE_NATIVE, ver_raw, |tw| {
                    tw.write_chunk(chunk_id::STRUCT, ver_raw, |tsw| {
                        codec.write_struct(tex, tsw)
                    })?;
                    tw.write_chunk(chunk_id::EXTENSION, ver_raw, |ew| {
                        if let Some(sky) = tex.sky_mipmap_val {
                            ew.write_chunk(chunk_id::SKY_MIPMAP_VAL, ver_raw, |skyw| {
                                skyw.write_u32(sky);
                                Ok(())
                            })?;
                        }
                        for ext in &tex.raw_extensions {
                            ew.write_chunk(ext.chunk_type, ext.rw_version_raw, |raw_w| {
                                raw_w.write_bytes(&ext.payload);
                                Ok(())
                            })?;
                        }
                        Ok(())
                    })?;
                    Ok(())
                })?;
            }

            // Dictionary EXTENSION
            w.write_chunk(chunk_id::EXTENSION, ver_raw, |ew| {
                for ext in &self.raw_extensions {
                    ew.write_chunk(ext.chunk_type, ext.rw_version_raw, |raw_w| {
                        raw_w.write_bytes(&ext.payload);
                        Ok(())
                    })?;
                }
                Ok(())
            })?;

            Ok(())
        })?;

        Ok(writer.into_bytes())
    }

    /// Change dictionary platform & RenderWare version, updating all contained textures.
    pub fn set_version(&mut self, platform: Platform, rw_version: RwVersion) {
        self.platform = platform;
        self.rw_version = rw_version;
        self.device_id = match platform {
            Platform::D3D8 => 1,
            Platform::D3D9 => 2,
            _ => 0,
        };
        for tex in &mut self.textures {
            tex.platform = platform;
            tex.rw_version = rw_version;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rgba(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                out.push(((x * 255) / w.max(1)) as u8);
                out.push(((y * 255) / h.max(1)) as u8);
                out.push(128);
                out.push(if x < w / 2 { 255 } else { 180 });
            }
        }
        out
    }

    fn make_texture(name: &str, platform: Platform, comp: Compression, pal: PaletteType, fmt: RasterFormat) -> Texture {
        let rgba = sample_rgba(16, 16);
        let mut tex = Texture {
            name: name.into(),
            mask_name: if comp == Compression::Dxt5 { format!("{name}a") } else { String::new() },
            platform,
            rw_version: if platform == Platform::D3D9 { RwVersion::GTASA_PC } else { RwVersion::GTAVC_PC },
            raster_format: fmt,
            depth: fmt.default_depth(),
            compression: comp,
            palette_type: pal,
            has_alpha: comp != Compression::Dxt1 && fmt != RasterFormat::C888,
            filter_mode: FilterMode::LinearMipLinear,
            u_addressing: AddressingMode::Wrap,
            v_addressing: AddressingMode::Clamp,
            auto_mipmaps: false,
            raster_type: 4,
            d3d9_flags: 0,
            d3d_format: 0,
            sky_mipmap_val: Some(0x0000_0FC0),
            raw_extensions: vec![],
            mipmaps: vec![MipLevel { width: 16, height: 16, rgba }],
            header_debug: TextureHeaderDebug::default(),
        };
        tex.generate_mipmaps(Some(4)).unwrap();
        tex
    }

    #[test]
    fn roundtrip_d3d9_all_modes() {
        let mut dict = TexDictionary::new(Platform::D3D9, RwVersion::GTASA_PC);
        dict.textures.push(make_texture("uncomp_rgba", Platform::D3D9, Compression::None, PaletteType::None, RasterFormat::C8888));
        dict.textures.push(make_texture("road_dxt1", Platform::D3D9, Compression::Dxt1, PaletteType::None, RasterFormat::C565));
        dict.textures.push(make_texture("glass_dxt5", Platform::D3D9, Compression::Dxt5, PaletteType::None, RasterFormat::C4444));
        dict.textures.push(make_texture("sign_pal8", Platform::D3D9, Compression::None, PaletteType::Pal8, RasterFormat::C8888));

        let bytes = dict.to_bytes().expect("serialize D3D9 TXD");
        let parsed = TexDictionary::from_bytes(&bytes, TxdReadOptions::default()).expect("parse D3D9 TXD");

        assert_eq!(parsed.platform, Platform::D3D9);
        assert_eq!(parsed.rw_version, RwVersion::GTASA_PC);
        assert_eq!(parsed.textures.len(), 4);
        assert_eq!(parsed.textures[0].name, "uncomp_rgba");
        assert_eq!(parsed.textures[0].mipmaps.len(), 4);
        assert_eq!(parsed.textures[0].mipmaps[0].rgba, dict.textures[0].mipmaps[0].rgba);
        assert_eq!(parsed.textures[0].u_addressing, AddressingMode::Wrap);
        assert_eq!(parsed.textures[0].v_addressing, AddressingMode::Clamp);
        assert_eq!(parsed.textures[0].sky_mipmap_val, Some(0x0000_0FC0));
        assert_eq!(parsed.textures[1].compression, Compression::Dxt1);
        assert_eq!(parsed.textures[2].compression, Compression::Dxt5);
        assert_eq!(parsed.textures[2].mask_name, "glass_dxt5a");
        assert_eq!(parsed.textures[3].palette_type, PaletteType::Pal8);
    }

    #[test]
    fn roundtrip_d3d8_gtavc() {
        let mut dict = TexDictionary::new(Platform::D3D8, RwVersion::GTAVC_PC);
        dict.textures.push(make_texture("vc_dxt3", Platform::D3D8, Compression::Dxt3, PaletteType::None, RasterFormat::C4444));
        dict.textures.push(make_texture("vc_565", Platform::D3D8, Compression::None, PaletteType::None, RasterFormat::C565));

        let bytes = dict.to_bytes().expect("serialize D3D8 TXD");
        let parsed = TexDictionary::from_bytes(&bytes, TxdReadOptions::default()).expect("parse D3D8 TXD");

        assert_eq!(parsed.platform, Platform::D3D8);
        assert_eq!(parsed.rw_version, RwVersion::GTAVC_PC);
        assert_eq!(parsed.textures.len(), 2);
        assert_eq!(parsed.textures[0].compression, Compression::Dxt3);
        assert_eq!(parsed.textures[1].raster_format, RasterFormat::C565);
    }

    #[test]
    fn zmodeler_alpha_rules() {
        let mut t = make_texture("white64", Platform::D3D8, Compression::None, PaletteType::None, RasterFormat::C8888);
        t.apply_zmodeler_alpha_name();
        assert_eq!(t.mask_name, "scratcha64");
        t.name = "white128a".into();
        t.apply_zmodeler_alpha_name();
        assert_eq!(t.mask_name, "crackedglass128a");
        t.name = "custom_tex".into();
        t.apply_zmodeler_alpha_name();
        assert_eq!(t.mask_name, "custom_texa");
    }
}
