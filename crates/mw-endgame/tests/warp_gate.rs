//! 跃迁门纯规则验收：逐段验收、燃料与档位门槛、断供退步、推进步长无关、幂等激活与存读档。
//!
//! 手算：四段吊装各 30 秒、验收各 20 秒，试点火 15 秒，十二扇区各 5 秒，五级充能各 12 秒，
//! 合计 120 + 80 + 15 + 60 + 60 = 335 秒。

use mw_endgame::endgame_cls_reward::{Medal, Medals};
use mw_endgame::warp_gate::{
    Aids, WarpGateBlocked, WarpGateSaved, WarpGateState, WarpSegment, WarpStep, WARP_FUEL_REQUIRED,
    WARP_POWER_TIER,
};

const WHOLE_MS: u64 = 335_000;

/// 四个方位都摆了吊机和冷源车。
const FITTED: Aids = Aids {
    cranes: 0b1111,
    chillers: 0b1111,
    surge: false,
};

fn loaded() -> WarpGateState {
    let mut gate = WarpGateState::new();
    gate.set_aids(FITTED);
    for seg in WarpSegment::ALL {
        assert!(gate.install_segment(seg));
        assert!(!gate.install_segment(seg), "重复安装应幂等返回 false");
    }
    gate.add_fuel(WARP_FUEL_REQUIRED + 3);
    gate
}

/// 从 `now` 走 `ms` 毫秒，每次最多 `cut` 毫秒，返回走完的时刻。
fn run(gate: &mut WarpGateState, now: u64, ms: u64, cut: u64, held: bool, buffered: bool) -> u64 {
    let (mut at, end) = (now, now + ms);
    while at < end && gate.step().is_some() {
        let dt = cut.min(end - at);
        let mut left = dt;
        while left > 0 && gate.next_change_ms(held, buffered).is_some() {
            left = gate.advance(at + dt - left, left, held, buffered);
        }
        at += dt;
    }
    end
}

#[test]
fn a_segment_is_hoisted_then_checked_as_soon_as_it_is_fitted() {
    let mut gate = WarpGateState::new();
    let missing = Some(WarpGateBlocked::MissingSegments(0b1111));
    assert_eq!(gate.blocked(WARP_POWER_TIER, true), missing);
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 0);
    gate.install_segment(WarpSegment::Control);
    let no_crane = Some(WarpGateBlocked::NoCrane(WarpSegment::Control));
    assert_eq!(gate.blocked(WARP_POWER_TIER, true), no_crane);
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 0);
    gate.set_aids(Aids {
        cranes: WarpSegment::Control.bit(),
        ..Aids::default()
    });
    assert_eq!(gate.step(), Some(WarpStep::Hoist(WarpSegment::Control)));
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 500);
    assert_eq!(gate.power_demand(WARP_POWER_TIER - 1), 0);
    let low = WarpGateBlocked::PowerTier {
        need: WARP_POWER_TIER,
        have: WARP_POWER_TIER - 1,
    };
    assert_eq!(gate.blocked(WARP_POWER_TIER - 1, true), Some(low));

    // 吊到一半装上排在前面的结构段，仍先把控制段吊完、验完；吊机这时才挪过去。
    run(&mut gate, 0, 10_000, 1_000, true, false);
    gate.install_segment(WarpSegment::Structure);
    run(&mut gate, 10_000, 20_000, 1_000, true, false);
    assert_eq!(gate.step(), Some(WarpStep::Check(WarpSegment::Control)));
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 600);
    run(&mut gate, 30_000, 20_000, 1_000, true, false);
    assert_eq!(gate.step(), Some(WarpStep::Hoist(WarpSegment::Structure)));
    let no_crane = Some(WarpGateBlocked::NoCrane(WarpSegment::Structure));
    assert_eq!(gate.blocked(WARP_POWER_TIER, true), no_crane);
}

#[test]
fn a_dropped_hoist_sends_the_segment_back_for_rework() {
    let mut gate = WarpGateState::new();
    gate.set_aids(FITTED);
    assert!(gate.install_light_structure());
    run(&mut gate, 0, 10_000, 1_000, true, false);
    // 轻结构段 15 秒吊完，走到一半撤掉吊机 3 秒就走样。
    gate.set_aids(Aids::default());
    run(&mut gate, 10_000, 3_000, 1_000, true, false);
    assert!(!gate.has_segment(WarpSegment::Structure) && !gate.is_light());
    assert_eq!(gate.rework(), [WarpSegment::Structure]);
    gate.take_rework(WarpSegment::Structure);
    assert!(gate.rework().is_empty());
}

#[test]
fn light_structure_and_surge_banks_trade_power_for_time() {
    let top = WarpStep::Charge(4);
    assert_eq!(
        (
            top.power_with(false, false),
            top.duration_with(false, false)
        ),
        (2_000, 12_000)
    );
    assert_eq!(
        (top.power_with(true, false), top.duration_with(true, false)),
        (2_400, 12_000)
    );
    assert_eq!(
        (top.power_with(false, true), top.duration_with(false, true)),
        (4_000, 6_000)
    );
    let lift = WarpStep::Hoist(WarpSegment::Structure);
    assert_eq!(
        lift.duration_with(true, false) * 2,
        lift.duration_with(false, false)
    );
}

#[test]
fn trial_and_charge_wait_for_fuel_and_climb_in_power() {
    let mut gate = WarpGateState::new();
    gate.set_aids(FITTED);
    for seg in WarpSegment::ALL {
        gate.install_segment(seg);
    }
    run(&mut gate, 0, 200_000, 1_000, true, false);
    let short = Some(WarpGateBlocked::Fuel {
        missing: WARP_FUEL_REQUIRED,
    });
    assert_eq!(gate.blocked(WARP_POWER_TIER, true), short);
    gate.add_fuel(WARP_FUEL_REQUIRED);
    assert_eq!(gate.step(), Some(WarpStep::Trial));
    run(&mut gate, 200_000, 15_000, 1_000, true, false);
    for sector in 0..12 {
        assert_eq!(gate.step(), Some(WarpStep::Calibrate(sector)));
        assert_eq!(gate.power_demand(WARP_POWER_TIER), 900);
        run(
            &mut gate,
            215_000 + u64::from(sector) * 5_000,
            5_000,
            1_000,
            true,
            false,
        );
    }
    let mut seen = Vec::new();
    for i in 0..5 {
        seen.push(gate.power_demand(WARP_POWER_TIER));
        run(&mut gate, 275_000 + i * 12_000, 12_000, 1_000, true, false);
    }
    assert_eq!(seen, [800, 1_100, 1_400, 1_700, 2_000]);
    assert_eq!(gate.activated_at_ms(), Some(WHOLE_MS));
}

#[test]
fn the_cut_of_time_does_not_matter_and_activation_happens_once() {
    let at = |cut: u64| {
        let mut g = loaded();
        let mut now = run(&mut g, 0, 50_000, cut, true, false);
        now = run(&mut g, now, 2_000, cut, false, false);
        now = run(&mut g, now, 250_000, cut, true, false);
        now = run(&mut g, now, 8_000, cut, false, false);
        run(&mut g, now, 400_000, cut, true, false);
        g
    };
    let whole = at(1_000);
    assert!(whole.is_activated());
    assert_eq!(whole.fuel(), 3);
    for cut in [70, 333, 400_000] {
        assert_eq!(at(cut), whole, "每次 {cut} 毫秒");
    }

    let mut done = whole;
    assert_eq!(done.advance(900_000, 5_000, true, false), 0);
    assert_eq!(done, whole);
    let mut medals = Medals::new();
    assert_eq!(medals.observe_warp_gate(&done), Some(Medal::WarpGate));
    assert_eq!(medals.observe_warp_gate(&done), None);
    let mut restored = Medals::new();
    restored.load_mask(medals.mask()).unwrap();
    assert_eq!(restored, medals);
    assert!(restored.load_mask(1 << 15).is_err());
}

#[test]
fn an_outage_restarts_a_check_and_drops_charge_stage_by_stage() {
    let mut gate = loaded();
    // 先吊完结构段（30 秒），再验到第 19 秒。
    run(&mut gate, 0, 49_000, 1_000, true, false);
    run(&mut gate, 19_000, 2_000, 1_000, false, false);
    assert_eq!(gate.commission().at_ms, 19_000, "两秒内不退");
    run(&mut gate, 21_000, 1_000, 1_000, false, false);
    assert_eq!((gate.commission().at_ms, gate.commission().checked), (0, 0));

    // 充到第三级中途断电：先丢这一级的进度，再每三秒退一级，退到底为止。
    run(
        &mut gate,
        22_000,
        275_000 - 30_000 + 30_000,
        1_000,
        true,
        false,
    );
    let c = *gate.commission();
    assert_eq!((c.stage, c.at_ms), (2, 6_000));
    let after = |ms: u64, buffered: bool| {
        let mut g = gate;
        run(&mut g, 0, ms, 1_000, false, buffered);
        (g.commission().stage, g.commission().at_ms)
    };
    assert_eq!(after(3_000, false), (2, 0));
    assert_eq!(after(6_000, false), (1, 0));
    assert_eq!(after(60_000, false), (0, 0));
    assert_eq!(after(29_000, true), (2, 6_000), "场缓冲器撑三十秒");
    assert_eq!(gate.fuel(), WARP_FUEL_REQUIRED + 3, "退步不丢燃料");
}

#[test]
fn save_and_load_round_trips_and_rejects_nonsense() {
    let mut gate = loaded();
    run(&mut gate, 0, 250_000, 1_000, true, false);
    let saved = gate.save();
    let mut back = WarpGateState::new();
    back.load(saved).unwrap();
    back.set_aids(FITTED);
    assert_eq!(back, gate);
    let mut bad = saved;
    bad.segments_mask = 0b1_0000;
    assert!(back.load(bad).is_err());
    // 没装的分段不会验收过，没试点火也不会有充能。
    let bad = WarpGateSaved {
        segments_mask: 0b0001,
        ..saved
    };
    assert!(back.load(bad).is_err());
    let mut bad = saved;
    bad.commission.trial = false;
    bad.commission.stage = 1;
    assert!(back.load(bad).is_err());
    assert_eq!(back, gate, "拒绝时原样不动");
}
