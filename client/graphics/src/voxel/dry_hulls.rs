//! 干船舱交给着色器的那一份，第 0 组的一项。布局与 `shaders/dry_hull.wgsl` 一致。
use super::VoxelRenderer;
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4};
use mw_scene::voxel::{PlacedHull, Placement};
use wgpu::*;

const BINDING: u32 = 5;
/// 最多几艘，再多只管离镜头近的。
const MOST: usize = 4;
/// 所有船合起来最多几个字，一个字 32 格。整块正好放进各种显卡都保证的 16 KiB。
const WORDS: usize = 1003 * 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Hull {
    into: [f32; 16],
    size: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    count: [u32; 4],
    all: [Hull; MOST],
    bits: [u32; WORDS],
}

pub(super) struct DryHulls {
    buffer: Buffer,
    /// 缓冲里现在有没有船。
    filled: bool,
}

pub(super) fn layout_entry() -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding: BINDING,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl DryHulls {
    pub fn new(device: &Device) -> Self {
        Self {
            // 新缓冲全是零，一艘也没有。
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("dry hulls"),
                size: std::mem::size_of::<Block>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            filled: false,
        }
    }

    pub fn entry(&self) -> BindGroupEntry<'_> {
        BindGroupEntry {
            binding: BINDING,
            resource: self.buffer.as_entire_binding(),
        }
    }
}

/// 离 `eye` 近的先放，放不下的跳过。`origin` 是渲染原点。
fn pack(hulls: &[PlacedHull], eye: DVec3, origin: DVec3) -> Block {
    let mut block = Block::zeroed();
    let mut near: Vec<_> = hulls.iter().collect();
    let away = |h: &PlacedHull| h.place.at.distance_squared(eye);
    near.sort_by(|a, b| away(a).total_cmp(&away(b)));
    let (mut count, mut used) = (0, 0);
    for h in near {
        let bits = h.hull.bits();
        if count == MOST {
            break;
        }
        if used + bits.len() > WORDS {
            continue;
        }
        let place = Placement {
            at: h.place.at - origin,
            ..h.place
        };
        let corner = DVec3::from(h.hull.lo().map(f64::from)).as_vec3();
        let [x, y, z] = h.hull.size();
        block.all[count] = Hull {
            into: (Mat4::from_translation(-corner) * place.matrix().inverse()).to_cols_array(),
            size: [x, y, z, used as u32],
        };
        block.bits[used..used + bits.len()].copy_from_slice(bits);
        used += bits.len();
        count += 1;
    }
    block.count[0] = count as u32;
    block
}

impl VoxelRenderer {
    /// 这一帧有哪些干船舱，主世界的水不画进去。每帧在画之前给一次，`eye` 是镜头。
    pub fn set_dry_hulls(&mut self, hulls: &[PlacedHull], eye: DVec3) {
        if hulls.is_empty() && !std::mem::take(&mut self.dry_hulls.filled) {
            return;
        }
        let [x, z] = self.origin.blocks();
        let block = pack(hulls, eye, DVec3::new(x as f64, 0., z as f64));
        self.dry_hulls.filled = !hulls.is_empty();
        self.queue
            .write_buffer(&self.dry_hulls.buffer, 0, bytemuck::bytes_of(&block));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DQuat;
    use mw_scene::voxel::DryHull;
    use std::sync::Arc;

    /// 和着色器同样的查法。
    fn dry(b: &Block, world: glam::Vec3) -> bool {
        b.all[..b.count[0] as usize].iter().any(|h| {
            let p = Mat4::from_cols_array(&h.into).transform_point3(world);
            let [x, y, z, first] = h.size;
            let inside =
                p.min_element() >= 0. && p.cmplt(glam::UVec3::new(x, y, z).as_vec3()).all();
            let c = p.as_uvec3();
            let bit = c.x + x * (c.y + y * c.z);
            inside && b.bits[(first + (bit >> 5)) as usize] >> (bit & 31) & 1 != 0
        })
    }

    fn at(x: f64, cells: &[[i32; 3]]) -> PlacedHull {
        PlacedHull {
            place: Placement {
                at: DVec3::new(x, 60., 8.),
                turn: DQuat::from_rotation_x(0.4),
            },
            hull: Arc::new(DryHull::new(cells).unwrap()),
        }
    }

    #[test]
    fn the_block_fits_every_card_and_says_what_the_hull_says() {
        assert!(std::mem::size_of::<Block>() <= 16 << 10);
        let origin = DVec3::new(8192., 0., 0.);
        let cells = [[-3, 0, 2], [5, 1, 2], [-3, 2, 40]];
        let hulls = [at(8200., &cells), at(8300., &[[0, 0, 0]])];
        let b = pack(&hulls, DVec3::new(8290., 60., 0.), origin);
        assert_eq!(b.count[0], 2);
        for h in &hulls {
            for (x, y, z) in [(-3, 0, 2), (5, 1, 2), (-3, 2, 40), (0, 0, 0), (1, 1, 1)] {
                let inside = DVec3::new(f64::from(x), f64::from(y), f64::from(z)) + 0.5;
                let world = h.place.at + h.place.turn * inside;
                let said = hulls.iter().any(|h| h.contains(world));
                assert_eq!(dry(&b, (world - origin).as_vec3()), said, "{x} {y} {z}");
            }
        }
    }

    #[test]
    fn the_nearest_hulls_win_and_a_huge_one_does_not_push_out_the_rest() {
        let huge = at(0., &[[0; 3], [99, 99, 99]]);
        let mut hulls = vec![huge];
        hulls.extend((1..=6).map(|i| at(f64::from(i) * 50., &[[0; 3]])));
        let b = pack(&hulls, DVec3::ZERO, DVec3::ZERO);
        assert_eq!(b.count[0] as usize, MOST);
        let middle = |h: &PlacedHull| (h.place.at + h.place.turn * DVec3::splat(0.5)).as_vec3();
        assert!(dry(&b, middle(&hulls[1])));
        assert!(!dry(&b, middle(&hulls[6])));
    }
}
