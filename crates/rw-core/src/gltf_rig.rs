//! Native External 3D Character Importer (`.GLB`, `.GLTF`, `.OBJ`, `.DFF`),
//! Universal Skeleton-to-GTA-SA Converter (Mixamo / Rigify / Unreal / Unity / VRM / Biped -> 32 HAnim Bones),
//! Skin Overlay onto Original GTA Ped Skeletons (with Nearest-Vertex & Bone-Map Weight Transfer),
//! and Automatic `.TXD` Texture Packaging from Embedded `.GLB` Textures.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::codecs::{generate_mipmap_chain, resize_rgba, rgba_has_transparency};
use crate::dff::{parse_dff, DffClump, DffSkinData};
use crate::dff_rig_edit::{
    canonical_bone_name, compute_auto_rig_skin, derive_hanim_bone_parents, mat4_identity,
    mat4_invert_affine, mat4_mul, serialize_skin_plg, validate_dff_game_ready,
    DffGameValidationReport,
};
use crate::error::{RwError, RwResult};
use crate::raster::{AddressingMode, Compression, FilterMode, PaletteType, Platform, RasterFormat};
use crate::stream::{chunk_id, RwReader, RwWriter};
use crate::txd::{MipLevel, TexDictionary, Texture, TextureHeaderDebug};
use crate::version::RwVersion;

const GEOM_FLAG_POSITIONS: u32 = 0x0000_0002;
const GEOM_FLAG_TEXTURED: u32 = 0x0000_0004;
const GEOM_FLAG_PRELIT: u32 = 0x0000_0008;
const GEOM_FLAG_NORMALS: u32 = 0x0000_0010;
const GEOM_FLAG_MODULATE_MAT_COLOR: u32 = 0x0000_0040;

// =========================================================================
// 1. PUBLIC TYPES
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalJointInfo {
    pub joint_index: usize,
    pub node_index: usize,
    pub name: String,
    pub parent_joint_index: Option<usize>,
    pub world_position: [f32; 3],
    pub suggested_gta_bone_id: Option<i32>,
    pub suggested_gta_bone_name: Option<String>,
    pub confidence: String, // "exact" | "high" | "fallback" | "unmapped"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedTextureSummary {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
}

#[derive(Debug, Clone)]
pub struct ExtractedTextureRgba {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ExtMaterial {
    pub name: String,
    pub color: [u8; 4],
    pub diffuse_texture: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExtMaterialSplit {
    pub material_index: usize,
    pub indices: Vec<u32>,
}

/// Unified parsed representation of an external 3D character (`.glb`, `.gltf`, `.obj`, `.dff`).
#[derive(Debug, Clone)]
pub struct ExternalCharacterAsset {
    pub source_format: String,
    pub detected_convention: String,
    pub is_y_up_native: bool,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub splits: Vec<ExtMaterialSplit>,
    pub materials: Vec<ExtMaterial>,
    pub joints: Vec<ExternalJointInfo>,
    /// Per-vertex 4 joint indices into `joints` (empty if unrigged).
    pub vertex_joints: Vec<[u16; 4]>,
    /// Per-vertex 4 weights (empty if unrigged).
    pub vertex_weights: Vec<[f32; 4]>,
    pub textures: Vec<ExtractedTextureRgba>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalCharacterInspection {
    pub source_format: String,
    pub detected_convention: String,
    pub is_y_up_native: bool,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub material_count: usize,
    pub material_names: Vec<String>,
    pub has_skeleton: bool,
    pub joint_count: usize,
    pub mapped_joint_count: usize,
    pub joints: Vec<ExternalJointInfo>,
    pub embedded_textures: Vec<ExtractedTextureSummary>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterConvertOptions {
    pub model_name: String,
    /// `"auto"` | `"y"` | `"z"` (auto uses Y-Up for glb/gltf, Z-Up for dff/obj).
    #[serde(default = "default_auto_str")]
    pub input_up_axis: String,
    /// `"auto"` | `"skeleton_convert"` | `"nearest_vertex_transfer"` | `"proximity_heat"`
    #[serde(default = "default_auto_str")]
    pub transfer_mode: String,
    /// Optional explicit overrides: `{ "mixamorig:Head": 5, "custom_arm_l": 32 }`
    #[serde(default)]
    pub bone_mapping_overrides: HashMap<String, i32>,
    /// Auto-scale and align character to donor GTA SA ped height & center.
    #[serde(default = "default_true")]
    pub fit_to_base_skeleton: bool,
    #[serde(default = "default_scale_one")]
    pub scale: [f32; 3],
    #[serde(default)]
    pub offset: [f32; 3],
    #[serde(default)]
    pub rotate_deg: [f32; 3],
    /// Downward arm relaxation angle in degrees to adapt T-Pose (e.g. 42.0) or A-Pose (e.g. 15.0) to GTA SA rest pose.
    #[serde(default)]
    pub arm_pose_correction_deg: f32,
    /// Optional default diffuse texture if materials lack one.
    pub default_texture: Option<String>,
    /// Post-transfer Laplacian weight smoothing iterations (0..=6, default 1).
    #[serde(default = "default_smooth_1")]
    pub smooth_iterations: usize,
    /// For Overlay mode: `true` replaces base ped mesh keeping original bones; `false` merges/stacks skin on top of base mesh!
    #[serde(default = "default_true")]
    pub replace_mesh: bool,
}

fn default_auto_str() -> String {
    "auto".to_string()
}
fn default_true() -> bool {
    true
}
fn default_scale_one() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}
fn default_smooth_1() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterConvertReport {
    pub model_name: String,
    pub source_format: String,
    pub detected_convention: String,
    pub transfer_mode_used: String,
    pub replace_mesh: bool,
    pub vertices: usize,
    pub triangles: usize,
    pub bone_count: usize,
    pub mapped_joints: usize,
    pub total_source_joints: usize,
    pub materials: Vec<String>,
    pub extracted_textures: Vec<ExtractedTextureSummary>,
    pub validation: DffGameValidationReport,
}

// =========================================================================
// 2. UNIVERSAL SKELETON NAME -> GTA SAN ANDREAS 32-BONE MAPPER
// =========================================================================

fn sanitize_tex_name(raw: &str, fallback_idx: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        format!("skin_tex_{fallback_idx}")
    } else {
        trimmed.chars().take(31).collect()
    }
}

/// Detect the likely external rig convention from a list of bone names.
pub fn detect_skeleton_convention(names: &[String]) -> String {
    if names.is_empty() {
        return "Sem Esqueleto".to_string();
    }
    let lower: Vec<String> = names.iter().map(|s| s.to_ascii_lowercase()).collect();
    if lower.iter().any(|n| n.contains("mixamorig")) {
        return "Mixamo".to_string();
    }
    if lower
        .iter()
        .any(|n| n.starts_with("def-") || n.starts_with("org-") || n.contains("upper_arm.l"))
    {
        return "Blender Rigify".to_string();
    }
    if lower
        .iter()
        .any(|n| n == "pelvis" || n == "spine_01" || n == "upperarm_l" || n == "lowerarm_l")
        && lower.iter().any(|n| n.contains("_01") || n.contains("upperarm_"))
    {
        return "Unreal Mannequin".to_string();
    }
    if lower
        .iter()
        .any(|n| n.contains("bip01") || n.contains("bip001"))
    {
        return "3ds Max Biped / GTA SA".to_string();
    }
    if lower
        .iter()
        .any(|n| n.contains("j_bip_") || n.contains("cc_base_"))
    {
        return "VRM / Character Creator".to_string();
    }
    if lower
        .iter()
        .any(|n| n == "hips" || n == "leftarm" || n == "leftupleg" || n == "rightforearm")
    {
        return "Unity / ReadyPlayerMe Humanoid".to_string();
    }
    if lower
        .iter()
        .any(|n| n == "l upperarm" || n == "r thigh" || n == "spine1")
    {
        return "GTA SA Native".to_string();
    }
    "Esqueleto Genérico Humanoide".to_string()
}

fn detect_side(lower_clean: &str) -> Option<char> {
    // Explicit left/right keywords
    if lower_clean.contains("left") {
        return Some('l');
    }
    if lower_clean.contains("right") {
        return Some('r');
    }
    // Token-level checks: "l_", "_l", ".l", " l ", "bip01 l ", "j_bip_l_"
    let tokens: Vec<&str> = lower_clean
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    for tok in &tokens {
        if *tok == "l" || *tok == "lt" {
            return Some('l');
        }
        if *tok == "r" || *tok == "rt" {
            return Some('r');
        }
    }
    None
}

/// Map any external skeleton bone name (Mixamo, Rigify, Unreal, Unity, VRM, Biped, GTA SA)
/// to a canonical GTA San Andreas HAnim `bone_id`.
pub fn map_bone_name_to_gta_sa(raw_name: &str) -> (Option<i32>, &'static str) {
    let mut s = raw_name.trim().to_ascii_lowercase();
    for prefix in [
        "mixamorig:",
        "mixamorig_",
        "mixamorig1:",
        "mixamorig2:",
        "armature|",
        "armature_",
        "skeleton:",
        "def-",
        "def_",
        "org-",
        "mch-",
        "cc_base_",
        "valvebiped.",
        "valvebiped_",
        "j_bip_",
        "bip01 ",
        "bip01_",
        "bip001 ",
        "bip001_",
        "character1_",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
        }
    }
    let s = s.trim();
    let compact: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let side = detect_side(s);

    // Exact canonical GTA SA matches first
    match s {
        "root" | "armature" | "rootnode" | "reference" => return (Some(0), "exact"),
        "pelvis" | "hips" | "hip" | "cog" | "c_hips" => return (Some(1), "exact"),
        "spine" | "spine0" | "spine_01" | "spine1_base" | "abdomen" | "waist" => {
            return (Some(2), "exact")
        }
        "spine1" | "spine2" | "spine_02" | "spine_03" | "chest" | "upperchest" | "torso"
        | "ribcage" | "c_chest" => return (Some(3), "exact"),
        "neck" | "neck1" | "neck_01" | "c_neck" => return (Some(4), "exact"),
        "head" | "headtop_end" | "c_head" => return (Some(5), "exact"),
        "jaw" | "chin" => return (Some(8), "exact"),
        "belly" | "stomach" => return (Some(201), "exact"),
        _ => {}
    }

    // Check limbs FIRST (so substrings like "for[ear]m" never collide with "ear"!)
    if let Some(sd) = side {
        // Clavicle / Shoulder
        if compact.contains("clavicle") || compact.contains("shoulder") || compact.contains("collar")
        {
            return (Some(if sd == 'r' { 21 } else { 31 }), "high");
        }
        // Fingers / Thumb / Index / Middle / Ring / Pinky
        if compact.contains("finger")
            || compact.contains("thumb")
            || compact.contains("index")
            || compact.contains("middle")
            || compact.contains("ring")
            || compact.contains("pinky")
            || compact.contains("little")
        {
            let is_tip = compact.contains("01")
                || compact.contains("2")
                || compact.contains("3")
                || compact.contains("tip")
                || compact.contains("distal");
            let bid = match (sd, is_tip) {
                ('r', false) => 25,
                ('r', true) => 26,
                (_, false) => 35,
                (_, true) => 36,
            };
            return (Some(bid), "high");
        }
        // Hand / Wrist
        if compact.contains("hand") || compact.contains("wrist") || compact.contains("palm") {
            return (Some(if sd == 'r' { 24 } else { 34 }), "high");
        }
        // Forearm / LowerArm / Elbow
        if compact.contains("forearm")
            || compact.contains("lowerarm")
            || compact.contains("elbow")
            || compact.contains("lowarm")
        {
            return (Some(if sd == 'r' { 23 } else { 33 }), "high");
        }
        // UpperArm / Arm / Bicep
        if compact.contains("upperarm")
            || compact.contains("uparm")
            || compact.contains("bicep")
            || compact.contains("arm")
        {
            return (Some(if sd == 'r' { 22 } else { 32 }), "high");
        }
        // Toe / Ball
        if compact.contains("toe") || compact.contains("ball") {
            return (Some(if sd == 'l' { 44 } else { 54 }), "high");
        }
        // Foot / Ankle
        if compact.contains("foot") || compact.contains("ankle") || compact.contains("heel") {
            return (Some(if sd == 'l' { 43 } else { 53 }), "high");
        }
        // Thigh / UpLeg / UpperLeg (check before generic "leg"!)
        if compact.contains("thigh")
            || compact.contains("upleg")
            || compact.contains("upperleg")
        {
            return (Some(if sd == 'l' { 41 } else { 51 }), "high");
        }
        // Calf / Shin / LowerLeg / Knee / Mixamo "LeftLeg"
        if compact.contains("calf")
            || compact.contains("shin")
            || compact.contains("lowerleg")
            || compact.contains("knee")
            || compact.contains("leg")
        {
            return (Some(if sd == 'l' { 42 } else { 52 }), "high");
        }
    }

    // Axial / torso / head / face bones
    if compact.contains("root") && !compact.contains("foot") {
        return (Some(0), "high");
    }
    if compact.contains("pelvis") || compact.contains("hip") {
        return (Some(1), "high");
    }
    if compact.contains("belly") || compact.contains("stomach") {
        return (Some(201), "high");
    }
    if compact.contains("breast") || compact.contains("pec") {
        return match side {
            Some('l') => (Some(302), "high"),
            Some('r') => (Some(301), "high"),
            _ => (Some(3), "fallback"),
        };
    }
    if compact.contains("brow") || compact.contains("eyebrow") {
        return match side {
            Some('l') => (Some(6), "high"),
            Some('r') => (Some(7), "high"),
            _ => (Some(5), "fallback"),
        };
    }
    if compact.contains("jaw") || compact.contains("mouth") || compact.contains("chin") {
        return (Some(8), "high");
    }
    if compact.contains("head")
        || compact.contains("eye")
        || compact.contains("hair")
        || compact.contains("nose")
        || compact.contains("face")
        || compact.contains("hat")
        || compact.contains("helmet")
        || s.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| t == "ear")
    {
        return (Some(5), "high");
    }
    if compact.contains("neck") {
        return (Some(4), "high");
    }
    if compact.contains("chest")
        || compact.contains("upperchest")
        || compact.contains("spine2")
        || compact.contains("spine02")
        || compact.contains("spine03")
        || compact.contains("spine1")
        || compact.contains("torso")
    {
        return (Some(3), "high");
    }
    if compact.contains("spine") || compact.contains("abdomen") || compact.contains("waist") {
        return (Some(2), "high");
    }

    (None, "unmapped")
}

// =========================================================================
// 3. NATIVE GLB / GLTF 2.0 BINARY PARSER
// =========================================================================

fn decode_base64(input: &str) -> RwResult<Vec<u8>> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err(RwError::InvalidFormat("Base64 inválido em URI glTF.".into()));
    }
    let val = |c: u8| -> RwResult<u8> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(RwError::InvalidFormat("Caractere base64 inválido.".into())),
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

fn gltf_accessor_slice<'a>(
    gltf: &Value,
    buffers: &'a [Vec<u8>],
    acc_idx: usize,
) -> Option<(&'a [u8], usize, usize, u32, &'static str)> {
    let acc = gltf.get("accessors")?.get(acc_idx)?;
    let bv_idx = acc.get("bufferView")?.as_u64()? as usize;
    let bv = gltf.get("bufferViews")?.get(bv_idx)?;
    let buf_idx = bv.get("buffer")?.as_u64()? as usize;
    let buf = buffers.get(buf_idx)?;
    let bv_off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let count = acc.get("count")?.as_u64()? as usize;
    let comp_type = acc.get("componentType")?.as_u64()? as u32;
    let type_str = match acc.get("type")?.as_str()? {
        "SCALAR" => "SCALAR",
        "VEC2" => "VEC2",
        "VEC3" => "VEC3",
        "VEC4" => "VEC4",
        "MAT4" => "MAT4",
        _ => return None,
    };
    let comps: usize = match type_str {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        _ => 1,
    };
    let comp_size: usize = match comp_type {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return None,
    };
    let elem_size = comps * comp_size;
    let stride = bv
        .get("byteStride")
        .and_then(|v| v.as_u64())
        .map(|s| s as usize)
        .unwrap_or(elem_size);
    let start = bv_off + acc_off;
    if start > buf.len() {
        return None;
    }
    Some((&buf[start..], count, stride, comp_type, type_str))
}

fn read_f32_le(s: &[u8], off: usize) -> f32 {
    if off + 4 <= s.len() {
        f32::from_le_bytes([s[off], s[off + 1], s[off + 2], s[off + 3]])
    } else {
        0.0
    }
}

fn read_u16_le(s: &[u8], off: usize) -> u16 {
    if off + 2 <= s.len() {
        u16::from_le_bytes([s[off], s[off + 1]])
    } else {
        0
    }
}

fn read_u32_le(s: &[u8], off: usize) -> u32 {
    if off + 4 <= s.len() {
        u32::from_le_bytes([s[off], s[off + 1], s[off + 2], s[off + 3]])
    } else {
        0
    }
}

fn gltf_read_vec3(gltf: &Value, buffers: &[Vec<u8>], acc_idx: usize) -> Vec<[f32; 3]> {
    let Some((slice, count, stride, comp, _)) = gltf_accessor_slice(gltf, buffers, acc_idx) else {
        return Vec::new();
    };
    if comp != 5126 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = i * stride;
        out.push([
            read_f32_le(slice, o),
            read_f32_le(slice, o + 4),
            read_f32_le(slice, o + 8),
        ]);
    }
    out
}

fn gltf_read_vec2(gltf: &Value, buffers: &[Vec<u8>], acc_idx: usize) -> Vec<[f32; 2]> {
    let Some((slice, count, stride, comp, _)) = gltf_accessor_slice(gltf, buffers, acc_idx) else {
        return Vec::new();
    };
    if comp != 5126 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = i * stride;
        out.push([read_f32_le(slice, o), read_f32_le(slice, o + 4)]);
    }
    out
}

fn gltf_read_indices(gltf: &Value, buffers: &[Vec<u8>], acc_idx: usize) -> Vec<u32> {
    let Some((slice, count, stride, comp, _)) = gltf_accessor_slice(gltf, buffers, acc_idx) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = i * stride;
        let v = match comp {
            5121 => slice.get(o).copied().unwrap_or(0) as u32,
            5123 => read_u16_le(slice, o) as u32,
            5125 => read_u32_le(slice, o),
            _ => 0,
        };
        out.push(v);
    }
    out
}

fn gltf_read_joints4(gltf: &Value, buffers: &[Vec<u8>], acc_idx: usize) -> Vec<[u16; 4]> {
    let Some((slice, count, stride, comp, _)) = gltf_accessor_slice(gltf, buffers, acc_idx) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = i * stride;
        let j = match comp {
            5121 => [
                slice.get(o).copied().unwrap_or(0) as u16,
                slice.get(o + 1).copied().unwrap_or(0) as u16,
                slice.get(o + 2).copied().unwrap_or(0) as u16,
                slice.get(o + 3).copied().unwrap_or(0) as u16,
            ],
            5123 => [
                read_u16_le(slice, o),
                read_u16_le(slice, o + 2),
                read_u16_le(slice, o + 4),
                read_u16_le(slice, o + 6),
            ],
            _ => [0, 0, 0, 0],
        };
        out.push(j);
    }
    out
}

fn gltf_read_weights4(gltf: &Value, buffers: &[Vec<u8>], acc_idx: usize) -> Vec<[f32; 4]> {
    let Some((slice, count, stride, comp, _)) = gltf_accessor_slice(gltf, buffers, acc_idx) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = i * stride;
        let w = match comp {
            5126 => [
                read_f32_le(slice, o),
                read_f32_le(slice, o + 4),
                read_f32_le(slice, o + 8),
                read_f32_le(slice, o + 12),
            ],
            5121 => [
                slice.get(o).copied().unwrap_or(0) as f32 / 255.0,
                slice.get(o + 1).copied().unwrap_or(0) as f32 / 255.0,
                slice.get(o + 2).copied().unwrap_or(0) as f32 / 255.0,
                slice.get(o + 3).copied().unwrap_or(0) as f32 / 255.0,
            ],
            5123 => [
                read_u16_le(slice, o) as f32 / 65535.0,
                read_u16_le(slice, o + 2) as f32 / 65535.0,
                read_u16_le(slice, o + 4) as f32 / 65535.0,
                read_u16_le(slice, o + 6) as f32 / 65535.0,
            ],
            _ => [1.0, 0.0, 0.0, 0.0],
        };
        out.push(w);
    }
    out
}

fn gltf_node_local_mat4(node: &Value) -> [f32; 16] {
    // glTF stores column-major matrices; RenderWare row-major is identical memory layout when
    // glTF translation is in [12..14] and we multiply as row-vectors `v' = v * M`!
    if let Some(arr) = node.get("matrix").and_then(|v| v.as_array()) {
        if arr.len() == 16 {
            let mut m = [0.0f32; 16];
            for i in 0..16 {
                m[i] = arr[i].as_f64().unwrap_or(0.0) as f32;
            }
            m[3] = 0.0;
            m[7] = 0.0;
            m[11] = 0.0;
            m[15] = 1.0;
            return m;
        }
    }
    let t = node
        .get("translation")
        .and_then(|v| v.as_array())
        .map(|a| {
            [
                a.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
            ]
        })
        .unwrap_or([0.0, 0.0, 0.0]);
    let s = node
        .get("scale")
        .and_then(|v| v.as_array())
        .map(|a| {
            [
                a.first().and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                a.get(1).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
                a.get(2).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
            ]
        })
        .unwrap_or([1.0, 1.0, 1.0]);
    let q = node
        .get("rotation")
        .and_then(|v| v.as_array())
        .map(|a| {
            [
                a.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                a.get(3).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32,
            ]
        })
        .unwrap_or([0.0, 0.0, 0.0, 1.0]);

    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;

    // Row-major basis rows scaled by s (matches glTF column-major TRS layout)
    [
        (1.0 - 2.0 * (yy + zz)) * s[0],
        (2.0 * (xy + wz)) * s[0],
        (2.0 * (xz - wy)) * s[0],
        0.0,
        (2.0 * (xy - wz)) * s[1],
        (1.0 - 2.0 * (xx + zz)) * s[1],
        (2.0 * (yz + wx)) * s[1],
        0.0,
        (2.0 * (xz + wy)) * s[2],
        (2.0 * (yz - wx)) * s[2],
        (1.0 - 2.0 * (xx + yy)) * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

fn parse_gltf_document(
    gltf: &Value,
    buffers: Vec<Vec<u8>>,
    base_dir: Option<&Path>,
    source_format: &str,
) -> RwResult<ExternalCharacterAsset> {
    let nodes = gltf
        .get("nodes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let n_nodes = nodes.len();
    let mut node_parent: Vec<Option<usize>> = vec![None; n_nodes];
    for (ni, n) in nodes.iter().enumerate() {
        if let Some(children) = n.get("children").and_then(|v| v.as_array()) {
            for ch in children {
                if let Some(ci) = ch.as_u64().map(|x| x as usize) {
                    if ci < n_nodes {
                        node_parent[ci] = Some(ni);
                    }
                }
            }
        }
    }

    // Compute world matrices for all nodes
    let mut node_worlds: Vec<[f32; 16]> = vec![mat4_identity(); n_nodes];
    let mut visited = vec![false; n_nodes];
    fn compute_nw(
        idx: usize,
        nodes: &[Value],
        parents: &[Option<usize>],
        worlds: &mut [[f32; 16]],
        vis: &mut [bool],
        depth: usize,
    ) -> [f32; 16] {
        if vis[idx] {
            return worlds[idx];
        }
        let loc = gltf_node_local_mat4(&nodes[idx]);
        let w = if let Some(p) = parents[idx] {
            if p != idx && depth < 64 {
                let pw = compute_nw(p, nodes, parents, worlds, vis, depth + 1);
                mat4_mul(&loc, &pw)
            } else {
                loc
            }
        } else {
            loc
        };
        worlds[idx] = w;
        vis[idx] = true;
        w
    }
    for i in 0..n_nodes {
        compute_nw(i, &nodes, &node_parent, &mut node_worlds, &mut visited, 0);
    }

    // Extract primary skin joints (if present)
    let mut joints: Vec<ExternalJointInfo> = Vec::new();
    let mut node_to_joint: HashMap<usize, usize> = HashMap::new();
    if let Some(skin0) = gltf.get("skins").and_then(|v| v.as_array()).and_then(|a| a.first()) {
        if let Some(jarr) = skin0.get("joints").and_then(|v| v.as_array()) {
            for (ji, jv) in jarr.iter().enumerate() {
                if let Some(ni) = jv.as_u64().map(|x| x as usize) {
                    node_to_joint.insert(ni, ji);
                }
            }
            for (ji, jv) in jarr.iter().enumerate() {
                let ni = jv.as_u64().unwrap_or(0) as usize;
                let name = nodes
                    .get(ni)
                    .and_then(|n| n.get("name"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("joint_{ji}"));
                let mut cur_p = node_parent.get(ni).copied().flatten();
                let mut parent_joint = None;
                let mut hops = 0;
                while let Some(p) = cur_p {
                    if let Some(&pji) = node_to_joint.get(&p) {
                        parent_joint = Some(pji);
                        break;
                    }
                    cur_p = node_parent.get(p).copied().flatten();
                    hops += 1;
                    if hops > 32 {
                        break;
                    }
                }
                let wp = node_worlds
                    .get(ni)
                    .map(|m| [m[12], m[13], m[14]])
                    .unwrap_or([0.0, 0.0, 0.0]);
                let (bid, conf) = map_bone_name_to_gta_sa(&name);
                joints.push(ExternalJointInfo {
                    joint_index: ji,
                    node_index: ni,
                    name,
                    parent_joint_index: parent_joint,
                    world_position: wp,
                    suggested_gta_bone_id: bid,
                    suggested_gta_bone_name: bid.and_then(canonical_bone_name).map(|s| s.to_string()),
                    confidence: conf.to_string(),
                });
            }
        }
    }

    // Extract embedded / referenced images as RGBA textures
    let mut image_idx_to_tex_name: HashMap<usize, String> = HashMap::new();
    let mut textures: Vec<ExtractedTextureRgba> = Vec::new();
    if let Some(images) = gltf.get("images").and_then(|v| v.as_array()) {
        let mut used_names = HashSet::new();
        for (ii, img) in images.iter().enumerate() {
            let raw_bytes: Option<Vec<u8>> = if let Some(bv_idx) =
                img.get("bufferView").and_then(|v| v.as_u64()).map(|x| x as usize)
            {
                gltf.get("bufferViews")
                    .and_then(|v| v.get(bv_idx))
                    .and_then(|bv| {
                        let bi = bv.get("buffer")?.as_u64()? as usize;
                        let off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                        let len = bv.get("byteLength")?.as_u64()? as usize;
                        buffers.get(bi)?.get(off..off + len).map(|s| s.to_vec())
                    })
            } else if let Some(uri) = img.get("uri").and_then(|v| v.as_str()) {
                if let Some(comma) = uri.find(',') {
                    if uri[..comma].contains("base64") {
                        decode_base64(&uri[comma + 1..]).ok()
                    } else {
                        None
                    }
                } else if let Some(bd) = base_dir {
                    fs::read(bd.join(uri)).ok()
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(bytes) = raw_bytes {
                if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                    let rgba_img = dyn_img.to_rgba8();
                    let (w, h) = rgba_img.dimensions();
                    let rgba = rgba_img.into_raw();
                    let has_alpha = rgba_has_transparency(&rgba);
                    let raw_name = img
                        .get("name")
                        .and_then(|v| v.as_str())
                        .or_else(|| {
                            img.get("uri")
                                .and_then(|v| v.as_str())
                                .filter(|u| !u.starts_with("data:"))
                                .and_then(|u| Path::new(u).file_stem().and_then(|s| s.to_str()))
                        })
                        .unwrap_or("");
                    let mut tname = sanitize_tex_name(raw_name, ii);
                    if !used_names.insert(tname.clone()) {
                        tname = format!("{}_{ii}", &tname[..tname.len().min(26)]);
                        used_names.insert(tname.clone());
                    }
                    image_idx_to_tex_name.insert(ii, tname.clone());
                    textures.push(ExtractedTextureRgba {
                        name: tname,
                        width: w,
                        height: h,
                        has_alpha,
                        rgba,
                    });
                }
            }
        }
    }

    // Parse materials
    let gltf_textures = gltf
        .get("textures")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut materials: Vec<ExtMaterial> = Vec::new();
    if let Some(mats) = gltf.get("materials").and_then(|v| v.as_array()) {
        for (mi, m) in mats.iter().enumerate() {
            let mname = m
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("mat_{mi}"));
            let pbr = m.get("pbrMetallicRoughness");
            let mut color = [255u8; 4];
            if let Some(bcf) = pbr
                .and_then(|p| p.get("baseColorFactor"))
                .and_then(|v| v.as_array())
            {
                for k in 0..4 {
                    if let Some(fv) = bcf.get(k).and_then(|x| x.as_f64()) {
                        color[k] = (fv.clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                }
            }
            let diff_tex = pbr
                .and_then(|p| p.get("baseColorTexture"))
                .and_then(|t| t.get("index"))
                .and_then(|v| v.as_u64())
                .and_then(|ti| gltf_textures.get(ti as usize))
                .and_then(|gt| gt.get("source"))
                .and_then(|v| v.as_u64())
                .and_then(|si| image_idx_to_tex_name.get(&(si as usize)).cloned());
            materials.push(ExtMaterial {
                name: mname,
                color,
                diffuse_texture: diff_tex,
            });
        }
    }
    if materials.is_empty() {
        materials.push(ExtMaterial {
            name: "default".into(),
            color: [255, 255, 255, 255],
            diffuse_texture: textures.first().map(|t| t.name.clone()),
        });
    }

    // Read all mesh primitives (applying node world transform for non-skinned meshes)
    let meshes = gltf
        .get("meshes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    // Pair (mesh_index, node_world_matrix_if_not_skinned)
    let mut mesh_instances: Vec<(usize, Option<[f32; 16]>)> = Vec::new();
    for (ni, n) in nodes.iter().enumerate() {
        if let Some(mi) = n.get("mesh").and_then(|v| v.as_u64()).map(|x| x as usize) {
            let is_skinned_node = n.get("skin").is_some();
            mesh_instances.push((mi, if is_skinned_node { None } else { Some(node_worlds[ni]) }));
        }
    }
    if mesh_instances.is_empty() {
        for mi in 0..meshes.len() {
            mesh_instances.push((mi, None));
        }
    }

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut vertex_joints: Vec<[u16; 4]> = Vec::new();
    let mut vertex_weights: Vec<[f32; 4]> = Vec::new();
    let mut splits_by_mat: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    let mut any_skin_weights = false;

    for (mesh_idx, world_opt) in mesh_instances {
        let Some(mesh) = meshes.get(mesh_idx) else { continue };
        let Some(prims) = mesh.get("primitives").and_then(|v| v.as_array()) else {
            continue;
        };
        for prim in prims {
            let mode = prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4);
            if mode != 4 {
                continue; // only TRIANGLES
            }
            let Some(attrs) = prim.get("attributes") else { continue };
            let Some(pos_acc) = attrs.get("POSITION").and_then(|v| v.as_u64()).map(|x| x as usize) else {
                continue;
            };
            let mut p_vec = gltf_read_vec3(gltf, &buffers, pos_acc);
            if p_vec.is_empty() {
                continue;
            }
            let nv = p_vec.len();
            let mut n_vec = attrs
                .get("NORMAL")
                .and_then(|v| v.as_u64())
                .map(|x| gltf_read_vec3(gltf, &buffers, x as usize))
                .unwrap_or_default();
            if n_vec.len() != nv {
                n_vec = vec![[0.0, 1.0, 0.0]; nv];
            }
            let mut uv_vec = attrs
                .get("TEXCOORD_0")
                .and_then(|v| v.as_u64())
                .map(|x| gltf_read_vec2(gltf, &buffers, x as usize))
                .unwrap_or_default();
            if uv_vec.len() != nv {
                uv_vec = vec![[0.0, 0.0]; nv];
            }

            let j_vec = attrs
                .get("JOINTS_0")
                .and_then(|v| v.as_u64())
                .map(|x| gltf_read_joints4(gltf, &buffers, x as usize))
                .unwrap_or_default();
            let w_vec = attrs
                .get("WEIGHTS_0")
                .and_then(|v| v.as_u64())
                .map(|x| gltf_read_weights4(gltf, &buffers, x as usize))
                .unwrap_or_default();

            if let Some(wm) = world_opt {
                for p in &mut p_vec {
                    *p = [
                        p[0] * wm[0] + p[1] * wm[4] + p[2] * wm[8] + wm[12],
                        p[0] * wm[1] + p[1] * wm[5] + p[2] * wm[9] + wm[13],
                        p[0] * wm[2] + p[1] * wm[6] + p[2] * wm[10] + wm[14],
                    ];
                }
                for n in &mut n_vec {
                    let nx = n[0] * wm[0] + n[1] * wm[4] + n[2] * wm[8];
                    let ny = n[0] * wm[1] + n[1] * wm[5] + n[2] * wm[9];
                    let nz = n[0] * wm[2] + n[1] * wm[6] + n[2] * wm[10];
                    let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
                    *n = [nx / len, ny / len, nz / len];
                }
            }

            let base_v = positions.len() as u32;
            positions.extend_from_slice(&p_vec);
            normals.extend_from_slice(&n_vec);
            uvs.extend_from_slice(&uv_vec);

            if j_vec.len() == nv && w_vec.len() == nv {
                any_skin_weights = true;
                vertex_joints.extend_from_slice(&j_vec);
                vertex_weights.extend_from_slice(&w_vec);
            } else {
                vertex_joints.extend(std::iter::repeat([0u16; 4]).take(nv));
                vertex_weights.extend(std::iter::repeat([1.0f32, 0.0, 0.0, 0.0]).take(nv));
            }

            let mat_idx = prim
                .get("material")
                .and_then(|v| v.as_u64())
                .map(|x| (x as usize).min(materials.len().saturating_sub(1)))
                .unwrap_or(0);

            let idxs: Vec<u32> = if let Some(ia) = prim.get("indices").and_then(|v| v.as_u64()) {
                gltf_read_indices(gltf, &buffers, ia as usize)
            } else {
                (0..nv as u32).collect()
            };
            let entry = splits_by_mat.entry(mat_idx).or_default();
            for tri in idxs.chunks_exact(3) {
                entry.push(base_v + tri[0]);
                entry.push(base_v + tri[1]);
                entry.push(base_v + tri[2]);
            }
        }
    }

    if positions.is_empty() {
        return Err(RwError::InvalidFormat(
            "Arquivo glTF/GLB não contém nenhuma malha 3D válida.".into(),
        ));
    }

    if !any_skin_weights {
        vertex_joints.clear();
        vertex_weights.clear();
    }

    let joint_names: Vec<String> = joints.iter().map(|j| j.name.clone()).collect();
    let detected_convention = detect_skeleton_convention(&joint_names);

    let splits = splits_by_mat
        .into_iter()
        .filter(|(_, idx)| !idx.is_empty())
        .map(|(material_index, indices)| ExtMaterialSplit {
            material_index,
            indices,
        })
        .collect();

    Ok(ExternalCharacterAsset {
        source_format: source_format.to_string(),
        detected_convention,
        is_y_up_native: true,
        positions,
        normals,
        uvs,
        splits,
        materials,
        joints,
        vertex_joints,
        vertex_weights,
        textures,
    })
}

/// Parse a binary `.glb` (glTF 2.0) byte buffer.
pub fn parse_glb_bytes(bytes: &[u8]) -> RwResult<ExternalCharacterAsset> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err(RwError::InvalidFormat(
            "Cabeçalho GLB inválido (esperado magic 'glTF').".into(),
        ));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err(RwError::InvalidFormat(format!(
            "Versão GLB não suportada: {version} (esperado glTF 2.0)."
        )));
    }

    let mut pos = 12usize;
    let mut json_chunk: Option<&[u8]> = None;
    let mut bin_chunk: Option<Vec<u8>> = None;

    while pos + 8 <= bytes.len() {
        let chunk_len = u32::from_le_bytes([
            bytes[pos],
            bytes[pos + 1],
            bytes[pos + 2],
            bytes[pos + 3],
        ]) as usize;
        let chunk_type = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]);
        pos += 8;
        if pos + chunk_len > bytes.len() {
            break;
        }
        let payload = &bytes[pos..pos + chunk_len];
        match chunk_type {
            0x4E4F_534A => json_chunk = Some(payload), // "JSON"
            0x004E_4942 => bin_chunk = Some(payload.to_vec()), // "BIN\0"
            _ => {}
        }
        pos += chunk_len;
    }

    let json_bytes = json_chunk.ok_or_else(|| {
        RwError::InvalidFormat("Chunk JSON não encontrado dentro do arquivo .GLB.".into())
    })?;
    let gltf: Value = serde_json::from_slice(json_bytes)
        .map_err(|e| RwError::InvalidFormat(format!("JSON inválido no .GLB: {e}")))?;

    let mut buffers = Vec::new();
    if let Some(bin) = bin_chunk {
        buffers.push(bin);
    }
    parse_gltf_document(&gltf, buffers, None, "glb")
}

/// Parse a JSON `.gltf` file along with its external `.bin` or data-URI buffers.
pub fn parse_gltf_file(path: &Path) -> RwResult<ExternalCharacterAsset> {
    let text = fs::read_to_string(path)
        .map_err(|e| RwError::InvalidFormat(format!("Falha ao ler '{}': {e}", path.display())))?;
    let gltf: Value = serde_json::from_str(&text)
        .map_err(|e| RwError::InvalidFormat(format!("JSON inválido no .gltf: {e}")))?;
    let base_dir = path.parent();
    let mut buffers = Vec::new();
    if let Some(bufs) = gltf.get("buffers").and_then(|v| v.as_array()) {
        for b in bufs {
            if let Some(uri) = b.get("uri").and_then(|v| v.as_str()) {
                if let Some(comma) = uri.find(',') {
                    if uri[..comma].contains("base64") {
                        buffers.push(decode_base64(&uri[comma + 1..])?);
                        continue;
                    }
                }
                if let Some(bd) = base_dir {
                    let bp = bd.join(uri);
                    let raw = fs::read(&bp).map_err(|e| {
                        RwError::InvalidFormat(format!(
                            "Falha ao ler buffer externo '{}': {e}",
                            bp.display()
                        ))
                    })?;
                    buffers.push(raw);
                }
            }
        }
    }
    parse_gltf_document(&gltf, buffers, base_dir, "gltf")
}

/// Parse an existing `.dff` into an `ExternalCharacterAsset` so any GTA SA ped or mod DFF
/// can be overlaid onto another GTA SA ped's skeleton!
pub fn parse_dff_as_external_character(dff_bytes: &[u8]) -> RwResult<ExternalCharacterAsset> {
    let clump = parse_dff(dff_bytes)?;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut vertex_joints = Vec::new();
    let mut vertex_weights = Vec::new();
    let mut materials = Vec::new();
    let mut splits = Vec::new();

    let bone_parents = derive_hanim_bone_parents(&clump.bone_hierarchy);
    let mut joints = Vec::new();
    for (i, b) in clump.bone_hierarchy.iter().enumerate() {
        let wp = clump
            .geometries
            .iter()
            .find_map(|g| g.skin.as_ref())
            .and_then(|sk| {
                if (i + 1) * 16 <= sk.inverse_bind_matrices.len() {
                    let mut inv = [0.0f32; 16];
                    inv.copy_from_slice(&sk.inverse_bind_matrices[i * 16..(i + 1) * 16]);
                    let w = mat4_invert_affine(&inv);
                    Some([w[12], w[13], w[14]])
                } else {
                    None
                }
            })
            .unwrap_or([0.0, 0.0, 0.0]);
        let cname = canonical_bone_name(b.bone_id).map(|s| s.to_string());
        joints.push(ExternalJointInfo {
            joint_index: i,
            node_index: b.frame_index.unwrap_or(i),
            name: b
                .frame_name
                .clone()
                .or_else(|| cname.clone())
                .unwrap_or_else(|| format!("bone_{i}")),
            parent_joint_index: bone_parents
                .get(i)
                .copied()
                .filter(|&p| p >= 0)
                .map(|p| p as usize),
            world_position: wp,
            suggested_gta_bone_id: Some(b.bone_id),
            suggested_gta_bone_name: cname,
            confidence: "exact".to_string(),
        });
    }

    let mut any_skin = false;
    for g in &clump.geometries {
        let base_v = positions.len() as u32;
        let base_m = materials.len();
        let nv = g.positions.len() / 3;
        for i in 0..nv {
            positions.push([
                g.positions[i * 3],
                g.positions[i * 3 + 1],
                g.positions[i * 3 + 2],
            ]);
            if i * 3 + 2 < g.normals.len() {
                normals.push([g.normals[i * 3], g.normals[i * 3 + 1], g.normals[i * 3 + 2]]);
            } else {
                normals.push([0.0, 0.0, 1.0]);
            }
            if i * 2 + 1 < g.uvs.len() {
                uvs.push([g.uvs[i * 2], g.uvs[i * 2 + 1]]);
            } else {
                uvs.push([0.0, 0.0]);
            }
            if let Some(ref sk) = g.skin {
                any_skin = true;
                vertex_joints.push([
                    sk.bone_indices.get(i * 4).copied().unwrap_or(0) as u16,
                    sk.bone_indices.get(i * 4 + 1).copied().unwrap_or(0) as u16,
                    sk.bone_indices.get(i * 4 + 2).copied().unwrap_or(0) as u16,
                    sk.bone_indices.get(i * 4 + 3).copied().unwrap_or(0) as u16,
                ]);
                vertex_weights.push([
                    sk.bone_weights.get(i * 4).copied().unwrap_or(0.0),
                    sk.bone_weights.get(i * 4 + 1).copied().unwrap_or(0.0),
                    sk.bone_weights.get(i * 4 + 2).copied().unwrap_or(0.0),
                    sk.bone_weights.get(i * 4 + 3).copied().unwrap_or(0.0),
                ]);
            } else {
                vertex_joints.push([0; 4]);
                vertex_weights.push([1.0, 0.0, 0.0, 0.0]);
            }
        }
        for (mi, m) in g.materials.iter().enumerate() {
            materials.push(ExtMaterial {
                name: m
                    .diffuse_texture
                    .clone()
                    .unwrap_or_else(|| format!("dff_mat_{mi}")),
                color: m.color,
                diffuse_texture: m.diffuse_texture.clone(),
            });
        }
        for sp in &g.splits {
            splits.push(ExtMaterialSplit {
                material_index: base_m + sp.material_index,
                indices: sp.indices.iter().map(|&idx| base_v + idx).collect(),
            });
        }
    }

    if !any_skin {
        vertex_joints.clear();
        vertex_weights.clear();
    }

    Ok(ExternalCharacterAsset {
        source_format: "dff".to_string(),
        detected_convention: if joints.is_empty() {
            "Sem Esqueleto".into()
        } else {
            "GTA SA Native".into()
        },
        is_y_up_native: false,
        positions,
        normals,
        uvs,
        splits,
        materials,
        joints,
        vertex_joints,
        vertex_weights,
        textures: Vec::new(),
    })
}

/// Parse a Wavefront `.obj` (+ sibling `.mtl`) into an `ExternalCharacterAsset`.
pub fn parse_obj_as_external_character(path: &Path) -> RwResult<ExternalCharacterAsset> {
    let obj_text = fs::read_to_string(path)
        .map_err(|e| RwError::InvalidFormat(format!("Falha ao ler OBJ '{}': {e}", path.display())))?;
    let mut raw_v: Vec<[f32; 3]> = Vec::new();
    let mut raw_vt: Vec<[f32; 2]> = Vec::new();
    let mut raw_vn: Vec<[f32; 3]> = Vec::new();

    // Parse optional sibling .mtl
    let mut mtl_colors: HashMap<String, ([u8; 4], Option<String>)> = HashMap::new();
    let mut textures: Vec<ExtractedTextureRgba> = Vec::new();
    let mtl_path = path.with_extension("mtl");
    if let Ok(mtl_text) = fs::read_to_string(&mtl_path) {
        let mut cur_m: Option<String> = None;
        let mut cur_col = [255u8; 4];
        let mut cur_tex: Option<String> = None;
        let mut loaded_tex = HashSet::new();
        for line in mtl_text.lines() {
            let l = line.trim();
            let mut parts = l.split_whitespace();
            let Some(k) = parts.next() else { continue };
            match k {
                "newmtl" => {
                    if let Some(prev) = cur_m.take() {
                        mtl_colors.insert(prev, (cur_col, cur_tex.take()));
                    }
                    cur_m = parts.next().map(|s| s.to_string());
                    cur_col = [255; 4];
                    cur_tex = None;
                }
                "Kd" => {
                    let r = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                    let g = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                    let b = parts.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                    cur_col[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                    cur_col[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
                    cur_col[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                "map_Kd" => {
                    if let Some(rel) = parts.last() {
                        let stem = Path::new(rel)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(rel);
                        let tname = sanitize_tex_name(stem, textures.len());
                        cur_tex = Some(tname.clone());
                        if loaded_tex.insert(tname.clone()) {
                            if let Some(parent) = path.parent() {
                                let img_p = parent.join(rel);
                                if let Ok(bytes) = fs::read(&img_p) {
                                    if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                                        let rgba_img = dyn_img.to_rgba8();
                                        let (w, h) = rgba_img.dimensions();
                                        let rgba = rgba_img.into_raw();
                                        let has_alpha = rgba_has_transparency(&rgba);
                                        textures.push(ExtractedTextureRgba {
                                            name: tname,
                                            width: w,
                                            height: h,
                                            has_alpha,
                                            rgba,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(prev) = cur_m {
            mtl_colors.insert(prev, (cur_col, cur_tex));
        }
    }

    let mut mat_names = vec!["default".to_string()];
    let mut mat_map: HashMap<String, usize> = HashMap::from([("default".to_string(), 0)]);
    let mut cur_mat = 0usize;
    let mut dedup: HashMap<(usize, Option<usize>, Option<usize>), u32> = HashMap::new();
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut normals = Vec::new();
    let mut tris_by_mat: BTreeMap<usize, Vec<u32>> = BTreeMap::new();

    let resolve = |idx: i32, len: usize| -> Option<usize> {
        if idx > 0 {
            let u = (idx - 1) as usize;
            if u < len { Some(u) } else { None }
        } else if idx < 0 {
            len.checked_sub((-idx) as usize)
        } else {
            None
        }
    };

    for line in obj_text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut parts = l.split_whitespace();
        let Some(tag) = parts.next() else { continue };
        match tag {
            "v" => {
                let x = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let y = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let z = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                raw_v.push([x, y, z]);
            }
            "vt" => {
                let u = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let v = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                raw_vt.push([u, 1.0 - v]);
            }
            "vn" => {
                let x = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let y = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let z = parts.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0);
                raw_vn.push([x, y, z]);
            }
            "usemtl" => {
                if let Some(mn) = parts.next() {
                    cur_mat = *mat_map.entry(mn.to_string()).or_insert_with(|| {
                        let id = mat_names.len();
                        mat_names.push(mn.to_string());
                        id
                    });
                }
            }
            "f" => {
                let mut fverts = Vec::new();
                for tok in parts {
                    let mut segs = tok.split('/');
                    let vi = segs
                        .next()
                        .and_then(|s| s.parse::<i32>().ok())
                        .and_then(|i| resolve(i, raw_v.len()));
                    let Some(vi) = vi else { continue };
                    let vti = segs
                        .next()
                        .and_then(|s| s.parse::<i32>().ok())
                        .and_then(|i| resolve(i, raw_vt.len()));
                    let vni = segs
                        .next()
                        .and_then(|s| s.parse::<i32>().ok())
                        .and_then(|i| resolve(i, raw_vn.len()));
                    let key = (vi, vti, vni);
                    let idx = *dedup.entry(key).or_insert_with(|| {
                        let id = positions.len() as u32;
                        positions.push(raw_v[vi]);
                        uvs.push(vti.map(|i| raw_vt[i]).unwrap_or([0.0, 0.0]));
                        normals.push(vni.map(|i| raw_vn[i]).unwrap_or([0.0, 0.0, 1.0]));
                        id
                    });
                    fverts.push(idx);
                }
                if fverts.len() >= 3 {
                    let entry = tris_by_mat.entry(cur_mat).or_default();
                    for i in 1..(fverts.len() - 1) {
                        entry.push(fverts[0]);
                        entry.push(fverts[i]);
                        entry.push(fverts[i + 1]);
                    }
                }
            }
            _ => {}
        }
    }

    if positions.is_empty() {
        return Err(RwError::InvalidFormat("OBJ sem vértices válidos.".into()));
    }

    let materials: Vec<ExtMaterial> = mat_names
        .into_iter()
        .map(|name| {
            let (color, diffuse_texture) = mtl_colors
                .get(&name)
                .cloned()
                .unwrap_or(([255, 255, 255, 255], None));
            ExtMaterial {
                name,
                color,
                diffuse_texture,
            }
        })
        .collect();
    let splits: Vec<ExtMaterialSplit> = tris_by_mat
        .into_iter()
        .filter(|(_, idx)| !idx.is_empty())
        .map(|(material_index, indices)| ExtMaterialSplit {
            material_index,
            indices,
        })
        .collect();

    Ok(ExternalCharacterAsset {
        source_format: "obj".to_string(),
        detected_convention: "Sem Esqueleto".to_string(),
        is_y_up_native: true,
        positions,
        normals,
        uvs,
        splits,
        materials,
        joints: Vec::new(),
        vertex_joints: Vec::new(),
        vertex_weights: Vec::new(),
        textures,
    })
}

/// Auto-detect and parse any supported 3D character file (`.glb`, `.gltf`, `.obj`, `.dff`).
pub fn parse_external_character_file(path: &Path) -> RwResult<ExternalCharacterAsset> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "glb" => {
            let bytes = fs::read(path).map_err(|e| {
                RwError::InvalidFormat(format!("Falha ao ler '{}': {e}", path.display()))
            })?;
            parse_glb_bytes(&bytes)
        }
        "gltf" => parse_gltf_file(path),
        "obj" => parse_obj_as_external_character(path),
        "dff" => {
            let bytes = fs::read(path).map_err(|e| {
                RwError::InvalidFormat(format!("Falha ao ler '{}': {e}", path.display()))
            })?;
            parse_dff_as_external_character(&bytes)
        }
        _ => Err(RwError::InvalidFormat(format!(
            "Formato 3D '.{ext}' não suportado. Use .glb, .gltf, .obj ou .dff."
        ))),
    }
}

pub fn inspect_external_character(asset: &ExternalCharacterAsset) -> ExternalCharacterInspection {
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for p in &asset.positions {
        for a in 0..3 {
            min_p[a] = min_p[a].min(p[a]);
            max_p[a] = max_p[a].max(p[a]);
        }
    }
    if !min_p[0].is_finite() {
        min_p = [0.0; 3];
        max_p = [0.0; 3];
    }
    let tri_count: usize = asset.splits.iter().map(|s| s.indices.len() / 3).sum();
    let mapped_joint_count = asset
        .joints
        .iter()
        .filter(|j| j.suggested_gta_bone_id.is_some())
        .count();

    ExternalCharacterInspection {
        source_format: asset.source_format.clone(),
        detected_convention: asset.detected_convention.clone(),
        is_y_up_native: asset.is_y_up_native,
        vertex_count: asset.positions.len(),
        triangle_count: tri_count,
        material_count: asset.materials.len(),
        material_names: asset.materials.iter().map(|m| m.name.clone()).collect(),
        has_skeleton: !asset.joints.is_empty() && !asset.vertex_weights.is_empty(),
        joint_count: asset.joints.len(),
        mapped_joint_count,
        joints: asset.joints.clone(),
        embedded_textures: asset
            .textures
            .iter()
            .map(|t| ExtractedTextureSummary {
                name: t.name.clone(),
                width: t.width,
                height: t.height,
                has_alpha: t.has_alpha,
            })
            .collect(),
        bounds_min: min_p,
        bounds_max: max_p,
    }
}

// =========================================================================
// 4. SKELETON CONVERSION & SKIN OVERLAY ENGINE (ONTO BASE GTA SA PED DFF)
// =========================================================================

fn rotate_euler_xyz(p: [f32; 3], deg: [f32; 3]) -> [f32; 3] {
    let (sx, cx) = deg[0].to_radians().sin_cos();
    let (sy, cy) = deg[1].to_radians().sin_cos();
    let (sz, cz) = deg[2].to_radians().sin_cos();
    let y1 = p[1] * cx - p[2] * sx;
    let z1 = p[1] * sx + p[2] * cx;
    let x1 = p[0];
    let x2 = x1 * cy + z1 * sy;
    let z2 = -x1 * sy + z1 * cy;
    let y2 = y1;
    [x2 * cz - y2 * sz, x2 * sz + y2 * cz, z2]
}

fn rotate_around_y_at_pivot(p: [f32; 3], pivot: [f32; 3], angle_rad: f32) -> [f32; 3] {
    let dx = p[0] - pivot[0];
    let dz = p[2] - pivot[2];
    let (s, c) = angle_rad.sin_cos();
    [pivot[0] + dx * c - dz * s, p[1], pivot[2] + dx * s + dz * c]
}

fn read_raw_frame_list_chunk(dff_bytes: &[u8]) -> RwResult<(u32, Vec<u8>)> {
    let mut r = RwReader::new(dff_bytes);
    let hdr = r.expect_chunk(chunk_id::CLUMP)?;
    let body = r.read_chunk_slice(hdr.chunk_size, true)?;
    let mut cr = RwReader::new(body);
    while cr.remaining() >= 12 {
        let sub = cr.read_chunk_header()?;
        let sb = cr.read_chunk_slice(sub.chunk_size, true)?;
        if sub.chunk_type == chunk_id::FRAME_LIST {
            return Ok((sub.rw_version_raw, sb.to_vec()));
        }
    }
    Err(RwError::InvalidFormat(
        "DFF base não possui FRAME_LIST válido.".into(),
    ))
}

fn extract_base_bone_worlds(base_clump: &DffClump) -> (Vec<[f32; 16]>, Vec<[f32; 16]>) {
    let mut invs = Vec::new();
    let mut worlds = Vec::new();
    if let Some(sk) = base_clump.geometries.iter().find_map(|g| g.skin.as_ref()) {
        for i in 0..sk.num_bones {
            let mut m = mat4_identity();
            if (i + 1) * 16 <= sk.inverse_bind_matrices.len() {
                m.copy_from_slice(&sk.inverse_bind_matrices[i * 16..(i + 1) * 16]);
            }
            m[3] = 0.0;
            m[7] = 0.0;
            m[11] = 0.0;
            m[15] = 1.0;
            worlds.push(mat4_invert_affine(&m));
            invs.push(m);
        }
    }
    (worlds, invs)
}

/// Transfer `SkinPLG` weights from the original GTA SA base ped mesh to a new overlaid skin mesh
/// by finding the K nearest vertices on the Rockstar base mesh and interpolating their exact weights!
fn transfer_weights_nearest_vertex(
    new_verts: &[[f32; 3]],
    base_clump: &DffClump,
    base_inv_binds: &[[f32; 16]],
) -> Option<DffSkinData> {
    let base_g = base_clump.geometries.iter().find(|g| g.skin.is_some())?;
    let base_sk = base_g.skin.as_ref()?;
    let b_nv = base_g.positions.len() / 3;
    if b_nv == 0 {
        return None;
    }
    let base_pos: Vec<[f32; 3]> = (0..b_nv)
        .map(|i| [base_g.positions[i * 3], base_g.positions[i * 3 + 1], base_g.positions[i * 3 + 2]])
        .collect();

    let mut bone_indices = Vec::with_capacity(new_verts.len() * 4);
    let mut bone_weights = Vec::with_capacity(new_verts.len() * 4);

    // K = 4 nearest base vertices with inverse-distance weighting
    for &p in new_verts {
        let mut best: [(usize, f32); 4] = [(0, f32::INFINITY); 4];
        for (bi, &bp) in base_pos.iter().enumerate() {
            let d2 = (p[0] - bp[0]).powi(2) + (p[1] - bp[1]).powi(2) + (p[2] - bp[2]).powi(2);
            if d2 < best[3].1 {
                best[3] = (bi, d2);
                // Maintain sorted order of 4 smallest distances
                for s in (1..4).rev() {
                    if best[s].1 < best[s - 1].1 {
                        best.swap(s, s - 1);
                    }
                }
            }
        }

        let mut acc: BTreeMap<u8, f32> = BTreeMap::new();
        for &(bvi, d2) in &best {
            if !d2.is_finite() {
                continue;
            }
            let w_v = 1.0 / (d2.sqrt() + 0.004).powi(2);
            let base = bvi * 4;
            for k in 0..4 {
                let bone_i = base_sk.bone_indices.get(base + k).copied().unwrap_or(0);
                let bw = base_sk.bone_weights.get(base + k).copied().unwrap_or(0.0);
                if bw > 1e-5 {
                    *acc.entry(bone_i).or_insert(0.0) += bw * w_v;
                }
            }
        }
        let mut pairs: Vec<(u8, f32)> = acc.into_iter().collect();
        pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        pairs.truncate(4);
        let sum: f32 = pairs.iter().map(|x| x.1).sum();
        let mut bi_out = [0u8; 4];
        let mut bw_out = [0.0f32; 4];
        if sum > 1e-6 {
            for (k, &(b, w)) in pairs.iter().enumerate() {
                bi_out[k] = b;
                bw_out[k] = w / sum;
            }
        } else {
            bw_out[0] = 1.0;
        }
        bone_indices.extend_from_slice(&bi_out);
        bone_weights.extend_from_slice(&bw_out);
    }

    let mut flat_inv = Vec::with_capacity(base_inv_binds.len() * 16);
    for m in base_inv_binds {
        flat_inv.extend_from_slice(m);
    }

    Some(DffSkinData {
        num_bones: base_sk.num_bones,
        max_weights_per_vertex: 4,
        bone_indices,
        bone_weights,
        inverse_bind_matrices: flat_inv,
    })
}

/// Convert an external rigged character's bone weights (`JOINTS_0`/`WEIGHTS_0`) onto the base GTA SA
/// ped's `HAnimPLG` bone indices via automatic name mapping + user overrides + parent inheritance!
fn transfer_weights_via_skeleton_map(
    asset: &ExternalCharacterAsset,
    base_clump: &DffClump,
    base_inv_binds: &[[f32; 16]],
    overrides: &HashMap<String, i32>,
) -> Option<(DffSkinData, usize)> {
    if asset.joints.is_empty() || asset.vertex_weights.len() != asset.positions.len() {
        return None;
    }

    // Build lookup: GTA SA bone_id -> bone_index in base_clump.bone_hierarchy
    let mut bone_id_to_base_idx: HashMap<i32, u8> = HashMap::new();
    for (idx, b) in base_clump.bone_hierarchy.iter().enumerate() {
        bone_id_to_base_idx.insert(b.bone_id, idx.min(255) as u8);
    }
    let pelvis_idx = bone_id_to_base_idx
        .get(&1)
        .or_else(|| bone_id_to_base_idx.get(&2))
        .copied()
        .unwrap_or(0);

    // Resolve each external joint -> base GTA SA bone_index (direct or inherited from parent!)
    let mut direct_map: Vec<Option<u8>> = Vec::with_capacity(asset.joints.len());
    let mut mapped_count = 0usize;
    for j in &asset.joints {
        let ov_bid = overrides
            .get(&j.name)
            .copied()
            .or_else(|| {
                let low = j.name.to_ascii_lowercase();
                overrides
                    .iter()
                    .find(|(k, _)| k.to_ascii_lowercase() == low)
                    .map(|(_, &v)| v)
            });
        let target_bid = ov_bid.or(j.suggested_gta_bone_id);
        let mapped_idx = target_bid.and_then(|bid| {
            bone_id_to_base_idx.get(&bid).copied().or_else(|| {
                // Fallback for optional GTA bones (e.g. Brow/Jaw -> Head, Fingers01 -> Fingers -> Hand)
                match bid {
                    6 | 7 | 8 => bone_id_to_base_idx.get(&5).copied(),
                    26 => bone_id_to_base_idx.get(&25).or_else(|| bone_id_to_base_idx.get(&24)).copied(),
                    25 => bone_id_to_base_idx.get(&24).copied(),
                    36 => bone_id_to_base_idx.get(&35).or_else(|| bone_id_to_base_idx.get(&34)).copied(),
                    35 => bone_id_to_base_idx.get(&34).copied(),
                    201 | 301 | 302 => bone_id_to_base_idx.get(&3).or_else(|| bone_id_to_base_idx.get(&2)).copied(),
                    _ => None,
                }
            })
        });
        if mapped_idx.is_some() {
            mapped_count += 1;
        }
        direct_map.push(mapped_idx);
    }

    if mapped_count == 0 {
        return None;
    }

    let mut resolved_joint_to_base: Vec<u8> = vec![pelvis_idx; asset.joints.len()];
    for ji in 0..asset.joints.len() {
        let mut cur = Some(ji);
        let mut hops = 0;
        while let Some(c) = cur {
            if let Some(b_idx) = direct_map[c] {
                resolved_joint_to_base[ji] = b_idx;
                break;
            }
            cur = asset.joints[c].parent_joint_index;
            hops += 1;
            if hops > 32 {
                break;
            }
        }
    }

    let nv = asset.positions.len();
    let mut bone_indices = Vec::with_capacity(nv * 4);
    let mut bone_weights = Vec::with_capacity(nv * 4);

    for vi in 0..nv {
        let vj = asset.vertex_joints[vi];
        let vw = asset.vertex_weights[vi];
        let mut acc: BTreeMap<u8, f32> = BTreeMap::new();
        for k in 0..4 {
            let w = vw[k];
            if w > 1e-5 && w.is_finite() {
                let ji = vj[k] as usize;
                let base_b = resolved_joint_to_base.get(ji).copied().unwrap_or(pelvis_idx);
                *acc.entry(base_b).or_insert(0.0) += w;
            }
        }
        let mut list: Vec<(u8, f32)> = acc.into_iter().collect();
        list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        list.truncate(4);
        let sum: f32 = list.iter().map(|x| x.1).sum();
        let mut bi_out = [pelvis_idx, 0, 0, 0];
        let mut bw_out = [1.0f32, 0.0, 0.0, 0.0];
        if sum > 1e-6 {
            bw_out = [0.0; 4];
            bi_out = [0; 4];
            for (k, &(b, w)) in list.iter().enumerate() {
                bi_out[k] = b;
                bw_out[k] = w / sum;
            }
        }
        bone_indices.extend_from_slice(&bi_out);
        bone_weights.extend_from_slice(&bw_out);
    }

    let mut flat_inv = Vec::with_capacity(base_inv_binds.len() * 16);
    for m in base_inv_binds {
        flat_inv.extend_from_slice(m);
    }

    Some((
        DffSkinData {
            num_bones: base_inv_binds.len(),
            max_weights_per_vertex: 4,
            bone_indices,
            bone_weights,
            inverse_bind_matrices: flat_inv,
        },
        mapped_count,
    ))
}

fn smooth_skin_weights_in_place(skin: &mut DffSkinData, splits: &[ExtMaterialSplit], nv: usize, iterations: usize) {
    if iterations == 0 || nv == 0 {
        return;
    }
    let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); nv];
    for sp in splits {
        for tri in sp.indices.chunks_exact(3) {
            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if a < nv && b < nv && c < nv {
                neighbors[a].push(b);
                neighbors[a].push(c);
                neighbors[b].push(a);
                neighbors[b].push(c);
                neighbors[c].push(a);
                neighbors[c].push(b);
            }
        }
    }
    let fac = 0.35f32;
    for _ in 0..iterations.min(6) {
        let prev_i = skin.bone_indices.clone();
        let prev_w = skin.bone_weights.clone();
        for vi in 0..nv {
            if neighbors[vi].is_empty() {
                continue;
            }
            let mut acc: BTreeMap<u8, f32> = BTreeMap::new();
            let base = vi * 4;
            for k in 0..4 {
                let w = prev_w[base + k];
                if w > 1e-6 {
                    *acc.entry(prev_i[base + k]).or_insert(0.0) += w * (1.0 - fac);
                }
            }
            let inv_n = fac / (neighbors[vi].len() as f32);
            for &nb in &neighbors[vi] {
                let nb_base = nb * 4;
                for k in 0..4 {
                    let w = prev_w[nb_base + k];
                    if w > 1e-6 {
                        *acc.entry(prev_i[nb_base + k]).or_insert(0.0) += w * inv_n;
                    }
                }
            }
            let mut list: Vec<(u8, f32)> = acc.into_iter().collect();
            list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            list.truncate(4);
            let sum: f32 = list.iter().map(|x| x.1).sum();
            for k in 0..4 {
                if let Some(&(b, w)) = list.get(k) {
                    skin.bone_indices[base + k] = b;
                    skin.bone_weights[base + k] = if sum > 1e-6 { w / sum } else { 0.0 };
                } else {
                    skin.bone_indices[base + k] = 0;
                    skin.bone_weights[base + k] = 0.0;
                }
            }
        }
    }
}

fn encode_rw_string(s: &str) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    b.push(0);
    while b.len() % 4 != 0 {
        b.push(0);
    }
    b
}

/// Core engine powering BOTH:
/// 1) External 3D character conversion (`.glb`/`.gltf`/`.obj` -> GTA SA 32-bone RenderWare 3.6 `.dff`), AND
/// 2) Skin Overlay onto an original GTA SA ped skeleton (replacing mesh OR stacking armor/clothing on top!).
pub fn build_converted_or_overlaid_ped_dff(
    base_ped_dff_bytes: &[u8],
    skin_asset: &ExternalCharacterAsset,
    options: &CharacterConvertOptions,
) -> RwResult<(Vec<u8>, CharacterConvertReport)> {
    let base_clump = parse_dff(base_ped_dff_bytes)?;
    if base_clump.bone_hierarchy.is_empty() {
        return Err(RwError::InvalidFormat(
            "O personagem base escolhido não possui esqueleto HAnimPLG (escolha um ped do GTA SA como smoke.dff ou male01.dff)."
                .into(),
        ));
    }
    let (fl_ver, fl_payload) = read_raw_frame_list_chunk(base_ped_dff_bytes)?;
    let (base_bone_worlds, base_inv_binds) = extract_base_bone_worlds(&base_clump);
    if base_inv_binds.is_empty() {
        return Err(RwError::InvalidFormat(
            "O personagem base escolhido não possui SkinPLG válido.".into(),
        ));
    }

    // 1. Transform skin vertices & normals to GTA SA Z-Up space
    let convert_y_up = match options.input_up_axis.to_ascii_lowercase().as_str() {
        "y" => true,
        "z" => false,
        _ => skin_asset.is_y_up_native,
    };

    let mut pos: Vec<[f32; 3]> = skin_asset
        .positions
        .iter()
        .map(|&p| {
            let p0 = if convert_y_up { [p[0], -p[2], p[1]] } else { p };
            let p1 = [
                p0[0] * options.scale[0],
                p0[1] * options.scale[1],
                p0[2] * options.scale[2],
            ];
            let p2 = rotate_euler_xyz(p1, options.rotate_deg);
            [
                p2[0] + options.offset[0],
                p2[1] + options.offset[1],
                p2[2] + options.offset[2],
            ]
        })
        .collect();

    let norms: Vec<[f32; 3]> = skin_asset
        .normals
        .iter()
        .map(|&n| {
            let n0 = if convert_y_up { [n[0], -n[2], n[1]] } else { n };
            let n1 = rotate_euler_xyz(n0, options.rotate_deg);
            let len = (n1[0] * n1[0] + n1[1] * n1[1] + n1[2] * n1[2]).sqrt().max(1e-6);
            [n1[0] / len, n1[1] / len, n1[2] / len]
        })
        .collect();

    // 2. Auto-fit height & center to base GTA SA ped skeleton/mesh
    if options.fit_to_base_skeleton && !pos.is_empty() {
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for g in &base_clump.geometries {
            for c in g.positions.chunks_exact(3) {
                for a in 0..3 {
                    bmin[a] = bmin[a].min(c[a]);
                    bmax[a] = bmax[a].max(c[a]);
                }
            }
        }
        let mut smin = [f32::INFINITY; 3];
        let mut smax = [f32::NEG_INFINITY; 3];
        for p in &pos {
            for a in 0..3 {
                smin[a] = smin[a].min(p[a]);
                smax[a] = smax[a].max(p[a]);
            }
        }
        let bh = (bmax[2] - bmin[2]).max(0.2);
        let sh = (smax[2] - smin[2]).max(1e-4);
        let scale_fit = bh / sh;
        let scx = (smin[0] + smax[0]) * 0.5;
        let scy = (smin[1] + smax[1]) * 0.5;
        let bcx = (bmin[0] + bmax[0]) * 0.5;
        let bcy = (bmin[1] + bmax[1]) * 0.5;
        for p in &mut pos {
            p[0] = (p[0] - scx) * scale_fit + bcx + options.offset[0];
            p[1] = (p[1] - scy) * scale_fit + bcy + options.offset[1];
            p[2] = (p[2] - smin[2]) * scale_fit + bmin[2] + options.offset[2];
        }
    }

    // 3. Determine weight transfer strategy
    let mode_req = options.transfer_mode.trim().to_ascii_lowercase();
    let mapped_possible = skin_asset
        .joints
        .iter()
        .filter(|j| {
            j.suggested_gta_bone_id.is_some() || options.bone_mapping_overrides.contains_key(&j.name)
        })
        .count();

    let mut mapped_joints_used = 0usize;
    let (mut new_skin, transfer_mode_used) = if mode_req == "skeleton_convert"
        || (mode_req == "auto" && mapped_possible >= 5 && !skin_asset.vertex_weights.is_empty())
    {
        if let Some((sk, mc)) = transfer_weights_via_skeleton_map(
            skin_asset,
            &base_clump,
            &base_inv_binds,
            &options.bone_mapping_overrides,
        ) {
            mapped_joints_used = mc;
            (sk, "skeleton_convert".to_string())
        } else if let Some(sk) = transfer_weights_nearest_vertex(&pos, &base_clump, &base_inv_binds)
        {
            (sk, "nearest_vertex_transfer".to_string())
        } else {
            (
                compute_auto_rig_skin(&pos, &base_clump.bone_hierarchy, &base_bone_worlds, 5.5, 4),
                "proximity_heat".to_string(),
            )
        }
    } else if mode_req == "nearest_vertex_transfer" || mode_req == "auto" {
        if let Some(sk) = transfer_weights_nearest_vertex(&pos, &base_clump, &base_inv_binds) {
            (sk, "nearest_vertex_transfer".to_string())
        } else {
            (
                compute_auto_rig_skin(&pos, &base_clump.bone_hierarchy, &base_bone_worlds, 5.5, 4),
                "proximity_heat".to_string(),
            )
        }
    } else {
        (
            compute_auto_rig_skin(&pos, &base_clump.bone_hierarchy, &base_bone_worlds, 5.5, 4),
            "proximity_heat".to_string(),
        )
    };

    // 4. Optional T-Pose / A-Pose arm downward relaxation so arms align with GTA SA rest pose!
    if options.arm_pose_correction_deg.abs() > 0.5 {
        let mut bid_to_idx: HashMap<i32, usize> = HashMap::new();
        for (i, b) in base_clump.bone_hierarchy.iter().enumerate() {
            bid_to_idx.insert(b.bone_id, i);
        }
        let r_arm_bones: HashSet<u8> = [22, 23, 24, 25, 26]
            .iter()
            .filter_map(|id| bid_to_idx.get(id).map(|&i| i as u8))
            .collect();
        let l_arm_bones: HashSet<u8> = [32, 33, 34, 35, 36]
            .iter()
            .filter_map(|id| bid_to_idx.get(id).map(|&i| i as u8))
            .collect();
        let r_pivot = bid_to_idx
            .get(&22)
            .and_then(|&i| base_bone_worlds.get(i))
            .map(|m| [m[12], m[13], m[14]])
            .unwrap_or([-0.18, 0.0, 0.45]);
        let l_pivot = bid_to_idx
            .get(&32)
            .and_then(|&i| base_bone_worlds.get(i))
            .map(|m| [m[12], m[13], m[14]])
            .unwrap_or([0.18, 0.0, 0.45]);
        let ang = options.arm_pose_correction_deg.to_radians();

        for (vi, v) in pos.iter_mut().enumerate() {
            let mut rw = 0.0f32;
            let mut lw = 0.0f32;
            for k in 0..4 {
                let bi = new_skin.bone_indices[vi * 4 + k];
                let w = new_skin.bone_weights[vi * 4 + k];
                if r_arm_bones.contains(&bi) {
                    rw += w;
                } else if l_arm_bones.contains(&bi) {
                    lw += w;
                }
            }
            if rw > 0.05 {
                // Right arm sits on -X (or +X depending on model); rotate downward (-Z)
                let sign = if r_pivot[0] < 0.0 { 1.0 } else { -1.0 };
                let rot_p = rotate_around_y_at_pivot(*v, r_pivot, sign * ang * rw);
                *v = rot_p;
            } else if lw > 0.05 {
                let sign = if l_pivot[0] > 0.0 { -1.0 } else { 1.0 };
                let rot_p = rotate_around_y_at_pivot(*v, l_pivot, sign * ang * lw);
                *v = rot_p;
            }
        }
    }

    // 5. Smooth weights across triangle seams
    if options.smooth_iterations > 0 {
        smooth_skin_weights_in_place(
            &mut new_skin,
            &skin_asset.splits,
            pos.len(),
            options.smooth_iterations,
        );
    }

    // 6. Prepare final combined buffers (either Replace Base Mesh OR Stack/Merge Overlay on top of Base Mesh!)
    let mut final_pos = Vec::new();
    let mut final_norms = Vec::new();
    let mut final_uvs = Vec::new();
    let mut final_bidx = Vec::new();
    let mut final_bw = Vec::new();
    let mut final_mats: Vec<ExtMaterial> = Vec::new();
    let mut final_splits: Vec<ExtMaterialSplit> = Vec::new();

    if !options.replace_mesh {
        // Keep base ped mesh first, then append overlaid skin/armor/clothing on top!
        if let Some(bg) = base_clump.geometries.first() {
            let bnv = bg.positions.len() / 3;
            for i in 0..bnv {
                final_pos.push([bg.positions[i * 3], bg.positions[i * 3 + 1], bg.positions[i * 3 + 2]]);
                if i * 3 + 2 < bg.normals.len() {
                    final_norms.push([bg.normals[i * 3], bg.normals[i * 3 + 1], bg.normals[i * 3 + 2]]);
                } else {
                    final_norms.push([0.0, 0.0, 1.0]);
                }
                if i * 2 + 1 < bg.uvs.len() {
                    final_uvs.push([bg.uvs[i * 2], bg.uvs[i * 2 + 1]]);
                } else {
                    final_uvs.push([0.0, 0.0]);
                }
            }
            if let Some(ref bsk) = bg.skin {
                final_bidx.extend_from_slice(&bsk.bone_indices);
                final_bw.extend_from_slice(&bsk.bone_weights);
            } else {
                for _ in 0..bnv {
                    final_bidx.extend_from_slice(&[0, 0, 0, 0]);
                    final_bw.extend_from_slice(&[1.0, 0.0, 0.0, 0.0]);
                }
            }
            for (mi, bm) in bg.materials.iter().enumerate() {
                final_mats.push(ExtMaterial {
                    name: bm.diffuse_texture.clone().unwrap_or_else(|| format!("base_mat_{mi}")),
                    color: bm.color,
                    diffuse_texture: bm.diffuse_texture.clone(),
                });
            }
            for sp in &bg.splits {
                final_splits.push(ExtMaterialSplit {
                    material_index: sp.material_index,
                    indices: sp.indices.clone(),
                });
            }
        }
    }

    let overlay_v_base = final_pos.len() as u32;
    let overlay_m_base = final_mats.len();
    final_pos.extend_from_slice(&pos);
    final_norms.extend_from_slice(&norms);
    final_uvs.extend_from_slice(&skin_asset.uvs);
    final_bidx.extend_from_slice(&new_skin.bone_indices);
    final_bw.extend_from_slice(&new_skin.bone_weights);

    for m in &skin_asset.materials {
        let tex = m
            .diffuse_texture
            .clone()
            .or_else(|| options.default_texture.clone());
        final_mats.push(ExtMaterial {
            name: m.name.clone(),
            color: m.color,
            diffuse_texture: tex,
        });
    }
    for sp in &skin_asset.splits {
        final_splits.push(ExtMaterialSplit {
            material_index: overlay_m_base + sp.material_index,
            indices: sp.indices.iter().map(|&i| overlay_v_base + i).collect(),
        });
    }

    let num_verts = final_pos.len();
    if num_verts == 0 {
        return Err(RwError::InvalidFormat("Malha final sem vértices.".into()));
    }
    if num_verts > 65535 {
        return Err(RwError::InvalidFormat(format!(
            "Malha final tem {num_verts} vértices (excede limite u16 de 65.535 do RenderWare GTA SA). Reduza a malha no Blender/Decimate antes de importar."
        )));
    }

    let final_skin = DffSkinData {
        num_bones: new_skin.num_bones,
        max_weights_per_vertex: 4,
        bone_indices: final_bidx,
        bone_weights: final_bw,
        inverse_bind_matrices: new_skin.inverse_bind_matrices,
    };

    // Flatten triangles & compute bounding sphere
    let mut all_tris: Vec<(u16, u16, u16, u16)> = Vec::new();
    for sp in &final_splits {
        for tri in sp.indices.chunks_exact(3) {
            all_tris.push((tri[0] as u16, tri[1] as u16, tri[2] as u16, sp.material_index as u16));
        }
    }
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for p in &final_pos {
        for a in 0..3 {
            min_p[a] = min_p[a].min(p[a]);
            max_p[a] = max_p[a].max(p[a]);
        }
    }
    let cx = (min_p[0] + max_p[0]) * 0.5;
    let cy = (min_p[1] + max_p[1]) * 0.5;
    let cz = (min_p[2] + max_p[2]) * 0.5;
    let mut rad = 0.0f32;
    for p in &final_pos {
        let d = ((p[0] - cx).powi(2) + (p[1] - cy).powi(2) + (p[2] - cz).powi(2)).sqrt();
        if d > rad {
            rad = d;
        }
    }

    // 7. Serialize 100% Standard RenderWare 3.6 (0x1803FFFF) Skinned Ped .DFF
    let rw_ver = RwVersion::GTASA_PC.to_raw();
    let atomic_frame_idx = base_clump
        .atomics
        .first()
        .map(|a| a.frame_index as u32)
        .unwrap_or(0);

    let mut w = RwWriter::new();
    w.write_chunk(chunk_id::CLUMP, rw_ver, |cw| {
        cw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
            sw.write_u32(1);
            sw.write_u32(0);
            sw.write_u32(0);
            Ok(())
        })?;
        // Exact original GTA SA FrameList + HAnimPLG skeleton!
        cw.write_chunk(chunk_id::FRAME_LIST, fl_ver, |flw| {
            flw.write_bytes(&fl_payload);
            Ok(())
        })?;
        cw.write_chunk(chunk_id::GEOMETRY_LIST, rw_ver, |glw| {
            glw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                sw.write_u32(1);
                Ok(())
            })?;
            glw.write_chunk(chunk_id::GEOMETRY, rw_ver, |gw| {
                let flags = GEOM_FLAG_POSITIONS
                    | GEOM_FLAG_TEXTURED
                    | GEOM_FLAG_NORMALS
                    | GEOM_FLAG_PRELIT
                    | GEOM_FLAG_MODULATE_MAT_COLOR
                    | (1 << 16);
                gw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                    sw.write_u32(flags);
                    sw.write_u32(all_tris.len() as u32);
                    sw.write_u32(num_verts as u32);
                    sw.write_u32(1);
                    for _ in 0..num_verts {
                        sw.write_bytes(&[235, 235, 235, 255]);
                    }
                    for uv in &final_uvs {
                        sw.write_bytes(&uv[0].to_le_bytes());
                        sw.write_bytes(&uv[1].to_le_bytes());
                    }
                    for &(v1, v2, v3, mid) in &all_tris {
                        sw.write_u16(v2);
                        sw.write_u16(v1);
                        sw.write_u16(mid);
                        sw.write_u16(v3);
                    }
                    for f in [cx, cy, cz, rad] {
                        sw.write_bytes(&f.to_le_bytes());
                    }
                    sw.write_u32(1);
                    sw.write_u32(1);
                    for p in &final_pos {
                        sw.write_bytes(&p[0].to_le_bytes());
                        sw.write_bytes(&p[1].to_le_bytes());
                        sw.write_bytes(&p[2].to_le_bytes());
                    }
                    for n in &final_norms {
                        sw.write_bytes(&n[0].to_le_bytes());
                        sw.write_bytes(&n[1].to_le_bytes());
                        sw.write_bytes(&n[2].to_le_bytes());
                    }
                    Ok(())
                })?;

                gw.write_chunk(chunk_id::MATERIAL_LIST, rw_ver, |mlw| {
                    mlw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                        sw.write_u32(final_mats.len() as u32);
                        for _ in 0..final_mats.len() {
                            sw.write_i32(-1);
                        }
                        Ok(())
                    })?;
                    for mat in &final_mats {
                        mlw.write_chunk(chunk_id::MATERIAL, rw_ver, |mw| {
                            let is_tex = mat.diffuse_texture.is_some();
                            mw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                                sw.write_u32(0);
                                sw.write_bytes(&mat.color);
                                sw.write_u32(0);
                                sw.write_u32(if is_tex { 1 } else { 0 });
                                sw.write_bytes(&1.0f32.to_le_bytes());
                                sw.write_bytes(&0.0f32.to_le_bytes());
                                sw.write_bytes(&1.0f32.to_le_bytes());
                                Ok(())
                            })?;
                            if let Some(ref tn) = mat.diffuse_texture {
                                mw.write_chunk(chunk_id::TEXTURE, rw_ver, |tw| {
                                    tw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                                        sw.write_u32(0x1106);
                                        Ok(())
                                    })?;
                                    tw.write_chunk(chunk_id::STRING, rw_ver, |sw| {
                                        sw.write_bytes(&encode_rw_string(tn));
                                        Ok(())
                                    })?;
                                    tw.write_chunk(chunk_id::STRING, rw_ver, |sw| {
                                        sw.write_bytes(&encode_rw_string(""));
                                        Ok(())
                                    })?;
                                    tw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
                                })?;
                            }
                            mw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
                        })?;
                    }
                    Ok(())
                })?;

                gw.write_chunk(chunk_id::EXTENSION, rw_ver, |ew| {
                    let total_idx: u32 = final_splits.iter().map(|s| s.indices.len() as u32).sum();
                    ew.write_chunk(chunk_id::BIN_MESH_PLG, rw_ver, |bw| {
                        bw.write_u32(0);
                        bw.write_u32(final_splits.len() as u32);
                        bw.write_u32(total_idx);
                        for sp in &final_splits {
                            bw.write_u32(sp.indices.len() as u32);
                            bw.write_u32(sp.material_index as u32);
                            for &idx in &sp.indices {
                                bw.write_u32(idx);
                            }
                        }
                        Ok(())
                    })?;
                    let skin_payload = serialize_skin_plg(&final_skin, num_verts);
                    ew.write_chunk(chunk_id::SKIN_PLG, rw_ver, |sw| {
                        sw.write_bytes(&skin_payload);
                        Ok(())
                    })
                })
            })
        })?;
        cw.write_chunk(chunk_id::ATOMIC, rw_ver, |aw| {
            aw.write_chunk(chunk_id::STRUCT, rw_ver, |sw| {
                sw.write_u32(atomic_frame_idx);
                sw.write_u32(0);
                sw.write_u32(0x05);
                sw.write_u32(0);
                Ok(())
            })?;
            aw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
        })?;
        cw.write_chunk(chunk_id::EXTENSION, rw_ver, |_| Ok(()))
    })?;

    let dff_bytes = w.into_bytes();
    let validation = validate_dff_game_ready(&dff_bytes, "ped")?;

    let report = CharacterConvertReport {
        model_name: options.model_name.clone(),
        source_format: skin_asset.source_format.clone(),
        detected_convention: skin_asset.detected_convention.clone(),
        transfer_mode_used,
        replace_mesh: options.replace_mesh,
        vertices: num_verts,
        triangles: all_tris.len(),
        bone_count: final_skin.num_bones,
        mapped_joints: mapped_joints_used,
        total_source_joints: skin_asset.joints.len(),
        materials: final_mats
            .iter()
            .map(|m| m.diffuse_texture.clone().unwrap_or_else(|| m.name.clone()))
            .collect(),
        extracted_textures: skin_asset
            .textures
            .iter()
            .map(|t| ExtractedTextureSummary {
                name: t.name.clone(),
                width: t.width,
                height: t.height,
                has_alpha: t.has_alpha,
            })
            .collect(),
        validation,
    };

    Ok((dff_bytes, report))
}

fn nearest_pow2_clamped(n: u32, max_dim: u32) -> u32 {
    let mut p = 16u32;
    while p < n && p < max_dim {
        p *= 2;
    }
    p.min(max_dim)
}

/// Package extracted RGBA textures (e.g. from `.glb` or `.obj`/`.mtl`) into a valid
/// GTA San Andreas PC RenderWare 3.6 `.txd` (power-of-2, DXT1/DXT5, full mipmaps).
pub fn build_txd_bytes_from_textures(
    textures: &[ExtractedTextureRgba],
    max_resolution: u32,
) -> RwResult<Vec<u8>> {
    let rw_ver = RwVersion::GTASA_PC;
    let max_dim = max_resolution.clamp(64, 1024);
    let mut dict = TexDictionary::new(Platform::D3D9, rw_ver);

    for t in textures {
        let tw = nearest_pow2_clamped(t.width, max_dim);
        let th = nearest_pow2_clamped(t.height, max_dim);
        let base_rgba = if tw != t.width || th != t.height {
            resize_rgba(&t.rgba, t.width, t.height, tw, th)?
        } else {
            t.rgba.clone()
        };
        let chain = generate_mipmap_chain(&base_rgba, tw, th, None)?;
        let mipmaps: Vec<MipLevel> = chain
            .into_iter()
            .map(|(w, h, rgba)| MipLevel { width: w, height: h, rgba })
            .collect();
        let compression = if t.has_alpha {
            Compression::Dxt5
        } else {
            Compression::Dxt1
        };
        let raster_format = if t.has_alpha {
            RasterFormat::C4444
        } else {
            RasterFormat::C565
        };
        dict.textures.push(Texture {
            name: t.name.chars().take(31).collect(),
            mask_name: String::new(),
            platform: Platform::D3D9,
            rw_version: rw_ver,
            raster_format,
            depth: raster_format.default_depth(),
            compression,
            palette_type: PaletteType::None,
            has_alpha: t.has_alpha,
            filter_mode: if mipmaps.len() > 1 {
                FilterMode::LinearMipLinear
            } else {
                FilterMode::Linear
            },
            u_addressing: AddressingMode::Wrap,
            v_addressing: AddressingMode::Wrap,
            auto_mipmaps: false,
            raster_type: 0x04,
            d3d9_flags: 0x08 | if t.has_alpha { 0x01 } else { 0x00 },
            d3d_format: if t.has_alpha {
                u32::from_le_bytes(*b"DXT5")
            } else {
                u32::from_le_bytes(*b"DXT1")
            },
            sky_mipmap_val: None,
            raw_extensions: Vec::new(),
            mipmaps,
            header_debug: TextureHeaderDebug::default(),
        });
    }

    dict.to_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dff_rig_edit::serialize_skin_plg;
    use serde_json::json;

    fn make_synthetic_mixamo_glb() -> Vec<u8> {
        // 3 vertices (triangle), 2 joints: mixamorig:Hips -> mixamorig:Head
        let mut bin = Vec::new();
        // 0: POSITION (3 * 12 = 36 bytes)
        let pos_off = bin.len();
        for f in [-0.3f32, 0.0, 0.0, 0.3, 0.0, 0.0, 0.0, 1.8, 0.0] {
            bin.extend_from_slice(&f.to_le_bytes());
        }
        // 1: NORMAL (3 * 12 = 36 bytes)
        let norm_off = bin.len();
        for f in [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0] {
            bin.extend_from_slice(&f.to_le_bytes());
        }
        // 2: TEXCOORD_0 (3 * 8 = 24 bytes)
        let uv_off = bin.len();
        for f in [0.0f32, 0.0, 1.0, 0.0, 0.5, 1.0] {
            bin.extend_from_slice(&f.to_le_bytes());
        }
        // 3: JOINTS_0 (3 * 4 u8 = 12 bytes)
        let j_off = bin.len();
        bin.extend_from_slice(&[0u8, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        // 4: WEIGHTS_0 (3 * 16 f32 = 48 bytes)
        let w_off = bin.len();
        for f in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0] {
            bin.extend_from_slice(&f.to_le_bytes());
        }
        // 5: INDICES (3 * u16 = 6 bytes + 2 pad)
        let i_off = bin.len();
        for idx in [0u16, 1, 2] {
            bin.extend_from_slice(&idx.to_le_bytes());
        }
        while bin.len() % 4 != 0 {
            bin.push(0);
        }

        let gltf_json = json!({
            "asset": { "version": "2.0" },
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": pos_off, "byteLength": 36 },
                { "buffer": 0, "byteOffset": norm_off, "byteLength": 36 },
                { "buffer": 0, "byteOffset": uv_off, "byteLength": 24 },
                { "buffer": 0, "byteOffset": j_off, "byteLength": 12 },
                { "buffer": 0, "byteOffset": w_off, "byteLength": 48 },
                { "buffer": 0, "byteOffset": i_off, "byteLength": 6 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" },
                { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2" },
                { "bufferView": 3, "componentType": 5121, "count": 3, "type": "VEC4" },
                { "bufferView": 4, "componentType": 5126, "count": 3, "type": "VEC4" },
                { "bufferView": 5, "componentType": 5123, "count": 3, "type": "SCALAR" }
            ],
            "materials": [{ "name": "hero_mat", "pbrMetallicRoughness": { "baseColorFactor": [1.0, 0.8, 0.6, 1.0] } }],
            "meshes": [{
                "primitives": [{
                    "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "JOINTS_0": 3, "WEIGHTS_0": 4 },
                    "indices": 5,
                    "material": 0
                }]
            }],
            "skins": [{ "joints": [1, 2] }],
            "nodes": [
                { "name": "HeroMesh", "mesh": 0, "skin": 0 },
                { "name": "mixamorig:Hips", "translation": [0.0, 0.9, 0.0], "children": [2] },
                { "name": "mixamorig:Head", "translation": [0.0, 0.8, 0.0] }
            ]
        });
        let mut jb = serde_json::to_vec(&gltf_json).unwrap();
        while jb.len() % 4 != 0 {
            jb.push(b' ');
        }
        let total_len = 12 + 8 + jb.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total_len);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total_len as u32).to_le_bytes());
        glb.extend_from_slice(&(jb.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
        glb.extend_from_slice(&jb);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        glb.extend_from_slice(&bin);
        glb
    }

    fn make_base_ped_dff() -> Vec<u8> {
        let ver = RwVersion::GTASA_PC.to_raw();
        let bones: &[(i32, &str, i32, [f32; 3], u32)] = &[
            (0, "Root", -1, [0.0, 0.0, 0.0], 0),
            (1, "Pelvis", 0, [0.0, 0.0, 0.0], 0),
            (2, "Spine", 1, [0.0, 0.0, 0.45], 0),
            (5, "Head", 2, [0.0, 0.0, 0.40], 1),
        ];
        let mut w = RwWriter::new();
        w.write_chunk(chunk_id::CLUMP, ver, |cw| {
            cw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                sw.write_u32(1);
                sw.write_u32(0);
                sw.write_u32(0);
                Ok(())
            })?;
            cw.write_chunk(chunk_id::FRAME_LIST, ver, |flw| {
                flw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(bones.len() as u32);
                    for &(_, _, parent, pos, _) in bones {
                        for f in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        for p in pos {
                            sw.write_bytes(&p.to_le_bytes());
                        }
                        sw.write_i32(parent);
                        sw.write_u32(0);
                    }
                    Ok(())
                })?;
                for (bi, &(bid, name, _, _, _)) in bones.iter().enumerate() {
                    flw.write_chunk(chunk_id::EXTENSION, ver, |ew| {
                        ew.write_chunk(chunk_id::GTA_FRAME_NAME, ver, |nw| {
                            nw.write_bytes(name.as_bytes());
                            Ok(())
                        })?;
                        ew.write_chunk(chunk_id::HANIM_PLG, ver, |hw| {
                            hw.write_u32(0x100);
                            hw.write_i32(bid);
                            if bi == 0 {
                                hw.write_u32(bones.len() as u32);
                                hw.write_u32(0);
                                hw.write_u32(36);
                                for (j, &(jbid, _, _, _, jflags)) in bones.iter().enumerate() {
                                    hw.write_i32(jbid);
                                    hw.write_i32(j as i32);
                                    hw.write_u32(jflags);
                                }
                            } else {
                                hw.write_u32(0);
                            }
                            Ok(())
                        })
                    })?;
                }
                Ok(())
            })?;
            let skin = DffSkinData {
                num_bones: 4,
                max_weights_per_vertex: 1,
                bone_indices: vec![1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0],
                bone_weights: vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
                inverse_bind_matrices: [
                    mat4_identity(),
                    mat4_identity(),
                    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -0.45, 1.0],
                    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -0.85, 1.0],
                ]
                .concat(),
            };
            cw.write_chunk(chunk_id::GEOMETRY_LIST, ver, |glw| {
                glw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(1);
                    Ok(())
                })?;
                glw.write_chunk(chunk_id::GEOMETRY, ver, |gw| {
                    gw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                        sw.write_u32(GEOM_FLAG_POSITIONS | GEOM_FLAG_TEXTURED | GEOM_FLAG_NORMALS | (1 << 16));
                        sw.write_u32(1);
                        sw.write_u32(3);
                        sw.write_u32(1);
                        for f in [0.0f32, 0.0, 1.0, 0.0, 0.5, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_u16(1);
                        sw.write_u16(0);
                        sw.write_u16(0);
                        sw.write_u16(2);
                        for f in [0.0f32, 0.0, 0.0, 1.0] {
                            sw.write_bytes(&f.to_le_bytes());
                        }
                        sw.write_u32(1);
                        sw.write_u32(1);
                        for v in [[-0.2f32, 0.0, -0.9], [0.2, 0.0, -0.9], [0.0, 0.0, 0.9]] {
                            for f in v {
                                sw.write_bytes(&f.to_le_bytes());
                            }
                        }
                        for _ in 0..3 {
                            for f in [0.0f32, 1.0, 0.0] {
                                sw.write_bytes(&f.to_le_bytes());
                            }
                        }
                        Ok(())
                    })?;
                    gw.write_chunk(chunk_id::MATERIAL_LIST, ver, |mlw| {
                        mlw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                            sw.write_u32(1);
                            sw.write_i32(-1);
                            Ok(())
                        })?;
                        mlw.write_chunk(chunk_id::MATERIAL, ver, |mw| {
                            mw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                                sw.write_u32(0);
                                sw.write_bytes(&[255, 255, 255, 255]);
                                sw.write_u32(0);
                                sw.write_u32(0);
                                for f in [1.0f32, 0.0, 1.0] {
                                    sw.write_bytes(&f.to_le_bytes());
                                }
                                Ok(())
                            })?;
                            mw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))
                        })
                    })?;
                    gw.write_chunk(chunk_id::EXTENSION, ver, |ew| {
                        ew.write_chunk(chunk_id::BIN_MESH_PLG, ver, |bw| {
                            bw.write_u32(0);
                            bw.write_u32(1);
                            bw.write_u32(3);
                            bw.write_u32(3);
                            bw.write_u32(0);
                            for i in [0u32, 1, 2] {
                                bw.write_u32(i);
                            }
                            Ok(())
                        })?;
                        ew.write_chunk(chunk_id::SKIN_PLG, ver, |sw| {
                            sw.write_bytes(&serialize_skin_plg(&skin, 3));
                            Ok(())
                        })
                    })
                })
            })?;
            cw.write_chunk(chunk_id::ATOMIC, ver, |aw| {
                aw.write_chunk(chunk_id::STRUCT, ver, |sw| {
                    sw.write_u32(0);
                    sw.write_u32(0);
                    sw.write_u32(5);
                    sw.write_u32(0);
                    Ok(())
                })?;
                aw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))
            })?;
            cw.write_chunk(chunk_id::EXTENSION, ver, |_| Ok(()))
        })
        .unwrap();
        w.into_bytes()
    }

    #[test]
    fn mixamo_bone_mapping_and_glb_conversion_and_skin_overlay_work() {
        // 1. Bone name mapping check across Mixamo / Rigify / Unreal / Unity
        assert_eq!(map_bone_name_to_gta_sa("mixamorig:Hips").0, Some(1));
        assert_eq!(map_bone_name_to_gta_sa("mixamorig:LeftArm").0, Some(32));
        assert_eq!(map_bone_name_to_gta_sa("mixamorig:RightForeArm").0, Some(23));
        assert_eq!(map_bone_name_to_gta_sa("DEF-thigh.L").0, Some(41));
        assert_eq!(map_bone_name_to_gta_sa("calf_r").0, Some(52));
        assert_eq!(map_bone_name_to_gta_sa("Bip01 R Hand").0, Some(24));

        // 2. Parse synthetic Mixamo GLB & convert skeleton -> GTA SA DFF
        let glb = make_synthetic_mixamo_glb();
        let asset = parse_glb_bytes(&glb).unwrap();
        assert_eq!(asset.detected_convention, "Mixamo");
        assert_eq!(asset.joints.len(), 2);
        assert_eq!(asset.joints[0].suggested_gta_bone_id, Some(1));
        assert_eq!(asset.joints[1].suggested_gta_bone_id, Some(5));

        let base_ped = make_base_ped_dff();
        let opts = CharacterConvertOptions {
            model_name: "mixamo_hero".into(),
            input_up_axis: "auto".into(),
            transfer_mode: "skeleton_convert".into(),
            bone_mapping_overrides: HashMap::new(),
            fit_to_base_skeleton: true,
            scale: [1.0, 1.0, 1.0],
            offset: [0.0, 0.0, 0.0],
            rotate_deg: [0.0, 0.0, 0.0],
            arm_pose_correction_deg: 0.0,
            default_texture: Some("hero_skin".into()),
            smooth_iterations: 0,
            replace_mesh: true,
        };
        let (_dff, rep) = build_converted_or_overlaid_ped_dff(&base_ped, &asset, &opts).unwrap();
        assert_eq!(rep.transfer_mode_used, "skeleton_convert");
        assert_eq!(rep.mapped_joints, 2);
        assert!(rep.validation.game_ready, "errors: {:?}", rep.validation.errors);

        // 3. Test Skin Overlay with merge_overlay (`replace_mesh: false`) + nearest_vertex_transfer
        let mut opts_merge = opts.clone();
        opts_merge.replace_mesh = false;
        opts_merge.transfer_mode = "nearest_vertex_transfer".into();
        let (merged_dff, mrep) =
            build_converted_or_overlaid_ped_dff(&base_ped, &asset, &opts_merge).unwrap();
        assert_eq!(mrep.transfer_mode_used, "nearest_vertex_transfer");
        assert_eq!(mrep.vertices, 6); // 3 base + 3 overlaid
        assert!(mrep.validation.game_ready);
        let parsed = parse_dff(&merged_dff).unwrap();
        assert_eq!(parsed.bone_hierarchy.len(), 4);
    }
}
