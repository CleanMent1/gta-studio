//! Bidirectional GTA San Andreas IFP ↔ BVH (Biovision Hierarchy / Blender / Mixamo)
//! and IFP ↔ JSON animation converter.

use std::collections::HashMap;
use std::f32::consts::PI;

use crate::ifp::{IfpAnimation, IfpBoneTrack, IfpKeyframe, KeyframeType};

struct BvhBoneSpec {
    name: &'static str,
    bone_id: i32,
    offset: [f32; 3],
    children: &'static [BvhBoneSpec],
}

static GTA_SA_SKELETON: BvhBoneSpec = BvhBoneSpec {
    name: "Root",
    bone_id: 0,
    offset: [0.0, 0.0, 0.0],
    children: &[BvhBoneSpec {
        name: "Pelvis",
        bone_id: 1,
        offset: [0.0, 0.95, 0.0],
        children: &[
            BvhBoneSpec {
                name: "Spine",
                bone_id: 2,
                offset: [0.0, 0.14, 0.0],
                children: &[BvhBoneSpec {
                    name: "Spine1",
                    bone_id: 3,
                    offset: [0.0, 0.18, 0.0],
                    children: &[
                        BvhBoneSpec {
                            name: "Neck",
                            bone_id: 4,
                            offset: [0.0, 0.22, 0.0],
                            children: &[BvhBoneSpec {
                                name: "Head",
                                bone_id: 5,
                                offset: [0.0, 0.12, 0.0],
                                children: &[],
                            }],
                        },
                        BvhBoneSpec {
                            name: "Bip01_L_Clavicle",
                            bone_id: 31,
                            offset: [0.08, 0.17, 0.0],
                            children: &[BvhBoneSpec {
                                name: "L_UpperArm",
                                bone_id: 32,
                                offset: [0.12, 0.0, 0.0],
                                children: &[BvhBoneSpec {
                                    name: "L_Forearm",
                                    bone_id: 33,
                                    offset: [0.27, 0.0, 0.0],
                                    children: &[BvhBoneSpec {
                                        name: "L_Hand",
                                        bone_id: 34,
                                        offset: [0.25, 0.0, 0.0],
                                        children: &[],
                                    }],
                                }],
                            }],
                        },
                        BvhBoneSpec {
                            name: "Bip01_R_Clavicle",
                            bone_id: 21,
                            offset: [-0.08, 0.17, 0.0],
                            children: &[BvhBoneSpec {
                                name: "R_UpperArm",
                                bone_id: 22,
                                offset: [-0.12, 0.0, 0.0],
                                children: &[BvhBoneSpec {
                                    name: "R_Forearm",
                                    bone_id: 23,
                                    offset: [-0.27, 0.0, 0.0],
                                    children: &[BvhBoneSpec {
                                        name: "R_Hand",
                                        bone_id: 24,
                                        offset: [-0.25, 0.0, 0.0],
                                        children: &[],
                                    }],
                                }],
                            }],
                        },
                    ],
                }],
            },
            BvhBoneSpec {
                name: "L_Thigh",
                bone_id: 41,
                offset: [0.10, -0.05, 0.0],
                children: &[BvhBoneSpec {
                    name: "L_Calf",
                    bone_id: 42,
                    offset: [0.0, -0.43, 0.0],
                    children: &[BvhBoneSpec {
                        name: "L_Foot",
                        bone_id: 43,
                        offset: [0.0, -0.41, 0.0],
                        children: &[BvhBoneSpec {
                            name: "L_Toe",
                            bone_id: 44,
                            offset: [0.0, -0.06, 0.12],
                            children: &[],
                        }],
                    }],
                }],
            },
            BvhBoneSpec {
                name: "R_Thigh",
                bone_id: 51,
                offset: [-0.10, -0.05, 0.0],
                children: &[BvhBoneSpec {
                    name: "R_Calf",
                    bone_id: 52,
                    offset: [0.0, -0.43, 0.0],
                    children: &[BvhBoneSpec {
                        name: "R_Foot",
                        bone_id: 53,
                        offset: [0.0, -0.41, 0.0],
                        children: &[BvhBoneSpec {
                            name: "R_Toe",
                            bone_id: 54,
                            offset: [0.0, -0.06, 0.12],
                            children: &[],
                        }],
                    }],
                }],
            },
        ],
    }],
};

fn slerp(a: [f32; 4], mut b: [f32; 4], t: f32) -> [f32; 4] {
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    let out = if dot > 0.9995 {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ]
    } else {
        let theta_0 = dot.clamp(-1.0, 1.0).acos();
        let sin_0 = theta_0.sin();
        let theta = theta_0 * t;
        let s0 = (theta_0 - theta).sin() / sin_0;
        let s1 = theta.sin() / sin_0;
        [
            s0 * a[0] + s1 * b[0],
            s0 * a[1] + s1 * b[1],
            s0 * a[2] + s1 * b[2],
            s0 * a[3] + s1 * b[3],
        ]
    };
    let len = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2] + out[3] * out[3]).sqrt();
    if len > 1e-6 {
        [out[0] / len, out[1] / len, out[2] / len, out[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn sample_track(track: &IfpBoneTrack, time: f32) -> ([f32; 4], [f32; 3]) {
    if track.frames.is_empty() {
        return ([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0]);
    }
    if time <= track.frames[0].time || track.frames.len() == 1 {
        let f = &track.frames[0];
        return (f.rotation, f.translation.unwrap_or([0.0, 0.0, 0.0]));
    }
    let last = track.frames.last().unwrap();
    if time >= last.time {
        return (last.rotation, last.translation.unwrap_or([0.0, 0.0, 0.0]));
    }
    for i in 0..track.frames.len() - 1 {
        let f0 = &track.frames[i];
        let f1 = &track.frames[i + 1];
        if time >= f0.time && time <= f1.time {
            let span = (f1.time - f0.time).max(1e-5);
            let u = ((time - f0.time) / span).clamp(0.0, 1.0);
            let q = slerp(f0.rotation, f1.rotation, u);
            let t0 = f0.translation.unwrap_or([0.0, 0.0, 0.0]);
            let t1 = f1.translation.unwrap_or([0.0, 0.0, 0.0]);
            let tr = [
                t0[0] + (t1[0] - t0[0]) * u,
                t0[1] + (t1[1] - t0[1]) * u,
                t0[2] + (t1[2] - t0[2]) * u,
            ];
            return (q, tr);
        }
    }
    (last.rotation, last.translation.unwrap_or([0.0, 0.0, 0.0]))
}

/// Convert quaternion `[x, y, z, w]` to ZXY intrinsic Euler angles in degrees `(rz, rx, ry)`.
fn quat_to_euler_zxy_deg(q: [f32; 4]) -> (f32, f32, f32) {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let sin_x = (2.0 * (w * x + y * z)).clamp(-1.0, 1.0);
    let rx = sin_x.asin();
    let rz = (2.0 * (w * z - x * y)).atan2(1.0 - 2.0 * (x * x + z * z));
    let ry = (2.0 * (w * y - x * z)).atan2(1.0 - 2.0 * (x * x + y * y));
    let r2d = 180.0 / PI;
    (rz * r2d, rx * r2d, ry * r2d)
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_axis_deg(axis: char, deg: f32) -> [f32; 4] {
    let half = (deg * PI / 180.0) * 0.5;
    let s = half.sin();
    let c = half.cos();
    match axis {
        'X' => [s, 0.0, 0.0, c],
        'Y' => [0.0, s, 0.0, c],
        'Z' => [0.0, 0.0, s, c],
        _ => [0.0, 0.0, 0.0, 1.0],
    }
}

fn write_bvh_node(
    out: &mut String,
    node: &BvhBoneSpec,
    depth: usize,
    is_root: bool,
    order: &mut Vec<(i32, bool)>,
) {
    let ind = "  ".repeat(depth);
    let kw = if is_root { "ROOT" } else { "JOINT" };
    out.push_str(&format!("{ind}{kw} {}\n{ind}{{\n", node.name));
    out.push_str(&format!(
        "{ind}  OFFSET {:.4} {:.4} {:.4}\n",
        node.offset[0], node.offset[1], node.offset[2]
    ));
    if is_root {
        out.push_str(&format!(
            "{ind}  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation\n"
        ));
    } else {
        out.push_str(&format!(
            "{ind}  CHANNELS 3 Zrotation Xrotation Yrotation\n"
        ));
    }
    order.push((node.bone_id, is_root));
    if node.children.is_empty() {
        out.push_str(&format!(
            "{ind}  End Site\n{ind}  {{\n{ind}    OFFSET 0.0000 0.0500 0.0000\n{ind}  }}\n"
        ));
    } else {
        for ch in node.children {
            write_bvh_node(out, ch, depth + 1, false, order);
        }
    }
    out.push_str(&format!("{ind}}}\n"));
}

/// Export a GTA SA `IfpAnimation` to a standard `.bvh` file (compatible with Blender, Mixamo, Maya, Unity).
pub fn export_ifp_anim_to_bvh(anim: &IfpAnimation, fps: f32) -> String {
    let fps = fps.clamp(10.0, 120.0);
    let frame_time = 1.0 / fps;
    let duration = anim.duration().max(frame_time);
    let num_frames = ((duration * fps).round() as usize).max(2);

    let mut by_id: HashMap<i32, &IfpBoneTrack> = HashMap::new();
    for tr in &anim.tracks {
        by_id.insert(tr.bone_id, tr);
    }

    let mut out = String::from("HIERARCHY\n");
    let mut order = Vec::new();
    write_bvh_node(&mut out, &GTA_SA_SKELETON, 0, true, &mut order);

    out.push_str("MOTION\n");
    out.push_str(&format!("Frames: {num_frames}\n"));
    out.push_str(&format!("Frame Time: {frame_time:.6}\n"));

    for f in 0..num_frames {
        let t = (f as f32) * frame_time;
        let mut vals = Vec::with_capacity(order.len() * 3 + 3);
        for &(bone_id, is_root) in &order {
            let (q, tr) = by_id
                .get(&bone_id)
                .map(|tr| sample_track(tr, t))
                .unwrap_or(([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0]));
            let (rz, rx, ry) = quat_to_euler_zxy_deg(q);
            if is_root {
                vals.push(format!("{:.4}", tr[0]));
                vals.push(format!("{:.4}", tr[2])); // GTA Z -> BVH Y-up
                vals.push(format!("{:.4}", -tr[1]));
            }
            vals.push(format!("{rz:.4}"));
            vals.push(format!("{rx:.4}"));
            vals.push(format!("{ry:.4}"));
        }
        out.push_str(&vals.join(" "));
        out.push('\n');
    }

    out
}

/// Map GTA SA, Mixamo, Blender Rigify, or generic humanoid bone names to `(GTA Bone Name, GTA Bone ID)`.
fn map_bvh_bone_to_gta(raw: &str) -> Option<(&'static str, i32)> {
    let norm = raw
        .trim()
        .to_ascii_lowercase()
        .replace("mixamorig:", "")
        .replace("bip01_", "")
        .replace("bip01 ", "")
        .replace([' ', '-', '.'], "_");

    let hit = match norm.as_str() {
        "root" => ("Root", 0),
        "pelvis" | "hips" | "hip" => ("Pelvis", 1),
        "spine" => ("Spine", 2),
        "spine1" | "spine2" | "chest" | "upperchest" => ("Spine1", 3),
        "neck" | "neck1" => ("Neck", 4),
        "head" => ("Head", 5),
        "r_clavicle" | "rightshoulder" | "shoulder_r" | "clavicle_r" => ("Bip01 R Clavicle", 21),
        "r_upperarm" | "rightarm" | "upperarm_r" | "upper_arm_r" => ("R UpperArm", 22),
        "r_forearm" | "rightforearm" | "forearm_r" | "lowerarm_r" => ("R Forearm", 23),
        "r_hand" | "righthand" | "hand_r" => ("R Hand", 24),
        "l_clavicle" | "leftshoulder" | "shoulder_l" | "clavicle_l" => ("Bip01 L Clavicle", 31),
        "l_upperarm" | "leftarm" | "upperarm_l" | "upper_arm_l" => ("L UpperArm", 32),
        "l_forearm" | "leftforearm" | "forearm_l" | "lowerarm_l" => ("L Forearm", 33),
        "l_hand" | "lefthand" | "hand_l" => ("L Hand", 34),
        "l_thigh" | "leftupleg" | "thigh_l" | "upleg_l" => ("L Thigh", 41),
        "l_calf" | "leftleg" | "shin_l" | "calf_l" => ("L Calf", 42),
        "l_foot" | "leftfoot" | "foot_l" => ("L Foot", 43),
        "l_toe" | "lefttoebase" | "toe_l" => ("L Toe", 44),
        "r_thigh" | "rightupleg" | "thigh_r" | "upleg_r" => ("R Thigh", 51),
        "r_calf" | "rightleg" | "shin_r" | "calf_r" => ("R Calf", 52),
        "r_foot" | "rightfoot" | "foot_r" => ("R Foot", 53),
        "r_toe" | "righttoebase" | "toe_r" => ("R Toe", 54),
        _ => return None,
    };
    Some(hit)
}

#[derive(Debug)]
struct ParsedBvhJoint {
    name: String,
    channels: Vec<String>,
}

/// Import a standard `.bvh` motion-capture file (Blender / Mixamo / Maya) directly into a GTA SA `IfpAnimation`.
pub fn import_bvh_to_ifp_anim(bvh_text: &str, anim_name: &str) -> Result<IfpAnimation, String> {
    let mut joints: Vec<ParsedBvhJoint> = Vec::new();
    let mut in_motion = false;
    let mut frame_time = 1.0f32 / 30.0;
    let mut motion_lines: Vec<Vec<f32>> = Vec::new();
    let mut in_end_site = false;

    for raw_line in bvh_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if !in_motion {
            let up = line.to_ascii_uppercase();
            if up == "MOTION" {
                in_motion = true;
                continue;
            }
            if up.starts_with("END SITE") {
                in_end_site = true;
                continue;
            }
            if line == "}" {
                if in_end_site {
                    in_end_site = false;
                }
                continue;
            }
            if up.starts_with("ROOT ") || up.starts_with("JOINT ") {
                let name = line.split_whitespace().nth(1).unwrap_or("Bone").to_string();
                joints.push(ParsedBvhJoint {
                    name,
                    channels: Vec::new(),
                });
            } else if up.starts_with("CHANNELS ") && !in_end_site {
                if let Some(j) = joints.last_mut() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 3 {
                        j.channels = parts[2..].iter().map(|s| s.to_string()).collect();
                    }
                }
            }
        } else {
            let low = line.to_ascii_lowercase();
            if low.starts_with("frames:") {
                continue;
            }
            if low.starts_with("frame time:") {
                if let Some(v) = line.split(':').nth(1).and_then(|s| s.trim().parse::<f32>().ok()) {
                    if v > 0.0001 {
                        frame_time = v;
                    }
                }
                continue;
            }
            let nums: Vec<f32> = line
                .split_whitespace()
                .filter_map(|s| s.parse::<f32>().ok())
                .collect();
            if !nums.is_empty() {
                motion_lines.push(nums);
            }
        }
    }

    if joints.is_empty() {
        return Err("Arquivo BVH inválido: nenhum osso encontrado em HIERARCHY.".into());
    }
    if motion_lines.is_empty() {
        return Err("Arquivo BVH sem frames em MOTION.".into());
    }

    let mut tracks: Vec<IfpBoneTrack> = Vec::new();
    let mut seen_bone_ids = std::collections::HashSet::new();
    let mut channel_offset = 0usize;

    for joint in &joints {
        let ch_len = joint.channels.len();
        let mapped = map_bvh_bone_to_gta(&joint.name);
        if let Some((gta_name, bone_id)) = mapped {
            if seen_bone_ids.insert(bone_id) {
                let has_pos = joint
                    .channels
                    .iter()
                    .any(|c| c.to_ascii_lowercase().ends_with("position"));
                let mut frames = Vec::with_capacity(motion_lines.len());

                for (f_idx, row) in motion_lines.iter().enumerate() {
                    let mut q = [0.0f32, 0.0, 0.0, 1.0];
                    let mut tx = 0.0f32;
                    let mut ty = 0.0f32;
                    let mut tz = 0.0f32;
                    for (ci, ch) in joint.channels.iter().enumerate() {
                        let val = row.get(channel_offset + ci).copied().unwrap_or(0.0);
                        match ch.to_ascii_lowercase().as_str() {
                            "xposition" => tx = val,
                            "yposition" => ty = val,
                            "zposition" => tz = val,
                            "xrotation" => q = quat_mul(q, quat_axis_deg('X', val)),
                            "yrotation" => q = quat_mul(q, quat_axis_deg('Y', val)),
                            "zrotation" => q = quat_mul(q, quat_axis_deg('Z', val)),
                            _ => {}
                        }
                    }
                    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
                    if len > 1e-6 {
                        q = [q[0] / len, q[1] / len, q[2] / len, q[3] / len];
                    }
                    frames.push(IfpKeyframe {
                        time: (f_idx as f32) * frame_time,
                        rotation: q,
                        translation: if has_pos { Some([tx, -tz, ty]) } else { None },
                        scale: None,
                    });
                }

                tracks.push(IfpBoneTrack {
                    bone_name: gta_name.to_string(),
                    bone_id,
                    keyframe_type: if has_pos {
                        KeyframeType::RotationTranslation
                    } else {
                        KeyframeType::Rotation
                    },
                    frames,
                });
            }
        }
        channel_offset += ch_len;
    }

    if tracks.is_empty() {
        return Err(
            "Nenhum osso do BVH pôde ser mapeado para o esqueleto do GTA SA (use nomes padrão GTA, Mixamo ou Rigify)."
                .into(),
        );
    }

    let clean_name = anim_name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(23)
        .collect::<String>();

    Ok(IfpAnimation {
        name: if clean_name.is_empty() {
            "imported_anim".to_string()
        } else {
            clean_name
        },
        tracks,
    })
}
