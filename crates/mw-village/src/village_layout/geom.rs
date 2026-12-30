//! 村庄布局几何原语：水平朝向与 64 位 [`Coord`] 包围盒（`i128` 精确防重叠）。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 建筑或道路的水平朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    /// 朝北（-Z）。
    North,
    /// 朝东（+X）。
    East,
    /// 朝南（+Z）。
    South,
    /// 朝西（-X）。
    West,
}

impl Facing {
    /// 四个水平朝向，顺时针顺序。
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// 顺时针旋转 `steps` 个 90°。
    pub const fn rotate_steps(self, steps: u8) -> Self {
        Self::ALL[(self as usize + (steps as usize)) % 4]
    }
}

/// XZ 平面 64 位整数闭区间包围盒 `[min_x, max_x] × [min_z, max_z]`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlotBounds {
    /// 最小 X 坐标（含）。
    pub min_x: Coord,
    /// 最大 X 坐标（含）。
    pub max_x: Coord,
    /// 最小 Z 坐标（含）。
    pub min_z: Coord,
    /// 最大 Z 坐标（含）。
    pub max_z: Coord,
}

impl PlotBounds {
    /// 由最小角坐标与正宽高构造包围盒，溢出或非正尺寸时返回 `None`。
    pub fn from_origin_size(
        min_x: Coord,
        min_z: Coord,
        width: Coord,
        depth: Coord,
    ) -> Option<Self> {
        if width <= 0 || depth <= 0 {
            return None;
        }
        Some(Self {
            min_x,
            max_x: min_x.checked_add(width - 1)?,
            min_z,
            max_z: min_z.checked_add(depth - 1)?,
        })
    }

    /// 包围盒是否有效（`min <= max`）。
    pub const fn is_valid(&self) -> bool {
        self.min_x <= self.max_x && self.min_z <= self.max_z
    }

    /// X 方向跨度（格子数）。
    pub const fn width(&self) -> i128 {
        (self.max_x as i128) - (self.min_x as i128) + 1
    }

    /// Z 方向跨度（格子数）。
    pub const fn depth(&self) -> i128 {
        (self.max_z as i128) - (self.min_z as i128) + 1
    }

    /// 两个包围盒是否存在重叠格（`i128` 计算，无溢出风险）。
    pub const fn intersects(&self, other: &Self) -> bool {
        self.intersects_with_gap(other, 0)
    }

    /// 两个包围盒之间是否重叠或净间隔小于 `min_gap` 格。
    pub const fn intersects_with_gap(&self, other: &Self, min_gap: Coord) -> bool {
        let g = if min_gap > 0 { min_gap as i128 } else { 0 };
        (self.min_x as i128) <= (other.max_x as i128) + g
            && (self.max_x as i128) + g >= (other.min_x as i128)
            && (self.min_z as i128) <= (other.max_z as i128) + g
            && (self.max_z as i128) + g >= (other.min_z as i128)
    }

    /// 判断 XZ 坐标是否落在包围盒内。
    pub const fn contains_xz(&self, x: Coord, z: Coord) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }

    /// 合并两个包围盒得到外接矩形。
    pub const fn union(&self, other: &Self) -> Self {
        Self {
            min_x: if self.min_x < other.min_x {
                self.min_x
            } else {
                other.min_x
            },
            max_x: if self.max_x > other.max_x {
                self.max_x
            } else {
                other.max_x
            },
            min_z: if self.min_z < other.min_z {
                self.min_z
            } else {
                other.min_z
            },
            max_z: if self.max_z > other.max_z {
                self.max_z
            } else {
                other.max_z
            },
        }
    }
}

pub(super) fn rotate_rect(
    x: Coord,
    z: Coord,
    w: Coord,
    d: Coord,
    rot: Facing,
) -> (Coord, Coord, Coord, Coord) {
    let (x1, z1) = (x + w - 1, z + d - 1);
    match rot {
        Facing::North => (x, z, w, d),
        Facing::East => (-z1, x, d, w),
        Facing::South => (-x1, -z1, w, d),
        Facing::West => (z, -x1, d, w),
    }
}

pub(super) fn entrance_for(bounds: PlotBounds, facing: Facing) -> [Coord; 2] {
    // 向下取整使入口在地块跨零平移时保持同一相对位置。
    let mx = ((bounds.min_x as i128) + (bounds.max_x as i128)).div_euclid(2) as Coord;
    let mz = ((bounds.min_z as i128) + (bounds.max_z as i128)).div_euclid(2) as Coord;
    match facing {
        Facing::North => [mx, bounds.min_z],
        Facing::South => [mx, bounds.max_z],
        Facing::West => [bounds.min_x, mz],
        Facing::East => [bounds.max_x, mz],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entrance_uses_lower_center_for_all_facings() {
        let x = Coord::MIN + 10;
        let z = Coord::MIN + 20;
        let bounds = PlotBounds::from_origin_size(x, z, 4, 6).unwrap();

        assert_eq!(
            Facing::ALL.map(|facing| entrance_for(bounds, facing)),
            [[x + 1, z], [x + 3, z + 2], [x + 1, z + 5], [x, z + 2]],
        );
    }
}
