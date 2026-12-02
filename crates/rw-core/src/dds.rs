use crate::error::{RwError, RwResult};
use crate::raster::{d3d_format, Compression};

const DDS_MAGIC: &[u8; 4] = b"DDS ";
const DDS_HEADER_SIZE: u32 = 124;
const DDS_PIXELFORMAT_SIZE: u32 = 32;

const DDSD_CAPS: u32 = 0x1;
const DDSD_HEIGHT: u32 = 0x2;
const DDSD_WIDTH: u32 = 0x4;
const DDSD_PITCH: u32 = 0x8;
const DDSD_PIXELFORMAT: u32 = 0x1000;
const DDSD_MIPMAPCOUNT: u32 = 0x20000;
const DDSD_LINEARSIZE: u32 = 0x80000;

const DDPF_ALPHAPIXELS: u32 = 0x1;
const DDPF_FOURCC: u32 = 0x4;
const DDPF_RGB: u32 = 0x40;

const DDSCAPS_COMPLEX: u32 = 0x8;
const DDSCAPS_TEXTURE: u32 = 0x1000;
const DDSCAPS_MIPMAP: u32 = 0x400000;

/// Parsed DDS surface payload (either uncompressed RGBA8 or raw DXT blocks with mipmaps).
#[derive(Debug, Clone)]
pub struct DdsImage {
    pub width: u32,
    pub height: u32,
    pub compression: Compression,
    pub has_alpha: bool,
    /// One buffer per mipmap level (RGBA8 if `Compression::None`, raw BCn blocks if compressed).
    pub mipmaps: Vec<(u32, u32, Vec<u8>)>,
}

pub fn dxt_mip_size(width: u32, height: u32, compression: Compression) -> usize {
    let bw = width.div_ceil(4).max(1) as usize;
    let bh = height.div_ceil(4).max(1) as usize;
    let block_bytes = match compression {
        Compression::Dxt1 => 8,
        Compression::Dxt3 | Compression::Dxt5 => 16,
        Compression::None => 0,
    };
    bw * bh * block_bytes
}

/// Read a DirectDraw Surface (`.dds`) file supporting DXT1/3/5 and 32/24-bit uncompressed RGB(A).
pub fn read_dds(bytes: &[u8]) -> RwResult<DdsImage> {
    if bytes.len() < 128 || &bytes[0..4] != DDS_MAGIC {
        return Err(RwError::Dds("Invalid DDS magic header".into()));
    }
    let u32_at = |off: usize| -> u32 {
        u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    };

    let header_size = u32_at(4);
    if header_size != DDS_HEADER_SIZE {
        return Err(RwError::Dds(format!(
            "Invalid DDS header size: expected 124, got {header_size}"
        )));
    }

    let flags = u32_at(8);
    let height = u32_at(12);
    let width = u32_at(16);
    let mip_count = if (flags & DDSD_MIPMAPCOUNT) != 0 {
        u32_at(28).max(1)
    } else {
        1
    };

    if width == 0 || height == 0 {
        return Err(RwError::Dds("DDS has zero dimensions".into()));
    }

    let pf_flags = u32_at(80);
    let fourcc = u32_at(84);
    let rgb_bit_count = u32_at(88);
    let r_mask = u32_at(92);
    let g_mask = u32_at(96);
    let b_mask = u32_at(100);
    let a_mask = u32_at(104);

    let mut pos = 128usize;

    if (pf_flags & DDPF_FOURCC) != 0 {
        let compression = match fourcc {
            x if x == d3d_format::DXT1 => Compression::Dxt1,
            x if x == d3d_format::DXT2 || x == d3d_format::DXT3 => Compression::Dxt3,
            x if x == d3d_format::DXT4 || x == d3d_format::DXT5 => Compression::Dxt5,
            _ => {
                let tag = String::from_utf8_lossy(&fourcc.to_le_bytes()).into_owned();
                return Err(RwError::Dds(format!(
                    "Unsupported DDS FourCC format: '{tag}' (0x{fourcc:08X})"
                )));
            }
        };
        let has_alpha = !matches!(compression, Compression::Dxt1);
        let mut mipmaps = Vec::with_capacity(mip_count as usize);
        let mut mw = width;
        let mut mh = height;
        for _ in 0..mip_count {
            let sz = dxt_mip_size(mw, mh, compression);
            if pos + sz > bytes.len() {
                break;
            }
            mipmaps.push((mw, mh, bytes[pos..pos + sz].to_vec()));
            pos += sz;
            mw = (mw / 2).max(1);
            mh = (mh / 2).max(1);
        }
        if mipmaps.is_empty() {
            return Err(RwError::Dds("DDS compressed payload is truncated".into()));
        }
        return Ok(DdsImage {
            width,
            height,
            compression,
            has_alpha,
            mipmaps,
        });
    }

    if (pf_flags & DDPF_RGB) != 0 && (rgb_bit_count == 32 || rgb_bit_count == 24) {
        let bpp = (rgb_bit_count / 8) as usize;
        let has_alpha = (pf_flags & DDPF_ALPHAPIXELS) != 0 && a_mask != 0;
        let r_shift = r_mask.trailing_zeros();
        let g_shift = g_mask.trailing_zeros();
        let b_shift = b_mask.trailing_zeros();
        let a_shift = a_mask.trailing_zeros();

        let mut mipmaps = Vec::with_capacity(mip_count as usize);
        let mut mw = width;
        let mut mh = height;
        for _ in 0..mip_count {
            let raw_sz = (mw as usize) * (mh as usize) * bpp;
            if pos + raw_sz > bytes.len() {
                break;
            }
            let src = &bytes[pos..pos + raw_sz];
            let mut rgba = Vec::with_capacity((mw as usize) * (mh as usize) * 4);
            for chunk in src.chunks_exact(bpp) {
                let pixel = if bpp == 4 {
                    u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
                } else {
                    u32::from_le_bytes([chunk[0], chunk[1], chunk[2], 0])
                };
                let r = ((pixel & r_mask) >> r_shift) as u8;
                let g = ((pixel & g_mask) >> g_shift) as u8;
                let b = ((pixel & b_mask) >> b_shift) as u8;
                let a = if has_alpha {
                    ((pixel & a_mask) >> a_shift) as u8
                } else {
                    255
                };
                rgba.extend_from_slice(&[r, g, b, a]);
            }
            mipmaps.push((mw, mh, rgba));
            pos += raw_sz;
            mw = (mw / 2).max(1);
            mh = (mh / 2).max(1);
        }
        if mipmaps.is_empty() {
            return Err(RwError::Dds("DDS RGB payload is truncated".into()));
        }
        return Ok(DdsImage {
            width,
            height,
            compression: Compression::None,
            has_alpha,
            mipmaps,
        });
    }

    Err(RwError::Dds(format!(
        "Unsupported DDS pixel format (flags=0x{pf_flags:X}, bpp={rgb_bit_count})"
    )))
}

/// Write a `.dds` file (either compressed DXT1/3/5 with mipmaps or uncompressed A8R8G8B8 RGBA).
pub fn write_dds(
    width: u32,
    height: u32,
    compression: Compression,
    mipmaps: &[Vec<u8>],
) -> RwResult<Vec<u8>> {
    if mipmaps.is_empty() {
        return Err(RwError::Dds("Cannot write DDS with zero mipmaps".into()));
    }
    let mut out = Vec::with_capacity(128 + mipmaps.iter().map(|m| m.len()).sum::<usize>());
    out.extend_from_slice(DDS_MAGIC);

    let mip_count = mipmaps.len() as u32;
    let is_compressed = compression != Compression::None;

    let mut flags = DDSD_CAPS | DDSD_HEIGHT | DDSD_WIDTH | DDSD_PIXELFORMAT;
    if mip_count > 1 {
        flags |= DDSD_MIPMAPCOUNT;
    }
    if is_compressed {
        flags |= DDSD_LINEARSIZE;
    } else {
        flags |= DDSD_PITCH;
    }

    let pitch_or_linear = if is_compressed {
        dxt_mip_size(width, height, compression) as u32
    } else {
        width * 4
    };

    out.extend_from_slice(&DDS_HEADER_SIZE.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&pitch_or_linear.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // depth
    out.extend_from_slice(&mip_count.to_le_bytes());
    out.extend_from_slice(&[0u8; 44]); // reserved1[11]

    // DDS_PIXELFORMAT (32 bytes)
    out.extend_from_slice(&DDS_PIXELFORMAT_SIZE.to_le_bytes());
    if let Some(fourcc) = compression.to_d3d9_fourcc() {
        out.extend_from_slice(&DDPF_FOURCC.to_le_bytes());
        out.extend_from_slice(&fourcc.to_le_bytes());
        out.extend_from_slice(&[0u8; 20]);
    } else {
        out.extend_from_slice(&(DDPF_RGB | DDPF_ALPHAPIXELS).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&32u32.to_le_bytes());
        out.extend_from_slice(&0x00FF_0000u32.to_le_bytes()); // R (BGRA layout)
        out.extend_from_slice(&0x0000_FF00u32.to_le_bytes()); // G
        out.extend_from_slice(&0x0000_00FFu32.to_le_bytes()); // B
        out.extend_from_slice(&0xFF00_0000u32.to_le_bytes()); // A
    }

    let mut caps = DDSCAPS_TEXTURE;
    if mip_count > 1 {
        caps |= DDSCAPS_COMPLEX | DDSCAPS_MIPMAP;
    }
    out.extend_from_slice(&caps.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]); // caps2, caps3, caps4, reserved2

    if is_compressed {
        for mip in mipmaps {
            out.extend_from_slice(mip);
        }
    } else {
        // Convert RGBA8 -> BGRA8 for standard A8R8G8B8 DDS compatibility
        for mip in mipmaps {
            for px in mip.chunks_exact(4) {
                out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
        }
    }

    Ok(out)
}
