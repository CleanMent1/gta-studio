import { invoke } from "@tauri-apps/api/core";
import type { MapInstance, MapIplSource } from "../types/map";

export interface ModLoaderStatus {
  gta_root: string | null;
  modloader_installed: boolean;
  modloader_dir_exists: boolean;
  gta_studio_dir: string | null;
  asi_loader_detected: boolean;
}

export interface ModLoaderSaveResult {
  saved_files: string[];
  summary: string;
  modloader_installed: boolean;
  gta_root: string;
}

export interface ModLoaderInstallResult {
  installed: boolean;
  gta_root: string;
  modloader_asi_path: string;
  asi_loader_detected: boolean;
  message: string;
}

export interface ModFileEntry {
  rel_path: string;
  abs_path: string;
  file_name: string;
  ext: string;
  size_bytes: number;
  is_dir: boolean;
}

export interface ModFolder {
  name: string;
  abs_path: string;
  file_count: number;
  total_bytes: number;
  disabled_by_dot_prefix: boolean;
  has_non_ascii_warning: boolean;
  has_txd_folder_warning: boolean;
  files: ModFileEntry[];
}

export interface ModConflictProvider {
  mod_name: string;
  rel_path: string;
  abs_path: string;
  priority: number;
  is_winner: boolean;
}

export interface ModConflictEntry {
  conflict_key: string;
  display_name: string;
  providers: ModConflictProvider[];
}

export interface ModLoaderProfile {
  name: string;
  ignore_all_mods: boolean;
  exclude_all_mods: boolean;
  ignore_all_files: boolean;
  parents: string;
  use_if_module: string;
  use_if_cmd_arg: string;
  priorities: Record<string, number>;
  ignore_mods: string[];
  include_mods: string[];
  ignore_files: string[];
  exclusive_mods: string[];
}

export interface ModLoaderIni {
  active_profile: string;
  priority_limit: number;
  profiles: ModLoaderProfile[];
}

export interface ModLoaderGlobalConfig {
  enable_log: boolean;
  immediate_flush: boolean;
  max_log_size: number;
  enable_menu: boolean;
  enable_plugins: boolean;
  enable_mods: boolean;
  auto_refresh: boolean;
}

export interface ModLoaderManagerState {
  gta_root: string | null;
  modloader_dir: string | null;
  ini_path: string | null;
  global_config_path: string | null;
  modloader_log_path: string | null;
  modloader_installed: boolean;
  asi_loader_detected: boolean;
  modloader_dir_exists: boolean;
  mods: ModFolder[];
  ini: ModLoaderIni;
  global_config: ModLoaderGlobalConfig;
  conflicts: ModConflictEntry[];
  ini_raw_preview: string;
  modloader_log_tail: string | null;
}

export const modloaderApi = {
  checkStatus: () => invoke<ModLoaderStatus>("modloader_check_status"),
  installFromGithub: () =>
    invoke<ModLoaderInstallResult>("modloader_install_from_github"),
  saveTxd: () => invoke<ModLoaderSaveResult>("modloader_save_txd"),
  saveImgEntries: (indices: number[]) =>
    invoke<ModLoaderSaveResult>("modloader_save_img_entries", { indices }),
  saveFullImg: () => invoke<ModLoaderSaveResult>("modloader_save_full_img"),
  saveMapIpl: (source: MapIplSource, instances: MapInstance[]) =>
    invoke<ModLoaderSaveResult>("modloader_save_map_ipl", { source, instances }),
  saveMapIde: (params: {
    ideRelPath: string;
    modelId: number;
    modelName: string;
    txdName: string;
    drawDistance: number;
    flags: number;
    timeOn: number | null;
    timeOff: number | null;
  }) => invoke<ModLoaderSaveResult>("modloader_save_map_ide", params),
  saveIfp: () => invoke<ModLoaderSaveResult>("modloader_save_ifp"),
  saveViewportDff: () =>
    invoke<ModLoaderSaveResult>("modloader_save_viewport_dff"),
  // Full ModLoader Manager commands
  managerGetState: () =>
    invoke<ModLoaderManagerState>("modloader_manager_get_state"),
  managerSaveIni: (ini: ModLoaderIni) =>
    invoke<ModLoaderManagerState>("modloader_manager_save_ini", { ini }),
  managerSaveGlobalConfig: (config: ModLoaderGlobalConfig) =>
    invoke<ModLoaderManagerState>("modloader_manager_save_global_config", {
      config,
    }),
  managerCreateFolder: (name: string) =>
    invoke<ModLoaderManagerState>("modloader_manager_create_folder", { name }),
  managerRenameFolder: (oldName: string, newName: string) =>
    invoke<ModLoaderManagerState>("modloader_manager_rename_folder", {
      oldName,
      newName,
    }),
  managerDeleteFolder: (name: string) =>
    invoke<ModLoaderManagerState>("modloader_manager_delete_folder", { name }),
};
