//! 本地厨房的连通布局、布局缓存与橱柜状态定义。

use mw_coord::Coord;
use std::collections::{BTreeSet, VecDeque};

/// 厨房布局使用的三维整数格坐标。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    /// X 轴坐标。
    pub x: Coord,
    /// Y 轴坐标。
    pub y: Coord,
    /// Z 轴坐标。
    pub z: Coord,
}
/// 以中心方块为起点的厨房连通布局结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// 已纳入厨房的部件坐标与距中心步数（按距离与坐标排序，最多 32 个）。
    pub members: Vec<(Pos, u32)>,
    /// 连通但超出 32 个上限而被排除的部件数。
    pub excluded: u32,
}
/// 从 `hub` 沿六邻接广度优先收集连通的 `parts`，按 `(距离, 坐标)` 排序并截断至最多 32 个。
pub fn layout(hub: Pos, parts: &[Pos]) -> Layout {
    let mut pending: BTreeSet<_> = parts.iter().copied().collect();
    pending.remove(&hub);
    let mut fringe = VecDeque::from([(hub, 0u32)]);
    let mut members = Vec::new();
    while let Some((p, dist)) = fringe.pop_front() {
        for (x, y, z) in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            let (Some(x), Some(y), Some(z)) =
                (p.x.checked_add(x), p.y.checked_add(y), p.z.checked_add(z))
            else {
                continue;
            };
            let q = Pos { x, y, z };
            if pending.remove(&q) {
                let entry = (q, dist + 1);
                members.push(entry);
                fringe.push_back(entry);
            }
        }
    }
    members.sort_by_key(|&(p, d)| (d, p));
    let excluded = members.len().saturating_sub(32) as u32;
    members.truncate(32);
    Layout { members, excluded }
}

/// 缓存厨房连通布局，仅在部件集合发生变化时重算。
#[derive(Clone, Debug)]
pub struct LayoutCache {
    hub: Pos,
    parts: BTreeSet<Pos>,
    cached: Layout,
}
impl LayoutCache {
    /// 以中心格与初始部件集合构建布局缓存。
    pub fn new(hub: Pos, parts: &[Pos]) -> Self {
        Self {
            hub,
            parts: parts.iter().copied().collect(),
            cached: layout(hub, parts),
        }
    }
    /// 添加或移除指定部件；仅在集合变化时重算布局。
    pub fn set(&mut self, part: Pos, present: bool) {
        let changed = if present {
            self.parts.insert(part)
        } else {
            self.parts.remove(&part)
        };
        if changed {
            self.cached = layout(self.hub, &self.parts.iter().copied().collect::<Vec<_>>());
        }
    }
    /// 返回当前缓存的厨房布局。
    pub fn get(&self) -> &Layout {
        &self.cached
    }
}

/// 厨房中单个 18 格橱柜的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cabinet {
    /// 橱柜格坐标。
    pub pos: Pos,
    /// 距厨房中心格的六邻接步数。
    pub dist: u32,
    /// 是否处于预留状态（预留橱柜不参与备料扣料）。
    pub reserved: bool,
    /// 18 个物品槽位，记录 `(物品标识, 数量)`。
    pub slots: Vec<Option<(String, u32)>>,
}
impl Cabinet {
    /// 在指定坐标与距离处创建空的 18 格橱柜。
    pub fn new(pos: Pos, dist: u32) -> Self {
        Self {
            pos,
            dist,
            reserved: false,
            slots: vec![None; 18],
        }
    }
}
/// 本地厨房的运行状态。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Kitchen {
    /// 已纳入厨房的橱柜列表。
    pub cabinets: Vec<Cabinet>,
    /// 当前可用水量（微单位）。
    pub water_micro: u32,
    /// 当前可用的炊具工序集合。
    pub processes: BTreeSet<String>,
}
