pub mod d3d8;
pub mod d3d9;

use crate::error::{RwError, RwResult};
use crate::raster::Platform;
use crate::stream::{RwReader, RwWriter};
use crate::txd::Texture;
use crate::version::RwVersion;

/// Pluggable RenderWare Native Texture platform codec boundary.
/// v1 implements Direct3D 8 (GTA III / VC) and Direct3D 9 (GTA SA);
/// v2 plugs PlayStation 2 (GS GIF unswizzle) and other consoles here cleanly.
pub trait NativeTexturePlatform {
    fn platform(&self) -> Platform;
    fn read_struct(
        &self,
        reader: &mut RwReader<'_>,
        rw_version: RwVersion,
        warnings: &mut Vec<String>,
    ) -> RwResult<Texture>;
    fn write_struct(&self, texture: &Texture, writer: &mut RwWriter) -> RwResult<()>;
}

pub fn platform_codec(platform: Platform) -> RwResult<Box<dyn NativeTexturePlatform>> {
    match platform {
        Platform::D3D8 => Ok(Box::new(d3d8::D3D8Platform)),
        Platform::D3D9 => Ok(Box::new(d3d9::D3D9Platform)),
        other => Err(RwError::UnsupportedPlatform(other.to_id())),
    }
}
