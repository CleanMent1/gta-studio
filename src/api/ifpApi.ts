import { invoke } from "@tauri-apps/api/core";
import type {
  IfpAnimation,
  IfpAnimSummary,
  IfpMergeResult,
  IfpState,
  IfpVersion,
  WeaponScene,
} from "../types/ifp";
import type { DecodedRgbaTexture } from "../types/viewport";

export const ifpApi = {
  getState: () => invoke<IfpState | null>("ifp_get_state"),
  getWeapon: () => invoke<WeaponScene | null>("ifp_get_weapon"),
  openFile: (path: string) => invoke<IfpState>("ifp_open_file", { path }),
  openFromImg: (entryIndex: number) =>
    invoke<IfpState>("ifp_open_from_img", { entryIndex }),
  openFromImgPath: (imgPath: string, entryName: string) =>
    invoke<IfpState>("ifp_open_from_img_path", { imgPath, entryName }),
  save: () => invoke<IfpState>("ifp_save"),
  saveAs: (path: string) => invoke<IfpState>("ifp_save_as", { path }),
  getAnimation: (animIndex: number) =>
    invoke<IfpAnimation>("ifp_get_animation", { animIndex }),
  renameAnimation: (animIndex: number, newName: string) =>
    invoke<IfpState>("ifp_rename_animation", { animIndex, newName }),
  duplicateAnimation: (animIndex: number, newName: string) =>
    invoke<IfpState>("ifp_duplicate_animation", { animIndex, newName }),
  deleteAnimation: (animIndex: number) =>
    invoke<IfpState>("ifp_delete_animation", { animIndex }),
  removeTransKeys: (animIndex: number) =>
    invoke<[IfpState, number]>("ifp_remove_trans_keys", { animIndex }),
  mergeFile: (path: string, replaceExisting: boolean) =>
    invoke<IfpMergeResult>("ifp_merge_file", { path, replaceExisting }),
  convertVersion: (version: IfpVersion) =>
    invoke<IfpState>("ifp_convert_version", { version }),
  loadWeaponFile: (path: string) =>
    invoke<WeaponScene>("ifp_load_weapon_file", { path }),
  loadWeaponFromImg: (entryIndex: number) =>
    invoke<WeaponScene>("ifp_load_weapon_from_img", { entryIndex }),
  loadWeaponByModel: (modelName: string, txdName: string) =>
    invoke<WeaponScene>("ifp_load_weapon_by_model", { modelName, txdName }),
  clearWeapon: () => invoke<void>("ifp_clear_weapon"),

  getWeaponTextureRgba: async (name: string): Promise<DecodedRgbaTexture> => {
    const raw = await invoke<ArrayBuffer>("ifp_get_weapon_texture_rgba", { name });
    const view = new DataView(raw);
    const width = view.getUint32(0, true);
    const height = view.getUint32(4, true);
    const hasAlpha = view.getUint8(8) !== 0;
    const rgba = new Uint8Array(raw, 9);
    return { width, height, hasAlpha, rgba };
  },

  peekAnimations: (params: {
    filePath?: string | null;
    imgPath?: string | null;
    entryName?: string | null;
  }) =>
    invoke<IfpAnimSummary[]>("ifp_peek_animations", {
      filePath: params.filePath ?? null,
      imgPath: params.imgPath ?? null,
      entryName: params.entryName ?? null,
    }),

  readAnimation: (params: {
    filePath?: string | null;
    imgPath?: string | null;
    entryName?: string | null;
    animName: string;
  }) =>
    invoke<IfpAnimation>("ifp_read_animation", {
      filePath: params.filePath ?? null,
      imgPath: params.imgPath ?? null,
      entryName: params.entryName ?? null,
      animName: params.animName,
    }),

  directorWriteBytes: async (path: string, bytes: Uint8Array): Promise<void> => {
    const CHUNK_SIZE = 2 * 1024 * 1024; // 2 MiB chunks keep WebView2 IPC fast & low-RAM for 3-10min videos
    if (bytes.byteLength <= CHUNK_SIZE) {
      await invoke<void>("director_write_bytes", { path, bytes: Array.from(bytes), append: false });
      return;
    }
    for (let offset = 0; offset < bytes.byteLength; offset += CHUNK_SIZE) {
      const end = Math.min(offset + CHUNK_SIZE, bytes.byteLength);
      const slice = bytes.subarray(offset, end);
      await invoke<void>("director_write_bytes", {
        path,
        bytes: Array.from(slice),
        append: offset > 0,
      });
    }
  },

  /** Start a frame-exact recording: FFmpeg encodes the JPEG frames pushed next at `fps`. */
  directorFramesBegin: (outputPath: string, fps: number) =>
    invoke<void>("director_frames_begin", { outputPath, fps }),

  /** Push one JPEG frame (sent as a raw binary IPC body). */
  directorFramesPush: (jpeg: Uint8Array) => invoke<void>("director_frames_push", jpeg),

  /** Finish (or cancel) the frame-exact recording. */
  directorFramesEnd: (cancel = false) =>
    invoke<{
      output_path?: string;
      format?: "mp4" | "webm";
      method?: string;
      file_size_bytes?: number;
      cancelled?: boolean;
    }>("director_frames_end", { cancel }),

  directorFinalizeVideo: (tempPath: string, finalPath: string, sourceMime: string) =>
    invoke<{
      output_path: string;
      format: "mp4" | "webm";
      method: string;
      source_mime: string;
      file_size_bytes: number;
    }>("director_finalize_video", { tempPath, finalPath, sourceMime }),

  directorReadText: (path: string) =>
    invoke<string>("director_read_text", { path }),

  exportAnim: (animIndex: number, format: "bvh" | "json", destPath: string, fps = 30) =>
    invoke<string>("ifp_export_anim", { animIndex, format, destPath, fps }),

  importAnim: (sourcePath: string, animName?: string | null, createNewIfp = false) =>
    invoke<IfpState>("ifp_import_anim", {
      sourcePath,
      animName: animName ?? null,
      createNewIfp,
    }),

  directorBridgeReply: (id: number, ok: boolean, data?: unknown, error?: string | null) =>
    invoke<void>("director_bridge_reply", {
      id,
      ok,
      data: data ?? null,
      error: error ?? null,
    }),
};
