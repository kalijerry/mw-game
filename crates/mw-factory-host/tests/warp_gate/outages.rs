//! 电网带不动、充能中途断电时门怎么停、怎么退、来电后怎么接着走。

use super::{Rig, CABLE, O};
use mw_mod_endgame_site::{WarpGateBlocked, WarpSegment, WarpStep, WARP_FUEL_REQUIRED};

/// 装满的门，接一路五档电源。
fn powered(output: u64) -> Rig {
    let mut r = Rig::open(None);
    r.put(O, "warp_gate_core");
    r.put(CABLE, "cable_t5");
    r.source(5, output);
    r.flush(false);
    for seg in WarpSegment::ALL {
        r.load_input(seg.item_key(), 1);
    }
    r.load_input("star_core_fuel", WARP_FUEL_REQUIRED as u32);
    r
}

#[test]
fn a_grid_that_cannot_carry_the_load_stops_at_the_power_segment() {
    // 能源段验收要 1,500，只供得出 1,000 时停在这一步，不退也不坏。
    let mut r = powered(1_000);
    r.run(120_000);
    let stuck = r.state.warp_gates.reading(O).unwrap();
    assert_eq!(stuck.step, Some(WarpStep::Check(WarpSegment::Power)));
    assert_eq!(stuck.blocked, Some(WarpGateBlocked::Unpowered));
    assert_eq!(stuck.commission.checked, WarpSegment::Structure.bit());
    r.source(5, 2_000);
    assert_eq!(r.state.take_warp_gate_milestones(), (1, 0));
    r.run(140_000);
    assert!(r.state.factory_victory().is_some());
    assert_eq!(r.state.take_warp_gate_milestones(), (3, 1));
    assert_eq!(r.state.take_warp_gate_milestones(), (0, 0), "取过就没有");
}

#[test]
fn an_outage_drops_the_charge_and_a_field_buffer_holds_it() {
    for (buffered, stage) in [(false, 0), (true, 3)] {
        let mut r = powered(2_000);
        if buffered {
            r.put(O.offset([0, -1, 0]), "field_buffer");
            r.flush(false);
        }
        // 95 秒走到试点火结束，再充三级多一点。
        r.run(95_000 + 36_000 + 5_000);
        assert_eq!(r.state.warp_gates.reading(O).unwrap().commission.stage, 3);
        r.source(5, 0);
        r.run(20_000);
        let after = r.state.warp_gates.reading(O).unwrap();
        assert_eq!(after.commission.stage, stage, "{after:?}");
        assert_eq!((after.fuel, after.segments_mask), (10, 0b1111));
        r.source(5, 2_000);
        r.run(80_000);
        assert!(r.state.factory_victory().is_some(), "来电后接着走完");
    }
}
