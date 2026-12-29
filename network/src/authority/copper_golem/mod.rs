//! 铜箱氧化计时、铜质自动分拣傀儡与铜傀儡雕像姿势的持久化状态及常量。
//!
//! 规则纯函数见 [`rules`]，每步推进见 [`step`]，放置召唤/涂蜡刮氧化/交互见 [`interact`]。
//! 存档域名为 `authority-copper-golems`（按维度独立）。

pub(in crate::authority) mod interact;
pub(in crate::authority) mod journal;
mod lifecycle;
pub(in crate::authority) mod rules;
pub(in crate::authority) mod step;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_golem;
#[cfg(test)]
mod tests_safety;
#[cfg(test)]
mod tests_sorter;

use anyhow::{anyhow, ensure, Result};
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

/// 存档与日志载荷字节上限（4 MiB）。
const MAX_SAVE_BYTES: usize = 4 * 1024 * 1024;
/// 单维度活跃铜傀儡上限。
const MAX_GOLEMS: usize = 4096;
/// 单维度雕像姿势记录上限。
const MAX_STATUES: usize = 16_384;
/// 单维度铜箱氧化计时记录上限。
const MAX_CHEST_OX: usize = 16_384;

/// 一个维度的铜箱氧化计时、铜傀儡与雕像姿势状态。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::authority) struct CopperGolemHost {
    /// 交接日志修订号；仅在日志提交的原子变更时递增。
    #[serde(default)]
    pub(in crate::authority) rev: u64,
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
    /// 编码为有界 JSON 字节供存档与交接日志复用。
    pub(in crate::authority) fn encode(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(self).map_err(|e| anyhow!("{DOMAIN} encode: {e}"))?;
        ensure!(
            bytes.len() <= MAX_SAVE_BYTES,
            "{DOMAIN} exceeds size limit ({} > {MAX_SAVE_BYTES})",
            bytes.len()
        );
        Ok(bytes)
    }

    /// 有界反序列化并校验条数、标识、氧化档位、雕像姿势与访问列表上限。
    pub(in crate::authority) fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_SAVE_BYTES,
            "{DOMAIN} exceeds size limit ({} > {MAX_SAVE_BYTES})",
            bytes.len()
        );
        let mut host: Self = serde_json::from_slice(bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))?;
        ensure!(
            host.golems.len() <= MAX_GOLEMS,
            "{DOMAIN} too many golems: {}",
            host.golems.len()
        );
        ensure!(
            host.statues.len() <= MAX_STATUES,
            "{DOMAIN} too many statues: {}",
            host.statues.len()
        );
        ensure!(
            host.chest_ox.len() <= MAX_CHEST_OX,
            "{DOMAIN} too many chest timers: {}",
            host.chest_ox.len()
        );
        for (&id, rec) in &host.golems {
            ensure!(
                rec.id == id,
                "{DOMAIN} golem id mismatch: {id} != {}",
                rec.id
            );
            ensure!(
                rec.oxidation <= 3,
                "{DOMAIN} invalid oxidation {}",
                rec.oxidation
            );
            ensure!(
                rec.visited.len() <= MAX_VISITS,
                "{DOMAIN} visited exceeds cap: {}",
                rec.visited.len()
            );
            if let Some(held) = &rec.held {
                ensure!(
                    held.count > 0 && held.count <= MAX_CARRY && !held.item.is_empty(),
                    "{DOMAIN} invalid held item for golem {id}"
                );
            }
        }
        for (&pos, &pose) in &host.statues {
            ensure!(pose <= 3, "{DOMAIN} invalid statue pose {pose} at {pos:?}");
        }
        if let Some(&max_id) = host.golems.keys().next_back() {
            if host.next_id == 0 {
                host.next_id = max_id
                    .checked_add(1)
                    .ok_or_else(|| anyhow!("{DOMAIN} next_id overflow"))?;
            } else {
                ensure!(
                    host.next_id > max_id,
                    "{DOMAIN} next_id {} <= max golem id {max_id}",
                    host.next_id
                );
            }
        } else if host.next_id == 0 {
            host.next_id = 1;
        }
        Ok(host)
    }

    /// 打开维度时读取铜傀儡存档域；损坏或越界拒绝开服。
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        match store.read_state(DOMAIN)? {
            Some(bytes) => Self::decode(&bytes),
            None => Ok(Self {
                next_id: 1,
                ..Self::default()
            }),
        }
    }

    /// 存档时写出；全空且修订为 0 时清理域名。
    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.rev == 0
            && self.golems.is_empty()
            && self.statues.is_empty()
            && self.chest_ox.is_empty()
        {
            store.remove_state(DOMAIN)?;
            return Ok(());
        }
        let bytes = self.encode()?;
        store.write_state(DOMAIN, &bytes)?;
        Ok(())
    }

    /// 在 `cell` 处生成一只新铜傀儡并返回编号；编号耗尽或超上限则返回错误。
    pub(in crate::authority) fn spawn_at(
        &mut self,
        cell: [Coord; 3],
        oxidation: u8,
        now_ms: u64,
    ) -> Result<u64> {
        ensure!(
            self.golems.len() < MAX_GOLEMS,
            "{DOMAIN} golem capacity reached"
        );
        let id = self.next_id.max(1);
        self.next_id = id
            .checked_add(1)
            .ok_or_else(|| anyhow!("{DOMAIN} next_id overflow"))?;
        let rec = GolemRecord {
            id,
            pos_mm: rules::cell_base_mm(cell),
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
        Ok(id)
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
