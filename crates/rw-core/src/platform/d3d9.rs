use crate::codecs::{
    compress_dxt, decode_palettized, decode_uncompressed_pc, decompress_dxt,
    encode_uncompressed_pc, quantize_mipmaps,
};
use crate::error::RwResult;
use crate::platform::NativeTexturePlatform;
use crate::raster::{
    d3d_format, AddressingMode, Compression, FilterMode, PaletteType, Platform, RasterFormat,
};
use crate::stream::{RwReader, RwWriter};
use crate::txd::{MipLevel, Texture, TextureHeaderDebug};
use crate::version::RwVersion;

/// Direct3D 9 Native Texture codec (platform_id = 9 — GTA San Andreas PC).
pub struct D3D9Platform;

const D3D9_FLAG_ALPHA: u8 = 0x01;
const D3D9_FLAG_AUTO_MIPMAP: u8 = 0x04;
const D3D9_FLAG_COMPRESSED: u8 = 0x08;

impl NativeTexturePlatform for D3D9Platform {
    fn platform(&self) -> Platform {
        Platform::D3D9
    }

    fn read_struct(
        &self,
        reader: &mut RwReader<'_>,
        rw_version: RwVersion,
        warnings: &mut Vec<String>,
    ) -> RwResult<Texture> {
        let platform_id = reader.read_u32()?;
        let filter_flags = reader.read_u32()?;
        let name = reader.read_fixed_cstr(32)?;
        let mask_name = reader.read_fixed_cstr(32)?;
        let raster_format_raw = reader.read_u32()?;
        let d3d_fmt = reader.read_u32()?;
        let width = reader.read_u16()? as u32;
        let height = reader.read_u16()? as u32;
        let depth = reader.read_u8()?;
        let mipmap_count = reader.read_u8()?;
        let raster_type = reader.read_u8()?;
        let d3d9_flags = reader.read_u8()?;

        let filter_mode = FilterMode::from_u8((filter_flags & 0xFF) as u8);
        let u_addressing = AddressingMode::from_u8(((filter_flags >> 8) & 0x0F) as u8);
        let v_addressing = AddressingMode::from_u8(((filter_flags >> 12) & 0x0F) as u8);

        let raster_format = RasterFormat::from_flags(raster_format_raw);
        let palette_type = if (raster_format_raw & RasterFormat::FLAG_PAL8) != 0 {
            PaletteType::Pal8
        } else if (raster_format_raw & RasterFormat::FLAG_PAL4) != 0 {
            PaletteType::Pal4
        } else {
            PaletteType::None
        };

        let compression = match d3d_fmt {
            x if x == d3d_format::DXT1 => Compression::Dxt1,
            x if x == d3d_format::DXT2 || x == d3d_format::DXT3 => Compression::Dxt3,
            x if x == d3d_format::DXT4 || x == d3d_format::DXT5 => Compression::Dxt5,
            _ => Compression::None,
        };

        let has_alpha = (d3d9_flags & D3D9_FLAG_ALPHA) != 0
            || raster_format.has_alpha_channel()
            || !mask_name.is_empty();
        let auto_mipmaps = (d3d9_flags & D3D9_FLAG_AUTO_MIPMAP) != 0
            || (raster_format_raw & RasterFormat::FLAG_AUTO_MIPMAP) != 0;

        let palette_rgba = match palette_type {
            PaletteType::Pal8 => Some(reader.read_bytes(256 * 4)?.to_vec()),
            PaletteType::Pal4 => {
                let sz = if reader.remaining() >= 128 + 4 {
                    let peek64 = u32::from_le_bytes([
                        reader.clone().read_bytes(68)?[64],
                        reader.clone().read_bytes(68)?[65],
                        reader.clone().read_bytes(68)?[66],
                        reader.clone().read_bytes(68)?[67],
                    ]) as usize;
                    let expected_px = (width * height) as usize;
                    if peek64 == expected_px || peek64 == expected_px / 2 {
                        64
                    } else {
                        128
                    }
                } else {
                    64
                };
                Some(reader.read_bytes(sz)?.to_vec())
            }
            PaletteType::None => None,
        };

        let mut mipmaps = Vec::with_capacity(mipmap_count.max(1) as usize);
        let mut mw = width;
        let mut mh = height;
        let count = mipmap_count.max(1);
        for level in 0..count {
            if reader.remaining() < 4 {
                warnings.push(format!(
                    "Texture '{name}' has truncated mipmap chain at level {level} (declared {count})"
                ));
                break;
            }
            let mip_size = reader.read_u32()? as usize;
            let raw = if reader.remaining() < mip_size {
                warnings.push(format!(
                    "Texture '{name}' mip level {level} truncated: expected {mip_size} B, got {} B",
                    reader.remaining()
                ));
                reader.read_bytes(reader.remaining())?.to_vec()
            } else {
                reader.read_bytes(mip_size)?.to_vec()
            };

            let rgba = if compression != Compression::None {
                decompress_dxt(&raw, mw, mh, compression)?
            } else if let Some(ref pal) = palette_rgba {
                decode_palettized(&raw, pal, mw, mh, palette_type, has_alpha)?
            } else {
                decode_uncompressed_pc(&raw, mw, mh, raster_format, depth, d3d_fmt)?
            };

            mipmaps.push(MipLevel {
                width: mw,
                height: mh,
                rgba,
            });
            mw = (mw / 2).max(1);
            mh = (mh / 2).max(1);
        }

        Ok(Texture {
            name,
            mask_name,
            platform: Platform::D3D9,
            rw_version,
            raster_format,
            depth,
            compression,
            palette_type,
            has_alpha,
            filter_mode,
            u_addressing,
            v_addressing,
            auto_mipmaps,
            raster_type,
            d3d9_flags,
            d3d_format: d3d_fmt,
            sky_mipmap_val: None,
            raw_extensions: Vec::new(),
            mipmaps,
            header_debug: TextureHeaderDebug {
                platform_id,
                filter_flags,
                raster_format_raw,
                d3d_format_or_alpha: d3d_fmt,
                depth,
                mipmap_count,
                raster_type,
                compression_or_flags: d3d9_flags,
            },
        })
    }

    fn write_struct(&self, texture: &Texture, writer: &mut RwWriter) -> RwResult<()> {
        let width = texture.width() as u16;
        let height = texture.height() as u16;
        let mip_count = texture.mipmaps.len().clamp(1, 255) as u8;

        let mut raster_flags = texture.raster_format.to_bits();
        if mip_count > 1 {
            raster_flags |= RasterFormat::FLAG_MIPMAP;
        }
        if texture.auto_mipmaps {
            raster_flags |= RasterFormat::FLAG_AUTO_MIPMAP;
        }
        match texture.palette_type {
            PaletteType::Pal8 => raster_flags |= RasterFormat::FLAG_PAL8,
            PaletteType::Pal4 => raster_flags |= RasterFormat::FLAG_PAL4,
            PaletteType::None => {}
        }

        let depth = match (texture.compression, texture.palette_type) {
            (Compression::Dxt1, _) => 16,
            (Compression::Dxt3 | Compression::Dxt5, _) => 32,
            (_, PaletteType::Pal8) => 8,
            (_, PaletteType::Pal4) => 4,
            (Compression::None, PaletteType::None) => texture.raster_format.default_depth(),
        };

        let d3d_fmt = if let Some(fourcc) = texture.compression.to_d3d9_fourcc() {
            fourcc
        } else if texture.palette_type != PaletteType::None {
            d3d_format::from_raster(texture.raster_format, texture.has_alpha)
        } else {
            d3d_format::from_raster(texture.raster_format, texture.has_alpha)
        };

        let mut d3d9_flags = 0u8;
        if texture.has_alpha {
            d3d9_flags |= D3D9_FLAG_ALPHA;
        }
        if texture.auto_mipmaps {
            d3d9_flags |= D3D9_FLAG_AUTO_MIPMAP;
        }
        if texture.compression != Compression::None {
            d3d9_flags |= D3D9_FLAG_COMPRESSED;
        }

        let filter_flags: u32 = (texture.filter_mode as u32)
            | ((texture.u_addressing as u32) << 8)
            | ((texture.v_addressing as u32) << 12);

        writer.write_u32(Platform::D3D9.to_id());
        writer.write_u32(filter_flags);
        writer.write_fixed_cstr(&texture.name, 32);
        writer.write_fixed_cstr(&texture.mask_name, 32);
        writer.write_u32(raster_flags);
        writer.write_u32(d3d_fmt);
        writer.write_u16(width);
        writer.write_u16(height);
        writer.write_u8(depth);
        writer.write_u8(mip_count);
        writer.write_u8(texture.raster_type);
        writer.write_u8(d3d9_flags);

        if texture.compression != Compression::None {
            for mip in texture.mipmaps.iter().take(mip_count as usize) {
                let encoded = compress_dxt(&mip.rgba, mip.width, mip.height, texture.compression, true)?;
                writer.write_u32(encoded.len() as u32);
                writer.write_bytes(&encoded);
            }
        } else if texture.palette_type != PaletteType::None {
            let mip_inputs: Vec<(u32, u32, Vec<u8>)> = texture
                .mipmaps
                .iter()
                .take(mip_count as usize)
                .map(|m| (m.width, m.height, m.rgba.clone()))
                .collect();
            let (palette, indexed_mips) = quantize_mipmaps(&mip_inputs, texture.palette_type)?;
            writer.write_bytes(&palette);
            for idx in indexed_mips {
                writer.write_u32(idx.len() as u32);
                writer.write_bytes(&idx);
            }
        } else {
            for mip in texture.mipmaps.iter().take(mip_count as usize) {
                let encoded = encode_uncompressed_pc(&mip.rgba, texture.raster_format, depth)?;
                writer.write_u32(encoded.len() as u32);
                writer.write_bytes(&encoded);
            }
        }

        Ok(())
    }
}
