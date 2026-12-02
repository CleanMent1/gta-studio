//! GTA game container & metadata formats (IMG v1/v2, Batch tools, IDE/GXT Catalog, Binary IPL, and Phases 4–5 COL/IFP).

pub mod audio;
pub mod float_fmt;
pub mod audio_metadata;
pub mod backup_store;
pub mod batch;
pub mod carcols;
pub mod col;
pub mod fx_project;
pub mod data_groups;
pub mod file_diff;
pub mod gxt;
pub mod handling;
pub mod ide;
pub mod ifp;
pub mod ifp_convert;
pub mod img;
pub mod img_diff;
pub mod ipl;
pub mod map_edit;
pub mod enex;
pub mod paths;
pub mod paths_edit;
pub mod ped_data;
pub mod peds_ide;
pub mod popcycle;
pub mod savegame;
pub mod shopping;
pub mod timecyc;
pub mod vehicles_ide;
pub mod weapon_data;

pub use batch::{
    run_mass_build, run_mass_convert, run_mass_export, BatchSummary, MassBuildOptions,
    MassConvertOptions, MassExportLayout, MassExportOptions,
};
pub use carcols::{
    parse_carcols_dat, serialize_carcols_dat, CarColEntry, CarColor, CarColorVariation,
    CarColsFile,
};
pub use col::{parse_col_archive, ColBounds, ColBox, ColModel, ColSphere, ColVersion};
pub use data_groups::{
    parse_data_group_file, serialize_data_group_file, DataGroupFile, DataGroupKind, DataGroupRow,
    CARGRP_VANILLA_LIMIT, PEDGRP_VANILLA_LIMIT,
};
pub use gxt::{
    decode_gta_sa_string, encode_gta_sa_string, get_known_key_name, gta_sa_gxt_hash, GxtEntry,
    GxtFile, GxtNamedTable, GxtTable,
};
pub use handling::{
    parse_handling_cfg, serialize_handling_cfg, AnimGroupEntry, BikeHandlingEntry,
    BoatHandlingEntry, FlyingHandlingEntry, HandlingFile, VehicleHandlingEntry,
};
pub use ide::{
    classify_region, CatalogModel, GameCatalog, GameFileEntry, GameIfpEntry, GtaGame,
    ModelCategory, RegionSummary, RegionTxdEntry, TxdRelationInfo,
};
pub use ifp::{IfpAnimation, IfpArchive, IfpBoneTrack, IfpKeyframe, IfpVersion, KeyframeType};
pub use ifp_convert::{export_ifp_anim_to_bvh, import_bvh_to_ifp_anim};
pub use img::{ImgArchive, ImgEntry, ImgError, ImgIntegrityReport, ImgOverlap, ImgResult, ImgVersion};
pub use img_diff::{
    compare_img_with_manifest, generate_reference_snapshot, ImgEntryDiffItem, ImgEntryDiffStatus,
    ImgMissingVanillaItem, ImgVanillaDiffReport,
};
pub use ipl::{decompile_ipl, DecompiledIpl};
pub use paths_edit::{key_label, path_key, EditLink, EditNavi, EditNode, PathGraph, FIRST_NEW_KEY};
pub use paths::{
    parse_nodes_dat, path_area_for_point, write_nodes_dat, NaviNode, NodesFile, PathLink, PathNode,
    NEW_NODE_RAW_UNKNOWN, PATH_AREA_COUNT, PATH_AREA_GRID, PATH_AREA_SIZE,
};
pub use map_edit::{
    ensure_backup_file, parse_ipl_instances, strip_ipl_comment, update_binary_ipl,
    update_ide_entry, update_text_ipl, MapInstance, MapIplSource,
};
pub use ped_data::{
    parse_ped_dat, parse_pedstats_dat, serialize_ped_dat, serialize_pedstats_dat,
    PedRelationGroup, PedRelationsFile, PedStatEntry, PedStatsFile,
};
pub use peds_ide::{
    lookup_ped_voice, lookup_voice_by_sfx_bank, parse_peds_ide, ped_voice_catalog,
    serialize_peds_ide, PedIdeEntry, PedIdeFile, PedVoiceInfo,
};
pub use popcycle::{
    parse_popcycle_dat, popcycle_zone_info, serialize_popcycle_dat, PopCycleFile,
    PopCycleSchedule, PopCycleTimeRow, PopCycleZone, POPCYCLE_TIME_SLOTS, TIME_SLOT_LABELS,
};
pub use savegame::{
    compute_save_checksum, garage_names_list, parse_savegame, patch_savegame_bytes,
    upsert_garage_car_bytes, version_label_for, SaveGameData, SaveGameSummary, SaveGangZone,
    SaveGarageCar, SavePlayerClothes, SavePlayerStats, SaveWeaponSlot,
};
pub use timecyc::{TimecycData, TimecycEntry, TimecycWeather};
pub use vehicles_ide::{
    parse_vehicles_ide, serialize_vehicles_ide, VehicleIdeEntry, VehiclesIdeFile,
};
pub use shopping::{
    parse_carmods_dat, parse_shopping_dat, serialize_shopping_dat, CarmodLink, CarmodVehicle,
    CarmodWheel, CarmodsFile, ShopSection, ShoppingDatFile, ShoppingItem, ShoppingItemKind,
};
pub use weapon_data::{
    AimOffsetEntry, GunWeaponEntry, HitLevelEntry, MeleeAttackMove, MeleeBlockMove,
    MeleeComboEntry, MeleeDatFile, MeleeWeaponEntry, ProjectileData, WeaponDatFile,
};
