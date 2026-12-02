import { invoke } from "@tauri-apps/api/core";

export type FileDiffCategory = "data" | "models" | "models_txd" | "audio" | "all";
export type FileDiffStatus = "intact" | "modified" | "added" | "missing";

export interface FileDiffItem {
  category: string;
  rel_path: string;
  file_name: string;
  status: FileDiffStatus;
  current_bytes: number | null;
  current_crc32: string | null;
  vanilla_bytes: number | null;
  vanilla_crc32: string | null;
  size_delta_bytes: number;
  modloader_override: string | null;
  has_bak_backup: boolean;
}

export interface FileCategorySummary {
  category: string;
  display_name: string;
  total_vanilla: number;
  total_current: number;
  intact_count: number;
  modified_count: number;
  added_count: number;
  missing_count: number;
  modloader_override_count: number;
  is_completely_vanilla: boolean;
}

export interface FileIntegrityReport {
  gta_root: string;
  reference_source: string;
  total_files_scanned: number;
  intact_count: number;
  modified_count: number;
  added_count: number;
  missing_count: number;
  modloader_override_count: number;
  is_completely_vanilla: boolean;
  summaries: FileCategorySummary[];
  items: FileDiffItem[];
}

export const integrityApi = {
  /**
   * Compares the files in data/, models/ (*.txd), and audio/ against the original vanilla reference.
   */
  async compareFiles(
    category?: FileDiffCategory,
    customManifestPath?: string | null
  ): Promise<FileIntegrityReport> {
    return invoke<FileIntegrityReport>("integrity_compare_files", {
      category: category ?? "all",
      customManifestPath: customManifestPath ?? null,
    });
  },

  /**
   * Restores a single file from the clean vanilla installation folder (or .bak backup).
   */
  async restoreVanillaFile(
    category: string,
    relPath: string,
    cleanGtaDir?: string | null
  ): Promise<string> {
    return invoke<string>("integrity_restore_vanilla_file", {
      category,
      relPath,
      cleanGtaDir: cleanGtaDir ?? null,
    });
  },

  /**
   * Exports a full .tsv integrity snapshot of the current files.
   */
  async createSnapshot(outPath: string): Promise<string> {
    return invoke<string>("integrity_create_snapshot", { outPath });
  },
};
