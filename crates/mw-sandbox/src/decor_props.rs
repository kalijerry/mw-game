//! 纯底座建筑装饰道具规则：16 色蜡烛叠加点灭亮度与脚手架 6 格水平延展/塌落判定。
//!
//! 复用 `building_palette::DyeColor` 作为 16 色标准色板；全部空间坐标使用 64 位 [`Coord`]。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use mw_world::Coord;

use crate::building_palette::DyeColor;

/// 单格最多可叠加的同色蜡烛支数。
pub const MAX_CANDLES: u8 = 4;

/// 每支点燃蜡烛提供的亮度增量（4 支满格为 12）。
pub const LIGHT_PER_CANDLE: u8 = 3;

/// 脚手架远离垂直实心支撑的水平延展上限（格）。
pub const MAX_SCAFFOLD_DISTANCE: u8 = 6;

/// 64 位世界格子坐标。
pub type CellCoord = (Coord, Coord, Coord);

/// 水平四方向枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HorizontalDir {
    /// 朝北（Z 负方向）。
    North,
    /// 朝南（Z 正方向）。
    South,
    /// 朝东（X 正方向）。
    East,
    /// 朝西（X 负方向）。
    West,
}

impl HorizontalDir {
    /// 全部 4 个水平方向，按固定顺序排列。
    pub const ALL: [Self; 4] = [Self::North, Self::South, Self::East, Self::West];

    /// 返回单步位移向量 `(dx, dy, dz)`。
    pub const fn offset(self) -> CellCoord {
        match self {
            Self::North => (0, 0, -1),
            Self::South => (0, 0, 1),
            Self::East => (1, 0, 0),
            Self::West => (-1, 0, 0),
        }
    }
}

/// 装饰道具规则错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorPropError {
    /// 蜡烛支数不在 `1..=4` 范围内。
    InvalidCandleCount(u8),
    /// 同格蜡烛数量已达 4 支上限。
    CandleLimitExceeded,
    /// 尝试向已有蜡烛格叠加不同颜色的蜡烛。
    CandleColorMismatch {
        /// 当前格已有蜡烛颜色。
        existing: DyeColor,
        /// 尝试叠加的蜡烛颜色。
        added: DyeColor,
    },
}

/// 16 色蜡烛簇：同格最多叠加 4 支同色蜡烛，支持点亮与熄灭。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CandleCluster {
    /// 蜡烛颜色（复用 16 色标准色板）。
    pub color: DyeColor,
    count: u8,
    lit: bool,
}

impl CandleCluster {
    /// 创建并校验蜡烛簇（支数必须在 `1..=4`）。
    pub fn new(color: DyeColor, count: u8, lit: bool) -> Result<Self, DecorPropError> {
        if count == 0 || count > MAX_CANDLES {
            return Err(DecorPropError::InvalidCandleCount(count));
        }
        Ok(Self { color, count, lit })
    }

    /// 当前格的蜡烛支数。
    pub fn count(&self) -> u8 {
        self.count
    }

    /// 当前是否处于点燃状态。
    pub fn is_lit(&self) -> bool {
        self.lit
    }

    /// 向同格叠加 1 支同色蜡烛；颜色不一致或已满 4 支时拒绝。
    pub fn add_candle(&mut self, color: DyeColor) -> Result<(), DecorPropError> {
        if color != self.color {
            return Err(DecorPropError::CandleColorMismatch {
                existing: self.color,
                added: color,
            });
        }
        if self.count >= MAX_CANDLES {
            return Err(DecorPropError::CandleLimitExceeded);
        }
        self.count += 1;
        Ok(())
    }

    /// 点燃蜡烛，若状态从熄灭变为点燃则返回 `true`。
    pub fn light(&mut self) -> bool {
        if self.lit {
            return false;
        }
        self.lit = true;
        true
    }

    /// 熄灭蜡烛，若状态从点燃变为熄灭则返回 `true`。
    pub fn extinguish(&mut self) -> bool {
        if !self.lit {
            return false;
        }
        self.lit = false;
        true
    }

    /// 计算当前光照等级：熄灭为 0，点燃为 `count * 3`（3 / 6 / 9 / 12）。
    pub fn light_level(&self) -> u8 {
        if self.lit {
            self.count * LIGHT_PER_CANDLE
        } else {
            0
        }
    }

    /// 对应的标准蜡烛方块名（如 `base:candle_white`）。
    pub fn block_key(&self) -> String {
        format!("base:candle_{}", self.color.slug())
    }
}

/// 计算脚手架网络中每个受支撑脚手架的最小水平支撑距离（`0..=6`）。
///
/// 规则：
/// - 正下方为实心支撑块的脚手架距离为 `0`；
/// - 垂直堆叠在受支撑脚手架正上方的脚手架继承下方距离（不消耗水平延展配额）；
/// - 水平相邻脚手架距离加 `1`，超过 [`MAX_SCAFFOLD_DISTANCE`] 的格不计入受支撑集合。
pub fn compute_scaffold_distances(
    scaffolds: &BTreeSet<CellCoord>,
    solid_supports: &BTreeSet<CellCoord>,
) -> BTreeMap<CellCoord, u8> {
    let mut distances = BTreeMap::new();
    let mut queue = VecDeque::new();

    for &(x, y, z) in scaffolds {
        if solid_supports.contains(&(x, y - 1, z)) {
            distances.insert((x, y, z), 0);
            queue.push_back(((x, y, z), 0u8));
        }
    }

    while let Some(((x, y, z), dist)) = queue.pop_front() {
        if distances.get(&(x, y, z)).copied().unwrap_or(u8::MAX) < dist {
            continue;
        }

        let above = (x, y + 1, z);
        if scaffolds.contains(&above) && distances.get(&above).copied().unwrap_or(u8::MAX) > dist {
            distances.insert(above, dist);
            queue.push_back((above, dist));
        }

        if dist >= MAX_SCAFFOLD_DISTANCE {
            continue;
        }
        let next_dist = dist + 1;
        for dir in HorizontalDir::ALL {
            let (dx, _, dz) = dir.offset();
            let neighbor = (x + dx, y, z + dz);
            if scaffolds.contains(&neighbor)
                && distances.get(&neighbor).copied().unwrap_or(u8::MAX) > next_dist
            {
                distances.insert(neighbor, next_dist);
                queue.push_back((neighbor, next_dist));
            }
        }
    }

    distances
}

/// 从 `origin` 脚手架沿指定水平方向自动延展一格，返回新放置格坐标。
///
/// 延展超过 6 格水平支撑距离、遇实心阻挡格或 `origin` 本身失去支撑时返回 `None`。
pub fn extend_scaffold_horizontally(
    origin: CellCoord,
    dir: HorizontalDir,
    scaffolds: &BTreeSet<CellCoord>,
    solid_supports: &BTreeSet<CellCoord>,
    blocked: &BTreeSet<CellCoord>,
) -> Option<CellCoord> {
    let distances = compute_scaffold_distances(scaffolds, solid_supports);
    let mut current_dist = *distances.get(&origin)?;
    let (dx, _, dz) = dir.offset();

    for step in 1..=Coord::from(MAX_SCAFFOLD_DISTANCE) + 1 {
        let next = (origin.0 + dx * step, origin.1, origin.2 + dz * step);
        if blocked.contains(&next) {
            return None;
        }
        if scaffolds.contains(&next) {
            current_dist = *distances.get(&next)?;
            continue;
        }
        let candidate_dist = if solid_supports.contains(&(next.0, next.1 - 1, next.2)) {
            0
        } else {
            current_dist.saturating_add(1)
        };
        return (candidate_dist <= MAX_SCAFFOLD_DISTANCE).then_some(next);
    }

    None
}

/// 返回当前脚手架集合中所有已失去支撑（需塌落回收）的坐标（按字典序升序）。
pub fn unsupported_scaffolds(
    scaffolds: &BTreeSet<CellCoord>,
    solid_supports: &BTreeSet<CellCoord>,
) -> Vec<CellCoord> {
    let supported = compute_scaffold_distances(scaffolds, solid_supports);
    scaffolds
        .iter()
        .copied()
        .filter(|pos| !supported.contains_key(pos))
        .collect()
}

/// 拆除指定脚手架格并连锁移除所有失去支撑的脚手架，返回本次塌落回收的坐标列表。
pub fn remove_and_collapse(
    removed: CellCoord,
    scaffolds: &mut BTreeSet<CellCoord>,
    solid_supports: &BTreeSet<CellCoord>,
) -> Vec<CellCoord> {
    scaffolds.remove(&removed);
    let collapsed = unsupported_scaffolds(scaffolds, solid_supports);
    for pos in &collapsed {
        scaffolds.remove(pos);
    }
    collapsed
}
