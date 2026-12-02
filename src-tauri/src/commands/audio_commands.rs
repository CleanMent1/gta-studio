use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gta_formats::audio::{
    convert_any_audio_to_sfx_pcm_mono, convert_any_audio_to_stream_stereo_ogg,
    encode_wav_pcm16_mono, extract_stream_track_ogg, find_ffmpeg_exe, parse_lookup_table,
    parse_pak_files, parse_strm_paks, read_sfx_bank_header, read_sfx_sound_pcm,
    replace_sfx_sound_in_archive, replace_stream_track_in_archive, LookupEntry,
    SFX_MAX_SOUND_BYTES,
};
use gta_formats::audio_metadata::{
    sfx_archive_description, sfx_bank_description, sfx_sound_description,
    stream_archive_description, stream_track_description,
};
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::State;

use super::backup_commands::before_write_file;
use super::catalog_commands::CatalogState;
use super::history_commands::{make_file_target, record_change};
use super::modloader_commands::{is_modloader_installed, ModLoaderSaveResult};

#[derive(Debug, Clone)]
pub struct PendingAudioImport {
    pub kind: String, // "sfx" | "stream"
    pub archive_name: String,
    pub pak_index: u8,
    pub bank_or_track_1based: u32,
    pub sound_1based: Option<u32>,
    pub source_path: String,
    pub pcm_bytes: Option<Vec<u8>>, // SFX raw 16-bit LE mono PCM
    pub preview_bytes: Vec<u8>,     // WAV (SFX) or OGG (Stream)
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f32,
    pub converter_used: String,
}

#[derive(Default)]
pub struct AudioState {
    pub pending_import: Mutex<Option<PendingAudioImport>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioSfxBankDto {
    pub bank_index_1based: u32,
    pub official_name: String,
    pub community_name: Option<String>,
    pub offset: u32,
    pub pcm_len: u32,
    pub has_modloader_override: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioSfxArchiveDto {
    pub pak_index: u8,
    pub name: String,
    pub description: Option<String>,
    pub file_path: String,
    pub file_size: u64,
    pub bank_count: usize,
    pub banks: Vec<AudioSfxBankDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioSfxSoundDto {
    pub sound_index_1based: u32,
    pub official_name: String,
    pub community_name: Option<String>,
    pub sample_rate: u16,
    pub byte_len: u32,
    pub duration_secs: f32,
    pub loop_offset: i32,
    pub headroom: u16,
    pub modloader_override_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioStreamTrackDto {
    pub track_index_1based: u32,
    pub official_name: String,
    pub community_name: Option<String>,
    pub offset: u32,
    pub ogg_len: u32,
    pub modloader_override_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioStreamArchiveDto {
    pub pak_index: u8,
    pub name: String,
    pub description: Option<String>,
    pub file_path: String,
    pub file_size: u64,
    pub track_count: usize,
    pub tracks: Vec<AudioStreamTrackDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioLibraryCatalogDto {
    pub gta_root: Option<String>,
    pub audio_found: bool,
    pub ffmpeg_available: bool,
    pub sfx_archives: Vec<AudioSfxArchiveDto>,
    pub stream_archives: Vec<AudioStreamArchiveDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedAudioImportDto {
    pub kind: String,
    pub archive_name: String,
    pub bank_or_track_1based: u32,
    pub sound_1based: Option<u32>,
    pub source_file_name: String,
    pub target_format_label: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub byte_len: usize,
    pub duration_secs: f32,
    pub converter_used: String,
    pub mime_type: String,
    pub warnings: Vec<String>,
}

fn require_gta_root(cat_state: &State<'_, CatalogState>) -> Result<PathBuf, String> {
    let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
    let root = cat.root_dir.clone().ok_or_else(|| {
        "Selecione primeiro a Pasta do GTA no topo para abrir as bibliotecas de áudio.".to_string()
    })?;
    Ok(PathBuf::from(root))
}

/// Case-insensitive path join for `audio/CONFIG/BankLkup.dat`, `audio/SFX/GENRL`, `audio/streams/CH`, etc.
fn find_child_ci(dir: &Path, target_name: &str) -> Option<PathBuf> {
    let exact = dir.join(target_name);
    if exact.exists() {
        return Some(exact);
    }
    let rd = fs::read_dir(dir).ok()?;
    for ent in rd.flatten() {
        if ent
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case(target_name)
        {
            return Some(ent.path());
        }
    }
    None
}

fn resolve_audio_subpath(gta_root: &Path, segments: &[&str]) -> Option<PathBuf> {
    let mut cur = gta_root.to_path_buf();
    for seg in segments {
        cur = find_child_ci(&cur, seg)?;
    }
    Some(cur)
}

fn load_sfx_lookup(gta_root: &Path) -> Result<(Vec<String>, Vec<LookupEntry>, PathBuf), String> {
    let bank_lkup_path = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "BankLkup.dat"])
        .ok_or_else(|| "Arquivo audio/CONFIG/BankLkup.dat não encontrado na pasta do GTA.".to_string())?;
    let lkup_bytes = fs::read(&bank_lkup_path)
        .map_err(|e| format!("Falha ao ler BankLkup.dat: {e}"))?;
    let lkup = parse_lookup_table(&lkup_bytes);

    let pak_names = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "PakFiles.dat"])
        .and_then(|p| fs::read(p).ok())
        .map(|b| parse_pak_files(&b))
        .unwrap_or_else(|| {
            gta_formats::audio::DEFAULT_SFX_PAKS
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        });

    Ok((pak_names, lkup, bank_lkup_path))
}

fn load_stream_lookup(gta_root: &Path) -> Result<(Vec<String>, Vec<LookupEntry>, PathBuf), String> {
    let trak_lkup_path = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "TrakLkup.dat"])
        .ok_or_else(|| "Arquivo audio/CONFIG/TrakLkup.dat não encontrado na pasta do GTA.".to_string())?;
    let lkup_bytes = fs::read(&trak_lkup_path)
        .map_err(|e| format!("Falha ao ler TrakLkup.dat: {e}"))?;
    let lkup = parse_lookup_table(&lkup_bytes);

    let strm_names = resolve_audio_subpath(gta_root, &["audio", "CONFIG", "StrmPaks.dat"])
        .and_then(|p| fs::read(p).ok())
        .map(|b| parse_strm_paks(&b))
        .unwrap_or_else(|| {
            gta_formats::audio::DEFAULT_STREAM_PAKS
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        });

    Ok((strm_names, lkup, trak_lkup_path))
}

fn resolve_sfx_bank_location(
    gta_root: &Path,
    archive_name: &str,
    bank_index_1based: u32,
) -> Result<(u8, PathBuf, PathBuf, LookupEntry), String> {
    let (pak_names, lkup, bank_lkup_path) = load_sfx_lookup(gta_root)?;
    let pak_index = pak_names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(archive_name))
        .ok_or_else(|| format!("Arquivo SFX '{archive_name}' não encontrado em PakFiles.dat."))?
        as u8;

    let mut banks: Vec<LookupEntry> = lkup
        .into_iter()
        .filter(|e| e.pak_index == pak_index)
        .collect();
    banks.sort_by_key(|e| e.offset);

    let idx = bank_index_1based
        .checked_sub(1)
        .ok_or_else(|| "Índice de banco inválido.".to_string())? as usize;
    let entry = banks
        .get(idx)
        .cloned()
        .ok_or_else(|| format!("Bank_{bank_index_1based:03} não encontrado em {archive_name}."))?;

    let sfx_path = resolve_audio_subpath(gta_root, &["audio", "SFX", archive_name])
        .ok_or_else(|| format!("Arquivo audio/SFX/{archive_name} não encontrado."))?;

    Ok((pak_index, sfx_path, bank_lkup_path, entry))
}

fn resolve_stream_track_location(
    gta_root: &Path,
    stream_name: &str,
    track_index_1based: u32,
) -> Result<(u8, PathBuf, PathBuf, LookupEntry), String> {
    let (strm_names, lkup, trak_lkup_path) = load_stream_lookup(gta_root)?;
    let pak_index = strm_names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(stream_name))
        .ok_or_else(|| format!("Stream '{stream_name}' não encontrado em StrmPaks.dat."))?
        as u8;

    let mut tracks: Vec<LookupEntry> = lkup
        .into_iter()
        .filter(|e| e.pak_index == pak_index)
        .collect();
    tracks.sort_by_key(|e| e.offset);

    let idx = track_index_1based
        .checked_sub(1)
        .ok_or_else(|| "Índice de faixa inválido.".to_string())? as usize;
    let entry = tracks
        .get(idx)
        .cloned()
        .ok_or_else(|| format!("Track_{track_index_1based:03} não encontrada em {stream_name}."))?;

    let stream_path = resolve_audio_subpath(gta_root, &["audio", "streams", stream_name])
        .ok_or_else(|| format!("Arquivo audio/streams/{stream_name} não encontrado."))?;

    Ok((pak_index, stream_path, trak_lkup_path, entry))
}

fn sfx_modloader_sound_path(
    gta_root: &Path,
    archive_name: &str,
    bank_1based: u32,
    sound_1based: u32,
) -> PathBuf {
    gta_root
        .join("modloader")
        .join("gta-studio")
        .join("audio")
        .join("SFX")
        .join(archive_name)
        .join(format!("Bank_{bank_1based:03}"))
        .join(format!("sound_{sound_1based:03}.wav"))
}

fn stream_modloader_track_path(
    gta_root: &Path,
    stream_name: &str,
    track_1based: u32,
) -> PathBuf {
    gta_root
        .join("modloader")
        .join("gta-studio")
        .join("audio")
        .join("streams")
        .join(stream_name)
        .join(format!("Track_{track_1based:03}.ogg"))
}

/// Scan `audio/SFX/*` and `audio/streams/*` from the active GTA folder and attach community names.
#[tauri::command]
pub fn audio_scan_library(
    cat_state: State<'_, CatalogState>,
) -> Result<AudioLibraryCatalogDto, String> {
    let root_opt = {
        let cat = cat_state.inner.lock().map_err(|e| e.to_string())?;
        cat.root_dir.clone()
    };
    let ffmpeg_available = find_ffmpeg_exe().is_some();

    let Some(root_str) = root_opt else {
        return Ok(AudioLibraryCatalogDto {
            gta_root: None,
            audio_found: false,
            ffmpeg_available,
            sfx_archives: Vec::new(),
            stream_archives: Vec::new(),
        });
    };

    let gta_root = PathBuf::from(&root_str);
    let mut sfx_archives = Vec::new();
    let mut stream_archives = Vec::new();

    // 1. Scan SFX archives via BankLkup.dat + PakFiles.dat
    if let Ok((pak_names, bank_lkup, _)) = load_sfx_lookup(&gta_root) {
        let mut by_pak: HashMap<u8, Vec<LookupEntry>> = HashMap::new();
        for e in bank_lkup {
            by_pak.entry(e.pak_index).or_default().push(e);
        }

        for (idx, pak_name) in pak_names.iter().enumerate() {
            if pak_name.is_empty() {
                continue;
            }
            let Some(sfx_path) = resolve_audio_subpath(&gta_root, &["audio", "SFX", pak_name])
            else {
                continue;
            };
            let file_size = fs::metadata(&sfx_path).map(|m| m.len()).unwrap_or(0);
            let mut entries = by_pak.remove(&(idx as u8)).unwrap_or_default();
            entries.sort_by_key(|e| e.offset);

            let ml_pak_dir = gta_root
                .join("modloader")
                .join("gta-studio")
                .join("audio")
                .join("SFX")
                .join(pak_name);

            let banks: Vec<AudioSfxBankDto> = entries
                .iter()
                .enumerate()
                .map(|(b_i, e)| {
                    let bank_num = (b_i + 1) as u32;
                    let bank_label = format!("Bank_{bank_num:03}");
                    let ml_bank_dir = ml_pak_dir.join(&bank_label);
                    let has_ml = ml_bank_dir.is_dir()
                        && fs::read_dir(&ml_bank_dir)
                            .map(|mut rd| rd.next().is_some())
                            .unwrap_or(false);
                    AudioSfxBankDto {
                        bank_index_1based: bank_num,
                        official_name: bank_label,
                        community_name: sfx_bank_description(pak_name, bank_num)
                            .map(|s| s.to_string()),
                        offset: e.offset,
                        pcm_len: e.length,
                        has_modloader_override: has_ml,
                    }
                })
                .collect();

            sfx_archives.push(AudioSfxArchiveDto {
                pak_index: idx as u8,
                name: pak_name.clone(),
                description: sfx_archive_description(pak_name).map(|s| s.to_string()),
                file_path: sfx_path.display().to_string(),
                file_size,
                bank_count: banks.len(),
                banks,
            });
        }
    }

    // 2. Scan Stream archives via TrakLkup.dat + StrmPaks.dat
    if let Ok((strm_names, trak_lkup, _)) = load_stream_lookup(&gta_root) {
        let mut by_pak: HashMap<u8, Vec<LookupEntry>> = HashMap::new();
        for e in trak_lkup {
            by_pak.entry(e.pak_index).or_default().push(e);
        }

        for (idx, strm_name) in strm_names.iter().enumerate() {
            if strm_name.is_empty() {
                continue;
            }
            let Some(strm_path) =
                resolve_audio_subpath(&gta_root, &["audio", "streams", strm_name])
            else {
                continue;
            };
            let file_size = fs::metadata(&strm_path).map(|m| m.len()).unwrap_or(0);
            let mut entries = by_pak.remove(&(idx as u8)).unwrap_or_default();
            entries.sort_by_key(|e| e.offset);

            let tracks: Vec<AudioStreamTrackDto> = entries
                .iter()
                .enumerate()
                .map(|(t_i, e)| {
                    let track_num = (t_i + 1) as u32;
                    let ml_path = stream_modloader_track_path(&gta_root, strm_name, track_num);
                    AudioStreamTrackDto {
                        track_index_1based: track_num,
                        official_name: format!("Track_{track_num:03}.ogg"),
                        community_name: stream_track_description(strm_name, track_num),
                        offset: e.offset,
                        ogg_len: e.length,
                        modloader_override_path: ml_path
                            .is_file()
                            .then(|| ml_path.display().to_string()),
                    }
                })
                .collect();

            stream_archives.push(AudioStreamArchiveDto {
                pak_index: idx as u8,
                name: strm_name.clone(),
                description: stream_archive_description(strm_name),
                file_path: strm_path.display().to_string(),
                file_size,
                track_count: tracks.len(),
                tracks,
            });
        }
    }

    let audio_found = !sfx_archives.is_empty() || !stream_archives.is_empty();
    Ok(AudioLibraryCatalogDto {
        gta_root: Some(root_str),
        audio_found,
        ffmpeg_available,
        sfx_archives,
        stream_archives,
    })
}

/// Lazily inspect a single SFX bank's 4804-byte header and list all sounds inside it.
#[tauri::command]
pub fn audio_list_sfx_bank(
    archive_name: String,
    bank_index_1based: u32,
    cat_state: State<'_, CatalogState>,
) -> Result<Vec<AudioSfxSoundDto>, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let (_pak_idx, sfx_path, _lkup_path, bank_entry) =
        resolve_sfx_bank_location(&gta_root, &archive_name, bank_index_1based)?;
    let sounds = read_sfx_bank_header(&sfx_path, bank_entry.offset, bank_entry.length)?;

    Ok(sounds
        .into_iter()
        .map(|s| {
            let num = (s.index + 1) as u32;
            let ml_path = sfx_modloader_sound_path(&gta_root, &archive_name, bank_index_1based, num);
            AudioSfxSoundDto {
                sound_index_1based: num,
                official_name: format!("sound_{num:03}.wav"),
                community_name: sfx_sound_description(&archive_name, bank_index_1based, num)
                    .map(|x| x.to_string()),
                sample_rate: s.sample_rate,
                byte_len: s.byte_len,
                duration_secs: s.duration_secs,
                loop_offset: s.loop_offset,
                headroom: s.headroom,
                modloader_override_path: ml_path.is_file().then(|| ml_path.display().to_string()),
            }
        })
        .collect())
}

/// Binary IPC: return a playable RIFF WAV (16-bit signed LE Mono) for an SFX sound.
#[tauri::command]
pub fn audio_get_sfx_sound_wav(
    archive_name: String,
    bank_index_1based: u32,
    sound_index_1based: u32,
    cat_state: State<'_, CatalogState>,
) -> Result<Response, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let (_pak_idx, sfx_path, _lkup_path, bank_entry) =
        resolve_sfx_bank_location(&gta_root, &archive_name, bank_index_1based)?;
    let s_idx = sound_index_1based
        .checked_sub(1)
        .ok_or_else(|| "Índice de som inválido.".to_string())? as usize;
    let (pcm, meta) = read_sfx_sound_pcm(&sfx_path, bank_entry.offset, bank_entry.length, s_idx)?;
    let wav = encode_wav_pcm16_mono(&pcm, meta.sample_rate);
    Ok(Response::new(wav))
}

/// Binary IPC: return decrypted Ogg Vorbis bytes for a Stream track.
#[tauri::command]
pub fn audio_get_stream_track_ogg(
    stream_name: String,
    track_index_1based: u32,
    cat_state: State<'_, CatalogState>,
) -> Result<Response, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let (_pak_idx, stream_path, _lkup_path, track_entry) =
        resolve_stream_track_location(&gta_root, &stream_name, track_index_1based)?;
    let ogg = extract_stream_track_ogg(&stream_path, track_entry.offset, track_entry.length)?;
    Ok(Response::new(ogg))
}

/// Export any SFX sound (`.wav`) or Stream track (`.ogg`) to a chosen disk path.
#[tauri::command]
pub fn audio_export_item(
    kind: String,
    archive_name: String,
    bank_or_track_1based: u32,
    sound_1based: Option<u32>,
    dest_path: String,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let dest = PathBuf::from(&dest_path);

    if kind == "sfx" {
        let s_num = sound_1based.ok_or_else(|| "Índice do som SFX não informado.".to_string())?;
        let (_pak_idx, sfx_path, _lkup_path, bank_entry) =
            resolve_sfx_bank_location(&gta_root, &archive_name, bank_or_track_1based)?;
        let (pcm, meta) = read_sfx_sound_pcm(
            &sfx_path,
            bank_entry.offset,
            bank_entry.length,
            (s_num - 1) as usize,
        )?;
        let wav = encode_wav_pcm16_mono(&pcm, meta.sample_rate);
        fs::write(&dest, &wav).map_err(|e| format!("Falha ao exportar WAV: {e}"))?;
        let summary = format!(
            "Exportado {archive_name}/Bank_{bank_or_track_1based:03}/sound_{s_num:03}.wav ({} Hz)",
            meta.sample_rate
        );
        record_change(
            Some(&gta_root.display().to_string()),
            "audio",
            "Exportar Áudio SFX",
            summary.clone(),
            None,
            false,
            vec![make_file_target(&dest)],
        );
        Ok(summary)
    } else {
        let (_pak_idx, stream_path, _lkup_path, track_entry) =
            resolve_stream_track_location(&gta_root, &archive_name, bank_or_track_1based)?;
        let ogg = extract_stream_track_ogg(&stream_path, track_entry.offset, track_entry.length)?;
        fs::write(&dest, &ogg).map_err(|e| format!("Falha ao exportar OGG: {e}"))?;
        let summary = format!("Exportado streams/{archive_name}/Track_{bank_or_track_1based:03}.ogg");
        record_change(
            Some(&gta_root.display().to_string()),
            "audio",
            "Exportar Áudio Stream",
            summary.clone(),
            None,
            false,
            vec![make_file_target(&dest)],
        );
        Ok(summary)
    }
}

/// Convert ANY external audio file (MP3, WAV, OGG, FLAC, M4A, AAC, WMA, OPUS, etc.) into the exact
/// GTA SA target format (SFX -> 16-bit PCM Mono WAV; Stream -> Stereo Ogg Vorbis) and stage for preview.
#[tauri::command]
pub async fn audio_prepare_import(
    kind: String,
    archive_name: String,
    bank_or_track_1based: u32,
    sound_1based: Option<u32>,
    source_path: String,
    target_sample_rate: Option<u16>,
    audio_state: State<'_, AudioState>,
    cat_state: State<'_, CatalogState>,
) -> Result<PreparedAudioImportDto, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let pak_index = if kind == "sfx" {
        let (pak_idx, _, _, _) =
            resolve_sfx_bank_location(&gta_root, &archive_name, bank_or_track_1based)?;
        pak_idx
    } else {
        let (pak_idx, _, _, _) =
            resolve_stream_track_location(&gta_root, &archive_name, bank_or_track_1based)?;
        pak_idx
    };

    let src_clone = source_path.clone();
    let kind_clone = kind.clone();
    let source_file_name = Path::new(&source_path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| source_path.clone());

    let (pending, dto) = tauri::async_runtime::spawn_blocking(move || -> Result<(PendingAudioImport, PreparedAudioImportDto), String> {
        let src_p = Path::new(&src_clone);
        let mut warnings = Vec::new();

        if kind_clone == "sfx" {
            let conv = convert_any_audio_to_sfx_pcm_mono(src_p, target_sample_rate)?;
            if conv.source_channels > 1 {
                warnings.push(format!(
                    "Áudio original tinha {} canais (estéreo) — mixado automaticamente para MONO (obrigatório em SFX do GTA SA).",
                    conv.source_channels
                ));
            }
            if conv.pcm_bytes.len() > SFX_MAX_SOUND_BYTES {
                return Err(format!(
                    "O áudio convertido tem {:.2} MB (máximo suportado pelo GTA SA para um SFX é 10 MB).",
                    conv.pcm_bytes.len() as f64 / (1024.0 * 1024.0)
                ));
            }
            let byte_len = conv.pcm_bytes.len();
            let pending = PendingAudioImport {
                kind: "sfx".into(),
                archive_name: archive_name.clone(),
                pak_index,
                bank_or_track_1based,
                sound_1based,
                source_path: src_clone,
                pcm_bytes: Some(conv.pcm_bytes),
                preview_bytes: conv.wav_bytes,
                sample_rate: conv.sample_rate as u32,
                channels: 1,
                duration_secs: conv.duration_secs,
                converter_used: conv.converter_used.clone(),
            };
            let dto = PreparedAudioImportDto {
                kind: "sfx".into(),
                archive_name,
                bank_or_track_1based,
                sound_1based,
                source_file_name,
                target_format_label: format!("WAV PCM 16-bit Mono · {} Hz", conv.sample_rate),
                sample_rate: conv.sample_rate as u32,
                channels: 1,
                byte_len,
                duration_secs: conv.duration_secs,
                converter_used: conv.converter_used,
                mime_type: "audio/wav".into(),
                warnings,
            };
            Ok((pending, dto))
        } else {
            let conv = convert_any_audio_to_stream_stereo_ogg(src_p)?;
            if conv.was_reencoded {
                warnings.push(
                    "Convertido automaticamente para Ogg Vorbis Estéreo (2 canais — obrigatório para Streams/Rádios do GTA SA).".into(),
                );
            }
            let byte_len = conv.ogg_bytes.len();
            let pending = PendingAudioImport {
                kind: "stream".into(),
                archive_name: archive_name.clone(),
                pak_index,
                bank_or_track_1based,
                sound_1based: None,
                source_path: src_clone,
                pcm_bytes: None,
                preview_bytes: conv.ogg_bytes,
                sample_rate: conv.sample_rate,
                channels: conv.channels,
                duration_secs: 0.0,
                converter_used: conv.converter_used.clone(),
            };
            let dto = PreparedAudioImportDto {
                kind: "stream".into(),
                archive_name,
                bank_or_track_1based,
                sound_1based: None,
                source_file_name,
                target_format_label: format!(
                    "Ogg Vorbis Estéreo · {} Hz ({} canais)",
                    conv.sample_rate, conv.channels
                ),
                sample_rate: conv.sample_rate,
                channels: conv.channels,
                byte_len,
                duration_secs: 0.0,
                converter_used: conv.converter_used,
                mime_type: "audio/ogg".into(),
                warnings,
            };
            Ok((pending, dto))
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut guard = audio_state
        .pending_import
        .lock()
        .map_err(|e| e.to_string())?;
    *guard = Some(pending);
    Ok(dto)
}

/// Binary IPC: stream the converted pending import audio so the user can preview before saving.
#[tauri::command]
pub fn audio_get_prepared_preview(audio_state: State<'_, AudioState>) -> Result<Response, String> {
    let guard = audio_state
        .pending_import
        .lock()
        .map_err(|e| e.to_string())?;
    let pending = guard
        .as_ref()
        .ok_or_else(|| "Nenhum áudio importado em preparação.".to_string())?;
    Ok(Response::new(pending.preview_bytes.clone()))
}

/// Apply the prepared converted audio directly into the GTA SA game files (`audio/SFX/*` + `BankLkup.dat`,
/// or `audio/streams/*` + `TrakLkup.dat`), with automatic `.bak` backups.
#[tauri::command]
pub async fn audio_apply_import_to_game(
    audio_state: State<'_, AudioState>,
    cat_state: State<'_, CatalogState>,
) -> Result<String, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let pending = {
        let guard = audio_state
            .pending_import
            .lock()
            .map_err(|e| e.to_string())?;
        guard
            .clone()
            .ok_or_else(|| "Nenhum áudio convertido pronto para aplicar.".to_string())?
    };

    let root_clone = gta_root.clone();
    let pending_clone = pending.clone();

    let (summary, target_path, lkup_path) = tauri::async_runtime::spawn_blocking(move || -> Result<(String, PathBuf, PathBuf), String> {
        if pending_clone.kind == "sfx" {
            let sound_1based = pending_clone
                .sound_1based
                .ok_or_else(|| "Índice do som SFX ausente.".to_string())?;
            let pcm = pending_clone
                .pcm_bytes
                .as_deref()
                .ok_or_else(|| "Dados PCM ausentes.".to_string())?;
            let (pak_idx, sfx_path, bank_lkup_path, _) = resolve_sfx_bank_location(
                &root_clone,
                &pending_clone.archive_name,
                pending_clone.bank_or_track_1based,
            )?;
            let root_s = root_clone.display().to_string();
            before_write_file(Some(&root_s), &sfx_path)?;
            before_write_file(Some(&root_s), &bank_lkup_path)?;
            replace_sfx_sound_in_archive(
                &sfx_path,
                &bank_lkup_path,
                pak_idx,
                (pending_clone.bank_or_track_1based - 1) as usize,
                (sound_1based - 1) as usize,
                pcm,
                pending_clone.sample_rate as u16,
            )?;
            let summary = format!(
                "Substituído {}/Bank_{:03}/sound_{:03}.wav direto no jogo ({} Hz Mono, backup .bak garantido)!",
                pending_clone.archive_name,
                pending_clone.bank_or_track_1based,
                sound_1based,
                pending_clone.sample_rate
            );
            Ok((summary, sfx_path, bank_lkup_path))
        } else {
            let (pak_idx, stream_path, trak_lkup_path, _) = resolve_stream_track_location(
                &root_clone,
                &pending_clone.archive_name,
                pending_clone.bank_or_track_1based,
            )?;
            let root_s = root_clone.display().to_string();
            before_write_file(Some(&root_s), &stream_path)?;
            before_write_file(Some(&root_s), &trak_lkup_path)?;
            replace_stream_track_in_archive(
                &stream_path,
                &trak_lkup_path,
                pak_idx,
                (pending_clone.bank_or_track_1based - 1) as usize,
                &pending_clone.preview_bytes,
            )?;
            let summary = format!(
                "Substituída faixa streams/{}/Track_{:03}.ogg direto no jogo (Ogg Vorbis Estéreo, backup .bak garantido)!",
                pending_clone.archive_name,
                pending_clone.bank_or_track_1based
            );
            Ok((summary, stream_path, trak_lkup_path))
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    record_change(
        Some(&gta_root.display().to_string()),
        "audio",
        if pending.kind == "sfx" {
            "Importar Áudio SFX no Jogo"
        } else {
            "Importar Stream no Jogo"
        },
        summary.clone(),
        Some(format!(
            "Origem: {} · {}",
            pending.source_path, pending.converter_used
        )),
        false,
        vec![make_file_target(&target_path), make_file_target(&lkup_path)],
    );

    Ok(summary)
}

/// Save the prepared converted audio into `modloader/gta-studio/audio/...` following official ModLoader
/// `std.bank` rules (`SFX/<PAK>/Bank_XXX/sound_YYY.wav` or `streams/<STREAM>/Track_XXX.ogg`) without touching game files!
#[tauri::command]
pub fn audio_apply_import_to_modloader(
    audio_state: State<'_, AudioState>,
    cat_state: State<'_, CatalogState>,
) -> Result<ModLoaderSaveResult, String> {
    let gta_root = require_gta_root(&cat_state)?;
    let pending = {
        let guard = audio_state
            .pending_import
            .lock()
            .map_err(|e| e.to_string())?;
        guard
            .clone()
            .ok_or_else(|| "Nenhum áudio convertido pronto para salvar no ModLoader.".to_string())?
    };

    let dest = if pending.kind == "sfx" {
        let sound_1based = pending
            .sound_1based
            .ok_or_else(|| "Índice do som SFX ausente.".to_string())?;
        sfx_modloader_sound_path(
            &gta_root,
            &pending.archive_name,
            pending.bank_or_track_1based,
            sound_1based,
        )
    } else {
        stream_modloader_track_path(&gta_root, &pending.archive_name, pending.bank_or_track_1based)
    };

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta no ModLoader: {e}"))?;
    }
    fs::write(&dest, &pending.preview_bytes)
        .map_err(|e| format!("Falha ao gravar áudio no ModLoader: {e}"))?;

    let saved_rel = dest
        .strip_prefix(&gta_root)
        .ok()
        .map(|r| r.display().to_string().replace('\\', "/"))
        .unwrap_or_else(|| dest.display().to_string());
    let summary = format!("Áudio salvo no ModLoader: {saved_rel}");
    let root_str = gta_root.display().to_string();

    record_change(
        Some(&root_str),
        "audio",
        if pending.kind == "sfx" {
            "Salvar Áudio SFX no ModLoader"
        } else {
            "Salvar Stream no ModLoader"
        },
        summary.clone(),
        Some(format!(
            "Origem: {} · {}",
            pending.source_path, pending.converter_used
        )),
        true,
        vec![make_file_target(&dest)],
    );

    Ok(ModLoaderSaveResult {
        saved_files: vec![saved_rel],
        summary,
        modloader_installed: is_modloader_installed(&gta_root),
        gta_root: root_str,
    })
}
