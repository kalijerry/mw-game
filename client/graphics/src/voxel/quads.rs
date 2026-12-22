//! 区块网格按四边形存放：每个四边形四个连续的顶点，全部区块共用一份 16 位索引。
//!
//! 网格的索引几乎都是“四个点、两个三角形”的重复，不必每个区块各存一份。上传时按
//! 四边形重排顶点，绘制时用 `base_vertex` 指到要画的那一段，索引总从零开始。
use super::batch::DrawIndexedIndirectArgs;
use mw_scene::voxel::MeshPart;
use std::ops::Range;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

/// 一个四边形的顶点数和索引数。
pub(super) const CORNERS: u32 = 4;
pub(super) const INDICES: u32 = 6;
/// 一条命令最多画多少个四边形，更多的拆成几条。比 16 位能编出的少一个：
/// 有的图形接口总把 0xFFFF 当作图元重启标记，不能拿它当顶点号。
pub(super) const MAX_QUADS: u32 = u16::MAX as u32 / CORNERS;

/// 共用索引的内容：四边形 `abcd` 画成 `abc` 和 `acd`。
pub(super) fn index_data() -> Vec<u16> {
    (0..MAX_QUADS as u16)
        .flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * CORNERS as u16 + i))
        .collect()
}

pub(super) fn index_buffer(device: &Device) -> Buffer {
    device.create_buffer_init(&BufferInitDescriptor {
        label: Some("chunk quad indices"),
        contents: bytemuck::cast_slice(&index_data()),
        usage: BufferUsages::INDEX,
    })
}

/// 按原来的先后给出网格的四边形，内容是顶点号。两个三角形各自的首个顶点不变，
/// 所以对角线和按首个顶点取值的属性都与原来相同。倒着写的反面会先画后一个三角形；
/// 只有不剔背面的半透明十字面片，共用边上的个别采样点可能因此略有不同。
///
/// 配不成对的三角形把最后一点重复一次，多出来的三角形没有面积。`part` 须是有效网格。
pub(super) fn quads(part: &MeshPart) -> impl Iterator<Item = [u32; 4]> + '_ {
    let mut rest = part.indices.as_slice();
    std::iter::from_fn(move || {
        let (&[a, b, c], after) = rest.split_first_chunk()?;
        rest = after;
        if let Some((&[p, q, r], after)) = rest.split_first_chunk() {
            let quad = match p == a {
                true if q == c => Some([a, b, c, r]),
                // 反面常把两个三角形倒着写。
                true if r == b => Some([a, q, b, c]),
                _ => None,
            };
            if let Some(quad) = quad {
                rest = after;
                return Some(quad);
            }
        }
        Some([a, b, c, c])
    })
}

/// 画第 `quads` 段四边形的命令；`base_vertex` 是网格第一个顶点的位置。
pub(super) fn commands(
    base_vertex: u32,
    quads: Range<u32>,
    slot: u32,
) -> impl Iterator<Item = DrawIndexedIndirectArgs> {
    let end = quads.end;
    quads.step_by(MAX_QUADS as usize).map(move |first| {
        let count = (end - first).min(MAX_QUADS);
        DrawIndexedIndirectArgs {
            index_count: count * INDICES,
            instance_count: 1,
            first_index: 0,
            base_vertex: (base_vertex + first * CORNERS) as i32,
            first_instance: slot,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(indices: &[u32]) -> Vec<[u32; 4]> {
        let part = MeshPart {
            vertices: Vec::new(),
            indices: indices.to_vec(),
        };
        quads(&part).collect()
    }

    #[test]
    fn both_diagonals_back_faces_and_shared_corners_pair_up() {
        assert_eq!(split(&[0, 1, 2, 0, 2, 3]), [[0, 1, 2, 3]]);
        assert_eq!(split(&[1, 2, 3, 1, 3, 0]), [[1, 2, 3, 0]]);
        // 花草的正反两面。
        assert_eq!(
            split(&[0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2]),
            [[0, 1, 2, 3], [0, 3, 2, 1]]
        );
        // 与相邻四边形共用顶点。
        assert_eq!(
            split(&[0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5]),
            [[0, 1, 5, 4], [1, 2, 6, 5]]
        );
    }

    #[test]
    fn unpaired_triangles_are_padded_without_losing_any() {
        assert_eq!(
            split(&[0, 1, 2, 3, 4, 5, 3, 5, 6, 7, 8, 9]),
            [[0, 1, 2, 2], [3, 4, 5, 6], [7, 8, 9, 9]]
        );
        assert!(split(&[]).is_empty());
    }

    #[test]
    fn shared_indices_stay_clear_of_the_restart_marker() {
        let data = index_data();
        assert_eq!(data[..12], [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        assert_eq!(data.len(), (MAX_QUADS * INDICES) as usize);
        assert_eq!(data.iter().max(), Some(&(MAX_QUADS as u16 * 4 - 1)));
        assert!(!data.contains(&u16::MAX));
    }

    #[test]
    fn long_ranges_split_into_commands_that_cover_every_quad_once() {
        for (first, count) in [(0, 1), (7, MAX_QUADS), (3, MAX_QUADS + 1), (0, 50_000)] {
            let mut next = 100 + first * CORNERS;
            for c in commands(100, first..first + count, 9) {
                assert_eq!(
                    (c.first_index, c.first_instance, c.instance_count),
                    (0, 9, 1)
                );
                assert!(c.index_count > 0 && c.index_count <= MAX_QUADS * INDICES);
                assert_eq!(c.base_vertex as u32, next);
                next += c.index_count / INDICES * CORNERS;
            }
            assert_eq!(next, 100 + (first + count) * CORNERS);
        }
        assert_eq!(commands(0, 5..5, 0).count(), 0);
    }
}
