import { invoke } from "@tauri-apps/api/core";

export interface GxtLanguageInfo {
  file_name: string;
  display_name: string;
  abs_path: string;
  is_modloader: boolean;
  has_backup: boolean;
  size_bytes: number;
}

export interface GxtEntry {
  key_name: string | null;
  hash: number;
  hash_hex: string;
  value: string;
}

export interface GxtTable {
  name: string;
  entries_count: number;
  entries: GxtEntry[];
}

export interface GxtFile {
  file_name: string;
  abs_path: string;
  is_modloader: boolean;
  version: number;
  char_bits: number;
  total_tables: number;
  total_entries: number;
  tables: GxtTable[];
}

export interface GxtSaveResult {
  success: boolean;
  path: string;
  backup_path: string | null;
  bytes_written: number;
  message: string;
}

export interface GxtKeyHashResult {
  key_name: string;
  hash: number;
  hash_hex: string;
  known: boolean;
}

/**
 * Standard GTA San Andreas formatting control tokens.
 */
export interface GxtFormatToken {
  token: string;
  label: string;
  description: string;
  color?: string;
  type: "color" | "control" | "variable";
}

export const GXT_FORMAT_TOKENS: GxtFormatToken[] = [
  { token: "~w~", label: "Branco", description: "Texto padrão (Branco)", color: "#FFFFFF", type: "color" },
  { token: "~r~", label: "Vermelho", description: "Vermelho (Geralmente falha de missão / perigo)", color: "#FF4444", type: "color" },
  { token: "~g~", label: "Verde", description: "Verde (Objetivos / Sucesso)", color: "#44FF44", type: "color" },
  { token: "~b~", label: "Azul", description: "Azul (Informação secundária)", color: "#4488FF", type: "color" },
  { token: "~y~", label: "Amarelo", description: "Amarelo (Locais e nomes de pontos de interesse)", color: "#FFEE33", type: "color" },
  { token: "~p~", label: "Roxo", description: "Roxo (Bandeiras de território / Gangues)", color: "#CC44FF", type: "color" },
  { token: "~h~", label: "Destaque", description: "Texto com brilho / Destaque visual (Highlight)", color: "#EEEEEE", type: "color" },
  { token: "~n~", label: "Nova Linha", description: "Quebra de linha no texto da legenda", type: "control" },
  { token: "~1~", label: "Var 1", description: "Variável numérica 1 (Ex: Dinheiro $~1~)", type: "variable" },
  { token: "~2~", label: "Var 2", description: "Variável numérica 2", type: "variable" },
  { token: "~a~", label: "Área", description: "Nome de área / Bairro dinâmico", type: "variable" },
  { token: "~k~~PED_FIREWEAPON~", label: "Tecla Atirar", description: "Botão/Tecla de atirar configurada pelo jogador", type: "variable" },
  { token: "~k~~PED_ANSWER_PHONE~", label: "Tecla Atender", description: "Botão/Tecla de atender celular", type: "variable" },
  { token: "~k~~VEHICLE_ENTER_EXIT~", label: "Tecla Veículo", description: "Botão/Tecla de entrar/sair do carro", type: "variable" },
];

export const gxtApi = {
  /**
   * Scans GTA text/ and ModLoader for available language GXT files.
   */
  async listLanguages(): Promise<GxtLanguageInfo[]> {
    return invoke<GxtLanguageInfo[]>("gxt_list_languages");
  },

  /**
   * Loads and parses a .gxt file from text/ or modloader.
   */
  async loadFile(fileName: string, preferModLoader: boolean = true): Promise<GxtFile> {
    return invoke<GxtFile>("gxt_load_file", { fileName, preferModloader: preferModLoader });
  },

  /**
   * Saves directly to GTA text/{fileName} with an automatic .bak safety backup.
   */
  async saveDirect(fileName: string, fileDto: GxtFile): Promise<GxtSaveResult> {
    return invoke<GxtSaveResult>("gxt_save_file_direct", { fileName, fileDto });
  },

  /**
   * Saves to modloader/{modName}/text/{fileName}.
   */
  async saveModLoader(fileName: string, fileDto: GxtFile, modName?: string): Promise<GxtSaveResult> {
    return invoke<GxtSaveResult>("gxt_save_file_modloader", { fileName, fileDto, modName });
  },

  /**
   * Calculates CRC32 key hash and checks known key dictionary.
   */
  async calcKeyHash(keyName: string): Promise<GxtKeyHashResult> {
    return invoke<GxtKeyHashResult>("gxt_calc_key_hash", { keyName });
  },

  /**
   * Exports single table or entire file to JSON.
   */
  async exportTableJson(fileDto: GxtFile, tableName?: string): Promise<string> {
    return invoke<string>("gxt_export_table_json", { fileDto, tableName });
  },

  /**
   * Imports tables from JSON string.
   */
  async importTableJson(jsonContent: string): Promise<GxtTable[]> {
    return invoke<GxtTable[]>("gxt_import_table_json", { jsonContent });
  },
};
