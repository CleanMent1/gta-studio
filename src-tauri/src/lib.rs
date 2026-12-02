pub mod commands;

use commands::audio_commands::{
    audio_apply_import_to_game, audio_apply_import_to_modloader, audio_export_item,
    audio_get_prepared_preview, audio_get_sfx_sound_wav, audio_get_stream_track_ogg,
    audio_list_sfx_bank, audio_prepare_import, audio_scan_library, AudioState,
};
use commands::catalog_commands::{
    decompile_ipl_file, decompile_ipl_from_img, dff_check_file, dff_check_img_entry, dff_flip_uvs,
    get_catalog_state, load_gta_folder, reset_catalog_offline, resolve_txd_relations,
    save_text_file, CatalogState,
};
use commands::data_commands::{
    data_get_tattoo_texture_rgba, data_list_files, data_load_carcols, data_load_group_file,
    data_load_handling, data_load_melee_dat, data_load_ped_studio, data_load_peds_ide,
    data_load_popcycle, data_load_shopping_dat, data_load_vehicles_ide, data_load_weapon_dat,
    data_save_carcols_direct, data_save_carcols_modloader, data_save_group_file_direct,
    data_save_group_file_modloader, data_save_handling_direct, data_save_handling_modloader,
    data_save_melee_dat_direct, data_save_melee_dat_modloader, data_save_ped_studio_direct,
    data_save_ped_studio_modloader, data_save_peds_ide_direct, data_save_peds_ide_modloader,
    data_save_popcycle_direct, data_save_popcycle_modloader, data_save_shopping_dat_direct,
    data_save_shopping_dat_modloader, data_save_vehicles_ide_direct,
    data_save_vehicles_ide_modloader, data_save_weapon_dat_direct, data_save_weapon_dat_modloader,
};
use commands::director_bridge::{director_bridge_reply, start_director_bridge};
use commands::fx_commands::{director_fx_project, director_fx_textures, fx_import_texture, fx_save_project};
use commands::external_editor_commands::{
    artcraft_detect, artcraft_open_img_texture, artcraft_open_txd_texture,
    artcraft_poll_file_status, artcraft_read_png_rgba, artcraft_reload_img_texture,
    artcraft_save_img_texture_to_modloader,
    mcp_default_paths,
};
use commands::gxt_commands::{
    gxt_calc_key_hash, gxt_export_table_json, gxt_import_table_json, gxt_list_languages,
    gxt_load_file, gxt_save_file_direct, gxt_save_file_modloader,
};
use commands::savegame_commands::{
    savegame_clone_slot, savegame_create_backup, savegame_delete_backup,
    savegame_get_default_dir, savegame_get_hud_icons_rgba, savegame_get_radar_map_rgba,
    savegame_get_radar_sources, savegame_list, savegame_list_backups, savegame_load,
    savegame_put_garage_car, savegame_restore_backup, savegame_save,
};
use commands::backup_commands::{backup_list_originals, backup_restore_original, history_manual_backup, history_revert};
use commands::history_commands::{
    history_clear, history_list, history_open_external, history_reveal_in_explorer,
};
use commands::ifp_commands::{
    director_finalize_video, director_frames_begin, director_frames_end, director_frames_push,
    director_read_text, director_write_bytes, ifp_clear_weapon, ifp_convert_version,
    ifp_delete_animation, ifp_duplicate_animation, ifp_export_anim, ifp_get_animation,
    ifp_get_state, ifp_get_weapon, ifp_get_weapon_texture_rgba, ifp_import_anim,
    ifp_load_weapon_by_model, ifp_load_weapon_file, ifp_load_weapon_from_img, ifp_merge_file,
    ifp_open_file, ifp_open_from_img, ifp_open_from_img_path, ifp_peek_animations,
    ifp_read_animation, ifp_remove_trans_keys, ifp_rename_animation, ifp_save, ifp_save_as,
    IfpState,
};
use commands::img_commands::{
    batch_mass_build, batch_mass_convert, batch_mass_export, close_img, get_img_state,
    img_add_files, img_check_integrity, img_compare_with_vanilla, img_create_reference_snapshot,
    img_extract_entries, img_extract_entry, img_get_txd_texture_rgba, img_inspect_txd_entry,
    img_rebuild, img_remove_entries, img_rename_entry, img_replace_entry, new_img, open_img,
    ImgState, ImgTxdPreviewState,
};
use commands::integrity_commands::{
    integrity_compare_files, integrity_create_snapshot, integrity_restore_vanilla_file,
};
use commands::map_commands::{
    map_get_model_collisions, map_get_timecyc, map_list_files, map_load_ipls, map_save_ipl,
    map_update_ide_model,
};
use commands::modloader_browse_commands::{
    map_inspect_modloader_ide, map_list_modloader_assets, map_preview_txd_file,
};
use commands::modloader_commands::{
    modloader_check_status, modloader_install_from_github, modloader_save_full_img,
    modloader_save_ifp, modloader_save_img_entries, modloader_save_map_ide, modloader_save_map_ipl,
    modloader_save_txd, modloader_save_viewport_dff,
};
use commands::modloader_manager::{
    modloader_manager_create_folder, modloader_manager_delete_folder, modloader_manager_get_state,
    modloader_manager_rename_folder, modloader_manager_save_global_config,
    modloader_manager_save_ini,
};
use commands::region_commands::{
    garage_get_paintjobs, region_get_model_preview, region_get_model_preview_hd, region_list_modloader_overrides,
    region_measure_models, region_open_model_in_viewport, region_open_txd_in_editor, RegionState,
};
use commands::rig_commands::{
    rig_apply_mesh_sculpt, rig_apply_skeleton_edit, rig_apply_weight_edit,
    rig_convert_external_character, rig_export_obj, rig_generate_embed_col, rig_get_state,
    rig_get_texture_rgba, rig_import_obj, rig_inspect_external_character, rig_load_model,
    rig_overlay_skin_onto_current, rig_redo, rig_save_to_disk, rig_save_to_modloader, rig_undo,
    RigStudioState,
};
use commands::txd_commands::{
    add_texture, clear_all_mipmaps, clear_mipmaps, close_txd, compress_all_textures,
    decompress_all_textures, duplicate_texture, export_all_textures, export_texture,
    flip_texture_vertical, generate_all_mipmaps, generate_mipmaps, get_texture_rgba, get_txd_state,
    get_version_presets, new_txd, open_txd, open_txd_from_img, redo, remove_texture,
    reorder_texture, replace_texture_image, resize_texture, save_txd, save_txd_as, set_txd_version,
    txd_original_diff, txd_restore_all_original, txd_restore_texture_original, undo,
    update_texture_properties, zmodeler_rename_alphas, AppState,
};
use commands::path_editor_commands::{path_editor_load, path_editor_save, PathEditorState};
use commands::viewport_commands::{
    viewport_attach_txd_file, viewport_clear_col, viewport_detach_txd, viewport_get_scene, viewport_get_texture_rgba,
    viewport_load_col_file, viewport_load_col_from_img, viewport_load_dff_file,
    viewport_load_dff_from_img, viewport_open_txd_source_in_editor, viewport_sync_editor_txd, ViewportState,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            start_director_bridge(app.handle().clone());
            Ok(())
        })
        .manage(AppState::default())
        .manage(ImgState::default())
        .manage(ImgTxdPreviewState::default())
        .manage(CatalogState::default())
        .manage(ViewportState::default())
        .manage(PathEditorState::default())
        .manage(IfpState::default())
        .manage(RegionState::default())
        .manage(RigStudioState::default())
        .manage(AudioState::default())
        .invoke_handler(tauri::generate_handler![
            // TXD commands (Phase 1 + IMG bridge)
            get_version_presets,
            mcp_default_paths,
            get_txd_state,
            new_txd,
            open_txd,
            open_txd_from_img,
            save_txd,
            save_txd_as,
            close_txd,
            get_texture_rgba,
            add_texture,
            replace_texture_image,
            remove_texture,
            duplicate_texture,
            reorder_texture,
            resize_texture,
            flip_texture_vertical,
            update_texture_properties,
            generate_mipmaps,
            clear_mipmaps,
            generate_all_mipmaps,
            clear_all_mipmaps,
            compress_all_textures,
            decompress_all_textures,
            zmodeler_rename_alphas,
            set_txd_version,
            export_texture,
            export_all_textures,
            undo,
            redo,
            // IMG & Batch commands (Phase 2)
            get_img_state,
            open_img,
            new_img,
            close_img,
            img_add_files,
            img_replace_entry,
            img_rename_entry,
            img_remove_entries,
            img_extract_entry,
            img_extract_entries,
            img_check_integrity,
            img_compare_with_vanilla,
            img_create_reference_snapshot,
            img_rebuild,
            img_inspect_txd_entry,
            img_get_txd_texture_rgba,
            batch_mass_export,
            batch_mass_convert,
            batch_mass_build,
            // Catalog, DFF Checker, UV Flip & Binary IPL (Phase 3)
            get_catalog_state,
            load_gta_folder,
            reset_catalog_offline,
            resolve_txd_relations,
            dff_check_file,
            dff_check_img_entry,
            dff_flip_uvs,
            decompile_ipl_file,
            decompile_ipl_from_img,
            save_text_file,
            // Unified 3D Viewport & Collision (Phase 4)
            viewport_get_scene,
            viewport_load_dff_file,
            viewport_load_dff_from_img,
            viewport_attach_txd_file,
            viewport_sync_editor_txd,
            viewport_load_col_file,
            viewport_load_col_from_img,
            viewport_clear_col,
            viewport_get_texture_rgba,
            viewport_open_txd_source_in_editor,
            viewport_detach_txd,
            path_editor_load,
            path_editor_save,
            // Pedestrian Animations IFP & Arm Weapon (Phase 5)
            ifp_get_state,
            ifp_get_weapon,
            ifp_open_file,
            ifp_open_from_img,
            ifp_open_from_img_path,
            ifp_save,
            ifp_save_as,
            ifp_get_animation,
            ifp_rename_animation,
            ifp_duplicate_animation,
            ifp_delete_animation,
            ifp_remove_trans_keys,
            ifp_merge_file,
            ifp_convert_version,
            ifp_load_weapon_file,
            ifp_load_weapon_from_img,
            ifp_load_weapon_by_model,
            ifp_clear_weapon,
            ifp_get_weapon_texture_rgba,
            // Regional 3D Isometric Object Catalog
            region_get_model_preview,
            garage_get_paintjobs,
            region_get_model_preview_hd,
            region_list_modloader_overrides,
            region_measure_models,
            region_open_model_in_viewport,
            region_open_txd_in_editor,
            // Phase 6: 3D Map Editor (MEd — IPL & IDE Editing)
            map_list_files,
            map_load_ipls,
            map_save_ipl,
            map_update_ide_model,
            map_get_timecyc,
            map_get_model_collisions,
            map_list_modloader_assets,
            map_inspect_modloader_ide,
            map_preview_txd_file,
            // ArtCraft / PhotoCraft external image editor integration
            artcraft_detect,
            artcraft_open_txd_texture,
            artcraft_open_img_texture,
            artcraft_reload_img_texture,
            artcraft_save_img_texture_to_modloader,
            artcraft_poll_file_status,
            artcraft_read_png_rgba,
            // ModLoader v0.3.7+ integration & official GitHub installer
            modloader_check_status,
            modloader_install_from_github,
            modloader_save_txd,
            modloader_save_img_entries,
            modloader_save_full_img,
            modloader_save_map_ipl,
            modloader_save_map_ide,
            modloader_save_ifp,
            modloader_save_viewport_dff,
            // ModLoader full manager (profiles, drag-and-drop priorities, IgnoreMods, conflicts, global config)
            modloader_manager_get_state,
            modloader_manager_save_ini,
            modloader_manager_save_global_config,
            modloader_manager_create_folder,
            modloader_manager_rename_folder,
            modloader_manager_delete_folder,
            // Persistent Change History & Log Viewer
            history_list,
            history_clear,
            history_reveal_in_explorer,
            history_open_external,
            history_revert,
            history_manual_backup,
            commands::enex_commands::enex_list,
            commands::enex_commands::enex_save,
            commands::enex_commands::enex_region_instances,
            backup_restore_original,
            backup_list_originals,
            txd_original_diff,
            txd_restore_texture_original,
            txd_restore_all_original,
            // Audio Studio (SFX banks & XOR Ogg Streams + universal converter)
            audio_scan_library,
            audio_list_sfx_bank,
            audio_get_sfx_sound_wav,
            audio_get_stream_track_ogg,
            audio_export_item,
            audio_prepare_import,
            audio_get_prepared_preview,
            audio_apply_import_to_game,
            audio_apply_import_to_modloader,
            // Data Folder Editors (cargrp.dat, pedgrp.dat, unified Ped Studio & extensible data/ catalog)
            data_list_files,
            data_load_group_file,
            data_save_group_file_direct,
            data_save_group_file_modloader,
            data_load_peds_ide,
            data_save_peds_ide_direct,
            data_save_peds_ide_modloader,
            data_load_ped_studio,
            data_save_ped_studio_direct,
            data_save_ped_studio_modloader,
            data_load_popcycle,
            data_save_popcycle_direct,
            data_save_popcycle_modloader,
            data_load_carcols,
            data_save_carcols_direct,
            data_save_carcols_modloader,
            data_load_handling,
            data_save_handling_direct,
            data_save_handling_modloader,
            data_load_vehicles_ide,
            data_save_vehicles_ide_direct,
            data_save_vehicles_ide_modloader,
            data_load_weapon_dat,
            data_save_weapon_dat_direct,
            data_save_weapon_dat_modloader,
            data_load_melee_dat,
            data_save_melee_dat_direct,
            data_save_melee_dat_modloader,
            data_load_shopping_dat,
            data_save_shopping_dat_direct,
            data_save_shopping_dat_modloader,
            data_get_tattoo_texture_rgba,
            // GXT Subtitle / Text Editor (Phase 5)
            gxt_list_languages,
            gxt_load_file,
            gxt_save_file_direct,
            gxt_save_file_modloader,
            gxt_calc_key_hash,
            gxt_export_table_json,
            gxt_import_table_json,
            // Integrity & Vanilla Comparator (data/, models/*.txd, audio/)
            integrity_compare_files,
            integrity_restore_vanilla_file,
            integrity_create_snapshot,
            // Savegame Editor & Backup Manager (GTA San Andreas User Files)
            savegame_get_default_dir,
            savegame_list,
            savegame_load,
            savegame_save,
            savegame_list_backups,
            savegame_create_backup,
            savegame_restore_backup,
            savegame_delete_backup,
            savegame_clone_slot,
            savegame_get_radar_map_rgba,
            savegame_get_radar_sources,
            savegame_get_hud_icons_rgba,
            savegame_put_garage_car,
            // Director Mode / Multi-IFP stateless readers & binary export
            ifp_peek_animations,
            ifp_read_animation,
            ifp_export_anim,
            ifp_import_anim,
            director_write_bytes,
            director_finalize_video,
            director_frames_begin,
            director_fx_project,
            director_fx_textures,
            fx_save_project,
            fx_import_texture,
            director_frames_push,
            director_frames_end,
            director_read_text,
            director_bridge_reply,
            // Character Rigging, Skeleton Manipulation & 3D Modeling Studio (RW 3.6 + SkinPLG + COL3)
            rig_get_state,
            rig_get_texture_rgba,
            rig_load_model,
            rig_import_obj,
            rig_apply_skeleton_edit,
            rig_apply_weight_edit,
            rig_apply_mesh_sculpt,
            rig_generate_embed_col,
            rig_undo,
            rig_redo,
            rig_save_to_modloader,
            rig_save_to_disk,
            rig_export_obj,
            rig_inspect_external_character,
            rig_convert_external_character,
            rig_overlay_skin_onto_current,
            // App updates from the official GitHub releases
            commands::update_commands::app_install_kind,
            commands::update_commands::app_open_release_page,
            commands::update_commands::app_update_install,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GTA Studio");
}
