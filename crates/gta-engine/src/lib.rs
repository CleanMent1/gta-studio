//! Shared, GUI-independent GTA Studio Engine.
//!
//! Used by both the Tauri desktop app (`src-tauri`) and the native MCP server (`crates/gta-mcp`)
//! so AI agents and human modders share identical ModLoader routing, backups, history logs,
//! and binary/text format serialization.

pub mod artcraft_mcp_service;
pub mod audio_studio_service;
pub mod backup_service;
pub mod fx_service;
pub mod data_service;
pub mod dff_studio_service;
pub mod director_scene_contract;
pub mod director_service;
pub mod enex_service;
pub mod road_network_service;
pub mod web_texture_service;
pub mod gxt_catalog;
pub mod history;
pub mod img_txd_service;
pub mod map_ifp_gxt_audio;
pub mod modloader;
pub mod object_encyclopedia_service;
pub mod rig_studio_service;
pub mod savegame_service;
pub mod search_match;
pub mod txd_studio_service;
pub mod workspace;
pub mod world_atlas_service;

pub use data_service::{
    apply_json_patch, load_carcols, load_carmods, load_group_file, load_handling, load_melee_dat,
    load_ped_relations, load_ped_stats, load_peds_ide, load_popcycle, load_shopping_dat,
    load_vehicles_ide, load_weapon_dat, patch_carcols, patch_group_file, patch_handling,
    patch_melee_dat, patch_ped_relations, patch_ped_stats, patch_peds_ide, patch_popcycle,
    patch_shopping_dat, patch_vehicles_ide, patch_weapon_dat, CarColsPatchInput, SaveOutcome,
    ShoppingPatchInput,
};
pub use gxt_catalog::{
    get_gxt_catalog, gxt_get_mission_script, gxt_get_voice_map, gxt_list_missions, GxtCatalogData,
    GxtMainSubgroupItem, GxtMissionListResult, GxtMissionScriptResult, GxtScriptLine,
    GxtSpeakerCatalogItem,
};
pub use history::{
    infer_target_kind, list_history, make_file_target, read_all_entries, record_change,
    record_change_ext, ChangeLogEntry, ChangeLogTarget, HistorySnapshot,
};
pub use backup_service::{
    history_revert, list_originals, restore_original, txd_original_diff, txd_restore_original,
    OriginalItem, OriginalsList, RevertResult, TxdOriginalDiff, TxdRestoreResult,
};
pub use fx_service::{
    fx_export_texture_png, fx_get_system, fx_import_texture, fx_list_systems, fx_list_textures,
    fx_save_system, FX_DOC,
};
pub use img_txd_service::{
    col_inspect, dff_flip_uvs_save, dff_inspect_and_check, encode_rgba_png, img_batch_process,
    img_check_integrity, img_extract_entries, img_list, img_rebuild, img_remove_or_rename,
    img_upsert_files, txd_export_texture_png, txd_inspect, txd_transform, txd_upsert_texture,
    DffCheckResult, ImgEntryInfo, ImgListResult, TxdInspectResult, TxdTextureSummary,
};
pub use map_ifp_gxt_audio::{
    audio_scan, gxt_list_languages, gxt_patch_entries, gxt_search, ifp_edit, ifp_inspect,
    integrity_compare_files, integrity_compare_img, map_decompile_ipl, map_get_model_collisions,
    map_get_timecyc, map_list_ipls, map_load_ipl, map_mutate_ipl, map_update_ide,
    AudioLibrarySummary, GxtPatchEntry, GxtSearchHit, IfpAnimSummary, IfpInspectResult,
    MapInstanceMutation,
};
pub use director_scene_contract::{
    director_patch_json_schema, director_scene_json_schema, normalize_and_validate_scene,
    SceneInput, SceneIssue, SceneReport, DIRECTOR_PATCH_SEMANTICS, DIRECTOR_SCENE_CONVENTIONS,
};
pub use web_texture_service::{texture_web_fetch, texture_web_search, FetchOptions};
pub use road_network_service::{
    get_road_network, parse_route_point, resolve_route_point, world_roads_near, world_route,
    KeyframeOptions, RouteOptions, RoutePoint, LANE_WIDTH_M,
};
pub use director_service::{
    director_assemble_episode, director_bridge_call, director_capture_frame, director_check_framing,
    director_cj_wardrobe,
    director_cj_wardrobe_doc, director_create_scene, director_list_modloader_assets,
    director_patch_scene, director_peek_ifp, director_probe_ground, director_record_take,
    director_effects, director_search_assets, DirectorEasingDef, DirectorEffectDef,
    DirectorVideoFormatDef, DIRECTOR_ANIM_INTENTS, DIRECTOR_ATTACH_BONES,
    DIRECTOR_DURATION_PRESETS_SECS, DIRECTOR_EASINGS, LEGACY_DIRECTOR_EFFECTS, DIRECTOR_LOCATIONS, DIRECTOR_MAX_DURATION_SECS,
    DIRECTOR_MIN_DURATION_SECS, DIRECTOR_VIDEO_FORMATS,
};
pub use dff_studio_service::{
    col_generate_from_dff, dff_edit_2dfx, dff_edit_materials, dff_edit_vertex_colors,
    dff_export_obj, dff_materials_doc, dff_render_preview_3d, dff_render_uv_map,
    dff_transform_geometry,
};
pub use rw_core::{
    AddDummyFrameSpec, CharacterConvertOptions, CharacterConvertReport, Dff2dfxLightSpec,
    DffGameValidationReport, DffGeometryTransformSpec, DffMaterialPatch, DffRigInspection,
    DffVertexColorSpec, ExternalCharacterInspection, MeshSculptOp, ObjToDffOptions,
    SkeletonBonePatch, SkinWeightOp,
};
pub use rig_studio_service::{
    rig_convert_character_skeleton, rig_edit_skeleton, rig_edit_skin_weights, rig_embed_collision,
    rig_import_obj_to_dff, rig_inspect_external_character, rig_inspect_skeleton,
    rig_modeling_knowledge_doc, rig_overlay_skin_on_base, rig_sculpt_mesh, rig_validate_game_ready,
};
pub use object_encyclopedia_service::{
    classify_object_semantics, decode_ide_flags, load_object_dat_map, object_dossier,
    object_find_placements, objects_encyclopedia_stats, objects_semantic_search,
    objects_taxonomy_doc, world_query_radius, ObjectCategoryInfo, ObjectDatEntry,
    OBJECT_SEMANTIC_CATEGORIES,
};
pub use artcraft_mcp_service::{
    artcraft_photocraft_doc, artcraft_staging_root, find_photocraft_cli, find_photocraft_gui,
    txd_artcraft_batch, txd_artcraft_commands, txd_artcraft_edit, txd_artcraft_handoff,
    txd_artcraft_status, PhotoCraftNewCanvasSpec, PhotoCraftStepSpec,
};
pub use txd_studio_service::{
    apply_color_grade_to_rgba, mod_audit_assets, txd_alpha_edit, txd_batch_retexture_region,
    txd_color_grade, txd_compose_layers, txd_contact_sheet, txd_conventions_doc,
    txd_create_from_spec, txd_draw_text_sign, ColorGradeSpec, ComposeLayerSpec,
    CreateTextureItemSpec, DrawTextSignSpec, ReplaceColorSpec,
};
pub use savegame_service::{
    savegame_backup_action, savegame_completion_report, savegame_delete_garage_car, savegame_edit,
    savegame_list, savegame_load, savegame_put_garage_car, PutGarageCarInput, SaveBackupEntry,
    SaveDirListing, SAFEHOUSES,
};
pub use modloader::{
    create_mod_folder, delete_mod_folder, get_modloader_status, inspect_modloader_overview,
    is_asi_loader_present, is_modloader_installed, rename_mod_folder, ModConflictItem,
    ModFolderSummary, ModLoaderOverview, ModLoaderStatus, SaveTarget, DEFAULT_MODLOADER_FOLDER,
};
pub use workspace::{EngineSession, WorkspaceStatus};
pub use world_atlas_service::{
    director_probe_ground_exact, get_world_atlas, surface_material_info, world_atlas_guide_doc,
    world_find_clear_spots, world_find_structures, world_inspect_area, world_list_interiors,
    world_overview, world_probe_ground, world_resolve_location, RegionSummary, SurfaceHit,
    WorldAtlas, WorldEnex, WorldGarage, WorldLandmark, WorldZone, WORLD_LANDMARKS,
};
pub use audio_studio_service::{
    audio_extract, audio_inspect_bank, audio_list_streams, audio_search,
    audio_sound_design_guide_doc, audio_suggest_for_scene, director_mix_audio,
    vehicle_engine_banks, DirectorAudioTrackSpec, DirectorSoundCue, MixSfxRef, MixStreamRef,
    DIRECTOR_SOUND_CUES,
};
