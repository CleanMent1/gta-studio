import { invoke } from "@tauri-apps/api/core";
import type { GameCatalog } from "../types/catalog";
import type {
  MapFilesCatalog,
  MapInstance,
  MapIplSource,
  TimecycData,
} from "../types/map";
import type { ColModel } from "../types/viewport";

export const mapApi = {
  listFiles: () => invoke<MapFilesCatalog>("map_list_files"),
  getTimecyc: () => invoke<TimecycData>("map_get_timecyc"),
  getModelCollisions: (modelNames: string[]) =>
    invoke<Record<string, ColModel>>("map_get_model_collisions", { modelNames }),
  loadIpls: (sources: MapIplSource[]) =>
    invoke<MapInstance[]>("map_load_ipls", { sources }),
  saveIpl: (source: MapIplSource, instances: MapInstance[]) =>
    invoke<string>("map_save_ipl", { source, instances }),
  updateIdeModel: (params: {
    ideRelPath: string;
    modelId: number;
    modelName: string;
    txdName: string;
    drawDistance: number;
    flags: number;
    timeOn: number | null;
    timeOff: number | null;
  }) => invoke<GameCatalog>("map_update_ide_model", params),

  /** TXD / DFF / IDE / IPL / COL files of every ModLoader mod folder. */
  listModLoaderAssets: () => invoke<ModLoaderBrowse>("map_list_modloader_assets"),
  /** Objects defined by an `.ide` file, with matching ModLoader `.dff` / `.txd` paths. */
  inspectModLoaderIde: (path: string) =>
    invoke<IdeObjectEntry[]>("map_inspect_modloader_ide", { path }),
  /** Read-only texture thumbnails of a `.txd` file on disk. */
  previewTxdFile: async (path: string, maxDim = 128): Promise<TxdFilePreview> => {
    const raw = await invoke<ArrayBuffer>("map_preview_txd_file", { path, maxDim });
    const view = new DataView(raw);
    const jsonLen = view.getUint32(0, true);
    const header = JSON.parse(
      new TextDecoder("utf-8").decode(new Uint8Array(raw, 4, jsonLen))
    ) as Omit<TxdFilePreview, "textures"> & { textures: Omit<TxdFilePreviewTexture, "rgba">[] };
    let offset = 4 + jsonLen;
    const textures = header.textures.map((t) => {
      const rgba = new Uint8ClampedArray(raw, offset, t.byte_len);
      offset += t.byte_len;
      return { ...t, rgba };
    });
    return { ...header, textures };
  },
};

export interface ModLoaderAssetFile {
  rel_path: string;
  abs_path: string;
  file_name: string;
  kind: "txd" | "dff" | "ide" | "ipl" | "col" | "img";
  size_bytes: number;
  /** modloader.ini ignores this file's mod: the game does not load it. */
  ignored: boolean;
  priority: number;
}

export interface ModLoaderBrowse {
  modloader_dir: string | null;
  profile_note: string;
  mods: { name: string; ignored: boolean; files: ModLoaderAssetFile[] }[];
  totals: Record<string, number>;
}

export interface IdeObjectEntry {
  section: string;
  id: number;
  model_name: string;
  txd_name: string;
  draw_distance: number | null;
  /** Loose ModLoader files (openable directly). */
  dff_path: string | null;
  txd_path: string | null;
  /** Where the game reads them from: a file or "<archive.img>::<entry>". */
  dff_location: string | null;
  txd_location: string | null;
  dff_mod: string | null;
}

export interface TxdFilePreviewTexture {
  name: string;
  width: number;
  height: number;
  original_width: number;
  original_height: number;
  has_alpha: boolean;
  format: string;
  mip_count: number;
  byte_len: number;
  rgba: Uint8ClampedArray;
}

export interface TxdFilePreview {
  file_name: string;
  texture_count: number;
  textures: TxdFilePreviewTexture[];
}
