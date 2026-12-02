import { invoke } from "@tauri-apps/api/core";
import type {
  BatchSummary,
  ImgIntegrityReport,
  ImgState,
  ImgTxdInfo,
  ImgVanillaDiffReport,
  ImgVersion,
  MassBuildOptions,
  MassConvertOptions,
  MassExportOptions,
} from "../types/img";
import type { ChannelViewMode } from "../types/txd";

export const imgApi = {
  getState: () => invoke<ImgState | null>("get_img_state"),
  openImg: (path: string) => invoke<ImgState>("open_img", { path }),
  newImg: (path: string, version: ImgVersion) =>
    invoke<ImgState>("new_img", { path, version }),
  closeImg: () => invoke<void>("close_img"),
  addFiles: (paths: string[], replaceExisting: boolean) =>
    invoke<ImgState>("img_add_files", { paths, replaceExisting }),
  replaceEntry: (index: number, path: string) =>
    invoke<ImgState>("img_replace_entry", { index, path }),
  renameEntry: (index: number, newName: string) =>
    invoke<ImgState>("img_rename_entry", { index, newName }),
  removeEntries: (indices: number[]) =>
    invoke<ImgState>("img_remove_entries", { indices }),
  extractEntry: (index: number, destPath: string) =>
    invoke<void>("img_extract_entry", { index, destPath }),
  extractEntries: (indices: number[], destDir: string) =>
    invoke<number>("img_extract_entries", { indices, destDir }),
  checkIntegrity: () => invoke<ImgIntegrityReport>("img_check_integrity"),
  compareWithVanilla: (customManifestPath: string | null = null) =>
    invoke<ImgVanillaDiffReport>("img_compare_with_vanilla", {
      customManifestPath,
    }),
  createReferenceSnapshot: (sourcePath: string, outPath: string) =>
    invoke<string>("img_create_reference_snapshot", { sourcePath, outPath }),
  rebuild: () => invoke<[ImgState, ImgIntegrityReport]>("img_rebuild"),
  inspectTxdEntry: (entryIndex: number, tolerant: boolean) =>
    invoke<ImgTxdInfo>("img_inspect_txd_entry", { entryIndex, tolerant }),
  getTxdTextureRgba: async (
    entryIndex: number,
    texIndex: number,
    mipLevel: number,
    mode: ChannelViewMode,
  ): Promise<{ width: number; height: number; rgba: Uint8Array }> => {
    const raw = await invoke<ArrayBuffer>("img_get_txd_texture_rgba", {
      entryIndex,
      texIndex,
      mipLevel,
      mode,
    });
    const view = new DataView(raw);
    const width = view.getUint32(0, true);
    const height = view.getUint32(4, true);
    const rgba = new Uint8Array(raw, 8);
    return { width, height, rgba };
  },
  batchMassExport: (options: MassExportOptions) =>
    invoke<BatchSummary>("batch_mass_export", { options }),
  batchMassConvert: (options: MassConvertOptions) =>
    invoke<BatchSummary>("batch_mass_convert", { options }),
  batchMassBuild: (options: MassBuildOptions) =>
    invoke<BatchSummary>("batch_mass_build", { options }),
};
