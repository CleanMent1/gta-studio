use crate::error::{RwError, RwResult};
use crate::version::RwVersion;

/// Standard RenderWare & Rockstar GTA section (chunk) type IDs.
pub mod chunk_id {
    pub const STRUCT: u32 = 0x0001;
    pub const STRING: u32 = 0x0002;
    pub const EXTENSION: u32 = 0x0003;
    pub const TEXTURE: u32 = 0x0006;
    pub const MATERIAL: u32 = 0x0007;
    pub const MATERIAL_LIST: u32 = 0x0008;
    pub const FRAME_LIST: u32 = 0x000E;
    pub const GEOMETRY: u32 = 0x000F;
    pub const CLUMP: u32 = 0x0010;
    pub const ATOMIC: u32 = 0x0014;
    pub const TEXTURE_NATIVE: u32 = 0x0015;
    pub const TEX_DICTIONARY: u32 = 0x0016;
    pub const GEOMETRY_LIST: u32 = 0x001A;
    pub const SKY_MIPMAP_VAL: u32 = 0x0110;
    pub const SKIN_PLG: u32 = 0x0116;
    pub const HANIM_PLG: u32 = 0x011E;
    pub const BIN_MESH_PLG: u32 = 0x050E;

    // Rockstar GTA custom plugin chunk IDs
    pub const GTA_2DFX: u32 = 0x0253_F2F8;
    pub const GTA_EXTRA_VERT_COL: u32 = 0x0253_F2F9;
    pub const GTA_COLLISION_MODEL: u32 = 0x0253_F2FA;
    pub const GTA_FRAME_NAME: u32 = 0x0253_F2FE;
}

/// 12-byte RenderWare binary stream chunk header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkHeader {
    pub chunk_type: u32,
    pub chunk_size: u32,
    pub rw_version_raw: u32,
}

impl ChunkHeader {
    pub const SIZE: usize = 12;

    pub fn rw_version(self) -> RwVersion {
        RwVersion::from_raw(self.rw_version_raw)
    }
}

/// Safe zero-copy binary stream reader over a byte slice.
#[derive(Debug, Clone)]
pub struct RwReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> RwReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn set_pos(&mut self, pos: usize) -> RwResult<()> {
        if pos > self.data.len() {
            return Err(RwError::UnexpectedEof {
                offset: self.pos,
                needed: pos - self.pos,
                remaining: self.remaining(),
            });
        }
        self.pos = pos;
        Ok(())
    }

    pub fn skip(&mut self, n: usize) -> RwResult<()> {
        let next = self.pos.saturating_add(n);
        self.set_pos(next)
    }

    pub fn read_bytes(&mut self, n: usize) -> RwResult<&'a [u8]> {
        if self.remaining() < n {
            return Err(RwError::UnexpectedEof {
                offset: self.pos,
                needed: n,
                remaining: self.remaining(),
            });
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> RwResult<u8> {
        Ok(self.read_bytes(1)?[0])
    }

    pub fn read_u16(&mut self) -> RwResult<u16> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u32(&mut self) -> RwResult<u32> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_i32(&mut self) -> RwResult<i32> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_f32(&mut self) -> RwResult<f32> {
        let b = self.read_bytes(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_fixed_cstr(&mut self, len: usize) -> RwResult<String> {
        let bytes = self.read_bytes(len)?;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
    }

    pub fn read_chunk_header(&mut self) -> RwResult<ChunkHeader> {
        let chunk_type = self.read_u32()?;
        let chunk_size = self.read_u32()?;
        let rw_version_raw = self.read_u32()?;
        Ok(ChunkHeader {
            chunk_type,
            chunk_size,
            rw_version_raw,
        })
    }

    pub fn expect_chunk(&mut self, expected: u32) -> RwResult<ChunkHeader> {
        let offset = self.pos;
        let hdr = self.read_chunk_header()?;
        if hdr.chunk_type != expected {
            return Err(RwError::UnexpectedChunk {
                offset,
                expected,
                actual: hdr.chunk_type,
            });
        }
        Ok(hdr)
    }

    /// Read a sub-slice bounded by `chunk_size`, clamping cleanly in tolerant mode
    /// ("Deserialize without blocklengths" from Magic.TXD).
    pub fn read_chunk_slice(&mut self, size: u32, tolerant: bool) -> RwResult<&'a [u8]> {
        let needed = size as usize;
        if self.remaining() < needed {
            if tolerant {
                let avail = self.remaining();
                return self.read_bytes(avail);
            }
            return Err(RwError::UnexpectedEof {
                offset: self.pos,
                needed,
                remaining: self.remaining(),
            });
        }
        self.read_bytes(needed)
    }
}

/// Binary stream writer that automatically computes RenderWare chunk sizes.
#[derive(Debug, Default)]
pub struct RwWriter {
    buf: Vec<u8>,
}

impl RwWriter {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn write_fixed_cstr(&mut self, s: &str, len: usize) {
        let mut fixed = vec![0u8; len];
        let src = s.as_bytes();
        let copy_len = src.len().min(len.saturating_sub(1));
        fixed[..copy_len].copy_from_slice(&src[..copy_len]);
        self.buf.extend_from_slice(&fixed);
    }

    /// Write a RenderWare chunk, automatically backpatching the chunk payload size.
    pub fn write_chunk<F>(&mut self, chunk_type: u32, rw_version_raw: u32, body: F) -> RwResult<()>
    where
        F: FnOnce(&mut Self) -> RwResult<()>,
    {
        self.write_u32(chunk_type);
        let size_pos = self.buf.len();
        self.write_u32(0); // placeholder
        self.write_u32(rw_version_raw);
        let start = self.buf.len();
        body(self)?;
        let size = (self.buf.len() - start) as u32;
        self.buf[size_pos..size_pos + 4].copy_from_slice(&size.to_le_bytes());
        Ok(())
    }
}
