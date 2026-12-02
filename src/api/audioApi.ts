import { invoke } from "@tauri-apps/api/core";
import type { ModLoaderSaveResult } from "./modloaderApi";

export interface AudioSfxBank {
  bank_index_1based: number;
  official_name: string;
  community_name: string | null;
  offset: number;
  pcm_len: number;
  has_modloader_override: boolean;
}

export interface AudioSfxArchive {
  pak_index: number;
  name: string;
  description: string | null;
  file_path: string;
  file_size: number;
  bank_count: number;
  banks: AudioSfxBank[];
}

export interface AudioSfxSound {
  sound_index_1based: number;
  official_name: string;
  community_name: string | null;
  sample_rate: number;
  byte_len: number;
  duration_secs: number;
  loop_offset: number;
  headroom: number;
  modloader_override_path: string | null;
}

export interface AudioStreamTrack {
  track_index_1based: number;
  official_name: string;
  community_name: string | null;
  offset: number;
  ogg_len: number;
  modloader_override_path: string | null;
}

export interface AudioStreamArchive {
  pak_index: number;
  name: string;
  description: string | null;
  file_path: string;
  file_size: number;
  track_count: number;
  tracks: AudioStreamTrack[];
}

export interface AudioLibraryCatalog {
  gta_root: string | null;
  audio_found: boolean;
  ffmpeg_available: boolean;
  sfx_archives: AudioSfxArchive[];
  stream_archives: AudioStreamArchive[];
}

export interface PreparedAudioImport {
  kind: "sfx" | "stream" | string;
  archive_name: string;
  bank_or_track_1based: number;
  sound_1based: number | null;
  source_file_name: string;
  target_format_label: string;
  sample_rate: number;
  channels: number;
  byte_len: number;
  duration_secs: number;
  converter_used: string;
  mime_type: string;
  warnings: string[];
}

export const audioApi = {
  scanLibrary: () => invoke<AudioLibraryCatalog>("audio_scan_library"),
  listSfxBank: (archiveName: string, bankIndex1based: number) =>
    invoke<AudioSfxSound[]>("audio_list_sfx_bank", {
      archiveName,
      bankIndex1based,
    }),
  getSfxSoundWav: (
    archiveName: string,
    bankIndex1based: number,
    soundIndex1based: number,
  ) =>
    invoke<ArrayBuffer>("audio_get_sfx_sound_wav", {
      archiveName,
      bankIndex1based,
      soundIndex1based,
    }),
  getStreamTrackOgg: (streamName: string, trackIndex1based: number) =>
    invoke<ArrayBuffer>("audio_get_stream_track_ogg", {
      streamName,
      trackIndex1based,
    }),
  exportItem: (params: {
    kind: "sfx" | "stream";
    archiveName: string;
    bankOrTrack1based: number;
    sound1based: number | null;
    destPath: string;
  }) => invoke<string>("audio_export_item", params),
  prepareImport: (params: {
    kind: "sfx" | "stream";
    archiveName: string;
    bankOrTrack1based: number;
    sound1based: number | null;
    sourcePath: string;
    targetSampleRate: number | null;
  }) => invoke<PreparedAudioImport>("audio_prepare_import", params),
  getPreparedPreview: () =>
    invoke<ArrayBuffer>("audio_get_prepared_preview"),
  applyImportToGame: () => invoke<string>("audio_apply_import_to_game"),
  applyImportToModLoader: () =>
    invoke<ModLoaderSaveResult>("audio_apply_import_to_modloader"),
};
