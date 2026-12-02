import { invoke } from "@tauri-apps/api/core";

export interface ArtCraftInfo {
  found: boolean;
  exe_path: string | null;
  exe_name: string | null;
}

export interface ArtCraftLaunchResult {
  exe_path: string;
  exe_name: string;
  temp_png_path: string;
  texture_name: string;
  initial_mtime_ms: number;
}

export interface ArtCraftFileStatus {
  exists: boolean;
  modified: boolean;
  mtime_ms: number;
  size_bytes: number;
}

export interface ArtCraftDecodedRgba {
  width: number;
  height: number;
  rgba: Uint8Array | Uint8ClampedArray;
}

const ARTCRAFT_EXE_STORAGE_KEY = "gta_studio_artcraft_exe";

export const artcraftApi = {
  getSavedCustomExe: (): string | null =>
    localStorage.getItem(ARTCRAFT_EXE_STORAGE_KEY),

  setSavedCustomExe: (path: string | null) => {
    if (path) localStorage.setItem(ARTCRAFT_EXE_STORAGE_KEY, path);
    else localStorage.removeItem(ARTCRAFT_EXE_STORAGE_KEY);
  },

  detect: (customExe?: string | null) =>
    invoke<ArtCraftInfo>("artcraft_detect", {
      customExe: customExe ?? artcraftApi.getSavedCustomExe(),
    }),

  openTxdTexture: (index: number, customExe?: string | null) =>
    invoke<ArtCraftLaunchResult>("artcraft_open_txd_texture", {
      index,
      customExe: customExe ?? artcraftApi.getSavedCustomExe(),
    }),

  openImgTexture: (
    entryIndex: number,
    texIndex: number,
    customExe?: string | null,
  ) =>
    invoke<ArtCraftLaunchResult>("artcraft_open_img_texture", {
      entryIndex,
      texIndex,
      customExe: customExe ?? artcraftApi.getSavedCustomExe(),
    }),

  reloadImgTexture: (entryIndex: number, texIndex: number, pngPath: string) =>
    invoke<string>("artcraft_reload_img_texture", {
      entryIndex,
      texIndex,
      pngPath,
    }),

  /** Saves the edit as a loose `.txd` in `modloader/gta-studio/`, leaving the IMG untouched. */
  saveImgTextureToModLoader: (entryIndex: number, texIndex: number, pngPath: string) =>
    invoke<string>("artcraft_save_img_texture_to_modloader", {
      entryIndex,
      texIndex,
      pngPath,
    }),

  pollFileStatus: (pngPath: string, sinceMtimeMs: number) =>
    invoke<ArtCraftFileStatus>("artcraft_poll_file_status", {
      pngPath,
      sinceMtimeMs,
    }),

  readPngRgba: async (pngPath: string): Promise<ArtCraftDecodedRgba> => {
    const buf = await invoke<ArrayBuffer>("artcraft_read_png_rgba", { pngPath });
    const view = new DataView(buf);
    const width = view.getUint32(0, true);
    const height = view.getUint32(4, true);
    const rgba = new Uint8Array(buf, 8);
    return { width, height, rgba };
  },
};
