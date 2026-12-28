//! 地下矿物的高度分布。

use std::collections::BTreeMap;

use crate::abundance::{
    CELL as VEIN_CELL, CLUSTERS, CLUSTER_RADIUS, COVER, PRESENCE_PERCENT as VEIN_PRESENCE,
};
use crate::hash::hash2;
use crate::mainline_ore as deep;
use crate::ores::{DepositKind, ScatteredDeposits, CELL};
use crate::palette::{Palette, ORE_NAMES};
use crate::rare_ore::RareOre;
use crate::terrain::{HeightSource, LayeredTerrain};
use mw_world::{BlockDef, BlockRegistry, Registry};

/// 高度分布覆盖 `0..PROFILE_HEIGHT`。
pub const PROFILE_HEIGHT: usize = 128;

/// 一种方块按高度的期望数量（每列）。
#[derive(Clone, Debug)]
pub struct OreProfile {
    per_y: [f64; PROFILE_HEIGHT],
    /// 矿床在正上方的地表留有露头。
    pub outcrop: bool,
}

impl Default for OreProfile {
    fn default() -> Self {
        OreProfile {
            per_y: [0.0; PROFILE_HEIGHT],
            outcrop: false,
        }
    }
}

impl OreProfile {
    /// 并入另一份分布。
    pub fn merge(&mut self, other: &OreProfile) {
        self.outcrop |= other.outcrop;
        for (a, b) in self.per_y.iter_mut().zip(other.per_y) {
            *a += b;
        }
    }

    /// 一个区块竖列（16×16 格宽、从底到顶）里平均有几块。
    pub fn per_column(&self) -> f64 {
        self.per_y.iter().sum::<f64>() * 256.0
    }

    /// 出现的最低和最高高度。
    pub fn range(&self) -> Option<(i64, i64)> {
        let low = self.per_y.iter().position(|&v| v > 0.0)?;
        let high = self.per_y.iter().rposition(|&v| v > 0.0)?;
        Some((low as i64, high as i64))
    }

    /// 最多的一段：包含最大值、且不低于最大值八成的连续高度。
    pub fn peak(&self) -> Option<(i64, i64)> {
        let max = self.per_y.iter().copied().fold(0.0, f64::max);
        if max <= 0.0 {
            return None;
        }
        let at = self.per_y.iter().position(|&v| v >= max)?;
        let dense = |v: &&f64| **v >= max * 0.8;
        let below = self.per_y[..at].iter().rev().take_while(dense).count();
        let above = self.per_y[at..].iter().take_while(dense).count();
        Some(((at - below) as i64, (at + above - 1) as i64))
    }

    /// 某一高度的期望数量。
    pub fn at(&self, y: usize) -> f64 {
        self.per_y.get(y).copied().unwrap_or(0.0)
    }

    fn add(&mut self, y: i64, amount: f64) {
        // y = 0 是基岩，矿只换岩石。
        let layer = usize::try_from(y).ok().filter(|&y| y > 0);
        if let Some(v) = layer.and_then(|y| self.per_y.get_mut(y)) {
            *v += amount;
        }
    }
}

/// 地表高度的抽样：某一高度上有多少比例的地方还埋在地下。
struct Ground(Vec<i64>);

impl Ground {
    fn sample() -> Self {
        let terrain = LayeredTerrain::default();
        let spread = |i: i64| (hash2(0, 0x7a1, i, 0) % 40_000) as i64 - 20_000;
        Ground(
            (0..1024)
                .map(|i| terrain.surface(0, spread(2 * i), spread(2 * i + 1)))
                .collect(),
        )
    }

    fn buried(&self, y: i64, cover: i64) -> f64 {
        let n = self.0.iter().filter(|&&s| y <= s - cover).count();
        n as f64 / self.0.len() as f64
    }
}

struct Profiles {
    ground: Ground,
    by_block: BTreeMap<String, OreProfile>,
}

impl Profiles {
    /// 中心在 `[y_min, y_max]` 均匀分布的矿体：`columns` 是每列的矿体数，
    /// `area(dy)` 是离中心 `dy` 处的水平截面格数。
    #[allow(clippy::too_many_arguments)]
    fn body(
        &mut self,
        block: &str,
        (y_min, y_max): (i64, i64),
        columns: f64,
        half: i64,
        cover: i64,
        area: impl Fn(i64) -> f64,
    ) {
        let each = columns / (y_max - y_min + 1) as f64;
        let profile = self.by_block.entry(block.to_owned()).or_default();
        for centre in y_min..=y_max {
            for dy in -half..=half {
                let y = centre + dy;
                let amount = each * area(dy) * self.ground.buried(y, cover);
                profile.add(y, amount);
            }
        }
    }

    /// 椭球矿床表，算法同 [`crate::ores`]。
    fn kinds(
        &mut self,
        names: &dyn BlockRegistry,
        kinds: &[DepositKind],
        presence: f64,
        cell: i64,
        cover: i64,
    ) {
        let total: u32 = kinds.iter().map(|k| k.weight).sum();
        for k in kinds {
            let columns = presence * f64::from(k.weight) / f64::from(total) / (cell * cell) as f64;
            let parts: Vec<_> = std::iter::once(k.main)
                .chain(k.companions.iter().copied())
                .chain(k.trace)
                .collect();
            let shares: u32 = parts.iter().map(|p| p.1).sum();
            let (r, ry) = (k.radius as f64, (k.radius * 2 / 3).max(2));
            for (block, weight) in parts {
                let Some(def) = names.def(block) else {
                    continue;
                };
                let share = f64::from(weight) / f64::from(shares);
                self.body(
                    &def.name,
                    (k.y_min, k.y_max),
                    columns * share,
                    ry,
                    cover,
                    |dy| 3.0 * r * r * (1.0 - (dy * dy) as f64 / (ry * ry + 1) as f64),
                );
            }
        }
    }

    /// 16³ 单元里的小矿团。
    fn cluster(&mut self, block: &str, y: (i64, i64), permille: u64, r: i64, cover: i64) {
        let columns = permille as f64 / 1000.0 / 256.0 * (y.1 - y.0 + 1) as f64 / 16.0;
        self.body(block, y, columns, r, cover, |dy| {
            3.0 * (r * r - dy * dy) as f64 + 1.0
        });
    }
}

/// 一张矿床表里各方块的相对分布，给外域这类只换矿床表的世界用。
pub fn deposits(names: &dyn BlockRegistry, kinds: &[DepositKind]) -> BTreeMap<String, OreProfile> {
    let mut p = Profiles {
        ground: Ground::sample(),
        by_block: BTreeMap::new(),
    };
    p.kinds(names, kinds, 1.0, CELL, COVER);
    p.by_block
}

/// 主世界各种地下矿物的分布。`rare` 是别的包登记的稀有矿：`(方块名, 规格)`。
pub fn overworld(rare: &[(&str, RareOre)]) -> Result<BTreeMap<String, OreProfile>, String> {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg)?;
    let mut home = [None; 5];
    for (slot, name) in home.iter_mut().zip(crate::home_ores::HOME_ORE_BLOCKS) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1))?;
        }
        *slot = reg.lookup(name);
    }
    let mut p = Profiles {
        ground: Ground::sample(),
        by_block: BTreeMap::new(),
    };

    let base = ScatteredDeposits::native_default(&palette);
    p.kinds(
        &reg,
        &base.kinds,
        base.presence_percent as f64 / 100.0,
        CELL,
        COVER,
    );
    let extra = crate::home_ores::deposits(&palette, home);
    for kind in base.kinds.iter().chain(&extra.kinds) {
        if let Some(def) = reg.def(kind.main.0) {
            p.by_block.entry(def.name.clone()).or_default().outcrop = true;
        }
    }
    p.kinds(
        &reg,
        &extra.kinds,
        extra.presence_percent as f64 / 100.0,
        CELL,
        COVER,
    );
    p.kinds(
        &reg,
        &base.kinds,
        VEIN_PRESENCE as f64 / 100.0,
        VEIN_CELL,
        COVER,
    );
    for (ore, y_min, y_max, permille) in CLUSTERS {
        let name = format!("base:ore_{}", ORE_NAMES[ore]);
        p.cluster(&name, (y_min, y_max), permille, CLUSTER_RADIUS, COVER);
    }
    // 零散矿点：每个区块柱每层固定个数。
    for band in &crate::scatter::ScatterStage::default().bands {
        let span = (band.y_max - band.y_min + 1) as f64;
        for i in 0..band.per_column {
            let ore = ORE_NAMES[band.ores[i % band.ores.len()]];
            let profile = p.by_block.entry(format!("base:ore_{ore}")).or_default();
            for y in band.y_min..=band.y_max {
                profile.add(y, p.ground.buried(y, 6) / span / 256.0);
            }
        }
    }
    for (name, ore) in rare {
        p.cluster(name, (ore.y_min, ore.y_max), ore.permille, ore.radius, 6);
    }
    p.cluster(
        "base:ore_deep_crystal",
        (deep::DEEP_CRYSTAL_MIN_Y, deep::DEEP_CRYSTAL_MAX_Y),
        deep::DEEP_CRYSTAL_PERMILLE,
        deep::DEEP_CRYSTAL_RADIUS,
        4,
    );
    p.cluster(
        "base:rift_stone",
        (deep::RIFT_STONE_MIN_Y, deep::RIFT_STONE_MAX_Y),
        deep::RIFT_SEAM_PERMILLE,
        deep::RIFT_SEAM_RADIUS,
        4,
    );
    Ok(p.by_block)
}
