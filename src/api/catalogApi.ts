import { invoke } from "@tauri-apps/api/core";
import type {
  DecompiledIpl,
  DffCheckReport,
  GameCatalog,
  TxdRelationInfo,
} from "../types/catalog";

export const catalogApi = {
  getState: () => invoke<GameCatalog>("get_catalog_state"),
  loadGtaFolder: (path: string) =>
    invoke<GameCatalog>("load_gta_folder", { path }),
  resetOffline: () => invoke<GameCatalog>("reset_catalog_offline"),
  resolveTxdRelations: (txdName: string) =>
    invoke<TxdRelationInfo>("resolve_txd_relations", { txdName }),
  dffCheckFile: (dffPath: string) =>
    invoke<DffCheckReport>("dff_check_file", { dffPath }),
  dffCheckImgEntry: (entryIndex: number) =>
    invoke<DffCheckReport>("dff_check_img_entry", { entryIndex }),
  dffFlipUvs: (dffPath: string, outPath: string) =>
    invoke<number>("dff_flip_uvs", { dffPath, outPath }),
  decompileIplFile: (path: string) =>
    invoke<DecompiledIpl>("decompile_ipl_file", { path }),
  decompileIplFromImg: (entryIndex: number) =>
    invoke<DecompiledIpl>("decompile_ipl_from_img", { entryIndex }),
  saveTextFile: (path: string, content: string) =>
    invoke<void>("save_text_file", { path, content }),
};
