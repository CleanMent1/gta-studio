use serde::{Deserialize, Serialize};

/// IFP animation archive container version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IfpVersion {
    /// GTA III / Vice City (float32 keyframes, tagged chunks ANPK/INFO/NAME/DGAN/CPAN/ANIM/KR00/KRT0)
    Anpk,
    /// GTA San Andreas (fixed-point int16 keyframes: quat/4096, time/60, trans/1024)
    Anp3,
}

impl IfpVersion {
    pub fn label(self) -> &'static str {
        match self {
            Self::Anpk => "ANPK (GTA III / VC)",
            Self::Anp3 => "ANP3 (GTA San Andreas)",
        }
    }
}

/// Keyframe storage type on a bone track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyframeType {
    /// Rotation only (`KR00` / ANP3 type 3)
    Rotation,
    /// Rotation + Translation (`KRT0` / ANP3 type 4)
    RotationTranslation,
    /// Rotation + Translation + Scale (`KRTS` in ANPK)
    RotationTranslationScale,
}

/// Single animation keyframe (normalized quaternion `[x, y, z, w]`, optional translation `[x, y, z]`, timestamp in seconds).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpKeyframe {
    pub time: f32,
    pub rotation: [f32; 4],
    pub translation: Option<[f32; 3]>,
    pub scale: Option<[f32; 3]>,
}

/// Per-bone animation track inside an IFP animation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpBoneTrack {
    pub bone_name: String,
    pub bone_id: i32,
    pub keyframe_type: KeyframeType,
    pub frames: Vec<IfpKeyframe>,
}

/// Single named animation (e.g. `WALK_civi`, `IDLE_stance`, `run_player`) containing bone tracks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpAnimation {
    pub name: String,
    pub tracks: Vec<IfpBoneTrack>,
}

impl IfpAnimation {
    pub fn duration(&self) -> f32 {
        self.tracks
            .iter()
            .filter_map(|t| t.frames.last().map(|f| f.time))
            .fold(0.0f32, f32::max)
    }

    pub fn has_translation(&self) -> bool {
        self.tracks.iter().any(|t| {
            matches!(
                t.keyframe_type,
                KeyframeType::RotationTranslation | KeyframeType::RotationTranslationScale
            )
        })
    }

    pub fn total_keyframes(&self) -> usize {
        self.tracks.iter().map(|t| t.frames.len()).sum()
    }
}

/// Complete `.ifp` animation package (`ANPK` or `ANP3`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IfpArchive {
    pub version: IfpVersion,
    pub internal_name: String,
    pub animations: Vec<IfpAnimation>,
}

fn read_u32(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32(b: &[u8], off: usize) -> Option<i32> {
    let s = b.get(off..off + 4)?;
    Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i16(b: &[u8], off: usize) -> Option<i16> {
    let s = b.get(off..off + 2)?;
    Some(i16::from_le_bytes([s[0], s[1]]))
}

fn read_f32(b: &[u8], off: usize) -> Option<f32> {
    let s = b.get(off..off + 4)?;
    Some(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_cstr(slice: &[u8]) -> String {
    let nul = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..nul]).trim().to_string()
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

fn normalize_quat(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-6 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn write_fixed_cstr(out: &mut Vec<u8>, s: &str, len: usize) {
    let mut buf = vec![0u8; len];
    let bytes = s.as_bytes();
    let copy = bytes.len().min(len.saturating_sub(1));
    buf[..copy].copy_from_slice(&bytes[..copy]);
    out.extend_from_slice(&buf);
}

fn clamp_i16(v: f32) -> i16 {
    v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16
}

fn parse_anp3(bytes: &[u8]) -> Result<IfpArchive, String> {
    if bytes.len() < 36 {
        return Err("Arquivo ANP3 truncado (< 36 bytes).".into());
    }
    let internal_name = read_cstr(&bytes[8..32]);
    let num_anims = read_u32(bytes, 32).unwrap_or(0) as usize;
    let mut pos = 36usize;
    let mut animations = Vec::with_capacity(num_anims.min(4096));

    for _ in 0..num_anims {
        if pos + 36 > bytes.len() {
            break;
        }
        let anim_name = read_cstr(&bytes[pos..pos + 24]);
        let num_objects = read_u32(bytes, pos + 24).unwrap_or(0) as usize;
        let _frame_data_size = read_u32(bytes, pos + 28).unwrap_or(0);
        let _unk = read_u32(bytes, pos + 32).unwrap_or(0);
        pos += 36;

        let mut tracks = Vec::with_capacity(num_objects.min(256));
        for _ in 0..num_objects {
            if pos + 36 > bytes.len() {
                break;
            }
            let bone_name = read_cstr(&bytes[pos..pos + 24]);
            let frame_type = read_u32(bytes, pos + 24).unwrap_or(3);
            let num_frames = read_u32(bytes, pos + 28).unwrap_or(0) as usize;
            let bone_id = read_i32(bytes, pos + 32).unwrap_or(-1);
            pos += 36;

            let is_compressed = matches!(frame_type, 3 | 4);
            let has_trans = matches!(frame_type, 2 | 4);
            let stride = match frame_type {
                1 => 20, // KeyFrame (uncompressed: 4*f32 quat + f32 time)
                2 => 32, // KeyFrameTrans (uncompressed: 4*f32 quat + f32 time + 3*f32 trans)
                3 => 10, // KeyFrameCompressed (4*i16 quat + i16 time)
                4 => 16, // KeyFrameTransCompressed (4*i16 quat + i16 time + 3*i16 trans)
                _ => 10,
            };
            let mut frames = Vec::with_capacity(num_frames.min(16384));

            for _ in 0..num_frames {
                if pos + stride > bytes.len() {
                    break;
                }
                let (qx, qy, qz, qw, time, translation) = if is_compressed {
                    let qx = read_i16(bytes, pos).unwrap_or(0) as f32 / 4096.0;
                    let qy = read_i16(bytes, pos + 2).unwrap_or(0) as f32 / 4096.0;
                    let qz = read_i16(bytes, pos + 4).unwrap_or(0) as f32 / 4096.0;
                    let qw = read_i16(bytes, pos + 6).unwrap_or(4096) as f32 / 4096.0;
                    let time = read_i16(bytes, pos + 8).unwrap_or(0) as f32 / 60.0;
                    let tr = if has_trans {
                        let tx = read_i16(bytes, pos + 10).unwrap_or(0) as f32 / 1024.0;
                        let ty = read_i16(bytes, pos + 12).unwrap_or(0) as f32 / 1024.0;
                        let tz = read_i16(bytes, pos + 14).unwrap_or(0) as f32 / 1024.0;
                        Some([tx, ty, tz])
                    } else {
                        None
                    };
                    (qx, qy, qz, qw, time, tr)
                } else {
                    let qx = read_f32(bytes, pos).unwrap_or(0.0);
                    let qy = read_f32(bytes, pos + 4).unwrap_or(0.0);
                    let qz = read_f32(bytes, pos + 8).unwrap_or(0.0);
                    let qw = read_f32(bytes, pos + 12).unwrap_or(1.0);
                    let time = read_f32(bytes, pos + 16).unwrap_or(0.0);
                    let tr = if has_trans {
                        let tx = read_f32(bytes, pos + 20).unwrap_or(0.0);
                        let ty = read_f32(bytes, pos + 24).unwrap_or(0.0);
                        let tz = read_f32(bytes, pos + 28).unwrap_or(0.0);
                        Some([tx, ty, tz])
                    } else {
                        None
                    };
                    (qx, qy, qz, qw, time, tr)
                };

                // Verified against GTA SA `CAnimManager::LoadAnimFile_ANP23` & RenderWare `RtQuatUnitConvertToMatrix`:
                // ANP3 stores direct RenderWare runtime quaternions (NO conjugation; only legacy ANPK conjugates on load).
                frames.push(IfpKeyframe {
                    time,
                    rotation: normalize_quat([qx, qy, qz, qw]),
                    translation,
                    scale: None,
                });
                pos += stride;
            }

            tracks.push(IfpBoneTrack {
                bone_name,
                bone_id,
                keyframe_type: if has_trans {
                    KeyframeType::RotationTranslation
                } else {
                    KeyframeType::Rotation
                },
                frames,
            });
        }

        animations.push(IfpAnimation {
            name: anim_name,
            tracks,
        });
    }

    Ok(IfpArchive {
        version: IfpVersion::Anp3,
        internal_name,
        animations,
    })
}

fn parse_anpk(bytes: &[u8]) -> Result<IfpArchive, String> {
    if bytes.len() < 16 {
        return Err("Arquivo ANPK truncado.".into());
    }
    let mut pos = 8usize; // skip ANPK + size

    // Expect INFO
    if bytes.get(pos..pos + 4) != Some(b"INFO") {
        return Err("Bloco INFO esperado no início do arquivo ANPK.".into());
    }
    let info_size = read_u32(bytes, pos + 4).unwrap_or(0) as usize;
    pos += 8;
    if pos + 4 > bytes.len() {
        return Err("Bloco INFO truncado.".into());
    }
    let num_anims = read_u32(bytes, pos).unwrap_or(0) as usize;
    let name_end = (pos + info_size).min(bytes.len());
    let internal_name = read_cstr(&bytes[pos + 4..name_end]);
    pos = (pos + align4(info_size)).min(bytes.len());

    let mut animations = Vec::with_capacity(num_anims.min(4096));

    for _ in 0..num_anims {
        if pos + 8 > bytes.len() {
            break;
        }
        // NAME chunk
        if bytes.get(pos..pos + 4) != Some(b"NAME") {
            break;
        }
        let name_size = read_u32(bytes, pos + 4).unwrap_or(0) as usize;
        pos += 8;
        let name_end = (pos + name_size).min(bytes.len());
        let anim_name = read_cstr(&bytes[pos..name_end]);
        pos = (pos + align4(name_size)).min(bytes.len());

        // DGAN chunk
        if bytes.get(pos..pos + 4) != Some(b"DGAN") {
            break;
        }
        let dgan_size = read_u32(bytes, pos + 4).unwrap_or(0) as usize;
        let dgan_start = pos + 8;
        let dgan_end = (dgan_start + align4(dgan_size)).min(bytes.len());
        pos = dgan_start;

        let mut tracks = Vec::new();
        if bytes.get(pos..pos + 4) == Some(b"INFO") {
            let dinfo_size = read_u32(bytes, pos + 4).unwrap_or(0) as usize;
            let num_objects = read_u32(bytes, pos + 8).unwrap_or(0) as usize;
            pos = (pos + 8 + align4(dinfo_size)).min(dgan_end);

            for _ in 0..num_objects {
                if pos + 8 > dgan_end || bytes.get(pos..pos + 4) != Some(b"CPAN") {
                    break;
                }
                let cpan_size = read_u32(bytes, pos + 4).unwrap_or(0) as usize;
                let cpan_start = pos + 8;
                let cpan_end = (cpan_start + align4(cpan_size)).min(dgan_end);
                let mut cp = cpan_start;

                if cp + 8 <= cpan_end && bytes.get(cp..cp + 4) == Some(b"ANIM") {
                    let anim_hdr_size = read_u32(bytes, cp + 4).unwrap_or(0) as usize;
                    cp += 8;
                    if cp + 44 <= cpan_end {
                        let bone_name = read_cstr(&bytes[cp..cp + 28]);
                        let num_frames = read_i32(bytes, cp + 28).unwrap_or(0).max(0) as usize;
                        let bone_id = if anim_hdr_size >= 48 && cp + 48 <= cpan_end {
                            read_i32(bytes, cp + 44).unwrap_or(-1)
                        } else {
                            -1
                        };
                        cp = (cp + align4(anim_hdr_size)).min(cpan_end);

                        let mut frames = Vec::new();
                        let mut ktype = KeyframeType::Rotation;
                        if cp + 8 <= cpan_end {
                            let tag = &bytes[cp..cp + 4];
                            let _kf_size = read_u32(bytes, cp + 4).unwrap_or(0) as usize;
                            cp += 8;
                            match tag {
                                b"KR00" => {
                                    ktype = KeyframeType::Rotation;
                                    for _ in 0..num_frames {
                                        if cp + 20 > cpan_end {
                                            break;
                                        }
                                        let qx = read_f32(bytes, cp).unwrap_or(0.0);
                                        let qy = read_f32(bytes, cp + 4).unwrap_or(0.0);
                                        let qz = read_f32(bytes, cp + 8).unwrap_or(0.0);
                                        let qw = read_f32(bytes, cp + 12).unwrap_or(1.0);
                                        let time = read_f32(bytes, cp + 16).unwrap_or(0.0);
                                        frames.push(IfpKeyframe {
                                            time,
                                            rotation: normalize_quat([-qx, -qy, -qz, qw]),
                                            translation: None,
                                            scale: None,
                                        });
                                        cp += 20;
                                    }
                                }
                                b"KRT0" => {
                                    ktype = KeyframeType::RotationTranslation;
                                    for _ in 0..num_frames {
                                        if cp + 32 > cpan_end {
                                            break;
                                        }
                                        let qx = read_f32(bytes, cp).unwrap_or(0.0);
                                        let qy = read_f32(bytes, cp + 4).unwrap_or(0.0);
                                        let qz = read_f32(bytes, cp + 8).unwrap_or(0.0);
                                        let qw = read_f32(bytes, cp + 12).unwrap_or(1.0);
                                        let tx = read_f32(bytes, cp + 16).unwrap_or(0.0);
                                        let ty = read_f32(bytes, cp + 20).unwrap_or(0.0);
                                        let tz = read_f32(bytes, cp + 24).unwrap_or(0.0);
                                        let time = read_f32(bytes, cp + 28).unwrap_or(0.0);
                                        frames.push(IfpKeyframe {
                                            time,
                                            rotation: normalize_quat([-qx, -qy, -qz, qw]),
                                            translation: Some([tx, ty, tz]),
                                            scale: None,
                                        });
                                        cp += 32;
                                    }
                                }
                                b"KRTS" => {
                                    ktype = KeyframeType::RotationTranslationScale;
                                    for _ in 0..num_frames {
                                        if cp + 44 > cpan_end {
                                            break;
                                        }
                                        let qx = read_f32(bytes, cp).unwrap_or(0.0);
                                        let qy = read_f32(bytes, cp + 4).unwrap_or(0.0);
                                        let qz = read_f32(bytes, cp + 8).unwrap_or(0.0);
                                        let qw = read_f32(bytes, cp + 12).unwrap_or(1.0);
                                        let tx = read_f32(bytes, cp + 16).unwrap_or(0.0);
                                        let ty = read_f32(bytes, cp + 20).unwrap_or(0.0);
                                        let tz = read_f32(bytes, cp + 24).unwrap_or(0.0);
                                        let sx = read_f32(bytes, cp + 28).unwrap_or(1.0);
                                        let sy = read_f32(bytes, cp + 32).unwrap_or(1.0);
                                        let sz = read_f32(bytes, cp + 36).unwrap_or(1.0);
                                        let time = read_f32(bytes, cp + 40).unwrap_or(0.0);
                                        frames.push(IfpKeyframe {
                                            time,
                                            rotation: normalize_quat([-qx, -qy, -qz, qw]),
                                            translation: Some([tx, ty, tz]),
                                            scale: Some([sx, sy, sz]),
                                        });
                                        cp += 44;
                                    }
                                }
                                _ => {}
                            }
                        }
                        tracks.push(IfpBoneTrack {
                            bone_name,
                            bone_id,
                            keyframe_type: ktype,
                            frames,
                        });
                    }
                }
                pos = cpan_end;
            }
        }

        animations.push(IfpAnimation {
            name: anim_name,
            tracks,
        });
        pos = dgan_end;
    }

    Ok(IfpArchive {
        version: IfpVersion::Anpk,
        internal_name,
        animations,
    })
}

impl IfpArchive {
    /// Parse an `.ifp` archive (`ANPK` or `ANP3`).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 8 {
            return Err("Arquivo IFP muito pequeno.".into());
        }
        match &bytes[0..4] {
            b"ANP3" => parse_anp3(bytes),
            b"ANPK" => parse_anpk(bytes),
            other => Err(format!(
                "Formato IFP desconhecido (esperado ANPK ou ANP3, encontrado {:?}).",
                String::from_utf8_lossy(other)
            )),
        }
    }

    /// Serialize this `.ifp` archive back to binary bytes in its configured version (`ANPK` or `ANP3`).
    pub fn to_bytes(&self) -> Vec<u8> {
        match self.version {
            IfpVersion::Anp3 => self.to_anp3_bytes(),
            IfpVersion::Anpk => self.to_anpk_bytes(),
        }
    }

    fn to_anp3_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"ANP3");
        out.extend_from_slice(&0u32.to_le_bytes()); // offset_eof placeholder
        write_fixed_cstr(&mut out, &self.internal_name, 24);
        out.extend_from_slice(&(self.animations.len() as u32).to_le_bytes());

        for anim in &self.animations {
            write_fixed_cstr(&mut out, &anim.name, 24);
            out.extend_from_slice(&(anim.tracks.len() as u32).to_le_bytes());
            let frame_data_bytes: usize = anim
                .tracks
                .iter()
                .map(|t| {
                    let stride = match t.keyframe_type {
                        KeyframeType::Rotation => 10,
                        _ => 16,
                    };
                    t.frames.len() * stride
                })
                .sum();
            out.extend_from_slice(&(frame_data_bytes as u32).to_le_bytes());
            out.extend_from_slice(&1u32.to_le_bytes()); // unknown (typically 1)

            for track in &anim.tracks {
                write_fixed_cstr(&mut out, &track.bone_name, 24);
                let has_trans = !matches!(track.keyframe_type, KeyframeType::Rotation);
                let frame_type: u32 = if has_trans { 4 } else { 3 };
                out.extend_from_slice(&frame_type.to_le_bytes());
                out.extend_from_slice(&(track.frames.len() as u32).to_le_bytes());
                out.extend_from_slice(&track.bone_id.to_le_bytes());

                for f in &track.frames {
                    // ANP3 stores direct RenderWare runtime quaternions (not conjugated)
                    let qx = clamp_i16(f.rotation[0] * 4096.0);
                    let qy = clamp_i16(f.rotation[1] * 4096.0);
                    let qz = clamp_i16(f.rotation[2] * 4096.0);
                    let qw = clamp_i16(f.rotation[3] * 4096.0);
                    let t_ticks = clamp_i16(f.time * 60.0);
                    out.extend_from_slice(&qx.to_le_bytes());
                    out.extend_from_slice(&qy.to_le_bytes());
                    out.extend_from_slice(&qz.to_le_bytes());
                    out.extend_from_slice(&qw.to_le_bytes());
                    out.extend_from_slice(&t_ticks.to_le_bytes());
                    if has_trans {
                        let tr = f.translation.unwrap_or([0.0; 3]);
                        out.extend_from_slice(&clamp_i16(tr[0] * 1024.0).to_le_bytes());
                        out.extend_from_slice(&clamp_i16(tr[1] * 1024.0).to_le_bytes());
                        out.extend_from_slice(&clamp_i16(tr[2] * 1024.0).to_le_bytes());
                    }
                }
            }
        }

        let offset_eof = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&offset_eof.to_le_bytes());
        out
    }

    fn write_anpk_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
        out.extend_from_slice(tag);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        let pad = align4(payload.len()) - payload.len();
        for _ in 0..pad {
            out.push(0);
        }
    }

    fn to_anpk_bytes(&self) -> Vec<u8> {
        let mut body = Vec::new();

        // INFO
        let mut info = Vec::new();
        info.extend_from_slice(&(self.animations.len() as u32).to_le_bytes());
        info.extend_from_slice(self.internal_name.as_bytes());
        info.push(0);
        Self::write_anpk_chunk(&mut body, b"INFO", &info);

        for anim in &self.animations {
            let mut name_buf = anim.name.as_bytes().to_vec();
            name_buf.push(0);
            Self::write_anpk_chunk(&mut body, b"NAME", &name_buf);

            let mut dgan = Vec::new();
            let mut dinfo = Vec::new();
            dinfo.extend_from_slice(&(anim.tracks.len() as u32).to_le_bytes());
            dinfo.extend_from_slice(&0u32.to_le_bytes());
            Self::write_anpk_chunk(&mut dgan, b"INFO", &dinfo);

            for track in &anim.tracks {
                let mut cpan = Vec::new();

                let mut anim_hdr = Vec::new();
                write_fixed_cstr(&mut anim_hdr, &track.bone_name, 28);
                anim_hdr.extend_from_slice(&(track.frames.len() as i32).to_le_bytes());
                anim_hdr.extend_from_slice(&0i32.to_le_bytes());
                anim_hdr.extend_from_slice(&(-1i32).to_le_bytes());
                anim_hdr.extend_from_slice(&(-1i32).to_le_bytes());
                anim_hdr.extend_from_slice(&track.bone_id.to_le_bytes());
                Self::write_anpk_chunk(&mut cpan, b"ANIM", &anim_hdr);

                let mut kf_buf = Vec::new();
                let tag = match track.keyframe_type {
                    KeyframeType::Rotation => {
                        for f in &track.frames {
                            for v in [-f.rotation[0], -f.rotation[1], -f.rotation[2], f.rotation[3], f.time] {
                                kf_buf.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                        b"KR00"
                    }
                    KeyframeType::RotationTranslation => {
                        for f in &track.frames {
                            let tr = f.translation.unwrap_or([0.0; 3]);
                            for v in [
                                -f.rotation[0],
                                -f.rotation[1],
                                -f.rotation[2],
                                f.rotation[3],
                                tr[0],
                                tr[1],
                                tr[2],
                                f.time,
                            ] {
                                kf_buf.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                        b"KRT0"
                    }
                    KeyframeType::RotationTranslationScale => {
                        for f in &track.frames {
                            let tr = f.translation.unwrap_or([0.0; 3]);
                            let sc = f.scale.unwrap_or([1.0; 3]);
                            for v in [
                                -f.rotation[0],
                                -f.rotation[1],
                                -f.rotation[2],
                                f.rotation[3],
                                tr[0],
                                tr[1],
                                tr[2],
                                sc[0],
                                sc[1],
                                sc[2],
                                f.time,
                            ] {
                                kf_buf.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                        b"KRTS"
                    }
                };
                Self::write_anpk_chunk(&mut cpan, tag, &kf_buf);
                Self::write_anpk_chunk(&mut dgan, b"CPAN", &cpan);
            }
            Self::write_anpk_chunk(&mut body, b"DGAN", &dgan);
        }

        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(b"ANPK");
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    /// Remove translation keyframes from an animation (`KRT0`/`KRTS` -> `KR00`), matching GTAAnimManager's "Remove Trans Key".
    pub fn remove_translation_keys(&mut self, anim_index: usize) -> Result<usize, String> {
        let anim = self
            .animations
            .get_mut(anim_index)
            .ok_or_else(|| format!("Animação #{anim_index} inválida."))?;
        let mut modified_tracks = 0usize;
        for track in &mut anim.tracks {
            if !matches!(track.keyframe_type, KeyframeType::Rotation) {
                track.keyframe_type = KeyframeType::Rotation;
                for f in &mut track.frames {
                    f.translation = None;
                    f.scale = None;
                }
                modified_tracks += 1;
            }
        }
        Ok(modified_tracks)
    }

    /// Merge animations from another IFP (`replace_existing = false` -> Append, `true` -> Replace).
    /// Returns `(added_count, replaced_count)`.
    pub fn merge_from(&mut self, other: &IfpArchive, replace_existing: bool) -> (usize, usize) {
        let mut added = 0usize;
        let mut replaced = 0usize;
        for incoming in &other.animations {
            if let Some(existing) = self
                .animations
                .iter_mut()
                .find(|a| a.name.eq_ignore_ascii_case(&incoming.name))
            {
                if replace_existing {
                    *existing = incoming.clone();
                    replaced += 1;
                }
            } else {
                self.animations.push(incoming.clone());
                added += 1;
            }
        }
        (added, replaced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ifp_anp3_and_anpk_roundtrip_and_remove_trans_key() {
        let mut archive = IfpArchive {
            version: IfpVersion::Anp3,
            internal_name: "ped".to_string(),
            animations: vec![IfpAnimation {
                name: "WALK_civi".to_string(),
                tracks: vec![
                    IfpBoneTrack {
                        bone_name: "Root".to_string(),
                        bone_id: 0,
                        keyframe_type: KeyframeType::RotationTranslation,
                        frames: vec![
                            IfpKeyframe {
                                time: 0.0,
                                rotation: [0.0, 0.0, 0.0, 1.0],
                                translation: Some([0.0, 0.0, 1.0]),
                                scale: None,
                            },
                            IfpKeyframe {
                                time: 0.5,
                                rotation: [0.0, 0.0, 0.38268, 0.92388],
                                translation: Some([0.0, 1.5, 1.0]),
                                scale: None,
                            },
                        ],
                    },
                    IfpBoneTrack {
                        bone_name: "R UpperArm".to_string(),
                        bone_id: 22,
                        keyframe_type: KeyframeType::Rotation,
                        frames: vec![IfpKeyframe {
                            time: 0.0,
                            rotation: [0.1, 0.0, 0.0, 0.995],
                            translation: None,
                            scale: None,
                        }],
                    },
                ],
            }],
        };

        // ANP3 round-trip (verify direct non-conjugated quaternion encoding in raw bytes!)
        let anp3_bytes = archive.to_bytes();
        assert_eq!(&anp3_bytes[0..4], b"ANP3");
        let parsed_anp3 = IfpArchive::from_bytes(&anp3_bytes).unwrap();
        assert_eq!(parsed_anp3.version, IfpVersion::Anp3);
        assert_eq!(parsed_anp3.animations.len(), 1);
        assert_eq!(parsed_anp3.animations[0].name, "WALK_civi");
        assert!(parsed_anp3.animations[0].has_translation());
        assert!((parsed_anp3.animations[0].duration() - 0.5).abs() < 0.02);
        // Check positive qz preserved without unintended conjugation
        let q1 = parsed_anp3.animations[0].tracks[0].frames[1].rotation;
        assert!((q1[2] - 0.38268).abs() < 0.002);
        assert!((q1[3] - 0.92388).abs() < 0.002);
        // Verify raw int16 qz on disk is positive (+1567, not -1567)
        let kf1_off = 36 + 36 + 36 + 16;
        let raw_qz = i16::from_le_bytes([anp3_bytes[kf1_off + 4], anp3_bytes[kf1_off + 5]]);
        assert!(raw_qz > 1500, "expected positive raw ANP3 qz, got {raw_qz}");

        // Convert to ANPK & round-trip
        let mut anpk_archive = parsed_anp3;
        anpk_archive.version = IfpVersion::Anpk;
        let anpk_bytes = anpk_archive.to_bytes();
        assert_eq!(&anpk_bytes[0..4], b"ANPK");
        let mut parsed_anpk = IfpArchive::from_bytes(&anpk_bytes).unwrap();
        assert_eq!(parsed_anpk.version, IfpVersion::Anpk);
        assert_eq!(parsed_anpk.animations[0].tracks.len(), 2);
        assert_eq!(parsed_anpk.animations[0].tracks[1].bone_id, 22);

        // Remove Trans Key
        let stripped = parsed_anpk.remove_translation_keys(0).unwrap();
        assert_eq!(stripped, 1);
        assert!(!parsed_anpk.animations[0].has_translation());

        // Merge Append vs Replace
        let (added, replaced) = archive.merge_from(&parsed_anpk, false);
        assert_eq!((added, replaced), (0, 0));
        let (added2, replaced2) = archive.merge_from(&parsed_anpk, true);
        assert_eq!((added2, replaced2), (0, 1));
    }
}
