//! 光照叠加：标出脚下附近方块光落在指定范围内的地面。默认关，范围 0 到 7。

use serde::{Deserialize, Serialize};

/// 光照等级的上限。
const TOP: u8 = 15;

/// 设置页里的光照叠加项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightField {
    /// 开关。
    On,
    /// 范围下限。
    Min,
    /// 范围上限。
    Max,
}

/// 光照叠加设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightGrid {
    /// 开没开。
    pub on: bool,
    /// 标出的最低方块光。
    pub min: u8,
    /// 标出的最高方块光。
    pub max: u8,
}

impl Default for LightGrid {
    fn default() -> Self {
        Self {
            on: false,
            min: 0,
            max: 7,
        }
    }
}

impl LightGrid {
    /// 翻转开关；范围项不是开关。
    pub fn toggle(&mut self, f: LightField) {
        if f == LightField::On {
            self.on = !self.on;
        }
    }

    /// 滑块位置，0 至 1。
    pub fn fraction(&self, f: LightField) -> f32 {
        match f {
            LightField::On => f32::from(u8::from(self.on)),
            LightField::Min => f32::from(self.min) / f32::from(TOP),
            LightField::Max => f32::from(self.max) / f32::from(TOP),
        }
    }

    /// 按滑块位置写回；下限和上限互相推着走，保持下限不大于上限。
    pub fn set(&mut self, f: LightField, t: f32) {
        let level = (t.clamp(0., 1.) * f32::from(TOP)).round() as u8;
        match f {
            LightField::On => {}
            LightField::Min => {
                self.min = level;
                self.max = self.max.max(level);
            }
            LightField::Max => {
                self.max = level;
                self.min = self.min.min(level);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_defaults_to_dark_and_stays_ordered() {
        let mut g = LightGrid::default();
        assert_eq!((g.on, g.min, g.max), (false, 0, 7));
        g.set(LightField::Min, 1.);
        assert_eq!((g.min, g.max), (15, 15));
        g.set(LightField::Max, 0.2);
        assert_eq!((g.min, g.max), (3, 3));
        g.toggle(LightField::On);
        g.toggle(LightField::Max);
        assert!(g.on);
    }
}
