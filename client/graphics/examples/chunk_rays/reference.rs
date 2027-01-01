//! 双精度三角形参考查询和手算探针。
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec3};
use mw_scene::voxel::ChunkMesh;

use crate::scene::relative_origin;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Ray {
    pub origin: [f32; 3],
    pub min: f32,
    pub direction: [f32; 3],
    pub max: f32,
}

impl Ray {
    pub fn new(origin: [f32; 3], direction: [f32; 3], min: f32, max: f32) -> Self {
        Self {
            origin,
            min,
            direction: Vec3::from(direction).normalize().into(),
            max,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Hit {
    pub distance: f32,
    pub instance: u32,
}

impl Hit {
    pub const MISS: Self = Self {
        distance: -1.,
        instance: u32::MAX,
    };

    pub fn new(distance: f32, instance: u32) -> Self {
        Self { distance, instance }
    }
}

struct Triangle {
    corner: DVec3,
    edge_a: DVec3,
    edge_b: DVec3,
    instance: u32,
}

impl Triangle {
    fn distance(&self, origin: DVec3, direction: DVec3) -> Option<f64> {
        let p = direction.cross(self.edge_b);
        let det = self.edge_a.dot(p);
        if det.abs() < 1e-12 {
            return None;
        }
        let delta = origin - self.corner;
        let u = delta.dot(p) / det;
        let q = delta.cross(self.edge_a);
        let v = direction.dot(q) / det;
        ((0. ..=1.).contains(&u) && v >= 0. && u + v <= 1.).then(|| self.edge_b.dot(q) / det)
    }
}

pub fn trace(chunks: &[ChunkMesh], rays: &[Ray]) -> Vec<Hit> {
    let triangles: Vec<_> = chunks
        .iter()
        .filter(|chunk| !chunk.opaque.is_empty())
        .enumerate()
        .flat_map(|(instance, chunk)| {
            let offset = DVec3::from(relative_origin(chunk.key));
            let vertex = move |index: u32| {
                offset + Vec3::from(chunk.opaque.vertices[index as usize].pos).as_dvec3()
            };
            chunk.opaque.indices.chunks_exact(3).map(move |indices| {
                let corner = vertex(indices[0]);
                Triangle {
                    corner,
                    edge_a: vertex(indices[1]) - corner,
                    edge_b: vertex(indices[2]) - corner,
                    instance: instance as u32,
                }
            })
        })
        .collect();

    rays.iter()
        .map(|ray| {
            let origin = Vec3::from(ray.origin).as_dvec3();
            let direction = Vec3::from(ray.direction).as_dvec3();
            let mut nearest = f64::from(ray.max);
            let mut hit = Hit::MISS;
            for triangle in &triangles {
                if let Some(t) = triangle.distance(origin, direction) {
                    if t >= f64::from(ray.min) && t < nearest {
                        nearest = t;
                        hit = Hit::new(t as f32, triangle.instance);
                    }
                }
            }
            hit
        })
        .collect()
}

pub fn compare(label: &str, expected: &[Hit], observed: &[Hit]) -> Result<(), String> {
    if expected.len() != observed.len() {
        return Err(format!(
            "{label}: 返回数 {}，期望 {}",
            observed.len(),
            expected.len()
        ));
    }
    for (index, (&want, &got)) in expected.iter().zip(observed).enumerate() {
        // 640 格探针的距离仍需在 1/1024 格内。
        if !got.distance.is_finite()
            || (got.distance - want.distance).abs() > 1. / 1024.
            || got.instance != want.instance
        {
            return Err(format!(
                "{label}: 射线 {index}，期望 {want:?}，得到 {got:?}"
            ));
        }
    }
    Ok(())
}
