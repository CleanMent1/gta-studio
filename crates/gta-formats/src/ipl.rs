use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const BNRY_MAGIC: &[u8; 4] = b"bnry";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecompiledIpl {
    pub is_binary: bool,
    pub inst_count: usize,
    pub cars_count: usize,
    pub text: String,
}

fn read_i32(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_f32(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Decompile a GTA SA binary IPL (`bnry`) into readable text `.ipl`, or return text IPLs directly.
/// Optional `id_to_name` enriches `inst` lines with real DFF model names instead of `"dummy"`.
pub fn decompile_ipl(
    bytes: &[u8],
    source_name: &str,
    id_to_name: Option<&HashMap<u32, String>>,
) -> Result<DecompiledIpl, String> {
    if bytes.len() < 4 || &bytes[0..4] != BNRY_MAGIC {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let inst_count = text
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('#') && t.contains(',')
            })
            .count();
        return Ok(DecompiledIpl {
            is_binary: false,
            inst_count,
            cars_count: 0,
            text,
        });
    }

    if bytes.len() < 76 {
        return Err("Binary IPL header truncated (< 76 bytes)".into());
    }

    let inst_count = read_u32(bytes, 4) as usize;
    let cars_count = read_u32(bytes, 20) as usize;
    let inst_offset = read_u32(bytes, 28) as usize;
    let cars_offset = read_u32(bytes, 60) as usize;

    let mut out = String::new();
    out.push_str(&format!("# IPL decompiled from binary IPL: {source_name}\n"));
    out.push_str(&format!("# Instances: {inst_count}, Parked Cars: {cars_count}\n\n"));

    out.push_str("inst\n");
    for i in 0..inst_count {
        let off = inst_offset + i * 40;
        if off + 40 > bytes.len() {
            break;
        }
        let px = read_f32(bytes, off);
        let py = read_f32(bytes, off + 4);
        let pz = read_f32(bytes, off + 8);
        let rx = read_f32(bytes, off + 12);
        let ry = read_f32(bytes, off + 16);
        let rz = read_f32(bytes, off + 20);
        let rw = read_f32(bytes, off + 24);
        let model_id = read_u32(bytes, off + 28);
        let interior = read_i32(bytes, off + 32);
        let lod = read_i32(bytes, off + 36);

        let model_name = id_to_name
            .and_then(|m| m.get(&model_id))
            .map(|s| s.as_str())
            .unwrap_or("dummy");

        out.push_str(&format!(
            "{model_id}, {model_name}, {interior}, {px:.5}, {py:.5}, {pz:.5}, {rx:.6}, {ry:.6}, {rz:.6}, {rw:.6}, {lod}\n"
        ));
    }
    out.push_str("end\n");

    if cars_count > 0 {
        out.push_str("\ncars\n");
        for i in 0..cars_count {
            let off = cars_offset + i * 48;
            if off + 48 > bytes.len() {
                break;
            }
            let px = read_f32(bytes, off);
            let py = read_f32(bytes, off + 4);
            let pz = read_f32(bytes, off + 8);
            let angle = read_f32(bytes, off + 12);
            let car_id = read_i32(bytes, off + 16);
            let color1 = read_i32(bytes, off + 20);
            let color2 = read_i32(bytes, off + 24);
            let force_spawn = read_i32(bytes, off + 28);
            let alarm = read_i32(bytes, off + 32);
            let door_lock = read_i32(bytes, off + 36);
            let u1 = read_i32(bytes, off + 40);
            let u2 = read_i32(bytes, off + 44);

            out.push_str(&format!(
                "{px:.4}, {py:.4}, {pz:.4}, {angle:.4}, {car_id}, {color1}, {color2}, {force_spawn}, {alarm}, {door_lock}, {u1}, {u2}\n"
            ));
        }
        out.push_str("end\n");
    }

    Ok(DecompiledIpl {
        is_binary: true,
        inst_count,
        cars_count,
        text: out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decompile_synthetic_binary_ipl() {
        let mut buf = vec![0u8; 76 + 40];
        buf[0..4].copy_from_slice(BNRY_MAGIC);
        buf[4..8].copy_from_slice(&1u32.to_le_bytes()); // 1 inst
        buf[28..32].copy_from_slice(&76u32.to_le_bytes()); // inst_offset = 76

        let off = 76;
        buf[off..off + 4].copy_from_slice(&100.5f32.to_le_bytes());
        buf[off + 4..off + 8].copy_from_slice(&(-200.25f32).to_le_bytes());
        buf[off + 8..off + 12].copy_from_slice(&12.0f32.to_le_bytes());
        buf[off + 24..off + 28].copy_from_slice(&1.0f32.to_le_bytes()); // qw = 1
        buf[off + 28..off + 32].copy_from_slice(&1234u32.to_le_bytes()); // id = 1234
        buf[off + 36..off + 40].copy_from_slice(&(-1i32).to_le_bytes()); // lod = -1

        let mut names = HashMap::new();
        names.insert(1234, "my_building".to_string());
        let res = decompile_ipl(&buf, "test_stream0.ipl", Some(&names)).unwrap();
        assert!(res.is_binary);
        assert_eq!(res.inst_count, 1);
        assert!(res.text.contains("1234, my_building, 0, 100.50000, -200.25000, 12.00000"));
    }
}
