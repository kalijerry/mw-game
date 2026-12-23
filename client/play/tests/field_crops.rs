//! 露天作物：每种作物的种子、收获物和阶段方块都在游戏里。种植与采集见联机台架。

#![cfg(feature = "farm")]

use mw_mod_farm::host::{register_blocks, FIELD_CROPS};
use mw_play::default_items;
use mw_world::{BlockRegistry, Registry};

#[test]
fn every_field_crop_has_its_items_and_blocks() {
    let (items, _) = default_items().unwrap();
    let mut blocks = Registry::new();
    register_blocks(&mut blocks).unwrap();
    for crop in &FIELD_CROPS {
        assert!(items.id(crop.seed).is_some(), "缺种子 {}", crop.seed);
        assert!(
            items.id(crop.produce).is_some(),
            "缺收获物 {}",
            crop.produce
        );
        for name in crop.blocks {
            assert!(blocks.lookup(name).is_some(), "缺方块 {name}");
        }
    }
}
