//! 每种田间作物的种子、收获物和阶段方块都装进了游戏的物品表与方块表。
//! 用一个不收区块的联机端取表，不开服务。
#![cfg(feature = "farm")]

mod kit;

use mw_mod_farm::host::FIELD_CROPS;
use mw_world::BlockRegistry;

#[test]
fn every_field_crop_is_in_the_item_and_block_tables() {
    let game = kit::blank_remote(&Default::default());
    let items = game.shared_catalog().0;
    for crop in &FIELD_CROPS {
        assert!(items.id(crop.seed).is_some(), "缺种子 {}", crop.seed);
        assert!(
            items.id(crop.produce).is_some(),
            "缺收获物 {}",
            crop.produce
        );
        for name in crop.blocks {
            assert!(game.registry().lookup(name).is_some(), "缺方块 {name}");
        }
    }
}
