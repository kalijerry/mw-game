//! 照明灯与探照光束的网格坐标、耗电计算与照射范围规则。
use crate::{light_at, WearState};
use serde::{Deserialize, Serialize};

/// 光束覆盖计算使用的三维整格坐标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// X 轴格坐标。
    pub x: i32,
    /// Y 轴格坐标。
    pub y: i32,
    /// Z 轴格坐标。
    pub z: i32,
}
/// 探照光束的朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// 东（+X 方向）。
    East,
    /// 西（-X 方向）。
    West,
    /// 上（+Y 方向）。
    Up,
    /// 下（-Y 方向）。
    Down,
    /// 北（-Z 方向）。
    North,
    /// 南（+Z 方向）。
    South,
}
/// 照明灯的档位与开关状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    /// 灯具档位（有效值为 `1` 或 `2`）。
    pub tier: u8,
    /// 是否处于开启状态。
    pub on: bool,
}
impl WearState for Lamp {
    fn valid(&self) -> bool {
        matches!(self.tier, 1 | 2)
    }
}
/// 探照光束的最大长度（格）。
pub const BEAM_LEN: u32 = 32;
/// 返回指定档位灯具的每秒耗电量；未知档位返回 `0`。
pub fn lamp_power_per_s(tier: u8) -> u32 {
    match tier {
        1 => 1,
        2 => 5,
        _ => 0,
    }
}
/// 计算灯具自开启起经过 `ms` 毫秒的累计整数耗电量；时段耗电可通过两次读数相减得出。
pub fn energy_for_ms(tier: u8, ms: u64) -> u64 {
    (u128::from(ms) * u128::from(lamp_power_per_s(tier)) / 1000) as u64
}
impl Lamp {
    /// 返回当前灯具在原点与朝向下实际照亮的格子及亮度列表；关闭或无效档位返回空列表。
    pub fn lit_cells(&self, origin: Cell, facing: Dir) -> Vec<(Cell, u8)> {
        match (self.on, self.tier) {
            (true, 1) => vec![(origin, 15)],
            (true, 2) => beam_cells(origin, facing, BEAM_LEN)
                .into_iter()
                .take_while(|(_, v)| *v > 0)
                .collect(),
            _ => Vec::new(),
        }
    }
}
/// 计算 `3×3` 截面的完整光束覆盖范围（含用于清除照明的暗尾），长度封顶 [`BEAM_LEN`]。
///
/// 超出 `i32` 坐标边界的格子会被跳过，调用方需另行按世界边界裁剪。
pub fn beam_cells(origin: Cell, facing: Dir, len: u32) -> Vec<(Cell, u8)> {
    let mut cells = Vec::new();
    for d in 0..len.min(BEAM_LEN) {
        let n = d as i32;
        for u in -1..=1 {
            for v in -1..=1 {
                let (dx, dy, dz) = match facing {
                    Dir::East => (n, u, v),
                    Dir::West => (-n, u, v),
                    Dir::Up => (u, n, v),
                    Dir::Down => (u, -n, v),
                    Dir::North => (u, v, -n),
                    Dir::South => (u, v, n),
                };
                if let (Some(x), Some(y), Some(z)) = (
                    origin.x.checked_add(dx),
                    origin.y.checked_add(dy),
                    origin.z.checked_add(dz),
                ) {
                    cells.push((Cell { x, y, z }, light_at(15, d)));
                }
            }
        }
    }
    cells
}
