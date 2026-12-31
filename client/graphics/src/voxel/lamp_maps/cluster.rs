//! 合并好的动态网格按位置切成小簇，灯影只画够得着的那几段，也只在内容变了时重画。
use glam::Vec3;
use mw_scene::voxel::vertex::VERTEX_BYTES;
use std::ops::Range;

/// 一簇最大的边长，格。超过就另起一簇。
const SPAN: f32 = 3.;

pub(in crate::voxel) struct Cluster {
    pub indices: Range<u32>,
    pub low: Vec3,
    pub high: Vec3,
    pub hash: u64,
}

/// 内容指纹。只用来认“和上次一样不一样”。
pub(in crate::voxel) fn digest(seed: u64, bytes: &[u8]) -> u64 {
    bytes.chunks(8).fold(seed ^ 0x9e37_79b9_7f4a_7c15, |h, c| {
        let mut word = [0; 8];
        word[..c.len()].copy_from_slice(c);
        let h = (h ^ u64::from_le_bytes(word)).wrapping_mul(0x0100_0000_01b3);
        h ^ (h >> 29)
    })
}

/// `vertices` 是上传用的顶点字节流，开头三个单精度浮点是位置。连续的三角形归成一簇。
pub(in crate::voxel) fn split(vertices: &[u8], indices: &[u32], out: &mut Vec<Cluster>) {
    out.clear();
    for (n, triangle) in indices.chunks_exact(3).enumerate() {
        let first = n as u32 * 3;
        let mut low = Vec3::INFINITY;
        let mut high = Vec3::NEG_INFINITY;
        let corners = triangle.iter().map(|&i| {
            let bytes = &vertices[i as usize * VERTEX_BYTES..][..VERTEX_BYTES];
            let p = |k: usize| f32::from_le_bytes(std::array::from_fn(|j| bytes[k * 4 + j]));
            (Vec3::new(p(0), p(1), p(2)), bytes)
        });
        for (p, _) in corners.clone() {
            low = low.min(p);
            high = high.max(p);
        }
        let joined = out
            .last()
            .filter(|c| (c.high.max(high) - c.low.min(low)).max_element() <= SPAN);
        if joined.is_none() {
            out.push(Cluster {
                indices: first..first,
                low,
                high,
                hash: 0,
            });
        }
        let cluster = out.last_mut().expect("刚放进一簇");
        cluster.indices.end = first + 3;
        cluster.low = cluster.low.min(low);
        cluster.high = cluster.high.max(high);
        cluster.hash = corners.fold(cluster.hash, |h, (_, bytes)| digest(h, bytes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle(x: f32) -> Vec<u8> {
        let mut out = vec![0; 3 * VERTEX_BYTES];
        for (k, v) in out.chunks_exact_mut(VERTEX_BYTES).enumerate() {
            v[..4].copy_from_slice(&(x + k as f32 * 0.25).to_le_bytes());
        }
        out
    }

    #[test]
    fn far_apart_triangles_get_their_own_cluster_and_hash() {
        let bytes: Vec<u8> = [0., 1., 20.].into_iter().flat_map(triangle).collect();
        let indices: Vec<u32> = (0..9).collect();
        let mut out = Vec::new();
        split(&bytes, &indices, &mut out);
        let ranges: Vec<_> = out.iter().map(|c| c.indices.clone()).collect();
        assert_eq!(ranges, [0..6, 6..9]);
        let before = (out[0].hash, out[1].hash);
        let moved: Vec<u8> = [0., 1., 20.5].into_iter().flat_map(triangle).collect();
        split(&moved, &indices, &mut out);
        assert_eq!(out[0].hash, before.0);
        assert_ne!(out[1].hash, before.1);
    }
}
