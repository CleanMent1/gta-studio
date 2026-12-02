use thiserror::Error;

/// Typed error algebra for RenderWare binary stream parsing, encoding, and codec operations.
#[derive(Debug, Error)]
pub enum RwError {
    #[error("Unexpected end of stream at offset 0x{offset:X} (needed {needed} bytes, remaining {remaining})")]
    UnexpectedEof {
        offset: usize,
        needed: usize,
        remaining: usize,
    },

    #[error("Invalid chunk header at offset 0x{offset:X}: expected 0x{expected:X}, got 0x{actual:X}")]
    UnexpectedChunk {
        offset: usize,
        expected: u32,
        actual: u32,
    },

    #[error("Unsupported RenderWare platform ID: {0}")]
    UnsupportedPlatform(u32),

    #[error("Unsupported raster format 0x{raster_format:04X} (depth={depth}, d3d_format=0x{d3d_format:08X})")]
    UnsupportedRasterFormat {
        raster_format: u32,
        depth: u8,
        d3d_format: u32,
    },

    #[error("Invalid texture dimensions: {width}x{height} ({reason})")]
    InvalidDimensions {
        width: u32,
        height: u32,
        reason: String,
    },

    #[error("Invalid texture name: {0}")]
    InvalidName(String),

    #[error("Codec error: {0}")]
    Codec(String),

    #[error("Image format error: {0}")]
    Image(String),

    #[error("DDS format error: {0}")]
    Dds(String),

    #[error("Invalid RenderWare format: {0}")]
    InvalidFormat(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type RwResult<T> = Result<T, RwError>;
