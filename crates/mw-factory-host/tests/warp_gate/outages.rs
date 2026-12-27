//! 电网带不动、充能中途断电时门怎么停、怎么退、来电后怎么接着走。

use super::{Rig, CABLE, O};
use mw_machine::Machine;
use mw_mod_endgame_site::{Side, WarpGateBlocked, WARP_FUEL_REQUIRED};

/// 装满的门，接一路五档电源。
fn powered(output: u64) -> Rig {
    let mut r = Rig::open(None);
    r.put(O, "warp_gate_core");
    r.put(CABLE, "cable_t5");
    r.source(5, output);
    r.ring();
    r.flush(false);
    r.load_sectors();
    r.load_input("star_core_fuel", WARP_FUEL_REQUIRED as u32);
    r
}

fn counts(r: &mut Rig) -> [u32; 4] {
    let m = r.state.take_warp_gate_milestones();
    [m.hoisted, m.checked, m.trials, m.ignitions]
}

#[test]
fn a_weak_grid_runs_what_it_can_and_leaves_the_rest_waiting() {
    // 供能段单独试要 1,500，只供得出 1,000 时别的工位照走，供能段吊好了停着等。
    let mut r = powered(1_000);
    r.run(600_000);
    let stuck = r.state.warp_gates.reading(O).unwrap();
    assert_eq!(stuck.blocked, Some(WarpGateBlocked::Unpowered));
    let waiting = stuck.ring.berths[Side::North as usize].unwrap();
    assert!(waiting.testing && waiting.pos == 1, "{stuck:?}");
    assert!(stuck.ring.is_passed(0));
    r.source(5, 4_000);
    r.run(600_000);
    assert!(r.state.factory_victory().is_some());
    assert_eq!(counts(&mut r), [12, 12, 1, 1]);
    assert_eq!(counts(&mut r), [0; 4], "取过就没有");
}

#[test]
fn an_outage_drops_the_charge_and_a_field_buffer_holds_it() {
    for (buffered, stage) in [(false, 0), (true, 3)] {
        let mut r = powered(4_000);
        if buffered {
            r.put(O.offset([0, -1, 0]), "field_buffer");
            r.flush(false);
        }
        // 约 290 秒合环、15 秒试点火，再充三级多一点。
        r.run(305_000 + 36_000 + 4_000);
        assert_eq!(r.state.warp_gates.reading(O).unwrap().commission.stage, 3);
        r.source(5, 0);
        r.run(20_000);
        let after = r.state.warp_gates.reading(O).unwrap();
        assert_eq!(after.commission.stage, stage, "{after:?}");
        assert_eq!((after.fuel, after.ring.passed), (10, 0xFFF));
        r.source(5, 4_000);
        r.run(80_000);
        assert!(r.state.factory_victory().is_some(), "来电后接着走完");
    }
}

#[test]
fn a_lit_gate_runs_voyage_contracts_and_brings_back_ore() {
    let mut r = powered(4_000);
    r.run(400_000);
    assert!(r.state.factory_victory().is_some());
    r.load_input("plate_steel", 64);
    r.load_input("profile_aluminum", 32);
    r.load_input("star_core_fuel", 1);
    r.run(70_000);
    let v = r.state.warp_gates.reading(O).unwrap().voyage;
    assert_eq!((v.done, v.level, v.running), (1, 1, false), "{v:?}");
    // 这张精简物品表里没有铂矿，回货记在门上等着；微粒进了输出口。
    let particle = r.state.industry.items().id("stellar_particle").unwrap().0;
    let got = r
        .state
        .industry
        .with_machine(O, |m: &mut Machine| m.output.count(particle));
    assert_eq!((got, v.particles, v.ore), (Some(3), 0, 16));
}
