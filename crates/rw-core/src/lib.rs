//! Pure RenderWare 3.x binary stream, texture dictionary (TXD), codec, and platform library.
//! Zero dependency on Tauri or GUI — reusable by CLI tools and future Windows Shell Extensions.

pub mod codecs;
pub mod dds;
pub mod dff;
pub mod dff_edit;
pub mod dff_inspect;
pub mod dff_rig_edit;
pub mod error;
pub mod gltf_rig;
pub mod platform;
pub mod raster;
pub mod stream;
pub mod txd;
pub mod version;

pub use dff::{
    measure_dff_bounds, parse_dff, Dff2dfxEffect, DffAtomic, DffBoneEntry, DffBoundsSummary,
    DffClump, DffFrame, DffGeometry, DffMaterial, DffMaterialSplit, DffSkinData,
};
pub use dff_edit::{
    patch_dff_2dfx, patch_dff_materials, patch_dff_vertex_colors, transform_dff_geometry,
    Dff2dfxLightSpec, DffGeometryTransformSpec, DffMaterialPatch, DffVertexColorSpec,
};
pub use dff_inspect::{flip_dff_uvs, inspect_dff, DffInspection};
pub use dff_rig_edit::{
    build_col3_bytes_from_clump, canonical_bone_name, compile_obj_to_dff, compute_auto_rig_skin,
    derive_hanim_bone_parents, edit_dff_skeleton, edit_dff_skin_weights, embed_col_in_dff,
    inspect_dff_rig, sculpt_dff_mesh, serialize_skin_plg, validate_dff_game_ready,
    AddDummyFrameSpec, Col3BuildStats, DffGameValidationReport, DffRigInspection, MeshSculptOp,
    MeshSculptSummary, ObjToDffOptions, ObjToDffReport, RigBoneSummary, RigFrameSummary,
    RigSkinSummary, SkeletonBonePatch, SkeletonEditSummary, SkinWeightEditSummary, SkinWeightOp,
    GTA_SA_CANONICAL_BONES,
};
pub use gltf_rig::{
    build_converted_or_overlaid_ped_dff, build_txd_bytes_from_textures,
    detect_skeleton_convention, inspect_external_character, map_bone_name_to_gta_sa,
    parse_dff_as_external_character, parse_external_character_file, parse_glb_bytes,
    parse_gltf_file, parse_obj_as_external_character, CharacterConvertOptions,
    CharacterConvertReport, ExtMaterial, ExtMaterialSplit, ExternalCharacterAsset,
    ExternalCharacterInspection, ExternalJointInfo, ExtractedTextureRgba, ExtractedTextureSummary,
};

pub use error::{RwError, RwResult};
pub use raster::{AddressingMode, Compression, FilterMode, PaletteType, Platform, RasterFormat};
pub use txd::{MipLevel, TexDictionary, Texture, TextureHeaderDebug, TxdReadOptions};
pub use version::{pc_version_presets, GameVersionPreset, RwVersion};
