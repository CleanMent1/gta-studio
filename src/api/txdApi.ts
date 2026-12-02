import { invoke } from "@tauri-apps/api/core";
import type {
  AddTextureInput,
  ChannelViewMode,
  DecodedRgba,
  GameVersionPreset,
  TxdState,
  UpdateTexturePropsInput,
} from "../types/txd";

export interface TxdOriginalDiff {
  /** "original" (stored before GTA Studio's first change), "disco" (game file never changed),
   * "criado" (file did not exist in the game) or "nenhum" (no source file). */
  reference: "original" | "disco" | "criado" | "nenhum";
  /** Lower-case names of textures that differ from the reference. */
  changed: string[];
  added: string[];
  removed: string[];
}

export const txdApi = {
  getVersionPresets: () => invoke<GameVersionPreset[]>("get_version_presets"),
  getState: () => invoke<TxdState | null>("get_txd_state"),
  newTxd: (platformId: number, rwVersion: string) =>
    invoke<TxdState>("new_txd", { platformId, rwVersion }),
  openTxd: (path: string, tolerantBlockLengths: boolean) =>
    invoke<TxdState>("open_txd", { path, tolerantBlockLengths }),
  openTxdFromImg: (entryIndex: number, tolerantBlockLengths: boolean) =>
    invoke<TxdState>("open_txd_from_img", { entryIndex, tolerantBlockLengths }),
  saveTxd: () => invoke<TxdState>("save_txd"),
  saveTxdAs: (path: string) => invoke<TxdState>("save_txd_as", { path }),
  closeTxd: () => invoke<void>("close_txd"),

  /** Fetches raw binary `[width_u32, height_u32, rgba...]` directly over Tauri v2 binary IPC. */
  getTextureRgba: async (
    index: number,
    mipLevel: number,
    viewMode: ChannelViewMode,
  ): Promise<DecodedRgba> => {
    const buffer = await invoke<ArrayBuffer>("get_texture_rgba", {
      index,
      mipLevel,
      viewMode,
    });
    const view = new DataView(buffer);
    const width = view.getUint32(0, true);
    const height = view.getUint32(4, true);
    const rgba = new Uint8ClampedArray(buffer, 8, width * height * 4);
    return { width, height, rgba };
  },

  addTexture: (input: AddTextureInput) =>
    invoke<TxdState>("add_texture", { input }),
  replaceTextureImage: (
    index: number,
    path: string,
    channelMode: "full" | "rgb" | "alpha",
  ) =>
    invoke<TxdState>("replace_texture_image", { index, path, channelMode }),
  removeTexture: (index: number) =>
    invoke<TxdState>("remove_texture", { index }),
  duplicateTexture: (index: number) =>
    invoke<TxdState>("duplicate_texture", { index }),
  reorderTexture: (fromIndex: number, toIndex: number) =>
    invoke<TxdState>("reorder_texture", { fromIndex, toIndex }),
  resizeTexture: (index: number, width: number, height: number) =>
    invoke<TxdState>("resize_texture", { index, width, height }),
  flipTextureVertical: (index: number) =>
    invoke<TxdState>("flip_texture_vertical", { index }),
  updateTextureProperties: (input: UpdateTexturePropsInput) =>
    invoke<TxdState>("update_texture_properties", { input }),
  generateMipmaps: (index: number, maxLevels?: number | null) =>
    invoke<TxdState>("generate_mipmaps", { index, maxLevels: maxLevels ?? null }),
  clearMipmaps: (index: number) => invoke<TxdState>("clear_mipmaps", { index }),
  generateAllMipmaps: (suggestedOnly: boolean, maxLevels?: number | null) =>
    invoke<TxdState>("generate_all_mipmaps", {
      suggestedOnly,
      maxLevels: maxLevels ?? null,
    }),
  clearAllMipmaps: () => invoke<TxdState>("clear_all_mipmaps"),
  compressAllTextures: (preferDxt5ForAlpha: boolean) =>
    invoke<TxdState>("compress_all_textures", { preferDxt5ForAlpha }),
  decompressAllTextures: () => invoke<TxdState>("decompress_all_textures"),
  zmodelerRenameAlphas: () => invoke<TxdState>("zmodeler_rename_alphas"),
  setTxdVersion: (platformId: number, rwVersion: string) =>
    invoke<TxdState>("set_txd_version", { platformId, rwVersion }),
  exportTexture: (
    index: number,
    path: string,
    channelMode: "full" | "alpha",
  ) => invoke<void>("export_texture", { index, path, channelMode }),
  exportAllTextures: (dirPath: string, formatExt: string) =>
    invoke<number>("export_all_textures", { dirPath, formatExt }),
  /** Which textures differ from the game's own version of this TXD. */
  originalDiff: () => invoke<TxdOriginalDiff>("txd_original_diff"),
  /** Put back the game's version of one texture (undoable; Save writes it). */
  restoreTextureOriginal: (name: string) =>
    invoke<TxdState>("txd_restore_texture_original", { name }),
  /** Replace the whole open TXD by the game's version (undoable; Save writes it). */
  restoreAllOriginal: () => invoke<TxdState>("txd_restore_all_original"),
  undo: () => invoke<TxdState>("undo"),
  redo: () => invoke<TxdState>("redo"),
};
