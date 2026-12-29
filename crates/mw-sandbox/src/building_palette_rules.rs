//! 铜建材 4 档氧化/涂蜡/刮除状态机、带釉陶瓦四向朝向与海绵吸水判定。
//!
//! 所有空间计算使用 64 位 [`Coord`]，纯函数确定性输出，不依赖系统时钟。

use std::collections::{BTreeSet, VecDeque};

use mw_world::Coord;

/// 铜建材 4 档自然氧化阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OxidationStage {
    /// 原铜（未氧化）。
    Clean,
    /// 斑驳（轻度氧化）。
    Exposed,
    /// 锈蚀（中度氧化）。
    Weathered,
    /// 氧化（完全氧化）。
    Oxidized,
}

impl OxidationStage {
    /// 全部 4 个氧化阶段。
    pub const ALL: [Self; 4] = [Self::Clean, Self::Exposed, Self::Weathered, Self::Oxidized];

    /// 方块名后缀（原铜为空串）。
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Clean => "",
            Self::Exposed => "_exposed",
            Self::Weathered => "_weathered",
            Self::Oxidized => "_oxidized",
        }
    }

    /// 下一自然氧化阶段；若已涂蜡或已完全氧化则返回 `None`。
    pub const fn next(self, waxed: bool) -> Option<Self> {
        if waxed {
            return None;
        }
        match self {
            Self::Clean => Some(Self::Exposed),
            Self::Exposed => Some(Self::Weathered),
            Self::Weathered => Some(Self::Oxidized),
            Self::Oxidized => None,
        }
    }

    /// 使用斧头刮除一层蜡或氧化层后的 `(新阶段, 新涂蜡状态)`。
    /// 若既未涂蜡又处于原铜状态，则返回 `None` 表示无变化。
    pub const fn scrape(self, waxed: bool) -> Option<(Self, bool)> {
        if waxed {
            return Some((self, false));
        }
        match self {
            Self::Oxidized => Some((Self::Weathered, false)),
            Self::Weathered => Some((Self::Exposed, false)),
            Self::Exposed => Some((Self::Clean, false)),
            Self::Clean => None,
        }
    }

    /// 尝试涂蜡锁定当前阶段；已经涂蜡时返回 `None`。
    pub const fn apply_wax(self, waxed: bool) -> Option<bool> {
        if waxed {
            None
        } else {
            Some(true)
        }
    }

    /// 拼接标准铜块家族方块名，如 `copper_block_exposed` 或 `waxed_copper_bulb_oxidized`。
    pub fn format_block_name(self, base: &str, waxed: bool) -> String {
        let prefix = if waxed { "waxed_" } else { "" };
        format!("base:{prefix}{base}{}", self.suffix())
    }
}

/// 带釉陶瓦四向水平朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GlazedFacing {
    /// 朝北。
    North,
    /// 朝东。
    East,
    /// 朝南。
    South,
    /// 朝西。
    West,
}

impl GlazedFacing {
    /// 顺时针旋转 90 度后的朝向。
    pub const fn rotate_cw(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    /// 编解码用的紧凑字节值（0..4）。
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::North => 0,
            Self::East => 1,
            Self::South => 2,
            Self::West => 3,
        }
    }

    /// 从字节值解码，非法值返回 `None`。
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::North),
            1 => Some(Self::East),
            2 => Some(Self::South),
            3 => Some(Self::West),
            _ => None,
        }
    }
}

/// 海绵单次吸水最大曼哈顿半径。
pub const SPONGE_ABSORB_RADIUS: i64 = 6;
/// 海绵单次吸水最大格数上限。
pub const SPONGE_ABSORB_LIMIT: usize = 65;

/// 计算海绵在 `origin` 放置后要清除的水格（确定性 BFS，不依赖外部时钟）。
pub fn sponge_absorb_cells<F>(origin: [Coord; 3], mut is_water: F) -> Vec<[Coord; 3]>
where
    F: FnMut([Coord; 3]) -> bool,
{
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    let mut absorbed = Vec::new();
    visited.insert(origin);
    queue.push_back((origin, 0_i64));
    while let Some(([x, y, z], dist)) = queue.pop_front() {
        if dist >= SPONGE_ABSORB_RADIUS || absorbed.len() >= SPONGE_ABSORB_LIMIT {
            continue;
        }
        for [dx, dy, dz] in [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ] {
            let next = [x + dx, y + dy, z + dz];
            if !visited.insert(next) {
                continue;
            }
            if is_water(next) {
                absorbed.push(next);
                if absorbed.len() >= SPONGE_ABSORB_LIMIT {
                    break;
                }
                queue.push_back((next, dist + 1));
            }
        }
    }
    absorbed
}
