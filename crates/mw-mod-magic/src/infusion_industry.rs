//! 和工业互通的注谐配方：每条顶掉一道工业工序，代价是谐质，并且都要吃一样工业产物。
//! 数值是暂定值，待平衡。
//!
//! | 产物 | 顶掉的工序 | 要吃的工业产物 |
//! | --- | --- | --- |
//! | 钢锭 | 钢厂炼钢 | 焦炭 |
//! | 硅晶锭 | 电解与拉晶 | 焦炭 |
//! | 塑料板 | 炼油聚合 | 催化剂 |
//! | 水泥 | 回转窑与水泥磨 | 炉渣 |
//! | 不锈钢锭 | 合金炉 | 钢锭 |
//! | 催化剂 | 装配机 | 铝板 |

use crate::table_craft::InfusionRecipe;
use mw_magic::Essence;

pub(crate) const STEEL: InfusionRecipe = InfusionRecipe {
    id: "ingot_steel",
    count: 3,
    main: "iron_ingot",
    sides: &[("iron_ingot", 2), ("coke", 2)],
    stability: 60,
    need: &[(Essence::Heat, 12), (Essence::Tough, 6)],
};

pub(crate) const SILICON: InfusionRecipe = InfusionRecipe {
    id: "boule_silicon",
    count: 1,
    main: "quartz",
    sides: &[("sand", 2), ("coke", 2)],
    stability: 60,
    need: &[(Essence::Heat, 16), (Essence::Cast, 16)],
};

pub(crate) const PLASTIC: InfusionRecipe = InfusionRecipe {
    id: "plate_plastic",
    count: 3,
    main: "catalyst",
    sides: &[("biomass", 2)],
    stability: 50,
    need: &[(Essence::Flow, 10), (Essence::Cast, 10)],
};

pub(crate) const CEMENT: InfusionRecipe = InfusionRecipe {
    id: "cement",
    count: 6,
    main: "limestone",
    sides: &[("slag", 2), ("limestone", 2)],
    stability: 60,
    need: &[(Essence::Heat, 8), (Essence::Tough, 8)],
};

pub(crate) const STAINLESS: InfusionRecipe = InfusionRecipe {
    id: "ingot_stainless",
    count: 4,
    main: "ingot_steel",
    sides: &[
        ("ingot_steel", 2),
        ("ingot_nickel", 2),
        ("ingot_chromium", 2),
    ],
    stability: 70,
    need: &[(Essence::Heat, 16), (Essence::Tough, 16)],
};

pub(crate) const CATALYST: InfusionRecipe = InfusionRecipe {
    id: "catalyst",
    count: 2,
    main: "iron_ingot",
    sides: &[("plate_aluminum", 2)],
    stability: 50,
    need: &[(Essence::Flow, 6), (Essence::Heat, 6)],
};
