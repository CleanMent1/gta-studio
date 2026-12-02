use gta_engine::{director_patch_json_schema, director_scene_json_schema};
use serde_json::json;

use crate::protocol::{PromptArgDef, PromptDef, ResourceDef, ToolDef};

/// Tools whose handler calls `require_write` (they change files or the live scene).
/// A test checks this list against `handlers.rs` so it cannot drift.
pub const WRITE_TOOLS: &[&str] = &[
    "gta_audio_extract", "gta_backup_restore_original", "gta_carcols_patch", "gta_col_generate_from_dff", "gta_dff_edit_2dfx",
    "gta_dff_edit_materials", "gta_dff_edit_vertex_colors", "gta_dff_export_obj", "gta_dff_flip_uvs",
    "gta_enex_edit",
    "gta_dff_transform_geometry", "gta_director_assemble_episode", "gta_director_create_scene",
    "gta_director_mix_audio", "gta_director_patch_scene", "gta_director_record_take",
    "gta_fx_import_texture", "gta_fx_save_system", "gta_groups_patch",
    "gta_gxt_patch_entries", "gta_handling_patch", "gta_history_revert", "gta_ifp_edit", "gta_img_batch_process",
    "gta_img_rebuild", "gta_img_remove_or_rename", "gta_img_upsert_files", "gta_map_mutate_ipl",
    "gta_map_update_ide", "gta_mod_audit_assets", "gta_modloader_manage_folder", "gta_peds_patch",
    "gta_popcycle_patch", "gta_rig_convert_character_skeleton", "gta_rig_edit_skeleton",
    "gta_rig_edit_weights", "gta_rig_embed_col", "gta_rig_import_obj_to_dff", "gta_rig_sculpt_mesh",
    "gta_savegame_backup", "gta_savegame_delete_garage_car", "gta_savegame_edit",
    "gta_savegame_put_garage_car", "gta_shopping_patch", "gta_txd_alpha_edit", "gta_txd_artcraft_batch",
    "gta_txd_artcraft_edit", "gta_txd_artcraft_handoff", "gta_txd_batch_retexture_region",
    "gta_txd_color_grade", "gta_txd_compose_layers", "gta_txd_create_from_spec",
    "gta_txd_draw_text_sign", "gta_txd_restore_original", "gta_txd_transform", "gta_txd_upsert_texture",
    "gta_vehicles_ide_patch",
    "gta_weapons_patch",
];

/// Write tools that can remove or irreversibly replace data (others add files, edit copies in
/// ModLoader or keep a `.bak`).
pub const DESTRUCTIVE_TOOLS: &[&str] = &[
    "gta_img_remove_or_rename", "gta_img_rebuild", "gta_modloader_manage_folder",
    "gta_savegame_delete_garage_car", "gta_savegame_edit", "gta_director_create_scene",
    "gta_director_patch_scene",
];

/// Tools that talk to services on the internet (Poly Haven, Openverse, image URLs).
pub const OPEN_WORLD_TOOLS: &[&str] = &["gta_texture_search_web", "gta_texture_fetch_web"];

/// Human group label per tool-name prefix, used for `annotations.title`.
const TOOL_GROUPS: &[(&str, &str)] = &[
    ("gta_director_", "Modo Diretor"), ("gta_world_", "Mapa e rotas"), ("gta_txd_", "Texturas TXD"),
    ("gta_texture_", "Texturas da internet"),
    ("gta_dff_", "Modelos DFF"), ("gta_col_", "Colisão"), ("gta_rig_", "Rigging"), ("gta_img_", "Arquivos IMG"),
    ("gta_map_", "Editor de mapa"), ("gta_ifp_", "Animações IFP"), ("gta_gxt_", "Textos GXT"),
    ("gta_audio_", "Áudio"), ("gta_savegame_", "Savegame"), ("gta_modloader_", "ModLoader"),
    ("gta_objects_", "Objetos do jogo"), ("gta_object_", "Objetos do jogo"), ("gta_workspace_", "Workspace"),
    ("gta_catalog_", "Catálogo"), ("gta_model_", "Catálogo"), ("gta_mod_", "ModLoader"),
    ("gta_integrity_", "Integridade"), ("gta_history_", "Histórico"), ("gta_backup_", "Backups"),
    ("gta_fx_", "Effects"), ("gta_enex_", "Entradas e saídas (ENEX)"),
];

/// MCP tool annotations (`title`, `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`).
pub fn tool_annotations(name: &str) -> serde_json::Value {
    let (group, rest) = TOOL_GROUPS
        .iter()
        .find(|(p, _)| name.starts_with(p))
        .map(|(p, g)| (*g, &name[p.len()..]))
        .unwrap_or(("Dados do jogo", name.trim_start_matches("gta_")));
    let words = rest.replace('_', " ");
    let read_only = !WRITE_TOOLS.contains(&name);
    json!({
        "title": format!("{group}: {words}"),
        "readOnlyHint": read_only,
        "destructiveHint": !read_only && DESTRUCTIVE_TOOLS.contains(&name),
        "idempotentHint": read_only,
        // These reach public image services on the internet.
        "openWorldHint": OPEN_WORLD_TOOLS.contains(&name),
    })
}

/// `tools/list` entries: catalog definitions plus annotations.
pub fn tools_list_json() -> Vec<serde_json::Value> {
    all_tools()
        .into_iter()
        .map(|t| {
            let mut v = serde_json::to_value(&t).unwrap_or_else(|_| json!({}));
            v["annotations"] = tool_annotations(t.name);
            v
        })
        .collect()
}

pub fn all_tools() -> Vec<ToolDef> {
    let save_mode_prop = json!({
        "type": "string",
        "enum": ["modloader", "direct"],
        "default": "modloader",
        "description": "Destino de gravação: 'modloader' (padrão seguro em modloader/<mod_folder>/) ou 'direct' (sobrescreve com backup .bak)."
    });
    let mod_folder_prop = json!({
        "type": "string",
        "description": "Nome da pasta dentro de modloader/ (ex.: 'meu-mod-carros'). Padrão: 'gta-studio'."
    });

    vec![
        // ==================== 1. WORKSPACE & CATÁLOGO ====================
        ToolDef {
            name: "gta_workspace_open",
            description: "Abre e indexa uma pasta de instalação do GTA San Andreas (IDE, IPL, IMG, TXD, IFP, GXT e ModLoader).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "gta_root": { "type": "string", "description": "Caminho absoluto da pasta raiz do GTA (onde está gta_sa.exe e data/gta.dat)." }
                },
                "required": ["gta_root"]
            }),
        },
        ToolDef {
            name: "gta_workspace_status",
            description: "Retorna o estado atual do workspace GTA aberto (pasta raiz, contagem de modelos, regiões, IMGs, status do ModLoader e permissões).",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "gta_catalog_search",
            description: "Busca modelos no catálogo unificado do jogo por nome, ID, TXD, categoria (ped, vehicle, weapon, vehmod, object, timeobject, animobject, hier) ou região (LAn, LAe, SFn, LV, etc.).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Texto de busca (ID, nome DFF, TXD ou nome no jogo)." },
                    "category": { "type": "string", "enum": ["ped", "vehicle", "weapon", "vehmod", "object", "timeobject", "animobject", "hier"] },
                    "region": { "type": "string", "description": "Filtro por região ou macro-zona (ex.: LAn, SF, Vegas, Country)." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 500, "default": 50 }
                }
            }),
        },
        ToolDef {
            name: "gta_catalog_txd_relations",
            description: "Resolve a cadeia de herança txdp de um dicionário TXD e lista todos os modelos DFF que referenciam esse TXD.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_name": { "type": "string", "description": "Nome do TXD (sem .txd)." }
                },
                "required": ["txd_name"]
            }),
        },
        ToolDef {
            name: "gta_model_measure_bounds",
            description: "Mede as dimensões 3D exatas (bounding box, largura, altura, profundidade e centro) de um modelo .dff.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "model_name": { "type": "string", "description": "Nome do modelo DFF (ex.: 'infernus', 'fam1', 'lae_block')." }
                },
                "required": ["model_name"]
            }),
        },

        // ==================== 2. ARQUIVOS .IMG & LOTE ====================
        ToolDef {
            name: "gta_img_list",
            description: "Lista e filtra entradas dentro de um arquivo .img (ex.: gta3.img, player.img, gta_int.img).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "img_path": { "type": "string", "description": "Nome (ex.: 'gta3.img') ou caminho absoluto do arquivo .img." },
                    "query": { "type": "string", "description": "Filtro por substring no nome da entrada." },
                    "extension": { "type": "string", "description": "Filtro por extensão (ex.: 'dff', 'txd', 'ipl', 'ifp', 'col')." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 1000, "default": 100 }
                },
                "required": ["img_path"]
            }),
        },
        ToolDef {
            name: "gta_img_inspect_integrity",
            description: "Audita integridade estrutural de um .img (setores sobrepostos/overlaps, entradas órfãs, fragmentação e espaço desperdiçado).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "img_path": { "type": "string" }
                },
                "required": ["img_path"]
            }),
        },
        ToolDef {
            name: "gta_img_extract",
            description: "Extrai uma ou mais entradas (.dff, .txd, .ipl, .ifp, .col) de um arquivo .img para uma pasta local.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "img_path": { "type": "string" },
                    "entry_names": { "type": "array", "items": { "type": "string" } },
                    "output_dir": { "type": "string" }
                },
                "required": ["img_path", "entry_names", "output_dir"]
            }),
        },
        ToolDef {
            name: "gta_img_upsert_files",
            description: "Adiciona ou substitui arquivos (.dff, .txd, .col, .ifp). No modo padrão 'modloader', copia os arquivos soltos para modloader/<mod_folder>/ sem tocar no .img original.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "img_path": { "type": "string", "description": "Alvo .img (usado se save_mode='direct', ex.: 'gta3.img')." },
                    "file_paths": { "type": "array", "items": { "type": "string" }, "description": "Caminhos absolutos dos arquivos locais a adicionar/substituir." },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["file_paths"]
            }),
        },
        ToolDef {
            name: "gta_img_remove_or_rename",
            description: "Remove entradas ou renomeia uma entrada dentro de um .img diretamente (requer permissão de escrita direta).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "img_path": { "type": "string" },
                    "remove_names": { "type": "array", "items": { "type": "string" } },
                    "rename_from": { "type": "string" },
                    "rename_to": { "type": "string" }
                },
                "required": ["img_path"]
            }),
        },
        ToolDef {
            name: "gta_img_rebuild",
            description: "Reconstrói e desfragmenta um arquivo .img eliminando setores órfãos.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "img_path": { "type": "string" }
                },
                "required": ["img_path"]
            }),
        },
        ToolDef {
            name: "gta_img_batch_process",
            description: "Processamento em lote de TXDs: 'export' (TXDs -> PNG/DDS/TGA), 'convert' (otimizar/comprimir/mipmaps em massa) ou 'build' (pastas de imagens -> TXDs).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["export", "convert", "build"] },
                    "input_dir": { "type": "string" },
                    "output_dir": { "type": "string" },
                    "format": { "type": "string", "default": "png" },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true }
                },
                "required": ["action", "input_dir", "output_dir"]
            }),
        },

        // ==================== 3. TEXTURAS .TXD ====================
        ToolDef {
            name: "gta_txd_inspect",
            description: "Inspeciona um dicionário .txd (de disco ou dentro de .img) listando texturas, resoluções, mipmaps, compressão DXT e canal alfa.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string", "description": "Nome do TXD (ex.: 'infernus', 'hud.txd') ou caminho absoluto em disco." }
                },
                "required": ["txd_source"]
            }),
        },
        ToolDef {
            name: "gta_txd_export_png",
            description: "Exporta uma textura específica de um .txd como PNG (opcionalmente salva em disco e retorna a imagem inline para visualização multimodal).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string" },
                    "texture_name": { "type": "string" },
                    "output_png_path": { "type": "string", "description": "Caminho opcional para salvar o arquivo .png em disco." },
                    "include_image": { "type": "boolean", "default": true, "description": "Se true, retorna a imagem PNG inline no conteúdo MCP." }
                },
                "required": ["txd_source", "texture_name"]
            }),
        },
        ToolDef {
            name: "gta_txd_upsert_texture",
            description: "Adiciona ou substitui uma textura em um .txd (ou cria um novo .txd) a partir de uma imagem PNG/DDS/BMP/TGA/JPEG, salvando no ModLoader ou direto.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string", "description": "Nome do TXD (ex.: 'infernus.txd') ou caminho em disco." },
                    "texture_name": { "type": "string", "description": "Nome interno da textura dentro do TXD." },
                    "image_path": { "type": "string", "description": "Caminho absoluto da imagem (PNG/DDS/BMP/TGA/JPEG)." },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"], "default": "dxt1" },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "create_if_missing": { "type": "boolean", "default": false },
                    "output_path": { "type": "string", "description": "Obrigatório apenas se save_mode='direct' e txd_source não for um caminho em disco." },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["txd_source", "texture_name", "image_path"]
            }),
        },
        ToolDef {
            name: "gta_texture_search_web",
            description: "Pesquisa na INTERNET material para texturas e elementos para encaixar em imagens: texturas tileáveis fotoescaneadas CC0 do Poly Haven (asfalto, tijolo, concreto, metal enferrujado, madeira, grama, terra, azulejo…) e fotos/imagens com licença Creative Commons do Openverse (Flickr, Wikimedia Commons…: placas, grafites, pôsteres, logotipos genéricos, objetos). Retorna cada resultado com `result_id`, título, autor, licença, link e tamanho, e uma FOLHA DE CONTATO numerada com as miniaturas para você escolher olhando. Depois use `gta_texture_fetch_web(source=result_id)`. Pesquise em inglês. Por padrão o Openverse só traz licenças que permitem modificação e uso comercial.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Termos em inglês (ex.: 'rusty metal', 'red brick wall', 'graffiti', 'cracked asphalt', 'wood planks', 'shop sign')." },
                    "kind": { "type": "string", "enum": ["any", "texture", "photo"], "default": "any", "description": "'texture' = só texturas tileáveis (Poly Haven); 'photo' = só fotos/imagens (Openverse); 'any' = ambos." },
                    "limit": { "type": "integer", "default": 12, "minimum": 1, "maximum": 16 },
                    "commercial_only": { "type": "boolean", "default": true, "description": "Openverse: só licenças que permitem modificação e uso comercial (recomendado para mods publicados)." }
                },
                "required": ["query"]
            }),
        },
        ToolDef {
            name: "gta_texture_fetch_web",
            description: "Baixa uma imagem da internet (um `result_id` de `gta_texture_search_web` ou uma URL direta de imagem) e a prepara para textura: recorta (`crop` em pixels ou frações 0..1), gira, espelha, remove uma cor de fundo (vira transparência, para elementos/recortes), redimensiona para potência de 2 (exigência do GTA SA) com `fit` cover/contain/stretch e, se pedido, torna tileável (sem emenda ao repetir). Salva um PNG (+ `.license.json` com fonte, autor e licença) na pasta compartilhada com o PhotoCraft e devolve o caminho e uma prévia. Use o `image_path` em: `gta_txd_upsert_texture` (substituir a textura inteira), camadas `{ kind: 'image' }` de `gta_txd_compose_layers` (encaixar o elemento sobre a textura existente) ou passos do PhotoCraft em `gta_txd_artcraft_edit` (`{ id: 'file.placeEmbedded', params: { path: image_path } }` cria a camada; depois `edit.transform`, blend, máscaras, estilos).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": "`result_id` ('polyhaven:...', 'openverse:...') ou URL http(s) de imagem." },
                    "resolution": { "type": "string", "enum": ["1k", "2k", "4k"], "default": "1k", "description": "Poly Haven: resolução do arquivo baixado." },
                    "crop": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4, "description": "[x, y, largura, altura] em pixels, ou frações 0..1 da imagem (ex.: [0.25, 0.1, 0.5, 0.5])." },
                    "rotate": { "type": "integer", "enum": [0, 90, 180, 270], "default": 0, "description": "Rotação horária em graus." },
                    "flip_horizontal": { "type": "boolean", "default": false },
                    "flip_vertical": { "type": "boolean", "default": false },
                    "remove_color": { "type": "string", "description": "Cor '#rrggbb' a tornar transparente (ex.: '#ffffff' para tirar o fundo branco de um elemento)." },
                    "remove_tolerance": { "type": "number", "default": 0.12, "minimum": 0, "maximum": 1 },
                    "width": { "type": "integer", "description": "Largura final (omitida: mantém proporção)." },
                    "height": { "type": "integer", "description": "Altura final (omitida: mantém proporção)." },
                    "fit": { "type": "string", "enum": ["cover", "contain", "stretch"], "default": "cover", "description": "cover = preenche e corta o excesso; contain = cabe inteiro com bordas transparentes; stretch = distorce." },
                    "power_of_two": { "type": "boolean", "default": true, "description": "Arredonda largura/altura para potência de 2 (o GTA SA pode travar sem isso)." },
                    "make_tileable": { "type": "boolean", "default": false, "description": "Mistura as bordas para a imagem repetir sem emenda (fotos usadas como textura de parede/chão)." },
                    "output_name": { "type": "string", "description": "Nome do PNG gerado (sem extensão)." }
                },
                "required": ["source"]
            }),
        },
        ToolDef {
            name: "gta_txd_transform",
            description: "Aplica transformações em um .txd: remove, resize, flip_vertical, generate_mipmaps, clear_mipmaps, compress, decompress ou zmodeler_rename_alphas.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string" },
                    "operation": {
                        "type": "string",
                        "enum": ["remove", "resize", "flip_vertical", "generate_mipmaps", "clear_mipmaps", "compress", "decompress", "zmodeler_rename_alphas"]
                    },
                    "texture_name": { "type": "string", "description": "Nome da textura alvo (omitir em operações em lote para aplicar a todas)." },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["txd_source", "operation"]
            }),
        },
        ToolDef {
            name: "gta_txd_contact_sheet",
            description: "Gera uma folha de contato (grid PNG multimodal) com thumbnails rotuladas de todas as texturas de um .txd (nome, resolução, compressão DXT e indicador de transparência) para a IA visualizar o dicionário inteiro em 1 chamada.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string", "description": "Nome do TXD (ex.: 'infernus', 'lae2roads.txd') ou caminho absoluto em disco." },
                    "columns": { "type": "integer", "default": 4, "minimum": 1, "maximum": 8 },
                    "thumb_size": { "type": "integer", "default": 128, "minimum": 64, "maximum": 256 },
                    "page": { "type": "integer", "default": 0, "minimum": 0 },
                    "max_items": { "type": "integer", "default": 24, "minimum": 1, "maximum": 64 },
                    "output_png_path": { "type": "string", "description": "Opcional: caminho para salvar a folha de contato em disco." }
                },
                "required": ["txd_source"]
            }),
        },
        ToolDef {
            name: "gta_txd_color_grade",
            description: "Aplica ajustes de cor não-destrutivos em 1 ou todas as texturas de um .txd: hue_shift, saturation, brightness, contrast, gamma, tint_color, grayscale, sepia, invert, posterize_levels, sharpen, blur_radius e troca seletiva de cor por faixa HSL (`replace_colors`).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string" },
                    "texture_name": { "type": "string", "description": "Opcional: nome da textura alvo (omitir para aplicar em todas as texturas do TXD)." },
                    "grade": {
                        "type": "object",
                        "description": "Especificação ColorGradeSpec: { hue_shift? (-180..180), saturation? (0..3, padrão 1), brightness? (-1..1), contrast? (0..3, padrão 1), gamma? (0.2..4, padrão 1), tint_color? ('#RRGGBB'), tint_strength? (0..1), grayscale?, sepia?, invert?, posterize_levels? (2..32), sharpen? (0..3), blur_radius? (0..16), replace_colors?: [{ from_hex, to_hex, hue_tolerance?, min_saturation?, preserve_luminance?, strength? }] }."
                    },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["txd_source", "grade"]
            }),
        },
        ToolDef {
            name: "gta_txd_alpha_edit",
            description: "Edita transparência e canal alfa de uma textura em um .txd: 'extract_alpha_png' (retorna PNG da máscara), 'chroma_key' (remove fundo colorido com tolerância/suavidade), 'apply_alpha_mask' (aplica PNG em tons de cinza) ou 'set_opacity' (promovendo automaticamente para DXT5).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string" },
                    "texture_name": { "type": "string" },
                    "action": { "type": "string", "enum": ["extract_alpha_png", "chroma_key", "apply_alpha_mask", "set_opacity"] },
                    "chroma_hex": { "type": "string", "default": "#00ff00", "description": "Cor de fundo a remover no modo chroma_key." },
                    "tolerance": { "type": "number", "default": 0.18 },
                    "softness": { "type": "number", "default": 0.08 },
                    "opacity": { "type": "number", "default": 1.0 },
                    "mask_image_path": { "type": "string", "description": "Caminho da imagem de máscara para action='apply_alpha_mask'." },
                    "output_png_path": { "type": "string", "description": "Opcional para action='extract_alpha_png'." },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["txd_source", "texture_name", "action"]
            }),
        },
        ToolDef {
            name: "gta_txd_compose_layers",
            description: "Compositor multi-camadas (Photoshop headless) direto em texturas .txd: combina imagens PNG externas, retângulos/faixas, círculos, gradientes e desgaste procedural (grunge, ferrugem, ruído, vinheta) com blend_modes (normal, multiply, screen, overlay, add, darken, lighten), opacidade e rotação.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string" },
                    "texture_name": { "type": "string" },
                    "base_color": { "type": "string", "description": "Opcional: cor hex #RRGGBB/#RRGGBBAA para substituir a base em vez de usar a textura atual." },
                    "canvas_width": { "type": "integer" },
                    "canvas_height": { "type": "integer" },
                    "layers": {
                        "type": "array",
                        "description": "Lista ordenada de camadas: { kind: 'image'|'rect'|'stripe'|'circle'|'gradient'|'weathering', blend_mode?, opacity?, image_path?, x?, y?, width?, height?, rotation_deg?, color?, color_end?, border_color?, border_width?, direction?, cx?, cy?, radius?, style? ('grunge'|'rust'|'noise'|'vignette'), intensity?, seed? }.",
                        "items": { "type": "object" }
                    },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "create_if_missing": { "type": "boolean", "default": false },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["txd_source", "texture_name", "layers"]
            }),
        },
        ToolDef {
            name: "gta_txd_draw_text_sign",
            description: "Renderiza letreiros, placas de rua, fachadas de lojas, outdoors ou estampas com tipografia TrueType real (Impact, Arial Bold, Consolas, Georgia, etc. ou .ttf customizado), contorno, sombra, fundo opcional e efeito de desgaste.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string" },
                    "texture_name": { "type": "string" },
                    "sign": {
                        "type": "object",
                        "description": "DrawTextSignSpec: { text (suporta '\\n'), font? ('impact'|'arial_bold'|'arial'|'consolas'|'georgia'|'verdana'|caminho .ttf), font_size?, color? ('#ffffff'), stroke_color?, stroke_width?, shadow_color?, shadow_offset?: [dx,dy], bg_color?, padding?, align? ('center'|'left'|'right'), x?, y?, wear? (0..1) }."
                    },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["txd_source", "texture_name", "sign"]
            }),
        },
        ToolDef {
            name: "gta_txd_create_from_spec",
            description: "Cria um novo dicionário .txd do zero a partir de uma lista de texturas (imagens em disco ou padrões procedurais: solid, gradient, checker, stripes, bricks, asphalt) já com compressão DXT e mipmaps.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_name": { "type": "string", "description": "Nome do novo .txd (ex.: 'minha_loja.txd')." },
                    "textures": {
                        "type": "array",
                        "description": "Lista de texturas: [{ name, mask_name?, image_path?, width?, height?, fill_color?, secondary_color?, pattern? ('solid'|'gradient'|'checker'|'stripes'|'bricks'|'asphalt'), compression?, generate_mipmaps? }].",
                        "items": { "type": "object" }
                    },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["txd_name", "textures"]
            }),
        },
        ToolDef {
            name: "gta_txd_batch_retexture_region",
            description: "Retexturização temática em massa de uma região inteira do mapa (ex.: 'LAe2' Grove Street, 'SFe', 'vegasE') ou lista de TXDs: aplica ColorGradeSpec, limite de resolução, compressão DXT e mipmaps salvando tudo isolado no ModLoader.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "region": { "type": "string", "description": "Região do mapa (ex.: 'LAe2', 'SFn', 'vegasE')." },
                    "txd_names": { "type": "array", "items": { "type": "string" }, "description": "Lista explícita opcional de nomes de TXD." },
                    "name_filter": { "type": "string", "description": "Filtro opcional de substring nos nomes de TXD (ex.: 'road', 'wall', 'veg')." },
                    "grade": { "type": "object", "description": "ColorGradeSpec aplicado a todas as texturas." },
                    "max_resolution": { "type": "integer", "description": "Opcional: limita dimensão máxima (ex.: 512 ou 1024)." },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "limit": { "type": "integer", "default": 40, "minimum": 1, "maximum": 200 },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["grade"]
            }),
        },
        ToolDef {
            name: "gta_mod_audit_assets",
            description: "Audita todos os .txd e .dff de uma pasta do ModLoader (ou diretório em disco): detecta texturas faltantes (incluindo cadeia txdp), dimensões fora de potência de 2, falta de mipmaps, DXT1 com transparência real, nomes > 31 chars e estima VRAM total — com opção `auto_fix: true`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mod_folder": mod_folder_prop,
                    "dir_path": { "type": "string", "description": "Opcional: caminho absoluto de pasta para auditar fora do ModLoader." },
                    "auto_fix": { "type": "boolean", "default": false, "description": "Se true, corrige automaticamente potência de 2, gera mipmaps ausentes e promove DXT1->DXT5 onde há transparência real." }
                }
            }),
        },
        ToolDef {
            name: "gta_txd_artcraft_status",
            description: "Verifica a integração com o ArtCraft / PhotoCraft MCP (`photocraft-cli.exe` e `photocraft.exe`), testa a conexão JSON-RPC com o servidor MCP do PhotoCraft, informa versão/quantidade de ferramentas, pasta compartilhada de staging e gera o bloco de configuração para clientes MCP.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "custom_cli_path": { "type": "string", "description": "Opcional: caminho explícito para photocraft-cli.exe." },
                    "bridge_addr": { "type": "string", "description": "Opcional: endereço '127.0.0.1:porta' de uma instância aberta do PhotoCraft iniciada com --control." }
                }
            }),
        },
        ToolDef {
            name: "gta_txd_artcraft_commands",
            description: "Consulta o catálogo vivo de comandos Photoshop-grade do ArtCraft / PhotoCraft MCP (camadas, curvas, níveis, hue/sat, estilos Drop Shadow/Bevel/Stroke, filtros Gaussian Blur/Sharpen, tipografia, máscaras, pincéis, Content-Aware Fill) com documentação exata de parâmetros.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "filter": { "type": "string", "description": "Filtro opcional por ID ou nome (ex.: 'blur', 'curves', 'levels', 'hue', 'layer', 'style', 'type', 'filter', 'paint', 'mask', 'fill')." },
                    "limit": { "type": "integer", "default": 60, "minimum": 1, "maximum": 250 },
                    "custom_cli_path": { "type": "string" }
                }
            }),
        },
        ToolDef {
            name: "gta_txd_artcraft_edit",
            description: "INTEGRAÇÃO TOTAL TXD ↔ ArtCraft / PhotoCraft MCP em 1 chamada: extrai a textura do .txd (ou cria canvas do zero), abre no servidor MCP do PhotoCraft (`photocraft-cli mcp`), executa toda a sequência de comandos Photoshop-grade (`steps`), opcionalmente salva projeto em camadas (.psd/.pcraft), reimporta automaticamente no .txd (com potência de 2, DXT1/DXT5 e mipmaps seguros no ModLoader) e retorna preview visual ANTES | DEPOIS.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string", "description": "Nome do .txd (ex.: 'elegy.txd', 'cj_ped.txd') ou caminho em disco." },
                    "texture_name": { "type": "string", "description": "Nome da textura alvo dentro do .txd." },
                    "steps": {
                        "type": "array",
                        "description": "Lista ordenada de comandos do PhotoCraft MCP: [{ id: 'image.adjustments.curves', params: {...} }, ...]. Use `gta_txd_artcraft_commands` para listar todos os IDs e parâmetros. Para colocar uma imagem do disco (ex.: o `image_path` de `gta_texture_fetch_web`) como NOVA CAMADA use { id: 'file.placeEmbedded', params: { path: '<caminho absoluto>', center?: [x, y], scale?: % } } — ela entra como camada ativa (Smart Object), então os passos seguintes (edit.transform, layer.layerStyle.*, modo de mesclagem, máscaras, layer.flatten) agem sobre ela. Se um passo falhar com stop_on_error, nada é salvo e a chamada devolve erro com o passo.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "string" },
                                "params": { "type": "object" }
                            },
                            "required": ["id"]
                        }
                    },
                    "stop_on_error": { "type": "boolean", "default": true },
                    "create_if_missing": { "type": "boolean", "default": false, "description": "Se true, cria um novo canvas no PhotoCraft caso a textura (ou o TXD) ainda não exista." },
                    "new_canvas": {
                        "type": "object",
                        "description": "Dimensões ao criar do zero: { width, height, background ('transparent'|'white'|'black'|'#rrggbb') }.",
                        "properties": {
                            "width": { "type": "integer", "default": 512 },
                            "height": { "type": "integer", "default": 512 },
                            "background": { "type": "string", "default": "transparent" }
                        }
                    },
                    "save_project_path": { "type": "string", "description": "Opcional: caminho absoluto .psd ou .pcraft para preservar o projeto editável com camadas." },
                    "bridge_addr": { "type": "string", "description": "Opcional: '127.0.0.1:porta' para executar ao vivo na janela aberta do PhotoCraft GUI." },
                    "control_token": { "type": "string", "description": "Token opcional quando bridge_addr exigir autenticação." },
                    "auto_power_of_two": { "type": "boolean", "default": true, "description": "Se true (padrão), ajusta automaticamente dimensões fora de potência de 2 para evitar crash no GTA SA." },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop,
                    "custom_cli_path": { "type": "string" }
                },
                "required": ["txd_source", "texture_name", "steps"]
            }),
        },
        ToolDef {
            name: "gta_txd_artcraft_batch",
            description: "Executa o mesmo pipeline de comandos do ArtCraft / PhotoCraft MCP em várias ou todas as texturas de um .txd em uma única sessão rápida, reimporta tudo no .txd (ModLoader seguro) e devolve o Contact Sheet visual multimodal do resultado.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string" },
                    "texture_names": { "type": "array", "items": { "type": "string" }, "description": "Lista opcional de nomes de texturas específicas; omitir processa todas (ou as que baterem em name_filter)." },
                    "name_filter": { "type": "string", "description": "Filtro opcional de substring no nome das texturas." },
                    "steps": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "string" },
                                "params": { "type": "object" }
                            },
                            "required": ["id"]
                        }
                    },
                    "stop_on_error": { "type": "boolean", "default": false },
                    "auto_power_of_two": { "type": "boolean", "default": true },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "limit": { "type": "integer", "default": 24, "minimum": 1, "maximum": 64 },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop,
                    "custom_cli_path": { "type": "string" }
                },
                "required": ["txd_source", "steps"]
            }),
        },
        ToolDef {
            name: "gta_txd_artcraft_handoff",
            description: "Ponte bidirecional entre GTA Studio TXD e ArtCraft / PhotoCraft (GUI ou servidor MCP externo): `action='export'` exporta 1 ou todas (`'*'`) as texturas para PNG/PSD/PCRAFT (com opção `open_gui: true` para abrir direto no PhotoCraft); `action='import'` traz de volta qualquer `.png`, `.psd`, `.pcraft`, `.webp`, `.tif`, `.jpg` ou `.dds` (convertendo .psd/.pcraft automaticamente via photocraft-cli) direto para o .txd com preview ANTES | DEPOIS.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["export", "import"] },
                    "txd_source": { "type": "string" },
                    "texture_name": { "type": "string", "description": "Nome da textura (ou '*' em action='export' para exportar todas)." },
                    "export_dir": { "type": "string", "description": "Pasta opcional de saída em action='export' (padrão: pasta compartilhada mcp-workspace do ArtCraft)." },
                    "export_format": { "type": "string", "enum": ["png", "psd", "pcraft", "tif", "webp"], "default": "png" },
                    "open_gui": { "type": "boolean", "default": false, "description": "Em action='export', abre automaticamente o arquivo exportado na GUI do PhotoCraft / ArtCraft." },
                    "edited_file_path": { "type": "string", "description": "Obrigatório em action='import': caminho do arquivo editado (.png, .psd, .pcraft, .webp, .tif, .jpg, .dds)." },
                    "auto_power_of_two": { "type": "boolean", "default": true },
                    "compression": { "type": "string", "enum": ["dxt1", "dxt3", "dxt5", "none"] },
                    "generate_mipmaps": { "type": "boolean", "default": true },
                    "create_if_missing": { "type": "boolean", "default": false },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop,
                    "custom_cli_path": { "type": "string" }
                },
                "required": ["action", "txd_source"]
            }),
        },

        // ==================== 4. MODELOS 3D .DFF & .COL ====================
        ToolDef {
            name: "gta_dff_inspect",
            description: "Inspeciona um modelo .dff (vértices, triângulos, SkinPLG/HAnimPLG, 2DFX, COL embutida) e verifica texturas faltantes contra a cadeia TXD do catálogo.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string", "description": "Nome do modelo (ex.: 'infernus.dff') ou caminho em disco." }
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_dff_flip_uvs",
            description: "Inverte verticalmente todas as coordenadas UV de um .dff (correção clássica de texturas invertidas) e salva no ModLoader ou direto.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_col_inspect",
            description: "Inspeciona um arquivo de colisão .col (versão, esferas, caixas, faces e bounds).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "col_source": { "type": "string" }
                },
                "required": ["col_source"]
            }),
        },
        ToolDef {
            name: "gta_dff_render_uv_map",
            description: "Renderiza o mapa UV (wireframe dos triângulos) de um .dff em PNG multimodal, opcionalmente sobreposto à textura atual do .txd — permite à IA saber exatamente onde cada parte do modelo (capô, porta, fachada, camiseta) cai na textura.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string", "description": "Nome do modelo (ex.: 'elegy.dff') ou caminho em disco." },
                    "geometry_index": { "type": "integer", "description": "Opcional: índice da geometria (omitir para todas)." },
                    "material_index": { "type": "integer", "description": "Opcional: índice do material." },
                    "texture_filter": { "type": "string", "description": "Opcional: filtra splits pela textura difusa (ex.: 'remap', 'body')." },
                    "size": { "type": "integer", "default": 512, "minimum": 256, "maximum": 1024 },
                    "overlay_txd": { "type": "boolean", "default": true, "description": "Se true, desenha a textura atual do TXD por baixo do wireframe UV." },
                    "txd_source": { "type": "string", "description": "Opcional: força um arquivo/nome de TXD específico para o fundo." },
                    "output_png_path": { "type": "string" }
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_dff_render_preview_3d",
            description: "Renderiza um modelo .dff + .txd (inclusive recém-salvos no ModLoader!) em 4 ângulos 3D simultâneos (grid 2x2: 3/4 Frente, Frente, Lateral e Costas) usando o motor WebGL2 do GTA Studio via Live Bridge (127.0.0.1:47892) e retorna o PNG multimodal para a IA inspecionar o mod pronto.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string", "description": "Nome do modelo (ex.: 'infernus') ou caminho absoluto do .dff no ModLoader/disco." },
                    "txd_source": { "type": "string", "description": "Opcional: nome do TXD ou caminho absoluto do .txd modificado." },
                    "lighting_mode": { "type": "string", "enum": ["studio", "day", "night"], "default": "studio" },
                    "night_blend": { "type": "number", "default": 0.0, "description": "0.0 = Dia, 1.0 = Noite (usa Night Vertex Colors e 2DFX)." },
                    "size": { "type": "integer", "default": 768, "minimum": 384, "maximum": 1024 }
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_dff_edit_materials",
            description: "Edição cirúrgica de materiais em um .dff preservando SkinPLG/HAnimPLG/COL: renomear diffuse_texture/alpha_mask, alterar cor RGBA (incluindo pintura primária/secundária de veículos), ambient/specular/diffuse, adicionar/editar Specular Material (0x0253F2F6) e Reflection/EnvMap (0x0253F2FC).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "patches": {
                        "type": "array",
                        "description": "Lista de patches: [{ geometry_index?, material_index?, match_texture?, diffuse_texture?, alpha_mask?, color?: [r,g,b,a], ambient?, specular?, diffuse?, specular_level?, specular_texture?, reflection_intensity? }].",
                        "items": { "type": "object" }
                    },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["dff_source", "patches"]
            }),
        },
        ToolDef {
            name: "gta_dff_edit_vertex_colors",
            description: "Edita Prelight Diurno (GEOM_FLAG_PRELIT) e Prelight Noturno (ExtraVertColor 0x0253F2F9) de um .dff: ajustar brilho, tingir cores noturnas (ex.: neon), definir cor uniforme ou gerar canal noturno automaticamente a partir do diurno.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "spec": {
                        "type": "object",
                        "description": "{ geometry_index?, channel: 'day'|'night'|'both', brightness_mult?, tint_color?: [r,g,b,a], tint_strength?, set_uniform_color?: [r,g,b,a], generate_night_from_day?, night_scale? }."
                    },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["dff_source", "spec"]
            }),
        },
        ToolDef {
            name: "gta_dff_transform_geometry",
            description: "Transforma geometria 3D e UVs de um .dff preservando plugins e recalculando bounding_sphere automaticamente: scale [sx,sy,sz], translate [tx,ty,tz], rotate_deg [rx,ry,rz], uv_scale [su,sv], uv_offset [ou,ov], uv_flip_u/v e recompute_normals.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "spec": {
                        "type": "object",
                        "description": "{ geometry_index?, scale?: [x,y,z], translate?: [x,y,z], rotate_deg?: [rx,ry,rz], uv_scale?: [u,v], uv_offset?: [u,v], uv_flip_u?, uv_flip_v?, recompute_normals? }."
                    },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["dff_source", "spec"]
            }),
        },
        ToolDef {
            name: "gta_dff_edit_2dfx",
            description: "Adiciona, substitui ou limpa efeitos 2DFX (chunk 0x0253F2F8 — luzes pontuais, néon de fachada, coronas 'coronastar' e sombras) embutidos em uma geometria de um .dff.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "geometry_index": { "type": "integer", "default": 0 },
                    "clear_existing": { "type": "boolean", "default": false },
                    "add_lights": {
                        "type": "array",
                        "description": "Lista de luzes 2DFX: [{ position: [x,y,z], color?: [r,g,b,a], corona_far_clip?, pointlight_range?, corona_size?, shadow_size?, corona_show_mode?, corona_enable_reflection?, corona_tex?, shadow_tex? }].",
                        "items": { "type": "object" }
                    },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_dff_export_obj",
            description: "Exporta um modelo .dff para Wavefront .obj + .mtl (e opcionalmente exporta as texturas .png correspondentes ao lado).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "output_obj_path": { "type": "string", "description": "Caminho absoluto do arquivo .obj de destino." },
                    "export_textures": { "type": "boolean", "default": true }
                },
                "required": ["dff_source", "output_obj_path"]
            }),
        },
        ToolDef {
            name: "gta_col_generate_from_dff",
            description: "Gera um arquivo de colisão .col (formato COL3 oficial do GTA San Andreas) com bounding box, bounding sphere, vértices e faces a partir da geometria de um .dff.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "model_name": { "type": "string", "description": "Opcional: nome interno do modelo no COL3 (padrão = nome do arquivo DFF)." },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["dff_source"]
            }),
        },

        // ==================== 5. MAPA 3D (.IPL, .IDE, TIMECYC) ====================
        ToolDef {
            name: "gta_map_list_regions",
            description: "Lista todos os arquivos .ipl do mapa (texto e binários *_stream*.ipl) agrupados por região e macro-zona.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "region_filter": { "type": "string", "description": "Filtro opcional (ex.: 'LAn', 'LAe', 'SF', 'Vegas')." }
                }
            }),
        },
        ToolDef {
            name: "gta_map_load_ipl",
            description: "Carrega e retorna as instâncias de objetos posicionados em um arquivo .ipl (texto ou binário).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ipl_query": { "type": "string", "description": "Nome do arquivo IPL (ex.: 'LAe.ipl', 'lae_stream0.ipl') ou key retornada por gta_map_list_regions." },
                    "query": { "type": "string", "description": "Filtro opcional por nome de modelo ou ID." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 1000, "default": 150 }
                },
                "required": ["ipl_query"]
            }),
        },
        ToolDef {
            name: "gta_map_decompile_ipl",
            description: "Descompila um arquivo .ipl binário (bnry) para formato texto legível (inst, cars, cull, etc.).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ipl_query": { "type": "string" }
                },
                "required": ["ipl_query"]
            }),
        },
        ToolDef {
            name: "gta_map_mutate_ipl",
            description: "Adiciona, move/rotaciona (update) ou remove (delete) objetos 3D em um arquivo .ipl (texto ou binário), salvando no ModLoader ou direto.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ipl_query": { "type": "string" },
                    "mutations": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "action": { "type": "string", "enum": ["add", "update", "delete"] },
                                "index": { "type": "integer", "description": "Índice 0-based da instância no IPL (para update/delete)." },
                                "model_id": { "type": "integer" },
                                "model_name": { "type": "string" },
                                "pos": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                                "rot": { "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4, "description": "Quaternion GTA [qx, qy, qz, qw]." },
                                "interior": { "type": "integer" },
                                "lod": { "type": "integer" }
                            },
                            "required": ["action"]
                        }
                    },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["ipl_query", "mutations"]
            }),
        },
        ToolDef {
            name: "gta_map_update_ide",
            description: "Edita a definição de um objeto em um arquivo .ide (TXD, draw_distance, flags, time_on, time_off), salvando no ModLoader ou direto.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ide_rel_path": { "type": "string", "description": "Caminho relativo do .ide (ex.: 'data/maps/LA/LAe.ide')." },
                    "model_id": { "type": "integer" },
                    "model_name": { "type": "string" },
                    "txd_name": { "type": "string" },
                    "draw_distance": { "type": "number" },
                    "flags": { "type": "integer" },
                    "time_on": { "type": "integer" },
                    "time_off": { "type": "integer" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["ide_rel_path", "model_id", "model_name", "txd_name", "draw_distance", "flags"]
            }),
        },
        ToolDef {
            name: "gta_map_get_timecyc",
            description: "Lê os climas e horários do data/timecyc.dat (cores do céu, sol, iluminação ambiente, neblina e distância de visão).",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "gta_enex_list",
            description: "Lista os ENEX (marcadores de entrada/saída de interiores) dos .ipl que o jogo carrega, na ordem do gta.dat (lendo a cópia do ModLoader quando existe). Para cada marcador: uid, nome, arquivo, interior onde ele fica, posição e área do marcador, flags (com nomes), e `on_enter_goes_to` = onde o jogador aparece ao entrar (posição, interior, heading em graus e direção para onde fica virado), vindo do outro marcador com o mesmo nome. Mostra também o total contra o limite do jogo (400 no original, ou o valor de um limit adjuster encontrado em .ini) e, se `savegame` for informado, se cada ENEX está ativado naquele save (bloco 25). Use os uids em `gta_enex_edit`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Parte do nome do ENEX (ex.: 'CARLS', 'SVLASM', 'BARBERS')." },
                    "interior": { "type": "integer", "description": "Só marcadores deste interior (0 = mundo aberto)." },
                    "near": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": "[x, y, raio]: só marcadores cujo marcador ou ponto de saída está a até `raio` metros (2D)." },
                    "file": { "type": "string", "description": "Só deste .ipl (ex.: 'LAs2.IPL' ou 'data/maps/interior/int_LA.ipl')." },
                    "uids": { "type": "array", "items": { "type": "integer" }, "description": "Só estes uids." },
                    "savegame": { "type": "string", "description": "Opcional: slot 1..8 ou arquivo .b para mostrar `savegame_enabled` de cada ENEX." },
                    "savegame_dir": { "type": "string", "description": "Pasta opcional dos savegames." },
                    "mod_folder": mod_folder_prop
                }
            }),
        },
        ToolDef {
            name: "gta_enex_edit",
            description: "Cria, edita, move e exclui ENEX (entradas/saídas de interiores) e salva os .ipl alterados no ModLoader (padrão) ou direto no jogo (com backup e histórico). Operações (`op`): 'update' (uid + campos), 'move' (uid + offset [dx,dy,dz], part 'marker' ou 'exit'), 'delete' (uid), 'create' (um marcador) e 'create_pair' (entrada + saída ligadas pelo mesmo nome: entrar numa leva ao exit_pos/heading da outra). Campos: name, marker_pos, marker_rot_rad, size [largura, profundidade], exit_pos (onde o jogador aparece ao chegar por ESTE marcador), exit_heading_deg (0 = norte, 90 = oeste, 180 = sul, 270 = leste), interior (onde o marcador fica), flags, sky, num_peds, time_on, time_off, field7, file. Sem `file`, um marcador novo vai para o .ipl do ENEX mais próximo no mesmo interior. Responde com o total contra o limite (400 no jogo original, ou o do limit adjuster) e avisa se passar.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "operations": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "properties": {
                                "op": { "type": "string", "enum": ["update", "move", "delete", "create", "create_pair"] },
                                "uid": { "type": "integer", "description": "uid de gta_enex_list (update/move/delete)." },
                                "part": { "type": "string", "enum": ["marker", "exit"], "description": "move: o marcador (padrão) ou o ponto de saída." },
                                "offset": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                                "name": { "type": "string" },
                                "marker_pos": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                                "marker_rot_rad": { "type": "number" },
                                "size": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
                                "exit_pos": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                                "exit_heading_deg": { "type": "number" },
                                "interior": { "type": "integer" },
                                "flags": { "type": "integer", "description": "Bits: 0x4 cria par ligado, 0x20 carros, 0x40 motos, 0x80 bloqueia a pé, 0x4000 ativado, 0x8000 apagar..." },
                                "sky": { "type": "integer" },
                                "num_peds": { "type": "integer" },
                                "time_on": { "type": "integer" },
                                "time_off": { "type": "integer" },
                                "field7": { "type": "number" },
                                "file": { "type": "string" },
                                "ground_level": { "type": "boolean", "description": "create/create_pair: as posições são do chão; soma 1 m (altura do jogador)." },
                                "entrance": { "type": "object", "description": "create_pair: campos do marcador de entrada (marker_pos obrigatório; interior padrão 0)." },
                                "exit": { "type": "object", "description": "create_pair: campos do marcador do outro lado (marker_pos e interior obrigatórios)." }
                            },
                            "required": ["op"]
                        }
                    },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["operations"]
            }),
        },

        // ==================== 6. ANIMAÇÕES .IFP ====================
        ToolDef {
            name: "gta_ifp_inspect",
            description: "Inspeciona um pacote de animações .ifp (ex.: ped.ifp, colt45.ifp) listando animações, ossos, duração e keyframes.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ifp_source": { "type": "string" }
                },
                "required": ["ifp_source"]
            }),
        },
        ToolDef {
            name: "gta_ifp_edit",
            description: "Edita um pacote .ifp: rename, duplicate, delete, remove_trans_keys, convert_version (anp3/anpk) ou merge com outro .ifp.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ifp_source": { "type": "string" },
                    "operation": { "type": "string", "enum": ["rename", "duplicate", "delete", "remove_trans_keys", "convert_version", "merge"] },
                    "anim_name": { "type": "string" },
                    "new_name": { "type": "string" },
                    "merge_ifp_source": { "type": "string" },
                    "target_version": { "type": "string", "enum": ["anp3", "anpk"] },
                    "output_path": { "type": "string" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["ifp_source", "operation"]
            }),
        },

        // ==================== 7. DATA — VEÍCULOS ====================
        ToolDef {
            name: "gta_handling_query",
            description: "Consulta parâmetros físicos de veículos em data/handling.cfg (massa, velocidade máxima, aceleração, tração, suspensão, freios, flags).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Filtro por nome do veículo (ex.: 'INFERNUS', 'BANSHEE')." },
                    "section": { "type": "string", "enum": ["standard", "bikes", "boats", "flying", "all"], "default": "standard" },
                    "limit": { "type": "integer", "default": 25 }
                }
            }),
        },
        ToolDef {
            name: "gta_handling_patch",
            description: "Aplica um patch parcial nos parâmetros físicos de um veículo em data/handling.cfg (ex.: transmission_max_velocity, f_mass, transmission_engine_acceleration, handling_flags).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "vehicle_identifier": { "type": "string", "description": "Identificador do veículo em handling.cfg (ex.: 'INFERNUS')." },
                    "section": { "type": "string", "enum": ["standard", "bikes", "boats", "flying"], "default": "standard" },
                    "patch": { "type": "object", "description": "Objeto JSON com os campos a atualizar." },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["vehicle_identifier", "patch"]
            }),
        },
        ToolDef {
            name: "gta_vehicles_ide_query",
            description: "Consulta definições de veículos em data/vehicles.ide (ID, modelo, TXD, tipo, handling_id, classe, frequência, escala de rodas).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "default": 40 }
                }
            }),
        },
        ToolDef {
            name: "gta_vehicles_ide_patch",
            description: "Aplica um patch parcial em um veículo no data/vehicles.ide.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "vehicle_query": { "type": "string", "description": "ID numérico (ex.: '411') ou model_name (ex.: 'infernus')." },
                    "patch": { "type": "object" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["vehicle_query", "patch"]
            }),
        },
        ToolDef {
            name: "gta_carcols_query",
            description: "Consulta a paleta global RGB e variações de cores de veículos em data/carcols.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "vehicle_query": { "type": "string", "description": "Filtro opcional por nome de veículo." },
                    "include_palette": { "type": "boolean", "default": true }
                }
            }),
        },
        ToolDef {
            name: "gta_carcols_patch",
            description: "Adiciona cor RGB na paleta global e/ou altera/adiciona variações de pintura de um veículo em data/carcols.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "add_palette_color": {
                        "type": "object",
                        "properties": {
                            "r": { "type": "integer", "minimum": 0, "maximum": 255 },
                            "g": { "type": "integer", "minimum": 0, "maximum": 255 },
                            "b": { "type": "integer", "minimum": 0, "maximum": 255 },
                            "name": { "type": "string" }
                        },
                        "required": ["r", "g", "b"]
                    },
                    "vehicle_name": { "type": "string" },
                    "set_variations": { "type": "array", "items": { "type": "array", "items": { "type": "integer" } } },
                    "add_variation": { "type": "array", "items": { "type": "integer" } },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                }
            }),
        },
        ToolDef {
            name: "gta_carmods_query",
            description: "Consulta peças de tuning compatíveis por veículo e grupos de rodas em data/carmods.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "vehicle_query": { "type": "string" }
                }
            }),
        },
        ToolDef {
            name: "gta_groups_query",
            description: "Consulta grupos de veículos (data/cargrp.dat) ou grupos de pedestres (data/pedgrp.dat).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["cargrp", "pedgrp"] },
                    "query": { "type": "string" }
                },
                "required": ["kind"]
            }),
        },
        ToolDef {
            name: "gta_groups_patch",
            description: "Edita membros de um grupo em data/cargrp.dat ou data/pedgrp.dat (substituir lista, adicionar ou remover membros).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["cargrp", "pedgrp"] },
                    "group_query": { "type": "string", "description": "Índice do grupo ou nome (ex.: 'Grove Street', '0')." },
                    "set_members": { "type": "array", "items": { "type": "string" } },
                    "add_members": { "type": "array", "items": { "type": "string" } },
                    "remove_members": { "type": "array", "items": { "type": "string" } },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["kind", "group_query"]
            }),
        },

        // ==================== 8. DATA — PEDESTRES & POPULAÇÃO ====================
        ToolDef {
            name: "gta_peds_query",
            description: "Consulta pedestres em data/peds.ide, atributos em data/pedstats.dat e relações entre grupos/gangues em data/ped.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "enum": ["peds_ide", "ped_stats", "ped_relations"], "default": "peds_ide" },
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "default": 40 }
                }
            }),
        },
        ToolDef {
            name: "gta_peds_patch",
            description: "Aplica patch parcial em um pedestre (peds.ide), perfil de IA/combate (pedstats.dat) ou relações de respeito/ódio (ped.dat).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "enum": ["peds_ide", "ped_stats", "ped_relations"] },
                    "target_key": { "type": "string", "description": "ID/model_name (peds_ide), stat name (ped_stats) ou ped_type (ped_relations)." },
                    "patch": { "type": "object" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["source", "target_key", "patch"]
            }),
        },
        ToolDef {
            name: "gta_popcycle_query",
            description: "Consulta o ciclo de população e tráfego por zona e horário em data/popcycle.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "zone_query": { "type": "string" }
                }
            }),
        },
        ToolDef {
            name: "gta_popcycle_patch",
            description: "Edita densidade de pedestres/tráfego de uma zona e faixa horária em data/popcycle.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "zone_query": { "type": "string" },
                    "schedule": { "type": "string", "enum": ["weekday", "weekend"], "default": "weekday" },
                    "time_slot_index": { "type": "integer", "minimum": 0, "maximum": 11 },
                    "patch": { "type": "object" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["zone_query", "time_slot_index", "patch"]
            }),
        },

        // ==================== 9. DATA — ARMAS & COMBATE ====================
        ToolDef {
            name: "gta_weapons_query",
            description: "Consulta armas de fogo, melee e offsets em data/weapon.dat ou combos corpo-a-corpo em data/melee.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "enum": ["weapon_dat", "melee_dat"], "default": "weapon_dat" },
                    "query": { "type": "string" }
                }
            }),
        },
        ToolDef {
            name: "gta_weapons_patch",
            description: "Aplica patch parcial em uma arma em data/weapon.dat (dano, munição, alcance, precisão, velocidade, flags) ou combo em data/melee.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "enum": ["weapon_dat", "melee_dat"], "default": "weapon_dat" },
                    "target_key": { "type": "string", "description": "Nome da arma (ex.: 'M4', 'AK47', 'DESERT_EAGLE') ou nome do combo (melee_dat)." },
                    "skill_level": { "type": "integer", "description": "Opcional em weapon_dat (0=Poor, 1=Std, 2=Pro); omitir para atualizar todos os níveis." },
                    "is_melee": { "type": "boolean", "default": false },
                    "patch": { "type": "object" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["target_key", "patch"]
            }),
        },

        // ==================== 10. DATA — CIDADE & LOJAS (SHOPPING.DAT) ====================
        ToolDef {
            name: "gta_shopping_query",
            description: "Consulta lojas e itens (roupas, armas, tatuagens, lanches, oficinas/carmods) em data/shopping.dat.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "shop_query": { "type": "string" },
                    "item_query": { "type": "string" }
                }
            }),
        },
        ToolDef {
            name: "gta_shopping_patch",
            description: "Edita, adiciona, remove ou move itens entre lojas em data/shopping.dat (preços, respeito, calorias, sexy, etc.).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "shop_name": { "type": "string" },
                    "action": { "type": "string", "enum": ["update_item", "add_item", "remove_item", "move_item"] },
                    "item_name": { "type": "string" },
                    "target_shop_name": { "type": "string" },
                    "patch": { "type": "object" },
                    "new_item": { "type": "object" },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["shop_name", "action"]
            }),
        },

        // ==================== 11. LEGENDAS .GXT ====================
        ToolDef {
            name: "gta_gxt_list_languages",
            description: "Lista os arquivos de idioma .gxt disponíveis na pasta text/ (ex.: american.gxt, spanish.gxt).",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "gta_gxt_search",
            description: "Busca chaves, hashes CRC32 ou textos dentro de um arquivo .gxt (ex.: american.gxt).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "gxt_name": { "type": "string", "default": "american.gxt" },
                    "table": { "type": "string", "description": "Filtro opcional de tabela (ex.: 'MAIN', 'INTRO1')." },
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "default": 100 }
                }
            }),
        },
        ToolDef {
            name: "gta_gxt_patch_entries",
            description: "Edita, adiciona ou remove múltiplas legendas/textos em um .gxt preservando a codificação de acentos e códigos ~r~/~g~ do GTA SA.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "gxt_name": { "type": "string", "default": "american.gxt" },
                    "patches": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "table": { "type": "string", "default": "MAIN" },
                                "key": { "type": "string", "description": "Nome da chave (ex.: 'INFERNU') ou hash hex ('0x1234ABCD')." },
                                "text": { "type": "string" },
                                "delete": { "type": "boolean", "default": false }
                            },
                            "required": ["key"]
                        }
                    },
                    "save_mode": save_mode_prop,
                    "mod_folder": mod_folder_prop
                },
                "required": ["patches"]
            }),
        },
        ToolDef {
            name: "gta_gxt_hash",
            description: "Calcula o hash CRC32 (JAMCRC) usado pelo GTA San Andreas para uma chave GXT.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string" }
                },
                "required": ["key"]
            }),
        },
        ToolDef {
            name: "gta_gxt_list_missions",
            description: "Lista todas as missões e atividades do GTA San Andreas agrupadas por Ato/Categoria em ordem cronológica (11 grupos, 127 tabelas, 9 subgrupos da tabela MAIN) junto com o catálogo de 36 personagens (speakers) e seus modelos .dff/.txd.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "group": { "type": "string", "description": "Filtro opcional por ID ou título do grupo/ato (ex.: 'act1', 'badlands', 'san_fierro', 'las_venturas', 'schools')." },
                    "query": { "type": "string", "description": "Filtro opcional por título da missão, personagem/giver ou nome interno da tabela (ex.: 'Drive-Thru', 'Big Smoke', 'SWEET3')." }
                }
            }),
        },
        ToolDef {
            name: "gta_gxt_get_mission_script",
            description: "Retorna o roteiro completo de uma missão (ou subgrupo da tabela MAIN) em ordem cronológica, informando para cada linha: contexto (cutscene, ingame, objective, tip, fail, ui), cena, quem falou (speaker_id, speaker_name, modelo 3D .dff/.txd), chave/hash GXT e texto atual do arquivo .gxt pronto para edição via gta_gxt_patch_entries.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mission": { "type": "string", "description": "Nome interno da tabela GXT (ex.: 'INTRO1', 'SWEET3', 'RIOT4', 'MAIN') ou título da missão (ex.: 'Drive-Thru', 'Wrong Side of the Tracks', 'End of the Line')." },
                    "gxt_name": { "type": "string", "default": "american.gxt", "description": "Arquivo de legendas (ex.: 'american.gxt', 'spanish.gxt')." },
                    "context": { "type": "string", "enum": ["all", "cutscene", "ingame", "objective", "tip", "fail", "ui"], "default": "all", "description": "Filtra por contexto da linha." },
                    "speaker": { "type": "string", "description": "Filtra apenas falas de um personagem específico (ex.: 'cj', 'smoke', 'sweet', 'ryder', 'tenpenny', 'woozie', 'catalina')." },
                    "main_subgroup": { "type": "string", "description": "Usado quando mission='MAIN' para filtrar um dos 9 subgrupos (ex.: 'main_menus_fe', 'main_vehicles', 'main_zones', 'main_girlfriends')." },
                    "limit": { "type": "integer", "default": 400, "description": "Máximo de linhas retornadas (até 1000)." }
                },
                "required": ["mission"]
            }),
        },

        // ==================== 12. ÁUDIO, MODLOADER, INTEGRIDADE & HISTÓRICO ====================
        ToolDef {
            name: "gta_audio_scan",
            description: "Escaneia a biblioteca de áudio do jogo (bancos SFX e pacotes de Streams/Rádios).",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "gta_modloader_overview",
            description: "Inspeciona o ModLoader: status de instalação, pastas de mods, prioridades do modloader.ini, mods ignorados e conflitos de arquivos entre mods.",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDef {
            name: "gta_modloader_manage_folder",
            description: "Cria, renomeia ou remove uma pasta de mod dentro de modloader/ (ideal para isolar um novo mod criado pela IA).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["create", "rename", "delete"] },
                    "folder_name": { "type": "string" },
                    "new_name": { "type": "string" }
                },
                "required": ["action", "folder_name"]
            }),
        },
        ToolDef {
            name: "gta_integrity_compare",
            description: "Compara os arquivos do jogo (data/, models/*.txd, audio/ ou um .img específico) contra o manifesto oficial vanilla do GTA San Andreas.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "category": { "type": "string", "enum": ["data", "models_txd", "audio", "all", "img"], "default": "all" },
                    "img_path": { "type": "string", "description": "Obrigatório quando category='img' (ex.: 'gta3.img')." }
                }
            }),
        },
        ToolDef {
            name: "gta_history_list",
            description: "Retorna o histórico persistente de modificações (feitas pela GUI do GTA Studio e por agentes MCP; os dois logs são unificados), mais recentes primeiro. Cada entrada traz `id`, `source` ('mcp' ou vazio = app), `via_modloader`, `targets`, `backups` (estado anterior de cada arquivo/entrada de .img gravado diretamente no jogo — se não estiver vazio a alteração pode ser desfeita com `gta_history_revert`), `reverts_id` (esta entrada é uma reversão) e `reverted_by` (já foi revertida).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "default": 50 }
                }
            }),
        },
        ToolDef {
            name: "gta_history_revert",
            description: "Desfaz uma alteração direta do histórico (do app ou do MCP): cada arquivo/entrada de .img que ela tocou volta ao conteúdo que tinha logo antes. O estado atual é guardado antes, então a reversão também aparece no histórico e pode ser revertida. Só funciona para entradas com `backups` (gravações diretas); alterações via ModLoader não tocam o jogo — remova o arquivo da pasta do mod.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "`id` da entrada em `gta_history_list`." }
                },
                "required": ["id"]
            }),
        },
        ToolDef {
            name: "gta_backup_list_originals",
            description: "Lista todos os arquivos e entradas de .img do jogo que o GTA Studio (app ou MCP) já alterou diretamente e cujo original está guardado em `<GTA>/gta-studio-backups/originais/`. Para cada um diz se ainda difere do original (`modified`) ou se foi criado pelo GTA Studio (`created`, não existia no jogo).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "only_modified": { "type": "boolean", "default": false, "description": "Mostrar só os que ainda diferem do original." }
                }
            }),
        },
        ToolDef {
            name: "gta_backup_restore_original",
            description: "Restaura um arquivo (ou uma entrada dentro de um .img) para a versão original do jogo, de antes da primeira alteração do GTA Studio. Se ele não existia no jogo, é removido. O estado atual é guardado antes (a restauração pode ser revertida pelo histórico).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "file_path": { "type": "string", "description": "Caminho absoluto ou relativo à pasta do GTA (ex.: 'data/handling.cfg', 'models/gta3.img'), como em `gta_backup_list_originals`." },
                    "img_entry": { "type": "string", "description": "Entrada dentro do .img (ex.: 'infernus.txd'), quando file_path é um .img." }
                },
                "required": ["file_path"]
            }),
        },
        ToolDef {
            name: "gta_txd_original_diff",
            description: "Compara as texturas de um TXD com a versão original do jogo (a cópia guardada antes da primeira alteração direta; se o arquivo nunca foi alterado diretamente, o próprio arquivo do jogo). Retorna as texturas alteradas, adicionadas e removidas. Com `compare_path` compara outro TXD (ex.: a cópia no ModLoader) contra o original do jogo.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string", "description": "Nome do TXD no jogo (ex.: 'infernus' / 'infernus.txd', também dentro dos .img) ou caminho." },
                    "compare_path": { "type": "string", "description": "TXD a comparar com o original do jogo (ex.: 'modloader/gta-studio/infernus.txd'). Padrão: o TXD atual do jogo." }
                },
                "required": ["txd_source"]
            }),
        },
        ToolDef {
            name: "gta_txd_restore_original",
            description: "\"Resetar ao padrão\" de texturas: coloca de volta a versão original do jogo das texturas indicadas (ou de todas, se `textures` vazio) e salva. Texturas que não existem no original são removidas. Sem `compare_path` grava no ModLoader (padrão) ou direto no arquivo/entrada .img do jogo (save_mode='direct', com backup); com `compare_path` restaura dentro desse TXD e o regrava. Use `gta_txd_original_diff` antes para ver o que mudou.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "txd_source": { "type": "string", "description": "Nome do TXD no jogo (ex.: 'infernus.txd') ou caminho." },
                    "textures": { "type": "array", "items": { "type": "string" }, "description": "Nomes das texturas a restaurar. Vazio/omitido = TXD inteiro." },
                    "compare_path": { "type": "string", "description": "TXD a corrigir (ex.: a cópia no ModLoader). Padrão: o TXD do jogo." },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" }
                },
                "required": ["txd_source"]
            }),
        },
        // =====================================================================
        // GERENCIADOR DE EFFECTS (models/effects.fxp + models/effectsPC.txd)
        // =====================================================================
        ToolDef {
            name: "gta_fx_list_systems",
            description: "Lista os efeitos de partículas oficiais do jogo (models/effects.fxp): explosões, fogo, fumaça, água, sangue, faíscas, poeira etc. Cada um com nome interno, rótulo em PT, categoria, duração, se repete, emissores e texturas de effectsPC.txd usadas. Lê a cópia do ModLoader se existir (é a que o jogo carrega). Formato: `gta://docs/effects`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Filtro por nome, rótulo ou textura (ex.: 'explosion', 'fogo', 'smoke')." },
                    "category": { "type": "string", "description": "Filtro por categoria (veja `categories` no resultado)." }
                }
            }),
        },
        ToolDef {
            name: "gta_fx_get_system",
            description: "Dados completos de um efeito: cada emissor com matriz, texturas, blending, LOD e todos os blocos FX_INFO_* (EMRATE, SIZE, COLOUR, EMSPEED, FORCE...) com suas curvas de keyframes. O JSON de `system` é o aceito por `gta_fx_save_system`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Nome do sistema (ex.: 'explosion_medium', 'fire_car')." }
                },
                "required": ["name"]
            }),
        },
        ToolDef {
            name: "gta_fx_save_system",
            description: "Substitui (ou adiciona) um efeito em effects.fxp e salva o projeto: por padrão em modloader/<mod_folder>/models/effects.fxp (o jogo original fica intacto); save_mode='direct' grava models/effects.fxp com backup (reversível por `gta_history_revert`). Envie o objeto `system` obtido em `gta_fx_get_system`, alterado.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "system": { "type": "object", "description": "FxSystem completo (name, length, play_mode, prims[{name, matrix, texture_slots, alpha_on, src_blend, dst_blend, lod_start, lod_end, infos[{kind, time_mode_prt, channels, channel_order}]}], ...)." },
                    "add_if_missing": { "type": "boolean", "default": false, "description": "Criar o sistema se não existir." },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" }
                },
                "required": ["system"]
            }),
        },
        ToolDef {
            name: "gta_fx_list_textures",
            description: "Lista as texturas das partículas (models/effectsPC.txd): tamanho, compressão, alpha e quais efeitos usam cada uma.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Filtro por nome da textura." }
                }
            }),
        },
        ToolDef {
            name: "gta_fx_export_texture",
            description: "Retorna como imagem PNG uma textura de partícula de effectsPC.txd (e opcionalmente salva em `output_png_path`).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Nome da textura (ex.: 'cloudmasked', 'fireball6')." },
                    "output_png_path": { "type": "string" }
                },
                "required": ["name"]
            }),
        },
        ToolDef {
            name: "gta_fx_import_texture",
            description: "Substitui (ou adiciona) uma textura de partícula em effectsPC.txd a partir de um PNG/JPG, mantendo a compressão da textura substituída (novas usam DXT5 com alpha) e gerando mipmaps. Grava no ModLoader por padrão; save_mode='direct' grava models/effectsPC.txd com backup.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Nome da textura (até 31 caracteres)." },
                    "image_path": { "type": "string", "description": "Imagem de origem (PNG/JPG/BMP/TGA)." },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" }
                },
                "required": ["name", "image_path"]
            }),
        },
        // =====================================================================
        // 13. SAVEGAMES (.b) — EDITOR, GARAGENS, CASAS, BACKUPS & GUIA 100%
        // =====================================================================
        ToolDef {
            name: "gta_savegame_list",
            description: "Lista todos os arquivos de savegame (.b) do GTA San Andreas em Documents/GTA San Andreas User Files (ou pasta customizada), com slot, título da missão, dinheiro, % de progresso, checksum e contagem de backups.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dir_path": { "type": "string", "description": "Pasta opcional de savegames (omitir usa Documents/GTA San Andreas User Files)." }
                }
            }),
        },
        ToolDef {
            name: "gta_savegame_load",
            description: "Carrega todos os dados estruturados de um savegame (.b): Bloco 0 (relógio, clima old/new/forced, flags), CJ (posição, vida, colete, 13 slots de armas, roupas/cabelo/tatuagens CPedClothesDesc), dinheiro, bônus, 300 stats brutos (82 floats + 218 ints) & namoradas, carros nas 20 garagens (com 15 mods & paintjob), territórios de gangues (Bloco 10), 100 Gang Tags, 150 coletáveis e propriedades.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "save": { "type": "string", "description": "Caminho completo do .b, nome do arquivo (ex.: 'GTASAsf1.b') ou número do slot ('1'..'8')." },
                    "dir_path": { "type": "string", "description": "Pasta opcional de savegames." }
                },
                "required": ["save"]
            }),
        },
        ToolDef {
            name: "gta_savegame_edit",
            description: "Edita campos de um savegame (.b) preservando todos os blocos intactos e recalculando o checksum 32-bit. Suporta: clima (old_weather, new_weather, forced_weather 0..22 / -1=auto), dinheiro, vida, colete, hora/dia, flags/bônus, stats nomeados e todos os ~300 stats brutos (raw_float_stats 0..81, raw_int_stats 120..337), roupas/cabelo/tatuagens do CJ (clothes), territórios de gangues (gang_zones + conquer_los_santos_grove), coordenadas X/Y/Z ou 33 casas/safehouses (`safehouse` coloca o CJ em cima do disquete de save da casa, dentro do interior certo, com interior_id preenchido).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "save": { "type": "string", "description": "Caminho, nome ('GTASAsf1.b') ou slot ('1'..'8')." },
                    "dir_path": { "type": "string" },
                    "auto_backup": { "type": "boolean", "default": true },
                    "patch": {
                        "type": "object",
                        "description": "Campos a atualizar: save_name, version_id (u32 ex: 0x35DA8175=v1.00, 0x53455650=v2.00), money, health, armor, fighting_style (4=Standard, 5=Boxe, 6=KungFu, 7=MuayThai, 15=Rua/GrabKick, 16=Elbows), safehouse, pos_x, pos_y, pos_z, interior_id, game_hour, game_minute, game_weekday (0..6), old_weather (0..22), new_weather (0..22), forced_weather (-1..22), max_wanted_level, cheated, clear_cheated (bool), riot_mode, lose_stuff_wasted, lose_stuff_busted, infinite_run, fast_reload, fireproof, taxi_nitro, pimp_bonus, max_health_cap, max_armor_cap, stats ({...}), raw_float_stats ({'0'..'81': number}), raw_int_stats ({'120'..'337': integer}), clothes ({model_keys?, texture_keys?, items?}), gang_zones ({conquer_los_santos_grove?, zones?}), free_resprays (bool), free_bombs (bool), reveal_full_map (bool), no_cops_all_zones (bool), unlock_all_wardrobe (bool), complete_all_stunt_jumps (bool), unlock_all_interiors (bool), unlock_all_bridges (bool), fix_gym_glitch (bool), fix_madd_dogg_glitch (bool), delete_suspicious_radar_blips (bool), delete_radar_blips ([slot_index...]), gang_weapons ([{gang_index:0..9, weapon1?, weapon2?, weapon3?}]), ped_relations ([{ped_type:0..31, respect?, like?, ignore?, dislike?, hate?}]), car_generators ([{index, model_id?, color1?, color2?, remaining_spawns?}]), script_vars ({'<idx>': int})."
                    }
                },
                "required": ["save", "patch"]
            }),
        },
        ToolDef {
            name: "gta_savegame_put_garage_car",
            description: "Cria ou substitui um veículo personalizado (modelo 400..611, cores carcols.dat, até 15 peças de tuning via mod_names ou mod_ids numéricos 1000..1193, paintjob 0..3, nitro, hidráulica e proteções) em uma das 20 garagens/casas do Bloco 3 de um savegame (.b).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "save": { "type": "string", "description": "Caminho, nome ('GTASAsf1.b') ou slot ('1'..'8')." },
                    "garage_index": { "type": "integer", "minimum": 0, "maximum": 19, "description": "Índice da garagem (0=Johnson House, 1=Santa Maria Beach, 4=Verdant Meadows, 11=Mulholland, 17=Doherty Garage, etc.)." },
                    "slot_in_garage": { "type": "integer", "minimum": 0, "maximum": 3, "default": 0, "description": "Vaga dentro da garagem (0..3)." },
                    "model_id": { "type": "integer", "minimum": 400, "maximum": 611, "description": "Model ID do veículo (ex.: 411=Infernus, 562=Elegy, 522=NRG-500)." },
                    "color1": { "type": "integer", "default": 0 },
                    "color2": { "type": "integer", "default": 0 },
                    "color3": { "type": "integer", "default": 0 },
                    "color4": { "type": "integer", "default": 0 },
                    "mod_names": { "type": "array", "items": { "type": "string" }, "description": "Lista de nomes de peças carmods (ex.: ['spl_a_l_b', 'fbmp_a_l', 'exh_a_l', 'nto_b_tw'])." },
                    "mod_ids": { "type": "array", "items": { "type": "integer", "minimum": 1000, "maximum": 1193 }, "description": "Lista opcional de IDs numéricos de peças de tuning (ex.: [1010, 1087, 1074] para Nitro 10x, Hidráulica, Rodas Mega)." },
                    "nitros": { "type": "integer", "minimum": 0, "maximum": 10, "default": 0 },
                    "hydraulics": { "type": "boolean", "default": false },
                    "bulletproof": { "type": "boolean", "default": false },
                    "fireproof": { "type": "boolean", "default": false },
                    "explosion_proof": { "type": "boolean", "default": false },
                    "collision_proof": { "type": "boolean", "default": false },
                    "radio": { "type": "integer", "default": 5 },
                    "paintjob": { "type": "integer", "minimum": 0, "maximum": 3, "default": 0, "description": "Paintjob do veículo (0=Padrão/Sem, 1..3=Pinturas especiais)." },
                    "auto_backup": { "type": "boolean", "default": true }
                },
                "required": ["save", "garage_index", "model_id"]
            }),
        },
        ToolDef {
            name: "gta_savegame_delete_garage_car",
            description: "Remove/exclui um veículo armazenado em uma vaga de garagem do Bloco 3 de um savegame (.b), liberando o slot (zerando os 64 bytes da vaga) e recalculando o checksum.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "save": { "type": "string", "description": "Caminho, nome ('GTASAsf1.b') ou slot ('1'..'8')." },
                    "dir_path": { "type": "string" },
                    "garage_index": { "type": "integer", "minimum": 0, "maximum": 19, "description": "Índice da garagem (0..19)." },
                    "slot_in_garage": { "type": "integer", "minimum": 0, "maximum": 3, "default": 0, "description": "Vaga dentro da garagem (0..3)." },
                    "slot_index": { "type": "integer", "minimum": 0, "maximum": 79, "description": "Opcional: índice global da vaga (0..79), sobrescreve garage_index/slot_in_garage." },
                    "auto_backup": { "type": "boolean", "default": true }
                },
                "required": ["save"]
            }),
        },
        ToolDef {
            name: "gta_savegame_backup",
            description: "Gerencia backups e clonagem de savegames (.b): listar backups existentes, criar backup rotulado, restaurar um backup ou clonar um save para outro slot (1..8).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "create", "restore", "clone"] },
                    "save": { "type": "string", "description": "Caminho, nome ('GTASAsf1.b') ou slot ('1'..'8')." },
                    "dir_path": { "type": "string" },
                    "label": { "type": "string", "description": "Rótulo opcional ao criar backup." },
                    "backup_path": { "type": "string", "description": "Obrigatório quando action='restore'." },
                    "target_slot": { "type": "integer", "minimum": 1, "maximum": 8, "description": "Obrigatório quando action='clone'." }
                },
                "required": ["action", "save"]
            }),
        },
        ToolDef {
            name: "gta_savegame_completion",
            description: "Retorna o relatório de Completação 100% de um savegame (.b): progresso oficial (X/187), contadores de missões do Bloco 1, 100 Gang Tags, 50 Ferraduras, 50 Ostras, 50 Snapshots, Propriedades e coordenadas exatas dos coletáveis ainda pendentes.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "save": { "type": "string", "description": "Caminho, nome ('GTASAsf1.b') ou slot ('1'..'8')." },
                    "dir_path": { "type": "string" },
                    "include_pending_coords": { "type": "boolean", "default": false, "description": "Se true, inclui as coordenadas (x, y, z) de todos os coletáveis e propriedades ainda pendentes." }
                },
                "required": ["save"]
            }),
        },
        // =====================================================================
        // 14. MAP EDITOR PRO (COLISÕES .COL) & GXT VOICE MAP
        // =====================================================================
        ToolDef {
            name: "gta_map_get_collisions",
            description: "Extrai metadados e geometria de colisão (.col: esferas, caixas, vértices, faces e bounding box) para uma lista de modelos do mapa em gta3.img e models/coll/*.col.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "model_names": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Lista de nomes de modelos (ex.: ['veg_palm02', 'lamppost1', 'lae_cj_house'])."
                    }
                },
                "required": ["model_names"]
            }),
        },
        ToolDef {
            name: "gta_gxt_get_voice_map",
            description: "Consulta o mapeamento bit-exato de áudio/dublagem (bancos SFX/SCRIPT e cutscenes cuts.img) das legendas GXT por tabela de missão ou chave.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "table": { "type": "string", "description": "Filtro opcional de tabela GXT (ex.: 'INTRO1', 'SWEET3')." },
                    "key": { "type": "string", "description": "Filtro opcional de chave GXT (ex.: 'INT1_AA')." },
                    "limit": { "type": "integer", "default": 100 }
                }
            }),
        },
        // =====================================================================
        // 15. MODO DIRETOR — ESTÚDIO DE CINEMA AUTÔNOMO POR IA (LIVE BRIDGE)
        // =====================================================================
        ToolDef {
            name: "gta_director_search_assets",
            description: "Busca unificada de recursos para o Modo Diretor: locações icônicas de San Andreas, formatos de vídeo (`video_formats`: Horizontal 16:9 e Vertical 9:16 com grade de enquadramento + durações de 3s a 600s), animações IFP por intenção humana, os 17 bones de Attach, efeitos visuais VFX, curvas de transição/velocidade de keyframes, personagens (incluindo CJ com guarda-roupa completo), veículos, armas, objetos/props, roupas do CJ (`cj_wardrobe`) e modelos/texturas instalados no ModLoader.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "category": {
                        "type": "string",
                        "enum": ["all", "locations", "video_formats", "animations", "bones", "effects", "easings", "peds", "vehicles", "weapons", "props", "modloader", "cj_wardrobe"],
                        "default": "all",
                        "description": "Categoria a pesquisar (padrão 'all'; use 'video_formats' para formatos Horizontal 16:9 / Vertical 9:16 e limites de duração, 'cj_wardrobe' para roupas do CJ ou 'modloader' para ativos em modloader/)."
                    },
                    "query": {
                        "type": "string",
                        "description": "Termo de busca (ex.: 'cj', 'grove', 'talking', 'explosion', 'ease_out', 'terno', 'savanna')."
                    },
                    "limit": { "type": "integer", "default": 30, "minimum": 1, "maximum": 200 }
                }
            }),
        },
        ToolDef {
            name: "gta_director_cj_wardrobe",
            description: "ENCICLOPÉDIA TOTAL do Guarda-Roupa do CJ (player.img + data/shopping.dat + nomes oficiais de text/american.gxt): sabe exatamente o que é cada peça (ex.: shorts vs calça jeans vs calça social, óculos de sol vs óculos de grau, boné frente/trás/lado, regata vs moletom vs terno vs jaqueta, tênis vs bota vs chinelo, cabelo/barba/afro/tranças, uniformes especiais e tatuagens), nome oficial no jogo, cor(es), loja(s) (Binco, ProLaps, Sub Urban, ZIP, Victim, Didier Sachs, Barbearia, Uniformes), preço, respeito/sexy, pares `{ dff, txd }` e visuais prontos para vestir o CJ no Modo Diretor ou em Savegames.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Busca em PT-BR ou EN por nome oficial, tipo, cor ou loja (ex.: 'shorts', 'óculos de sol', 'terno preto', 'jaqueta verde', 'chinelo', 'boné', 'afro', 'policial', 'White Tank')."
                    },
                    "slot": {
                        "type": "string",
                        "enum": ["all", "torso", "head", "legs", "feet", "hat", "glasses", "necklace", "watch", "special", "tattoo"],
                        "default": "all",
                        "description": "Filtro por parte do corpo / slot do CJ."
                    },
                    "garment_type": {
                        "type": "string",
                        "description": "Filtro exato por subtipo de peça (ex.: 'shorts_bermuda', 'cueca_boxer', 'calca_jeans', 'calca_social', 'calca_cargo_trabalho', 'calca_moletom_esportiva', 'calca_couro', 'oculos_de_sol', 'oculos_grau', 'regata', 'camiseta', 'camisa_social', 'camisa_esportiva', 'moletom', 'jaqueta', 'terno', 'tenis', 'sapato_social', 'bota', 'chinelo_sandalia', 'bone_frente', 'bone_tras', 'bone_lado', 'bandana', 'touca', 'chapeu', 'capacete_mascara', 'afro', 'trancas', 'moicano', 'cabelo_com_barba', 'corrente', 'colar_pingente', 'relogio_luxo', 'uniforme_policial')."
                    },
                    "color": {
                        "type": "string",
                        "description": "Filtro por cor em português (ex.: 'preto', 'branco', 'verde', 'azul', 'vermelho', 'amarelo', 'cinza', 'marrom', 'dourado', 'prata', 'camuflado', 'xadrez')."
                    },
                    "shop": {
                        "type": "string",
                        "enum": ["all", "binco", "prolaps", "suburban", "zip", "victim", "didier_sachs", "uniform", "barber", "tattoo"],
                        "default": "all",
                        "description": "Filtro por loja oficial de San Andreas."
                    },
                    "include_tattoos": {
                        "type": "boolean",
                        "default": false,
                        "description": "Se true, inclui também todas as tatuagens (slots 4..12) além das roupas/cabelos/acessórios."
                    },
                    "limit": { "type": "integer", "default": 80, "minimum": 1, "maximum": 400, "description": "Máximo de peças retornadas (use 400 para listar o guarda-roupa inteiro de uma vez)." }
                }
            }),
        },
        ToolDef {
            name: "gta_director_list_modloader_assets",
            description: "Lista todos os modelos (.dff) e texturas (.txd) disponíveis nas pastas do ModLoader (`<gta_root>/modloader/<pasta>/`), classificados automaticamente em ped, vehicle, weapon, prop ou txd_only. Use para descobrir o `model_name` e `mod_folder` antes de criar ou atualizar um ator no Modo Diretor com `assetSource: 'modloader'`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Filtro opcional por nome do modelo, pasta do mod ou tipo (ex.: 'infernus', 'fam1', 'policia')."
                    },
                    "mod_folder": {
                        "type": "string",
                        "description": "Filtro opcional pelo nome da pasta do mod dentro de modloader/."
                    },
                    "kind": {
                        "type": "string",
                        "enum": ["all", "ped", "vehicle", "weapon", "prop", "txd_only"],
                        "default": "all",
                        "description": "Filtra por tipo de ativo (padrão 'all')."
                    },
                    "limit": { "type": "integer", "default": 80, "minimum": 1, "maximum": 300 }
                }
            }),
        },
        ToolDef {
            name: "gta_director_peek_ifp",
            description: "Lista todas as animações (nome, duração em segundos e contagem de bones) dentro de um arquivo .ifp do catálogo do GTA (ex.: 'ped.ifp', 'gangs.ifp', 'dancing.ifp', 'rifle.ifp').",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ifp_name": { "type": "string", "description": "Nome do arquivo .ifp (ex.: 'gangs.ifp' ou 'ped')." }
                },
                "required": ["ifp_name"]
            }),
        },
        ToolDef {
            name: "gta_director_probe_ground",
            description: "Mede a altura do chão em (x, y) do GTA por raycast vertical nas colisões `.col` (triângulos, caixas e esferas) + `DATA/water.dat`: `estimated_ground_z`, material e inclinação da superfície, camadas verticais (`all_surfaces`), posições prontas para o Modo Diretor (`placement_ready.ped_pos` = chão + 1.0, `vehicle_pos` = chão + 0.85, `object_base_pos`) e estruturas vizinhas. Confira `ground_source` antes de usar o z: 'col_raycast' = medido; 'water_surface' = só água (posições na superfície da água); 'none' = nada medido, então `estimated_ground_z` e as posições vêm null e `ground_not_found` traz o motivo e o próximo passo. Não mostra cercas, portões ou estradas; para isso use `gta_world_inspect_area` e confira com `gta_director_capture_frame`. `region` é opcional.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "region": { "type": "string", "description": "Opcional: região do mapa (ex.: 'LAe', 'LAe2', 'LAw2', 'SFn', 'vegasE'). Se omitida, detectada automaticamente pelas coordenadas." },
                    "x": { "type": "number", "description": "Coordenada X no sistema GTA SA." },
                    "y": { "type": "number", "description": "Coordenada Y no sistema GTA SA." },
                    "radius": { "type": "number", "default": 25.0, "description": "Raio de busca de estruturas vizinhas em metros (padrão 25)." }
                },
                "required": ["x", "y"]
            }),
        },
        ToolDef {
            name: "gta_director_status",
            description: "Verifica se o GTA Studio está aberto e conectado ao Live Bridge (127.0.0.1:47892) do Modo Diretor, retornando regiões carregadas, formato do vídeo ativo (`video_format`: 'horizontal' 16:9 ou 'vertical' 9:16), duração em segundos, atores, keyframes de câmera e hora atual.",
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDef {
            name: "gta_director_create_scene",
            description: "Valida, salva (`save_path`) e/ou carrega AO VIVO no Modo Diretor uma cena (.gtascene.json): regiões do mapa, duração 3..600 s, formato 'horizontal' 16:9 ou 'vertical' 9:16, hora/clima, atores (peds com animação IFP, arma e guarda-roupa do CJ; veículos; props; luzes; efeitos), attach em bones, keyframes de câmera e legendas. A cena é validada campo a campo antes de qualquer envio: erros (com caminho JSON, ex.: `scene.actors[2].pos`) recusam a chamada; avisos (campos ignorados pelo render, nomes desconhecidos com sugestão, câmera que parece estar no espaço errado) e normalizações aplicadas voltam em `validation`. Use `send_live=false` sem `save_path` para só validar. Coordenadas: atores em GTA [x, y, z] Z-up; câmera em [x, z, −y], ou passe `space: 'gta'` / `cameraSpace: 'gta'` para escrever câmeras em coordenadas do GTA.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "scene": director_scene_json_schema(),
                    "save_path": {
                        "type": "string",
                        "description": "Opcional: caminho absoluto onde salvar o arquivo `.gtascene.json` em disco."
                    },
                    "send_live": {
                        "type": "boolean",
                        "default": true,
                        "description": "Se true (padrão), carrega a cena imediatamente no Modo Diretor aberto via Live Bridge."
                    }
                },
                "required": ["scene"]
            }),
        },
        ToolDef {
            name: "gta_director_patch_scene",
            description: "Aplica ajustes AO VIVO na cena aberta no Modo Diretor sem recarregar o mapa: formato, duração, hora/clima, mover/adicionar/remover atores, roupas do CJ, Original vs ModLoader, animações, attach, keyframes de câmera e legendas. Ordem de aplicação: `actors` (substitui o elenco) → `upsertActors` (mescla por id) → `removeActorIds`; `cameraKeyframes` e `subtitles` substituem a lista inteira. O patch é validado campo a campo (consultando o elenco ao vivo quando a ponte responde) antes do envio; erros recusam a chamada e avisos/normalizações voltam em `validation`. Câmeras aceitam `space: 'gta'` / `cameraSpace: 'gta'`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "patch": director_patch_json_schema()
                },
                "required": ["patch"]
            }),
        },
        ToolDef {
            name: "gta_director_capture_frame",
            description: "Captura um frame PNG em alta qualidade diretamente da câmera do Modo Diretor no instante `time` já no formato ativo (`horizontal` 16:9 ou `vertical` 9:16 com recorte central e legendas ajustadas) e retorna a IMAGEM MULTIMODAL para a IA inspecionar enquadramento, iluminação, poses e colisões.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "time": { "type": "number", "default": 0.0, "description": "Instante na timeline em segundos (ex.: 0.0, 4.5, 12.0)." },
                    "times": { "type": "array", "items": { "type": "number" }, "minItems": 1, "maxItems": 12, "description": "Vários instantes de uma vez (folha de contato): devolve uma imagem 720p por instante, na ordem pedida. Substitui `time`." },
                    "use_movie_cam": { "type": "boolean", "default": true, "description": "Se true (padrão), usa a câmera cinematográfica da timeline." },
                    "video_format": { "type": "string", "enum": ["horizontal", "vertical"], "description": "Opcional: força captura em 'horizontal' (16:9) ou 'vertical' (9:16). Se omitido, usa o formato ativo da cena." }
                }
            }),
        },
        ToolDef {
            name: "gta_director_check_framing",
            description: "Confere o enquadramento SEM depender de olhar a imagem: para cada instante pedido, posiciona a câmera da timeline no formato de saída (16:9 com letterbox ou 9:16) e mede, para cada ator, a caixa na tela (`screen_box` 0..1, y para baixo), quanto dele está dentro do quadro (`inside_fraction`), quais bordas o cortam (`cut`), a altura na tela (`height_fraction`), a distância da câmera e se o mapa bloqueia a linha de visão (`occlusion`, `occluder`). `status`: ok | partly_out_of_frame | out_of_frame | behind_camera | occluded | partly_occluded | hidden. `issues` resume os problemas de cada instante. Use antes de gravar e depois de cada patch de câmera; confirme o resultado visual com `gta_director_capture_frame`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "time": { "type": "number", "description": "Um instante em segundos." },
                    "times": { "type": "array", "items": { "type": "number" }, "minItems": 1, "maxItems": 24, "description": "Vários instantes (ex.: o meio de cada plano)." },
                    "video_format": { "type": "string", "enum": ["horizontal", "vertical"], "description": "Opcional: mede como se o formato fosse este." }
                }
            }),
        },
        ToolDef {
            name: "gta_director_record_take",
            description: "Grava a cena carregada no Modo Diretor em `output_path` (.mp4 H.264 padrão, ou .webm), renderizando direto na resolução de saída (1080p: 1920×1080 ou 1080×1920; 720p: 1280×720 ou 720×1280), independente do tamanho da janela. Modo padrão `frame_exact`: renderiza cada quadro em t = i/fps e codifica com FFmpeg, então o vídeo sai com todos os quadros (sem travadas) mesmo em mapas pesados; leva mais tempo que a duração da cena. Modo `realtime`: captura o viewport ao vivo (rápido, mas o fps depende da máquina; a timeline segue o relógio real). Bloqueia até terminar. O resultado traz `measured` (largura, altura, fps, quadros e duração reais lidos do arquivo pelo ffprobe) e `warnings` quando o arquivo difere do pedido.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "output_path": { "type": "string", "description": "Caminho absoluto do arquivo .mp4 (padrão) ou .webm a gravar (ex.: 'C:/Videos/ep1_cena1.mp4'). Se omitir a extensão, salva em .mp4 automaticamente." },
                    "duration_override": { "type": "number", "description": "Opcional: sobrescreve a duração do vídeo em segundos (3..600; ex.: 15, 30, 60, 180)." },
                    "video_format": { "type": "string", "enum": ["horizontal", "vertical"], "description": "Opcional: define ou sobrescreve o formato do vídeo gravado ('horizontal' 16:9 ou 'vertical' 9:16 Shorts/Reels/TikTok)." },
                    "resolution": { "type": "string", "enum": ["1080p", "720p"], "default": "1080p", "description": "Resolução nativa de renderização WebGL: '1080p' (padrão: 1920×1080 H ou 1080×1920 V) ou '720p' (1280×720 H ou 720×1280 V)." },
                    "mode": { "type": "string", "enum": ["frame_exact", "realtime"], "default": "frame_exact", "description": "'frame_exact' (padrão): quadro a quadro, fluidez garantida; 'realtime': captura ao vivo, mais rápida mas pode perder quadros." },
                    "fps": { "type": "integer", "minimum": 12, "maximum": 60, "default": 30, "description": "Quadros por segundo do modo frame_exact (ex.: 24 cinema, 30 padrão, 60 fluido)." }
                },
                "required": ["output_path"]
            }),
        },
        ToolDef {
            name: "gta_director_assemble_episode",
            description: "Concatena vários takes gravados (`.webm`/`.mp4`) e uma trilha de áudio opcional em um episódio final usando FFmpeg (ou gera o manifesto `.concat.txt` caso o FFmpeg não esteja no PATH).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "takes": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Lista ordenada de caminhos absolutos dos takes gravados."
                    },
                    "output_path": { "type": "string", "description": "Caminho do vídeo final (.mp4 ou .webm)." },
                    "audio_path": { "type": "string", "description": "Opcional: caminho de trilha sonora/narração (.mp3/.wav) para mixar no vídeo." }
                },
                "required": ["takes", "output_path"]
            }),
        },
        // =====================================================================
        // 16. ENCICLOPÉDIA TOTAL DE OBJETOS DO JOGO & RADAR ESPACIAL 3D
        // =====================================================================
        ToolDef {
            name: "gta_objects_semantic_search",
            description: "Busca semântica em português ou inglês sobre TODOS os ~14.800+ objetos do jogo (ex.: 'palmeira', 'poste', 'lixeira', 'outdoor', 'barril explosivo', 'sofa', 'ponte', 'cluckin'): retorna ID, nome, categoria semântica (24 categorias), descrição humana, região, contagem de instâncias no mapa, física (dinâmico/explosivo) e opcionalmente dimensões 3D em metros.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Termo em PT-BR ou EN, ID numérico ou nome de modelo (ex.: 'palmeira', 'poste', 'barril explosivo', '1225')." },
                    "semantic_category": {
                        "type": "string",
                        "description": "Opcional: uma das 24 categorias de `gta://objects/taxonomy` (ex.: 'vegetation_trees', 'street_lighting', 'street_furniture', 'signs_billboards', 'crates_barrels', 'buildings_houses', 'shops_interiors', 'furniture_home', 'dynamic_breakable')."
                    },
                    "region": { "type": "string", "description": "Opcional: filtro por região ou macro-zona (ex.: 'LAe2', 'SFe', 'Las Venturas')." },
                    "only_placed": { "type": "boolean", "default": false, "description": "Se true, retorna apenas objetos que realmente aparecem posicionados em algum IPL do mapa." },
                    "only_dynamic": { "type": "boolean", "default": false, "description": "Se true, retorna apenas objetos dinâmicos/quebráveis definidos em DATA/object.dat." },
                    "exclude_lod": { "type": "boolean", "default": true, "description": "Se true (padrão), oculta malhas LOD simplificadas de longa distância." },
                    "min_instances": { "type": "integer", "default": 0, "description": "Opcional: número mínimo de ocorrências no mapa." },
                    "include_bounds": { "type": "boolean", "default": false, "description": "Se true, mede a caixa 3D real em metros (size_x, size_y, size_z) de cada modelo retornado." },
                    "limit": { "type": "integer", "default": 40, "minimum": 1, "maximum": 200 }
                }
            }),
        },
        ToolDef {
            name: "gta_object_dossier",
            description: "Dossiê 360° COMPLETO de qualquer objeto do GTA SA (por ID numérico ou nome): o que é, categoria semântica, IDE, flags decodificadas, horário (TimeObject), propriedades físicas reais de DATA/object.dat (massa, quebrável, explosivo), dimensões 3D em metros, inspeção DFF (vértices, triângulos, texturas, 2DFX, Prelight), cadeia TXD/txdp e onde aparece no mapa com coordenadas reais.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "identifier": { "type": "string", "description": "ID numérico (ex.: '1225') ou nome do modelo (ex.: 'barrel4', 'lamppost1', 'lae_cj_house')." },
                    "include_placements": { "type": "boolean", "default": true, "description": "Se true (padrão), inclui ocorrências reais (x, y, z) no mapa." },
                    "max_placements": { "type": "integer", "default": 25, "minimum": 1, "maximum": 200 }
                },
                "required": ["identifier"]
            }),
        },
        ToolDef {
            name: "gta_object_find_placements",
            description: "Varre TODOS os arquivos IPL (texto e binários *_stream*.ipl) do jogo para listar TODAS as posições 3D (x, y, z), rotações, interiores, regiões e localidades onde um objeto (por ID ou nome) aparece no mapa de San Andreas.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "identifier": { "type": "string", "description": "ID numérico ou nome do modelo (ex.: '1225', 'veg_palm02', 'parkbench1')." },
                    "region_filter": { "type": "string", "description": "Opcional: limita a varredura a uma região específica (ex.: 'SFe', 'LAe2')." },
                    "limit": { "type": "integer", "default": 100, "minimum": 1, "maximum": 500 }
                },
                "required": ["identifier"]
            }),
        },
        ToolDef {
            name: "gta_world_query_radius",
            description: "Sonda espacial do mapa 3D: dado um ponto (x, y) OU o nome de uma localidade (ex.: 'Grove Street', 'Pier 69', 'Santa Maria Beach', 'Mount Chiliad') e um raio em metros, lista TODOS os objetos reais presentes ali ordenados por distância, com categoria semântica, ID, TXD e resumo por categoria.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "x": { "type": "number", "description": "Coordenada X GTA SA (opcional se informar `landmark`)." },
                    "y": { "type": "number", "description": "Coordenada Y GTA SA (opcional se informar `landmark`)." },
                    "landmark": { "type": "string", "description": "Nome de localidade conhecida (ex.: 'Grove Street', 'Pier 69', 'Area 69', 'Glen Park')." },
                    "radius": { "type": "number", "default": 60.0, "description": "Raio de busca em metros (5..400, padrão 60)." },
                    "region_hint": { "type": "string", "description": "Opcional: região IPL para acelerar a busca (ex.: 'SFe', 'LAe2')." },
                    "semantic_category": { "type": "string", "description": "Opcional: filtrar por categoria semântica (ex.: 'signs_billboards', 'buildings_houses')." },
                    "exclude_lod": { "type": "boolean", "default": true },
                    "limit": { "type": "integer", "default": 100, "minimum": 1, "maximum": 300 }
                }
            }),
        },
        ToolDef {
            name: "gta_objects_encyclopedia_stats",
            description: "Visão panorâmica de TODOS os ~14.800+ objetos indexados do GTA SA: contagens por cada uma das 24 categorias semânticas (com exemplos de IDs/nomes), por macro-zona, lista de objetos explosivos, dinâmicos (object.dat) e noturnos (TimeObjects).",
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        // =====================================================================
        // 17. RIGGING DE PERSONAGENS, ESQUELETOS, MODELAGEM 3D & COLISÕES COL3
        // =====================================================================
        ToolDef {
            name: "gta_rig_inspect",
            description: "Inspeciona o rigging completo de qualquer `.dff` (pedestre, veículo ou objeto): hierarquia de frames (`FrameList`), tabela de bones `HAnimPLG` (bone_id, nome canônico GTA SA, pai, posições 3D e contagem de vértices por bone), estatísticas de `SkinPLG` (pesos desnormalizados/limites), presença de colisão embutida `COL3 (0x0253F2FA)` e diagnóstico de prontidão para o jogo.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string", "description": "Nome do modelo/DFF no GTA ou ModLoader (ex.: 'smoke', 'fam1.dff', 'infernus') ou caminho absoluto em disco." },
                    "target_kind": { "type": "string", "enum": ["auto", "ped", "vehicle", "object"], "default": "auto", "description": "Tipo alvo para validação específica de GTA SA." }
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_rig_validate",
            description: "Valida se um arquivo `.dff` está 100% pronto para instalar no GTA San Andreas sem crash (checa versão RenderWare 0x1803FFFF, limite <=65535 vértices, NaN/Inf, normalização dos pesos SkinPLG == 1.0, limites de bone_index, bones essenciais do HAnimPLG para peds, COL3 embutida para veículos e checklist de instalação no ModLoader).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string", "description": "Nome do modelo/DFF ou caminho absoluto em disco." },
                    "target_kind": { "type": "string", "enum": ["auto", "ped", "vehicle", "object"], "default": "auto" }
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_rig_edit_skeleton",
            description: "Edita o esqueleto (`FrameList` + `HAnimPLG`) de um `.dff` no padrão RenderWare 3.6: move/rotaciona/escala/renomeia bones ou frames, altera `bone_id`, adiciona novos frames/dummies (ex.: `headlights`, `exhaust`, `wheel_rf_dummy`, `hat_dummy`), sincroniza automaticamente as `inverse_bind_matrices` do `SkinPLG` (`sync_skin_bind_pose: true`) e opcionalmente deforma a malha 3D junto com o osso (`deform_mesh: true`). Salva no ModLoader ou em disco pronto para o jogo.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string", "description": "Nome do modelo/DFF no GTA/ModLoader ou caminho absoluto em disco." },
                    "patches": {
                        "type": "array",
                        "description": "Lista de alterações em frames/bones: `{ frame_index?, bone_id?, frame_name?, new_name?, new_bone_id?, new_parent_index?, translate?:[dx,dy,dz], set_position?:[x,y,z], rotate_deg?:[rx,ry,rz], scale?:[sx,sy,sz] }`.",
                        "items": { "type": "object" }
                    },
                    "add_frames": {
                        "type": "array",
                        "description": "Opcional: novos frames/dummies a adicionar `{ name, parent_index?, position?:[x,y,z], rotate_deg?:[rx,ry,rz], bone_id? }`.",
                        "items": { "type": "object" }
                    },
                    "sync_skin_bind_pose": { "type": "boolean", "default": true, "description": "Se true (padrão), recalcula as `inverse_bind_matrices` do SkinPLG para não quebrar animações .ifp in-game." },
                    "deform_mesh": { "type": "boolean", "default": true, "description": "Se true (padrão), deforma suavemente os vértices da malha para acompanhar a nova posição/escala do osso!" },
                    "regenerate_embedded_col": { "type": "boolean", "default": false, "description": "Se true, regenera e embute a colisão COL3 (0x0253F2FA) após a edição." },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_rig_edit_weights",
            description: "Edita e corrige pesos de rigging/skinning (`SkinPLG 0x0116`) no `.dff` com normalização estrita GTA SA (soma = 1.0): suporta `auto_rig_proximity` (auto-rig completo nos 32 bones), `paint_sphere` (pintura de peso em esfera 3D), `smooth_weights` (suavização Laplaciana nas juntas), `remap_bone`, `normalize_all` e `set_vertex_weights`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "geometry_index": { "type": "integer", "default": 0 },
                    "ops": {
                        "type": "array",
                        "description": "Lista de operações SkinWeightOp: `{ op: 'normalize_all' }`, `{ op: 'auto_rig_proximity', sharpness?: 5.5, max_influences?: 4 }`, `{ op: 'paint_sphere', bone_index, center:[x,y,z], radius, weight, strength?: 1.0 }`, `{ op: 'smooth_weights', iterations?: 2, factor?: 0.45 }`, `{ op: 'remap_bone', from_bone_index, to_bone_index }`, `{ op: 'set_vertex_weights', vertex_indices:[...], bone_indices:[b0,b1,b2,b3], bone_weights:[w0,w1,w2,w3] }`.",
                        "items": { "type": "object" }
                    },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["dff_source", "ops"]
            }),
        },
        ToolDef {
            name: "gta_rig_sculpt_mesh",
            description: "Modelagem e Sculpt 3D diretamente sobre a malha do `.dff` preservando integralmente `SkinPLG`, `HAnimPLG`, UVs e materiais: suporta `grab_sphere` (puxar/mover região com simetria X opcional), `inflate_sphere` (inflar/afinar ao longo das normais), `smooth_sphere` (suavizar malha), `scale_bone_region` (redimensionar proporções corporais por osso — ex.: cabeça maior, ombros largos, braços musculosos!) e `mirror_x`, recalculando normais, bounding sphere e opcionalmente COL3.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "geometry_index": { "type": "integer", "default": 0 },
                    "ops": {
                        "type": "array",
                        "description": "Lista de MeshSculptOp: `{ op: 'grab_sphere', center:[x,y,z], radius, delta:[dx,dy,dz], symmetry_x?: false }`, `{ op: 'inflate_sphere', center:[x,y,z], radius, amount, symmetry_x?: false }`, `{ op: 'smooth_sphere', center:[x,y,z], radius, strength?: 0.45, iterations?: 2 }`, `{ op: 'scale_bone_region', bone_id: 5, scale:[1.2,1.2,1.2], offset?:[0,0,0] }`, `{ op: 'mirror_x' }`.",
                        "items": { "type": "object" }
                    },
                    "recompute_normals": { "type": "boolean", "default": true },
                    "regenerate_embedded_col": { "type": "boolean", "default": false },
                    "also_save_standalone_col": { "type": "boolean", "default": false },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["dff_source", "ops"]
            }),
        },
        ToolDef {
            name: "gta_rig_import_obj_to_dff",
            description: "Compila qualquer modelo 3D Wavefront `.obj` (+ `.mtl` automático) em um `.dff` 100% funcional padrão RenderWare 3.6 (`0x1803FFFF`) pronto para instalar no GTA San Andreas! Para personagens (`target_kind: 'ped'`), transplanta o esqueleto GTA SA de um ped doador (`donor_ped_dff`, ex.: 'smoke.dff'/'male01.dff'), alinha automaticamente a altura (`fit_to_donor_skeleton`), gera pesos suaves de skinning (`SkinPLG`) e valida tudo! Para veículos e objetos, gera também Prelight Day/Night, `BinMeshPLG` e colisão `COL3` embutida e/ou `.col` standalone!",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "obj_path": { "type": "string", "description": "Caminho absoluto do arquivo `.obj` em disco." },
                    "model_name": { "type": "string", "description": "Nome final do modelo GTA SA sem extensão (ex.: 'smoke', 'fam1', 'meu_prop')." },
                    "target_kind": { "type": "string", "enum": ["object", "ped", "vehicle"], "default": "object", "description": "'ped' = personagem skined com HAnimPLG+SkinPLG; 'vehicle' = carro com chassis+COL3 embutida; 'object' = prop/prédio com Prelight+COL3." },
                    "input_up_axis": { "type": "string", "enum": ["z", "y"], "default": "z", "description": "Use 'y' se o OBJ veio do Blender/Maya/Mixamo (converte automaticamente para Z-Up do GTA SA)." },
                    "donor_ped_dff": { "type": "string", "description": "Opcional para `target_kind='ped'`: DFF de ped doador para transplantar o esqueleto 32-bones (ex.: 'smoke.dff', 'male01.dff', ou caminho em disco). Se omitido, usa automaticamente male01/smoke do GTA aberto." },
                    "default_texture": { "type": "string", "description": "Nome da textura difusa padrão (sem .png/.txd, <=31 chars) caso o .mtl não especifique `map_Kd`." },
                    "scale": { "type": "array", "items": { "type": "number" }, "description": "Escala [sx, sy, sz] (padrão [1,1,1])." },
                    "fit_to_donor_skeleton": { "type": "boolean", "default": true, "description": "Para peds: ajusta automaticamente altura e centro do OBJ ao esqueleto doador antes do auto-rig." },
                    "center_base_at_origin": { "type": "boolean", "default": false, "description": "Para objetos/veículos: centraliza XY em 0 e apoia a base em Z=0." },
                    "auto_rig_sharpness": { "type": "number", "default": 5.5, "description": "Nitidez da transição de pesos nas articulações (3.0 suave .. 8.0 rígido)." },
                    "embed_col3": { "type": "boolean", "default": false, "description": "Se true (automático em veículos), embute COL3 dentro do chunk 0x0253F2FA do DFF." },
                    "generate_standalone_col": { "type": "boolean", "default": false, "description": "Se true (recomendado para objetos de mapa), também salva `<model_name>.col` (COL3) na mesma pasta." },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["obj_path", "model_name"]
            }),
        },
        ToolDef {
            name: "gta_rig_embed_col",
            description: "Gera automaticamente uma colisão `COL3` a partir da geometria do `.dff` (ou lê um `.col` externo) e a embute no chunk `GTA_COLLISION_MODEL (0x0253F2FA)` dentro de `CLUMP -> EXTENSION` (obrigatório para veículos e modelos autocontidos no GTA SA), com opção de salvar também o `.col` standalone.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dff_source": { "type": "string" },
                    "col_file_path": { "type": "string", "description": "Opcional: caminho de um arquivo .col pronto para embutir. Se omitido, gera COL3 automaticamente a partir da malha do DFF." },
                    "model_name_override": { "type": "string" },
                    "surface_material": { "type": "integer", "default": 0, "description": "ID de material de superfície COL3 GTA SA (0=padrão, 1=asfalto, 4=metal, 9=madeira, 45=vidro)." },
                    "also_save_standalone_col": { "type": "boolean", "default": false },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["dff_source"]
            }),
        },
        ToolDef {
            name: "gta_rig_inspect_external_character",
            description: "Inspeciona qualquer personagem 3D externo (`.glb`, `.gltf`, `.obj`, `.dff`) ou ped do GTA SA antes da conversão: detecta automaticamente a convenção do esqueleto (Mixamo, Blender Rigify, Unreal Mannequin, Unity/ReadyPlayerMe, VRM, 3ds Max Biped, GTA SA), lista todos os ossos com o mapeamento automático sugerido para os 32 bones `HAnimPLG` do GTA SA e lista todas as texturas embutidas.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": "Caminho absoluto em disco (.glb, .gltf, .obj ou .dff) ou nome de um ped do GTA SA (ex.: 'ryder', 'sweet')." }
                },
                "required": ["source"]
            }),
        },
        ToolDef {
            name: "gta_rig_convert_character_skeleton",
            description: "Importa um modelo de personagem 3D (`.glb`, `.gltf`, `.obj` ou `.dff` externo — Mixamo, Blender Rigify, Unreal, Unity, VRM, Sketchfab) e CONVERTE AUTOMATICAMENTE seu esqueleto e pesos de vértice para o padrão oficial de 32 bones do GTA San Andreas (`HAnimPLG` + `SkinPLG`, RenderWare 3.6 `0x1803FFFF`), com suporte a `bone_mapping_overrides`, ajuste de postura T-Pose/A-Pose (`arm_pose_correction_deg`) e empacotamento automático das texturas embutidas em `<model_name>.txd`!",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": "Caminho absoluto do personagem 3D (.glb, .gltf, .obj, .dff)." },
                    "model_name": { "type": "string", "description": "Nome do modelo final no GTA SA sem extensão (ex.: 'smoke', 'fam1', 'male01')." },
                    "donor_ped_dff": { "type": "string", "description": "Opcional: ped original do GTA SA usado como esqueleto base 32-bones (ex.: 'smoke.dff', 'male01.dff'). Padrão automático: male01/smoke." },
                    "input_up_axis": { "type": "string", "enum": ["auto", "y", "z"], "default": "auto", "description": "Eixo vertical de entrada ('auto' usa Y-Up para GLB/GLTF/OBJ e Z-Up para DFF)." },
                    "transfer_mode": { "type": "string", "enum": ["auto", "skeleton_convert", "nearest_vertex_transfer", "proximity_heat"], "default": "auto", "description": "'skeleton_convert' mapeia ossos originais -> 32 bones GTA SA; 'nearest_vertex_transfer' copia os pesos oficiais da Rockstar da malha do ped base; 'proximity_heat' calcula auto-rig por distância." },
                    "bone_mapping_overrides": { "type": "object", "description": "Opcional: mapa `{ 'NomeOssoOriginal': gta_bone_id }` para sobrescrever mapeamentos manuais (ex.: `{ 'CustomHead': 5, 'Arm_L': 32 }`)." },
                    "fit_to_base_skeleton": { "type": "boolean", "default": true, "description": "Alinha e dimensiona automaticamente a altura/centro do personagem ao esqueleto do GTA SA." },
                    "scale": { "type": "array", "items": { "type": "number" }, "description": "Multiplicador opcional [sx, sy, sz]." },
                    "offset": { "type": "array", "items": { "type": "number" }, "description": "Deslocamento fino [dx, dy, dz] em metros." },
                    "rotate_deg": { "type": "array", "items": { "type": "number" }, "description": "Rotação de ajuste [rx, ry, rz] em graus (ex.: [0, 0, 180] se o modelo veio virado de costas)." },
                    "arm_pose_correction_deg": { "type": "number", "default": 0.0, "description": "Abaixa os braços para encaixar na pose padrão GTA SA (ex.: 42.0 para modelos em T-Pose, 15.0 para A-Pose)." },
                    "default_texture": { "type": "string" },
                    "smooth_iterations": { "type": "integer", "default": 1, "description": "Iterações de suavização Laplaciana dos pesos nas juntas (0..6)." },
                    "generate_txd": { "type": "boolean", "default": true, "description": "Se true (padrão) e o modelo (.glb/.mtl) tiver texturas, gera automaticamente `<model_name>.txd` pronto p/ o jogo!" },
                    "max_txd_resolution": { "type": "integer", "default": 512, "description": "Resolução máxima potência de 2 das texturas geradas no .txd (64..1024)." },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["source", "model_name"]
            }),
        },
        ToolDef {
            name: "gta_rig_overlay_skin",
            description: "Pega um personagem normal original do GTA San Andreas (`base_ped_dff`, ex.: 'smoke.dff', 'fam1.dff', 'male01.dff') e SOBREPÕE a skin/malha de outro personagem (`skin_source`: outro ped do jogo como 'ryder'/'sweet', um `.dff` externo, `.glb`, `.gltf` ou `.obj`) diretamente por cima dos ossos originais do jogo! Preserva 100% do esqueleto `HAnimPLG` original, suporta substituir a malha (`replace_mesh: true`) OU combinar/vestir por cima (`replace_mesh: false`, ex.: armadura/jaqueta skined), transfere os pesos automaticamente e salva pronto para instalar no GTA SA.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "base_ped_dff": { "type": "string", "description": "Personagem original do GTA cujos ossos serão mantidos 100% (ex.: 'smoke', 'fam1', 'male01' ou caminho .dff)." },
                    "skin_source": { "type": "string", "description": "Origem da nova skin a sobrepor nos ossos do personagem base: outro ped do GTA (ex.: 'ryder', 'sweet', 'ballas1') ou caminho de arquivo (.dff, .glb, .gltf, .obj)." },
                    "model_name": { "type": "string", "description": "Nome final do modelo salvo sem extensão (ex.: 'smoke', 'fam1')." },
                    "replace_mesh": { "type": "boolean", "default": true, "description": "Se true (padrão), substitui a malha original pela nova skin mantendo os ossos do personagem base. Se false, combina/veste a nova skin POR CIMA da malha original!" },
                    "transfer_mode": { "type": "string", "enum": ["auto", "nearest_vertex_transfer", "skeleton_convert", "proximity_heat"], "default": "auto", "description": "'auto' usa mapeamento de esqueleto quando disponível ou copia os pesos oficiais da malha original ('nearest_vertex_transfer')." },
                    "input_up_axis": { "type": "string", "enum": ["auto", "y", "z"], "default": "auto" },
                    "bone_mapping_overrides": { "type": "object" },
                    "fit_to_base_skeleton": { "type": "boolean", "default": true },
                    "scale": { "type": "array", "items": { "type": "number" } },
                    "offset": { "type": "array", "items": { "type": "number" } },
                    "rotate_deg": { "type": "array", "items": { "type": "number" } },
                    "arm_pose_correction_deg": { "type": "number", "default": 0.0 },
                    "default_texture": { "type": "string" },
                    "smooth_iterations": { "type": "integer", "default": 1 },
                    "generate_txd": { "type": "boolean", "default": true },
                    "max_txd_resolution": { "type": "integer", "default": 512 },
                    "save_mode": { "type": "string", "enum": ["modloader", "direct"], "default": "modloader" },
                    "mod_folder": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["base_ped_dff", "skin_source", "model_name"]
            }),
        },
        // =====================================================================
        // 18. ATLAS MUNDIAL, GEOGRAFIA, PRÉDIOS, CHÃO 3D & POSICIONAMENTO ESPACIAL
        // =====================================================================
        ToolDef {
            name: "gta_world_overview",
            description: "Visão panorâmica COMPLETA do mapa inteiro do GTA San Andreas: cidades e ilhas, TODAS as ~380 zonas/bairros oficiais (`DATA/info.zon` + GXT), TODAS as regiões IPL com limites XY (`min_xy`/`max_xy`), contagem total de ~40.000+ prédios/estruturas por categoria semântica, entradas de interiores (`ENEX`), garagens (`GRGE`), polígonos de água (`DATA/water.dat`) e os 65+ marcos icônicos agrupados por cidade.",
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolDef {
            name: "gta_world_resolve_location",
            description: "Geocodificação direta e reversa do GTA San Andreas: responde 'Onde fica X?' (busca em 65+ marcos icônicos, 380 zonas/bairros oficiais, 200+ portas de interiores ENEX como Casa do CJ, Cluckin' Bell, Binco, Cassinos, Delegacias, e garagens) OU 'O que é o ponto (x, y)?' (diz bairro oficial, cidade, região IPL, altura exata do chão via raycast `.col`, água e marcos/lojas vizinhos).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Nome ou descrição do lugar em PT-BR ou EN (ex.: 'Casa do CJ', 'Santa Maria Beach', 'Torre mais alta', 'Area 69', 'Cluckin Bell', 'Four Dragons', 'Mount Chiliad', 'Ganton'). Opcional se passar x e y." },
                    "x": { "type": "number", "description": "Coordenada X GTA SA para geocodificação reversa ('que lugar é este?')." },
                    "y": { "type": "number", "description": "Coordenada Y GTA SA para geocodificação reversa ('que lugar é este?')." },
                    "limit": { "type": "integer", "default": 15, "minimum": 1, "maximum": 40 }
                }
            }),
        },
        ToolDef {
            name: "gta_world_probe_ground",
            description: "Motor de RAYCASTING 3D REAL nas malhas de colisão `.col` (triângulos, caixas e esferas) + `DATA/water.dat` em QUALQUER coordenada `(x, y)` do mapa inteiro (sem precisar saber a região IPL!). Aceita 1 ponto `(x, y)` OU lote `points: [[x1,y1], ...]` (até 64 pontos). Retorna `ground_z` exato com precisão de 1 cm, `highest_surface_z` (telhados/pontes), todas as camadas verticais, material da superfície (Asfalto, Calçada, Areia de Praia, Grama, Concreto, Madeira/Píer, Telhado, Água), inclinação (`slope_deg`), espaço livre vertical (`clearance_above_m`), profundidade da água e `placement_ready` (`ped_pos`, `vehicle_pos`, `object_base_pos`, `model_grounded` com altura exata do `.col` do objeto e `camera_eye_threejs_pos`) — essencial tanto para o Modo Diretor quanto para o Modo de Edição de Mapa. Sempre confira `ground_source`: 'col_raycast' = medido na colisão; 'water_surface' = só achou água (posições ficam na superfície da água); 'none' = nada medido, então `ground_z` e `placement_ready.*_pos` vêm null e `ground_not_found` explica o motivo — nunca use um z inventado.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "x": { "type": "number", "description": "Coordenada X GTA SA (para 1 ponto)." },
                    "y": { "type": "number", "description": "Coordenada Y GTA SA (para 1 ponto)." },
                    "points": {
                        "type": "array",
                        "description": "Opcional: lista de até 64 pares `[x, y]` para sondar múltiplos pontos (ex.: 5 personagens + 2 carros + câmera) em uma única chamada.",
                        "items": {
                            "type": "array",
                            "items": { "type": "number" },
                            "minItems": 2,
                            "maxItems": 2
                        }
                    },
                    "prefer_surface": {
                        "type": "string",
                        "enum": ["ground", "highest", "roof", "lowest"],
                        "default": "ground",
                        "description": "'ground' = chão/rua/calçada/areia/grama; 'roof'/'highest' = telhado/ponte mais alta; 'lowest' = superfície inferior/fundo do mar."
                    },
                    "model_name": { "type": "string", "description": "Opcional: nome de um modelo/objeto (ex.: 'veg_palm02', 'lamppost1', 'savanna') para calcular `placement_ready.model_grounded.grounded_pos` exato usando o `bounds.min.z` do `.col` dele!" },
                    "interior": { "type": "integer", "default": 0, "description": "ID do interior (0 = mundo exterior padrão)." }
                }
            }),
        },
        ToolDef {
            name: "gta_world_inspect_area",
            description: "Radar espacial 3D completo ao redor de `(x, y)` ou de um `location` nomeado: retorna bairro oficial, cidade, regiões IPL, altura exata do chão no centro, TODAS as estruturas/prédios/casas/ruas/árvores/props ao redor com bounding box real no mundo (`world_bounds_min/max`), altura real em metros (`height_m`), tamanho da base (`footprint_m`), direção cardeal (N/S/L/O), `ipl_key` e `instance_index` (pronto para mover/editar/deletar no Modo de Edição de Mapa via `gta_map_mutate_ipl`!), além das portas `ENEX` e garagens da área.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "x": { "type": "number", "description": "Coordenada X GTA SA (opcional se informar `location`)." },
                    "y": { "type": "number", "description": "Coordenada Y GTA SA (opcional se informar `location`)." },
                    "location": { "type": "string", "description": "Nome de marco, bairro, loja ou região (ex.: 'Grove Street', 'Santa Maria Beach', 'The Strip', 'Area 69')." },
                    "radius": { "type": "number", "default": 80.0, "description": "Raio do radar em metros (5..500, padrão 80)." },
                    "category": { "type": "string", "description": "Opcional: filtra por categoria semântica (ex.: 'buildings_houses', 'roads_bridges', 'vegetation_trees', 'shops_interiors', 'industrial_docks', 'casino_neon')." },
                    "include_lod": { "type": "boolean", "default": false, "description": "Se false (padrão), oculta malhas LOD distantes." },
                    "limit": { "type": "integer", "default": 80, "minimum": 1, "maximum": 250 }
                }
            }),
        },
        ToolDef {
            name: "gta_world_find_structures",
            description: "Busca global em TODOS os ~40.000+ prédios, casas, pontes, arranha-céus, torres, lojas, estádios, hospitais, delegacias e estruturas do mapa inteiro do GTA SA por texto/sinônimo PT-BR/EN, categoria semântica, cidade/bairro, região IPL ou altura mínima real em metros (`min_height_m`). Retorna coordenadas exatas, altura/topo Z, bairro, região e `ipl_key` + `instance_index`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Palavra-chave em PT-BR ou EN (ex.: 'predio', 'torre', 'ponte', 'cassino', 'hospital', 'delegacia', 'cluckin', 'pier', 'hangar', 'palmeira')." },
                    "category": { "type": "string", "description": "Opcional: categoria semântica (ex.: 'buildings_houses', 'roads_bridges', 'shops_interiors', 'casino_neon', 'military_airport', 'industrial_docks')." },
                    "city_or_zone": { "type": "string", "description": "Opcional: filtrar por cidade ou bairro (ex.: 'Los Santos', 'San Fierro', 'Las Venturas', 'Ganton', 'Downtown', 'Vinewood')." },
                    "region": { "type": "string", "description": "Opcional: filtrar por região IPL (ex.: 'LAn', 'LAe2', 'LAw2', 'SFe', 'vegasE')." },
                    "min_height_m": { "type": "number", "description": "Opcional: altura mínima real em metros (ex.: 60.0 para achar apenas arranha-céus e torres altas; ordena do mais alto para o mais baixo)." },
                    "limit": { "type": "integer", "default": 50, "minimum": 1, "maximum": 200 }
                }
            }),
        },
        ToolDef {
            name: "gta_world_roads_near",
            description: "Mostra a rede de rotas do PRÓPRIO JOGO (nodes0..63.dat lidos do models/gta3.img, com override do ModLoader) em volta de um ponto: a via mais próxima (ponto projetado, distância, sentido `rotZ`, faixas em cada sentido, mão única, canteiro, 'só emergência' (sem trânsito comum), rodovia, estacionamento, semáforo), uma posição pronta para estacionar um veículo na faixa da direita (`vehicle_spawn.pos` + `rotZ`) e para um ped (`ped_pos`), todos os trechos de via no raio, os fins de via (`dead_ends`) e os cruzamentos (`junctions`). Use antes de posicionar veículos ou planejar por onde um personagem chega a um lugar. `mode`: 'vehicle' (padrão), 'ped' (calçadas/caminhos de pedestre), 'boat' ou 'all'.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "x": { "type": "number", "description": "X do GTA (opcional se informar `location`)." },
                    "y": { "type": "number", "description": "Y do GTA (opcional se informar `location`)." },
                    "location": { "type": "string", "description": "Nome do lugar (ex.: 'Area 69', 'Grove Street')." },
                    "radius": { "type": "number", "default": 80, "minimum": 5, "maximum": 400, "description": "Raio em metros para listar trechos, fins de via e cruzamentos (5..400; limitado para manter a resposta legível)." },
                    "mode": { "type": "string", "enum": ["vehicle", "ped", "boat", "all"], "default": "vehicle" }
                }
            }),
        },
        ToolDef {
            name: "gta_world_route",
            description: "Calcula a rota mais curta pela rede de vias do PRÓPRIO JOGO (A* nos nodes*.dat) entre dois pontos ou lugares, como a IA de trânsito do GTA dirigiria: respeita mão única (faixas por sentido dos navi nodes), pode evitar rodovias e vias sem trânsito comum, coloca o veículo na faixa da direita, ajusta a altura de cada ponto pelo raycast .col e devolve waypoints (pos de pivô + `rotZ` no sentido da via), as curvas (esquerda/direita, ângulo, onde), trechos fora da rede no começo/fim, recursos da rota (semáforos, passagem de trem, rodovia, vias sem trânsito comum) e — com `director_keyframes` — os keyframes prontos para colar em `actors[i].keyframes` do Modo Diretor com velocidade constante. `mode`: 'vehicle' (padrão), 'ped' ou 'boat'.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from": { "description": "Origem: [x, y] do GTA ou nome de lugar (ex.: 'Grove Street').", "oneOf": [ { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 3 }, { "type": "string" } ] },
                    "to": { "description": "Destino: [x, y] do GTA ou nome de lugar.", "oneOf": [ { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 3 }, { "type": "string" } ] },
                    "mode": { "type": "string", "enum": ["vehicle", "ped", "boat"], "default": "vehicle" },
                    "lane": { "type": "string", "enum": ["right", "center"], "default": "right", "description": "Veículos: 'right' = faixa da direita do sentido de circulação; 'center' = linha central da via." },
                    "allow_emergency_only": { "type": "boolean", "default": true, "description": "Permite vias marcadas no jogo como 'só emergência', onde o trânsito comum não circula (bases como a Área 69, becos, trilhas). false = só vias do trânsito comum." },
                    "avoid_highways": { "type": "boolean", "default": false },
                    "allow_wrong_way": { "type": "boolean", "default": false, "description": "Permite andar na contramão de vias de mão única." },
                    "include_offroad_legs": { "type": "boolean", "default": true, "description": "Inclui o trecho reto entre o ponto pedido e a via (quando o ponto está fora da rede)." },
                    "max_step_m": { "type": "number", "default": 20, "minimum": 2, "maximum": 200, "description": "Distância máxima entre waypoints (subdivide retas para acompanhar o relevo)." },
                    "max_snap_m": { "type": "number", "default": 300, "minimum": 10, "maximum": 3000, "description": "Distância máxima do ponto pedido até a via mais próxima." },
                    "director_keyframes": {
                        "type": "object",
                        "description": "Se informado, gera keyframes do Modo Diretor ao longo da rota.",
                        "properties": {
                            "speed_mps": { "type": "number", "description": "Velocidade constante em m/s (padrão: veículo 14 ≈ 50 km/h, ped 4 = correndo, barco 10)." },
                            "start_time": { "type": "number", "default": 0, "description": "Instante do primeiro keyframe (s)." },
                            "id_prefix": { "type": "string", "default": "rota", "description": "Prefixo dos ids dos keyframes." }
                        }
                    }
                },
                "required": ["from", "to"]
            }),
        },
        ToolDef {
            name: "gta_world_find_clear_spots",
            description: "Planejador espacial automático: dado um local ou coordenada `(x, y)`, executa raycasts 3D reais em `.col` + `water.dat` e encontra `count` pontos planos, caminháveis, com espaço livre vertical (>=2.4m), fora d'água e espaçados entre si — já retornando `ped_pos`, `vehicle_pos` e `object_base_pos` prontos para posicionar elencos/carros no Modo Diretor ou construir estruturas no Editor de Mapa sem atravessar prédios nem flutuar!",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "x": { "type": "number", "description": "Coordenada X central (opcional se informar `location`)." },
                    "y": { "type": "number", "description": "Coordenada Y central (opcional se informar `location`)." },
                    "location": { "type": "string", "description": "Nome do lugar (ex.: 'Santa Maria Beach', 'Grove Street', 'Pier 69', 'The Strip', 'Mount Chiliad')." },
                    "radius": { "type": "number", "default": 35.0, "description": "Raio de busca em metros (4..180, padrão 35)." },
                    "count": { "type": "integer", "default": 6, "minimum": 1, "maximum": 24, "description": "Quantas posições livres encontrar (1..24)." },
                    "min_spacing_m": { "type": "number", "default": 3.0, "description": "Espaçamento mínimo entre os pontos em metros (ex.: 2.5 para personagens, 7.0 para carros)." },
                    "surface_preference": {
                        "type": "string",
                        "enum": ["any", "road", "sidewalk", "sand", "grass", "dirt", "concrete", "wood", "roof"],
                        "default": "any",
                        "description": "Opcional: restringe ao tipo de piso desejado (ex.: 'sand' na praia, 'road' na pista, 'grass' no parque, 'roof' em telhados)."
                    },
                    "avoid_water": { "type": "boolean", "default": true, "description": "Se true (padrão), rejeita pontos submersos." },
                    "max_slope_deg": { "type": "number", "default": 28.0, "description": "Inclinação máxima aceita em graus (padrão 28°)." }
                }
            }),
        },
        ToolDef {
            name: "gta_world_list_interiors",
            description: "Lista e pesquisa TODAS as ~200+ entradas/portas de interiores (`ENEX`) e garagens (`GRGE`) do mapa real do GTA San Andreas: casas do CJ/safehouses, restaurantes (Cluckin' Bell, Burger Shot, Well Stacked Pizza), lojas de roupas (Binco, Sub Urban, ProLaps, ZIP, Victim, Didier Sachs), Ammu-Nation, academias, barbearias, cassinos, delegacias, boates e Pay 'n' Spray — com coordenadas externas, coordenadas internas e `interior_id`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Busca por nome ou tipo (ex.: 'cluckin', 'binco', 'carls', 'casino', 'ammu', 'gym', 'barber', 'pizza')." },
                    "category": { "type": "string", "description": "Opcional: 'safehouse', 'restaurant', 'clothes_shop', 'weapons_shop', 'gym', 'barber', 'tattoo', 'bar_club', 'casino', 'police', 'airport', 'shop'." },
                    "city_or_zone": { "type": "string", "description": "Opcional: cidade ou bairro (ex.: 'Los Santos', 'Ganton', 'San Fierro', 'Las Venturas')." },
                    "include_garages": { "type": "boolean", "default": true, "description": "Se true (padrão), inclui também as garagens (`GRGE`) e Pay 'n' Spray." },
                    "limit": { "type": "integer", "default": 80, "minimum": 1, "maximum": 250 }
                }
            }),
        },
        // =====================================================================
        // 19. ÁUDIO DO JOGO (SFX / STREAMS / RÁDIOS) & SOUND DESIGN NO MODO DIRETOR
        // =====================================================================
        ToolDef {
            name: "gta_audio_search",
            description: "Busca semântica PT-BR/EN em TODA a biblioteca de áudio do GTA San Andreas: 55+ cues curados de Sound Design para o Modo Diretor (sirenes, motores por veículo, tiros/armas, explosões, fogo, passos por superfície, chuva/trovões, buzinas, combate, praia/boate/cassino), todos os 137 bancos e sons nomeados de GENRL + FEET + PAIN_A + vozes de pedestres/CJ (SPC_*) e todas as faixas de AMBIENCE, BEATS, CUTSCENE, AA (Scanner Policial) e as 11 rádios oficiais.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "O que você procura em PT-BR ou EN (ex.: 'sirene', 'tiro ak47', 'motor infernus', 'motor savanna', 'explosao', 'fogueira', 'passos areia', 'praia', 'radio los santos', 'helicoptero', 'chuva', 'buzina', 'cj')." },
                    "scope": { "type": "string", "enum": ["all", "cues", "sfx", "streams"], "default": "all", "description": "Escopo da busca: 'all' (padrão), 'cues' (somente cues prontos de Diretor), 'sfx' (bancos GENRL/FEET/vozes) ou 'streams' (AMBIENCE/BEATS/rádios)." },
                    "limit": { "type": "integer", "default": 30, "minimum": 1, "maximum": 100 }
                },
                "required": ["query"]
            }),
        },
        ToolDef {
            name: "gta_audio_inspect_bank",
            description: "Inspeciona um arquivo SFX real do jogo (`GENRL`, `FEET`, `PAIN_A`, `SCRIPT`, `SPC_PA`, `SPC_GA`, `SPC_EA`, `SPC_FA`, `SPC_NA`). Sem `bank`, lista todos os bancos do arquivo com descrições. Com `bank` (1-based, ex.: `68` para sirenes/buzinas, `137` para armas/explosões, `32` para motor Infernus), lê o cabeçalho binário real e retorna TODOS os sons individuais com `sound` (1-based), `duration_secs`, `sample_rate_hz`, `loopable` e descrição.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "archive": { "type": "string", "description": "Nome do arquivo SFX (ex.: 'GENRL', 'FEET', 'PAIN_A', 'SCRIPT', 'SPC_PA', 'SPC_GA', 'SPC_EA')." },
                    "bank": { "type": "integer", "minimum": 1, "description": "Opcional: índice 1-based do banco dentro do arquivo (ex.: 68=Sirenes/Buzinas, 137=Armas/Tiros, 46=Fogo, 99=Chuva). Se omitido, lista todos os bancos do arquivo." },
                    "limit": { "type": "integer", "default": 120, "minimum": 1, "maximum": 300 }
                },
                "required": ["archive"]
            }),
        },
        ToolDef {
            name: "gta_audio_list_streams",
            description: "Lista todas as estações/streams reais do jogo (`AMBIENCE`, `BEATS`, `CUTSCENE`, `AA` Police Scanner, `ADVERTS`, e as 11 rádios: `MH` Radio Los Santos, `CR` K-DST, `CH` Playback FM, `CO` K-Rose, `DS` Bounce FM, `HC` SF-UR, `MR` Radio X, `NJ` CSR, `RE` K-Jah West, `RG` Master Sounds, `TK` WCTR) ou lista/filtra todas as faixas (`track` 1-based + título/artista + tamanho) dentro de um stream específico.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "stream": { "type": "string", "description": "Opcional: nome do stream (ex.: 'AMBIENCE', 'BEATS', 'MH', 'CR', 'AA', 'CUTSCENE'). Se omitido, lista todos os streams disponíveis." },
                    "query": { "type": "string", "description": "Opcional: filtra faixas por título ou artista (ex.: 'beach', 'casino', 'ice cube', '2pac', 'club')." },
                    "limit": { "type": "integer", "default": 100, "minimum": 1, "maximum": 300 }
                }
            }),
        },
        ToolDef {
            name: "gta_audio_extract",
            description: "Extrai qualquer som SFX real do GTA SA para `.wav` (PCM16 mono decodificado) OU qualquer faixa de Stream (`AMBIENCE`, rádios, `BEATS`, `CUTSCENE`, `AA`) para `.ogg` (descriptografado do arquivo original) salvando em `output_path`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["sfx", "stream"], "description": "'sfx' para extrair de audio/SFX/* em .wav, ou 'stream' para extrair de audio/streams/* em .ogg." },
                    "archive": { "type": "string", "description": "Nome do arquivo SFX (ex.: 'GENRL', 'FEET', 'SPC_PA') ou Stream (ex.: 'AMBIENCE', 'MH', 'CR')." },
                    "bank_or_track": { "type": "integer", "minimum": 1, "description": "Número 1-based do banco (para SFX) ou da faixa/track (para Stream)." },
                    "sound": { "type": "integer", "minimum": 1, "default": 1, "description": "Número 1-based do som dentro do banco (somente para kind='sfx')." },
                    "output_path": { "type": "string", "description": "Caminho absoluto de saída (.wav para sfx ou .ogg para stream)." }
                },
                "required": ["kind", "archive", "bank_or_track", "output_path"]
            }),
        },
        ToolDef {
            name: "gta_audio_suggest_for_scene",
            description: "Consultor inteligente de Sound Design para o Modo Diretor: analisa um projeto `scene` completo (.gtascene.json) OU parâmetros descritivos (`location`, `vehicles`, `weapons`, `effects`, `weather`, `surface_group`, `mood`) e indica EXATAMENTE quais sons reais do GTA San Andreas colocar, quando disparar, volume ideal, loop e já devolve o array `ready_tracks_for_mix` pronto para passar em `gta_director_mix_audio`!",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "scene": { "type": "object", "description": "Opcional: objeto JSON completo da cena do Modo Diretor (extrai automaticamente atores, veículos, armas, efeitos VFX e duração)." },
                    "location": { "type": "string", "description": "Opcional: local/cenário (ex.: 'Santa Maria Beach', 'Grove Street', 'The Strip', 'Area 69', 'Alhambra')." },
                    "vehicles": { "type": "array", "items": { "type": "string" }, "description": "Opcional: modelos de veículos na cena (ex.: ['copcarla', 'infernus', 'savanna'])." },
                    "weapons": { "type": "array", "items": { "type": "string" }, "description": "Opcional: armas na cena (ex.: ['ak47', 'colt45', 'shotgun'])." },
                    "effects": { "type": "array", "items": { "type": "string" }, "description": "Opcional: efeitos oficiais (effects.fxp) na cena, ex.: ['explosion_large', 'fire_car', 'gunflash']; 'siren' sugere a sirene policial." },
                    "weather": { "type": "string", "description": "Opcional: clima (ex.: 'sol', 'chuva', 'tempestade')." },
                    "surface_group": { "type": "string", "description": "Opcional: piso retornado por `gta_world_probe_ground` ('road', 'sand', 'grass', 'wood', 'water')." },
                    "mood": { "type": "string", "description": "Opcional: clima emocional ('acao', 'festa', 'suspense', 'praia')." },
                    "duration_secs": { "type": "number", "default": 30.0, "description": "Duração da cena em segundos (se `scene` não for informado)." }
                }
            }),
        },
        ToolDef {
            name: "gta_director_mix_audio",
            description: "Mixer Multitrack Cinematográfico para vídeos do Modo Diretor: recebe o vídeo gravado (`video_path`, ex.: `.mp4`), extrai automaticamente TODOS os sons SFX (`GENRL`, `FEET`, `SPC_*`) e Streams (`AMBIENCE`, `BEATS`, rádios) referenciados em `tracks` (além de aceitar arquivos externos `.wav`/`.mp3`/`.ogg`), sincroniza cada som na timeline (`start_time`, `duration`, `loop`, `volume`, `fade_in`, `fade_out`, `trim_start`, `speed`) e exporta o `.mp4` final (H.264 + AAC 192kbps + faststart) via FFmpeg!",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "video_path": { "type": "string", "description": "Caminho absoluto do vídeo gravado pelo Modo Diretor (.mp4 ou .webm)." },
                    "output_path": { "type": "string", "description": "Caminho absoluto do vídeo final com áudio (.mp4 padrão, ou .webm)." },
                    "keep_existing_audio": { "type": "boolean", "default": false, "description": "Se true, preserva e mixa junto com eventual faixa de áudio já existente em `video_path`." },
                    "tracks": {
                        "type": "array",
                        "description": "Lista de faixas/eventos sonoros na timeline.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "label": { "type": "string", "description": "Rótulo descritivo opcional (ex.: 'Sirene Policial', 'Tiro AK-47')." },
                                "sfx": {
                                    "type": "object",
                                    "description": "Referência direta a um som SFX do GTA SA (extraído automaticamente em .wav).",
                                    "properties": {
                                        "archive": { "type": "string", "description": "Ex.: 'GENRL', 'FEET', 'PAIN_A', 'SPC_PA'." },
                                        "bank": { "type": "integer", "minimum": 1 },
                                        "sound": { "type": "integer", "minimum": 1, "default": 1 }
                                    },
                                    "required": ["archive", "bank"]
                                },
                                "stream": {
                                    "type": "object",
                                    "description": "Referência direta a uma faixa de Stream/Rádio do GTA SA (extraída automaticamente em .ogg).",
                                    "properties": {
                                        "name": { "type": "string", "description": "Ex.: 'AMBIENCE', 'BEATS', 'MH', 'CR', 'AA'." },
                                        "track": { "type": "integer", "minimum": 1 }
                                    },
                                    "required": ["name", "track"]
                                },
                                "file_path": { "type": "string", "description": "Opcional: caminho absoluto de áudio externo (.wav/.mp3/.ogg) caso não use `sfx` nem `stream`." },
                                "start_time": { "type": "number", "default": 0.0, "description": "Instante em segundos na timeline do vídeo em que o som começa." },
                                "duration": { "type": "number", "description": "Opcional: duração em segundos que este som toca (recomendado sempre informar quando `loop: true`)." },
                                "trim_start": { "type": "number", "default": 0.0, "description": "Opcional: segundo inicial dentro do áudio fonte (útil para pegar o refrão de uma música)." },
                                "loop": { "type": "boolean", "default": false, "description": "Se true, repete o áudio continuamente durante `duration` (ideal para sirene, motor, fogo, passos, chuva)." },
                                "volume": { "type": "number", "default": 1.0, "description": "Volume linear (0.0..3.0; ex.: 0.25 música fundo, 0.45 motor/passos, 0.70 sirene, 0.95 tiro/explosão)." },
                                "fade_in": { "type": "number", "default": 0.0, "description": "Fade-in suave em segundos." },
                                "fade_out": { "type": "number", "default": 0.0, "description": "Fade-out suave em segundos (requer `duration`)." },
                                "speed": { "type": "number", "default": 1.0, "description": "Velocidade de reprodução (0.5..2.0; padrão 1.0)." }
                            }
                        }
                    }
                },
                "required": ["video_path", "output_path", "tracks"]
            }),
        },
    ]
}

pub fn all_resources() -> Vec<ResourceDef> {
    vec![
        ResourceDef {
            uri: "gta://workspace/summary",
            name: "Resumo do Workspace GTA",
            description: "Estado atual da pasta do GTA aberta, contagens do catálogo e status do ModLoader.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/regions",
            name: "Regiões do Mapa (IDE/IPL)",
            description: "Lista de todas as regiões do mapa indexadas no catálogo com contagem de modelos e TXDs.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/ped-voices",
            name: "Catálogo de Vozes de Pedestres",
            description: "Lista oficial de vozes e bancos SFX de pedestres do GTA San Andreas.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://modloader/state",
            name: "Estado & Conflitos do ModLoader",
            description: "Pastas de mods, prioridades do modloader.ini e conflitos detectados entre mods.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://history/recent",
            name: "Histórico Recente de Alterações",
            description: "Últimas 50 modificações registradas pelo GTA Studio (GUI e MCP).",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://gxt/missions",
            name: "Catálogo Cronológico de Missões & Personagens GXT",
            description: "Mapa completo de atos, missões em ordem cronológica (127 tabelas), subgrupos de MAIN e 36 personagens com modelos 3D (.dff/.txd).",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://savegames",
            name: "Savegames do GTA San Andreas (.b)",
            description: "Lista em tempo real dos savegames encontrados em Documents/GTA San Andreas User Files com progresso 100%, dinheiro, backups e lista de 33 casas/safehouses.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://director/locations",
            name: "Locações Cinematográficas do Modo Diretor",
            description: "Guia curado de 21 cenários icônicos de GTA San Andreas (Grove Street, Glen Park, Santa Maria Beach, Área 69, Monte Chiliad, etc.) com região, âncora 3D e posição sugerida de câmera.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://director/animations",
            name: "Guia Semântico de Animações IFP & 17 Bones de Attach",
            description: "Mapeamento de intenções humanas (talking, shooting, walking, dancing, smoking...) para arquivos .ifp/animações exatas e os 17 bones HAnim para anexar objetos em atores.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://director/cj-wardrobe",
            name: "Enciclopédia Total do Guarda-Roupa do CJ (player.img + shopping.dat + american.gxt)",
            description: "Índice completo ao vivo de TODAS as roupas, shorts, calças, óculos de sol/grau, bonés, tênis, cabelos, acessórios e uniformes do CJ com nome oficial do jogo, subtipo em PT-BR, cor, loja e preço.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/effects",
            name: "Gerenciador de Effects (effects.fxp + effectsPC.txd)",
            description: "Formato dos efeitos de partículas oficiais do GTA SA (sistemas, emissores, blocos FX_INFO e curvas), quais canais alterar para quantidade, tamanho, cor, espalhamento e duração, e o fluxo gta_fx_*.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/backups",
            name: "Backups, histórico e restaurar ao padrão",
            description: "Como o GTA Studio (app e MCP) guarda o original e cada versão antes de gravar direto no jogo, e como reverter alterações (gta_history_revert), restaurar originais (gta_backup_restore_original) e resetar texturas (gta_txd_restore_original).",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/txd-conventions",
            name: "Guia Oficial de Texturas (.TXD) & RenderWare 3.6",
            description: "Regras de ouro do GTA San Andreas para criar mods de texturas sem crash: potências de 2, DXT1 vs DXT5, mipmaps, limite de 31 chars, cadeia txdp, remap de carros e workflow autônomo.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/artcraft-photocraft",
            name: "Guia de Integração TXD ↔ ArtCraft / PhotoCraft MCP",
            description: "Referência rápida de como editar texturas do GTA San Andreas com qualidade Photoshop usando o PhotoCraft MCP (suíte ArtCraft) e reimportar automaticamente para o ModLoader.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/dff-materials",
            name: "Guia Oficial de Materiais .DFF, Prelight & 2DFX",
            description: "Códigos RGBA especiais de pintura de veículos, plugins Specular/Reflection (MatFX), Day/Night Vertex Colors e efeitos 2DFX no RenderWare 3.6.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://objects/taxonomy",
            name: "Taxonomia Completa dos Objetos do GTA SA (24 Categorias & Regiões)",
            description: "Mapa semântico completo das 24 categorias de objetos, prefixos de regiões de San Andreas e guia de uso da Enciclopédia de Objetos.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/rigging-modeling",
            name: "Guia Oficial de Rigging, Esqueletos HAnimPLG, SkinPLG, Modelagem 3D e COL3",
            description: "Especificação completa RenderWare 3.6 (0x1803FFFF) para GTA SA: tabela oficial dos 32 bones HAnim, regras anti-crash do SkinPLG, dummies de veículos, conversão Blender Y-Up→Z-Up e checklist de instalação no ModLoader.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/world-atlas",
            name: "Atlas Mundial, Geografia, Prédios, Chão 3D & Posicionamento (Modo Diretor + Editor de Mapa)",
            description: "Guia completo de coordenadas Z-up/Three.js, raycasting 3D real em `.col` + `water.dat`, alturas de chão para Peds/Veículos/Objetos e fluxo das 7 ferramentas `gta_world_*`.",
            mime_type: "text/markdown",
        },
        ResourceDef {
            uri: "gta://world/landmarks",
            name: "Enciclopédia Curada dos 65+ Marcos, Prédios e Locais Icônicos de San Andreas",
            description: "Lista estruturada em JSON de 65+ locais icônicos de Los Santos, San Fierro, Las Venturas, Red County, Flint County, Whetstone, Tierra Robada e Bone County com coordenadas, regiões IPL, categorias e descrições.",
            mime_type: "application/json",
        },
        ResourceDef {
            uri: "gta://docs/audio-sound-design",
            name: "Enciclopédia Total de Áudio do GTA SA & Guia de Sound Design (Modo Diretor)",
            description: "Mapa completo dos 137 bancos GENRL (motores por veículo, sirenes, tiros/armas, explosões, fogo, chuva), passos FEET, vozes SPC_*, AMBIENCE, 11 rádios oficiais e regras de mixagem multitrack no Modo Diretor.",
            mime_type: "text/markdown",
        },
        ResourceDef {
            uri: "gta://audio/director-cues",
            name: "Catálogo Curado de 55+ Cues de Áudio Prontos para o Modo Diretor",
            description: "Lista JSON pronta com archive/bank/sound ou stream/track, volume ideal, loop e quando usar cada som (sirenes, motores, armas, explosões, passos, clima, ambientes e rádios).",
            mime_type: "application/json",
        },
    ]
}

pub fn all_prompts() -> Vec<PromptDef> {
    vec![
        PromptDef {
            name: "create_mod_package",
            description: "Fluxo completo para criar um novo mod isolado em uma pasta dedicada do ModLoader e validar integridade/conflitos.",
            arguments: vec![
                PromptArgDef {
                    name: "mod_name",
                    description: "Nome da pasta do mod no ModLoader (ex.: 'pack-supercarros').",
                    required: true,
                },
                PromptArgDef {
                    name: "goal",
                    description: "O que o mod deve alterar no GTA San Andreas.",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "tune_vehicle",
            description: "Ajusta física (handling.cfg), definição (vehicles.ide) e pintura (carcols.dat) de um veículo para um estilo específico.",
            arguments: vec![
                PromptArgDef {
                    name: "vehicle",
                    description: "Nome do veículo (ex.: 'infernus', 'elegy', 'sultan').",
                    required: true,
                },
                PromptArgDef {
                    name: "style",
                    description: "Estilo desejado (ex.: 'drift', 'supercarro 350km/h', 'off-road', 'blindado').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "build_map_scene",
            description: "Busca modelos no catálogo de regiões, posiciona instâncias em um arquivo .ipl e salva com segurança no ModLoader.",
            arguments: vec![
                PromptArgDef {
                    name: "region",
                    description: "Região do mapa (ex.: 'LAe', 'LAn', 'SFn', 'vegasE').",
                    required: true,
                },
                PromptArgDef {
                    name: "description",
                    description: "Descrição da cena ou alteração desejada no mapa.",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "translate_gxt_table",
            description: "Busca e traduz entradas de uma tabela .gxt preservando tags de cor e controle do GTA (~r~, ~g~, ~k~).",
            arguments: vec![
                PromptArgDef {
                    name: "table",
                    description: "Nome da tabela GXT (ex.: 'MAIN', 'INTRO1').",
                    required: true,
                },
                PromptArgDef {
                    name: "target_language",
                    description: "Idioma de destino (ex.: 'Português do Brasil').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "audit_and_fix_mods",
            description: "Audita conflitos no ModLoader, integridade de .img e diferenças contra o jogo vanilla, gerando relatório e plano de correção.",
            arguments: vec![],
        },
        PromptDef {
            name: "customize_and_send_car_to_save",
            description: "Personaliza um veículo (modelo, cores carcols.dat, peças carmods.dat e extras) e salva diretamente na garagem de uma casa em um savegame (.b).",
            arguments: vec![
                PromptArgDef {
                    name: "vehicle",
                    description: "Nome ou Model ID do veículo (ex.: 'elegy', 'infernus', '562').",
                    required: true,
                },
                PromptArgDef {
                    name: "save",
                    description: "Slot ou nome do savegame (ex.: '1' ou 'GTASAsf1.b').",
                    required: true,
                },
                PromptArgDef {
                    name: "garage",
                    description: "Casa/garagem de destino (ex.: 'Johnson House', 'Doherty Garage').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "direct_gta_episode",
            description: "Roteiriza, monta, revisa visualmente (frame-a-frame) e grava um filme/episódio completo em GTA San Andreas usando o Modo Diretor via Live Bridge.",
            arguments: vec![
                PromptArgDef {
                    name: "premise",
                    description: "Premissa ou roteiro do episódio (ex.: 'Emboscada noturna dos Ballas na Grove Street com CJ e Big Smoke').",
                    required: true,
                },
                PromptArgDef {
                    name: "output_dir",
                    description: "Pasta onde salvar os projetos .gtascene.json, takes .webm e o vídeo final (ex.: 'C:/Videos/gta_ep1').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "create_texture_pack_mod",
            description: "Fluxo autônomo completo para criar um mod de texturas (.txd) — fachada, loja, gangue, veículo ou região inteira — no ModLoader com inspeção visual por Contact Sheet e auditoria automática de VRAM/DXT.",
            arguments: vec![
                PromptArgDef {
                    name: "mod_name",
                    description: "Nome da pasta isolada no ModLoader (ex.: 'grove-street-cyberpunk').",
                    required: true,
                },
                PromptArgDef {
                    name: "theme",
                    description: "Tema visual ou modificação desejada (ex.: 'Fachada Cluckin Bell brasileira + letreiro neon', 'Grove Street Cyberpunk').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "create_vehicle_livery_mod",
            description: "Cria uma livery/envelopamento completo em qualquer veículo do GTA SA usando mapa UV sobreposto, composição de camadas, ajustes de material/reflexo no .dff e validação em 4 ângulos 3D via Live Bridge.",
            arguments: vec![
                PromptArgDef {
                    name: "vehicle",
                    description: "Nome do modelo do veículo (ex.: 'elegy', 'jester', 'sultan', 'infernus').",
                    required: true,
                },
                PromptArgDef {
                    name: "design",
                    description: "Descrição visual da pintura/livery desejada (ex.: 'Corrida de rua japonesa vermelha e branca com faixas douradas e número 69').",
                    required: true,
                },
                PromptArgDef {
                    name: "mod_name",
                    description: "Nome da pasta do mod no ModLoader (ex.: 'elegy-livery-ia').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "edit_texture_with_artcraft",
            description: "Edita uma ou mais texturas de um .txd do GTA San Andreas diretamente pelo motor MCP do ArtCraft / PhotoCraft (camadas, curvas, níveis, estilos, filtros, tipografia) e reimporta automaticamente para o GTA Studio / ModLoader com preview Antes/Depois.",
            arguments: vec![
                PromptArgDef {
                    name: "txd_source",
                    description: "Nome do arquivo .txd (ex.: 'elegy.txd', 'lae_cj_house.txd', 'cj_ped.txd').",
                    required: true,
                },
                PromptArgDef {
                    name: "goal",
                    description: "Edição visual desejada (ex.: 'Remasterizar nitidez + contraste cinematográfico + letreiro neon com brilho externo').",
                    required: true,
                },
                PromptArgDef {
                    name: "mod_name",
                    description: "Pasta do mod no ModLoader (ex.: 'remaster-artcraft').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "rig_and_install_character_mod",
            description: "Fluxo completo para criar, importar (.obj), modelar/esculpir, ajustar esqueleto (HAnimPLG), riggar pesos (SkinPLG), gerar colisão (COL3), validar e instalar um personagem, veículo ou prop 100% funcional no GTA San Andreas via ModLoader.",
            arguments: vec![
                PromptArgDef {
                    name: "target_model",
                    description: "Modelo alvo a criar ou substituir no GTA SA (ex.: 'smoke', 'fam1', 'infernus', 'meu_prop').",
                    required: true,
                },
                PromptArgDef {
                    name: "kind",
                    description: "Tipo de modelo: 'ped', 'vehicle' ou 'object'.",
                    required: true,
                },
                PromptArgDef {
                    name: "mod_name",
                    description: "Pasta do mod no ModLoader (ex.: 'meu-personagem-3d').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "plan_world_placement_and_scene",
            description: "Fluxo de planejamento espacial 3D usando o Atlas Mundial (`gta_world_*`) para conhecer um lugar do mapa, mapear prédios/estruturas ao redor, descobrir a altura exata do chão via raycasting `.col` e posicionar atores/câmeras no Modo Diretor ou construir/editar objetos no Modo de Edição de Mapa.",
            arguments: vec![
                PromptArgDef {
                    name: "location",
                    description: "Lugar desejado no mapa (ex.: 'Santa Maria Beach', 'Grove Street', 'The Strip', 'Area 69', 'Mount Chiliad' ou coordenadas 'x,y').",
                    required: true,
                },
                PromptArgDef {
                    name: "mode",
                    description: "Objetivo: 'director' (cena cinematográfica no Modo Diretor) ou 'map_edit' (adicionar/mover/editar prédios e props em .ipl no Modo de Edição de Mapa).",
                    required: true,
                },
                PromptArgDef {
                    name: "goal",
                    description: "O que você quer montar ou editar nesse lugar (ex.: 'Reunião do CJ e amigos na areia', 'Construir uma praça com palmeiras e bancos em frente à delegacia').",
                    required: true,
                },
            ],
        },
        PromptDef {
            name: "sound_design_director_video",
            description: "Fluxo completo de Sound Design cinematográfico para um vídeo do Modo Diretor: analisa a cena, seleciona sirenes, motores, tiros, explosões, passos, clima, vozes e ambientes reais do GTA San Andreas e mixa todas as trilhas sincronizadas diretamente no .mp4 final.",
            arguments: vec![
                PromptArgDef {
                    name: "video_path",
                    description: "Caminho do vídeo .mp4 (ou .webm) gravado pelo Modo Diretor.",
                    required: true,
                },
                PromptArgDef {
                    name: "scene_description",
                    description: "Descrição da cena ou caminho do .gtascene.json (ex.: 'Perseguição policial na Grove Street com Infernus, viaturas, tiros de AK-47 e explosão aos 18s').",
                    required: true,
                },
                PromptArgDef {
                    name: "output_path",
                    description: "Caminho do .mp4 final com áudio mixado (ex.: 'C:/Videos/cena_com_som.mp4').",
                    required: true,
                },
            ],
        },
    ]
}
