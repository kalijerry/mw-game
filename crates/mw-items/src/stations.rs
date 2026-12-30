//! 配方站的附加资料：设备等级，以及不进物品配方表的流体配方。
//! 由持有设备数据的包装配，界面只读；物品和液体都用标识指代。

use std::collections::BTreeMap;

/// 一条流体配方。液体按毫升计，`energy` 是整批能量。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidRecipe {
    /// 配方站标识。
    pub station: String,
    /// 这条配方要求的最低设备等级；0 表示能跑该配方站的设备都行。
    pub min_tier: u8,
    /// 流体输入：（流体标识，毫升）。
    pub fluids_in: Vec<(String, u32)>,
    /// 流体输出：（流体标识，毫升）。
    pub fluids_out: Vec<(String, u32)>,
    /// 物品输入：（物品标识，件数）。
    pub items_in: Vec<(String, u32)>,
    /// 物品输出：（物品标识，件数）。
    pub items_out: Vec<(String, u32)>,
    /// 耗时，单位为游戏毫秒。
    pub time_ms: u32,
    /// 整批能量。
    pub energy: u32,
}

/// 配方站等级与流体配方的集合。
#[derive(Clone, Debug, Default)]
pub struct StationBook {
    tiers: BTreeMap<String, u8>,
    /// 配方站 → 能跑它的设备（等级，物品标识）。
    workers: BTreeMap<String, Vec<(u8, String)>>,
    fluids: Vec<FluidRecipe>,
    /// 配方表之外的来源与用途，跟配方站资料一起交给界面。
    pub sources: crate::source::SourceBook,
}

impl StationBook {
    /// 登记一台设备能跑 `station` 的配方；多台时记最低等级。
    pub fn add_station(&mut self, station: &str, tier: u8) {
        let t = self.tiers.entry(station.to_owned()).or_insert(tier);
        *t = (*t).min(tier);
    }

    /// 登记能跑 `station` 的一台设备的物品标识。
    pub fn add_worker(&mut self, station: &str, tier: u8, item: &str) {
        let list = self.workers.entry(station.to_owned()).or_default();
        list.push((tier, item.to_owned()));
    }

    /// 能跑这条流体配方的最低一档设备的物品标识。
    pub fn worker(&self, recipe: &FluidRecipe) -> Option<&str> {
        let list = self.workers.get(&recipe.station)?;
        let fit = list.iter().filter(|(tier, _)| *tier >= recipe.min_tier);
        fit.min().map(|(_, item)| item.as_str())
    }

    /// 登记过的、能跑 `station` 配方的全部设备物品标识。
    pub fn workers_of<'a>(&'a self, station: &str) -> impl Iterator<Item = &'a str> {
        let list = self.workers.get(station).into_iter().flatten();
        list.map(|(_, item)| item.as_str())
    }

    /// 登记一条流体配方。
    pub fn add_fluid(&mut self, recipe: FluidRecipe) {
        self.fluids.push(recipe);
    }

    /// 能跑该配方站的最低设备等级。
    pub fn tier(&self, station: &str) -> Option<u8> {
        self.tiers.get(station).copied()
    }

    /// 全部流体配方，按登记顺序。
    pub fn fluids(&self) -> &[FluidRecipe] {
        &self.fluids
    }
}
