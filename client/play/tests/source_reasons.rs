//! 发电设备停着时，准星信息写明原因：风机头顶被挡和水轮旁边没有水各不相同。

#![cfg(feature = "factory")]

mod factory_bare;

use factory_bare::Site;
use mw_world::{coord, BlockPos};

#[test]
fn a_stopped_power_source_says_why() {
    let mut s = Site::open(303);
    let at = BlockPos::new(5, 1, 8);
    let lid = at.offset([0, 5, 0]);
    s.set(lid, "base:stone");
    s.set(at, "base:wind_hub");
    s.beats(40);
    let covered = s.status(at);
    assert!(covered.contains("头顶"), "{covered}");
    s.clear(at);
    s.set(at, "base:waterwheel_t0");
    s.beats(40);
    let dry = s.status(at);
    assert!(dry.contains("流动的水"), "{dry}");
}

#[test]
fn a_machine_whose_fan_turns_another_one_says_so() {
    let mut s = Site::open(303);
    let hub = BlockPos::new(5, 1, 8);
    let sides = [hub.offset([1, 0, 0]), hub.offset([-1, 0, 0])];
    s.set(hub, "base:wind_hub");
    for at in sides {
        s.set(at, "base:crusher");
    }
    s.beats(40);
    let lump = s.state.industry.items().id("iron_ore").unwrap().0;
    for at in sides {
        s.state
            .industry
            .with_machine(at, |unit| unit.input.insert(lump, 32))
            .unwrap();
    }
    s.beats(40);
    let told = sides.map(|at| s.status(at));
    let starved = told.iter().filter(|t| t.contains("一架带一台")).count();
    assert_eq!(starved, 1, "{told:?}");
}

/// 风机和水轮按朝向摆出来是四种状态，哪一种都要带得动挨着的机器。
#[test]
fn a_fan_placed_facing_any_way_drives_its_neighbour() {
    let mut s = Site::open(303);
    let fans = ["", ":east", ":south", ":west"].map(|way| format!("base:wind_hub{way}"));
    let spots = [-6, -2, 2, 6].map(|z| BlockPos::new(5, 1, 8 + coord(z)));
    for (at, fan) in spots.into_iter().zip(&fans) {
        s.set(at, "base:crusher:west");
        s.set(at.offset([1, 0, 0]), fan);
    }
    s.beats(40);
    let lump = s.state.industry.items().id("iron_ore").unwrap().0;
    for at in spots {
        s.state
            .industry
            .with_machine(at, |unit| unit.input.insert(lump, 32))
            .unwrap();
    }
    s.beats(40);
    for (at, fan) in spots.into_iter().zip(&fans) {
        let told = s.status(at);
        assert!(told.contains("运行中"), "{fan}: {told}");
    }
}
