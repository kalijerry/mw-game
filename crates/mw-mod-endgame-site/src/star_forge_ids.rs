//! 恒星熔炉用到的宿主编号与配方表。

use mw_endgame::star_forge::Bay;

/// 一批熔炼时长。
pub const BATCH_MS: u32 = 10_000;
/// 熔炼要求的核温（设计篇 L14）。
pub const SMELT_TEMP: u32 = 7_000;
/// 一批熔融金属、等离子或它的原料气的量，毫升（与熔化炉一锭 100 一致）。
pub const BATCH_ML: u32 = 100;

/// 熔炼舱收的料与做出的锭。基础矿石做热锭，催化合金锭重熔为星熔合金锭，
/// 铁锭直炼钢锭，煤致密核烧成熔星炉灰，远外域钨/钛矿块直炼对应金属锭。
pub const STAR_FORGE_SMELT: [(&str, &str); 7] = [
    ("iron_ore", "hot_iron_ingot"),
    ("copper_ore", "hot_copper_ingot"),
    ("catalyst_alloy_ingot", "stellar_alloy_ingot"),
    ("iron_ingot", "ingot_steel"),
    ("dense_core_coal", "star_forge_ash"),
    ("ore_chunk_tungsten", "ingot_tungsten"),
    ("ore_chunk_titanium", "ingot_titanium"),
];
/// 熔融舱收的矿与做出的熔融金属。
const MELT: [(&str, &str); 6] = [
    ("iron_ore", "molten_iron"),
    ("copper_ore", "molten_copper"),
    ("nickel_ore", "molten_nickel"),
    ("ore_gold", "molten_gold"),
    ("ore_chunk_tungsten", "molten_tungsten"),
    ("ore_chunk_titanium", "molten_titanium"),
];
/// 等离子舱的高温转化配方：在燃烧档 3 下将氢气电离为热等离子体。
const PLASMA: (&str, &str) = ("hydrogen", "hot_plasma");

/// 宿主编号：燃料与三种舱的配方。
#[derive(Clone, Default)]
pub struct StarForgeIds {
    pub(crate) depot: Option<u32>,
    pub(crate) fuel: Option<u32>,
    /// 矿石物品 → 热锭物品。
    pub(crate) smelt: Vec<(u32, u32)>,
    /// 矿石物品 → 熔融金属流体。
    pub(crate) melt: Vec<(u32, u32)>,
    /// 原料气流体 → 等离子流体。
    pub(crate) plasma: Option<(u32, u32)>,
}

impl StarForgeIds {
    /// 把稳定键换成宿主里的物品编号与流体编号。
    pub fn resolve(
        item: impl Fn(&str) -> Option<u32>,
        fluid: impl Fn(&str) -> Option<u32>,
    ) -> Self {
        Self {
            depot: item("star_fuel_depot"),
            fuel: item("star_core_fuel"),
            smelt: STAR_FORGE_SMELT
                .iter()
                .filter_map(|&(ore, hot)| Some((item(ore)?, item(hot)?)))
                .collect(),
            melt: MELT
                .iter()
                .filter_map(|&(ore, out)| Some((item(ore)?, fluid(out)?)))
                .collect(),
            plasma: fluid(PLASMA.0).zip(fluid(PLASMA.1)),
        }
    }

    /// 某种舱收矿时认的配方表。
    pub(crate) fn ores(&self, bay: Bay) -> &[(u32, u32)] {
        match bay {
            Bay::Smelt => &self.smelt,
            Bay::Melt => &self.melt,
            Bay::Plasma => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn smelt_and_melt_tables_have_unique_inputs_and_resolve() {
        let smelt_inputs: HashSet<&str> = STAR_FORGE_SMELT.iter().map(|&(i, _)| i).collect();
        let melt_inputs: HashSet<&str> = MELT.iter().map(|&(i, _)| i).collect();
        assert_eq!(smelt_inputs.len(), STAR_FORGE_SMELT.len());
        assert_eq!(melt_inputs.len(), MELT.len());
        assert!(STAR_FORGE_SMELT.contains(&("iron_ingot", "ingot_steel")));
        assert!(STAR_FORGE_SMELT.contains(&("ore_chunk_tungsten", "ingot_tungsten")));
        assert!(MELT.contains(&("ore_chunk_titanium", "molten_titanium")));

        let ids = StarForgeIds::resolve(|_| Some(1), |_| Some(2));
        assert_eq!(ids.smelt.len(), STAR_FORGE_SMELT.len());
        assert_eq!(ids.melt.len(), MELT.len());
        assert_eq!(ids.plasma, Some((2, 2)));
        assert_eq!(ids.ores(Bay::Smelt).len(), STAR_FORGE_SMELT.len());
        assert_eq!(ids.ores(Bay::Melt).len(), MELT.len());
        assert!(ids.ores(Bay::Plasma).is_empty());
    }
}
