import { invoke } from "@tauri-apps/api/core";
import type { TxdState } from "../types/txd";
import type { DecodedRgbaTexture, ViewportScene } from "../types/viewport";

export const viewportApi = {
  getScene: () => invoke<ViewportScene>("viewport_get_scene"),
  loadDffFile: (path: string) =>
    invoke<ViewportScene>("viewport_load_dff_file", { path }),
  loadDffFromImg: (entryIndex: number) =>
    invoke<ViewportScene>("viewport_load_dff_from_img", { entryIndex }),
  attachTxdFile: (path: string) =>
    invoke<ViewportScene>("viewport_attach_txd_file", { path }),
  /** Remove a TXD (attached or auto-resolved) from the viewport model. */
  detachTxd: (label: string) => invoke<ViewportScene>("viewport_detach_txd", { label }),
  syncEditorTxd: () => invoke<ViewportScene>("viewport_sync_editor_txd"),
  /** Open one of the model's TXD sources in the TXD editor, linked to its file or IMG entry. */
  openTxdSourceInEditor: (label: string) =>
    invoke<TxdState>("viewport_open_txd_source_in_editor", { label }),
  loadColFile: (path: string) =>
    invoke<ViewportScene>("viewport_load_col_file", { path }),
  loadColFromImg: (entryIndex: number) =>
    invoke<ViewportScene>("viewport_load_col_from_img", { entryIndex }),
  clearCol: () => invoke<ViewportScene>("viewport_clear_col"),

  getTextureRgba: async (name: string): Promise<DecodedRgbaTexture> => {
    const raw = await invoke<ArrayBuffer>("viewport_get_texture_rgba", { name });
    const view = new DataView(raw);
    const width = view.getUint32(0, true);
    const height = view.getUint32(4, true);
    const hasAlpha = view.getUint8(8) !== 0;
    const rgba = new Uint8Array(raw, 9);
    return { width, height, hasAlpha, rgba };
  },
};
