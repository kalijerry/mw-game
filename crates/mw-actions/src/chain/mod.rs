//! 按住键的连锁挖掘：开关与数值、哪些方块能连、从点中的格子往外选哪些格。
//!
//! 单机、服务端和客户端的“将挖 N 格”共用这一份。客户端只报点中的格子，
//! 权威一侧用 [`select_vein`] 或 [`select`] 重算，再用 [`extend`] 并进同一次挖掘。

mod extend;
mod vein;

pub use extend::{eligible, extend, Extended, Request};
pub use vein::select_vein;

use mw_gear::magic_corruption_tier_gear::{is_chain_tool, CHAIN_EXTRA_WEAR, CHAIN_LIMIT};

use mw_world::Coord;
use std::collections::{BTreeSet, VecDeque};

/// 一次连锁的格数硬上限，数据里写得再大也按它截。
pub const MAX_CHAIN: u16 = 256;

/// 连锁挖掘的规则。默认关闭，版本数据打开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainRules {
    /// 是否启用。
    pub enabled: bool,
    /// 一次最多挖几格，含点中的那格。
    pub limit: u16,
    /// 每多挖一格多耗的消耗值（微点，4_000_000 微点扣 1 点饱食或饱和）。
    pub hunger_micro: u32,
}

impl ChainRules {
    /// 启用时的默认数值：最多 64 格，每多一格耗 0.1。
    pub const ON: Self = Self {
        enabled: true,
        limit: 64,
        hunger_micro: 100_000,
    };

    /// 版本开关（`edition.json` 的 `rules.chain_mining`）对应的规则。
    pub fn switched(on: bool) -> Self {
        match on {
            true => Self::ON,
            false => Self::default(),
        }
    }

    /// 手上拿着 `item` 时实际生效的规则。自带连锁的工具按它自己的格数上限算，
    /// 版本没开连锁也能用；其余照版本规则。
    pub fn holding(self, item: Option<&str>) -> Self {
        match item.is_some_and(chain_tool) {
            true => Self {
                enabled: true,
                limit: CHAIN_LIMIT as u16,
                ..self
            },
            false => self,
        }
    }

    /// 除点中的格子外最多还能带几格。
    pub fn extra_limit(&self) -> usize {
        match self.enabled {
            true => usize::from(self.limit.min(MAX_CHAIN)).saturating_sub(1),
            false => 0,
        }
    }

    /// 现有饱食还够多挖几格。`bar` 是饱食点数，`saturation` 是毫点，`spent` 是已累计的消耗微点。
    pub fn fed_cells(&self, bar: u8, saturation: u32, spent: u32) -> usize {
        let points_milli = u64::from(bar) * 1_000 + u64::from(saturation);
        let left = (points_milli * 4_000).saturating_sub(u64::from(spent));
        match self.hunger_micro {
            0 => usize::MAX,
            per => usize::try_from(left / u64::from(per)).unwrap_or(usize::MAX),
        }
    }
}

impl Default for ChainRules {
    fn default() -> Self {
        let Self {
            limit,
            hunger_micro,
            ..
        } = Self::ON;
        Self {
            enabled: false,
            limit,
            hunger_micro,
        }
    }
}

/// `key` 是物品标识，带不带 `base:` 都认。
fn chain_tool(key: &str) -> bool {
    let bare = key.strip_prefix("base:").unwrap_or(key);
    is_chain_tool(&format!("base:{bare}"))
}

/// 连锁时手上这件工具每格多耗的耐久，含点中的那格。
pub fn extra_wear(item: Option<&str>) -> u32 {
    match item.is_some_and(chain_tool) {
        true => CHAIN_EXTRA_WEAR,
        false => 0,
    }
}

/// 矿石方块。矿根和选矿机控制器名字也带 `ore_`，不算。
pub fn is_ore(name: &str) -> bool {
    let base = name.strip_prefix("base:").unwrap_or(name);
    let natural = base.starts_with("ore_")
        && !base.starts_with("ore_root_")
        && !base.starts_with("ore_complex_");
    natural || base.starts_with("vault_ore_") || base.starts_with("clump_ore_")
}

/// 原木。洗木机 `log_washer` 是机器。
pub fn is_log(name: &str) -> bool {
    let base = name.strip_prefix("base:").unwrap_or(name);
    base == "log" || (base.starts_with("log_") && base != "log_washer") || base.ends_with("_log")
}

/// 能按住键连锁的方块：矿石、原木、天然的石头和泥土。机器、容器和建筑方块不算。
pub fn chains(name: &str) -> bool {
    let base = name.strip_prefix("base:").unwrap_or(name);
    is_ore(base)
        || is_log(base)
        || matches!(
            base,
            "stone"
                | "deep_stone"
                | "limestone"
                | "sandstone"
                | "moss_stone"
                | "cooled_basalt"
                | "rift_stone"
                | "dirt"
                | "grass"
                | "topsoil_loam"
                | "soil_humus"
                | "soil_bog"
                | "reef_tundra_soil"
                | "clay"
        )
}

/// 从 `origin` 往外按层找相连的格子，含斜向相邻：先六个面，再十二条棱，最后八个角。
///
/// 返回不含 `origin` 的至多 `max` 格，只穿过 `takes` 认的格子。顺序只由输入决定。
pub fn select(
    origin: [Coord; 3],
    max: usize,
    mut takes: impl FnMut([Coord; 3]) -> bool,
) -> Vec<[Coord; 3]> {
    let mut around: Vec<[Coord; 3]> = (0..27)
        .map(|i| [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1].map(Coord::from))
        .filter(|d| *d != [0, 0, 0])
        .collect();
    around.sort_by_key(|d| d.iter().filter(|v| **v != 0).count());
    let mut seen = BTreeSet::from([origin]);
    let mut queue = VecDeque::from([origin]);
    let mut out = Vec::new();
    while let Some(at) = queue.pop_front() {
        for d in &around {
            if out.len() >= max {
                return out;
            }
            let next: Option<Vec<Coord>> = (0..3).map(|k| at[k].checked_add(d[k])).collect();
            let Some(Ok(next)) = next.map(<[Coord; 3]>::try_from) else {
                continue;
            };
            if seen.insert(next) && takes(next) {
                out.push(next);
                queue.push_back(next);
            }
        }
    }
    out
}
