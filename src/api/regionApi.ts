import { invoke } from "@tauri-apps/api/core";
import type { TxdState } from "../types/txd";
import type {
  DecodedRgbaTexture,
  DffClump,
  ViewportScene,
} from "../types/viewport";

interface PreviewTexMeta {
  name: string;
  width: number;
  height: number;
  has_alpha: boolean;
  byte_len: number;
}

interface PreviewHeaderJson {
  clump: DffClump;
  textures: PreviewTexMeta[];
}

export interface ModelPreviewBundle {
  clump: DffClump;
  textures: Map<string, DecodedRgbaTexture>;
}

export interface DffBoundsSummary {
  size_x: number;
  size_y: number;
  size_z: number;
  footprint_area: number;
  surface_area: number;
  max_dim: number;
}

export interface ModLoaderModelOverride {
  mod_folder: string;
  dff_path: string | null;
  txd_path: string | null;
}

const textDecoder = new TextDecoder("utf-8");

export const regionApi = {
  /**
   * Fetch DFF geometry + downscaled (<=128px) TXD textures in a single zero-Base64 binary IPC call.
   */
  getModelPreview: async (
    modelName: string,
    txdName: string,
    /** IMG file name (e.g. `player.img`) whose files win over same-named ones in other IMGs. */
    sourceImg?: string,
  ): Promise<ModelPreviewBundle> => {
    const raw = await invoke<ArrayBuffer>("region_get_model_preview", {
      modelName,
      txdName,
      sourceImg: sourceImg ?? null,
    });
    const view = new DataView(raw);
    const jsonLen = view.getUint32(0, true);
    const jsonSlice = new Uint8Array(raw, 4, jsonLen);
    const header = JSON.parse(textDecoder.decode(jsonSlice)) as PreviewHeaderJson;

    const textures = new Map<string, DecodedRgbaTexture>();
    let offset = 4 + jsonLen;
    for (const meta of header.textures) {
      const rgba = new Uint8Array(raw, offset, meta.byte_len);
      textures.set(meta.name.toLowerCase(), {
        width: meta.width,
        height: meta.height,
        hasAlpha: meta.has_alpha,
        rgba,
      });
      offset += meta.byte_len;
    }

    return { clump: header.clump, textures };
  },

  /** Paintjob textures of a vehicle (`<txd>1.txd`..`<txd>4.txd`); empty when it has none. */
  getPaintjobs: async (
    txdName: string,
    preferModloader = true,
  ): Promise<Array<{ paintjob: number; txdName: string; name: string; source: "editor" | "modloader" | "game"; path: string | null; texture: DecodedRgbaTexture }>> => {
    const raw = await invoke<ArrayBuffer>("garage_get_paintjobs", { txdName, preferModloader });
    const view = new DataView(raw);
    const jsonLen = view.getUint32(0, true);
    const metas = JSON.parse(textDecoder.decode(new Uint8Array(raw, 4, jsonLen))) as Array<{
      paintjob: number;
      txd_name: string;
      name: string;
      width: number;
      height: number;
      has_alpha: boolean;
      byte_len: number;
      source: "editor" | "modloader" | "game";
      path: string | null;
    }>;
    let offset = 4 + jsonLen;
    return metas.map((m) => {
      const rgba = new Uint8Array(raw, offset, m.byte_len);
      offset += m.byte_len;
      return {
        paintjob: m.paintjob,
        txdName: m.txd_name,
        name: m.name,
        source: m.source,
        path: m.path,
        texture: { width: m.width, height: m.height, hasAlpha: m.has_alpha, rgba },
      };
    });
  },

  /**
   * Fetch DFF geometry + up-to-512px textures supporting direct disk / ModLoader overrides.
   */
  getModelPreviewHd: async (opts: {
    modelName: string;
    txdName: string;
    dffFilePath?: string | null;
    txdFilePath?: string | null;
    assetSource?: "original" | "modloader";
    modFolder?: string | null;
  }): Promise<ModelPreviewBundle> => {
    const raw = await invoke<ArrayBuffer>("region_get_model_preview_hd", {
      modelName: opts.modelName,
      txdName: opts.txdName,
      dffFilePath: opts.dffFilePath ?? null,
      txdFilePath: opts.txdFilePath ?? null,
      assetSource: opts.assetSource ?? "original",
      modFolder: opts.modFolder ?? null,
    });
    const view = new DataView(raw);
    const jsonLen = view.getUint32(0, true);
    const jsonSlice = new Uint8Array(raw, 4, jsonLen);
    const header = JSON.parse(textDecoder.decode(jsonSlice)) as PreviewHeaderJson;

    const textures = new Map<string, DecodedRgbaTexture>();
    let offset = 4 + jsonLen;
    for (const meta of header.textures) {
      const rgba = new Uint8Array(raw, offset, meta.byte_len);
      textures.set(meta.name.toLowerCase(), {
        width: meta.width,
        height: meta.height,
        hasAlpha: meta.has_alpha,
        rgba,
      });
      offset += meta.byte_len;
    }

    return { clump: header.clump, textures };
  },

  /** List all ModLoader folders containing a `.dff` and/or `.txd` override for a model. */
  listModLoaderOverrides: (modelName: string, txdName: string) =>
    invoke<ModLoaderModelOverride[]>("region_list_modloader_overrides", {
      modelName,
      txdName,
    }),

  measureModels: (modelNames: string[]) =>
    invoke<Record<string, DffBoundsSummary>>("region_measure_models", {
      modelNames,
    }),

  /** Open a model in the 3D Viewport; `preferModLoader` uses the ModLoader .dff/.txd when one exists. */
  openModelInViewport: (modelName: string, txdName: string, preferModLoader = false) =>
    invoke<ViewportScene>("region_open_model_in_viewport", {
      modelName,
      txdName,
      preferModloader: preferModLoader,
    }),

  openTxdInEditor: (txdName: string, tolerant: boolean) =>
    invoke<TxdState>("region_open_txd_in_editor", { txdName, tolerant }),
};
