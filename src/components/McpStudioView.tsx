import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Bot,
  Check,
  Copy,
  FolderOpen,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Terminal,
  Wrench,
} from "lucide-react";
import type { GameCatalog } from "../types/catalog";

interface McpStudioViewProps {
  catalog: GameCatalog | null;
  onPickGlobalGtaFolder: () => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type SecurityProfile = "modloader_only" | "read_only" | "full_access";
type ClientPreset = "antigravity" | "claude" | "cursor" | "vscode" | "gemini_cli";

interface DomainCard {
  id: string;
  title: string;
  tools: string[];
  desc: string;
}

const MCP_DOMAINS: DomainCard[] = [
  {
    id: "workspace",
    title: "1. Workspace & Catálogo",
    desc: "Abrir pasta GTA, buscar modelos/IDs/TXDs por região, resolver cadeia txdp e medir dimensões 3D.",
    tools: [
      "gta_workspace_open",
      "gta_workspace_status",
      "gta_catalog_search",
      "gta_catalog_txd_relations",
      "gta_model_measure_bounds",
    ],
  },
  {
    id: "img",
    title: "2. Arquivos .img & Lote",
    desc: "Listar, auditar integridade/overlaps, extrair, adicionar/substituir, renomear, remover, rebuild e batch.",
    tools: [
      "gta_img_list",
      "gta_img_inspect_integrity",
      "gta_img_extract",
      "gta_img_upsert_files",
      "gta_img_remove_or_rename",
      "gta_img_rebuild",
      "gta_img_batch_process",
    ],
  },
  {
    id: "txd",
    title: "3. Texturas .txd — Estúdio Autônomo + Integração ArtCraft / PhotoCraft MCP",
    desc: "Folha de contato visual, exportar/importar PNG/DDS/PSD/PCRAFT, ponte nativa com o servidor MCP do ArtCraft / PhotoCraft (camadas, curvas, níveis, estilos, filtros e lote), color grading & troca seletiva HSL, compositor multi-camadas, letreiros TrueType, chroma-key/alfa e auditoria VRAM/DXT.",
    tools: [
      "gta_txd_inspect",
      "gta_txd_contact_sheet",
      "gta_txd_export_png",
      "gta_txd_upsert_texture",
      "gta_txd_transform",
      "gta_txd_color_grade",
      "gta_txd_alpha_edit",
      "gta_txd_compose_layers",
      "gta_txd_draw_text_sign",
      "gta_txd_create_from_spec",
      "gta_txd_batch_retexture_region",
      "gta_mod_audit_assets",
      "gta_txd_artcraft_status",
      "gta_txd_artcraft_commands",
      "gta_txd_artcraft_edit",
      "gta_txd_artcraft_batch",
      "gta_txd_artcraft_handoff",
    ],
  },
  {
    id: "dff",
    title: "4. Modelos 3D .dff & .col — Editor Cirúrgico + Preview 3D",
    desc: "Inspecionar geometria/SkinPLG/2DFX, renderizar UV Map sobreposto à textura, preview 3D multi-ângulo ao vivo, editar materiais/MatFX, Prelight Dia/Noite, transformar malha/UVs, luzes 2DFX, exportar OBJ/MTL e gerar COL3 automático.",
    tools: [
      "gta_dff_inspect",
      "gta_dff_render_uv_map",
      "gta_dff_render_preview_3d",
      "gta_dff_edit_materials",
      "gta_dff_edit_vertex_colors",
      "gta_dff_transform_geometry",
      "gta_dff_edit_2dfx",
      "gta_dff_flip_uvs",
      "gta_dff_export_obj",
      "gta_col_inspect",
      "gta_col_generate_from_dff",
    ],
  },
  {
    id: "map",
    title: "5. Mapa 3D (.ipl, .ide, timecyc, ENEX)",
    desc: "Listar regiões, carregar/descompilar IPLs texto e binários, adicionar/mover/deletar objetos, editar IDE, ler clima e criar/editar/mover ENEX (entradas e saídas de interiores).",
    tools: [
      "gta_map_list_regions",
      "gta_map_load_ipl",
      "gta_map_decompile_ipl",
      "gta_map_mutate_ipl",
      "gta_map_update_ide",
      "gta_map_get_timecyc",
      "gta_map_get_collisions",
      "gta_enex_list",
      "gta_enex_edit",
    ],
  },
  {
    id: "ifp",
    title: "6. Animações .ifp",
    desc: "Inspecionar pacotes ANPK/ANP3, renomear, duplicar, remover trans keys, mesclar arquivos e converter versão.",
    tools: ["gta_ifp_inspect", "gta_ifp_edit"],
  },
  {
    id: "vehicles",
    title: "7. Data — Veículos",
    desc: "Patch semântico em handling.cfg, vehicles.ide, carcols.dat (paleta e variações), carmods.dat e cargrp.dat.",
    tools: [
      "gta_handling_query",
      "gta_handling_patch",
      "gta_vehicles_ide_query",
      "gta_vehicles_ide_patch",
      "gta_carcols_query",
      "gta_carcols_patch",
      "gta_carmods_query",
      "gta_groups_query",
      "gta_groups_patch",
    ],
  },
  {
    id: "peds",
    title: "8. Data — Pedestres & População",
    desc: "Editar peds.ide, pedstats.dat, relações entre gangues (ped.dat), pedgrp.dat e densidade em popcycle.dat.",
    tools: [
      "gta_peds_query",
      "gta_peds_patch",
      "gta_popcycle_query",
      "gta_popcycle_patch",
    ],
  },
  {
    id: "weapons",
    title: "9. Data — Armas & Combate",
    desc: "Ajustar dano, munição, alcance, precisão, flags em weapon.dat e combos em melee.dat.",
    tools: ["gta_weapons_query", "gta_weapons_patch"],
  },
  {
    id: "shopping",
    title: "10. Data — Cidade & Lojas",
    desc: "Consultar, precificar, adicionar, remover e mover itens entre lojas em shopping.dat.",
    tools: ["gta_shopping_query", "gta_shopping_patch"],
  },
  {
    id: "gxt",
    title: "11. Legendas & Textos .gxt",
    desc: "Listar idiomas, explorar as 127 missões em ordem cronológica (112 roteiros, quem falou cada linha, Cutscene/In-Game/Objetivo/Tip/Falha), buscar por chave/texto/hash CRC32 e editar preservando tags ~r~/~g~.",
    tools: [
      "gta_gxt_list_languages",
      "gta_gxt_list_missions",
      "gta_gxt_get_mission_script",
      "gta_gxt_get_voice_map",
      "gta_gxt_search",
      "gta_gxt_patch_entries",
      "gta_gxt_hash",
    ],
  },
  {
    id: "savegames",
    title: "12. Savegames (.b), Garagens, Gangues, Roupas & Guia 100%",
    desc: "Listar/carregar saves, editar clima (Block 0), dinheiro, todos os ~300 stats brutos, roupas/cabelo/tatuagens do CJ, territórios de gangues (Block 10), 33 casas/safehouses, criar/editar/excluir carros tunados (15 mods + paintjob) nas 20 garagens, gerenciar backups/clones e consultar o progresso 100%.",
    tools: [
      "gta_savegame_list",
      "gta_savegame_load",
      "gta_savegame_edit",
      "gta_savegame_put_garage_car",
      "gta_savegame_delete_garage_car",
      "gta_savegame_backup",
      "gta_savegame_completion",
    ],
  },
  {
    id: "ops",
    title: "13. Áudio, ModLoader, Integridade & Histórico",
    desc: "Escanear SFX/Streams, gerenciar pastas/conflitos do ModLoader, comparar com jogo vanilla e auditar histórico.",
    tools: [
      "gta_audio_scan",
      "gta_modloader_overview",
      "gta_modloader_manage_folder",
      "gta_integrity_compare",
    ],
  },
  {
    id: "director",
    title: "14. Modo Diretor & Cinema Autônomo por IA (Live Bridge)",
    desc: "Enciclopédia de 21 locações, formatos de vídeo Horizontal (16:9) e Vertical (9:16 Shorts/Reels com grade na tela), duração configurável (3s–600s), animações IFP semânticas, 17 bones de Attach, Guarda-Roupa completo do CJ, alternância Original vs ModLoader, sonda 3D do terreno, montagem ao vivo, visão multimodal (PNG) e gravação automática 60fps (.webm).",
    tools: [
      "gta_director_search_assets",
      "gta_director_cj_wardrobe",
      "gta_director_list_modloader_assets",
      "gta_director_peek_ifp",
      "gta_director_probe_ground",
      "gta_director_status",
      "gta_director_create_scene",
      "gta_director_patch_scene",
      "gta_director_capture_frame",
      "gta_director_record_take",
      "gta_director_assemble_episode",
    ],
  },
  {
    id: "encyclopedia",
    title: "15. Enciclopédia Total de Objetos & Radar do Mapa 3D",
    desc: "Conhecimento total dos ~14.800+ objetos do jogo: busca semântica PT-BR/EN em 24 categorias, dossiê 360° (ID, física object.dat, dimensões 3D, DFF/TXD e ocorrências), radar global em todos os IPLs e sonda espacial por raio/localidade.",
    tools: [
      "gta_objects_encyclopedia_stats",
      "gta_objects_semantic_search",
      "gta_object_dossier",
      "gta_object_find_placements",
      "gta_world_query_radius",
    ],
  },
  {
    id: "rigging",
    title: "16. Rigging de Personagens, Esqueletos, Conversor GLB/Mixamo & Sobreposição de Skin",
    desc: "Inspeção de esqueletos HAnimPLG (32 bones), conversão automática de personagens 3D externos (.GLB/.GLTF/.OBJ — Mixamo, Rigify, Unreal, Unity, VRM) para o padrão GTA SA com .TXD automático, sobreposição de skin de outro personagem sobre os ossos de um ped original do jogo (transferência de pesos Rockstar ou mapeamento de ossos), edição de ossos/dummies, pintura de pesos SkinPLG, sculpt 3D, COL3 embutida e validador anti-crash.",
    tools: [
      "gta_rig_inspect",
      "gta_rig_validate",
      "gta_rig_inspect_external_character",
      "gta_rig_convert_character_skeleton",
      "gta_rig_overlay_skin",
      "gta_rig_edit_skeleton",
      "gta_rig_edit_weights",
      "gta_rig_sculpt_mesh",
      "gta_rig_import_obj_to_dff",
      "gta_rig_embed_col",
    ],
  },
  {
    id: "world_atlas",
    title: "17. Atlas Mundial, Geografia, Prédios, Chão 3D & Posicionamento (Diretor + Mapa)",
    desc: "Conhecimento espacial total do mapa do GTA SA: todas as ~380 zonas oficiais (info.zon + GXT), 65+ marcos icônicos, ~40.000+ prédios/estruturas com bounding boxes reais e instance_index, ~200+ interiores ENEX e garagens GRGE, polígonos de água (water.dat), raycasting 3D exato nas malhas de colisão .col (em lote até 64 pontos) e planejador automático de pontos livres no chão.",
    tools: [
      "gta_world_overview",
      "gta_world_resolve_location",
      "gta_world_probe_ground",
      "gta_world_inspect_area",
      "gta_world_find_structures",
      "gta_world_find_clear_spots",
      "gta_world_list_interiors",
    ],
  },
  {
    id: "audio_sound_design",
    title: "18. Áudio Total do Jogo & Sound Design Cinematográfico (Modo Diretor)",
    desc: "Enciclopédia completa de áudio do GTA SA (137 bancos GENRL, sirenes, motores por veículo, armas/tiros/explosões, passos FEET por superfície, vozes SPC_*, AMBIENCE, BEATS, CUTSCENE, AA e 11 rádios), extração real em .wav/.ogg, consultor automático de Sound Design por cena e mixer multitrack FFmpeg direto para o .mp4 final.",
    tools: [
      "gta_audio_search",
      "gta_audio_inspect_bank",
      "gta_audio_list_streams",
      "gta_audio_extract",
      "gta_audio_suggest_for_scene",
      "gta_director_mix_audio",
    ],
  },
  {
    id: "effects",
    title: "19. Gerenciador de Effects (explosões, fogo, fumaça, partículas)",
    desc: "Efeitos oficiais de models/effects.fxp com emissores e curvas (quantidade, tamanho, cor, espalhamento, duração) e texturas das partículas em models/effectsPC.txd. Grava no ModLoader por padrão ou direto no jogo com backup.",
    tools: [
      "gta_fx_list_systems",
      "gta_fx_get_system",
      "gta_fx_save_system",
      "gta_fx_list_textures",
      "gta_fx_export_texture",
      "gta_fx_import_texture",
    ],
  },
  {
    id: "backups",
    title: "20. Backups, Reverter & Restaurar ao Padrão",
    desc: "Toda gravação direta no jogo (app ou IA) guarda o original e a versão anterior em gta-studio-backups/. A IA vê o histórico unificado, desfaz alterações, restaura arquivos/entradas de .img ao original e reseta texturas TXD ao padrão.",
    tools: [
      "gta_history_list",
      "gta_history_revert",
      "gta_backup_list_originals",
      "gta_backup_restore_original",
      "gta_txd_original_diff",
      "gta_txd_restore_original",
    ],
  },
];

const CLIENT_TABS: Array<{ id: ClientPreset; label: string; hint: string }> = [
  {
    id: "antigravity",
    label: "Antigravity / Gemini",
    hint: "Adicione em mcp_config.json ou nas configurações de MCP do Antigravity.",
  },
  {
    id: "claude",
    label: "Claude Desktop",
    hint: "Cole em %APPDATA%\\Claude\\claude_desktop_config.json e reinicie o Claude Desktop.",
  },
  {
    id: "cursor",
    label: "Cursor / Windsurf",
    hint: "Cole em .cursor/mcp.json (ou ~/.cursor/mcp.json) e clique em Refresh.",
  },
  {
    id: "vscode",
    label: "VS Code / Copilot",
    hint: "Cole em .vscode/mcp.json (usa chave 'servers' com type: 'stdio').",
  },
  {
    id: "gemini_cli",
    label: "Gemini CLI",
    hint: "Cole em ~/.gemini/settings.json dentro de mcpServers.",
  },
];

export function McpStudioView({
  catalog,
  onPickGlobalGtaFolder,
  notify,
}: McpStudioViewProps) {
  const [mcpBinaryPath, setMcpBinaryPath] = useState("gta-studio-mcp.exe");
  const [artcraftStagingDir, setArtcraftStagingDir] = useState("");
  useEffect(() => {
    // Caminhos calculados no PC de quem usa (pasta do app e pasta temporária do Windows).
    invoke<[string, string]>("mcp_default_paths")
      .then(([mcp, staging]) => {
        setMcpBinaryPath((cur) => (cur === "gta-studio-mcp.exe" ? mcp : cur));
        setArtcraftStagingDir(staging);
      })
      .catch(() => {});
  }, []);
  const [modFolder, setModFolder] = useState("gta-studio-ia");
  const [profile, setProfile] = useState<SecurityProfile>("modloader_only");
  const [client, setClient] = useState<ClientPreset>("antigravity");
  const [includeArtcraftMcp, setIncludeArtcraftMcp] = useState(true);
  const [photocraftCliPath, setPhotocraftCliPath] = useState(
    "C:\\Program Files\\PhotoCraft\\photocraft-cli.exe",
  );
  const [copied, setCopied] = useState(false);

  const gtaRoot = catalog?.root_dir ?? "C:\\Jogos\\GTA San Andreas";

  const cliArgs = useMemo(() => {
    const args: string[] = ["--gta-root", gtaRoot];
    if (modFolder.trim()) {
      args.push("--mod-folder", modFolder.trim());
    }
    if (profile === "read_only") {
      args.push("--read-only");
    } else if (profile === "modloader_only") {
      args.push("--no-direct-write");
    }
    return args;
  }, [gtaRoot, modFolder, profile]);

  const configJson = useMemo(() => {
    const photocraftArgs = [
      "mcp",
      "--automation-read-root",
      artcraftStagingDir,
      "--automation-write-root",
      artcraftStagingDir,
    ];
    if (client === "vscode") {
      const servers: Record<string, unknown> = {
        "gta-studio": {
          type: "stdio",
          command: mcpBinaryPath,
          args: cliArgs,
        },
      };
      if (includeArtcraftMcp) {
        servers["photocraft"] = {
          type: "stdio",
          command: photocraftCliPath,
          args: photocraftArgs,
        };
      }
      return JSON.stringify({ servers }, null, 2);
    }
    const mcpServers: Record<string, unknown> = {
      "gta-studio": {
        command: mcpBinaryPath,
        args: cliArgs,
      },
    };
    if (includeArtcraftMcp) {
      mcpServers["photocraft"] = {
        command: photocraftCliPath,
        args: photocraftArgs,
      };
    }
    return JSON.stringify({ mcpServers }, null, 2);
  }, [client, mcpBinaryPath, cliArgs, includeArtcraftMcp, photocraftCliPath, artcraftStagingDir]);

  const totalTools = useMemo(
    () => MCP_DOMAINS.reduce((acc, d) => acc + d.tools.length, 0),
    [],
  );

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(configJson);
      setCopied(true);
      notify("ok", "Configuração MCP copiada para a área de transferência!");
      setTimeout(() => setCopied(false), 2000);
    } catch {
      notify("err", "Não foi possível copiar automaticamente — selecione e copie manualmente.");
    }
  };

  const activeClientMeta = CLIENT_TABS.find((c) => c.id === client) ?? CLIENT_TABS[0];

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto bg-zinc-950 p-5 text-xs text-zinc-200">
      <div className="mx-auto w-full max-w-6xl space-y-5">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-emerald-500/30 bg-gradient-to-r from-emerald-950/40 via-zinc-900 to-zinc-900 p-5">
          <div className="flex items-start gap-3.5">
            <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border border-emerald-500/40 bg-emerald-500/15 text-emerald-300">
              <Bot className="h-6 w-6" />
            </div>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-base font-bold text-zinc-100">
                  MCP Studio — Integração Total com Agentes de IA
                </h1>
                <span className="rounded-full border border-emerald-500/40 bg-emerald-500/15 px-2 py-0.5 font-mono text-[10px] font-semibold text-emerald-300">
                  {totalTools} Ferramentas · {MCP_DOMAINS.length} Domínios · 19 Resources · 13 Prompts · ArtCraft MCP
                </span>
              </div>
              <p className="mt-1 max-w-2xl text-xs leading-relaxed text-zinc-400">
                Conecte qualquer agente de IA compatível com o <strong>Model Context Protocol (MCP)</strong>{" "}
                ao servidor nativo em Rust (<code>gta-studio-mcp.exe</code>) para inspecionar, criar, editar e
                validar mods completos de GTA San Andreas com segurança <strong>ModLoader-first</strong>.
              </p>
            </div>
          </div>

          {!catalog?.root_dir && (
            <button
              onClick={onPickGlobalGtaFolder}
              className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3.5 py-2 font-semibold text-zinc-950 hover:bg-amber-400"
            >
              <FolderOpen className="h-4 w-4" />
              Selecionar Pasta do GTA
            </button>
          )}
        </div>

        {/* Config Builder + Security Profile */}
        <div className="grid gap-4 lg:grid-cols-12">
          <div className="space-y-4 rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 lg:col-span-5">
            <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-zinc-300">
              <Shield className="h-4 w-4 text-emerald-400" />
              1. Permissões & Caminhos
            </div>

            <div className="space-y-2">
              <label className="block text-[11px] font-semibold text-zinc-400">
                Perfil de Segurança da IA
              </label>
              <div className="grid gap-2">
                {(
                  [
                    [
                      "modloader_only",
                      "ModLoader Seguro (Recomendado)",
                      "A IA cria/edita mods apenas dentro de modloader/ — bloqueia escrita direta nos arquivos originais.",
                      ShieldCheck,
                      "emerald",
                    ],
                    [
                      "read_only",
                      "Somente Leitura (Auditoria)",
                      "Bloqueia todas as ferramentas de escrita; a IA só consulta catálogo, handling, mapa, conflitos e vanilla diff.",
                      Shield,
                      "sky",
                    ],
                    [
                      "full_access",
                      "Acesso Total (ModLoader + Direto .bak)",
                      "Permite ModLoader e escrita direta no jogo (sempre criando backup .bak automático e log no histórico).",
                      ShieldAlert,
                      "amber",
                    ],
                  ] as const
                ).map(([id, title, desc, Icon, tone]) => {
                  const active = profile === id;
                  return (
                    <button
                      key={id}
                      onClick={() => setProfile(id)}
                      className={`flex items-start gap-2.5 rounded-lg border p-2.5 text-left transition ${
                        active
                          ? tone === "emerald"
                            ? "border-emerald-500/60 bg-emerald-500/15 text-emerald-100"
                            : tone === "sky"
                              ? "border-sky-500/60 bg-sky-500/15 text-sky-100"
                              : "border-amber-500/60 bg-amber-500/15 text-amber-100"
                          : "border-zinc-800 bg-zinc-950/60 text-zinc-300 hover:border-zinc-700"
                      }`}
                    >
                      <Icon className="mt-0.5 h-4 w-4 shrink-0" />
                      <div>
                        <div className="font-semibold text-[11px]">{title}</div>
                        <div className="mt-0.5 text-[10px] leading-snug opacity-80">{desc}</div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="space-y-2">
              <label className="block text-[11px] font-semibold text-zinc-400">
                Pasta Padrão no ModLoader (<code>--mod-folder</code>)
              </label>
              <input
                value={modFolder}
                onChange={(e) => setModFolder(e.target.value)}
                placeholder="gta-studio-ia"
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 font-mono text-xs text-zinc-100 outline-none focus:border-emerald-500"
              />
            </div>

            <div className="space-y-2">
              <label className="block text-[11px] font-semibold text-zinc-400">
                Caminho do Executável <code>gta-studio-mcp.exe</code>
              </label>
              <input
                value={mcpBinaryPath}
                onChange={(e) => setMcpBinaryPath(e.target.value)}
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 font-mono text-[11px] text-zinc-100 outline-none focus:border-emerald-500"
              />
              <p className="text-[10px] text-zinc-500">
                Para compilar o binário otimizado em release:{" "}
                <code className="text-zinc-300">cargo build --release -p gta-mcp</code>
              </p>
            </div>

            <div className="space-y-2 rounded-lg border border-fuchsia-500/30 bg-fuchsia-950/20 p-3">
              <label className="flex cursor-pointer items-center gap-2 text-[11px] font-semibold text-fuchsia-200">
                <input
                  type="checkbox"
                  checked={includeArtcraftMcp}
                  onChange={(e) => setIncludeArtcraftMcp(e.target.checked)}
                  className="h-3.5 w-3.5 accent-fuchsia-500"
                />
                Incluir servidor MCP <code>photocraft</code> (ArtCraft) no JSON
              </label>
              <p className="text-[10px] leading-snug text-zinc-400">
                O <code>gta-studio-mcp</code> já chama o PhotoCraft MCP diretamente via{" "}
                <code className="text-fuchsia-300">gta_txd_artcraft_edit</code>, mas ativar esta opção
                também expõe o servidor <code>photocraft</code> compartilhando a mesma pasta de staging.
              </p>
              {includeArtcraftMcp && (
                <input
                  value={photocraftCliPath}
                  onChange={(e) => setPhotocraftCliPath(e.target.value)}
                  className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1 font-mono text-[10px] text-zinc-100 outline-none focus:border-fuchsia-500"
                />
              )}
            </div>
          </div>

          <div className="flex flex-col space-y-3 rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 lg:col-span-7">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-zinc-300">
                <Terminal className="h-4 w-4 text-amber-400" />
                2. Configuração Pronta para Copiar
              </div>
              <button
                onClick={handleCopy}
                className="flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3 py-1.5 font-semibold text-zinc-950 hover:bg-emerald-400"
              >
                {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                {copied ? "Copiado!" : "Copiar JSON"}
              </button>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {CLIENT_TABS.map((t) => (
                <button
                  key={t.id}
                  onClick={() => setClient(t.id)}
                  className={`rounded-md px-2.5 py-1 text-[11px] font-semibold transition ${
                    client === t.id
                      ? "bg-amber-500 text-zinc-950"
                      : "border border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-100"
                  }`}
                >
                  {t.label}
                </button>
              ))}
            </div>

            <p className="text-[11px] text-zinc-400">{activeClientMeta.hint}</p>

            <pre className="flex-1 overflow-auto rounded-lg border border-zinc-800 bg-zinc-950 p-3.5 font-mono text-[11px] leading-relaxed text-emerald-300">
              {configJson}
            </pre>

            <div className="rounded-lg border border-zinc-800/80 bg-zinc-950/60 p-2.5 text-[11px] text-zinc-400">
              <span className="font-semibold text-amber-300 flex items-center gap-1 mb-1">
                <Sparkles className="h-3.5 w-3.5" />
                Exemplos de pedidos que você pode fazer para sua IA após conectar:
              </span>
              <ul className="list-disc pl-4 space-y-0.5 text-[10px] text-zinc-400">
                <li>
                  <em>
                    "Crie um mod no ModLoader chamado 'super-infernus' deixando o Infernus com 340 km/h, tração 4x4 e pintura preta e dourada."
                  </em>
                </li>
                <li>
                  <em>
                    "Leia o roteiro completo da missão Drive-Thru em ordem cronológica e traduza/adapte apenas as falas do Big Smoke preservando as tags ~z~ e ~r~."
                  </em>
                </li>
                <li>
                  <em>
                    "Adicione 5 postes de luz ao longo da Grove Street no LAe.ipl e audite se há conflitos no ModLoader."
                  </em>
                </li>
              </ul>
            </div>
          </div>
        </div>

        {/* 12 Domains Inventory */}
        <div className="space-y-3">
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-zinc-300">
            <Wrench className="h-4 w-4 text-sky-400" />
            Catálogo Completo Exposto via MCP ({totalTools} Ferramentas)
          </div>
          <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
            {MCP_DOMAINS.map((dom) => (
              <div
                key={dom.id}
                className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-3.5 space-y-2"
              >
                <div className="font-bold text-zinc-100">{dom.title}</div>
                <p className="text-[11px] leading-relaxed text-zinc-400">{dom.desc}</p>
                <div className="flex flex-wrap gap-1 pt-1">
                  {dom.tools.map((t) => (
                    <span
                      key={t}
                      className="rounded border border-zinc-800 bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300/90"
                    >
                      {t}
                    </span>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
