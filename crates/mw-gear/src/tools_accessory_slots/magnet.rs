//! 可开关随身磁铁的纯规则：启停开关、物品黑白名单过滤、满包停吸与每刻上限。
//!
//! 全部为无副作用的整数判定，不依赖时间、随机数或宿主类型；世界坐标统一使用 64 位 [`Coord`]。

use super::Loadout;
use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 磁铁物品过滤模式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagnetFilterMode {
    /// 黑名单：列表内的物品不吸附，其余吸附。
    #[default]
    Blacklist,
    /// 白名单：仅吸附列表内的物品。
    Allowlist,
}

/// 随身磁铁策略快照，可直接序列化保存或跨端同步。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagnetPolicy {
    /// 是否开启磁铁吸附；默认开启。
    pub enabled: bool,
    /// 背包满时是否自动停吸；默认开启。
    pub pause_when_full: bool,
    /// 物品过滤模式；默认为黑名单。
    pub filter_mode: MagnetFilterMode,
    /// 过滤物品键集合。
    pub items: BTreeSet<String>,
    /// 单次判定最多吸附的掉落物条数；`None` 表示不限。
    pub max_pulls_per_tick: Option<usize>,
}

impl Default for MagnetPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            pause_when_full: true,
            filter_mode: MagnetFilterMode::Blacklist,
            items: BTreeSet::new(),
            max_pulls_per_tick: None,
        }
    }
}

impl MagnetPolicy {
    /// 创建默认启用的磁铁策略（空黑名单、满包停吸）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建默认关闭的磁铁策略。
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::default()
        }
    }

    /// 切换开关状态，并返回切换后的结果。
    pub fn toggle(&mut self) -> bool {
        self.enabled = !self.enabled;
        self.enabled
    }

    /// 显式设置开关状态。
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 将物品键加入过滤列表，返回是否为新增。
    pub fn add_filter_item(&mut self, item_id: impl Into<String>) -> bool {
        self.items.insert(item_id.into())
    }

    /// 从过滤列表移除物品键，返回之前是否存在。
    pub fn remove_filter_item(&mut self, item_id: &str) -> bool {
        self.items.remove(item_id)
    }

    /// 清空过滤列表。
    pub fn clear_filter(&mut self) {
        self.items.clear();
    }

    /// 判断当前过滤规则是否允许吸附指定物品。
    pub fn allows_item(&self, item_id: &str) -> bool {
        match self.filter_mode {
            MagnetFilterMode::Blacklist => !self.items.contains(item_id),
            MagnetFilterMode::Allowlist => self.items.contains(item_id),
        }
    }
}

/// 参与磁铁判定的掉落物快照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MagnetDrop<'a> {
    /// 掉落物世界格子坐标。
    pub pos: (Coord, Coord, Coord),
    /// 掉落物物品键。
    pub item_id: &'a str,
    /// 掉落物数量。
    pub count: u32,
}

/// 背包剩余收纳能力快照。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BagRoom {
    /// 完全空着的格数。
    pub free_slots: usize,
    /// 已有同种物品且未堆满格子的剩余可叠数量。
    pub partial_room: BTreeMap<String, u32>,
}

impl BagRoom {
    /// 以指定空格数创建容量快照。
    pub fn new(free_slots: usize) -> Self {
        Self {
            free_slots,
            partial_room: BTreeMap::new(),
        }
    }

    /// 设置或累加某物品在未满格中的剩余可叠数量。
    pub fn with_partial(mut self, item_id: impl Into<String>, room: u32) -> Self {
        if room > 0 {
            let entry = self.partial_room.entry(item_id.into()).or_insert(0);
            *entry = entry.saturating_add(room);
        }
        self
    }

    /// 背包是否完全无空间（无空格且没有任何未满叠余量）。
    pub fn is_full(&self) -> bool {
        self.free_slots == 0 && self.partial_room.values().all(|&n| n == 0)
    }

    /// 尝试为一批物品预留收纳空间；成功则扣减并返回 `true`。
    fn try_reserve(&mut self, item_id: &str, count: u32) -> bool {
        if let Some(room) = self.partial_room.get_mut(item_id) {
            if *room >= count {
                *room -= count;
                return true;
            }
        }
        if self.free_slots > 0 {
            self.free_slots -= 1;
            return true;
        }
        false
    }
}

/// 掉落物未被磁铁吸附的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullSkipReason {
    /// 磁铁开关已关闭。
    Disabled,
    /// 当前没有生效的吸取饰品或吸取半径为 0。
    NoPullAccessory,
    /// 掉落物超出吸取半径。
    OutOfRange,
    /// 被黑名单或白名单过滤掉。
    Filtered,
    /// 掉落物数量为 0。
    EmptyDrop,
    /// 背包空间不足，满包停吸生效。
    BagFull,
    /// 达到本刻最大吸附条数上限。
    TickLimit,
}

/// 一次磁铁吸附规划的结果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MagnetDecision {
    /// 本刻允许吸附的掉落物下标，保持输入顺序。
    pub pulled: Vec<usize>,
    /// 未吸附的掉落物下标及其原因，保持输入顺序。
    pub skipped: Vec<(usize, PullSkipReason)>,
    /// 是否因背包已满触发停吸。
    pub paused_full: bool,
}

impl Loadout {
    /// 按当前穿戴饰品的吸取半径、磁铁策略与背包余量规划本刻要吸附的掉落物。
    pub fn plan_magnet_pulls(
        &self,
        player: (Coord, Coord, Coord),
        drops: &[MagnetDrop<'_>],
        policy: &MagnetPolicy,
        bag: &BagRoom,
    ) -> MagnetDecision {
        plan_magnet_pulls_with_radius(self.pull_radius(), player, drops, policy, bag)
    }
}

/// 按给定吸取半径（格）、磁铁策略与背包余量规划本刻要吸附的掉落物。
///
/// 便于护符位、测试或非饰品来源复用同一套启停、过滤与满包停吸规则。
pub fn plan_magnet_pulls_with_radius(
    radius: u32,
    player: (Coord, Coord, Coord),
    drops: &[MagnetDrop<'_>],
    policy: &MagnetPolicy,
    bag: &BagRoom,
) -> MagnetDecision {
    let mut out = MagnetDecision::default();
    if !policy.enabled {
        out.skipped = (0..drops.len())
            .map(|i| (i, PullSkipReason::Disabled))
            .collect();
        return out;
    }
    if radius == 0 {
        out.skipped = (0..drops.len())
            .map(|i| (i, PullSkipReason::NoPullAccessory))
            .collect();
        return out;
    }
    let mut remaining = bag.clone();
    let r = i64::from(radius);
    let r_sq = r.saturating_mul(r);
    for (i, drop) in drops.iter().enumerate() {
        if drop.count == 0 {
            out.skipped.push((i, PullSkipReason::EmptyDrop));
            continue;
        }
        let d_sq = mw_coord::dist_sq(
            [drop.pos.0, drop.pos.1, drop.pos.2],
            [player.0, player.1, player.2],
        );
        if d_sq > r_sq {
            out.skipped.push((i, PullSkipReason::OutOfRange));
            continue;
        }
        if !policy.allows_item(drop.item_id) {
            out.skipped.push((i, PullSkipReason::Filtered));
            continue;
        }
        if policy
            .max_pulls_per_tick
            .is_some_and(|cap| out.pulled.len() >= cap)
        {
            out.skipped.push((i, PullSkipReason::TickLimit));
            continue;
        }
        if policy.pause_when_full {
            if remaining.is_full() {
                out.paused_full = true;
                out.skipped.push((i, PullSkipReason::BagFull));
                continue;
            }
            if !remaining.try_reserve(drop.item_id, drop.count) {
                out.skipped.push((i, PullSkipReason::BagFull));
                continue;
            }
        }
        out.pulled.push(i);
    }
    out
}
