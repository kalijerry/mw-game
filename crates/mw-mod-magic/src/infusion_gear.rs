//! 装备用的两种锭。灌质钢是钢里灌共振晶；蚀钢要四对副材把稳定度堆到 80。数值暂定。

use crate::table_craft::InfusionRecipe;
use mw_magic::Essence;

pub(crate) const INFUSED_STEEL: InfusionRecipe = InfusionRecipe {
    id: "infused_steel_ingot",
    count: 1,
    main: "ingot_steel",
    sides: &[("resonance_crystal", 2)],
    stability: 50,
    need: &[(Essence::Tough, 10), (Essence::Flow, 10)],
};

pub(crate) const DECAY_STEEL: InfusionRecipe = InfusionRecipe {
    id: "decay_steel_ingot",
    count: 1,
    main: "ingot_steel",
    sides: &[
        ("resonance_crystal", 2),
        ("coke", 2),
        ("sulfur", 2),
        ("ingot_titanium", 2),
    ],
    stability: 80,
    need: &[(Essence::Rust, 20), (Essence::Tough, 20)],
};
