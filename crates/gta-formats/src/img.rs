use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const SECTOR_SIZE: u64 = 2048;
const DIR_ENTRY_SIZE: usize = 32;
const VER2_MAGIC: &[u8; 4] = b"VER2";

#[derive(Debug, Error)]
pub enum ImgError {
    #[error("Invalid IMG archive: {0}")]
    InvalidArchive(String),
    #[error("Entry index {0} out of range")]
    IndexOutOfRange(usize),
    #[error("Entry '{0}' not found in IMG archive")]
    EntryNotFound(String),
    #[error("Invalid entry name '{0}' (must be 1..=23 printable ASCII bytes)")]
    InvalidEntryName(String),
    #[error("Entry data exceeds maximum IMG v2 entry size (128 MB)")]
    EntryTooLarge,
    #[error("Paired .dir file not found for IMG v1 archive: {0}")]
    MissingDirFile(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type ImgResult<T> = Result<T, ImgError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImgVersion {
    /// GTA III / Vice City (`.dir` + `.img` pair).
    V1,
    /// GTA San Andreas (single `.img` with `VER2` header).
    V2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgEntry {
    pub index: usize,
    pub name: String,
    pub offset_sectors: u32,
    pub size_sectors: u32,
    pub offset_bytes: u64,
    pub size_bytes: u64,
    pub ext: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgOverlap {
    pub first_index: usize,
    pub first_name: String,
    pub second_index: usize,
    pub second_name: String,
    pub overlap_sectors: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImgIntegrityReport {
    pub version: ImgVersion,
    pub entry_count: usize,
    pub file_size_bytes: u64,
    pub total_sectors: u64,
    pub used_sectors: u64,
    pub unused_sectors: u64,
    pub wasted_bytes: u64,
    pub fragmentation_percent: f64,
    pub overlaps: Vec<ImgOverlap>,
    pub out_of_bounds: Vec<(usize, String)>,
    pub invalid_names: Vec<(usize, String)>,
    pub duplicate_names: Vec<String>,
    pub is_healthy: bool,
}

#[derive(Debug, Clone)]
pub struct ImgArchive {
    pub img_path: PathBuf,
    pub dir_path: Option<PathBuf>,
    pub version: ImgVersion,
    pub entries: Vec<ImgEntry>,
    pub file_size: u64,
}

fn sectors_for_bytes(len: u64) -> u32 {
    len.div_ceil(SECTOR_SIZE) as u32
}

fn validate_entry_name(name: &str) -> ImgResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 23 {
        return Err(ImgError::InvalidEntryName(name.to_string()));
    }
    if !trimmed.bytes().all(|b| (0x20..=0x7E).contains(&b) && b != b'/' && b != b'\\') {
        return Err(ImgError::InvalidEntryName(name.to_string()));
    }
    Ok(trimmed.to_string())
}

fn parse_entry_record(index: usize, rec: &[u8], version: ImgVersion) -> ImgEntry {
    let offset_sectors = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
    let size_sectors = match version {
        ImgVersion::V1 => u32::from_le_bytes([rec[4], rec[5], rec[6], rec[7]]),
        ImgVersion::V2 => {
            let streaming = u16::from_le_bytes([rec[4], rec[5]]) as u32;
            let archive = u16::from_le_bytes([rec[6], rec[7]]) as u32;
            if archive != 0 { archive } else { streaming }
        }
    };
    let name_bytes = &rec[8..32];
    let nul = name_bytes.iter().position(|&b| b == 0).unwrap_or(24);
    let name = String::from_utf8_lossy(&name_bytes[..nul]).into_owned();
    let ext = Path::new(&name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    ImgEntry {
        index,
        name,
        offset_sectors,
        size_sectors,
        offset_bytes: (offset_sectors as u64) * SECTOR_SIZE,
        size_bytes: (size_sectors as u64) * SECTOR_SIZE,
        ext,
    }
}

fn encode_entry_record(entry: &ImgEntry, version: ImgVersion) -> [u8; DIR_ENTRY_SIZE] {
    let mut rec = [0u8; DIR_ENTRY_SIZE];
    rec[0..4].copy_from_slice(&entry.offset_sectors.to_le_bytes());
    match version {
        ImgVersion::V1 => {
            rec[4..8].copy_from_slice(&entry.size_sectors.to_le_bytes());
        }
        ImgVersion::V2 => {
            let sz = entry.size_sectors.min(u16::MAX as u32) as u16;
            rec[4..6].copy_from_slice(&sz.to_le_bytes());
            rec[6..8].copy_from_slice(&0u16.to_le_bytes());
        }
    }
    let nb = entry.name.as_bytes();
    let copy_len = nb.len().min(23);
    rec[8..8 + copy_len].copy_from_slice(&nb[..copy_len]);
    rec
}

fn resolve_v1_pair(path: &Path) -> (PathBuf, PathBuf) {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "dir" {
        (path.with_extension("img"), path.to_path_buf())
    } else {
        (path.to_path_buf(), path.with_extension("dir"))
    }
}

impl ImgArchive {
    /// Open an existing GTA IMG v1 (`.dir` + `.img`) or IMG v2 (`VER2`) archive without loading data sectors into RAM.
    pub fn open(path: &Path) -> ImgResult<Self> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        if ext == "dir" {
            let (img_path, dir_path) = resolve_v1_pair(path);
            return Self::open_v1(&img_path, &dir_path);
        }

        let mut file = File::open(path)?;
        let file_size = file.metadata()?.len();
        let mut magic = [0u8; 4];
        if file_size >= 8 {
            file.read_exact(&mut magic)?;
        }

        if &magic == VER2_MAGIC {
            let mut count_buf = [0u8; 4];
            file.read_exact(&mut count_buf)?;
            let count = u32::from_le_bytes(count_buf) as usize;
            let dir_bytes_len = count
                .checked_mul(DIR_ENTRY_SIZE)
                .ok_or_else(|| ImgError::InvalidArchive("Directory entry count overflow".into()))?;
            if (8 + dir_bytes_len as u64) > file_size {
                return Err(ImgError::InvalidArchive(format!(
                    "VER2 directory ({count} entries) exceeds file size ({file_size} bytes)"
                )));
            }
            let mut dir_buf = vec![0u8; dir_bytes_len];
            file.read_exact(&mut dir_buf)?;
            let entries = dir_buf
                .chunks_exact(DIR_ENTRY_SIZE)
                .enumerate()
                .map(|(i, rec)| parse_entry_record(i, rec, ImgVersion::V2))
                .collect();
            Ok(Self {
                img_path: path.to_path_buf(),
                dir_path: None,
                version: ImgVersion::V2,
                entries,
                file_size,
            })
        } else {
            let (img_path, dir_path) = resolve_v1_pair(path);
            if !dir_path.exists() {
                return Err(ImgError::MissingDirFile(dir_path.display().to_string()));
            }
            Self::open_v1(&img_path, &dir_path)
        }
    }

    fn open_v1(img_path: &Path, dir_path: &Path) -> ImgResult<Self> {
        if !img_path.exists() {
            return Err(ImgError::InvalidArchive(format!(
                "IMG file not found: {}",
                img_path.display()
            )));
        }
        let dir_buf = std::fs::read(dir_path)?;
        let file_size = std::fs::metadata(img_path)?.len();
        let entries = dir_buf
            .chunks_exact(DIR_ENTRY_SIZE)
            .enumerate()
            .map(|(i, rec)| parse_entry_record(i, rec, ImgVersion::V1))
            .collect();
        Ok(Self {
            img_path: img_path.to_path_buf(),
            dir_path: Some(dir_path.to_path_buf()),
            version: ImgVersion::V1,
            entries,
            file_size,
        })
    }

    /// Create a new empty IMG v1 or v2 archive on disk.
    pub fn create_new(path: &Path, version: ImgVersion) -> ImgResult<Self> {
        match version {
            ImgVersion::V2 => {
                let mut f = File::create(path)?;
                let mut header = vec![0u8; SECTOR_SIZE as usize];
                header[0..4].copy_from_slice(VER2_MAGIC);
                header[4..8].copy_from_slice(&0u32.to_le_bytes());
                f.write_all(&header)?;
                Ok(Self {
                    img_path: path.to_path_buf(),
                    dir_path: None,
                    version: ImgVersion::V2,
                    entries: Vec::new(),
                    file_size: SECTOR_SIZE,
                })
            }
            ImgVersion::V1 => {
                let (img_path, dir_path) = resolve_v1_pair(path);
                File::create(&img_path)?;
                File::create(&dir_path)?;
                Ok(Self {
                    img_path,
                    dir_path: Some(dir_path),
                    version: ImgVersion::V1,
                    entries: Vec::new(),
                    file_size: 0,
                })
            }
        }
    }

    /// Find entry index by case-insensitive name.
    pub fn find_by_name(&self, name: &str) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(name))
    }

    /// Read raw sector-aligned bytes of an entry from disk.
    pub fn read_entry_bytes(&self, index: usize) -> ImgResult<Vec<u8>> {
        let entry = self
            .entries
            .get(index)
            .ok_or(ImgError::IndexOutOfRange(index))?;
        let mut f = File::open(&self.img_path)?;
        let len = f.metadata()?.len();
        if entry.offset_bytes >= len {
            return Err(ImgError::InvalidArchive(format!(
                "Entry '{}' offset 0x{:X} is beyond EOF (0x{:X})",
                entry.name, entry.offset_bytes, len
            )));
        }
        let avail = (len - entry.offset_bytes).min(entry.size_bytes) as usize;
        f.seek(SeekFrom::Start(entry.offset_bytes))?;
        let mut buf = vec![0u8; avail];
        f.read_exact(&mut buf)?;
        Ok(buf)
    }

    fn header_sectors(&self) -> u32 {
        match self.version {
            ImgVersion::V1 => 0,
            ImgVersion::V2 => sectors_for_bytes(8 + (self.entries.len() as u64) * (DIR_ENTRY_SIZE as u64)).max(1),
        }
    }

    fn reindex(&mut self) {
        for (i, e) in self.entries.iter_mut().enumerate() {
            e.index = i;
            e.offset_bytes = (e.offset_sectors as u64) * SECTOR_SIZE;
            e.size_bytes = (e.size_sectors as u64) * SECTOR_SIZE;
            e.ext = Path::new(&e.name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
        }
    }

    fn write_directory(&mut self, img_file: &mut File) -> ImgResult<()> {
        self.reindex();
        match self.version {
            ImgVersion::V1 => {
                let dir_path = self
                    .dir_path
                    .as_ref()
                    .ok_or_else(|| ImgError::InvalidArchive("Missing v1 dir_path".into()))?;
                let mut buf = Vec::with_capacity(self.entries.len() * DIR_ENTRY_SIZE);
                for e in &self.entries {
                    buf.extend_from_slice(&encode_entry_record(e, ImgVersion::V1));
                }
                std::fs::write(dir_path, buf)?;
            }
            ImgVersion::V2 => {
                let dir_sectors = self.header_sectors();
                let dir_padded_len = (dir_sectors as usize) * (SECTOR_SIZE as usize);
                let mut buf = vec![0u8; dir_padded_len];
                buf[0..4].copy_from_slice(VER2_MAGIC);
                buf[4..8].copy_from_slice(&(self.entries.len() as u32).to_le_bytes());
                for (i, e) in self.entries.iter().enumerate() {
                    let off = 8 + i * DIR_ENTRY_SIZE;
                    buf[off..off + DIR_ENTRY_SIZE]
                        .copy_from_slice(&encode_entry_record(e, ImgVersion::V2));
                }
                img_file.seek(SeekFrom::Start(0))?;
                img_file.write_all(&buf)?;
            }
        }
        img_file.flush()?;
        self.file_size = img_file.metadata()?.len();
        Ok(())
    }

    fn append_padded(img_file: &mut File, data: &[u8]) -> ImgResult<(u32, u32)> {
        let end = img_file.seek(SeekFrom::End(0))?;
        let aligned_end = end.div_ceil(SECTOR_SIZE) * SECTOR_SIZE;
        if aligned_end > end {
            let pad = vec![0u8; (aligned_end - end) as usize];
            img_file.write_all(&pad)?;
        }
        let offset_sectors = (aligned_end / SECTOR_SIZE) as u32;
        let size_sectors = sectors_for_bytes(data.len() as u64).max(1);
        let padded_len = (size_sectors as usize) * (SECTOR_SIZE as usize);
        img_file.write_all(data)?;
        if padded_len > data.len() {
            let pad = vec![0u8; padded_len - data.len()];
            img_file.write_all(&pad)?;
        }
        Ok((offset_sectors, size_sectors))
    }

    /// Replace an existing entry's bytes safely (overwrites in-place if it fits, otherwise appends at EOF).
    pub fn replace_entry(&mut self, index: usize, new_data: &[u8]) -> ImgResult<()> {
        if index >= self.entries.len() {
            return Err(ImgError::IndexOutOfRange(index));
        }
        let new_sectors = sectors_for_bytes(new_data.len() as u64).max(1);
        if self.version == ImgVersion::V2 && new_sectors > u16::MAX as u32 {
            return Err(ImgError::EntryTooLarge);
        }

        let mut f = OpenOptions::new().read(true).write(true).open(&self.img_path)?;
        let old_offset = self.entries[index].offset_sectors;
        let old_sectors = self.entries[index].size_sectors;

        if new_sectors <= old_sectors && old_offset >= self.header_sectors() {
            // Fits inside the existing allocation — overwrite in-place
            f.seek(SeekFrom::Start((old_offset as u64) * SECTOR_SIZE))?;
            f.write_all(new_data)?;
            let padded = (new_sectors as usize) * (SECTOR_SIZE as usize);
            if padded > new_data.len() {
                f.write_all(&vec![0u8; padded - new_data.len()])?;
            }
            self.entries[index].size_sectors = new_sectors;
        } else {
            // Larger than previous allocation — append at EOF safely
            let (offset_sectors, size_sectors) = Self::append_padded(&mut f, new_data)?;
            self.entries[index].offset_sectors = offset_sectors;
            self.entries[index].size_sectors = size_sectors;
        }

        self.write_directory(&mut f)
    }

    /// Add a new entry to the archive (automatically relocates colliding first blocks in VER2 if directory grows!).
    pub fn add_entry(&mut self, name: &str, data: &[u8]) -> ImgResult<usize> {
        let clean_name = validate_entry_name(name)?;
        let size_sectors = sectors_for_bytes(data.len() as u64).max(1);
        if self.version == ImgVersion::V2 && size_sectors > u16::MAX as u32 {
            return Err(ImgError::EntryTooLarge);
        }

        let mut f = OpenOptions::new().read(true).write(true).open(&self.img_path)?;

        // In VER2, check if growing the directory table by 1 entry would overwrite any low-sector data block.
        if self.version == ImgVersion::V2 {
            let new_dir_sectors =
                sectors_for_bytes(8 + ((self.entries.len() + 1) as u64) * (DIR_ENTRY_SIZE as u64))
                    .max(1);
            let colliding: Vec<usize> = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.offset_sectors < new_dir_sectors)
                .map(|(i, _)| i)
                .collect();
            for idx in colliding {
                let off = self.entries[idx].offset_bytes;
                let sz = self.entries[idx].size_bytes as usize;
                f.seek(SeekFrom::Start(off))?;
                let mut moved = vec![0u8; sz];
                f.read_exact(&mut moved)?;
                let (new_off, new_sz) = Self::append_padded(&mut f, &moved)?;
                self.entries[idx].offset_sectors = new_off;
                self.entries[idx].size_sectors = new_sz;
            }
        }

        let (offset_sectors, actual_sectors) = Self::append_padded(&mut f, data)?;
        let idx = self.entries.len();
        self.entries.push(ImgEntry {
            index: idx,
            name: clean_name,
            offset_sectors,
            size_sectors: actual_sectors,
            offset_bytes: (offset_sectors as u64) * SECTOR_SIZE,
            size_bytes: (actual_sectors as u64) * SECTOR_SIZE,
            ext: String::new(),
        });

        self.write_directory(&mut f)?;
        Ok(idx)
    }

    /// Rename an entry in the directory table.
    pub fn rename_entry(&mut self, index: usize, new_name: &str) -> ImgResult<()> {
        if index >= self.entries.len() {
            return Err(ImgError::IndexOutOfRange(index));
        }
        let clean = validate_entry_name(new_name)?;
        self.entries[index].name = clean;
        let mut f = OpenOptions::new().read(true).write(true).open(&self.img_path)?;
        self.write_directory(&mut f)
    }

    /// Remove an entry from the directory table (data slack reclaimed on `rebuild`).
    pub fn remove_entry(&mut self, index: usize) -> ImgResult<()> {
        if index >= self.entries.len() {
            return Err(ImgError::IndexOutOfRange(index));
        }
        self.entries.remove(index);
        let mut f = OpenOptions::new().read(true).write(true).open(&self.img_path)?;
        self.write_directory(&mut f)
    }

    /// Extract a single entry to a destination file path.
    pub fn extract_entry(&self, index: usize, dest: &Path) -> ImgResult<()> {
        let bytes = self.read_entry_bytes(index)?;
        std::fs::write(dest, bytes)?;
        Ok(())
    }

    /// Inspect sector layout for fragmentation, overlaps, out-of-bounds slices, invalid names, and duplicates (GArchVw-style).
    pub fn check_integrity(&self) -> ImgResult<ImgIntegrityReport> {
        let file_size_bytes = std::fs::metadata(&self.img_path)?.len();
        let total_sectors = file_size_bytes.div_ceil(SECTOR_SIZE);
        let header_sectors = self.header_sectors() as u64;

        let mut overlaps = Vec::new();
        let mut out_of_bounds = Vec::new();
        let mut invalid_names = Vec::new();
        let mut duplicate_names = Vec::new();

        let mut seen_names: HashMap<String, usize> = HashMap::new();
        let mut dup_set: HashSet<String> = HashSet::new();
        let mut valid_spans: Vec<(u64, u64, usize, &str)> = Vec::new();

        for e in &self.entries {
            if validate_entry_name(&e.name).is_err() {
                invalid_names.push((e.index, e.name.clone()));
            }
            let lower = e.name.to_ascii_lowercase();
            if seen_names.insert(lower.clone(), e.index).is_some() && dup_set.insert(lower) {
                duplicate_names.push(e.name.clone());
            }

            let start = e.offset_sectors as u64;
            let end = start + (e.size_sectors as u64);
            if start < header_sectors || (end * SECTOR_SIZE) > file_size_bytes {
                out_of_bounds.push((e.index, e.name.clone()));
            } else {
                valid_spans.push((start, end, e.index, &e.name));
            }
        }

        valid_spans.sort_by_key(|s| (s.0, s.1));
        let mut used_sectors = header_sectors;
        let mut prev_end = header_sectors;
        let mut prev_info: Option<(usize, &str, u64)> = None;

        for (start, end, idx, name) in valid_spans {
            if let Some((p_idx, p_name, p_end)) = prev_info {
                if start < p_end {
                    let ov = (p_end.min(end) - start) as u32;
                    overlaps.push(ImgOverlap {
                        first_index: p_idx,
                        first_name: p_name.to_string(),
                        second_index: idx,
                        second_name: name.to_string(),
                        overlap_sectors: ov,
                    });
                }
            }
            if end > prev_end {
                used_sectors += end - start.max(prev_end);
                prev_end = end;
                prev_info = Some((idx, name, end));
            }
        }

        let unused_sectors = total_sectors.saturating_sub(used_sectors);
        let wasted_bytes = unused_sectors * SECTOR_SIZE;
        let fragmentation_percent = if total_sectors > 0 {
            (unused_sectors as f64 / total_sectors as f64) * 100.0
        } else {
            0.0
        };

        let is_healthy = overlaps.is_empty()
            && out_of_bounds.is_empty()
            && invalid_names.is_empty()
            && duplicate_names.is_empty();

        Ok(ImgIntegrityReport {
            version: self.version,
            entry_count: self.entries.len(),
            file_size_bytes,
            total_sectors,
            used_sectors,
            unused_sectors,
            wasted_bytes,
            fragmentation_percent,
            overlaps,
            out_of_bounds,
            invalid_names,
            duplicate_names,
            is_healthy,
        })
    }

    /// Compact and defragment the IMG archive atomically via a temporary file swap, reclaiming all wasted sectors.
    pub fn rebuild(&mut self) -> ImgResult<ImgIntegrityReport> {
        let tmp_img = self.img_path.with_extension("img.rebuild_tmp");
        let mut src = File::open(&self.img_path)?;
        let src_len = src.metadata()?.len();
        let mut dst = File::create(&tmp_img)?;

        // Reserve padded header space for VER2
        let mut cur_sector = self.header_sectors();
        if cur_sector > 0 {
            dst.write_all(&vec![0u8; (cur_sector as usize) * (SECTOR_SIZE as usize)])?;
        }

        let mut new_entries = Vec::with_capacity(self.entries.len());
        let mut copy_buf = vec![0u8; 256 * 1024];

        for e in &self.entries {
            if e.offset_bytes >= src_len {
                // Drop strictly out-of-bounds broken entries during repair rebuild
                continue;
            }
            let readable = (src_len - e.offset_bytes).min(e.size_bytes);
            let actual_sectors = sectors_for_bytes(readable).max(1);
            let target_bytes = (actual_sectors as u64) * SECTOR_SIZE;

            src.seek(SeekFrom::Start(e.offset_bytes))?;
            let mut remaining = readable;
            while remaining > 0 {
                let chunk = remaining.min(copy_buf.len() as u64) as usize;
                src.read_exact(&mut copy_buf[..chunk])?;
                dst.write_all(&copy_buf[..chunk])?;
                remaining -= chunk as u64;
            }
            if target_bytes > readable {
                dst.write_all(&vec![0u8; (target_bytes - readable) as usize])?;
            }

            let mut updated = e.clone();
            updated.offset_sectors = cur_sector;
            updated.size_sectors = actual_sectors;
            cur_sector += actual_sectors;
            new_entries.push(updated);
        }

        drop(src);
        self.entries = new_entries;
        self.reindex();

        // Write directory table (into tmp_img for VER2 or tmp_dir for V1)
        match self.version {
            ImgVersion::V2 => {
                let dir_sectors = self.header_sectors();
                let mut hdr = vec![0u8; (dir_sectors as usize) * (SECTOR_SIZE as usize)];
                hdr[0..4].copy_from_slice(VER2_MAGIC);
                hdr[4..8].copy_from_slice(&(self.entries.len() as u32).to_le_bytes());
                for (i, e) in self.entries.iter().enumerate() {
                    let off = 8 + i * DIR_ENTRY_SIZE;
                    hdr[off..off + DIR_ENTRY_SIZE]
                        .copy_from_slice(&encode_entry_record(e, ImgVersion::V2));
                }
                dst.seek(SeekFrom::Start(0))?;
                dst.write_all(&hdr)?;
                dst.flush()?;
                drop(dst);
                std::fs::rename(&tmp_img, &self.img_path)?;
            }
            ImgVersion::V1 => {
                dst.flush()?;
                drop(dst);
                let dir_path = self
                    .dir_path
                    .as_ref()
                    .ok_or_else(|| ImgError::InvalidArchive("Missing v1 dir path".into()))?;
                let tmp_dir = dir_path.with_extension("dir.rebuild_tmp");
                let mut dbuf = Vec::with_capacity(self.entries.len() * DIR_ENTRY_SIZE);
                for e in &self.entries {
                    dbuf.extend_from_slice(&encode_entry_record(e, ImgVersion::V1));
                }
                std::fs::write(&tmp_dir, dbuf)?;
                std::fs::rename(&tmp_img, &self.img_path)?;
                std::fs::rename(&tmp_dir, dir_path)?;
            }
        }

        self.file_size = std::fs::metadata(&self.img_path)?.len();
        self.check_integrity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn temp_path(name: &str) -> PathBuf {
        let mut p = env::temp_dir();
        p.push(format!("gta_studio_test_{}_{}", std::process::id(), name));
        p
    }

    #[test]
    fn img_v2_crud_relocation_integrity_and_rebuild() {
        let p = temp_path("v2.img");
        let _ = std::fs::remove_file(&p);

        let mut img = ImgArchive::create_new(&p, ImgVersion::V2).unwrap();
        // Add 65 entries so VER2 directory crosses the 2048-byte sector boundary (8 + 64*32 = 2056 > 2048!)
        // This explicitly tests automatic relocation of colliding first data blocks!
        for i in 0..70 {
            let payload = format!("PAYLOAD_{i:03}_").repeat(300).into_bytes();
            img.add_entry(&format!("model_{i:03}.txd"), &payload).unwrap();
        }

        let reopened = ImgArchive::open(&p).unwrap();
        assert_eq!(reopened.entries.len(), 70);
        // Verify entry 0 survived directory expansion relocation intact!
        let e0 = reopened.read_entry_bytes(0).unwrap();
        assert!(e0.starts_with(b"PAYLOAD_000_"));

        // Replace entry 1 with larger payload (forces relocation to EOF -> creates slack)
        let mut img = reopened;
        let big = vec![0xABu8; 9000];
        img.replace_entry(1, &big).unwrap();
        assert_eq!(&img.read_entry_bytes(1).unwrap()[..9000], &big[..]);

        // Remove entry 2 -> creates slack, check integrity sees unused sectors, then rebuild reclaims them
        img.remove_entry(2).unwrap();
        let before = img.check_integrity().unwrap();
        assert!(before.is_healthy);
        assert!(before.unused_sectors > 0);

        let after = img.rebuild().unwrap();
        assert!(after.is_healthy);
        assert_eq!(after.unused_sectors, 0);
        assert_eq!(after.entry_count, 69);

        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn img_v1_dir_pair_roundtrip() {
        let p = temp_path("v1.img");
        let d = p.with_extension("dir");
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&d);

        let mut img = ImgArchive::create_new(&p, ImgVersion::V1).unwrap();
        img.add_entry("infernus.txd", b"HELLO_TXD_DATA").unwrap();
        img.rename_entry(0, "cheetah.txd").unwrap();

        let reopened = ImgArchive::open(&d).unwrap();
        assert_eq!(reopened.version, ImgVersion::V1);
        assert_eq!(reopened.entries.len(), 1);
        assert_eq!(reopened.entries[0].name, "cheetah.txd");
        assert!(reopened.read_entry_bytes(0).unwrap().starts_with(b"HELLO_TXD_DATA"));

        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&d);
    }
}
