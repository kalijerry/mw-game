//! 功能矿车扩展状态：运输箱矿车（27 格）、漏斗矿车（5 格、锁控）、动力炉矿车（燃煤推进）
//! 与炸药矿车（引信倒计时）。按实体编号存储，随所在维度一起切换与持久化。

mod codec;
mod ops;
mod pickup;
mod rail_auto;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_reclaim;
#[cfg(test)]
mod tests_train;
mod train;
mod unload;

pub(in crate::authority) use ops::{cart_comparator_level, refuel_furnace_cart};
pub(in crate::authority::wildlife) use rail_auto::has_signal_control;

/// 最高信号强度（与 `mw-signal::MAX_LEVEL` 一致）。
pub(super) const MAX_SIGNAL_LEVEL: u8 = 15;

use anyhow::{anyhow, Result};
use mw_items::ItemRegistry;
use mw_mod_containers::Chest;
use mw_save::StateStore;
use mw_transport::{
    cart_container_slots, CART_CHEST_KIND, CART_FURNACE_KIND, CART_HOPPER_KIND, CART_TNT_KIND,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 存档域名称，每个维度独立保存一份。
pub(super) const CARTS_DOMAIN: &str = "base_carts";
/// 漏斗矿车吸物周期（游戏毫秒，快于静止漏斗 400ms）。
pub(super) const HOPPER_CART_PICKUP_MS: u64 = 100;
/// 动力炉矿车最大蓄热时长（游戏毫秒）。
pub(in crate::authority) const FURNACE_CART_MAX_FUEL_MS: u64 = 320_000;
/// 动力炉矿车巡航推动速度（格/秒）。
pub(super) const FURNACE_CART_SPEED: f32 = 3.5;
/// 炸药矿车被通电激活轨引燃后的引信时长（游戏毫秒）。
pub(super) const TNT_CART_FUSE_MS: u64 = 2_000;
/// 炸药矿车脱轨高坠起爆速度阈值（格/秒，对应重力 20 下约 2.8~3 格坠落）。
pub(super) const TNT_CART_FALL_SPEED: f32 = 10.5;
/// 炸药矿车水平撞墙起爆速度阈值（格/秒）。
pub(super) const TNT_CART_IMPACT_SPEED: f32 = 6.0;

/// 单辆功能矿车的扩展状态。
#[derive(Clone, Debug)]
pub(in crate::authority) struct CartRecord {
    /// 容器（运输箱矿车 27 格、漏斗矿车 5 格，其余为空）。
    pub(in crate::authority) container: Option<Chest>,
    /// 漏斗矿车是否被激活铁轨锁定。
    pub(in crate::authority) locked: bool,
    /// 动力炉矿车剩余燃煤驱动时间（游戏毫秒）。
    pub(in crate::authority) fuel_ms: u64,
    /// 炸药矿车剩余引信时间（游戏毫秒）。
    pub(in crate::authority) fuse_ms: Option<u64>,
}

impl CartRecord {
    /// 按矿车种类创建默认空记录。
    pub(in crate::authority) fn for_kind(kind: &str, items: &Arc<ItemRegistry>) -> Option<Self> {
        match kind {
            CART_CHEST_KIND | CART_HOPPER_KIND => Some(Self {
                container: Some(Chest::new(cart_container_slots(kind), items.clone())),
                locked: false,
                fuel_ms: 0,
                fuse_ms: None,
            }),
            CART_FURNACE_KIND => Some(Self {
                container: None,
                locked: false,
                fuel_ms: 0,
                fuse_ms: None,
            }),
            CART_TNT_KIND => Some(Self {
                container: None,
                locked: false,
                fuel_ms: 0,
                fuse_ms: None,
            }),
            _ => None,
        }
    }

    /// 是否仍有需要保存或保留的非空状态。
    pub(super) fn is_active_kind(kind: &str) -> bool {
        matches!(
            kind,
            CART_CHEST_KIND | CART_HOPPER_KIND | CART_FURNACE_KIND | CART_TNT_KIND
        )
    }
}

/// 单维度的功能矿车状态表。
#[derive(Default)]
pub(in crate::authority) struct CartStore {
    pub(in crate::authority) records: BTreeMap<u64, CartRecord>,
    /// 最近一次被矿车占用并正在输出信号的探测铁轨集合，用于离车后清理端口。
    pub(super) active_detectors: BTreeSet<[mw_coord::Coord; 3]>,
    /// 上一次漏斗矿车吸物节拍槽位（`now_ms / HOPPER_CART_PICKUP_MS`）。
    pub(super) pickup_slot: Option<u64>,
    /// 上一次站台漏斗卸货节拍槽位（`now_ms / HOPPER_PERIOD_MS`）。
    pub(super) unload_slot: Option<u64>,
    /// 矿车扩展状态变更修订（仅供调试与日志操作号）。
    pub(super) rev: u64,
}

impl CartStore {
    /// 从存档打开本维度功能矿车状态。
    pub(super) fn open(store: &mut dyn StateStore, items: &Arc<ItemRegistry>) -> Result<Self> {
        let Some(bytes) = store.read_state(CARTS_DOMAIN)? else {
            return Ok(Self::default());
        };
        let records =
            codec::decode(&bytes, items).map_err(|e| anyhow!("{CARTS_DOMAIN} 存档损坏：{e}"))?;
        Ok(Self {
            records,
            ..Self::default()
        })
    }

    /// 持久化本维度功能矿车状态。
    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.records.is_empty() {
            store.remove_state(CARTS_DOMAIN)?;
            return Ok(());
        }
        let bytes = codec::encode(&self.records).map_err(|e| anyhow!("{CARTS_DOMAIN}: {e}"))?;
        store.write_state(CARTS_DOMAIN, &bytes)?;
        Ok(())
    }

    /// 确保功能矿车存在对应记录。
    pub(in crate::authority) fn ensure(
        &mut self,
        id: u64,
        kind: &str,
        items: &Arc<ItemRegistry>,
    ) -> Option<&mut CartRecord> {
        if !CartRecord::is_active_kind(kind) {
            return None;
        }
        Some(
            self.records
                .entry(id)
                .or_insert_with(|| CartRecord::for_kind(kind, items).expect("checked kind")),
        )
    }

    /// 读取矿车记录。
    pub(in crate::authority) fn get(&self, id: u64) -> Option<&CartRecord> {
        self.records.get(&id)
    }

    /// 取出并删除矿车记录（收回或起爆时调用）。
    pub(in crate::authority) fn remove(&mut self, id: u64) -> Option<CartRecord> {
        self.rev = self.rev.wrapping_add(1);
        self.records.remove(&id)
    }

    /// 仅保留仍活跃的矿车记录，防止实体销毁后遗留孤儿记录。
    pub(super) fn retain_ids(&mut self, live: &BTreeSet<u64>) {
        self.records.retain(|id, _| live.contains(id));
    }

    pub(super) fn is_empty(&self) -> bool {
        self.records.is_empty() && self.active_detectors.is_empty()
    }
}
