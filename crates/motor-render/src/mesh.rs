use bytemuck::{Pod, Zeroable};

/// Vertex format for 3D and 2D procedural meshes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Texture coordinate (only meaningful on the rect mesh, used for sprites).
    pub uv: [f32; 2],
}

impl Vertex {
    /// Returns the wgpu vertex buffer layout for `Vertex`.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }
}

/// Generates a unit cube centered at the origin (`[-0.5, 0.5]^3`) with outward normals.
pub fn create_box() -> (Vec<Vertex>, Vec<u16>) {
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        // +Z (front)
        (
            [0.0, 0.0, 1.0],
            [
                [-0.5, -0.5, 0.5],
                [0.5, -0.5, 0.5],
                [0.5, 0.5, 0.5],
                [-0.5, 0.5, 0.5],
            ],
        ),
        // -Z (back)
        (
            [0.0, 0.0, -1.0],
            [
                [0.5, -0.5, -0.5],
                [-0.5, -0.5, -0.5],
                [-0.5, 0.5, -0.5],
                [0.5, 0.5, -0.5],
            ],
        ),
        // +X (right)
        (
            [1.0, 0.0, 0.0],
            [
                [0.5, -0.5, 0.5],
                [0.5, -0.5, -0.5],
                [0.5, 0.5, -0.5],
                [0.5, 0.5, 0.5],
            ],
        ),
        // -X (left)
        (
            [-1.0, 0.0, 0.0],
            [
                [-0.5, -0.5, -0.5],
                [-0.5, -0.5, 0.5],
                [-0.5, 0.5, 0.5],
                [-0.5, 0.5, -0.5],
            ],
        ),
        // +Y (top)
        (
            [0.0, 1.0, 0.0],
            [
                [-0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5],
                [0.5, 0.5, -0.5],
                [-0.5, 0.5, -0.5],
            ],
        ),
        // -Y (bottom)
        (
            [0.0, -1.0, 0.0],
            [
                [-0.5, -0.5, -0.5],
                [0.5, -0.5, -0.5],
                [0.5, -0.5, 0.5],
                [-0.5, -0.5, 0.5],
            ],
        ),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (face_idx, (normal, corners)) in faces.iter().enumerate() {
        let base = (face_idx * 4) as u16;
        for &pos in corners {
            vertices.push(Vertex {
                pos,
                normal: *normal,
                uv: [0.0, 0.0],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    (vertices, indices)
}

/// Generates a unit UV sphere of radius `1.0` centered at the origin.
pub fn create_sphere(sectors: u32, stacks: u32) -> (Vec<Vertex>, Vec<u16>) {
    let sectors = sectors.max(3);
    let stacks = stacks.max(2);

    let mut vertices = Vec::with_capacity(((stacks + 1) * (sectors + 1)) as usize);
    let mut indices = Vec::with_capacity((stacks * sectors * 6) as usize);

    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        let phi = std::f32::consts::PI * v; // 0 (north pole +Y) to PI (south pole -Y)
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();

        for j in 0..=sectors {
            let u = j as f32 / sectors as f32;
            let theta = 2.0 * std::f32::consts::PI * u;
            let x = sin_phi * theta.cos();
            let y = cos_phi;
            let z = sin_phi * theta.sin();

            vertices.push(Vertex {
                pos: [x, y, z],
                normal: [x, y, z],
                uv: [0.0, 0.0],
            });
        }
    }

    let stride = sectors + 1;
    for i in 0..stacks {
        for j in 0..sectors {
            let k1 = (i * stride + j) as u16;
            let k2 = ((i + 1) * stride + j) as u16;
            let k1_next = k1 + 1;
            let k2_next = k2 + 1;

            if i != 0 {
                indices.extend_from_slice(&[k1, k1_next, k2]);
            }
            if i != stacks - 1 {
                indices.extend_from_slice(&[k1_next, k2_next, k2]);
            }
        }
    }

    (vertices, indices)
}

/// Generates a unit 2D rectangle (`[-0.5, 0.5]` on XY plane, `z = 0`) with `+Z` normal.
pub fn create_rect() -> (Vec<Vertex>, Vec<u16>) {
    let normal = [0.0, 0.0, 1.0];
    // Image row 0 is the top of the picture, so v grows downwards.
    let vertices = [
        ([-0.5, -0.5, 0.0], [0.0, 1.0]),
        ([0.5, -0.5, 0.0], [1.0, 1.0]),
        ([0.5, 0.5, 0.0], [1.0, 0.0]),
        ([-0.5, 0.5, 0.0], [0.0, 0.0]),
    ]
    .map(|(pos, uv)| Vertex { pos, normal, uv })
    .to_vec();
    let indices = vec![0, 1, 2, 0, 2, 3];
    (vertices, indices)
}

/// Generates a unit 2D circle of radius `1.0` on the XY plane (`z = 0`) as an indexed triangle fan.
pub fn create_circle(segments: u32) -> (Vec<Vertex>, Vec<u16>) {
    let segments = segments.max(3);
    let normal = [0.0, 0.0, 1.0];

    let mut vertices = Vec::with_capacity((segments + 1) as usize);
    let mut indices = Vec::with_capacity((segments * 3) as usize);

    vertices.push(Vertex {
        pos: [0.0, 0.0, 0.0],
        normal,
        uv: [0.0, 0.0],
    });

    for i in 0..segments {
        let angle = 2.0 * std::f32::consts::PI * (i as f32 / segments as f32);
        vertices.push(Vertex {
            pos: [angle.cos(), angle.sin(), 0.0],
            normal,
            uv: [0.0, 0.0],
        });
    }

    for i in 0..segments {
        let curr = (i + 1) as u16;
        let next = if i + 1 == segments { 1 } else { (i + 2) as u16 };
        indices.extend_from_slice(&[0, curr, next]);
    }

    (vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_mesh_is_unit_cube_with_unit_normals() {
        let (verts, idx) = create_box();
        assert_eq!(verts.len(), 24);
        assert_eq!(idx.len(), 36);
        for v in &verts {
            for c in v.pos {
                assert!((c.abs() - 0.5).abs() < 1e-6);
            }
            let n_len = (v.normal[0].powi(2) + v.normal[1].powi(2) + v.normal[2].powi(2)).sqrt();
            assert!((n_len - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn sphere_mesh_has_unit_radius_and_normals() {
        let (verts, idx) = create_sphere(16, 12);
        assert!(!verts.is_empty());
        assert!(!idx.is_empty());
        for v in &verts {
            let r = (v.pos[0].powi(2) + v.pos[1].powi(2) + v.pos[2].powi(2)).sqrt();
            assert!((r - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn rect_uvs_put_image_top_at_the_top() {
        let (rv, _) = create_rect();
        for v in &rv {
            let expected = [v.pos[0] + 0.5, 0.5 - v.pos[1]];
            assert_eq!(v.uv, expected, "vertex at {:?}", v.pos);
        }
    }

    #[test]
    fn rect_and_circle_meshes_lie_on_xy_plane() {
        let (rv, ri) = create_rect();
        assert_eq!(rv.len(), 4);
        assert_eq!(ri.len(), 6);
        for v in &rv {
            assert_eq!(v.pos[2], 0.0);
            assert_eq!(v.normal, [0.0, 0.0, 1.0]);
        }

        let (cv, ci) = create_circle(16);
        assert_eq!(cv.len(), 17);
        assert_eq!(ci.len(), 48);
        for v in &cv {
            assert_eq!(v.pos[2], 0.0);
            assert_eq!(v.normal, [0.0, 0.0, 1.0]);
        }
    }
}
