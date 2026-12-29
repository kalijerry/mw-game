//! 铜箱氧化计时、铜质自动分拣傀儡与铜傀儡雕像姿势的持久化状态及常量。
//!
//! 规则纯函数见 [`rules`]，每步推进见 [`step`]，放置召唤/涂蜡刮氧化/交互见 [`interact`]。
//! 存档域名为 `authority-copper-golems`（按维度独立）。

pub(in crate::authority) mod interact;
mod lifecycle;
pub(in crate::authority) mod rules;
pub(in crate::authority) mod step;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_golem;
#[cfg(test)]
mod tests_sorter;

use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_runtime::action::ResKey;
use mw_runtime::StateStore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 存档域名（按维度一份）。
pub(in crate::authority) const DOMAIN: &str = "authority-copper-golems";

/// 铜傀儡巡检水平半径（格）。
pub(in crate::authority) const SEARCH_RADIUS_XZ: Coord = 32;
/// 铜傀儡巡检竖直半径（格）。
pub(in crate::authority) const SEARCH_RADIUS_Y: Coord = 8;
/// 单轮最多从铜箱取出的同种物品件数。
pub(in crate::authority) const MAX_CARRY: u32 = 16;
/// 单轮最多访问的普通/陷阱箱数量。
pub(in crate::authority) const MAX_VISITS: usize = 10;
/// 无货可取或本轮访问满上限后的闲置冷却（游戏毫秒）。
pub(in crate::authority) const IDLE_MS: u64 = 7_000;
/// 铜傀儡每两次行为尝试之间的最小游戏毫秒。
pub(in crate::authority) const STEP_MS: u64 = 500;
/// 铜傀儡每升一档氧化所需的游戏毫秒（未涂蜡）。
pub(in crate::authority) const OXIDATION_STEP_MS: u64 = 600_000;
/// 铜箱每升一档氧化所需的游戏毫秒（未涂蜡）。
pub(in crate::authority) const CHEST_OXIDATION_STEP_MS: u64 = 600_000;

/// 铜傀儡手持物品的稳定序列化记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::authority) struct HeldItem {
    pub(in crate::authority) item: String,
    pub(in crate::authority) data: Vec<(String, Vec<u8>)>,
    pub(in crate::authority) count: u32,
}

impl HeldItem {
    pub(in crate::authority) fn from_key(key: &ResKey, count: u32) -> Self {
        Self {
            item: key.item.clone(),
            data: key.data.clone(),
            count,
        }
    }

    pub(in crate::authority) fn res_key(&self) -> ResKey {
        ResKey::new(self.item.clone(), self.data.clone())
    }
}

/// 一只活跃铜傀儡的完整持久化状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::authority) struct GolemRecord {
    pub(in crate::authority) id: u64,
    pub(in crate::authority) pos_mm: [Coord; 3],
    pub(in crate::authority) yaw_mdeg: i32,
    pub(in crate::authority) held: Option<HeldItem>,
    /// 氧化阶段 `0..=3`（0 洁净、1 斑驳、2 锈蚀、3 氧化）。
    pub(in crate::authority) oxidation: u8,
    pub(in crate::authority) waxed: bool,
    pub(in crate::authority) ox_timer_ms: u64,
    pub(in crate::authority) idle_until_ms: u64,
    pub(in crate::authority) visited: Vec<[Coord; 3]>,
    pub(in crate::authority) last_step_ms: u64,
}

mod coord_map {
    use mw_coord::Coord;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub(super) fn serialize<S: Serializer, V: Serialize>(
        map: &BTreeMap<[Coord; 3], V>,
        ser: S,
    ) -> Result<S::Ok, S::Error> {
        let rows: Vec<(&[Coord; 3], &V)> = map.iter().collect();
        rows.serialize(ser)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
        de: D,
    ) -> Result<BTreeMap<[Coord; 3], V>, D::Error> {
        let rows: Vec<([Coord; 3], V)> = Vec::deserialize(de)?;
        Ok(rows.into_iter().collect())
    }
}

/// 一个维度的铜箱氧化计时、铜傀儡与雕像姿势状态。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::authority) struct CopperGolemHost {
    pub(in crate::authority) next_id: u64,
    pub(in crate::authority) golems: BTreeMap<u64, GolemRecord>,
    /// 铜傀儡雕像的姿势（`0..=3`，对应比较器读数 `1..=4`）。
    #[serde(with = "coord_map")]
    pub(in crate::authority) statues: BTreeMap<[Coord; 3], u8>,
    /// 未涂蜡铜箱累计氧化毫秒数。
    #[serde(with = "coord_map")]
    pub(in crate::authority) chest_ox: BTreeMap<[Coord; 3], u64>,
    /// 铜傀儡内部提交使用的单调操作号。
    #[serde(default)]
    pub(in crate::authority) next_op: u64,
    #[serde(skip)]
    pub(in crate::authority) last_chest_tick_ms: Option<u64>,
}

impl CopperGolemHost {
    /// 分配一个跨容器/掉落提交单调递增的操作号。
    pub(in crate::authority) fn alloc_op(&mut self, floor: u64) -> u64 {
        let op = self.next_op.max(floor).saturating_add(1);
        self.next_op = op;
        op
    }
    /// 打开维度时读取铜傀儡存档域；损坏拒绝开服。
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        match store.read_state(DOMAIN)? {
            Some(bytes) => {
                let mut host: Self =
                    serde_json::from_slice(&bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))?;
                if host.next_id == 0 {
                    host.next_id = host.golems.keys().next_back().map_or(1, |k| k + 1);
                }
                Ok(host)
            }
            None => Ok(Self {
                next_id: 1,
                ..Self::default()
            }),
        }
    }

    /// 存档时写出；全空且无记录时清理域名。
    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.golems.is_empty() && self.statues.is_empty() && self.chest_ox.is_empty() {
            store.remove_state(DOMAIN)?;
            return Ok(());
        }
        let bytes = serde_json::to_vec(self).map_err(|e| anyhow!("{DOMAIN} encode: {e}"))?;
        store.write_state(DOMAIN, &bytes)?;
        Ok(())
    }

    /// 在 `cell` 处生成一只新铜傀儡并返回编号。
    pub(in crate::authority) fn spawn_at(
        &mut self,
        cell: [Coord; 3],
        oxidation: u8,
        now_ms: u64,
    ) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let rec = GolemRecord {
            id,
            pos_mm: [cell[0] * 1000 + 500, cell[1] * 1000, cell[2] * 1000 + 500],
            yaw_mdeg: 0,
            held: None,
            oxidation: oxidation.min(3),
            waxed: false,
            ox_timer_ms: 0,
            idle_until_ms: 0,
            visited: Vec::new(),
            last_step_ms: now_ms,
        };
        self.golems.insert(id, rec);
        id
    }

    /// 读取雕像当前姿势对应的比较器强度（`1..=4`）。
    pub(in crate::authority) fn statue_signal(&self, pos: [Coord; 3]) -> u8 {
        self.statues.get(&pos).copied().unwrap_or(0).min(3) + 1
    }

    /// 切换雕像姿势 `0 -> 1 -> 2 -> 3 -> 0`，返回新姿势。
    pub(in crate::authority) fn cycle_statue_pose(&mut self, pos: [Coord; 3]) -> u8 {
        let next = (self.statues.get(&pos).copied().unwrap_or(0) + 1) % 4;
        self.statues.insert(pos, next);
        next
    }
}
