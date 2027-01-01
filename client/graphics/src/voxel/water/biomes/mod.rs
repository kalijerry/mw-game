//! 影视水面的三组波谱与光学参数，复用水面原有的每帧常量表。
use crate::caps::Item;
use crate::voxel::effects::Effects;
use crate::voxel::VoxelRenderer;

pub(super) mod channels;

/// 海、湖、河。每行与界面约定的顺序和着色器的两个四元组一致。
#[derive(Clone, Copy)]
pub(super) struct Profiles {
    pub values: [[f32; 8]; 3],
    pub parallax: bool,
}

impl Default for Profiles {
    fn default() -> Self {
        Self {
            values: [[1.; 8]; 3],
            parallax: true,
        }
    }
}

impl VoxelRenderer {
    /// 设置海、湖、河各自的波高、风速、浪尖、波长、涟漪、白沫、吸收、散射倍率。
    /// 只改后续帧使用的常量，无需重建管线。
    pub fn set_water_profiles(&mut self, mut values: [[f32; 8]; 3], parallax: bool) {
        for row in &mut values {
            for (v, lo) in row.iter_mut().zip([0., 0., 0., 0.5, 0., 0., 0.1, 0.1]) {
                *v = if v.is_finite() { v.clamp(lo, 2.) } else { 1. };
            }
        }
        self.water.profiles = Profiles { values, parallax };
    }

    pub(super) fn cinematic_water(&self) -> bool {
        self.shown().has(Effects::WATER)
            && self
                .scene()
                .level(Item::Water)
                .is_some_and(|l| l.water_biomes())
    }
}
