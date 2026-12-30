//! 分层遗迹选址锚点、档案柜种类与四层房间连通规划。

use crate::{scatter, Rolls};
use mw_worldgen::terrain::HeightSource;

const SITE: u32 = 0x5255_0000;
const ROOMS: u32 = SITE + 0x100;

/// 分层遗迹的单元散列与地形准入配置。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct RuinConfig {
    /// 网格单元边长（格）。
    pub cell: i64,
    /// 单元边缘留白（须不小于 [`ruin_reach`]）。
    pub margin: i64,
    /// 单元出现遗迹的万分比阈值（`0..=10000`）。
    pub present: u16,
    /// 入口允许的最低地表高度。
    pub min_surface: i64,
    /// 足迹九点采样的最大高差。
    pub max_slope: i64,
}

impl Default for RuinConfig {
    fn default() -> Self {
        Self {
            cell: 128,
            margin: 24,
            present: 3000,
            min_surface: 64,
            max_slope: 6,
        }
    }
}

/// 分层遗迹地表入口锚点。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Anchor {
    /// 入口中心世界 X 坐标。
    pub x: i64,
    /// 入口中心世界 Z 坐标。
    pub z: i64,
    /// 入口中心地表高度。
    pub surface: i64,
}

/// 分层遗迹水平足迹相对锚点中心的延伸半径（格）。
pub const fn ruin_reach() -> i64 {
    9
}

/// 计算单元 `(cx, cz)` 内满足高度与坡度约束的遗迹锚点。
pub fn anchor_in_cell(
    cfg: &RuinConfig,
    r: &dyn Rolls,
    h: &dyn HeightSource,
    seed: i64,
    cx: i64,
    cz: i64,
) -> Option<Anchor> {
    let roll = |slot| r.roll(SITE + slot, cx, 0, cz);
    if roll(0) >= cfg.present || cfg.max_slope < 0 {
        return None;
    }
    let d = ruin_reach();
    let (x, z) = scatter(cfg.cell, cfg.margin, d, cx, cz, roll(1), roll(2))?;
    let surface = h.surface(seed, x, z);
    if surface < cfg.min_surface {
        return None;
    }
    surface.checked_sub(24)?;
    surface.checked_add(3)?;
    let (mut min, mut max) = (surface, surface);
    for dx in [-d, 0, d] {
        for dz in [-d, 0, d] {
            if dx == 0 && dz == 0 {
                continue;
            }
            let y = h.surface(seed, x + dx, z + dz);
            min = min.min(y);
            max = max.max(y);
        }
    }
    (max.abs_diff(min) <= cfg.max_slope as u64).then_some(Anchor { x, z, surface })
}

/// 档案柜的种类：第 1 层近域矿床、第 3 层远域、第 4 层深层。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    /// 第 1 层近域档案柜。
    Near,
    /// 第 3 层远域档案柜。
    Far,
    /// 第 4 层深层档案柜。
    Deep,
}

impl ArchiveKind {
    /// 第 `k` 层（1 起）放哪种档案柜；第 2 层没有。
    pub const fn of_layer(k: u8) -> Option<Self> {
        match k {
            1 => Some(Self::Near),
            3 => Some(Self::Far),
            4 => Some(Self::Deep),
            _ => None,
        }
    }
}

/// 单层 3×3 房间的楼梯、封门、宝箱、档案与连通规划。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerPlan {
    /// 层号（`1..=4`）。
    pub k: u8,
    /// 本层到达房间编号（`0..9`）。
    pub arrival: u8,
    /// 通往下一层的楼梯房编号；第 4 层为 `None`。
    pub stair: Option<u8>,
    /// 本层入口能级封门编号；第 1 层为 `None`。
    pub door: Option<u8>,
    /// 本层两个宝箱所在房间编号。
    pub chests: [u8; 2],
    /// 档案柜所在房间。第 1、3、4 层各 1 间，第 2 层没有（层图随各层档案附带）。
    pub archive: Option<u8>,
    /// 已打通的纵向相邻房间对。
    pub opened: Vec<(u8, u8)>,
    /// 暗门所在房间对（仅第 2..=4 层可能存在）。
    pub hidden: Option<(u8, u8)>,
}

/// 一座四层遗迹的完整确定性规划。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuinPlan {
    /// 供战利品判定使用的稳定键。
    pub id: u64,
    /// 地表入口锚点。
    pub anchor: Anchor,
    /// 第 1 至第 4 层房间规划。
    pub layers: [LayerPlan; 4],
}

/// 基于锚点与单元坐标 `(cx, cz)` 生成四层遗迹规划。
pub fn plan_ruin(a: Anchor, r: &dyn Rolls, cx: i64, cz: i64) -> RuinPlan {
    // 五次独立判定合成箱子的稳定键。箱子本身不依赖整个单元的生成顺序。
    let id = (0..5).fold(0u64, |acc, i| {
        acc.wrapping_mul(10000)
            .wrapping_add(u64::from(r.roll(SITE + 10 + i, cx, a.surface, cz)))
    });
    let mut arrival = 4;
    let layers = std::array::from_fn(|i| {
        let k = i as u8 + 1;
        let roll = |slot| usize::from(r.roll(ROOMS + slot, cx, i64::from(k), cz));
        let stair = (k < 4).then(|| (arrival + 1 + (roll(0) % 8) as u8) % 9);
        let mut candidates: Vec<u8> = (0..9)
            .filter(|&room| room != arrival && Some(room) != stair)
            .collect();
        let chests =
            std::array::from_fn(|n| candidates.remove(roll(1 + n as u32) % candidates.len()));
        // 档案房在箱子房之后再取一间（盐 9，已有的 0..=8 不变），到达房、楼梯房、箱子房都不受影响。
        // 第 2 层也照常取，只是不放柜，这样各层的取值互不影响。
        let archive_room = candidates.remove(roll(9) % candidates.len());
        let mut opened = vec![];
        let mut closed = vec![];
        for (n, pair) in [(0, 3), (1, 4), (4, 7), (5, 8)].into_iter().enumerate() {
            if roll(3 + n as u32) % 2 == 0 {
                opened.push(pair);
            } else {
                closed.push(pair);
            }
        }
        let hidden =
            (k > 1 && !closed.is_empty() && roll(7) < 2500).then(|| closed[roll(8) % closed.len()]);
        let layer = LayerPlan {
            k,
            arrival,
            stair,
            door: (k > 1).then_some(k - 1),
            chests,
            archive: ArchiveKind::of_layer(k).map(|_| archive_room),
            opened,
            hidden,
        };
        if let Some(next) = stair {
            arrival = next;
        }
        layer
    });
    RuinPlan {
        id,
        anchor: a,
        layers,
    }
}
