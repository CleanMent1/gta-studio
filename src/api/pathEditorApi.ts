import { invoke } from "@tauri-apps/api/core";
import type { PathEditorLoad, PathEditorSave, PathGraph } from "../types/paths";

export const pathEditorApi = {
  /** Load all 64 path areas the way the game resolves them (ModLoader → gta3.img → data/Paths). */
  load: () => invoke<PathEditorLoad>("path_editor_load"),
  /** Write the changed areas to models/gta3.img (with backup) or to ModLoader. */
  save: (graph: PathGraph, target: "img" | "modloader") =>
    invoke<PathEditorSave>("path_editor_save", { graph, target }),
};
