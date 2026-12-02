use std::path::Path;

use gta_engine::{
    artcraft_photocraft_doc, audio_extract, audio_inspect_bank, audio_list_streams, audio_scan,
    audio_search, audio_sound_design_guide_doc, audio_suggest_for_scene, col_generate_from_dff,
    col_inspect, create_mod_folder, delete_mod_folder, dff_edit_2dfx, dff_edit_materials,
    dff_edit_vertex_colors, dff_export_obj, dff_flip_uvs_save, dff_inspect_and_check,
    dff_materials_doc, dff_render_preview_3d, dff_render_uv_map, dff_transform_geometry,
    director_assemble_episode, director_bridge_call, director_capture_frame,
    director_check_framing, director_cj_wardrobe,
    director_cj_wardrobe_doc, director_create_scene, director_list_modloader_assets,
    director_mix_audio, director_patch_scene, director_peek_ifp, director_probe_ground,
    director_record_take, director_search_assets, gxt_get_mission_script, gxt_get_voice_map,
    gxt_list_languages, gxt_list_missions, gxt_patch_entries, gxt_search, ifp_edit, ifp_inspect,
    img_batch_process, img_check_integrity, img_extract_entries, img_list, img_rebuild,
    img_remove_or_rename, img_upsert_files, inspect_modloader_overview, integrity_compare_files,
    integrity_compare_img, list_history, load_carcols, load_carmods, load_group_file,
    load_handling, load_melee_dat, load_ped_relations, load_ped_stats, load_peds_ide,
    load_popcycle, load_shopping_dat, load_vehicles_ide, load_weapon_dat, map_decompile_ipl,
    map_get_model_collisions, map_get_timecyc, map_list_ipls, map_load_ipl, map_mutate_ipl,
    map_update_ide, mod_audit_assets, object_dossier, object_find_placements,
    objects_encyclopedia_stats, objects_semantic_search, objects_taxonomy_doc, patch_carcols,
    patch_group_file, patch_handling, patch_melee_dat, patch_ped_relations, patch_ped_stats,
    patch_peds_ide, patch_popcycle, patch_shopping_dat, patch_vehicles_ide, patch_weapon_dat,
    rename_mod_folder, rig_convert_character_skeleton, rig_edit_skeleton, rig_edit_skin_weights,
    rig_embed_collision, rig_import_obj_to_dff, rig_inspect_external_character,
    rig_inspect_skeleton, rig_modeling_knowledge_doc, rig_overlay_skin_on_base, rig_sculpt_mesh,
    rig_validate_game_ready, savegame_backup_action, savegame_completion_report,
    savegame_delete_garage_car, savegame_edit, savegame_list, savegame_load,
    savegame_put_garage_car, txd_alpha_edit, txd_artcraft_batch, txd_artcraft_commands,
    txd_artcraft_edit, txd_artcraft_handoff, txd_artcraft_status, txd_batch_retexture_region,
    txd_color_grade, txd_compose_layers, txd_contact_sheet, txd_conventions_doc,
    txd_create_from_spec, txd_draw_text_sign, txd_export_texture_png, txd_inspect, txd_transform,
    txd_upsert_texture, world_atlas_guide_doc, world_find_clear_spots, world_find_structures,
    world_inspect_area, world_list_interiors, world_overview, world_probe_ground,
    world_query_radius, world_resolve_location, AddDummyFrameSpec, CarColsPatchInput,
    CharacterConvertOptions, ColorGradeSpec, ComposeLayerSpec, CreateTextureItemSpec,
    Dff2dfxLightSpec, DffGeometryTransformSpec, DffMaterialPatch, DffVertexColorSpec,
    DirectorAudioTrackSpec, DrawTextSignSpec, EngineSession, GxtPatchEntry, MapInstanceMutation,
    MeshSculptOp, ObjToDffOptions, PhotoCraftNewCanvasSpec, PhotoCraftStepSpec, PutGarageCarInput,
    director_effects, SaveTarget, ShoppingPatchInput, SkeletonBonePatch, SkinWeightOp, DIRECTOR_ANIM_INTENTS,
    DIRECTOR_ATTACH_BONES, DIRECTOR_DURATION_PRESETS_SECS, DIRECTOR_EASINGS,
    DIRECTOR_LOCATIONS, DIRECTOR_MAX_DURATION_SECS, DIRECTOR_MIN_DURATION_SECS,
    DIRECTOR_SCENE_CONVENTIONS, DIRECTOR_SOUND_CUES, DIRECTOR_VIDEO_FORMATS, SAFEHOUSES,
    WORLD_LANDMARKS,
};
use gta_engine::{texture_web_fetch, texture_web_search, FetchOptions};
use gta_engine::enex_service::{enex_edit, enex_list, EnexListFilter, EnexOp};
use gta_engine::{
    fx_export_texture_png, fx_get_system, fx_import_texture, fx_list_systems, fx_list_textures,
    fx_save_system, history_revert, list_originals, restore_original, txd_original_diff,
    txd_restore_original, FX_DOC,
};
use gta_engine::{
    parse_route_point, resolve_route_point, world_roads_near, world_route, KeyframeOptions,
    RouteOptions, RoutePoint,
};
use gta_formats::{gta_sa_gxt_hash, ped_voice_catalog, DataGroupKind};
use serde_json::{json, Value};

use crate::protocol::{tool_err, tool_ok_image_and_json, tool_ok_json, tool_ok_text};

/// `gta://docs/backups`: how direct edits are backed up and undone (shared with the app).
const BACKUPS_DOC: &str = "# Backups, histórico e restaurar ao padrão\n\
\n\
- Gravações no ModLoader (`save_mode='modloader'`, padrão) não tocam o jogo: para desfazer, remova o arquivo da pasta do mod.\n\
- Toda gravação DIRETA no jogo (save_mode='direct', inclusive dentro de .img), feita pelo app GTA Studio ou por este MCP, guarda antes:\n\
  - o original do jogo, uma única vez: `<GTA>/gta-studio-backups/originais/<caminho>` (entradas de .img em `<img>.entries/<entrada>`; `.ausente` = não existia);\n\
  - o estado logo antes de cada alteração: `<GTA>/gta-studio-backups/versoes/<id>/...`, anexado à entrada do histórico (`backups`).\n\
- `gta_history_list`: histórico unificado app + MCP (`source`='mcp' para o MCP). `gta_history_revert(id)` desfaz uma alteração com `backups`; a reversão também entra no histórico (`reverts_id`) e pode ser revertida.\n\
- `gta_backup_list_originals`: o que já foi alterado diretamente e se ainda difere do original. `gta_backup_restore_original(file_path, img_entry?)` volta um arquivo/entrada ao original do jogo.\n\
- Texturas: `gta_txd_original_diff` mostra texturas alteradas/adicionadas/removidas em relação ao original; `gta_txd_restore_original(textures=[...])` reseta texturas específicas (ou o TXD inteiro) ao padrão.\n\
- O app mostra as mesmas informações na tela Histórico (Reverter / Original / Arquivos modificados) e no editor TXD (pontos nas texturas alteradas, \"Restaurar textura original\").\n";

pub struct ServerConfig {
    pub read_only: bool,
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty())
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    str_arg(args, key).ok_or_else(|| format!("Parâmetro obrigatório ausente: `{key}`."))
}

fn usize_arg(args: &Value, key: &str, default: usize) -> usize {
    args.get(key)
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(default)
}

fn bool_arg(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn save_target_from_args(session: &EngineSession, args: &Value) -> Result<SaveTarget, String> {
    let mode = str_arg(args, "save_mode");
    let folder = str_arg(args, "mod_folder")
        .map(|s| s.to_string())
        .or_else(|| Some(session.default_mod_folder.clone()));
    SaveTarget::from_mode_str(mode, folder)
}

fn require_write(cfg: &ServerConfig) -> Result<(), String> {
    if cfg.read_only {
        return Err(
            "Servidor MCP iniciado em modo --read-only: operações de escrita estão bloqueadas."
                .to_string(),
        );
    }
    Ok(())
}

pub fn dispatch_tool(
    session: &mut EngineSession,
    cfg: &ServerConfig,
    name: &str,
    args: &Value,
) -> Value {
    match dispatch_tool_inner(session, cfg, name, args) {
        Ok(val) => val,
        Err(msg) => tool_err(msg),
    }
}

fn dispatch_tool_inner(
    session: &mut EngineSession,
    cfg: &ServerConfig,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        // ==================== 1. WORKSPACE & CATÁLOGO ====================
        "gta_workspace_open" => {
            let root = req_str(args, "gta_root")?;
            let status = session.open_gta_folder(Path::new(root))?;
            Ok(tool_ok_json(&status))
        }
        "gta_workspace_status" => Ok(tool_ok_json(&session.status())),
        "gta_catalog_search" => {
            let models = session.search_catalog(
                str_arg(args, "query"),
                str_arg(args, "category"),
                str_arg(args, "region"),
                usize_arg(args, "limit", 50),
            );
            Ok(tool_ok_json(&json!({
                "count": models.len(),
                "models": models
            })))
        }
        "gta_catalog_txd_relations" => {
            let txd = req_str(args, "txd_name")?;
            Ok(tool_ok_json(&session.resolve_txd_relations(txd)))
        }
        "gta_model_measure_bounds" => {
            let model = req_str(args, "model_name")?;
            let (bounds, source) = session.measure_model_bounds(model)?;
            Ok(tool_ok_json(&json!({ "source": source, "bounds": bounds })))
        }

        // ==================== 2. ARQUIVOS .IMG & LOTE ====================
        "gta_img_list" => {
            let img = req_str(args, "img_path")?;
            let res = img_list(
                session,
                img,
                str_arg(args, "query"),
                str_arg(args, "extension"),
                usize_arg(args, "limit", 100),
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_img_inspect_integrity" => {
            let img = req_str(args, "img_path")?;
            Ok(tool_ok_json(&img_check_integrity(session, img)?))
        }
        "gta_img_extract" => {
            let img = req_str(args, "img_path")?;
            let out_dir = req_str(args, "output_dir")?;
            let names: Vec<String> = serde_json::from_value(
                args.get("entry_names")
                    .cloned()
                    .ok_or_else(|| "Parâmetro obrigatório ausente: `entry_names`.".to_string())?,
            )
            .map_err(|e| format!("`entry_names` inválido: {e}"))?;
            let extracted = img_extract_entries(session, img, &names, Path::new(out_dir))?;
            Ok(tool_ok_json(&json!({ "extracted": extracted })))
        }
        "gta_img_upsert_files" => {
            require_write(cfg)?;
            let img = str_arg(args, "img_path").unwrap_or("gta3.img");
            let files: Vec<String> = serde_json::from_value(
                args.get("file_paths")
                    .cloned()
                    .ok_or_else(|| "Parâmetro obrigatório ausente: `file_paths`.".to_string())?,
            )
            .map_err(|e| format!("`file_paths` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let saved = img_upsert_files(session, img, &files, &target)?;
            Ok(tool_ok_json(&json!({
                "via_modloader": target.is_modloader(),
                "saved": saved
            })))
        }
        "gta_img_remove_or_rename" => {
            require_write(cfg)?;
            let img = req_str(args, "img_path")?;
            let remove_names: Vec<String> = args
                .get("remove_names")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`remove_names` inválido: {e}"))?
                .unwrap_or_default();
            let rename_pair = match (str_arg(args, "rename_from"), str_arg(args, "rename_to")) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            };
            let msg = img_remove_or_rename(session, img, &remove_names, rename_pair)?;
            Ok(tool_ok_text(msg))
        }
        "gta_img_rebuild" => {
            require_write(cfg)?;
            let img = req_str(args, "img_path")?;
            Ok(tool_ok_text(img_rebuild(session, img)?))
        }
        "gta_img_batch_process" => {
            require_write(cfg)?;
            let action = req_str(args, "action")?;
            let input_dir = req_str(args, "input_dir")?;
            let output_dir = req_str(args, "output_dir")?;
            let summary = img_batch_process(
                action,
                Path::new(input_dir),
                Path::new(output_dir),
                str_arg(args, "format"),
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
            )?;
            Ok(tool_ok_json(&summary))
        }

        // ==================== 3. TEXTURAS .TXD ====================
        "gta_txd_inspect" => {
            let src = req_str(args, "txd_source")?;
            Ok(tool_ok_json(&txd_inspect(session, src)?))
        }
        "gta_txd_export_png" => {
            let src = req_str(args, "txd_source")?;
            let tex = req_str(args, "texture_name")?;
            let out_p = str_arg(args, "output_png_path").map(Path::new);
            let include_img = bool_arg(args, "include_image", true);
            let (png_bytes, width, height, saved_path) =
                txd_export_texture_png(session, src, tex, out_p)?;
            let meta = json!({
                "txd_source": src,
                "texture_name": tex,
                "width": width,
                "height": height,
                "png_bytes": png_bytes.len(),
                "saved_path": saved_path
            });
            if include_img {
                Ok(tool_ok_image_and_json(&png_bytes, &meta))
            } else {
                Ok(tool_ok_json(&meta))
            }
        }
        "gta_txd_upsert_texture" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let tex = req_str(args, "texture_name")?;
            let img_p = req_str(args, "image_path")?;
            let target = save_target_from_args(session, args)?;
            let saved = txd_upsert_texture(
                session,
                src,
                tex,
                Path::new(img_p),
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                bool_arg(args, "create_if_missing", false),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&json!({ "saved_path": saved, "via_modloader": target.is_modloader() })))
        }
        "gta_texture_search_web" => {
            let query = req_str(args, "query")?;
            let limit = usize_arg(args, "limit", 12);
            let (res, sheet) = texture_web_search(
                query,
                str_arg(args, "kind"),
                limit,
                bool_arg(args, "commercial_only", true),
            )?;
            Ok(match sheet {
                Some(png) => tool_ok_image_and_json(&png, &res),
                None => tool_ok_json(&res),
            })
        }
        "gta_texture_fetch_web" => {
            let source = req_str(args, "source")?;
            let crop = args.get("crop").and_then(|v| v.as_array()).and_then(|a| {
                let n: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
                (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
            });
            let u32_opt = |k: &str| args.get(k).and_then(|v| v.as_u64()).map(|n| n as u32);
            let opts = FetchOptions {
                resolution: str_arg(args, "resolution").map(str::to_string),
                crop,
                rotate: u32_opt("rotate").unwrap_or(0),
                flip_h: bool_arg(args, "flip_horizontal", false),
                flip_v: bool_arg(args, "flip_vertical", false),
                width: u32_opt("width"),
                height: u32_opt("height"),
                fit: str_arg(args, "fit").map(str::to_string),
                power_of_two: bool_arg(args, "power_of_two", true),
                make_tileable: bool_arg(args, "make_tileable", false),
                remove_color: str_arg(args, "remove_color").map(str::to_string),
                remove_tolerance: args.get("remove_tolerance").and_then(|v| v.as_f64()).unwrap_or(0.12) as f32,
                output_name: str_arg(args, "output_name").map(str::to_string),
            };
            let (res, preview) = texture_web_fetch(source, &opts)?;
            Ok(tool_ok_image_and_json(&preview, &res))
        }
        "gta_txd_transform" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let op = req_str(args, "operation")?;
            let target = save_target_from_args(session, args)?;
            let saved = txd_transform(
                session,
                src,
                op,
                str_arg(args, "texture_name"),
                args.get("width").and_then(|v| v.as_u64()).map(|n| n as u32),
                args.get("height").and_then(|v| v.as_u64()).map(|n| n as u32),
                str_arg(args, "compression"),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&json!({ "saved_path": saved, "operation": op })))
        }
        "gta_txd_contact_sheet" => {
            let src = req_str(args, "txd_source")?;
            let cols = usize_arg(args, "columns", 4);
            let thumb = usize_arg(args, "thumb_size", 128) as u32;
            let page = usize_arg(args, "page", 0);
            let max_items = usize_arg(args, "max_items", 24);
            let out_png = str_arg(args, "output_png_path").map(Path::new);
            let (png_bytes, meta) =
                txd_contact_sheet(session, src, cols, thumb, page, max_items, out_png)?;
            Ok(tool_ok_image_and_json(&png_bytes, &meta))
        }
        "gta_txd_color_grade" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let grade_val = args
                .get("grade")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `grade`.".to_string())?;
            let spec: ColorGradeSpec = serde_json::from_value(grade_val)
                .map_err(|e| format!("`grade` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = txd_color_grade(
                session,
                src,
                str_arg(args, "texture_name"),
                &spec,
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_txd_alpha_edit" => {
            let action = req_str(args, "action")?;
            if !action.eq_ignore_ascii_case("extract_alpha_png") {
                require_write(cfg)?;
            }
            let src = req_str(args, "txd_source")?;
            let tex_name = req_str(args, "texture_name")?;
            let tol = args.get("tolerance").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(0.18);
            let soft = args.get("softness").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(0.08);
            let op = args.get("opacity").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(1.0);
            let target = save_target_from_args(session, args)?;
            let (maybe_png, meta) = txd_alpha_edit(
                session,
                src,
                tex_name,
                action,
                str_arg(args, "chroma_hex"),
                tol,
                soft,
                op,
                str_arg(args, "mask_image_path").map(Path::new),
                str_arg(args, "output_png_path").map(Path::new),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            if let Some(png) = maybe_png {
                Ok(tool_ok_image_and_json(&png, &meta))
            } else {
                Ok(tool_ok_json(&meta))
            }
        }
        "gta_txd_compose_layers" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let tex_name = req_str(args, "texture_name")?;
            let layers_val = args
                .get("layers")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `layers`.".to_string())?;
            let layers: Vec<ComposeLayerSpec> = serde_json::from_value(layers_val)
                .map_err(|e| format!("`layers` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = txd_compose_layers(
                session,
                src,
                tex_name,
                str_arg(args, "base_color"),
                args.get("canvas_width").and_then(|v| v.as_u64()).map(|n| n as u32),
                args.get("canvas_height").and_then(|v| v.as_u64()).map(|n| n as u32),
                &layers,
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                bool_arg(args, "create_if_missing", false),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_txd_draw_text_sign" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let tex_name = req_str(args, "texture_name")?;
            let sign_val = args
                .get("sign")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `sign`.".to_string())?;
            let spec: DrawTextSignSpec = serde_json::from_value(sign_val)
                .map_err(|e| format!("`sign` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = txd_draw_text_sign(
                session,
                src,
                tex_name,
                &spec,
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_txd_create_from_spec" => {
            require_write(cfg)?;
            let txd_name = req_str(args, "txd_name")?;
            let tex_val = args
                .get("textures")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `textures`.".to_string())?;
            let items: Vec<CreateTextureItemSpec> = serde_json::from_value(tex_val)
                .map_err(|e| format!("`textures` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = txd_create_from_spec(
                session,
                txd_name,
                &items,
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_txd_batch_retexture_region" => {
            require_write(cfg)?;
            let grade_val = args
                .get("grade")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `grade`.".to_string())?;
            let spec: ColorGradeSpec = serde_json::from_value(grade_val)
                .map_err(|e| format!("`grade` inválido: {e}"))?;
            let txd_names: Option<Vec<String>> = args
                .get("txd_names")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect());
            let target = save_target_from_args(session, args)?;
            let res = txd_batch_retexture_region(
                session,
                str_arg(args, "region"),
                txd_names.as_deref(),
                str_arg(args, "name_filter"),
                &spec,
                args.get("max_resolution").and_then(|v| v.as_u64()).map(|n| n as u32),
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                usize_arg(args, "limit", 40),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_mod_audit_assets" => {
            let auto_fix = bool_arg(args, "auto_fix", false);
            if auto_fix {
                require_write(cfg)?;
            }
            let res = mod_audit_assets(
                session,
                str_arg(args, "mod_folder"),
                str_arg(args, "dir_path").map(Path::new),
                auto_fix,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_txd_artcraft_status" => {
            let res = txd_artcraft_status(
                str_arg(args, "custom_cli_path"),
                str_arg(args, "bridge_addr"),
            );
            Ok(tool_ok_json(&res))
        }
        "gta_txd_artcraft_commands" => {
            let res = txd_artcraft_commands(
                str_arg(args, "filter"),
                usize_arg(args, "limit", 60),
                str_arg(args, "custom_cli_path"),
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_txd_artcraft_edit" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let tex_name = req_str(args, "texture_name")?;
            let steps_val = args
                .get("steps")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `steps`.".to_string())?;
            let steps: Vec<PhotoCraftStepSpec> = serde_json::from_value(steps_val)
                .map_err(|e| format!("`steps` inválido: {e}"))?;
            let new_canvas: Option<PhotoCraftNewCanvasSpec> = args
                .get("new_canvas")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`new_canvas` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let (preview_png, meta) = txd_artcraft_edit(
                session,
                src,
                tex_name,
                &steps,
                bool_arg(args, "stop_on_error", true),
                bool_arg(args, "create_if_missing", false),
                new_canvas.as_ref(),
                str_arg(args, "save_project_path").map(Path::new),
                str_arg(args, "bridge_addr"),
                str_arg(args, "control_token"),
                bool_arg(args, "auto_power_of_two", true),
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                str_arg(args, "output_path").map(Path::new),
                &target,
                str_arg(args, "custom_cli_path"),
            )?;
            Ok(tool_ok_image_and_json(&preview_png, &meta))
        }
        "gta_txd_artcraft_batch" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let steps_val = args
                .get("steps")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `steps`.".to_string())?;
            let steps: Vec<PhotoCraftStepSpec> = serde_json::from_value(steps_val)
                .map_err(|e| format!("`steps` inválido: {e}"))?;
            let tex_names: Option<Vec<String>> = args
                .get("texture_names")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                });
            let target = save_target_from_args(session, args)?;
            let (sheet_png, meta) = txd_artcraft_batch(
                session,
                src,
                tex_names.as_deref(),
                str_arg(args, "name_filter"),
                &steps,
                bool_arg(args, "stop_on_error", false),
                bool_arg(args, "auto_power_of_two", true),
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                usize_arg(args, "limit", 24),
                str_arg(args, "output_path").map(Path::new),
                &target,
                str_arg(args, "custom_cli_path"),
            )?;
            Ok(tool_ok_image_and_json(&sheet_png, &meta))
        }
        "gta_txd_artcraft_handoff" => {
            let action = req_str(args, "action")?;
            if !action.eq_ignore_ascii_case("export") {
                require_write(cfg)?;
            }
            let src = req_str(args, "txd_source")?;
            let target = save_target_from_args(session, args)?;
            let (maybe_png, meta) = txd_artcraft_handoff(
                session,
                action,
                src,
                str_arg(args, "texture_name"),
                str_arg(args, "export_dir").map(Path::new),
                str_arg(args, "export_format"),
                bool_arg(args, "open_gui", false),
                str_arg(args, "edited_file_path").map(Path::new),
                bool_arg(args, "auto_power_of_two", true),
                str_arg(args, "compression"),
                bool_arg(args, "generate_mipmaps", true),
                bool_arg(args, "create_if_missing", false),
                str_arg(args, "output_path").map(Path::new),
                &target,
                str_arg(args, "custom_cli_path"),
            )?;
            if let Some(png) = maybe_png {
                Ok(tool_ok_image_and_json(&png, &meta))
            } else {
                Ok(tool_ok_json(&meta))
            }
        }

        // ==================== 4. DFF & COL ====================
        "gta_dff_inspect" => {
            let src = req_str(args, "dff_source")?;
            Ok(tool_ok_json(&dff_inspect_and_check(session, src)?))
        }
        "gta_dff_flip_uvs" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let target = save_target_from_args(session, args)?;
            let msg = dff_flip_uvs_save(
                session,
                src,
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_text(msg))
        }
        "gta_col_inspect" => {
            let src = req_str(args, "col_source")?;
            let models = col_inspect(session, src)?;
            Ok(tool_ok_json(&json!({ "count": models.len(), "models": models })))
        }
        "gta_dff_render_uv_map" => {
            let src = req_str(args, "dff_source")?;
            let geom_idx = args.get("geometry_index").and_then(|v| v.as_u64()).map(|n| n as usize);
            let mat_idx = args.get("material_index").and_then(|v| v.as_u64()).map(|n| n as usize);
            let size = usize_arg(args, "size", 512) as u32;
            let overlay = bool_arg(args, "overlay_txd", true);
            let (png, meta) = dff_render_uv_map(
                session,
                src,
                geom_idx,
                mat_idx,
                str_arg(args, "texture_filter"),
                size,
                overlay,
                str_arg(args, "txd_source"),
                str_arg(args, "output_png_path").map(Path::new),
            )?;
            Ok(tool_ok_image_and_json(&png, &meta))
        }
        "gta_dff_render_preview_3d" => {
            let src = req_str(args, "dff_source")?;
            let mode = str_arg(args, "lighting_mode").unwrap_or("studio");
            let night_blend = args.get("night_blend").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(0.0);
            let size = usize_arg(args, "size", 768) as u32;
            let (png, meta) =
                dff_render_preview_3d(session, src, str_arg(args, "txd_source"), mode, night_blend, size)?;
            Ok(tool_ok_image_and_json(&png, &meta))
        }
        "gta_dff_edit_materials" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let patches_val = args
                .get("patches")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patches`.".to_string())?;
            let patches: Vec<DffMaterialPatch> = serde_json::from_value(patches_val)
                .map_err(|e| format!("`patches` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = dff_edit_materials(
                session,
                src,
                &patches,
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_dff_edit_vertex_colors" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let spec_val = args
                .get("spec")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `spec`.".to_string())?;
            let spec: DffVertexColorSpec = serde_json::from_value(spec_val)
                .map_err(|e| format!("`spec` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = dff_edit_vertex_colors(
                session,
                src,
                &spec,
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_dff_transform_geometry" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let spec_val = args
                .get("spec")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `spec`.".to_string())?;
            let spec: DffGeometryTransformSpec = serde_json::from_value(spec_val)
                .map_err(|e| format!("`spec` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = dff_transform_geometry(
                session,
                src,
                &spec,
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_dff_edit_2dfx" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let geom_idx = usize_arg(args, "geometry_index", 0);
            let clear = bool_arg(args, "clear_existing", false);
            let lights: Vec<Dff2dfxLightSpec> = args
                .get("add_lights")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`add_lights` inválido: {e}"))?
                .unwrap_or_default();
            let target = save_target_from_args(session, args)?;
            let res = dff_edit_2dfx(
                session,
                src,
                geom_idx,
                clear,
                &lights,
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_dff_export_obj" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let out_p = Path::new(req_str(args, "output_obj_path")?);
            let exp_tex = bool_arg(args, "export_textures", true);
            let res = dff_export_obj(session, src, out_p, exp_tex)?;
            Ok(tool_ok_json(&res))
        }
        "gta_col_generate_from_dff" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let target = save_target_from_args(session, args)?;
            let res = col_generate_from_dff(
                session,
                src,
                str_arg(args, "model_name"),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 5. MAPA 3D (.IPL, .IDE, TIMECYC) ====================
        "gta_map_list_regions" => {
            let list = map_list_ipls(session, str_arg(args, "region_filter"))?;
            Ok(tool_ok_json(&json!({ "count": list.len(), "ipl_sources": list })))
        }
        "gta_map_load_ipl" => {
            let ipl_q = req_str(args, "ipl_query")?;
            let (src, instances) = map_load_ipl(session, ipl_q)?;
            let q = str_arg(args, "query").unwrap_or("").to_ascii_lowercase();
            let limit = usize_arg(args, "limit", 150).min(1000);
            let total = instances.len();
            let filtered: Vec<_> = instances
                .into_iter()
                .enumerate()
                .filter(|(_, it)| {
                    q.is_empty()
                        || it.model_name.to_ascii_lowercase().contains(&q)
                        || it.id.to_string() == q
                })
                .take(limit)
                .map(|(index, it)| json!({ "index": index, "instance": it }))
                .collect();
            Ok(tool_ok_json(&json!({
                "source": src,
                "total_instances": total,
                "returned": filtered.len(),
                "instances": filtered
            })))
        }
        "gta_map_decompile_ipl" => {
            let ipl_q = req_str(args, "ipl_query")?;
            Ok(tool_ok_json(&map_decompile_ipl(session, ipl_q)?))
        }
        "gta_map_mutate_ipl" => {
            require_write(cfg)?;
            let ipl_q = req_str(args, "ipl_query")?;
            let mutations: Vec<MapInstanceMutation> = serde_json::from_value(
                args.get("mutations")
                    .cloned()
                    .ok_or_else(|| "Parâmetro obrigatório ausente: `mutations`.".to_string())?,
            )
            .map_err(|e| format!("`mutations` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let msg = map_mutate_ipl(session, ipl_q, &mutations, &target)?;
            Ok(tool_ok_text(msg))
        }
        "gta_map_update_ide" => {
            require_write(cfg)?;
            let ide_rel = req_str(args, "ide_rel_path")?;
            let model_id = args
                .get("model_id")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Parâmetro obrigatório ausente: `model_id`.".to_string())?
                as u32;
            let model_name = req_str(args, "model_name")?;
            let txd_name = req_str(args, "txd_name")?;
            let draw_distance = args
                .get("draw_distance")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| "Parâmetro obrigatório ausente: `draw_distance`.".to_string())?
                as f32;
            let flags = args
                .get("flags")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Parâmetro obrigatório ausente: `flags`.".to_string())?
                as u32;
            let time_on = args.get("time_on").and_then(|v| v.as_u64()).map(|n| n as u8);
            let time_off = args.get("time_off").and_then(|v| v.as_u64()).map(|n| n as u8);
            let target = save_target_from_args(session, args)?;
            let saved = map_update_ide(
                session,
                ide_rel,
                model_id,
                model_name,
                txd_name,
                draw_distance,
                flags,
                time_on,
                time_off,
                &target,
            )?;
            Ok(tool_ok_json(&json!({ "saved_path": saved })))
        }
        "gta_map_get_timecyc" => Ok(tool_ok_json(&map_get_timecyc(session))),
        "gta_enex_list" => {
            let near = args.get("near").and_then(|v| v.as_array()).and_then(|a| {
                let n: Vec<f32> = a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
                (n.len() == 3).then(|| [n[0], n[1], n[2]])
            });
            let uids = args
                .get("uids")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_u64()).collect::<Vec<_>>());
            let filter = EnexListFilter {
                query: str_arg(args, "query"),
                interior: args.get("interior").and_then(|v| v.as_i64()).map(|n| n as i32),
                near,
                file: str_arg(args, "file"),
                uids,
                savegame: str_arg(args, "savegame"),
                savegame_dir: str_arg(args, "savegame_dir"),
                mod_folder: str_arg(args, "mod_folder"),
            };
            Ok(tool_ok_json(&enex_list(session, &filter)?))
        }
        "gta_enex_edit" => {
            require_write(cfg)?;
            let ops: Vec<EnexOp> = serde_json::from_value(
                args.get("operations")
                    .cloned()
                    .ok_or_else(|| "Parâmetro obrigatório ausente: `operations`.".to_string())?,
            )
            .map_err(|e| format!("`operations` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            Ok(tool_ok_json(&enex_edit(session, &ops, &target)?))
        }

        // ==================== 6. IFP ====================
        "gta_ifp_inspect" => {
            let src = req_str(args, "ifp_source")?;
            Ok(tool_ok_json(&ifp_inspect(session, src)?))
        }
        "gta_ifp_edit" => {
            require_write(cfg)?;
            let src = req_str(args, "ifp_source")?;
            let op = req_str(args, "operation")?;
            let target = save_target_from_args(session, args)?;
            let saved = ifp_edit(
                session,
                src,
                op,
                str_arg(args, "anim_name"),
                str_arg(args, "new_name"),
                str_arg(args, "merge_ifp_source"),
                str_arg(args, "target_version"),
                str_arg(args, "output_path").map(Path::new),
                &target,
            )?;
            Ok(tool_ok_json(&json!({ "saved_path": saved, "operation": op })))
        }

        // ==================== 7. DATA — VEÍCULOS ====================
        "gta_handling_query" => {
            let root = session.require_gta_root()?;
            let (file, path, from_ml) =
                load_handling(root, true, session.effective_mod_folder(None))?;
            let q = str_arg(args, "query").unwrap_or("").to_ascii_lowercase();
            let sec = str_arg(args, "section").unwrap_or("standard").to_ascii_lowercase();
            let limit = usize_arg(args, "limit", 25).min(300);

            let filter_std = |v: &&gta_formats::VehicleHandlingEntry| {
                q.is_empty() || v.vehicle_identifier.to_ascii_lowercase().contains(&q)
            };
            let result = match sec.as_str() {
                "bikes" => json!({
                    "path": path, "from_modloader": from_ml,
                    "entries": file.bikes.iter().filter(|v| q.is_empty() || v.vehicle_identifier.to_ascii_lowercase().contains(&q)).take(limit).collect::<Vec<_>>()
                }),
                "boats" => json!({
                    "path": path, "from_modloader": from_ml,
                    "entries": file.boats.iter().filter(|v| q.is_empty() || v.vehicle_identifier.to_ascii_lowercase().contains(&q)).take(limit).collect::<Vec<_>>()
                }),
                "flying" => json!({
                    "path": path, "from_modloader": from_ml,
                    "entries": file.flying.iter().filter(|v| q.is_empty() || v.vehicle_identifier.to_ascii_lowercase().contains(&q)).take(limit).collect::<Vec<_>>()
                }),
                "all" => json!({
                    "path": path, "from_modloader": from_ml,
                    "standard": file.vehicles.iter().filter(filter_std).take(limit).collect::<Vec<_>>(),
                    "bikes": file.bikes.iter().filter(|v| q.is_empty() || v.vehicle_identifier.to_ascii_lowercase().contains(&q)).take(limit).collect::<Vec<_>>(),
                    "boats": file.boats.iter().filter(|v| q.is_empty() || v.vehicle_identifier.to_ascii_lowercase().contains(&q)).take(limit).collect::<Vec<_>>(),
                    "flying": file.flying.iter().filter(|v| q.is_empty() || v.vehicle_identifier.to_ascii_lowercase().contains(&q)).take(limit).collect::<Vec<_>>()
                }),
                _ => json!({
                    "path": path, "from_modloader": from_ml,
                    "entries": file.vehicles.iter().filter(filter_std).take(limit).collect::<Vec<_>>()
                }),
            };
            Ok(tool_ok_json(&result))
        }
        "gta_handling_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let veh = req_str(args, "vehicle_identifier")?;
            let patch = args
                .get("patch")
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patch`.".to_string())?;
            let target = save_target_from_args(session, args)?;
            let res = patch_handling(
                &root,
                veh,
                str_arg(args, "section"),
                patch,
                &target,
                session.allow_direct_write,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_vehicles_ide_query" => {
            let root = session.require_gta_root()?;
            let (file, path, from_ml) =
                load_vehicles_ide(root, true, session.effective_mod_folder(None))?;
            let q = str_arg(args, "query").unwrap_or("").to_ascii_lowercase();
            let limit = usize_arg(args, "limit", 40).min(300);
            let items: Vec<_> = file
                .vehicles
                .into_iter()
                .filter(|v| {
                    q.is_empty()
                        || v.id.to_string() == q
                        || v.model_name.to_ascii_lowercase().contains(&q)
                        || v.game_name.to_ascii_lowercase().contains(&q)
                        || v.handling_id.to_ascii_lowercase().contains(&q)
                })
                .take(limit)
                .collect();
            Ok(tool_ok_json(&json!({
                "path": path, "from_modloader": from_ml, "count": items.len(), "vehicles": items
            })))
        }
        "gta_vehicles_ide_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let q = req_str(args, "vehicle_query")?;
            let patch = args
                .get("patch")
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patch`.".to_string())?;
            let target = save_target_from_args(session, args)?;
            let res = patch_vehicles_ide(&root, q, patch, &target, session.allow_direct_write)?;
            Ok(tool_ok_json(&res))
        }
        "gta_carcols_query" => {
            let root = session.require_gta_root()?;
            let (file, path, from_ml) =
                load_carcols(root, true, session.effective_mod_folder(None))?;
            let q = str_arg(args, "vehicle_query").unwrap_or("").to_ascii_lowercase();
            let include_palette = bool_arg(args, "include_palette", true);
            let cars: Vec<_> = file
                .cars
                .into_iter()
                .filter(|c| q.is_empty() || c.vehicle_name.to_ascii_lowercase().contains(&q))
                .collect();
            Ok(tool_ok_json(&json!({
                "path": path,
                "from_modloader": from_ml,
                "palette": if include_palette { serde_json::to_value(&file.colors).unwrap_or(Value::Null) } else { Value::Null },
                "cars": cars
            })))
        }
        "gta_carcols_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let add_palette_color = args.get("add_palette_color").and_then(|c| {
                Some((
                    c.get("r")?.as_u64()? as u8,
                    c.get("g")?.as_u64()? as u8,
                    c.get("b")?.as_u64()? as u8,
                    c.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()),
                ))
            });
            let set_variations: Option<Vec<Vec<usize>>> = args
                .get("set_variations")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`set_variations` inválido: {e}"))?;
            let add_variation: Option<Vec<usize>> = args
                .get("add_variation")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`add_variation` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = patch_carcols(
                &root,
                CarColsPatchInput {
                    add_palette_color,
                    vehicle_name: str_arg(args, "vehicle_name").map(|s| s.to_string()),
                    set_variations,
                    add_variation,
                },
                &target,
                session.allow_direct_write,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_carmods_query" => {
            let root = session.require_gta_root()?;
            let (file, path, from_ml) =
                load_carmods(root, true, session.effective_mod_folder(None))?;
            let q = str_arg(args, "vehicle_query").unwrap_or("").to_ascii_lowercase();
            let vehicles: Vec<_> = file
                .mods
                .into_iter()
                .filter(|v| q.is_empty() || v.vehicle_name.to_ascii_lowercase().contains(&q))
                .collect();
            Ok(tool_ok_json(&json!({
                "path": path, "from_modloader": from_ml, "vehicles": vehicles, "wheels": file.wheels
            })))
        }
        "gta_groups_query" => {
            let root = session.require_gta_root()?;
            let kind = match req_str(args, "kind")?.to_ascii_lowercase().as_str() {
                "cargrp" => DataGroupKind::Cargrp,
                "pedgrp" => DataGroupKind::Pedgrp,
                other => return Err(format!("kind inválido '{other}'. Use 'cargrp' ou 'pedgrp'.")),
            };
            let (file, path, from_ml) =
                load_group_file(root, kind, true, session.effective_mod_folder(None))?;
            let q = str_arg(args, "query").unwrap_or("").to_ascii_lowercase();
            let groups: Vec<_> = file
                .groups
                .into_iter()
                .filter(|g| {
                    q.is_empty()
                        || g.comment.to_ascii_lowercase().contains(&q)
                        || g.label_pt.to_ascii_lowercase().contains(&q)
                        || g.members.iter().any(|m| m.to_ascii_lowercase().contains(&q))
                })
                .collect();
            Ok(tool_ok_json(&json!({
                "path": path, "from_modloader": from_ml, "vanilla_limit": file.vanilla_limit, "groups": groups
            })))
        }
        "gta_groups_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let kind = match req_str(args, "kind")?.to_ascii_lowercase().as_str() {
                "cargrp" => DataGroupKind::Cargrp,
                "pedgrp" => DataGroupKind::Pedgrp,
                other => return Err(format!("kind inválido '{other}'. Use 'cargrp' ou 'pedgrp'.")),
            };
            let group_q = req_str(args, "group_query")?;
            let set_members = args
                .get("set_members")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`set_members` inválido: {e}"))?;
            let add_members = args
                .get("add_members")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`add_members` inválido: {e}"))?;
            let remove_members = args
                .get("remove_members")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`remove_members` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = patch_group_file(
                &root,
                kind,
                group_q,
                set_members,
                add_members,
                remove_members,
                &target,
                session.allow_direct_write,
            )?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 8. PEDESTRES & POPULAÇÃO ====================
        "gta_peds_query" => {
            let root = session.require_gta_root()?;
            let src = str_arg(args, "source").unwrap_or("peds_ide");
            let q = str_arg(args, "query").unwrap_or("").to_ascii_lowercase();
            let limit = usize_arg(args, "limit", 40).min(300);
            match src {
                "peds_ide" => {
                    let (file, path, from_ml) =
                        load_peds_ide(root, true, session.effective_mod_folder(None))?;
                    let items: Vec<_> = file
                        .entries
                        .into_iter()
                        .filter(|p| {
                            q.is_empty()
                                || p.id.to_string() == q
                                || p.model_name.to_ascii_lowercase().contains(&q)
                                || p.default_ped_type.to_ascii_lowercase().contains(&q)
                        })
                        .take(limit)
                        .collect();
                    Ok(tool_ok_json(&json!({ "path": path, "from_modloader": from_ml, "entries": items })))
                }
                "ped_stats" => {
                    let (file, path, from_ml) =
                        load_ped_stats(root, true, session.effective_mod_folder(None))?;
                    let items: Vec<_> = file
                        .entries
                        .into_iter()
                        .filter(|s| q.is_empty() || s.name.to_ascii_lowercase().contains(&q))
                        .take(limit)
                        .collect();
                    Ok(tool_ok_json(&json!({ "path": path, "from_modloader": from_ml, "entries": items })))
                }
                "ped_relations" => {
                    let (file, path, from_ml) =
                        load_ped_relations(root, true, session.effective_mod_folder(None))?;
                    let items: Vec<_> = file
                        .groups
                        .into_iter()
                        .filter(|g| q.is_empty() || g.ped_type.to_ascii_lowercase().contains(&q))
                        .take(limit)
                        .collect();
                    Ok(tool_ok_json(&json!({ "path": path, "from_modloader": from_ml, "groups": items })))
                }
                other => Err(format!("source inválido '{other}'. Use 'peds_ide', 'ped_stats' ou 'ped_relations'.")),
            }
        }
        "gta_peds_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let src = req_str(args, "source")?;
            let key = req_str(args, "target_key")?;
            let patch = args
                .get("patch")
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patch`.".to_string())?;
            let target = save_target_from_args(session, args)?;
            let res = match src {
                "peds_ide" => patch_peds_ide(&root, key, patch, &target, session.allow_direct_write)?,
                "ped_stats" => patch_ped_stats(&root, key, patch, &target, session.allow_direct_write)?,
                "ped_relations" => patch_ped_relations(&root, key, patch, &target, session.allow_direct_write)?,
                other => return Err(format!("source inválido '{other}'.")),
            };
            Ok(tool_ok_json(&res))
        }
        "gta_popcycle_query" => {
            let root = session.require_gta_root()?;
            let (file, path, from_ml) =
                load_popcycle(root, true, session.effective_mod_folder(None))?;
            let q = str_arg(args, "zone_query").unwrap_or("").to_ascii_lowercase();
            let zones: Vec<_> = file
                .zones
                .into_iter()
                .filter(|z| {
                    q.is_empty()
                        || z.zone_key.to_ascii_lowercase().contains(&q)
                        || z.label_pt.to_ascii_lowercase().contains(&q)
                })
                .collect();
            Ok(tool_ok_json(&json!({ "path": path, "from_modloader": from_ml, "zones": zones })))
        }
        "gta_popcycle_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let zone_q = req_str(args, "zone_query")?;
            let schedule = str_arg(args, "schedule").unwrap_or("weekday");
            let slot = usize_arg(args, "time_slot_index", 0);
            let patch = args
                .get("patch")
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patch`.".to_string())?;
            let target = save_target_from_args(session, args)?;
            let res = patch_popcycle(
                &root,
                zone_q,
                schedule,
                slot,
                patch,
                &target,
                session.allow_direct_write,
            )?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 9. ARMAS & COMBATE ====================
        "gta_weapons_query" => {
            let root = session.require_gta_root()?;
            let src = str_arg(args, "source").unwrap_or("weapon_dat");
            let q = str_arg(args, "query").unwrap_or("").to_ascii_lowercase();
            if src == "melee_dat" {
                let (file, path, from_ml) =
                    load_melee_dat(root, true, session.effective_mod_folder(None))?;
                let combos: Vec<_> = file
                    .combos
                    .into_iter()
                    .filter(|c| q.is_empty() || c.name.to_ascii_lowercase().contains(&q))
                    .collect();
                Ok(tool_ok_json(&json!({ "path": path, "from_modloader": from_ml, "combos": combos })))
            } else {
                let (file, path, from_ml) =
                    load_weapon_dat(root, true, session.effective_mod_folder(None))?;
                let guns: Vec<_> = file
                    .gun_weapons
                    .into_iter()
                    .filter(|w| q.is_empty() || w.weapon_type.to_ascii_lowercase().contains(&q))
                    .collect();
                let melees: Vec<_> = file
                    .melee_weapons
                    .into_iter()
                    .filter(|w| q.is_empty() || w.weapon_type.to_ascii_lowercase().contains(&q))
                    .collect();
                Ok(tool_ok_json(&json!({
                    "path": path, "from_modloader": from_ml, "gun_weapons": guns, "melee_weapons": melees
                })))
            }
        }
        "gta_weapons_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let src = str_arg(args, "source").unwrap_or("weapon_dat");
            let key = req_str(args, "target_key")?;
            let patch = args
                .get("patch")
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patch`.".to_string())?;
            let target = save_target_from_args(session, args)?;
            let res = if src == "melee_dat" {
                patch_melee_dat(&root, key, patch, &target, session.allow_direct_write)?
            } else {
                let skill = args.get("skill_level").and_then(|v| v.as_i64()).map(|n| n as i32);
                let is_melee = bool_arg(args, "is_melee", false);
                patch_weapon_dat(
                    &root,
                    key,
                    skill,
                    is_melee,
                    patch,
                    &target,
                    session.allow_direct_write,
                )?
            };
            Ok(tool_ok_json(&res))
        }

        // ==================== 10. SHOPPING.DAT ====================
        "gta_shopping_query" => {
            let root = session.require_gta_root()?;
            let (file, path, from_ml) =
                load_shopping_dat(root, true, session.effective_mod_folder(None))?;
            let sq = str_arg(args, "shop_query").unwrap_or("").to_ascii_lowercase();
            let iq = str_arg(args, "item_query").unwrap_or("").to_ascii_lowercase();
            let shops: Vec<_> = file
                .shops
                .into_iter()
                .filter(|s| sq.is_empty() || s.name.to_ascii_lowercase().contains(&sq))
                .map(|mut s| {
                    if !iq.is_empty() {
                        s.items.retain(|i| i.to_ascii_lowercase().contains(&iq));
                    }
                    s
                })
                .filter(|s| iq.is_empty() || !s.items.is_empty())
                .collect();
            let prices: Vec<_> = file
                .prices
                .into_iter()
                .filter(|p| {
                    iq.is_empty()
                        || p.name.to_ascii_lowercase().contains(&iq)
                        || p.model_name
                            .as_deref()
                            .map(|m| m.to_ascii_lowercase().contains(&iq))
                            .unwrap_or(false)
                })
                .take(150)
                .collect();
            Ok(tool_ok_json(&json!({
                "path": path, "from_modloader": from_ml, "shops": shops, "prices": prices
            })))
        }
        "gta_shopping_patch" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?.to_path_buf();
            let input: ShoppingPatchInput = serde_json::from_value(args.clone())
                .map_err(|e| format!("Argumentos inválidos para shopping_patch: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = patch_shopping_dat(&root, input, &target, session.allow_direct_write)?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 11. GXT ====================
        "gta_gxt_list_languages" => Ok(tool_ok_json(&gxt_list_languages(session)?)),
        "gta_gxt_search" => {
            let gxt = str_arg(args, "gxt_name").unwrap_or("american.gxt");
            let (tables, hits) = gxt_search(
                session,
                gxt,
                str_arg(args, "table"),
                str_arg(args, "query"),
                usize_arg(args, "limit", 100),
            )?;
            Ok(tool_ok_json(&json!({
                "gxt_name": gxt,
                "tables_count": tables.len(),
                "hits_count": hits.len(),
                "hits": hits
            })))
        }
        "gta_gxt_patch_entries" => {
            require_write(cfg)?;
            let gxt = str_arg(args, "gxt_name").unwrap_or("american.gxt");
            let patches: Vec<GxtPatchEntry> = serde_json::from_value(
                args.get("patches")
                    .cloned()
                    .ok_or_else(|| "Parâmetro obrigatório ausente: `patches`.".to_string())?,
            )
            .map_err(|e| format!("`patches` inválido: {e}"))?;
            let target = save_target_from_args(session, args)?;
            let msg = gxt_patch_entries(session, gxt, &patches, &target)?;
            Ok(tool_ok_text(msg))
        }
        "gta_gxt_hash" => {
            let key = req_str(args, "key")?;
            let hash = gta_sa_gxt_hash(key);
            Ok(tool_ok_json(&json!({
                "key": key,
                "hash_u32": hash,
                "hash_hex": format!("{hash:08X}")
            })))
        }
        "gta_gxt_list_missions" => {
            let res = gxt_list_missions(str_arg(args, "group"), str_arg(args, "query"));
            Ok(tool_ok_json(&res))
        }
        "gta_gxt_get_mission_script" => {
            let mission = req_str(args, "mission")?;
            let gxt = str_arg(args, "gxt_name").unwrap_or("american.gxt");
            let res = gxt_get_mission_script(
                session,
                gxt,
                mission,
                str_arg(args, "context"),
                str_arg(args, "speaker"),
                str_arg(args, "main_subgroup"),
                usize_arg(args, "limit", 400),
            )?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 12. ÁUDIO, MODLOADER, INTEGRIDADE & HISTÓRICO ====================
        "gta_audio_scan" => Ok(tool_ok_json(&audio_scan(session)?)),
        "gta_modloader_overview" => {
            let root = session.require_gta_root()?;
            Ok(tool_ok_json(&inspect_modloader_overview(root)))
        }
        "gta_modloader_manage_folder" => {
            require_write(cfg)?;
            let root = session.require_gta_root()?;
            let action = req_str(args, "action")?;
            let folder = req_str(args, "folder_name")?;
            match action {
                "create" => {
                    let p = create_mod_folder(root, folder)?;
                    Ok(tool_ok_json(&json!({ "created": p.display().to_string() })))
                }
                "rename" => {
                    let nn = req_str(args, "new_name")?;
                    let p = rename_mod_folder(root, folder, nn)?;
                    Ok(tool_ok_json(&json!({ "renamed_to": p.display().to_string() })))
                }
                "delete" => {
                    delete_mod_folder(root, folder)?;
                    Ok(tool_ok_text(format!("Pasta modloader/{folder} removida.")))
                }
                other => Err(format!("action inválido '{other}'. Use 'create', 'rename' ou 'delete'.")),
            }
        }
        "gta_integrity_compare" => {
            let cat = str_arg(args, "category").unwrap_or("all");
            if cat.eq_ignore_ascii_case("img") {
                let img = req_str(args, "img_path")?;
                Ok(tool_ok_json(&integrity_compare_img(session, img)?))
            } else {
                Ok(tool_ok_json(&integrity_compare_files(session, cat)?))
            }
        }
        "gta_history_list" => {
            let limit = usize_arg(args, "limit", 50);
            Ok(tool_ok_json(&list_history(session.gta_root.as_deref(), limit)))
        }
        "gta_history_revert" => {
            require_write(cfg)?;
            let id = req_str(args, "id")?;
            Ok(tool_ok_json(&history_revert(session, id)?))
        }
        "gta_backup_list_originals" => {
            let only = bool_arg(args, "only_modified", false);
            Ok(tool_ok_json(&list_originals(session, only)?))
        }
        "gta_backup_restore_original" => {
            require_write(cfg)?;
            let fp = req_str(args, "file_path")?;
            let msg = restore_original(session, fp, str_arg(args, "img_entry"))?;
            Ok(tool_ok_json(&json!({ "message": msg })))
        }
        "gta_txd_original_diff" => {
            let src = req_str(args, "txd_source")?;
            Ok(tool_ok_json(&txd_original_diff(session, src, str_arg(args, "compare_path"))?))
        }
        "gta_txd_restore_original" => {
            require_write(cfg)?;
            let src = req_str(args, "txd_source")?;
            let textures: Vec<String> = args
                .get("textures")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str()).map(str::to_string).collect())
                .unwrap_or_default();
            let target = save_target_from_args(session, args)?;
            let res = txd_restore_original(session, src, &textures, str_arg(args, "compare_path"), &target)?;
            Ok(tool_ok_json(&res))
        }

        // ==================== EFFECTS (effects.fxp + effectsPC.txd) ====================
        "gta_fx_list_systems" => Ok(tool_ok_json(&fx_list_systems(
            session,
            str_arg(args, "query"),
            str_arg(args, "category"),
        )?)),
        "gta_fx_get_system" => {
            let name = req_str(args, "name")?;
            Ok(tool_ok_json(&fx_get_system(session, name)?))
        }
        "gta_fx_save_system" => {
            require_write(cfg)?;
            let raw = args
                .get("system")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `system`.".to_string())?;
            let system: gta_formats::fx_project::FxSystem = serde_json::from_value(raw)
                .map_err(|e| format!("`system` inválido (use o JSON de gta_fx_get_system): {e}"))?;
            let target = save_target_from_args(session, args)?;
            let res = fx_save_system(session, system, bool_arg(args, "add_if_missing", false), &target)?;
            Ok(tool_ok_json(&res))
        }
        "gta_fx_list_textures" => Ok(tool_ok_json(&fx_list_textures(session, str_arg(args, "query"))?)),
        "gta_fx_export_texture" => {
            let name = req_str(args, "name")?;
            let out_p = str_arg(args, "output_png_path").map(Path::new);
            let (png, width, height, saved_path) = fx_export_texture_png(session, name, out_p)?;
            let meta = json!({ "name": name, "width": width, "height": height, "saved_path": saved_path });
            Ok(tool_ok_image_and_json(&png, &meta))
        }
        "gta_fx_import_texture" => {
            require_write(cfg)?;
            let name = req_str(args, "name")?;
            let img = req_str(args, "image_path")?;
            let target = save_target_from_args(session, args)?;
            Ok(tool_ok_json(&fx_import_texture(session, name, Path::new(img), &target)?))
        }

        // ==================== 13. SAVEGAMES (.b) ====================
        "gta_savegame_list" => {
            let res = savegame_list(str_arg(args, "dir_path"))?;
            Ok(tool_ok_json(&res))
        }
        "gta_savegame_load" => {
            let save = req_str(args, "save")?;
            let res = savegame_load(save, str_arg(args, "dir_path"))?;
            Ok(tool_ok_json(&res))
        }
        "gta_savegame_edit" => {
            require_write(cfg)?;
            let save = req_str(args, "save")?;
            let patch = args
                .get("patch")
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patch`.".to_string())?;
            let auto_backup = bool_arg(args, "auto_backup", true);
            let res = savegame_edit(save, str_arg(args, "dir_path"), patch, auto_backup)?;
            Ok(tool_ok_json(&res))
        }
        "gta_savegame_put_garage_car" => {
            require_write(cfg)?;
            let save = req_str(args, "save")?;
            let garage_index = usize_arg(args, "garage_index", 0);
            let slot_in_garage = usize_arg(args, "slot_in_garage", 0);
            let model_id = args
                .get("model_id")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Parâmetro obrigatório ausente: `model_id`.".to_string())?
                as u16;
            let mod_names: Vec<String> = args
                .get("mod_names")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let mod_ids: Vec<u16> = args
                .get("mod_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_u64().map(|n| n as u16))
                        .collect()
                })
                .unwrap_or_default();
            let req = PutGarageCarInput {
                file_path: save.to_string(),
                garage_index,
                slot_in_garage,
                model_id,
                color1: usize_arg(args, "color1", 0) as u8,
                color2: usize_arg(args, "color2", 0) as u8,
                color3: usize_arg(args, "color3", 0) as u8,
                color4: usize_arg(args, "color4", 0) as u8,
                mod_names,
                mod_ids,
                nitros: usize_arg(args, "nitros", 0) as u8,
                hydraulics: bool_arg(args, "hydraulics", false),
                bulletproof: bool_arg(args, "bulletproof", false),
                fireproof: bool_arg(args, "fireproof", false),
                explosion_proof: bool_arg(args, "explosion_proof", false),
                collision_proof: bool_arg(args, "collision_proof", false),
                radio: usize_arg(args, "radio", 5) as u8,
                // Tool contract: 0 = none, 1..3 = paintjob. The save stores 0-based, 255 = none.
                paintjob: match usize_arg(args, "paintjob", 0) {
                    0 => 255,
                    n => (n.min(3) - 1) as u8,
                },
                auto_backup: bool_arg(args, "auto_backup", true),
            };
            let res = savegame_put_garage_car(session, &req)?;
            Ok(tool_ok_json(&res))
        }
        "gta_savegame_delete_garage_car" => {
            require_write(cfg)?;
            let save = req_str(args, "save")?;
            let garage_index = usize_arg(args, "garage_index", 0);
            let slot_in_garage = usize_arg(args, "slot_in_garage", 0);
            let slot_index_override = args
                .get("slot_index")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize);
            let auto_backup = bool_arg(args, "auto_backup", true);
            let res = savegame_delete_garage_car(
                save,
                str_arg(args, "dir_path"),
                garage_index,
                slot_in_garage,
                slot_index_override,
                auto_backup,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_savegame_backup" => {
            let action = req_str(args, "action")?;
            if action != "list" {
                require_write(cfg)?;
            }
            let save = req_str(args, "save")?;
            let target_slot = args.get("target_slot").and_then(|v| v.as_u64()).map(|n| n as u8);
            let res = savegame_backup_action(
                action,
                save,
                str_arg(args, "dir_path"),
                str_arg(args, "label"),
                str_arg(args, "backup_path"),
                target_slot,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_savegame_completion" => {
            let save = req_str(args, "save")?;
            let include_coords = bool_arg(args, "include_pending_coords", false);
            let res = savegame_completion_report(save, str_arg(args, "dir_path"), include_coords)?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 14. MAP EDITOR PRO & GXT VOICE MAP ====================
        "gta_map_get_collisions" => {
            let names: Vec<String> = args
                .get("model_names")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .ok_or_else(|| "Parâmetro obrigatório ausente: `model_names` (array).".to_string())?;
            let res = map_get_model_collisions(session, &names)?;
            Ok(tool_ok_json(&res))
        }
        "gta_gxt_get_voice_map" => {
            let res = gxt_get_voice_map(
                str_arg(args, "table"),
                str_arg(args, "key"),
                usize_arg(args, "limit", 100),
            )?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 15. MODO DIRETOR & CINEMA POR IA ====================
        "gta_director_search_assets" => {
            let res = director_search_assets(
                session,
                str_arg(args, "category"),
                str_arg(args, "query"),
                usize_arg(args, "limit", 30),
            );
            Ok(tool_ok_json(&res))
        }
        "gta_director_list_modloader_assets" => {
            let res = director_list_modloader_assets(
                session,
                str_arg(args, "query"),
                str_arg(args, "mod_folder"),
                str_arg(args, "kind"),
                usize_arg(args, "limit", 80),
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_cj_wardrobe" => {
            let res = director_cj_wardrobe(
                session,
                str_arg(args, "query"),
                str_arg(args, "slot"),
                str_arg(args, "garment_type"),
                str_arg(args, "color"),
                str_arg(args, "shop"),
                bool_arg(args, "include_tattoos", false),
                usize_arg(args, "limit", 80),
            );
            Ok(tool_ok_json(&res))
        }
        "gta_director_peek_ifp" => {
            let ifp_name = req_str(args, "ifp_name")?;
            let res = director_peek_ifp(session, ifp_name)?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_probe_ground" => {
            let region = str_arg(args, "region").unwrap_or("");
            let x = args
                .get("x")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| "Parâmetro obrigatório ausente: `x` (number).".to_string())?
                as f32;
            let y = args
                .get("y")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| "Parâmetro obrigatório ausente: `y` (number).".to_string())?
                as f32;
            let radius = args
                .get("radius")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32)
                .unwrap_or(25.0);
            let res = director_probe_ground(session, region, x, y, radius)?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_status" => {
            let res = director_bridge_call("status", json!({}), 10)?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_create_scene" => {
            require_write(cfg)?;
            let scene = args
                .get("scene")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `scene` (object).".to_string())?;
            let save_path = str_arg(args, "save_path");
            let send_live = bool_arg(args, "send_live", true);
            let res = director_create_scene(session, scene, save_path, send_live)?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_patch_scene" => {
            require_write(cfg)?;
            let patch = args
                .get("patch")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `patch` (object).".to_string())?;
            let res = director_patch_scene(session, patch)?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_capture_frame" => {
            let use_movie_cam = bool_arg(args, "use_movie_cam", true);
            let video_fmt = str_arg(args, "video_format");
            let times: Vec<f32> = match args.get("times").and_then(|v| v.as_array()) {
                Some(arr) => arr.iter().filter_map(|v| v.as_f64()).map(|n| n as f32).collect(),
                None => vec![args.get("time").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(0.0)],
            };
            if times.is_empty() || times.len() > 12 {
                return Err("Informe `time` ou de 1 a 12 instantes em `times`.".into());
            }
            if times.len() == 1 {
                let (png_bytes, meta) = director_capture_frame(times[0], use_movie_cam, video_fmt)?;
                return Ok(tool_ok_image_and_json(&png_bytes, &meta));
            }
            // Several instants: one text block listing them, then one image per instant in order.
            let mut content = Vec::new();
            let mut metas = Vec::new();
            for t in &times {
                let (png_bytes, meta) = director_capture_frame(*t, use_movie_cam, video_fmt)?;
                metas.push(meta);
                content.push(json!({ "type": "image", "mimeType": "image/png", "data": crate::protocol::encode_base64(&png_bytes) }));
            }
            let mut all = vec![json!({ "type": "text", "text": serde_json::to_string_pretty(&json!({ "frames": metas, "note": "Imagens na mesma ordem de `frames`." })).unwrap_or_default() })];
            all.extend(content);
            Ok(json!({ "content": all, "isError": false }))
        }
        "gta_director_check_framing" => {
            let times: Vec<f32> = match args.get("times").and_then(|v| v.as_array()) {
                Some(arr) => arr.iter().filter_map(|v| v.as_f64()).map(|n| n as f32).collect(),
                None => vec![args.get("time").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(0.0)],
            };
            let res = director_check_framing(&times, str_arg(args, "video_format"))?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_record_take" => {
            require_write(cfg)?;
            let output_path = req_str(args, "output_path")?;
            let duration_override = args
                .get("duration_override")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32);
            let video_fmt = str_arg(args, "video_format");
            let resolution = str_arg(args, "resolution");
            let mode = str_arg(args, "mode");
            let fps = args.get("fps").and_then(|v| v.as_u64()).map(|n| n.min(240) as u32);
            let res = director_record_take(output_path, duration_override, video_fmt, resolution, mode, fps)?;
            Ok(tool_ok_json(&res))
        }
        "gta_director_assemble_episode" => {
            require_write(cfg)?;
            let takes: Vec<String> = args
                .get("takes")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .ok_or_else(|| "Parâmetro obrigatório ausente: `takes` (array de caminhos).".to_string())?;
            let output_path = req_str(args, "output_path")?;
            let audio_path = str_arg(args, "audio_path");
            let res = director_assemble_episode(&takes, output_path, audio_path)?;
            Ok(tool_ok_json(&res))
        }

        // ==================== 16. ENCICLOPÉDIA TOTAL DE OBJETOS ====================
        "gta_objects_semantic_search" => {
            let res = objects_semantic_search(
                session,
                str_arg(args, "query"),
                str_arg(args, "semantic_category"),
                str_arg(args, "region"),
                bool_arg(args, "only_placed", false),
                bool_arg(args, "only_dynamic", false),
                bool_arg(args, "exclude_lod", true),
                usize_arg(args, "min_instances", 0),
                bool_arg(args, "include_bounds", false),
                usize_arg(args, "limit", 40),
            );
            Ok(tool_ok_json(&res))
        }
        "gta_object_dossier" => {
            let ident = req_str(args, "identifier")?;
            let res = object_dossier(
                session,
                ident,
                bool_arg(args, "include_placements", true),
                usize_arg(args, "max_placements", 25),
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_object_find_placements" => {
            let ident = req_str(args, "identifier")?;
            let res = object_find_placements(
                session,
                ident,
                str_arg(args, "region_filter"),
                usize_arg(args, "limit", 100),
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_query_radius" => {
            let x = args.get("x").and_then(|v| v.as_f64()).map(|n| n as f32);
            let y = args.get("y").and_then(|v| v.as_f64()).map(|n| n as f32);
            let radius = args.get("radius").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(60.0);
            let res = world_query_radius(
                session,
                x,
                y,
                str_arg(args, "landmark"),
                radius,
                str_arg(args, "region_hint"),
                str_arg(args, "semantic_category"),
                bool_arg(args, "exclude_lod", true),
                usize_arg(args, "limit", 100),
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_objects_encyclopedia_stats" => Ok(tool_ok_json(&objects_encyclopedia_stats(session))),

        // ==================== 17. RIGGING, ESQUELETOS & MODELAGEM 3D ====================
        "gta_rig_inspect" => {
            let src = req_str(args, "dff_source")?;
            let kind = str_arg(args, "target_kind").unwrap_or("auto");
            let res = rig_inspect_skeleton(session, src, kind)?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_validate" => {
            let src = req_str(args, "dff_source")?;
            let kind = str_arg(args, "target_kind").unwrap_or("auto");
            let res = rig_validate_game_ready(session, src, kind)?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_edit_skeleton" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let patches: Vec<SkeletonBonePatch> = args
                .get("patches")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`patches` inválido: {e}"))?
                .unwrap_or_default();
            let add_frames: Vec<AddDummyFrameSpec> = args
                .get("add_frames")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`add_frames` inválido: {e}"))?
                .unwrap_or_default();
            let sync_skin = bool_arg(args, "sync_skin_bind_pose", true);
            let deform_mesh = bool_arg(args, "deform_mesh", true);
            let regen_col = bool_arg(args, "regenerate_embedded_col", false);
            let out_p = str_arg(args, "output_path").map(Path::new);
            let target = save_target_from_args(session, args)?;
            let res = rig_edit_skeleton(
                session,
                src,
                &patches,
                &add_frames,
                sync_skin,
                deform_mesh,
                regen_col,
                out_p,
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_edit_weights" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let geom_idx = usize_arg(args, "geometry_index", 0);
            let ops: Vec<SkinWeightOp> = serde_json::from_value(
                args.get("ops")
                    .cloned()
                    .ok_or_else(|| "Parâmetro obrigatório ausente: `ops`.".to_string())?,
            )
            .map_err(|e| format!("`ops` inválido: {e}"))?;
            let out_p = str_arg(args, "output_path").map(Path::new);
            let target = save_target_from_args(session, args)?;
            let res = rig_edit_skin_weights(session, src, geom_idx, &ops, out_p, &target)?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_sculpt_mesh" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let geom_idx = usize_arg(args, "geometry_index", 0);
            let ops: Vec<MeshSculptOp> = serde_json::from_value(
                args.get("ops")
                    .cloned()
                    .ok_or_else(|| "Parâmetro obrigatório ausente: `ops`.".to_string())?,
            )
            .map_err(|e| format!("`ops` inválido: {e}"))?;
            let recompute_normals = bool_arg(args, "recompute_normals", true);
            let regen_emb_col = bool_arg(args, "regenerate_embedded_col", false);
            let save_col = bool_arg(args, "also_save_standalone_col", false);
            let out_p = str_arg(args, "output_path").map(Path::new);
            let target = save_target_from_args(session, args)?;
            let res = rig_sculpt_mesh(
                session,
                src,
                geom_idx,
                &ops,
                recompute_normals,
                regen_emb_col,
                save_col,
                out_p,
                &target,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_import_obj_to_dff" => {
            require_write(cfg)?;
            let obj_path = Path::new(req_str(args, "obj_path")?);
            let model_name = req_str(args, "model_name")?.to_string();
            let target_kind = str_arg(args, "target_kind").unwrap_or("object").to_string();
            let input_up_axis = str_arg(args, "input_up_axis").unwrap_or("z").to_string();
            let scale: [f32; 3] = args
                .get("scale")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    [
                        arr.first().and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                        arr.get(1).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                        arr.get(2).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                    ]
                })
                .unwrap_or([1.0, 1.0, 1.0]);
            let opts = ObjToDffOptions {
                model_name,
                target_kind: target_kind.clone(),
                input_up_axis,
                scale,
                default_texture: str_arg(args, "default_texture").map(|s| s.to_string()),
                mtl_text: None,
                fit_to_donor_skeleton: bool_arg(args, "fit_to_donor_skeleton", true),
                center_base_at_origin: bool_arg(args, "center_base_at_origin", false),
                day_prelight: [215, 215, 215, 255],
                night_prelight_scale: 0.45,
                auto_rig_sharpness: args
                    .get("auto_rig_sharpness")
                    .and_then(|v| v.as_f64())
                    .map(|n| n as f32)
                    .unwrap_or(5.5),
                embed_col3: bool_arg(
                    args,
                    "embed_col3",
                    target_kind.eq_ignore_ascii_case("vehicle"),
                ),
            };
            let donor = str_arg(args, "donor_ped_dff");
            let gen_col = bool_arg(args, "generate_standalone_col", false);
            let out_p = str_arg(args, "output_path").map(Path::new);
            let target = save_target_from_args(session, args)?;
            let res = rig_import_obj_to_dff(session, obj_path, opts, donor, gen_col, out_p, &target)?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_embed_col" => {
            require_write(cfg)?;
            let src = req_str(args, "dff_source")?;
            let col_p = str_arg(args, "col_file_path").map(Path::new);
            let mname = str_arg(args, "model_name_override");
            let surf = args
                .get("surface_material")
                .and_then(|v| v.as_u64())
                .map(|n| n.min(255) as u8)
                .unwrap_or(0);
            let save_col = bool_arg(args, "also_save_standalone_col", false);
            let out_p = str_arg(args, "output_path").map(Path::new);
            let target = save_target_from_args(session, args)?;
            let res = rig_embed_collision(session, src, col_p, mname, surf, save_col, out_p, &target)?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_inspect_external_character" => {
            let src = req_str(args, "source")?;
            let res = rig_inspect_external_character(session, src)?;
            Ok(tool_ok_json(&res))
        }
        "gta_rig_convert_character_skeleton" | "gta_rig_overlay_skin" => {
            require_write(cfg)?;
            let is_overlay = name == "gta_rig_overlay_skin";
            let model_name = req_str(args, "model_name")?.to_string();
            let vec3_arg = |k: &str, def: [f32; 3]| -> [f32; 3] {
                args.get(k)
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        [
                            arr.first().and_then(|x| x.as_f64()).unwrap_or(def[0] as f64) as f32,
                            arr.get(1).and_then(|x| x.as_f64()).unwrap_or(def[1] as f64) as f32,
                            arr.get(2).and_then(|x| x.as_f64()).unwrap_or(def[2] as f64) as f32,
                        ]
                    })
                    .unwrap_or(def)
            };
            let bone_mapping_overrides: std::collections::HashMap<String, i32> = args
                .get("bone_mapping_overrides")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("`bone_mapping_overrides` inválido: {e}"))?
                .unwrap_or_default();
            let opts = CharacterConvertOptions {
                model_name,
                input_up_axis: str_arg(args, "input_up_axis").unwrap_or("auto").to_string(),
                transfer_mode: str_arg(args, "transfer_mode").unwrap_or("auto").to_string(),
                bone_mapping_overrides,
                fit_to_base_skeleton: bool_arg(args, "fit_to_base_skeleton", true),
                scale: vec3_arg("scale", [1.0, 1.0, 1.0]),
                offset: vec3_arg("offset", [0.0, 0.0, 0.0]),
                rotate_deg: vec3_arg("rotate_deg", [0.0, 0.0, 0.0]),
                arm_pose_correction_deg: args
                    .get("arm_pose_correction_deg")
                    .and_then(|v| v.as_f64())
                    .map(|n| n as f32)
                    .unwrap_or(0.0),
                default_texture: str_arg(args, "default_texture").map(|s| s.to_string()),
                smooth_iterations: usize_arg(args, "smooth_iterations", 1),
                replace_mesh: bool_arg(args, "replace_mesh", true),
            };
            let gen_txd = bool_arg(args, "generate_txd", true);
            let max_txd_res = usize_arg(args, "max_txd_resolution", 512) as u32;
            let out_p = str_arg(args, "output_path").map(Path::new);
            let target = save_target_from_args(session, args)?;

            let res = if is_overlay {
                let base = req_str(args, "base_ped_dff")?;
                let skin = req_str(args, "skin_source")?;
                rig_overlay_skin_on_base(
                    session,
                    base,
                    skin,
                    &opts,
                    gen_txd,
                    max_txd_res,
                    out_p,
                    &target,
                )?
            } else {
                let src = req_str(args, "source")?;
                let donor = str_arg(args, "donor_ped_dff");
                rig_convert_character_skeleton(
                    session,
                    src,
                    donor,
                    &opts,
                    gen_txd,
                    max_txd_res,
                    out_p,
                    &target,
                )?
            };
            Ok(tool_ok_json(&res))
        }

        // =====================================================================
        // 18. ATLAS MUNDIAL, GEOGRAFIA, PRÉDIOS, CHÃO 3D & POSICIONAMENTO
        // =====================================================================
        "gta_world_overview" => {
            let res = world_overview(session)?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_resolve_location" => {
            let query = str_arg(args, "query");
            let x = args.get("x").and_then(|v| v.as_f64()).map(|n| n as f32);
            let y = args.get("y").and_then(|v| v.as_f64()).map(|n| n as f32);
            let limit = usize_arg(args, "limit", 15);
            let res = world_resolve_location(session, query, x, y, limit)?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_probe_ground" => {
            let x = args.get("x").and_then(|v| v.as_f64()).map(|n| n as f32);
            let y = args.get("y").and_then(|v| v.as_f64()).map(|n| n as f32);
            let points_vec: Option<Vec<[f32; 2]>> = args
                .get("points")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let pair = item.as_array()?;
                            Some([pair.first()?.as_f64()? as f32, pair.get(1)?.as_f64()? as f32])
                        })
                        .collect()
                });
            let prefer_surface = str_arg(args, "prefer_surface");
            let model_name = str_arg(args, "model_name");
            let interior = args.get("interior").and_then(|v| v.as_i64()).map(|n| n as i32);
            let res = world_probe_ground(
                session,
                x,
                y,
                points_vec.as_deref(),
                prefer_surface,
                model_name,
                interior,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_roads_near" => {
            let radius = args.get("radius").and_then(|v| v.as_f64()).map(|n| n as f32).unwrap_or(80.0);
            let mode = str_arg(args, "mode");
            let (x, y) = match (
                args.get("x").and_then(|v| v.as_f64()),
                args.get("y").and_then(|v| v.as_f64()),
                str_arg(args, "location"),
            ) {
                (Some(x), Some(y), _) => (x as f32, y as f32),
                (_, _, Some(loc)) => {
                    let (x, y, _) = resolve_route_point(session, &RoutePoint::Place(loc.to_string()))?;
                    (x, y)
                }
                _ => return Err("Informe `x` e `y` (coordenadas do GTA) ou `location`.".to_string()),
            };
            let res = world_roads_near(session, x, y, radius, mode)?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_route" => {
            let from = parse_route_point(args.get("from").unwrap_or(&Value::Null))
                .map_err(|e| format!("`from`: {e}"))?;
            let to = parse_route_point(args.get("to").unwrap_or(&Value::Null))
                .map_err(|e| format!("`to`: {e}"))?;
            let keyframes = match args.get("director_keyframes") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => None,
                Some(Value::Bool(true)) => Some(KeyframeOptions { speed_mps: None, start_time: 0.0, id_prefix: "rota".into() }),
                Some(Value::Object(o)) => Some(KeyframeOptions {
                    speed_mps: o.get("speed_mps").and_then(|v| v.as_f64()).map(|n| n as f32),
                    start_time: o.get("start_time").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    id_prefix: o.get("id_prefix").and_then(|v| v.as_str()).unwrap_or("rota").to_string(),
                }),
                Some(other) => return Err(format!("`director_keyframes` deve ser um objeto ou booleano, recebido {other}")),
            };
            let opts = RouteOptions {
                mode: str_arg(args, "mode"),
                lane: str_arg(args, "lane"),
                allow_emergency_only: bool_arg(args, "allow_emergency_only", true),
                avoid_highways: bool_arg(args, "avoid_highways", false),
                allow_wrong_way: bool_arg(args, "allow_wrong_way", false),
                include_offroad_legs: bool_arg(args, "include_offroad_legs", true),
                max_step_m: args.get("max_step_m").and_then(|v| v.as_f64()).unwrap_or(20.0) as f32,
                max_snap_m: args.get("max_snap_m").and_then(|v| v.as_f64()).unwrap_or(300.0) as f32,
                keyframes,
            };
            let res = world_route(session, &from, &to, &opts)?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_inspect_area" => {
            let x = args.get("x").and_then(|v| v.as_f64()).map(|n| n as f32);
            let y = args.get("y").and_then(|v| v.as_f64()).map(|n| n as f32);
            let location = str_arg(args, "location");
            let radius = args
                .get("radius")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32)
                .unwrap_or(80.0);
            let category = str_arg(args, "category");
            let include_lod = bool_arg(args, "include_lod", false);
            let limit = usize_arg(args, "limit", 80);
            let res = world_inspect_area(
                session,
                x,
                y,
                location,
                radius,
                category,
                include_lod,
                limit,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_find_structures" => {
            let query = str_arg(args, "query");
            let category = str_arg(args, "category");
            let city_or_zone = str_arg(args, "city_or_zone");
            let region = str_arg(args, "region");
            let min_height_m = args
                .get("min_height_m")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32);
            let limit = usize_arg(args, "limit", 50);
            let res = world_find_structures(
                session,
                query,
                category,
                city_or_zone,
                region,
                min_height_m,
                limit,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_find_clear_spots" => {
            let x = args.get("x").and_then(|v| v.as_f64()).map(|n| n as f32);
            let y = args.get("y").and_then(|v| v.as_f64()).map(|n| n as f32);
            let location = str_arg(args, "location");
            let radius = args
                .get("radius")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32)
                .unwrap_or(35.0);
            let count = usize_arg(args, "count", 6);
            let min_spacing_m = args
                .get("min_spacing_m")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32)
                .unwrap_or(3.0);
            let surface_preference = str_arg(args, "surface_preference");
            let avoid_water = bool_arg(args, "avoid_water", true);
            let max_slope_deg = args
                .get("max_slope_deg")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32)
                .unwrap_or(28.0);
            let res = world_find_clear_spots(
                session,
                x,
                y,
                location,
                radius,
                count,
                min_spacing_m,
                surface_preference,
                avoid_water,
                max_slope_deg,
            )?;
            Ok(tool_ok_json(&res))
        }
        "gta_world_list_interiors" => {
            let query = str_arg(args, "query");
            let category = str_arg(args, "category");
            let city_or_zone = str_arg(args, "city_or_zone");
            let include_garages = bool_arg(args, "include_garages", true);
            let limit = usize_arg(args, "limit", 80);
            let res = world_list_interiors(
                session,
                query,
                category,
                city_or_zone,
                include_garages,
                limit,
            )?;
            Ok(tool_ok_json(&res))
        }

        // =====================================================================
        // 19. ÁUDIO DO JOGO (SFX / STREAMS / RÁDIOS) & SOUND DESIGN NO MODO DIRETOR
        // =====================================================================
        "gta_audio_search" => {
            let query = req_str(args, "query")?;
            let scope = str_arg(args, "scope");
            let limit = usize_arg(args, "limit", 30);
            let res = audio_search(session, query, scope, limit)?;
            Ok(tool_ok_json(&res))
        }
        "gta_audio_inspect_bank" => {
            let archive = req_str(args, "archive")?;
            let bank = args.get("bank").and_then(|v| v.as_u64()).map(|n| n as u32);
            let limit = usize_arg(args, "limit", 120);
            let res = audio_inspect_bank(session, archive, bank, limit)?;
            Ok(tool_ok_json(&res))
        }
        "gta_audio_list_streams" => {
            let stream = str_arg(args, "stream");
            let query = str_arg(args, "query");
            let limit = usize_arg(args, "limit", 100);
            let res = audio_list_streams(session, stream, query, limit)?;
            Ok(tool_ok_json(&res))
        }
        "gta_audio_extract" => {
            require_write(cfg)?;
            let kind = req_str(args, "kind")?;
            let archive = req_str(args, "archive")?;
            let bank_or_track = args
                .get("bank_or_track")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Parâmetro obrigatório ausente: `bank_or_track` (integer >= 1).".to_string())?
                as u32;
            let sound = args.get("sound").and_then(|v| v.as_u64()).map(|n| n as u32);
            let output_path = req_str(args, "output_path")?;
            let res = audio_extract(session, kind, archive, bank_or_track, sound, output_path)?;
            Ok(tool_ok_json(&res))
        }
        "gta_audio_suggest_for_scene" => {
            let scene = args.get("scene");
            let location = str_arg(args, "location");
            let str_vec = |k: &str| -> Vec<String> {
                args.get(k)
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let vehicles = str_vec("vehicles");
            let weapons = str_vec("weapons");
            let effects = str_vec("effects");
            let weather = str_arg(args, "weather");
            let surface_group = str_arg(args, "surface_group");
            let mood = str_arg(args, "mood");
            let duration_secs = args
                .get("duration_secs")
                .and_then(|v| v.as_f64())
                .map(|n| n as f32)
                .unwrap_or(30.0);
            let res = audio_suggest_for_scene(
                scene,
                location,
                &vehicles,
                &weapons,
                &effects,
                weather,
                surface_group,
                mood,
                duration_secs,
            );
            Ok(tool_ok_json(&res))
        }
        "gta_director_mix_audio" => {
            require_write(cfg)?;
            let video_path = req_str(args, "video_path")?;
            let output_path = req_str(args, "output_path")?;
            let keep_existing_audio = bool_arg(args, "keep_existing_audio", false);
            let raw_tracks = args
                .get("tracks")
                .cloned()
                .ok_or_else(|| "Parâmetro obrigatório ausente: `tracks` (array).".to_string())?;
            let tracks: Vec<DirectorAudioTrackSpec> = serde_json::from_value(raw_tracks)
                .map_err(|e| format!("`tracks` inválido: {e}"))?;
            let res = director_mix_audio(
                session,
                video_path,
                output_path,
                &tracks,
                keep_existing_audio,
            )?;
            Ok(tool_ok_json(&res))
        }

        other => Err(format!("Ferramenta MCP desconhecida: '{other}'.")),
    }
}

pub fn read_resource(session: &EngineSession, uri: &str) -> Result<Value, String> {
    let text = match uri {
        "gta://workspace/summary" => serde_json::to_string_pretty(&session.status()),
        "gta://docs/regions" => serde_json::to_string_pretty(&session.catalog.regions),
        "gta://docs/ped-voices" => serde_json::to_string_pretty(&ped_voice_catalog()),
        "gta://modloader/state" => {
            let root = session.require_gta_root()?;
            serde_json::to_string_pretty(&inspect_modloader_overview(root))
        }
        "gta://history/recent" => {
            serde_json::to_string_pretty(&list_history(session.gta_root.as_deref(), 50))
        }
        "gta://gxt/missions" => {
            serde_json::to_string_pretty(&gxt_list_missions(None, None))
        }
        "gta://savegames" => {
            let listing = savegame_list(None)?;
            serde_json::to_string_pretty(&json!({
                "listing": listing,
                "safehouses": SAFEHOUSES
            }))
        }
        "gta://director/locations" => serde_json::to_string_pretty(&DIRECTOR_LOCATIONS),
        "gta://director/animations" => serde_json::to_string_pretty(&json!({
            "video_formats": DIRECTOR_VIDEO_FORMATS,
            "duration_limits_secs": {
                "min": DIRECTOR_MIN_DURATION_SECS,
                "max": DIRECTOR_MAX_DURATION_SECS,
                "presets": DIRECTOR_DURATION_PRESETS_SECS
            },
            "animation_intents": DIRECTOR_ANIM_INTENTS,
            "attach_bones": DIRECTOR_ATTACH_BONES,
            "effects": director_effects(),
            "easings": DIRECTOR_EASINGS
        })),
        "gta://director/cj-wardrobe" => serde_json::to_string_pretty(&director_cj_wardrobe_doc(session)),
        "gta://docs/txd-conventions" => serde_json::to_string_pretty(&txd_conventions_doc()),
        "gta://docs/effects" => serde_json::to_string_pretty(&json!({ "markdown": FX_DOC })),
        "gta://docs/backups" => serde_json::to_string_pretty(&json!({ "markdown": BACKUPS_DOC })),
        "gta://docs/artcraft-photocraft" => serde_json::to_string_pretty(&artcraft_photocraft_doc()),
        "gta://docs/dff-materials" => serde_json::to_string_pretty(&dff_materials_doc()),
        "gta://objects/taxonomy" => serde_json::to_string_pretty(&objects_taxonomy_doc()),
        "gta://docs/rigging-modeling" => serde_json::to_string_pretty(&rig_modeling_knowledge_doc()),
        "gta://docs/world-atlas" => Ok(world_atlas_guide_doc()),
        "gta://world/landmarks" => serde_json::to_string_pretty(&json!({
            "count": WORLD_LANDMARKS.len(),
            "landmarks": WORLD_LANDMARKS
        })),
        "gta://docs/audio-sound-design" => Ok(audio_sound_design_guide_doc()),
        "gta://audio/director-cues" => serde_json::to_string_pretty(&json!({
            "count": DIRECTOR_SOUND_CUES.len(),
            "cues": DIRECTOR_SOUND_CUES
        })),
        _ => return Err(format!("Resource desconhecido: '{uri}'.")),
    }
    .map_err(|e| format!("Falha ao serializar resource: {e}"))?;

    let mime_type = if uri == "gta://docs/world-atlas" || uri == "gta://docs/audio-sound-design" {
        "text/markdown"
    } else {
        "application/json"
    };

    Ok(json!({
        "contents": [
            {
                "uri": uri,
                "mimeType": mime_type,
                "text": text
            }
        ]
    }))
}

pub fn get_prompt(name: &str, args: &Value) -> Result<Value, String> {
    let text = match name {
        "create_mod_package" => {
            let mod_name = str_arg(args, "mod_name").unwrap_or("meu-mod-ia");
            let goal = str_arg(args, "goal").unwrap_or("personalização completa do GTA SA");
            format!(
                "Você vai criar um pacote de mod isolado para GTA San Andreas na pasta `modloader/{mod_name}/`.\n\
                 Objetivo: {goal}\n\n\
                 Siga estes passos:\n\
                 1. Verifique `gta_workspace_status` (e abra a pasta do GTA com `gta_workspace_open` se necessário).\n\
                 2. Crie a pasta dedicada com `gta_modloader_manage_folder(action='create', folder_name='{mod_name}')`.\n\
                 3. Inspecione os arquivos originais antes de modificar (`gta_handling_query`, `gta_txd_inspect`, `gta_map_load_ipl`, `gta_gxt_search`, etc.).\n\
                 4. Aplique todas as alterações passando `save_mode: 'modloader'` e `mod_folder: '{mod_name}'`.\n\
                 5. Ao final, rode `gta_modloader_overview` para confirmar que não há conflitos com outros mods e liste todos os arquivos criados."
            )
        }
        "tune_vehicle" => {
            let veh = str_arg(args, "vehicle").unwrap_or("infernus");
            let style = str_arg(args, "style").unwrap_or("supercarro balanceado");
            format!(
                "Ajuste o veículo `{veh}` para o estilo `{style}`:\n\
                 1. Consulte os valores atuais com `gta_handling_query`, `gta_vehicles_ide_query` e `gta_carcols_query`.\n\
                 2. Aplique patches coerentes com `gta_handling_patch`, `gta_vehicles_ide_patch` e `gta_carcols_patch` salvando no ModLoader.\n\
                 3. Resuma o antes e depois de cada parâmetro alterado."
            )
        }
        "build_map_scene" => {
            let region = str_arg(args, "region").unwrap_or("LAe");
            let desc = str_arg(args, "description").unwrap_or("nova cena no mapa");
            format!(
                "Construa uma alteração de mapa na região `{region}` ({desc}):\n\
                 1. Leia `gta://docs/world-atlas` e reconheça o local com `gta_world_resolve_location` e `gta_world_inspect_area` (para ver TODOS os prédios, ruas, árvores, bounding boxes reais e `ipl_key` + `instance_index`).\n\
                 2. Busque os modelos desejados com `gta_objects_semantic_search` ou `gta_catalog_search` e meça suas dimensões com `gta_object_dossier` / `gta_model_measure_bounds`.\n\
                 3. Descubra pontos planos/livres com `gta_world_find_clear_spots` e obtenha a altura EXATA do chão com `gta_world_probe_ground(points=[...], model_name=...)` usando `placement_ready.model_grounded.grounded_pos` para nenhum objeto flutuar nem afundar no terreno!\n\
                 4. Aplique as instâncias com `gta_map_mutate_ipl` salvando em `save_mode: 'modloader'`."
            )
        }
        "translate_gxt_table" => {
            let table = str_arg(args, "table").unwrap_or("MAIN");
            let lang = str_arg(args, "target_language").unwrap_or("Português do Brasil");
            format!(
                "Traduza entradas da tabela GXT `{table}` para `{lang}`:\n\
                 1. Leia as entradas com `gta_gxt_search(table='{table}')`.\n\
                 2. Preserve RIGOROSAMENTE todos os códigos de controle do GTA (`~r~`, `~g~`, `~b~`, `~w~`, `~y~`, `~n~`, `~k~~...~`, `~1~`).\n\
                 3. Salve as traduções com `gta_gxt_patch_entries` em `save_mode: 'modloader'`."
            )
        }
        "audit_and_fix_mods" => {
            "Execute uma auditoria completa na instalação atual do GTA San Andreas:\n\
             1. Rode `gta_modloader_overview` para listar pastas, prioridades e conflitos de arquivos.\n\
             2. Rode `gta_integrity_compare(category='all')` e `gta_img_inspect_integrity(img_path='gta3.img')`.\n\
             3. Apresente um diagnóstico claro separando arquivos intactos, modificados, overrides do ModLoader e conflitos, propondo correções seguras."
                .to_string()
        }
        "customize_and_send_car_to_save" => {
            let veh = str_arg(args, "vehicle").unwrap_or("elegy");
            let save = str_arg(args, "save").unwrap_or("1");
            let garage = str_arg(args, "garage").unwrap_or("Johnson House");
            format!(
                "Personalize o veículo `{veh}` e salve-o na garagem `{garage}` do save `{save}`:\n\
                 1. Consulte o Model ID e peças compatíveis usando `gta_vehicles_ide_query` e `gta_carcols_query`.\n\
                 2. Liste os saves disponíveis com `gta_savegame_list` e verifique as vagas ocupadas com `gta_savegame_load(save='{save}')`.\n\
                 3. Insira o veículo tunado com `gta_savegame_put_garage_car` (com `auto_backup: true`, cores, `mod_names`, nitro e proteções desejadas)."
            )
        }
        "direct_gta_episode" => {
            let premise = str_arg(args, "premise").unwrap_or("Cena cinematográfica na Grove Street com CJ e Big Smoke");
            let output_dir = str_arg(args, "output_dir").unwrap_or("C:/Videos/gta_studio_ep1");
            format!(
                "Você é o Diretor de Cinema Autônomo do GTA Studio. Produza o episódio completo:\n\
                 Premissa: {premise}\n\
                 Pasta de saída: {output_dir}\n\n\
                 Siga rigorosamente este fluxo cinematográfico:\n\
                 1. **Conexão & Workspace**: Chame `gta_workspace_status` (garanta que a pasta do GTA está aberta) e `gta_director_status` (verifique se o GTA Studio está aberto no Live Bridge).\n\
                 2. **Pesquisa de Elenco, Guarda-Roupa do CJ, Cenários, ModLoader & Animações**: Use `gta_director_search_assets` (locations, peds, vehicles, weapons, props, animations, bones, modloader, cj_wardrobe), `gta_director_cj_wardrobe` (se a cena usar o CJ — `modelName: 'cj'` — você pode escolher qualquer roupa/cabelo/boné/óculos/terno/uniforme oficial via `cjOutfit` ou `cjOutfitPreset` e trocar ao vivo!), `gta_director_list_modloader_assets` (para descobrir mods instalados no ModLoader e usar `assetSource: 'modloader'` + `modFolder`) e `gta_director_peek_ifp` para escolher animações exatas e acessórios nos 17 bones (ex.: boneId 24=R Hand, 5=Head, 3=Spine1).\n\
                 3. **Atlas Mundial & Sonda Espacial 3D Real**: Use `gta_world_resolve_location(query=...)` e `gta_world_inspect_area(location=..., radius=80)` para conhecer os prédios, ruas, portas `ENEX` e obstáculos ao redor; use `gta_world_find_clear_spots` para achar posições livres de prédios/água e `gta_world_probe_ground(points=[...])` (raycast real `.col` + `water.dat`) para obter `placement_ready.ped_pos`, `vehicle_pos` e `object_base_pos` com precisão de 1 cm! Confira `ground_source`: se vier 'none', o z é desconhecido — escolha outro ponto em vez de chutar.\n\
                 3a. **Rotas do jogo**: Para saber por onde se chega a um lugar, use `gta_world_roads_near(location=...)` (vias, faixas, mão única, fins de via e cruzamentos da rede de rotas do próprio GTA). Para qualquer veículo ou ped que se desloca, use `gta_world_route(from, to, director_keyframes={{speed_mps}})` e cole `director_keyframes.keyframes` no ator: a rota segue as ruas reais, na faixa da direita, com `rotZ` e altura do chão já calculados. Leia `warnings` (trechos fora da via, vias sem trânsito comum).\n\
                 3b. **Convenções de coordenadas (leia antes de escrever a cena)**: {conventions}\n\
                 4. **Formato do Vídeo, Duração & Roteiro em Cenas (Takes)**: Defina explicitamente `videoFormat` (`'horizontal'` 16:9 para YouTube/Cinema OU `'vertical'` 9:16 para Shorts/Reels/TikTok — que ativa a grade visual 9:16 na tela e recorte central automático!) e `duration` (de 3s até 600s = 10 minutos; ex.: 15s, 30s, 60s, 180s). No formato vertical 9:16, mantenha os personagens próximos do centro ou use cortes em close-up. Inclua enquadramentos variados, clima (`timeHours`, `weatherId`), keyframes de câmera/atores e legendas sincronizadas.\n\
                 5. **Montagem & Inspeção Visual Multimodal**: Para cada take:\n\
                    - Chame `gta_director_create_scene(scene, save_path='{output_dir}/cena_N.gtascene.json', send_live=true)`. Se a chamada for recusada, corrija cada erro pelo caminho JSON indicado; depois leia `validation.warnings` (campos ignorados, nomes errados, câmera no espaço errado) antes de capturar.\n\
                    - Chame `gta_director_capture_frame(time=1.0)` e `gta_director_capture_frame(time=meio)` para VER a imagem renderizada! Se houver enquadramento ruim, ator virado ou atravessando objeto, corrija ao vivo com `gta_director_patch_scene` e capture novamente.\n\
                    - Quando a imagem estiver impecável, grave em MP4 (padrão) com `gta_director_record_take(output_path='{output_dir}/take_N.mp4')`.\n\
                 6. **Sound Design Cinematográfico com Áudios Reais do GTA SA**: Leia `gta://docs/audio-sound-design`, chame `gta_audio_suggest_for_scene(scene=...)` e `gta_audio_search` (sirenes, motores por veículo, tiros/explosões, passos por superfície, chuva, fogo, praia/boate/cassino e rádios) e mixe as trilhas sincronizadas direto no vídeo com `gta_director_mix_audio(video_path=..., output_path='{output_dir}/episodio_com_som.mp4', tracks=[...])`.\n\
                 7. **Montagem Final**: Se tiver múltiplos takes, chame `gta_director_assemble_episode(takes=[...], output_path='{output_dir}/episodio_final.mp4')` para unir tudo no vídeo final.",
                conventions = DIRECTOR_SCENE_CONVENTIONS
            )
        }
        "create_texture_pack_mod" => {
            let mod_name = str_arg(args, "mod_name").unwrap_or("meu-mod-texturas");
            let theme = str_arg(args, "theme").unwrap_or("retexturização personalizada em HD");
            format!(
                "Você vai criar um mod completo de texturas (.txd) para GTA San Andreas na pasta `modloader/{mod_name}/`.\n\
                 Tema / Objetivo: {theme}\n\n\
                 Siga rigorosamente este fluxo profissional:\n\
                 1. Leia o guia `gta://docs/txd-conventions` para garantir potência de 2, DXT1/DXT5 e mipmaps corretos.\n\
                 2. Crie a pasta isolada com `gta_modloader_manage_folder(action='create', folder_name='{mod_name}')`.\n\
                 3. Localize modelos/TXDs com `gta_catalog_search` e cheque herança `txdp` com `gta_catalog_txd_relations`.\n\
                 4. Inspecione visualmente todas as texturas de cada TXD de uma vez usando `gta_txd_contact_sheet` (multimodal!).\n\
                 5. Aplique as modificações salvando em `save_mode: 'modloader', mod_folder: '{mod_name}'`:\n\
                    - Edição Photoshop-grade completa via ArtCraft / PhotoCraft MCP (curvas, níveis, estilos de camada, filtros, pincéis, tipografia): `gta_txd_artcraft_edit` ou `gta_txd_artcraft_batch` (descubra comandos com `gta_txd_artcraft_commands`)\n\
                    - Recolorir / trocar cores seletivamente: `gta_txd_color_grade`\n\
                    - Camadas, faixas, decals, sujeira/ferrugem ou PNGs gerados por IA: `gta_txd_compose_layers`\n\
                    - Placas, letreiros de lojas e estampas: `gta_txd_draw_text_sign`\n\
                    - Transparência / chroma-key / alfa: `gta_txd_alpha_edit`\n\
                    - Retexturizar uma região inteira do mapa: `gta_txd_batch_retexture_region`\n\
                    - Material real da internet: `gta_texture_search_web(query em inglês)` mostra uma folha de contato numerada (texturas CC0 tileáveis do Poly Haven e fotos Creative Commons do Openverse); `gta_texture_fetch_web(source=result_id, crop, width, height, make_tileable, remove_color)` baixa e prepara o PNG. Use-o inteiro em `gta_txd_upsert_texture`, como camada `image` em `gta_txd_compose_layers`, ou no PhotoCraft (`gta_txd_artcraft_edit` com `{{ id: 'file.placeEmbedded', params: {{ path }} }}` + `edit.transform`, modos de mesclagem e máscaras). Registre no README do mod a fonte e a licença de cada imagem (está no `.license.json`); Openverse CC BY exige crédito ao autor.\n\
                 6. Revise visualmente o TXD salvo no ModLoader com `gta_txd_contact_sheet`.\n\
                 7. Finalize rodando `gta_mod_audit_assets(mod_folder='{mod_name}', auto_fix=true)` e entregue o relatório de VRAM e integridade!"
            )
        }
        "create_vehicle_livery_mod" => {
            let vehicle = str_arg(args, "vehicle").unwrap_or("elegy");
            let design = str_arg(args, "design").unwrap_or("envelopamento esportivo personalizado");
            let mod_name = str_arg(args, "mod_name").unwrap_or("livery-ia");
            format!(
                "Você vai criar uma livery/envelopamento completo para o veículo `{vehicle}` na pasta `modloader/{mod_name}/`.\n\
                 Design desejado: {design}\n\n\
                 Siga este fluxo profissional:\n\
                 1. Consulte `gta://docs/dff-materials` e `gta_dff_inspect(dff_source='{vehicle}.dff')` para ver as texturas e materiais do carro.\n\
                 2. Chame `gta_dff_render_uv_map(dff_source='{vehicle}.dff', overlay_txd=true)` para VER exatamente onde ficam capô, teto, portas e para-choques.\n\
                 3. Chame `gta_txd_contact_sheet(txd_source='{vehicle}.txd')` para ver todas as texturas atuais.\n\
                 4. Crie a pasta isolada com `gta_modloader_manage_folder(action='create', folder_name='{mod_name}')`.\n\
                 5. Componha a arte da livery com `gta_txd_compose_layers` + `gta_txd_draw_text_sign` + `gta_txd_color_grade` salvando em `save_mode: 'modloader', mod_folder: '{mod_name}'`.\n\
                 6. Se quiser adicionar reflexo/brilho metálico ou vincular nova textura, use `gta_dff_edit_materials`.\n\
                 7. Inspecione o carro pronto em 4 ângulos 3D usando `gta_dff_render_preview_3d(dff_source=..., txd_source=...)`.\n\
                 8. Finalize com `gta_mod_audit_assets(mod_folder='{mod_name}', auto_fix=true)`."
            )
        }
        "edit_texture_with_artcraft" => {
            let txd = str_arg(args, "txd_source").unwrap_or("elegy.txd");
            let goal = str_arg(args, "goal").unwrap_or("remasterização com curvas, contraste e acabamento profissional");
            let mod_name = str_arg(args, "mod_name").unwrap_or("artcraft-remaster");
            format!(
                "Você vai editar texturas de `{txd}` usando a integração nativa com o **ArtCraft / PhotoCraft MCP** e salvar o resultado no ModLoader (`modloader/{mod_name}/`).\n\
                 Objetivo visual: {goal}\n\n\
                 Siga este fluxo:\n\
                 1. Verifique o motor PhotoCraft MCP com `gta_txd_artcraft_status` e leia `gta://docs/artcraft-photocraft`.\n\
                 2. Inspecione visualmente as texturas atuais do TXD com `gta_txd_contact_sheet(txd_source='{txd}')`.\n\
                 3. Descubra os comandos exatos do PhotoCraft com `gta_txd_artcraft_commands(filter=...)` (ex.: `curves`, `levels`, `hue`, `blur`, `sharpen`, `style`, `type`, `layer`).\n\
                 4. Edite diretamente pelo PhotoCraft MCP:\n\
                    - Para 1 textura específica (com preview ANTES | DEPOIS e opção de salvar `.psd`/`.pcraft`): `gta_txd_artcraft_edit(txd_source='{txd}', texture_name=..., steps=[...], save_mode='modloader', mod_folder='{mod_name}')`.\n\
                    - Para várias ou todas as texturas do TXD em lote: `gta_txd_artcraft_batch(txd_source='{txd}', steps=[...], save_mode='modloader', mod_folder='{mod_name}')`.\n\
                    - Se precisar editar manualmente ou via servidor MCP externo do PhotoCraft: `gta_txd_artcraft_handoff(action='export', ...)` → edite → `gta_txd_artcraft_handoff(action='import', edited_file_path=...)` (aceita `.png`, `.psd`, `.pcraft`, `.webp`, `.tif`).\n\
                 5. Finalize auditando o mod com `gta_mod_audit_assets(mod_folder='{mod_name}', auto_fix=true)`."
            )
        }
        "rig_and_install_character_mod" => {
            let model = str_arg(args, "target_model").unwrap_or("smoke");
            let kind = str_arg(args, "kind").unwrap_or("ped");
            let mod_name = str_arg(args, "mod_name").unwrap_or("meu-mod-3d");
            format!(
                "Você vai criar, riggar/modelar e instalar o modelo `{model}` (tipo `{kind}`) no padrão RenderWare 3.6 (`0x1803FFFF`) em `modloader/{mod_name}/`:\n\n\
                 Siga rigorosamente este fluxo técnico:\n\
                 1. Leia o guia completo `gta://docs/rigging-modeling` para consultar os 32 bones oficiais do GTA SA, dummies de veículos e regras anti-crash.\n\
                 2. Crie a pasta isolada no ModLoader: `gta_modloader_manage_folder(action='create', folder_name='{mod_name}')`.\n\
                 3. Se estiver importando um personagem 3D externo (`.glb`, `.gltf`, `.obj` ou `.dff` — Mixamo, Blender Rigify, Unreal, Unity, VRM):\n\
                    - Inspecione o esqueleto original com `gta_rig_inspect_external_character(source=...)` para ver os ossos e o mapeamento automático para os 32 bones do GTA SA.\n\
                    - Converta o esqueleto e gere `.dff` + `.txd` automático com `gta_rig_convert_character_skeleton(source=..., model_name='{model}', donor_ped_dff='smoke.dff', transfer_mode='auto', arm_pose_correction_deg=42.0 (se T-Pose), generate_txd=true, save_mode='modloader', mod_folder='{mod_name}')`.\n\
                    - Ou, para objetos/veículos `.obj`: use `gta_rig_import_obj_to_dff(obj_path=..., model_name='{model}', target_kind='{kind}', input_up_axis='y'|'z', embed_col3=(kind=='vehicle'), generate_standalone_col=(kind=='object'), save_mode='modloader', mod_folder='{mod_name}')`.\n\
                 4. Se quiser SOBREPOR a skin de outro personagem (outro ped do GTA ou `.glb`/`.obj`/`.dff`) por cima dos ossos de um personagem original do jogo:\n\
                    - Chame `gta_rig_overlay_skin(base_ped_dff='{model}.dff', skin_source=..., model_name='{model}', replace_mesh=true (substituir pele) ou false (vestir armadura/roupa por cima), transfer_mode='auto', fit_to_base_skeleton=true, generate_txd=true, save_mode='modloader', mod_folder='{mod_name}')`.\n\
                 5. Se estiver modificando um modelo existente do jogo:\n\\
                    - Inspecione o esqueleto e pesos atuais com `gta_rig_inspect(dff_source='{model}.dff', target_kind='{kind}')`.\n\
                    - Ajuste ossos/frames/dummies com `gta_rig_edit_skeleton(sync_skin_bind_pose=true, deform_mesh=true)`.\n\
                    - Esculpa a malha ou proporções corporais por osso com `gta_rig_sculpt_mesh(ops=[...])`.\n\
                    - Refaça ou suavize pesos nas articulações com `gta_rig_edit_weights(ops=[{{ op: 'smooth_weights' }}, {{ op: 'normalize_all' }}])`.\n\
                 5. Para veículos/objetos, garanta a colisão COL3 com `gta_rig_embed_col(dff_source=..., also_save_standalone_col=(kind=='object'))`.\n\
                 6. Valide tudo com `gta_rig_validate(dff_source=..., target_kind='{kind}')` confirmando `game_ready: true` e `errors: []`, e revise o visual 3D com `gta_dff_render_preview_3d`!"
            )
        }
        "plan_world_placement_and_scene" => {
            let location = str_arg(args, "location").unwrap_or("Grove Street");
            let mode = str_arg(args, "mode").unwrap_or("director");
            let goal = str_arg(args, "goal").unwrap_or("posicionar cena ou estruturas com precisão no terreno");
            format!(
                "Você vai planejar e posicionar elementos com precisão espacial 3D no mapa do GTA San Andreas.\n\
                 Localização: {location}\n\
                 Modo alvo: {mode}\n\
                 Objetivo: {goal}\n\n\
                 Siga rigorosamente este fluxo do Atlas Mundial (`gta_world_*`):\n\
                 1. Leia o guia `gta://docs/world-atlas` (e consulte `gta_world_overview` se precisar explorar cidades/bairros/marcos).\n\
                 2. Resolva a localização com `gta_world_resolve_location(query='{location}')` (ou `x, y`) para obter o bairro oficial, cidade, região IPL, água e altura exata do chão.\n\
                 3. Faça o radar 3D completo do entorno com `gta_world_inspect_area(location='{location}', radius=90)` para saber EXATAMENTE onde estão todos os prédios (`world_bounds_min/max`, `height_m`), ruas, árvores, portas `ENEX`, garagens e `ipl_key` + `instance_index`.\n\
                 4. Se precisar procurar prédios/estruturas específicas em outras partes do mapa (ex.: arranha-céus, pontes, cassinos, hospitais, lojas), use `gta_world_find_structures` ou `gta_world_list_interiors`.\n\
                 5. Encontre pontos livres e planos sem atravessar prédios nem cair na água usando `gta_world_find_clear_spots(location='{location}', count=..., min_spacing_m=..., surface_preference=...)`.\n\
                 6. Para cada coordenada final de personagem, veículo ou objeto, confirme o Z exato em lote com `gta_world_probe_ground(points=[[x1,y1], ...], model_name=...)` (use `prefer_surface='roof'` para telhados/pontes):\n\
                    - Modo Diretor (`director`): use `placement_ready.ped_pos` para Peds, `placement_ready.vehicle_pos` para veículos, `placement_ready.object_base_pos` para props e `placement_ready.camera_eye_threejs_pos` como referência de câmera em `gta_director_create_scene`.\n\
                    - Modo de Edição de Mapa (`map_edit`): use `placement_ready.model_grounded.grounded_pos` (calculado via `.col` real do modelo) em `gta_map_mutate_ipl` salvando em `save_mode: 'modloader'`!"
            )
        }
        "sound_design_director_video" => {
            let video_path = str_arg(args, "video_path").unwrap_or("C:/Videos/cena.mp4");
            let desc = str_arg(args, "scene_description").unwrap_or("Cena cinematográfica no GTA SA");
            let out_path = str_arg(args, "output_path").unwrap_or("C:/Videos/cena_com_som.mp4");
            format!(
                "Você é o Diretor de Sound Design do GTA Studio. Dê vida sonora ao vídeo `{video_path}` usando áudios 100% reais do GTA San Andreas.\n\
                 Cena: {desc}\n\
                 Saída final: {out_path}\n\n\
                 Siga este fluxo profissional:\n\
                 1. Leia o guia completo `gta://docs/audio-sound-design` e o catálogo `gta://audio/director-cues`.\n\
                 2. Chame `gta_audio_suggest_for_scene` passando o JSON da cena (ou `location`, `vehicles`, `weapons`, `effects`, `weather`, `surface_group`) para receber sugestões automáticas sincronizadas.\n\
                 3. Pesquise sons específicos com `gta_audio_search` (ex.: 'sirene', 'motor infernus', 'tiro ak47', 'explosao', 'fogueira', 'passos areia', 'radio los santos'), verifique durações exatas com `gta_audio_inspect_bank` e explore faixas de ambiente/rádio com `gta_audio_list_streams`.\n\
                 4. Organize as camadas sonoras com volumes cinematográficos equilibrados:\n\
                    - Camada 1 — Ambiente/Música contínua (`volume: 0.22–0.35`, `loop: true`, `fade_in: 1.5`, `fade_out: 2.5`).\n\
                    - Camada 2 — Motores, passos, chuva, fogo (`volume: 0.35–0.55`, `loop: true`).\n\
                    - Camada 3 — Sirenes e buzinas (`volume: 0.65–0.80`).\n\
                    - Camada 4 — Impactos, tiros e explosões (`volume: 0.90–1.00`, no `start_time` exato de cada ação/VFX).\n\
                 5. Mixe tudo diretamente no vídeo final chamando `gta_director_mix_audio(video_path='{video_path}', output_path='{out_path}', tracks=[...])`!"
            )
        }
        other => return Err(format!("Prompt desconhecido: '{other}'.")),
    };

    Ok(json!({
        "description": format!("Workflow MCP do GTA Studio: {name}"),
        "messages": [
            {
                "role": "user",
                "content": { "type": "text", "text": text }
            }
        ]
    }))
}
