//! 在世界坐标生成裂纹，用附近区块的原点编码。复用动态透明网格的上传、排序和遮罩。
use glam::DVec3;
use mw_scene::{
    scene::crack::{CrackOverlay, CRACK_STAGES},
    voxel::{
        vertex::{flags, turned_normal, FINE_UV_STEPS},
        ChunkMesh, ChunkVertex,
    },
};

pub(super) fn slot(layers: usize) -> Option<u16> {
    (layers + CRACK_STAGES <= 65536).then_some(layers as u16)
}

pub(super) fn textures(layers: usize) -> Vec<Vec<u8>> {
    if slot(layers).is_none() {
        return Vec::new();
    }
    crate::voxel_pack::crack_textures()
        .filter(|(side, v)| {
            (1..=16384).contains(side)
                && v.len() == CRACK_STAGES
                && v.iter().all(|p| p.len() == (*side as usize).pow(2) * 4)
        })
        .map(|(_, v)| v)
        .unwrap_or_else(mw_graphics::voxel::VoxelRenderer::fallback_cracks)
}

pub(super) fn mesh(base: u16, overlay: CrackOverlay) -> Option<ChunkMesh> {
    let tile = base.checked_add(overlay.stage as u16)?;
    let at = overlay.vertices.first()?.pos;
    let mut mesh = ChunkMesh {
        key: at.map(|x| (x.floor() as i64).div_euclid(16)),
        ..Default::default()
    };
    let origin = DVec3::from(mesh.origin());
    mesh.translucent.indices = overlay.indices;
    for face in overlay.vertices.chunks_exact(4) {
        let point = |i: usize| DVec3::from(face[i].pos) - origin;
        let n = (point(1) - point(0)).cross(point(2) - point(0));
        let normal = turned_normal(n.normalize_or_zero().as_vec3());
        for (i, v) in face.iter().enumerate() {
            let [u, vv] =
                v.uv.map(|c| (c.clamp(0., 1.) * FINE_UV_STEPS).round() as u8);
            let [block_light, sky_light] = v.light.map(|c| (c * 255.).round() as u8);
            mesh.translucent.vertices.push(ChunkVertex {
                pos: point(i).as_vec3().to_array(),
                normal,
                u,
                v: vv,
                tile,
                block_light,
                sky_light,
                ao: 0,
                flags: flags::FINE_UV,
            });
        }
    }
    Some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_respects_negative_chunk_and_far_origin() {
        let mut layer =
            mw_scene::scene::crack::crack_overlay([-33, 12, 7], 0.95, &[], None, [0.25, 1.])
                .unwrap();
        layer.transform_with(|mut p| {
            p[2] += (1u64 << 36) as f64;
            p
        });
        let corner = layer.vertices[0].pos;
        let stage = layer.stage;
        let chunk = mesh(70, layer).unwrap();
        let v = chunk.translucent.vertices[0];
        assert_eq!(v.tile, 70 + stage as u16);
        assert_eq!([v.block_light, v.sky_light], [64, 255]);
        let actual = DVec3::from(chunk.origin()) + DVec3::from(v.pos.map(f64::from));
        assert!((actual - DVec3::from(corner)).length() < 1e-5);
        assert_eq!(slot(65536), None);
        assert!(chunk.opaque.is_empty());
    }
}
