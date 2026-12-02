use serde::{Deserialize, Serialize};

/// RenderWare platform identifiers.
/// v1 supports PC Direct3D8 (8) and Direct3D9 (9); PS2/Xbox/Mobile/GC/PSP are modeled cleanly for v2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Platform {
    D3D8,
    D3D9,
    // Reserved for v2 expansion
    Ps2,
    Xbox,
    Unknown(u32),
}

impl Platform {
    pub fn from_id(id: u32) -> Self {
        match id {
            8 => Self::D3D8,
            9 => Self::D3D9,
            0x0032_5350 => Self::Ps2, // "PS2\0"
            5 => Self::Xbox,
            other => Self::Unknown(other),
        }
    }

    pub fn to_id(self) -> u32 {
        match self {
            Self::D3D8 => 8,
            Self::D3D9 => 9,
            Self::Ps2 => 0x0032_5350,
            Self::Xbox => 5,
            Self::Unknown(id) => id,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::D3D8 => "Direct3D 8 (PC)",
            Self::D3D9 => "Direct3D 9 (PC)",
            Self::Ps2 => "PlayStation 2",
            Self::Xbox => "Xbox",
            Self::Unknown(_) => "Unknown",
        }
    }
}

/// RenderWare raster pixel format bits (mask `0x0F00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RasterFormat {
    Default,
    C1555,
    C565,
    C4444,
    Lum8,
    C8888,
    C888,
    D16,
    D24,
    D32,
    C555,
}

impl RasterFormat {
    pub const FORMAT_MASK: u32 = 0x0F00;
    pub const FLAG_AUTO_MIPMAP: u32 = 0x1000;
    pub const FLAG_PAL8: u32 = 0x2000;
    pub const FLAG_PAL4: u32 = 0x4000;
    pub const FLAG_MIPMAP: u32 = 0x8000;

    pub fn from_flags(flags: u32) -> Self {
        match flags & Self::FORMAT_MASK {
            0x0100 => Self::C1555,
            0x0200 => Self::C565,
            0x0300 => Self::C4444,
            0x0400 => Self::Lum8,
            0x0500 => Self::C8888,
            0x0600 => Self::C888,
            0x0700 => Self::D16,
            0x0800 => Self::D24,
            0x0900 => Self::D32,
            0x0A00 => Self::C555,
            _ => Self::Default,
        }
    }

    pub fn to_bits(self) -> u32 {
        match self {
            Self::Default => 0x0000,
            Self::C1555 => 0x0100,
            Self::C565 => 0x0200,
            Self::C4444 => 0x0300,
            Self::Lum8 => 0x0400,
            Self::C8888 => 0x0500,
            Self::C888 => 0x0600,
            Self::D16 => 0x0700,
            Self::D24 => 0x0800,
            Self::D32 => 0x0900,
            Self::C555 => 0x0A00,
        }
    }

    pub fn default_depth(self) -> u8 {
        match self {
            Self::C8888 | Self::C888 | Self::D32 => 32,
            Self::D24 => 24,
            Self::C1555 | Self::C565 | Self::C4444 | Self::C555 | Self::D16 => 16,
            Self::Lum8 => 8,
            Self::Default => 32,
        }
    }

    pub fn has_alpha_channel(self) -> bool {
        matches!(self, Self::C8888 | Self::C1555 | Self::C4444)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "DEFAULT",
            Self::C1555 => "A1R5G5B5 (1555)",
            Self::C565 => "R5G6B5 (565)",
            Self::C4444 => "A4R4G4B4 (4444)",
            Self::Lum8 => "LUM8 (8-bit Grayscale)",
            Self::C8888 => "A8R8G8B8 (8888)",
            Self::C888 => "X8R8G8B8 (888)",
            Self::D16 => "D16",
            Self::D24 => "D24",
            Self::D32 => "D32",
            Self::C555 => "X1R5G5B5 (555)",
        }
    }
}

/// Texture compression mode (S3TC / DXTn).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Compression {
    None,
    Dxt1,
    Dxt3,
    Dxt5,
}

impl Compression {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Dxt1 => "DXT1",
            Self::Dxt3 => "DXT3",
            Self::Dxt5 => "DXT5",
        }
    }

    pub fn to_d3d9_fourcc(self) -> Option<u32> {
        match self {
            Self::None => None,
            Self::Dxt1 => Some(d3d_format::DXT1),
            Self::Dxt3 => Some(d3d_format::DXT3),
            Self::Dxt5 => Some(d3d_format::DXT5),
        }
    }

    pub fn to_d3d8_byte(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Dxt1 => 1,
            Self::Dxt3 => 3,
            Self::Dxt5 => 5,
        }
    }

    pub fn from_d3d8_byte(b: u8) -> Self {
        match b {
            1 => Self::Dxt1,
            2 | 3 => Self::Dxt3,
            4 | 5 => Self::Dxt5,
            _ => Self::None,
        }
    }
}

/// Palette mode (legacy indexed textures, quantized via libimagequant).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaletteType {
    None,
    Pal4,
    Pal8,
}

impl PaletteType {
    pub fn max_colors(self) -> usize {
        match self {
            Self::None => 0,
            Self::Pal4 => 16,
            Self::Pal8 => 256,
        }
    }
}

/// RenderWare texture filtering mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterMode {
    None = 0,
    Nearest = 1,
    Linear = 2,
    MipNearest = 3,
    MipLinear = 4,
    LinearMipNearest = 5,
    LinearMipLinear = 6,
}

impl FilterMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::None,
            1 => Self::Nearest,
            2 => Self::Linear,
            3 => Self::MipNearest,
            4 => Self::MipLinear,
            5 => Self::LinearMipNearest,
            6 => Self::LinearMipLinear,
            _ => Self::Linear,
        }
    }
}

/// RenderWare UV texture addressing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AddressingMode {
    None = 0,
    Wrap = 1,
    Mirror = 2,
    Clamp = 3,
    Border = 4,
}

impl AddressingMode {
    pub fn from_u8(v: u8) -> Self {
        match v & 0x0F {
            0 => Self::None,
            1 => Self::Wrap,
            2 => Self::Mirror,
            3 => Self::Clamp,
            4 => Self::Border,
            _ => Self::Wrap,
        }
    }
}

/// Direct3D 9 `D3DFORMAT` constants observed in GTA SA TXDs.
pub mod d3d_format {
    pub const UNKNOWN: u32 = 0;
    pub const R8G8B8: u32 = 20;
    pub const A8R8G8B8: u32 = 21;
    pub const X8R8G8B8: u32 = 22;
    pub const R5G6B5: u32 = 23;
    pub const X1R5G5B5: u32 = 24;
    pub const A1R5G5B5: u32 = 25;
    pub const A4R4G4B4: u32 = 26;
    pub const A8: u32 = 28;
    pub const P8: u32 = 41;
    pub const L8: u32 = 50;
    pub const V8U8: u32 = 60;
    pub const DXT1: u32 = u32::from_le_bytes(*b"DXT1");
    pub const DXT2: u32 = u32::from_le_bytes(*b"DXT2");
    pub const DXT3: u32 = u32::from_le_bytes(*b"DXT3");
    pub const DXT4: u32 = u32::from_le_bytes(*b"DXT4");
    pub const DXT5: u32 = u32::from_le_bytes(*b"DXT5");

    pub fn from_raster(fmt: super::RasterFormat, has_alpha: bool) -> u32 {
        match fmt {
            super::RasterFormat::C8888 => A8R8G8B8,
            super::RasterFormat::C888 => X8R8G8B8,
            super::RasterFormat::C565 => R5G6B5,
            super::RasterFormat::C1555 => A1R5G5B5,
            super::RasterFormat::C555 => X1R5G5B5,
            super::RasterFormat::C4444 => A4R4G4B4,
            super::RasterFormat::Lum8 => L8,
            _ => {
                if has_alpha {
                    A8R8G8B8
                } else {
                    X8R8G8B8
                }
            }
        }
    }
}
