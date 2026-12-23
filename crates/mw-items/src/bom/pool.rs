//! 统一只读多源库存池快照：汇总背包、快捷栏、行囊、副手、容器与库网库存及工具耐久。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::player::{PlayerInv, HOTBAR};

const GEAR_TOOL_KEY: &str = "gear.tool";

/// 库存池的只读数据来源分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StockSource {
    /// 玩家主背包（快捷栏之后的格）。
    PlayerMain,
    /// 玩家快捷栏（前 9 格）。
    PlayerHotbar,
    /// 已装备收纳行囊。
    PlayerPack,
    /// 玩家副手槽。
    PlayerOffhand,
    /// 当前打开的箱子、熔炉或设备容器。
    OpenContainer,
    /// 邻近可达且未上锁的容器。
    NearbyContainer,
    /// 存储网络（库网）库存。
    VaultStock,
}

/// 统一只读多源库存池快照，全部采用 `BTreeMap` 保证确定性。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngredientPool {
    sources: BTreeMap<StockSource, BTreeMap<String, u64>>,
    tool_durability: BTreeMap<String, u64>,
}

impl IngredientPool {
    /// 创建空库存池快照。
    pub fn new() -> Self {
        Self::default()
    }

    /// 仅从单个背包构建快照（自动切分快捷栏与主背包并统计工具耐久）。
    pub fn from_inventory(reg: &ItemRegistry, inv: &Inventory) -> Self {
        let mut pool = Self::new();
        for (idx, stack) in inv.slots().iter().enumerate() {
            let Some(stack) = *stack else { continue };
            let src = if idx < HOTBAR {
                StockSource::PlayerHotbar
            } else {
                StockSource::PlayerMain
            };
            pool.record_stack(src, reg, stack);
        }
        pool
    }

    /// 从完整玩家随身状态构建快照（快捷栏 + 主背包 + 行囊 + 副手 + 工具耐久）。
    pub fn from_player(reg: &ItemRegistry, player: &PlayerInv) -> Self {
        let mut pool = Self::from_inventory(reg, &player.inv);
        pool.add_inventory(StockSource::PlayerPack, reg, &player.pack);
        pool.add_inventory(StockSource::PlayerOffhand, reg, &player.off);
        pool
    }

    /// 追加整个只读容器中的物品与工具耐久到指定来源。
    pub fn add_inventory(&mut self, source: StockSource, reg: &ItemRegistry, inv: &Inventory) {
        for stack in inv.slots().iter().flatten().copied() {
            self.record_stack(source, reg, stack);
        }
    }

    /// 追加单堆物品并同步统计工具剩余耐久（含 `mw-gear` 组装工具）。
    pub fn record_stack(&mut self, source: StockSource, reg: &ItemRegistry, stack: ItemStack) {
        let key = reg.get(stack.item).key.clone();
        self.add_item(source, key.clone(), u64::from(stack.count));
        if let Some((rem, _)) = reg.tool_durability(stack) {
            self.add_tool_durability(key, u64::from(rem) * u64::from(stack.count));
            return;
        }
        if let Some(bytes) = reg.entry(stack, GEAR_TOOL_KEY) {
            if let (Some(state), Ok(table)) =
                (mw_gear::ToolState::from_bytes(&bytes), mw_gear::builtin())
            {
                if let Some(stats) = state.parts.stats(&table) {
                    let rem = state.remaining(stats.durability);
                    self.add_tool_durability(key, u64::from(rem) * u64::from(stack.count));
                }
            }
        }
    }

    /// 按来源追加指定物品键的只读计数。
    pub fn add_item(&mut self, source: StockSource, item_key: impl Into<String>, count: u64) {
        if count == 0 {
            return;
        }
        let entry = self
            .sources
            .entry(source)
            .or_default()
            .entry(item_key.into())
            .or_insert(0);
        *entry = entry.saturating_add(count);
    }

    /// 按来源追加指定流体键的只读计数（自动规范为 `fluid:<key>`）。
    pub fn add_fluid(&mut self, source: StockSource, fluid_key: &str, ml: u64) {
        let key = if fluid_key.starts_with("fluid:") {
            fluid_key.to_owned()
        } else {
            format!("fluid:{fluid_key}")
        };
        self.add_item(source, key, ml);
    }

    /// 追加某类工具的剩余耐久点数。
    pub fn add_tool_durability(&mut self, tool_key: impl Into<String>, remaining: u64) {
        if remaining == 0 {
            return;
        }
        let entry = self.tool_durability.entry(tool_key.into()).or_insert(0);
        *entry = entry.saturating_add(remaining);
    }

    /// 直接对接 [`mw_gear::ToolState`] 登记一把组装工具的剩余耐久。
    pub fn add_gear_tool(
        &mut self,
        tool_key: impl Into<String>,
        state: &mw_gear::ToolState,
        max_durability: u32,
    ) {
        self.add_tool_durability(tool_key, u64::from(state.remaining(max_durability)));
    }

    /// 查询全部来源汇总后的资源总数。
    pub fn total(&self, key: &str) -> u64 {
        self.sources
            .values()
            .filter_map(|map| map.get(key).copied())
            .fold(0u64, u64::saturating_add)
    }

    /// 查询单个来源内的资源数量。
    pub fn in_source(&self, source: StockSource, key: &str) -> u64 {
        self.sources
            .get(&source)
            .and_then(|map| map.get(key).copied())
            .unwrap_or(0)
    }

    /// 查询持有同类工具的剩余耐久总和。
    pub fn tool_durability(&self, tool_key: &str) -> u64 {
        self.tool_durability.get(tool_key).copied().unwrap_or(0)
    }

    /// 返回某资源在各个非零来源中的数量分布。
    pub fn breakdown(&self, key: &str) -> BTreeMap<StockSource, u64> {
        self.sources
            .iter()
            .filter_map(|(&s, m)| m.get(key).copied().filter(|&n| n > 0).map(|n| (s, n)))
            .collect()
    }

    /// 返回全部资源在所有来源汇总后的只读计数快照。
    pub fn snapshot_totals(&self) -> BTreeMap<String, u64> {
        let mut out = BTreeMap::new();
        for map in self.sources.values() {
            for (k, &v) in map {
                let entry = out.entry(k.clone()).or_insert(0u64);
                *entry = entry.saturating_add(v);
            }
        }
        out
    }
}
