use serde::{Deserialize, Serialize};

/// Collision archive version (`COLL` = GTA III/VC, `COL2`/`COL3`/`COL4` = GTA SA).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColVersion {
    Col1,
    Col2,
    Col3,
    Col4,
}

impl ColVersion {
    pub fn label(self) -> &'static str {
        match self {
            Self::Col1 => "COLL (III/VC)",
            Self::Col2 => "COL2 (SA)",
            Self::Col3 => "COL3 (SA + Shadow)",
            Self::Col4 => "COL4 (SA Ext)",
        }
    }
}

/// Bounding volume for a collision model.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub sphere_center: [f32; 3],
    pub sphere_radius: f32,
}

/// Collision sphere primitive.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColSphere {
    pub center: [f32; 3],
    pub radius: f32,
    pub material: u8,
    pub flags: u8,
    pub light: u8,
}

/// Axis-aligned collision box primitive.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub material: u8,
    pub flags: u8,
    pub light: u8,
}

/// Single parsed collision model from a `.col` archive or embedded DFF chunk (`0x0253F2FA`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColModel {
    pub version: ColVersion,
    pub version_label: String,
    pub model_name: String,
    pub model_id: u16,
    pub bounds: ColBounds,
    pub spheres: Vec<ColSphere>,
    pub boxes: Vec<ColBox>,
    /// Flat vertex coordinates `[x, y, z, ...]` for the collision mesh.
    pub mesh_vertices: Vec<f32>,
    /// Flat triangle indices `[a, b, c, ...]` for the collision mesh.
    pub mesh_indices: Vec<u32>,
    /// Surface material ID per face in `mesh_indices` (1 byte per triangle).
    pub mesh_materials: Vec<u8>,
    /// COL3/COL4 shadow mesh vertices `[x, y, z, ...]`.
    pub shadow_vertices: Vec<f32>,
    /// COL3/COL4 shadow mesh triangle indices `[a, b, c, ...]`.
    pub shadow_indices: Vec<u32>,
}

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let s = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_i16_le(buf: &[u8], off: usize) -> Option<i16> {
    let s = buf.get(off..off + 2)?;
    Some(i16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let s = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_f32_le(buf: &[u8], off: usize) -> Option<f32> {
    let s = buf.get(off..off + 4)?;
    Some(f32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_vec3(buf: &[u8], off: usize) -> Option<[f32; 3]> {
    Some([
        read_f32_le(buf, off)?,
        read_f32_le(buf, off + 4)?,
        read_f32_le(buf, off + 8)?,
    ])
}

fn parse_col1_body(
    block: &[u8],
    model_name: String,
    model_id: u16,
) -> Result<ColModel, String> {
    if block.len() < 72 {
        return Err("Bloco COLL v1 truncado.".into());
    }
    // Bounds at offset 32: sphere_radius (f32), sphere_center (vec3), min (vec3), max (vec3)
    let sphere_radius = read_f32_le(block, 32).ok_or("Bounds COLL inválidos")?;
    let sphere_center = read_vec3(block, 36).ok_or("Bounds COLL inválidos")?;
    let min = read_vec3(block, 48).ok_or("Bounds COLL inválidos")?;
    let max = read_vec3(block, 60).ok_or("Bounds COLL inválidos")?;
    let bounds = ColBounds {
        min,
        max,
        sphere_center,
        sphere_radius,
    };

    let mut pos = 72usize;
    let num_spheres = read_u32_le(block, pos).unwrap_or(0) as usize;
    pos += 4;
    let mut spheres = Vec::with_capacity(num_spheres.min(4096));
    for _ in 0..num_spheres {
        if pos + 20 > block.len() {
            break;
        }
        let radius = read_f32_le(block, pos).unwrap_or(0.0);
        let center = read_vec3(block, pos + 4).unwrap_or([0.0; 3]);
        let material = block[pos + 16];
        let flags = block[pos + 17];
        let light = block[pos + 19];
        spheres.push(ColSphere {
            center,
            radius,
            material,
            flags,
            light,
        });
        pos += 20;
    }

    // num_unknown (u32) — unused in GTA III/VC
    if pos + 4 <= block.len() {
        let num_unknown = read_u32_le(block, pos).unwrap_or(0) as usize;
        pos = pos.saturating_add(4 + num_unknown * 24);
    }

    let num_boxes = read_u32_le(block, pos).unwrap_or(0) as usize;
    pos += 4;
    let mut boxes = Vec::with_capacity(num_boxes.min(4096));
    for _ in 0..num_boxes {
        if pos + 28 > block.len() {
            break;
        }
        let bmin = read_vec3(block, pos).unwrap_or([0.0; 3]);
        let bmax = read_vec3(block, pos + 12).unwrap_or([0.0; 3]);
        let material = block[pos + 24];
        let flags = block[pos + 25];
        let light = block[pos + 27];
        boxes.push(ColBox {
            min: bmin,
            max: bmax,
            material,
            flags,
            light,
        });
        pos += 28;
    }

    let num_verts = read_u32_le(block, pos).unwrap_or(0) as usize;
    pos += 4;
    let mut mesh_vertices = Vec::with_capacity(num_verts.min(65536) * 3);
    for _ in 0..num_verts {
        if pos + 12 > block.len() {
            break;
        }
        let v = read_vec3(block, pos).unwrap_or([0.0; 3]);
        mesh_vertices.extend_from_slice(&v);
        pos += 12;
    }
    let actual_verts = mesh_vertices.len() / 3;

    let num_faces = read_u32_le(block, pos).unwrap_or(0) as usize;
    pos += 4;
    let mut mesh_indices = Vec::with_capacity(num_faces.min(131072) * 3);
    let mut mesh_materials = Vec::with_capacity(num_faces.min(131072));
    for _ in 0..num_faces {
        if pos + 16 > block.len() {
            break;
        }
        let a = read_u32_le(block, pos).unwrap_or(0);
        let b = read_u32_le(block, pos + 4).unwrap_or(0);
        let c = read_u32_le(block, pos + 8).unwrap_or(0);
        let mat = block[pos + 12];
        if (a as usize) < actual_verts && (b as usize) < actual_verts && (c as usize) < actual_verts
        {
            mesh_indices.push(a);
            mesh_indices.push(b);
            mesh_indices.push(c);
            mesh_materials.push(mat);
        }
        pos += 16;
    }

    Ok(ColModel {
        version: ColVersion::Col1,
        version_label: ColVersion::Col1.label().to_string(),
        model_name,
        model_id,
        bounds,
        spheres,
        boxes,
        mesh_vertices,
        mesh_indices,
        mesh_materials,
        shadow_vertices: Vec::new(),
        shadow_indices: Vec::new(),
    })
}

fn parse_col234_body(
    version: ColVersion,
    block: &[u8],
    model_name: String,
    model_id: u16,
) -> Result<ColModel, String> {
    if block.len() < 108 {
        return Err("Bloco COL2/COL3 truncado.".into());
    }
    // COL2/3/4 Bounds at offset 32: min (vec3), max (vec3), sphere_center (vec3), sphere_radius (f32)
    let min = read_vec3(block, 32).ok_or("Bounds COL2/3 inválidos")?;
    let max = read_vec3(block, 44).ok_or("Bounds COL2/3 inválidos")?;
    let sphere_center = read_vec3(block, 56).ok_or("Bounds COL2/3 inválidos")?;
    let sphere_radius = read_f32_le(block, 68).ok_or("Bounds COL2/3 inválidos")?;
    let bounds = ColBounds {
        min,
        max,
        sphere_center,
        sphere_radius,
    };

    // All internal offsets in COL2/3/4 are relative to byte offset 4 (immediately after the 4CC magic)
    let num_spheres = read_u16_le(block, 72).unwrap_or(0) as usize;
    let num_boxes = read_u16_le(block, 74).unwrap_or(0) as usize;
    let num_faces = read_u16_le(block, 76).unwrap_or(0) as usize;
    let _num_lines = block[78];
    let _flags = read_u32_le(block, 80).unwrap_or(0);

    let spheres_off = read_u32_le(block, 84).unwrap_or(0) as usize + 4;
    let boxes_off = read_u32_le(block, 88).unwrap_or(0) as usize + 4;
    let _lines_off = read_u32_le(block, 92).unwrap_or(0) as usize + 4;
    let verts_off = read_u32_le(block, 96).unwrap_or(0) as usize + 4;
    let faces_off = read_u32_le(block, 100).unwrap_or(0) as usize + 4;
    let _tri_planes_off = read_u32_le(block, 104).unwrap_or(0) as usize + 4;

    // Spheres: center (vec3), radius (f32), surface (4 bytes)
    let mut spheres = Vec::with_capacity(num_spheres);
    for i in 0..num_spheres {
        let p = spheres_off + i * 20;
        if p + 20 > block.len() {
            break;
        }
        let center = read_vec3(block, p).unwrap_or([0.0; 3]);
        let radius = read_f32_le(block, p + 12).unwrap_or(0.0);
        spheres.push(ColSphere {
            center,
            radius,
            material: block[p + 16],
            flags: block[p + 17],
            light: block[p + 19],
        });
    }

    // Boxes: min (vec3), max (vec3), surface (4 bytes)
    let mut boxes = Vec::with_capacity(num_boxes);
    for i in 0..num_boxes {
        let p = boxes_off + i * 28;
        if p + 28 > block.len() {
            break;
        }
        let bmin = read_vec3(block, p).unwrap_or([0.0; 3]);
        let bmax = read_vec3(block, p + 12).unwrap_or([0.0; 3]);
        boxes.push(ColBox {
            min: bmin,
            max: bmax,
            material: block[p + 24],
            flags: block[p + 25],
            light: block[p + 27],
        });
    }

    // Collision Mesh Faces (8 bytes each: a u16, b u16, c u16, mat u8, light u8)
    let mut mesh_indices = Vec::with_capacity(num_faces * 3);
    let mut mesh_materials = Vec::with_capacity(num_faces);
    let mut max_vert_idx: Option<usize> = None;
    for i in 0..num_faces {
        let p = faces_off + i * 8;
        if p + 8 > block.len() {
            break;
        }
        let a = read_u16_le(block, p).unwrap_or(0) as usize;
        let b = read_u16_le(block, p + 2).unwrap_or(0) as usize;
        let c = read_u16_le(block, p + 4).unwrap_or(0) as usize;
        let mat = block[p + 6];
        let local_max = a.max(b).max(c);
        max_vert_idx = Some(max_vert_idx.map_or(local_max, |m| m.max(local_max)));
        mesh_indices.push(a as u32);
        mesh_indices.push(b as u32);
        mesh_indices.push(c as u32);
        mesh_materials.push(mat);
    }

    // Compressed i16 vertices (divide by 128.0)
    let mut mesh_vertices = Vec::new();
    if let Some(max_idx) = max_vert_idx {
        let count = max_idx + 1;
        mesh_vertices.reserve(count * 3);
        for i in 0..count {
            let p = verts_off + i * 6;
            if p + 6 > block.len() {
                break;
            }
            let x = read_i16_le(block, p).unwrap_or(0) as f32 / 128.0;
            let y = read_i16_le(block, p + 2).unwrap_or(0) as f32 / 128.0;
            let z = read_i16_le(block, p + 4).unwrap_or(0) as f32 / 128.0;
            mesh_vertices.push(x);
            mesh_vertices.push(y);
            mesh_vertices.push(z);
        }
    }
    // Filter out any faces whose indices exceeded available vertex bytes
    let actual_verts = (mesh_vertices.len() / 3) as u32;
    if actual_verts > 0 {
        let mut clean_idx = Vec::with_capacity(mesh_indices.len());
        let mut clean_mat = Vec::with_capacity(mesh_materials.len());
        for (fi, tri) in mesh_indices.chunks_exact(3).enumerate() {
            if tri[0] < actual_verts && tri[1] < actual_verts && tri[2] < actual_verts {
                clean_idx.extend_from_slice(tri);
                clean_mat.push(mesh_materials[fi]);
            }
        }
        mesh_indices = clean_idx;
        mesh_materials = clean_mat;
    } else {
        mesh_indices.clear();
        mesh_materials.clear();
    }

    // COL3 / COL4 Shadow Mesh
    let mut shadow_vertices = Vec::new();
    let mut shadow_indices = Vec::new();
    if matches!(version, ColVersion::Col3 | ColVersion::Col4) && block.len() >= 120 {
        let num_shadow_faces = read_u32_le(block, 108).unwrap_or(0) as usize;
        let shadow_verts_off = read_u32_le(block, 112).unwrap_or(0) as usize + 4;
        let shadow_faces_off = read_u32_le(block, 116).unwrap_or(0) as usize + 4;

        let mut max_sh_idx: Option<usize> = None;
        for i in 0..num_shadow_faces {
            let p = shadow_faces_off + i * 8;
            if p + 8 > block.len() {
                break;
            }
            let a = read_u16_le(block, p).unwrap_or(0) as usize;
            let b = read_u16_le(block, p + 2).unwrap_or(0) as usize;
            let c = read_u16_le(block, p + 4).unwrap_or(0) as usize;
            let local_max = a.max(b).max(c);
            max_sh_idx = Some(max_sh_idx.map_or(local_max, |m| m.max(local_max)));
            shadow_indices.push(a as u32);
            shadow_indices.push(b as u32);
            shadow_indices.push(c as u32);
        }
        if let Some(max_idx) = max_sh_idx {
            let count = max_idx + 1;
            shadow_vertices.reserve(count * 3);
            for i in 0..count {
                let p = shadow_verts_off + i * 6;
                if p + 6 > block.len() {
                    break;
                }
                let x = read_i16_le(block, p).unwrap_or(0) as f32 / 128.0;
                let y = read_i16_le(block, p + 2).unwrap_or(0) as f32 / 128.0;
                let z = read_i16_le(block, p + 4).unwrap_or(0) as f32 / 128.0;
                shadow_vertices.push(x);
                shadow_vertices.push(y);
                shadow_vertices.push(z);
            }
        }
        let actual_sh = (shadow_vertices.len() / 3) as u32;
        if actual_sh > 0 {
            let mut clean = Vec::with_capacity(shadow_indices.len());
            for tri in shadow_indices.chunks_exact(3) {
                if tri[0] < actual_sh && tri[1] < actual_sh && tri[2] < actual_sh {
                    clean.extend_from_slice(tri);
                }
            }
            shadow_indices = clean;
        } else {
            shadow_indices.clear();
        }
    }

    Ok(ColModel {
        version,
        version_label: version.label().to_string(),
        model_name,
        model_id,
        bounds,
        spheres,
        boxes,
        mesh_vertices,
        mesh_indices,
        mesh_materials,
        shadow_vertices,
        shadow_indices,
    })
}

/// Parse one or more concatenated GTA collision models (`COLL`, `COL2`, `COL3`, `COL4`)
/// from a `.col` archive or an embedded DFF `0x0253F2FA` collision chunk.
pub fn parse_col_archive(bytes: &[u8]) -> Result<Vec<ColModel>, String> {
    let mut models = Vec::new();
    let mut pos = 0usize;

    while pos + 32 <= bytes.len() {
        let fourcc = &bytes[pos..pos + 4];
        let version = match fourcc {
            b"COLL" => ColVersion::Col1,
            b"COL2" => ColVersion::Col2,
            b"COL3" => ColVersion::Col3,
            b"COL4" => ColVersion::Col4,
            _ => {
                if models.is_empty() {
                    return Err(format!(
                        "Cabeçalho COL inválido (esperado COLL/COL2/COL3/COL4, encontrado {:?}).",
                        String::from_utf8_lossy(fourcc)
                    ));
                }
                break;
            }
        };

        let body_size = read_u32_le(bytes, pos + 4).unwrap_or(0) as usize;
        let total_size = body_size.saturating_add(8);
        let end = pos.saturating_add(total_size).min(bytes.len());
        let block = &bytes[pos..end];

        let name_slice = &block[8..30];
        let nul = name_slice
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(name_slice.len());
        let model_name = String::from_utf8_lossy(&name_slice[..nul])
            .trim()
            .to_string();
        let model_id = read_u16_le(block, 30).unwrap_or(0);

        let parsed = match version {
            ColVersion::Col1 => parse_col1_body(block, model_name, model_id)?,
            _ => parse_col234_body(version, block, model_name, model_id)?,
        };
        models.push(parsed);

        if total_size < 32 {
            break;
        }
        pos = end;
    }

    if models.is_empty() {
        return Err("Nenhum modelo de colisão encontrado no arquivo.".into());
    }

    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_synthetic_col1_and_col3_archive() {
        // Build a synthetic COL3 model with 1 sphere, 1 box, 1 mesh triangle, and 1 shadow triangle
        let mut col3 = Vec::<u8>::new();
        col3.extend_from_slice(b"COL3");
        col3.extend_from_slice(&0u32.to_le_bytes()); // size placeholder
        let mut name = [0u8; 22];
        name[..8].copy_from_slice(b"infernus");
        col3.extend_from_slice(&name);
        col3.extend_from_slice(&411u16.to_le_bytes());

        // Bounds (min, max, center, radius)
        for f in [-1.0f32, -2.0, -0.5, 1.0, 2.0, 1.0, 0.0, 0.0, 0.25, 2.5] {
            col3.extend_from_slice(&f.to_le_bytes());
        }
        // Counts: 1 sphere, 1 box, 1 face, 0 lines, pad 0, flags 0
        col3.extend_from_slice(&1u16.to_le_bytes());
        col3.extend_from_slice(&1u16.to_le_bytes());
        col3.extend_from_slice(&1u16.to_le_bytes());
        col3.push(0);
        col3.push(0);
        col3.extend_from_slice(&0u32.to_le_bytes());

        // Offsets (relative to byte 4! Header total = 120 bytes => data starts at 120, rel = 116)
        let spheres_rel = 116u32;
        let boxes_rel = spheres_rel + 20;
        let verts_rel = boxes_rel + 28;
        let faces_rel = verts_rel + 18; // 3 * 6 bytes
        let sh_verts_rel = faces_rel + 8;
        let sh_faces_rel = sh_verts_rel + 18;

        for off in [spheres_rel, boxes_rel, 0, verts_rel, faces_rel, 0] {
            col3.extend_from_slice(&off.to_le_bytes());
        }
        // COL3 shadow header: num_shadow_faces = 1, sh_verts_rel, sh_faces_rel
        col3.extend_from_slice(&1u32.to_le_bytes());
        col3.extend_from_slice(&sh_verts_rel.to_le_bytes());
        col3.extend_from_slice(&sh_faces_rel.to_le_bytes());
        assert_eq!(col3.len(), 120);

        // 1 sphere (center 0,1,0, radius 0.5, surface 1,0,0,0)
        for f in [0.0f32, 1.0, 0.0, 0.5] {
            col3.extend_from_slice(&f.to_le_bytes());
        }
        col3.extend_from_slice(&[1, 0, 0, 0]);

        // 1 box (-1,-1,0 .. 1,1,1, surface 2,0,0,0)
        for f in [-1.0f32, -1.0, 0.0, 1.0, 1.0, 1.0] {
            col3.extend_from_slice(&f.to_le_bytes());
        }
        col3.extend_from_slice(&[2, 0, 0, 0]);

        // 3 compressed i16 vertices (128 = 1.0)
        for v in [0i16, 0, 0, 128, 0, 0, 0, 256, 0] {
            col3.extend_from_slice(&v.to_le_bytes());
        }
        // 1 face (0, 1, 2, mat=5, light=0)
        for u in [0u16, 1, 2] {
            col3.extend_from_slice(&u.to_le_bytes());
        }
        col3.extend_from_slice(&[5, 0]);

        // 3 shadow verts + 1 shadow face
        for v in [0i16, 0, -64, 128, 0, -64, 0, 128, -64] {
            col3.extend_from_slice(&v.to_le_bytes());
        }
        for u in [0u16, 1, 2] {
            col3.extend_from_slice(&u.to_le_bytes());
        }
        col3.extend_from_slice(&[0, 0]);

        // Backpatch COL3 body size (total - 8)
        let sz = (col3.len() - 8) as u32;
        col3[4..8].copy_from_slice(&sz.to_le_bytes());

        let models = parse_col_archive(&col3).unwrap();
        assert_eq!(models.len(), 1);
        let m = &models[0];
        assert_eq!(m.version, ColVersion::Col3);
        assert_eq!(m.model_name, "infernus");
        assert_eq!(m.model_id, 411);
        assert_eq!(m.spheres.len(), 1);
        assert_eq!(m.boxes.len(), 1);
        assert_eq!(m.mesh_vertices.len(), 9);
        assert_eq!(m.mesh_indices, vec![0, 1, 2]);
        assert_eq!(m.shadow_vertices.len(), 9);
        assert_eq!(m.shadow_indices, vec![0, 1, 2]);
        assert!((m.mesh_vertices[7] - 2.0).abs() < 1e-4);
    }
}
