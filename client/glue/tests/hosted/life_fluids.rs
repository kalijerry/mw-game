//! 流体：水源往下流、铺开，水源移走后退去；挖开的坑进水。
use super::world;
use mw_net_glue::Stepper;
use mw_world::{BlockPos, BlockRegistry};

fn is_water(b: &mut Stepper, p: BlockPos) -> bool {
    b.sync(p).unwrap();
    let block = b.game.block(p);
    block.is_some_and(|id| b.game.registry().fluid(id).is_some())
}

#[test]
fn a_water_source_flows_down_and_spreads_then_drains_when_removed() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([2, 2, 0], "base:water").unwrap();
    b.beats(80).unwrap();
    let below_source = b.at(2, 1, 0);
    let above_ground = b.at(2, 0, 0);
    assert!(is_water(b, below_source), "水往下流");
    assert!(is_water(b, above_ground), "流到地面");
    let (east, west) = (b.at(3, 0, 0), b.at(1, 0, 0));
    assert!(is_water(b, east) || is_water(b, west), "落地后向四周铺开");
    b.set([2, 2, 0], "base:air").unwrap();
    b.beats(128).unwrap();
    assert!(!is_water(b, below_source), "水源移走后流动部分退去");
    assert!(!is_water(b, above_ground), "地面上的水也退去");
}

#[test]
fn digging_next_to_the_sea_lets_water_in() {
    let mut w = world(7);
    let b = &mut w.bench;
    // 地面上挖出一个坑，旁边放一个水源，水会流进坑里。
    b.set([2, -1, 0], "base:air").unwrap();
    b.set([3, 0, 0], "base:water").unwrap();
    b.beats(80).unwrap();
    let pit = b.at(2, -1, 0);
    assert!(is_water(b, pit), "水流进挖开的坑");
}
