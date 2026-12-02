use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::map_edit::ensure_backup_file;

/// 16-byte repeating XOR key used by GTA San Andreas PC (`audio/streams/*`).
pub const STREAM_XOR_KEY: [u8; 16] = [
    0xEA, 0x3A, 0xC4, 0xA1, 0x9A, 0xA8, 0x14, 0xF3, 0x48, 0xB0, 0xD7, 0x23, 0x9D, 0xE8, 0xFF, 0xF1,
];

/// Fixed header size of every SFX bank in GTA SA PC (`4 + 400 * 12`).
pub const SFX_BANK_HEADER_SIZE: usize = 4804;
pub const SFX_MAX_SOUNDS_PER_BANK: usize = 400;

/// Fixed header size preceding each Ogg Vorbis track in GTA SA PC streams (`8000 + 64 + 4`).
pub const STREAM_TRACK_HEADER_SIZE: usize = 8068;

/// Maximum safe single SFX size documented by SAAT (`10 MB`).
pub const SFX_MAX_SOUND_BYTES: usize = 10 * 1024 * 1024;

pub const DEFAULT_SFX_PAKS: [&str; 9] = [
    "FEET", "GENRL", "PAIN_A", "SCRIPT", "SPC_EA", "SPC_FA", "SPC_GA", "SPC_NA", "SPC_PA",
];

pub const DEFAULT_STREAM_PAKS: [&str; 17] = [
    "AA", "ADVERTS", "", "AMBIENCE", "BEATS", "CH", "CO", "CR", "CUTSCENE", "DS", "HC", "MH",
    "MR", "NJ", "RE", "RG", "TK",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupEntry {
    pub pak_index: u8,
    pub offset: u32,
    pub length: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SfxSoundHeaderEntry {
    /// 0-based index within the bank.
    pub index: usize,
    /// Offset in bytes relative to end of the 4804-byte bank header.
    pub offset: u32,
    /// Size in bytes of raw 16-bit signed LE mono PCM data.
    pub byte_len: u32,
    /// Loop start sample offset (`-1` = non-looping).
    pub loop_offset: i32,
    /// Playback sample rate in Hz (e.g. 22050, 32000, 44100).
    pub sample_rate: u16,
    /// Sound headroom (called `unknown_16` in SAAT).
    pub headroom: u16,
    /// Computed duration in seconds.
    pub duration_secs: f32,
}

#[derive(Debug, Clone)]
pub struct ConvertedPcmMono {
    pub pcm_bytes: Vec<u8>,
    pub wav_bytes: Vec<u8>,
    pub sample_rate: u16,
    pub source_sample_rate: u32,
    pub source_channels: u16,
    pub duration_secs: f32,
    pub converter_used: String,
}

#[derive(Debug, Clone)]
pub struct ConvertedStereoOgg {
    pub ogg_bytes: Vec<u8>,
    pub sample_rate: u32,
    pub channels: u16,
    pub was_reencoded: bool,
    pub converter_used: String,
}

/// Parse `audio/CONFIG/PakFiles.dat` (52-byte NUL-terminated entries).
pub fn parse_pak_files(bytes: &[u8]) -> Vec<String> {
    if bytes.len() < 52 {
        return DEFAULT_SFX_PAKS.iter().map(|s| (*s).to_string()).collect();
    }
    bytes
        .chunks_exact(52)
        .map(|chunk| {
            let end = chunk.iter().position(|&b| b == 0).unwrap_or(chunk.len());
            String::from_utf8_lossy(&chunk[..end]).trim().to_string()
        })
        .collect()
}

/// Parse `audio/CONFIG/StrmPaks.dat` (16-byte NUL-terminated entries).
pub fn parse_strm_paks(bytes: &[u8]) -> Vec<String> {
    if bytes.len() < 16 {
        return DEFAULT_STREAM_PAKS.iter().map(|s| (*s).to_string()).collect();
    }
    bytes
        .chunks_exact(16)
        .map(|chunk| {
            let end = chunk.iter().position(|&b| b == 0).unwrap_or(chunk.len());
            String::from_utf8_lossy(&chunk[..end]).trim().to_string()
        })
        .collect()
}

/// Parse `BankLkup.dat` or `TrakLkup.dat` (12-byte little-endian records).
pub fn parse_lookup_table(bytes: &[u8]) -> Vec<LookupEntry> {
    bytes
        .chunks_exact(12)
        .map(|c| LookupEntry {
            pak_index: c[0],
            offset: u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
            length: u32::from_le_bytes([c[8], c[9], c[10], c[11]]),
        })
        .collect()
}

/// Serialize `BankLkup.dat` or `TrakLkup.dat` back to 12-byte little-endian records.
pub fn serialize_lookup_table(entries: &[LookupEntry]) -> Vec<u8> {
    let mut out = Vec::with_capacity(entries.len() * 12);
    for e in entries {
        out.push(e.pak_index);
        out.extend_from_slice(&[0u8; 3]);
        out.extend_from_slice(&e.offset.to_le_bytes());
        out.extend_from_slice(&e.length.to_le_bytes());
    }
    out
}

/// Parse the 4804-byte bank header at `bank_offset` inside an SFX archive.
pub fn read_sfx_bank_header(
    sfx_path: &Path,
    bank_offset: u32,
    bank_pcm_len: u32,
) -> Result<Vec<SfxSoundHeaderEntry>, String> {
    let mut file = File::open(sfx_path)
        .map_err(|e| format!("Falha ao abrir arquivo SFX {}: {e}", sfx_path.display()))?;
    file.seek(SeekFrom::Start(bank_offset as u64))
        .map_err(|e| format!("Falha ao posicionar no banco (offset {bank_offset}): {e}"))?;

    let mut hdr = vec![0u8; SFX_BANK_HEADER_SIZE];
    file.read_exact(&mut hdr)
        .map_err(|e| format!("Falha ao ler cabeçalho do banco SFX: {e}"))?;

    let num_sounds = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
    let clamped = num_sounds.min(SFX_MAX_SOUNDS_PER_BANK);
    let mut raw_entries = Vec::with_capacity(clamped);

    for i in 0..clamped {
        let base = 4 + i * 12;
        let off = u32::from_le_bytes([hdr[base], hdr[base + 1], hdr[base + 2], hdr[base + 3]]);
        let loop_off =
            i32::from_le_bytes([hdr[base + 4], hdr[base + 5], hdr[base + 6], hdr[base + 7]]);
        let rate = u16::from_le_bytes([hdr[base + 8], hdr[base + 9]]);
        let headroom = u16::from_le_bytes([hdr[base + 10], hdr[base + 11]]);
        raw_entries.push((off, loop_off, rate, headroom));
    }

    let mut entries = Vec::with_capacity(clamped);
    for i in 0..clamped {
        let (off, loop_off, rate, headroom) = raw_entries[i];
        let next_off = if i + 1 < clamped {
            raw_entries[i + 1].0
        } else {
            bank_pcm_len
        };
        let byte_len = next_off.saturating_sub(off);
        let safe_rate = if rate == 0 { 22050 } else { rate };
        let duration_secs = (byte_len as f32 / 2.0) / (safe_rate as f32);
        entries.push(SfxSoundHeaderEntry {
            index: i,
            offset: off,
            byte_len,
            loop_offset: loop_off,
            sample_rate: safe_rate,
            headroom,
            duration_secs,
        });
    }

    Ok(entries)
}

/// Read a single SFX sound's raw 16-bit signed LE mono PCM bytes and header metadata.
pub fn read_sfx_sound_pcm(
    sfx_path: &Path,
    bank_offset: u32,
    bank_pcm_len: u32,
    sound_index_0based: usize,
) -> Result<(Vec<u8>, SfxSoundHeaderEntry), String> {
    let entries = read_sfx_bank_header(sfx_path, bank_offset, bank_pcm_len)?;
    let entry = entries
        .get(sound_index_0based)
        .cloned()
        .ok_or_else(|| format!("Som #{} fora do intervalo do banco.", sound_index_0based + 1))?;

    let mut file = File::open(sfx_path)
        .map_err(|e| format!("Falha ao abrir arquivo SFX {}: {e}", sfx_path.display()))?;
    let abs_pos = bank_offset as u64 + SFX_BANK_HEADER_SIZE as u64 + entry.offset as u64;
    file.seek(SeekFrom::Start(abs_pos))
        .map_err(|e| format!("Falha ao ler dados PCM no offset {abs_pos}: {e}"))?;

    let mut pcm = vec![0u8; entry.byte_len as usize];
    file.read_exact(&mut pcm)
        .map_err(|e| format!("Falha ao ler {} bytes PCM do som: {e}", entry.byte_len))?;
    Ok((pcm, entry))
}

/// Wrap raw 16-bit signed little-endian mono PCM bytes into a standard 44-byte RIFF WAVE file.
pub fn encode_wav_pcm16_mono(pcm_bytes: &[u8], sample_rate: u16) -> Vec<u8> {
    let sr = if sample_rate == 0 { 22050 } else { sample_rate } as u32;
    let data_len = pcm_bytes.len() as u32;
    let riff_size = 36u32.saturating_add(data_len);
    let byte_rate = sr * 2; // 1 channel * 16 bits / 8

    let mut wav = Vec::with_capacity(44 + pcm_bytes.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // 1 channel (Mono)
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // Block align = 2 bytes
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample = 16
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm_bytes);
    wav
}

/// Replace a single SFX sound directly inside `audio/SFX/<PAK>` and update `audio/CONFIG/BankLkup.dat`.
/// Automatically creates `.bak` backups on first modification.
pub fn replace_sfx_sound_in_archive(
    sfx_path: &Path,
    bank_lkup_path: &Path,
    pak_index: u8,
    bank_idx_in_pak_0based: usize,
    sound_idx_0based: usize,
    new_pcm_bytes: &[u8],
    new_sample_rate: u16,
) -> Result<(), String> {
    if new_pcm_bytes.is_empty() {
        return Err("O áudio convertido está vazio.".into());
    }
    if new_pcm_bytes.len() > SFX_MAX_SOUND_BYTES {
        return Err(format!(
            "O som SFX ({:.2} MB) excede o limite de 10 MB suportado pelo GTA SA.",
            new_pcm_bytes.len() as f64 / (1024.0 * 1024.0)
        ));
    }

    ensure_backup_file(sfx_path)?;
    ensure_backup_file(bank_lkup_path)?;

    let orig_sfx = fs::read(sfx_path)
        .map_err(|e| format!("Falha ao ler arquivo SFX {}: {e}", sfx_path.display()))?;
    let orig_lkup_bytes = fs::read(bank_lkup_path)
        .map_err(|e| format!("Falha ao ler BankLkup.dat: {e}"))?;
    let mut lkup = parse_lookup_table(&orig_lkup_bytes);

    // Collect indices in `BankLkup.dat` that belong to `pak_index` sorted by their physical order
    let mut pak_banks: Vec<usize> = lkup
        .iter()
        .enumerate()
        .filter_map(|(i, e)| (e.pak_index == pak_index).then_some(i))
        .collect();
    pak_banks.sort_by_key(|&i| lkup[i].offset);

    if bank_idx_in_pak_0based >= pak_banks.len() {
        return Err(format!(
            "Banco #{} não encontrado no arquivo SFX.",
            bank_idx_in_pak_0based + 1
        ));
    }

    let mut rebuilt_sfx = Vec::with_capacity(orig_sfx.len() + new_pcm_bytes.len());

    for (local_bank_idx, &global_lkup_idx) in pak_banks.iter().enumerate() {
        let old_off = lkup[global_lkup_idx].offset as usize;
        let old_pcm_len = lkup[global_lkup_idx].length as usize;
        let bank_end = old_off
            .saturating_add(SFX_BANK_HEADER_SIZE)
            .saturating_add(old_pcm_len);
        if bank_end > orig_sfx.len() {
            return Err(format!(
                "Banco #{} corrompido ou truncado (fim {bank_end} > {}).",
                local_bank_idx + 1,
                orig_sfx.len()
            ));
        }

        let new_bank_off = rebuilt_sfx.len() as u32;
        if local_bank_idx != bank_idx_in_pak_0based {
            // Copy unmodified bank verbatim
            rebuilt_sfx.extend_from_slice(&orig_sfx[old_off..bank_end]);
            lkup[global_lkup_idx].offset = new_bank_off;
            continue;
        }

        // Rebuild only the edited bank
        let hdr_slice = &orig_sfx[old_off..old_off + SFX_BANK_HEADER_SIZE];
        let pcm_slice = &orig_sfx[old_off + SFX_BANK_HEADER_SIZE..bank_end];
        let num_sounds = (u16::from_le_bytes([hdr_slice[0], hdr_slice[1]]) as usize)
            .min(SFX_MAX_SOUNDS_PER_BANK);
        if sound_idx_0based >= num_sounds {
            return Err(format!(
                "Som #{} fora do intervalo (banco tem {num_sounds} sons).",
                sound_idx_0based + 1
            ));
        }

        // Extract existing entries
        let mut old_entries = Vec::with_capacity(num_sounds);
        for s in 0..num_sounds {
            let base = 4 + s * 12;
            let off = u32::from_le_bytes([
                hdr_slice[base],
                hdr_slice[base + 1],
                hdr_slice[base + 2],
                hdr_slice[base + 3],
            ]) as usize;
            let loop_off = i32::from_le_bytes([
                hdr_slice[base + 4],
                hdr_slice[base + 5],
                hdr_slice[base + 6],
                hdr_slice[base + 7],
            ]);
            let rate = u16::from_le_bytes([hdr_slice[base + 8], hdr_slice[base + 9]]);
            let headroom = u16::from_le_bytes([hdr_slice[base + 10], hdr_slice[base + 11]]);
            old_entries.push((off, loop_off, rate, headroom));
        }

        let mut new_hdr = vec![0u8; SFX_BANK_HEADER_SIZE];
        new_hdr[0..2].copy_from_slice(&(num_sounds as u16).to_le_bytes());
        new_hdr[2..4].copy_from_slice(&hdr_slice[2..4]);

        let mut new_bank_pcm = Vec::with_capacity(pcm_slice.len() + new_pcm_bytes.len());
        for s in 0..num_sounds {
            let (s_off, mut loop_off, mut rate, headroom) = old_entries[s];
            let s_end = if s + 1 < num_sounds {
                old_entries[s + 1].0.min(pcm_slice.len())
            } else {
                pcm_slice.len()
            };
            let new_s_off = new_bank_pcm.len() as u32;
            if s == sound_idx_0based {
                rate = if new_sample_rate == 0 { 22050 } else { new_sample_rate };
                // Keep loop start valid if original sound looped
                let total_samples = (new_pcm_bytes.len() / 2) as i32;
                if loop_off >= total_samples {
                    loop_off = -1;
                }
                new_bank_pcm.extend_from_slice(new_pcm_bytes);
            } else if s_off <= s_end {
                new_bank_pcm.extend_from_slice(&pcm_slice[s_off..s_end]);
            }

            let base = 4 + s * 12;
            new_hdr[base..base + 4].copy_from_slice(&new_s_off.to_le_bytes());
            new_hdr[base + 4..base + 8].copy_from_slice(&loop_off.to_le_bytes());
            new_hdr[base + 8..base + 10].copy_from_slice(&rate.to_le_bytes());
            new_hdr[base + 10..base + 12].copy_from_slice(&headroom.to_le_bytes());
        }

        rebuilt_sfx.extend_from_slice(&new_hdr);
        rebuilt_sfx.extend_from_slice(&new_bank_pcm);

        lkup[global_lkup_idx].offset = new_bank_off;
        lkup[global_lkup_idx].length = new_bank_pcm.len() as u32;
    }

    fs::write(sfx_path, &rebuilt_sfx)
        .map_err(|e| format!("Falha ao gravar arquivo SFX {}: {e}", sfx_path.display()))?;
    fs::write(bank_lkup_path, serialize_lookup_table(&lkup))
        .map_err(|e| format!("Falha ao atualizar BankLkup.dat: {e}"))?;

    Ok(())
}

/// Apply GTA SA repeating 16-byte XOR cipher starting at `file_offset`.
pub fn xor_stream_bytes(data: &mut [u8], file_offset: u64) {
    for (i, b) in data.iter_mut().enumerate() {
        let key_idx = ((file_offset + i as u64) % 16) as usize;
        *b ^= STREAM_XOR_KEY[key_idx];
    }
}

/// Extract and decrypt a single Ogg Vorbis track from `audio/streams/<STREAM>`.
pub fn extract_stream_track_ogg(
    stream_path: &Path,
    track_offset: u32,
    ogg_length: u32,
) -> Result<Vec<u8>, String> {
    let mut file = File::open(stream_path)
        .map_err(|e| format!("Falha ao abrir stream {}: {e}", stream_path.display()))?;
    let abs_ogg_offset = track_offset as u64 + STREAM_TRACK_HEADER_SIZE as u64;
    file.seek(SeekFrom::Start(abs_ogg_offset))
        .map_err(|e| format!("Falha ao posicionar na faixa stream (offset {abs_ogg_offset}): {e}"))?;

    let mut buf = vec![0u8; ogg_length as usize];
    file.read_exact(&mut buf)
        .map_err(|e| format!("Falha ao ler {} bytes da faixa OGG: {e}", ogg_length))?;
    xor_stream_bytes(&mut buf, abs_ogg_offset);
    Ok(buf)
}

/// Replace a single Ogg Vorbis track inside `audio/streams/<STREAM>` and update `audio/CONFIG/TrakLkup.dat`.
/// Preserves beat timing markers (`8000` bytes) and `length_index`/`length_extra` in the 8068-byte header.
pub fn replace_stream_track_in_archive(
    stream_path: &Path,
    trak_lkup_path: &Path,
    pak_index: u8,
    track_idx_in_pak_0based: usize,
    new_stereo_ogg: &[u8],
) -> Result<(), String> {
    if !new_stereo_ogg.starts_with(b"OggS") {
        return Err("Os dados convertidos não são um arquivo Ogg Vorbis válido (magic OggS ausente).".into());
    }

    ensure_backup_file(stream_path)?;
    ensure_backup_file(trak_lkup_path)?;

    let orig_stream = fs::read(stream_path)
        .map_err(|e| format!("Falha ao ler stream {}: {e}", stream_path.display()))?;
    let orig_lkup_bytes = fs::read(trak_lkup_path)
        .map_err(|e| format!("Falha ao ler TrakLkup.dat: {e}"))?;
    let mut lkup = parse_lookup_table(&orig_lkup_bytes);

    let mut pak_tracks: Vec<usize> = lkup
        .iter()
        .enumerate()
        .filter_map(|(i, e)| (e.pak_index == pak_index).then_some(i))
        .collect();
    pak_tracks.sort_by_key(|&i| lkup[i].offset);

    if track_idx_in_pak_0based >= pak_tracks.len() {
        return Err(format!(
            "Faixa #{} não encontrada no stream.",
            track_idx_in_pak_0based + 1
        ));
    }

    let mut rebuilt_plain = Vec::with_capacity(orig_stream.len() + new_stereo_ogg.len());

    for (local_idx, &global_idx) in pak_tracks.iter().enumerate() {
        let old_off = lkup[global_idx].offset as usize;
        let old_ogg_len = lkup[global_idx].length as usize;
        let old_end = old_off
            .saturating_add(STREAM_TRACK_HEADER_SIZE)
            .saturating_add(old_ogg_len);
        if old_end > orig_stream.len() {
            return Err(format!(
                "Faixa #{} corrompida ou truncada no stream.",
                local_idx + 1
            ));
        }

        // Decrypt existing track header + payload from its original file offset
        let mut plain_hdr = orig_stream[old_off..old_off + STREAM_TRACK_HEADER_SIZE].to_vec();
        xor_stream_bytes(&mut plain_hdr, old_off as u64);

        let new_off = rebuilt_plain.len() as u32;
        if local_idx != track_idx_in_pak_0based {
            let mut plain_ogg = orig_stream[old_off + STREAM_TRACK_HEADER_SIZE..old_end].to_vec();
            xor_stream_bytes(&mut plain_ogg, (old_off + STREAM_TRACK_HEADER_SIZE) as u64);
            rebuilt_plain.extend_from_slice(&plain_hdr);
            rebuilt_plain.extend_from_slice(&plain_ogg);
            lkup[global_idx].offset = new_off;
            continue;
        }

        // Locate active length slot (0..8) inside bytes 8000..8064 matching old_ogg_len (or first non-0xCDCDCDCD)
        let mut slot_idx = 0usize;
        let mut found_slot = false;
        for s in 0..8 {
            let b = 8000 + s * 8;
            let val = u32::from_le_bytes([plain_hdr[b], plain_hdr[b + 1], plain_hdr[b + 2], plain_hdr[b + 3]]);
            if val == old_ogg_len as u32 {
                slot_idx = s;
                found_slot = true;
                break;
            }
        }
        if !found_slot {
            for s in 0..8 {
                let b = 8000 + s * 8;
                let val = u32::from_le_bytes([plain_hdr[b], plain_hdr[b + 1], plain_hdr[b + 2], plain_hdr[b + 3]]);
                if val != 0xCDCD_CDCD && val != 0 {
                    slot_idx = s;
                    break;
                }
            }
        }
        let b = 8000 + slot_idx * 8;
        plain_hdr[b..b + 4].copy_from_slice(&(new_stereo_ogg.len() as u32).to_le_bytes());

        rebuilt_plain.extend_from_slice(&plain_hdr);
        rebuilt_plain.extend_from_slice(new_stereo_ogg);
        lkup[global_idx].offset = new_off;
        lkup[global_idx].length = new_stereo_ogg.len() as u32;
    }

    // Re-apply XOR cipher across the entire rebuilt file using file_offset % 16
    xor_stream_bytes(&mut rebuilt_plain, 0);

    fs::write(stream_path, &rebuilt_plain)
        .map_err(|e| format!("Falha ao gravar stream {}: {e}", stream_path.display()))?;
    fs::write(trak_lkup_path, serialize_lookup_table(&lkup))
        .map_err(|e| format!("Falha ao atualizar TrakLkup.dat: {e}"))?;

    Ok(())
}

/// Inspect an Ogg Vorbis buffer to extract `(channels, sample_rate)` from its Vorbis identification header.
pub fn probe_ogg_vorbis_header(bytes: &[u8]) -> Option<(u16, u32)> {
    if !bytes.starts_with(b"OggS") {
        return None;
    }
    let needle = b"\x01vorbis";
    let pos = bytes
        .windows(needle.len())
        .take(512)
        .position(|w| w == needle)?;
    // After `\x01vorbis`: 4 bytes version, 1 byte channels, 4 bytes sample_rate
    let base = pos + needle.len();
    if base + 9 > bytes.len() {
        return None;
    }
    let channels = bytes[base + 4] as u16;
    let sample_rate = u32::from_le_bytes([
        bytes[base + 5],
        bytes[base + 6],
        bytes[base + 7],
        bytes[base + 8],
    ]);
    Some((channels, sample_rate))
}

/// Find `ffmpeg` executable on `PATH` or common Windows WinGet install locations.
pub fn find_ffmpeg_exe() -> Option<PathBuf> {
    if Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from("ffmpeg"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let pkgs = PathBuf::from(local).join("Microsoft").join("WinGet").join("Packages");
            if pkgs.is_dir() {
                for ent in walkdir::WalkDir::new(pkgs).max_depth(4).into_iter().flatten() {
                    if ent.file_type().is_file()
                        && ent.file_name().to_string_lossy().eq_ignore_ascii_case("ffmpeg.exe")
                    {
                        return Some(ent.into_path());
                    }
                }
            }
        }
    }
    None
}

fn linear_resample_mono(samples: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src_rate == dst_rate || samples.is_empty() || src_rate == 0 || dst_rate == 0 {
        return samples.to_vec();
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = ((samples.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let s0 = samples.get(idx).copied().unwrap_or(0.0);
        let s1 = samples.get(idx + 1).copied().unwrap_or(s0);
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

/// Decode ANY audio file (MP3, WAV, OGG, FLAC, AAC, M4A, AIFF, ADPCM, or via FFmpeg for WMA/OPUS/MP4)
/// and automatically convert it into GTA SA's required **16-bit signed LE MONO PCM** format!
pub fn convert_any_audio_to_sfx_pcm_mono(
    input_path: &Path,
    target_sample_rate: Option<u16>,
) -> Result<ConvertedPcmMono, String> {
    match decode_with_symphonia_mono(input_path, target_sample_rate) {
        Ok(res) => Ok(res),
        Err(symph_err) => {
            // Fallback to FFmpeg for exotic codecs (WMA, OPUS, WEBM, MP4, AMR, etc.)
            if let Some(ffmpeg) = find_ffmpeg_exe() {
                decode_with_ffmpeg_mono(&ffmpeg, input_path, target_sample_rate)
            } else {
                Err(format!(
                    "Falha ao decodificar '{}': {symph_err} (e FFmpeg não foi encontrado para fallback).",
                    input_path.display()
                ))
            }
        }
    }
}

fn decode_with_symphonia_mono(
    input_path: &Path,
    target_sample_rate: Option<u16>,
) -> Result<ConvertedPcmMono, String> {
    let file = File::open(input_path)
        .map_err(|e| format!("Falha ao abrir arquivo de áudio: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = input_path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Formato de áudio não suportado pelo decodificador interno: {e}"))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "Nenhuma faixa de áudio encontrada no arquivo.".to_string())?;
    let track_id = track.id;
    let src_rate = track.codec_params.sample_rate.unwrap_or(22050);
    let src_channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(1)
        .max(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Codec de áudio não suportado: {e}"))?;

    let mut mono_f32: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut actual_rate = src_rate;
    let mut actual_channels = src_channels;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(_)) => break,
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(format!("Erro ao ler pacote de áudio: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        };
        let spec = *decoded.spec();
        actual_rate = spec.rate;
        let ch = spec.channels.count().max(1);
        actual_channels = ch as u16;

        let buf = sample_buf.get_or_insert_with(|| {
            SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
        });
        if buf.capacity() < decoded.capacity() * ch {
            *buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        }
        buf.copy_interleaved_ref(decoded);
        let interleaved = buf.samples();

        // Downmix to mono (exact average of channels)
        if ch == 1 {
            mono_f32.extend_from_slice(interleaved);
        } else {
            for frame in interleaved.chunks_exact(ch) {
                let sum: f32 = frame.iter().copied().sum();
                mono_f32.push(sum / ch as f32);
            }
        }
    }

    if mono_f32.is_empty() {
        return Err("Arquivo de áudio não produziu amostras decodificáveis.".into());
    }

    // Clamp target sample rate to GTA SA's safe u16 range (8000..=48000 Hz)
    let dst_rate_u32 = target_sample_rate
        .map(|r| r as u32)
        .unwrap_or(actual_rate)
        .clamp(8000, 48000);
    let resampled = linear_resample_mono(&mono_f32, actual_rate, dst_rate_u32);

    let mut pcm_bytes = Vec::with_capacity(resampled.len() * 2);
    for s in resampled {
        let clamped = s.clamp(-1.0, 1.0);
        let v = (clamped * 32767.0).round() as i16;
        pcm_bytes.extend_from_slice(&v.to_le_bytes());
    }

    let sample_rate = dst_rate_u32 as u16;
    let duration_secs = (pcm_bytes.len() as f32 / 2.0) / (sample_rate as f32);
    let wav_bytes = encode_wav_pcm16_mono(&pcm_bytes, sample_rate);

    Ok(ConvertedPcmMono {
        pcm_bytes,
        wav_bytes,
        sample_rate,
        source_sample_rate: actual_rate,
        source_channels: actual_channels,
        duration_secs,
        converter_used: "Decodificador Nativo Rust (Symphonia)".into(),
    })
}

fn decode_with_ffmpeg_mono(
    ffmpeg: &Path,
    input_path: &Path,
    target_sample_rate: Option<u16>,
) -> Result<ConvertedPcmMono, String> {
    let dst_rate = target_sample_rate.unwrap_or(22050).clamp(8000, 48000);
    let out = Command::new(ffmpeg)
        .args([
            "-v",
            "error",
            "-i",
            &input_path.display().to_string(),
            "-ac",
            "1",
            "-ar",
            &dst_rate.to_string(),
            "-f",
            "s16le",
            "-acodec",
            "pcm_s16le",
            "pipe:1",
        ])
        .output()
        .map_err(|e| format!("Falha ao executar FFmpeg: {e}"))?;

    if !out.status.success() || out.stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("FFmpeg falhou ao converter para PCM Mono: {err}"));
    }

    let pcm_bytes = out.stdout;
    let duration_secs = (pcm_bytes.len() as f32 / 2.0) / (dst_rate as f32);
    let wav_bytes = encode_wav_pcm16_mono(&pcm_bytes, dst_rate);

    Ok(ConvertedPcmMono {
        pcm_bytes,
        wav_bytes,
        sample_rate: dst_rate,
        source_sample_rate: dst_rate as u32,
        source_channels: 1,
        duration_secs,
        converter_used: "FFmpeg (Conversão Universal)".into(),
    })
}

/// Convert ANY audio file into GTA SA Stream's required **Stereo Ogg Vorbis** format!
/// If the input is already a Stereo Ogg Vorbis file, passes it through losslessly.
pub fn convert_any_audio_to_stream_stereo_ogg(
    input_path: &Path,
) -> Result<ConvertedStereoOgg, String> {
    if let Ok(raw) = fs::read(input_path) {
        if let Some((ch, sr)) = probe_ogg_vorbis_header(&raw) {
            if ch == 2 {
                return Ok(ConvertedStereoOgg {
                    ogg_bytes: raw,
                    sample_rate: sr,
                    channels: 2,
                    was_reencoded: false,
                    converter_used: "Ogg Vorbis Estéreo Nativo (sem perdas)".into(),
                });
            }
        }
    }

    let ffmpeg = find_ffmpeg_exe().ok_or_else(|| {
        "Para converter arquivos para Ogg Vorbis Estéreo (Streams/Rádios), instale o FFmpeg no sistema ou forneça um arquivo .ogg estéreo.".to_string()
    })?;

    let tmp_out = std::env::temp_dir().join(format!(
        "gta_studio_stream_conv_{}_{}.ogg",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));

    let out = Command::new(&ffmpeg)
        .args([
            "-y",
            "-v",
            "error",
            "-i",
            &input_path.display().to_string(),
            "-vn",
            "-ac",
            "2",
            "-ar",
            "44100",
            "-c:a",
            "libvorbis",
            "-q:a",
            "5",
            &tmp_out.display().to_string(),
        ])
        .output()
        .map_err(|e| format!("Falha ao executar FFmpeg para Ogg Vorbis: {e}"))?;

    if !out.status.success() {
        let _ = fs::remove_file(&tmp_out);
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("FFmpeg falhou ao converter para Ogg Vorbis Estéreo: {err}"));
    }

    let ogg_bytes = fs::read(&tmp_out)
        .map_err(|e| format!("Falha ao ler Ogg convertido: {e}"))?;
    let _ = fs::remove_file(&tmp_out);

    let (ch, sr) = probe_ogg_vorbis_header(&ogg_bytes).unwrap_or((2, 44100));
    Ok(ConvertedStereoOgg {
        ogg_bytes,
        sample_rate: sr,
        channels: ch,
        was_reencoded: true,
        converter_used: "FFmpeg → Ogg Vorbis Estéreo (44100 Hz, VBR Q5)".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfx_bank_roundtrip_and_replace_updates_lookup_offsets() {
        let dir = std::env::temp_dir().join(format!("gta_studio_sfx_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let sfx_path = dir.join("FEET");
        let lkup_path = dir.join("BankLkup.dat");

        // Create 2 banks in pak_index 0
        let pcm_b1_s1 = vec![0x11u8; 400];
        let pcm_b1_s2 = vec![0x22u8; 600];
        let mut hdr1 = vec![0u8; SFX_BANK_HEADER_SIZE];
        hdr1[0..2].copy_from_slice(&2u16.to_le_bytes());
        hdr1[4..8].copy_from_slice(&0u32.to_le_bytes());
        hdr1[8..12].copy_from_slice(&(-1i32).to_le_bytes());
        hdr1[12..14].copy_from_slice(&22050u16.to_le_bytes());
        hdr1[16..20].copy_from_slice(&(pcm_b1_s1.len() as u32).to_le_bytes());
        hdr1[20..24].copy_from_slice(&(-1i32).to_le_bytes());
        hdr1[24..26].copy_from_slice(&22050u16.to_le_bytes());

        let pcm_b2_s1 = vec![0x33u8; 300];
        let mut hdr2 = vec![0u8; SFX_BANK_HEADER_SIZE];
        hdr2[0..2].copy_from_slice(&1u16.to_le_bytes());
        hdr2[4..8].copy_from_slice(&0u32.to_le_bytes());
        hdr2[8..12].copy_from_slice(&(-1i32).to_le_bytes());
        hdr2[12..14].copy_from_slice(&32000u16.to_le_bytes());

        let mut sfx = Vec::new();
        let b1_off = 0u32;
        let b1_len = (pcm_b1_s1.len() + pcm_b1_s2.len()) as u32;
        sfx.extend_from_slice(&hdr1);
        sfx.extend_from_slice(&pcm_b1_s1);
        sfx.extend_from_slice(&pcm_b1_s2);

        let b2_off = sfx.len() as u32;
        let b2_len = pcm_b2_s1.len() as u32;
        sfx.extend_from_slice(&hdr2);
        sfx.extend_from_slice(&pcm_b2_s1);

        fs::write(&sfx_path, &sfx).unwrap();
        fs::write(
            &lkup_path,
            serialize_lookup_table(&[
                LookupEntry { pak_index: 0, offset: b1_off, length: b1_len },
                LookupEntry { pak_index: 0, offset: b2_off, length: b2_len },
            ]),
        )
        .unwrap();

        // Replace sound 0 in bank 0 with a larger 1200-byte PCM sound at 44100 Hz
        let replacement = vec![0x55u8; 1200];
        replace_sfx_sound_in_archive(&sfx_path, &lkup_path, 0, 0, 0, &replacement, 44100).unwrap();

        let new_lkup = parse_lookup_table(&fs::read(&lkup_path).unwrap());
        assert_eq!(new_lkup[0].offset, 0);
        assert_eq!(new_lkup[0].length, 1200 + 600);
        assert_eq!(new_lkup[1].offset, (SFX_BANK_HEADER_SIZE + 1800) as u32);
        assert_eq!(new_lkup[1].length, 300);

        let (p1, m1) = read_sfx_sound_pcm(&sfx_path, new_lkup[0].offset, new_lkup[0].length, 0).unwrap();
        assert_eq!(p1, replacement);
        assert_eq!(m1.sample_rate, 44100);

        let (p2, _) = read_sfx_sound_pcm(&sfx_path, new_lkup[0].offset, new_lkup[0].length, 1).unwrap();
        assert_eq!(p2, pcm_b1_s2);

        let (p3, m3) = read_sfx_sound_pcm(&sfx_path, new_lkup[1].offset, new_lkup[1].length, 0).unwrap();
        assert_eq!(p3, pcm_b2_s1);
        assert_eq!(m3.sample_rate, 32000);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stream_xor_roundtrip_and_replace_preserves_second_track() {
        let dir = std::env::temp_dir().join(format!("gta_studio_stream_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let stream_path = dir.join("BEATS");
        let lkup_path = dir.join("TrakLkup.dat");

        let ogg1 = b"OggS_TRACK_ONE_ORIGINAL_DATA".to_vec();
        let ogg2 = b"OggS_TRACK_TWO_STAY_INTACT_FOREVER".to_vec();

        let make_hdr = |ogg_len: usize| {
            let mut h = vec![0u8; STREAM_TRACK_HEADER_SIZE];
            h[8000..8004].copy_from_slice(&(ogg_len as u32).to_le_bytes());
            h[8004..8008].copy_from_slice(&48000u32.to_le_bytes());
            for s in 1..8 {
                let b = 8000 + s * 8;
                h[b..b + 8].copy_from_slice(&[0xCD; 8]);
            }
            h[8064..8066].copy_from_slice(&1u16.to_le_bytes());
            h[8066..8068].copy_from_slice(&0xCDCDu16.to_le_bytes());
            h
        };

        let mut plain = Vec::new();
        let off1 = 0u32;
        plain.extend_from_slice(&make_hdr(ogg1.len()));
        plain.extend_from_slice(&ogg1);
        let off2 = plain.len() as u32;
        plain.extend_from_slice(&make_hdr(ogg2.len()));
        plain.extend_from_slice(&ogg2);

        let mut encrypted = plain.clone();
        xor_stream_bytes(&mut encrypted, 0);
        fs::write(&stream_path, &encrypted).unwrap();
        fs::write(
            &lkup_path,
            serialize_lookup_table(&[
                LookupEntry { pak_index: 4, offset: off1, length: ogg1.len() as u32 },
                LookupEntry { pak_index: 4, offset: off2, length: ogg2.len() as u32 },
            ]),
        )
        .unwrap();

        let new_ogg1 = b"OggS_REPLACED_WITH_DIFFERENT_LENGTH_XYZ_1234567890".to_vec();
        replace_stream_track_in_archive(&stream_path, &lkup_path, 4, 0, &new_ogg1).unwrap();

        let lkup = parse_lookup_table(&fs::read(&lkup_path).unwrap());
        assert_eq!(lkup[0].length, new_ogg1.len() as u32);

        let out1 = extract_stream_track_ogg(&stream_path, lkup[0].offset, lkup[0].length).unwrap();
        let out2 = extract_stream_track_ogg(&stream_path, lkup[1].offset, lkup[1].length).unwrap();
        assert_eq!(out1, new_ogg1);
        assert_eq!(out2, ogg2);

        let _ = fs::remove_dir_all(&dir);
    }
}
