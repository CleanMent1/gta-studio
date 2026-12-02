import { invoke } from "@tauri-apps/api/core";

export interface ChangeLogTarget {
  label: string;
  file_path: string;
  img_entry: string | null;
  kind:
    | "txd"
    | "img"
    | "ipl"
    | "ide"
    | "ifp"
    | "dff"
    | "col"
    | "txt"
    | "asi"
    | "dir"
    | "other"
    | string;
  exists: boolean;
}

export interface ChangeLogEntry {
  id: string;
  timestamp_ms: number;
  timestamp_iso: string;
  category:
    | "txd"
    | "img"
    | "map_ipl"
    | "map_ide"
    | "ifp"
    | "dff"
    | "modloader"
    | "artcraft"
    | "batch"
    | "other"
    | string;
  action: string;
  summary: string;
  details: string | null;
  via_modloader: boolean;
  /** `"mcp"` when the change was made by an AI agent through the MCP server. */
  source?: string | null;
  targets: ChangeLogTarget[];
  /** State of each directly modified file/entry right before this change (enables "Reverter"). */
  backups?: BackupItem[];
  /** ModLoader changes: copy of each written file right after this change (enables "Reverter"). */
  after?: BackupItem[];
  /** When this entry is a revert: id of the change it undid. */
  reverts_id?: string;
  /** Id of the later entry that reverted this one. */
  reverted_by?: string;
}

export interface BackupItem {
  file_path: string;
  img_entry: string | null;
  /** `null` = the file/entry did not exist before the change. */
  backup_path: string | null;
}

export interface OriginalItem {
  label: string;
  file_path: string;
  img_entry: string | null;
  kind: string;
  /** Did not exist in the original game (GTA Studio created it). */
  created: boolean;
  /** Still differs from the original. */
  modified: boolean;
}

export interface OriginalsSnapshot {
  store_path: string;
  items: OriginalItem[];
}

export interface HistorySnapshot {
  entries: ChangeLogEntry[];
  log_file_path: string;
  jsonl_file_path: string;
  gta_root: string | null;
  total_count: number;
}

export const historyApi = {
  list: () => invoke<HistorySnapshot>("history_list"),
  clear: () => invoke<HistorySnapshot>("history_clear"),
  revealInExplorer: (path: string) =>
    invoke<void>("history_reveal_in_explorer", { path }),
  openExternal: (path: string) =>
    invoke<void>("history_open_external", { path }),
  /** Undo one direct change: its files go back to the content they had right before it. */
  revert: (id: string) =>
    invoke<{ message: string; restored: number }>("history_revert", { id }),
  /** Restore a file or IMG entry to the version it had before GTA Studio first changed it. */
  restoreOriginal: (filePath: string, imgEntry: string | null) =>
    invoke<string>("backup_restore_original", { filePath, imgEntry }),
  listOriginals: () => invoke<OriginalsSnapshot>("backup_list_originals"),
  /** Save the current state of every game file GTA Studio changed and of modloader/gta-studio/. */
  manualBackup: () => invoke<string>("history_manual_backup"),
};
