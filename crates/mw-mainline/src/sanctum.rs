//! 终境圣所确定性锚点、几何布局与 `sanctum_locator` 方位计算。

use crate::ids::{
    PEDESTAL_COUNT, SANCTUM_CHAMBER_SIZE, SANCTUM_DEFAULT_Y, SANCTUM_MAX_DIST, SANCTUM_MIN_DIST,
};
pub use crate::pedestal::{PedestalOutcome, PedestalState, ALL_PEDESTALS_MASK};
use mw_coord::{shift, Coord};
use serde::{Deserialize, Serialize};

/// 圣所 4 座正交门座相对锚点的局部偏移。
pub const PEDESTAL_OFFSETS: [[i32; 3]; PEDESTAL_COUNT] =
    [[2, 0, 0], [-2, 0, 0], [0, 0, 2], [0, 0, -2]];

/// 终境虚空竞技场中央岛屿表面基准中心。
pub const VOID_ARENA_CENTER: [Coord; 3] = [0, 64, 0];
/// 终境竞技场 4 座晶柱相对中心的水平半径（格）。
pub const VOID_CRYSTAL_RADIUS: i32 = 12;
/// 终境竞技场 4 根护盾晶柱所在的方块高度（格）。
pub const VOID_CRYSTAL_Y: Coord = 68;

/// 确定性域分隔常数。
const SANCTUM_SALT: u64 = 0x4D57_5341_4E43_5455;
/// `tan(22.5°)` 的一亿倍整数近似，用于纯整数八方位判定。
const TAN_22_5_SCALED: u128 = 41_421_356;
const SCALE_1E8: u128 = 100_000_000;

/// 八方位指示（标准体素坐标约定：`-Z` 北、`+Z` 南、`+X` 东、`-X` 西）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompassDir {
    /// 正北（-Z）。
    North,
    /// 东北（+X, -Z）。
    NorthEast,
    /// 正东（+X）。
    East,
    /// 东南（+X, +Z）。
    SouthEast,
    /// 正南（+Z）。
    South,
    /// 西南（-X, +Z）。
    SouthWest,
    /// 正西（-X）。
    West,
    /// 西北（-X, -Z）。
    NorthWest,
    /// 已位于圣所范围内。
    Here,
}

impl CompassDir {
    /// 返回简短中文方位词。
    pub const fn as_zh(self) -> &'static str {
        match self {
            Self::North => "北",
            Self::NorthEast => "东北",
            Self::East => "东",
            Self::SouthEast => "东南",
            Self::South => "南",
            Self::SouthWest => "西南",
            Self::West => "西",
            Self::NorthWest => "西北",
            Self::Here => "此处",
        }
    }
}

/// 定位器输出的确定性方位与水平距离结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanctumBearing {
    /// 八方位或已抵达标记。
    pub dir: CompassDir,
    /// 向下取整的水平欧氏距离（格）。
    pub horizontal_dist: u64,
    /// 从当前点指向圣所的 X 轴差值（溢出时饱和）。
    pub delta_x: i64,
    /// 从当前点指向圣所的 Y 轴差值（溢出时饱和）。
    pub delta_y: i64,
    /// 从当前点指向圣所的 Z 轴差值（溢出时饱和）。
    pub delta_z: i64,
    /// 是否已进入圣所 `11×11` 水平范围。
    pub arrived: bool,
}

impl SanctumBearing {
    /// 生成面向 HUD 提示栏的简洁中文文本。
    pub fn format_hint(&self) -> String {
        if self.arrived {
            "已抵达圣所".to_string()
        } else {
            format!("{} · {}格", self.dir.as_zh(), self.horizontal_dist)
        }
    }
}

/// 由世界种子确定性计算终境圣所锚点。
///
/// 保证水平欧氏距离严格落在 `256..=512` 格之间，垂直高度为 [`SANCTUM_DEFAULT_Y`]。
pub fn sanctum_anchor(world_seed: i64) -> [Coord; 3] {
    let mut state = (world_seed as u64) ^ SANCTUM_SALT;
    let min_sq = (SANCTUM_MIN_DIST as i128) * (SANCTUM_MIN_DIST as i128);
    let max_sq = (SANCTUM_MAX_DIST as i128) * (SANCTUM_MAX_DIST as i128);
    let span = (SANCTUM_MAX_DIST * 2 + 1) as u64;

    for _ in 0..64 {
        let dx = (splitmix64(&mut state) % span) as Coord - SANCTUM_MAX_DIST;
        let dz = (splitmix64(&mut state) % span) as Coord - SANCTUM_MAX_DIST;
        let dist_sq = (dx as i128) * (dx as i128) + (dz as i128) * (dz as i128);
        if (min_sq..=max_sq).contains(&dist_sq) {
            return [dx, SANCTUM_DEFAULT_Y, dz];
        }
    }
    // 理论极低概率回退到正 X 轴安全环带内。
    let radius_span = (SANCTUM_MAX_DIST - SANCTUM_MIN_DIST + 1) as u64;
    let fallback_dist = SANCTUM_MIN_DIST + (splitmix64(&mut state) % radius_span) as Coord;
    [fallback_dist, SANCTUM_DEFAULT_Y, 0]
}

/// 返回圣所 4 座正交门座的世界坐标（顺序与 [`PEDESTAL_OFFSETS`] 一致）。
pub fn pedestal_positions(anchor: [Coord; 3]) -> [[Coord; 3]; PEDESTAL_COUNT] {
    let mut out = [[0; 3]; PEDESTAL_COUNT];
    for (slot, &offset) in out.iter_mut().zip(PEDESTAL_OFFSETS.iter()) {
        *slot = shift(anchor, offset);
    }
    out
}

/// 返回圣所中央 `3×3` 传送门坑的世界坐标。
pub fn portal_pit_cells(anchor: [Coord; 3]) -> [[Coord; 3]; 9] {
    let mut out = [[0; 3]; 9];
    let mut idx = 0;
    for dz in -1..=1 {
        for dx in -1..=1 {
            out[idx] = shift(anchor, [dx, 0, dz]);
            idx += 1;
        }
    }
    out
}

/// 返回 `11×11` 圣所密室包围盒最小与最大角点（高 9 格：`y..=y+8`）。
pub fn sanctum_chamber_bounds(anchor: [Coord; 3]) -> ([Coord; 3], [Coord; 3]) {
    let half = SANCTUM_CHAMBER_SIZE / 2;
    (
        shift(anchor, [-half, 0, -half]),
        shift(anchor, [half, 8, half]),
    )
}

/// 返回终境虚空竞技场 4 根护盾晶柱的世界坐标。
pub fn void_sanctum_crystal_positions(center: [Coord; 3]) -> [[Coord; 3]; 4] {
    let dy = (VOID_CRYSTAL_Y - VOID_ARENA_CENTER[1]) as i32;
    let r = VOID_CRYSTAL_RADIUS;
    [
        shift(center, [r, dy, 0]),
        shift(center, [-r, dy, 0]),
        shift(center, [0, dy, r]),
        shift(center, [0, dy, -r]),
    ]
}

/// 计算玩家位置 `from` 指向圣所锚点 `anchor` 的纯整数方位与距离（支持 `i64` 远距坐标）。
pub fn sanctum_bearing(from: [Coord; 3], anchor: [Coord; 3]) -> SanctumBearing {
    let delta_x = anchor[0].saturating_sub(from[0]);
    let delta_y = anchor[1].saturating_sub(from[1]);
    let delta_z = anchor[2].saturating_sub(from[2]);
    let ax = u128::from(anchor[0].abs_diff(from[0]));
    let az = u128::from(anchor[2].abs_diff(from[2]));
    let dist_sq = ax.saturating_mul(ax).saturating_add(az.saturating_mul(az));
    let horizontal_dist = isqrt_u128(dist_sq).min(u128::from(u64::MAX)) as u64;
    let half = u128::from((SANCTUM_CHAMBER_SIZE / 2) as u64);
    let arrived = ax <= half && az <= half;
    let dir = if arrived {
        CompassDir::Here
    } else if ax.saturating_mul(SCALE_1E8) <= az.saturating_mul(TAN_22_5_SCALED) {
        if delta_z < 0 {
            CompassDir::North
        } else {
            CompassDir::South
        }
    } else if az.saturating_mul(SCALE_1E8) <= ax.saturating_mul(TAN_22_5_SCALED) {
        if delta_x > 0 {
            CompassDir::East
        } else {
            CompassDir::West
        }
    } else {
        match (delta_x > 0, delta_z < 0) {
            (true, true) => CompassDir::NorthEast,
            (true, false) => CompassDir::SouthEast,
            (false, true) => CompassDir::NorthWest,
            (false, false) => CompassDir::SouthWest,
        }
    };
    SanctumBearing {
        dir,
        horizontal_dist,
        delta_x,
        delta_y,
        delta_z,
        arrived,
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x0 = 1u128 << ((128 - n.leading_zeros()).div_ceil(2));
    loop {
        let x1 = (x0 + n / x0) >> 1;
        if x1 >= x0 {
            return x0;
        }
        x0 = x1;
    }
}
