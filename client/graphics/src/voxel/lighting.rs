//! 局部动态照明。手持物传世界坐标，移动空间的灯随网格保存，随每帧的摆放转动。
//! 两种来源只在画面打光时相遇，与世界里的方块光、静态灯的阴影图分开。
use super::spaces::Spaces;
use super::VoxelRenderer;
use crate::origin::Origin;
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec3};
use mw_scene::voxel::lamps::Lamp;

mod beams;
mod bins;
pub(super) use beams::BeamBounds;
#[cfg(test)]
mod tests;

/// 点光向所有方向发光，聚光从内锥到外锥平滑衰减。
#[derive(Clone, Copy, Debug)]
pub enum Beam {
    /// 点光。
    Point,
    /// 聚光。两个角都是相对轴线的半角，单位为弧度。
    Spot {
        /// 从灯向外，必须非零。
        direction: Vec3,
        /// 完全照亮的范围，从 0 开始。
        inner: f32,
        /// 光斑的外缘，大于内角且不超过直角。
        outer: f32,
    },
}

/// 一盏只影响画面的灯。颜色和强度使用线性值。
#[derive(Clone, Copy, Debug)]
pub struct LocalLight {
    /// 调用方分配的稳定编号，同一批内唯一，用于同分时稳定选灯。
    pub id: u64,
    /// 世界坐标，以格为单位。
    pub at: DVec3,
    /// 线性 RGB，三个分量均非负。
    pub color: Vec3,
    /// 距离衰减前的亮度系数。
    pub intensity: f32,
    /// 照射半径，超过 32 格的部分不画。
    pub range: f32,
    /// 光束形状。
    pub beam: Beam,
}

impl VoxelRenderer {
    /// 替换外部动态灯，传空切片关闭。移动空间网格的灯由渲染器另行收集。
    /// 每帧最多选 128 盏，每处最多考虑 8 盏。基础画法不取用它们。
    pub fn set_local_lights(&mut self, lights: &[LocalLight]) {
        self.local_lights.clear();
        self.local_lights.extend_from_slice(lights);
    }

    /// 替换本机两只手的彩灯。和其他来源分开存：各由不同的地方每帧重填，不能互相覆盖。
    pub fn set_held_lights(&mut self, lights: impl IntoIterator<Item = LocalLight>) {
        self.held_lights.clear();
        self.held_lights.extend(lights);
    }

    /// 替换世界里会动的光源（掉落物、别人手里、箭、着火）。
    pub fn set_moving_lights(&mut self, lights: &[LocalLight]) {
        self.moving_lights.clear();
        self.moving_lights.extend_from_slice(lights);
    }

    /// 这一帧有没有手持彩灯或会动的灯。
    pub(crate) fn has_glow_lights(&self) -> bool {
        !self.held_lights.is_empty()
            || !self.moving_lights.is_empty()
            || !self.spark_lights.is_empty()
    }
}

// 与 shaders/top/lamps.wgsl 的 LocalLamp 一一对应。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Entry {
    at: [f32; 4],
    power: [f32; 4],
    axis: [f32; 4],
}

impl LocalLight {
    /// 离开方块栏的发光物：和世界里放着的同种灯一样的颜色、亮度和范围。
    pub fn glow(id: u64, at: DVec3, color: [u8; 3], level: u8) -> Self {
        let lamp = Lamp {
            at: [0.; 3],
            color,
            level,
            side: [0; 3],
            panel: [0; 2],
        };
        Self {
            id,
            at,
            color: super::lamp_maps::tint(&lamp),
            intensity: 1.,
            range: f32::from(level) + 1.,
            beam: Beam::Point,
        }
    }

    fn pack(self, position: Vec3) -> Option<Entry> {
        let power = self.color * self.intensity;
        if !position.is_finite()
            || !self.range.is_finite()
            || self.range <= 0.
            || self.intensity <= 0.
            || !power.is_finite()
            || power.min_element() < 0.
            || power.max_element() <= 0.
        {
            return None;
        }
        let (axis, inner) = match self.beam {
            Beam::Point => (Vec3::ZERO.extend(-1.), 0.),
            Beam::Spot {
                direction,
                inner,
                outer,
            } => {
                let lo = outer.cos().max(0.);
                let hi = inner.cos();
                if !(inner >= 0.
                    && inner < outer
                    && outer <= std::f32::consts::FRAC_PI_2
                    && hi > lo)
                {
                    return None;
                }
                (direction.try_normalize()?.extend(lo), hi)
            }
        };
        Some(Entry {
            at: position.extend(self.range.min(32.)).to_array(),
            power: power.min(Vec3::splat(128.)).extend(inner).to_array(),
            axis: axis.to_array(),
        })
    }
}

// 一项占 48 字节。灯和格子索引在原有灯影 uniform 尾部，整块不超过 16 KiB。
const LIMIT: usize = 128;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Table {
    sources: [Entry; LIMIT],
    cells: [[u32; 4]; 256],
    fine: [[u32; 4]; 128],
    beams: [u32; 4],
    smoke: [[f32; 4]; 8],
}

impl Table {
    pub(super) fn ray_lights(&self) -> crate::ray_lamps::cube_cache::Lights {
        crate::ray_lamps::cube_cache::Lights::new(
            self.sources
                .iter()
                .enumerate()
                .filter_map(|(id, lamp)| (lamp.at[3] >= 12.).then_some((id as u32 + 1, lamp.at))),
        )
    }

    pub(super) fn long_ray_heights(&self) -> Option<[f32; 2]> {
        crate::ray_lamps::height_range(
            self.sources
                .iter()
                .filter(|lamp| lamp.at[3] >= 12.)
                .map(|lamp| lamp.at[1]),
        )
    }
}

pub(super) fn gather<const N: usize>(
    origin: Origin,
    eye: Vec3,
    explicit: [&[LocalLight]; N],
    spaces: &mut Spaces,
) -> Option<([f32; 4], Table)> {
    let mut bins = bins::Builder::new(eye);
    for lamp in explicit.into_iter().flatten() {
        if let Some(entry) = lamp.pack(origin.local(lamp.at)) {
            bins.offer(entry, lamp.id);
        }
    }
    for (id, space) in &mut spaces.all {
        let Some(place) = space.place else { continue };
        if space.distance(eye).is_some_and(|d| d > 80.) {
            continue;
        }
        for (key, lamps) in space.light_chunks() {
            let corner = DVec3::from(key.map(|c| c as f64)) * 16.;
            for lamp in lamps {
                let side = Vec3::from(lamp.side.map(f32::from));
                let beam = if side == Vec3::ZERO {
                    Beam::Point
                } else {
                    Beam::Spot {
                        direction: (place.turn * side.as_dvec3()).as_vec3(),
                        inner: 35_f32.to_radians(),
                        outer: 70_f32.to_radians(),
                    }
                };
                // place 已减去渲染原点，不再二次换算。
                let at = place.at + place.turn * (corner + Vec3::from(lamp.at).as_dvec3());
                let light = LocalLight {
                    id: u64::from(id.0),
                    at,
                    color: super::lamp_maps::tint(lamp),
                    intensity: 1.,
                    range: f32::from(lamp.level) + 1.,
                    beam,
                };
                if let Some(entry) = light.pack(at.as_vec3()) {
                    bins.offer(entry, light.id);
                }
            }
        }
    }
    bins.finish()
}
