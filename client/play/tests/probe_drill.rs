#![cfg(feature = "factory")]
//! 探矿钻：接上传动后报脚下的金属矿和矿根，准星内容能原样编解码。

mod power_support;
mod quarry_fx;

use mw_factory_host::ProbeCard;
use mw_world::{BlockPos, BlockRegistry};
use quarry_fx::*;

const DRILL: BlockPos = BlockPos::new(8, 20, 7);
const DRIVE: BlockPos = BlockPos::new(8, 20, 6);

#[test]
fn an_undriven_probe_reports_nothing() {
    let mut fx = deep_world();
    fx.put(DRILL, "base:mine_probe");
    fx.settle();
    assert_eq!(fx.ind.conveyor.probe(&fx.world, DRILL), Some(None));
    assert_eq!(
        fx.ind.conveyor.probe(&fx.world, AT),
        None,
        "采石机不是探矿钻"
    );
}

#[test]
fn a_driven_probe_counts_ore_and_finds_the_root_below_it() {
    let mut fx = deep_world();
    driven_gear(&mut fx, "base:mine_probe", DRILL, DRIVE);
    // 钻头正下方 39 层两格铁矿，再深处一块矿根。
    fx.put(BlockPos::new(8, -20, 7), "base:ore_iron");
    fx.put(BlockPos::new(7, -20, 7), "base:ore_iron");
    assert!(fx.reg.lookup("base:ore_root_2").is_some());
    fx.put(BlockPos::new(8, -22, 7), "base:ore_root_2");
    fx.settle();
    let found = fx.ind.conveyor.probe(&fx.world, DRILL).flatten().unwrap();
    assert!(found.ores.contains(&("iron_ore", 2)), "{found:?}");
    assert_eq!(found.root, Some(42));
    assert!(found.layers >= 42, "{found:?}");
}

#[test]
fn the_card_round_trips_and_rejects_garbage() {
    let card = ProbeCard {
        driven: true,
        layers: 64,
        root: 41,
        ores: vec![("iron_ore".into(), 7)],
    };
    let bytes = card.encode();
    assert_eq!(ProbeCard::decode(&bytes), Ok(card));
    assert!(ProbeCard::decode(&bytes[..bytes.len() - 1]).is_err());
}
