//! 跃迁门纯规则验收：扇区上环的条件、单独试、并行工位、返工范围、合环点火、步长无关和存读档。
//!
//! 手算：一段吊装 30 秒、单独试 20 秒，一次开一个共 12 × 50 = 600 秒，一次开三个共
//! 按固定顺序 5 × 50 = 250 秒；试点火 15 秒，五级充能各 12 秒，合环后 75 秒。

use mw_endgame::endgame_cls_reward::{Medal, Medals};
use mw_endgame::warp_gate::ring::MAX_OPEN;
use mw_endgame::warp_gate::sector::{side_of, Grade, Sector, SectorKind, SECTOR_COUNT};
use mw_endgame::warp_gate::{
    Aids, Refusal, Side, WarpGateBlocked, WarpGateState, WarpStep, WARP_FUEL_REQUIRED,
    WARP_POWER_TIER,
};

const AFTER_RING_MS: u64 = 75_000;

/// 四个方位都摆了吊机和冷源车。
const FITTED: Aids = Aids {
    cranes: 0b1111,
    chillers: 0b1111,
    surge: false,
    rail: false,
};

fn sector(kind: SectorKind, grade: Grade) -> Sector {
    Sector::loose(kind, grade)
}

fn high(kind: SectorKind) -> Sector {
    sector(kind, Grade::High)
}

fn fitted() -> WarpGateState {
    let mut gate = WarpGateState::new();
    gate.set_aids(FITTED);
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

/// 每次能开几个开几个（最多 `at_once` 个），直到合环，返回用时。
fn close_ring(gate: &mut WarpGateState, at_once: usize, cut: u64) -> u64 {
    let mut now = 0;
    while !gate.ring().closed() {
        for kind in SectorKind::ALL {
            if gate.ring().open() < at_once {
                let _ = gate.place(high(kind));
            }
        }
        let change = gate.next_change_ms(true, false).expect("卡住了");
        now = run(gate, now, change, cut, true, false);
    }
    now
}

#[test]
fn power_and_control_sectors_wait_for_their_bearing_sector() {
    let mut gate = fitted();
    assert_eq!(
        gate.blocked(WARP_POWER_TIER, true),
        Some(WarpGateBlocked::OpenRing(0))
    );
    assert_eq!(
        gate.place(high(SectorKind::Power)),
        Err(Refusal::Unsupported)
    );
    assert_eq!(gate.place(high(SectorKind::Bearing)), Ok(0));
    // 承力段还在吊，架不了别的；同一方位的工位也占着。
    assert_eq!(
        gate.place(high(SectorKind::Power)),
        Err(Refusal::Unsupported)
    );
    run(&mut gate, 0, 50_000, 1_000, true, false);
    assert!(gate.ring().is_passed(0));
    assert_eq!(gate.place(high(SectorKind::Power)), Ok(1));
    assert_eq!(
        gate.place(high(SectorKind::Control)),
        Err(Refusal::Unsupported)
    );
}

#[test]
fn neighbouring_grades_may_differ_by_one_step_only() {
    let mut gate = fitted();
    gate.place(high(SectorKind::Bearing)).unwrap();
    run(&mut gate, 0, 50_000, 1_000, true, false);
    let low = sector(SectorKind::Power, Grade::Low);
    assert_eq!(gate.place(low), Err(Refusal::Grade), "乙挨不上甲");
    assert_eq!(gate.place(sector(SectorKind::Power, Grade::Mid)), Ok(1));
    run(&mut gate, 50_000, 50_000, 1_000, true, false);
    // 混档旁边可以放乙。
    let low = sector(SectorKind::Control, Grade::Low);
    assert_eq!(gate.place(low), Ok(2));
}

#[test]
fn a_crane_hoists_and_a_chiller_tests_only_its_own_side() {
    let mut gate = WarpGateState::new();
    gate.place(high(SectorKind::Bearing)).unwrap();
    let no_crane = Some(WarpGateBlocked::NoCrane(Side::North));
    assert_eq!(gate.blocked(WARP_POWER_TIER, true), no_crane);
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 0);
    gate.set_aids(Aids {
        cranes: Side::North.bit(),
        ..Aids::default()
    });
    assert_eq!(gate.step(), Some(WarpStep::Hoist(0)));
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 500);
    assert_eq!(gate.power_demand(WARP_POWER_TIER - 1), 0);
    run(&mut gate, 0, 30_000, 1_000, true, false);
    let no_chiller = Some(WarpGateBlocked::NoChiller(Side::North));
    assert_eq!(gate.blocked(WARP_POWER_TIER, true), no_chiller);
    // 等冷源车不退步：吊好的件还在。
    run(&mut gate, 30_000, 600_000, 1_000, false, false);
    assert_eq!(gate.step(), Some(WarpStep::Check(0)));
}

#[test]
fn a_new_sector_goes_to_the_side_that_has_a_crane() {
    let mut gate = fitted();
    gate.set_aids(Aids {
        cranes: Side::South.bit(),
        ..FITTED
    });
    assert_eq!(gate.place(high(SectorKind::Bearing)), Ok(6));
    assert_eq!(side_of(6), Side::South);
}

#[test]
fn three_open_sectors_are_the_limit_and_finish_much_sooner() {
    let mut gate = fitted();
    for _ in 0..MAX_OPEN {
        gate.place(high(SectorKind::Bearing)).unwrap();
    }
    assert_eq!(gate.place(high(SectorKind::Bearing)), Err(Refusal::Busy));
    assert_eq!(gate.power_demand(WARP_POWER_TIER), 1_500, "三台吊机各 500");

    let one = close_ring(&mut fitted(), 1, 1_000);
    let three = close_ring(&mut fitted(), 3, 1_000);
    // 照固定顺序放要五轮：最后一个方位还欠着两段，只能一段接一段。
    assert_eq!((one, three), (600_000, 250_000));
}

#[test]
fn an_outage_spoils_only_the_sector_being_hoisted() {
    let mut gate = fitted();
    gate.set_aids(Aids {
        cranes: Side::North.bit() | Side::East.bit(),
        ..FITTED
    });
    gate.place(high(SectorKind::Bearing)).unwrap();
    run(&mut gate, 0, 50_000, 1_000, true, false);
    gate.place(high(SectorKind::Power)).unwrap();
    gate.place(high(SectorKind::Bearing)).unwrap();
    run(&mut gate, 50_000, 10_000, 1_000, true, false);
    // 撤掉东面的吊机：只有东面那件走样，北面照吊，试过的不动。
    gate.set_aids(Aids {
        cranes: Side::North.bit(),
        ..FITTED
    });
    run(&mut gate, 60_000, 3_000, 1_000, true, false);
    assert_eq!(gate.rework(SectorKind::Bearing), 1);
    assert_eq!(gate.rework(SectorKind::Power), 0);
    assert!(gate.ring().is_passed(0) && gate.ring().open() == 1);
    gate.take_rework(SectorKind::Bearing);
    assert_eq!(gate.rework(SectorKind::Bearing), 0);
}

#[test]
fn trial_and_charge_wait_for_a_closed_ring_and_fuel() {
    let mut gate = WarpGateState::new();
    gate.set_aids(FITTED);
    close_ring(&mut gate, 3, 1_000);
    let short = Some(WarpGateBlocked::Fuel {
        missing: WARP_FUEL_REQUIRED,
    });
    assert_eq!(gate.blocked(WARP_POWER_TIER, true), short);
    gate.add_fuel(WARP_FUEL_REQUIRED);
    assert_eq!(gate.step(), Some(WarpStep::Trial));
    run(&mut gate, 0, 15_000, 1_000, true, false);
    let mut seen = Vec::new();
    for i in 0..5 {
        seen.push(gate.power_demand(WARP_POWER_TIER));
        run(&mut gate, 15_000 + i * 12_000, 12_000, 1_000, true, false);
    }
    assert_eq!(seen, [800, 1_100, 1_400, 1_700, 2_000]);
    assert_eq!(gate.activated_at_ms(), Some(AFTER_RING_MS));
    let top = WarpStep::Charge(4);
    assert_eq!(
        (top.power_with(true), top.duration_with(true)),
        (4_000, 6_000)
    );
}

#[test]
fn the_cut_of_time_does_not_matter_and_activation_happens_once() {
    let at = |cut: u64| {
        let mut g = fitted();
        close_ring(&mut g, 3, cut);
        let mut now = run(&mut g, 200_000, 20_000, cut, true, false);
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
    assert_eq!(done.place(high(SectorKind::Bearing)), Err(Refusal::Full));
    let mut medals = Medals::new();
    assert_eq!(medals.observe_warp_gate(&done), Some(Medal::WarpGate));
    assert_eq!(medals.observe_warp_gate(&done), None);
}

#[test]
fn save_and_load_round_trips_and_rejects_nonsense() {
    let mut gate = fitted();
    for _ in 0..3 {
        gate.place(high(SectorKind::Bearing)).unwrap();
    }
    run(&mut gate, 0, 41_000, 1_000, true, false);
    let saved = gate.save();
    let mut back = WarpGateState::new();
    back.load(saved).unwrap();
    back.set_aids(FITTED);
    assert_eq!(back, gate);
    // 有件却既没试过也不在工位上。
    let mut bad = saved;
    bad.ring.grades[usize::from(SECTOR_COUNT) - 1] = Some(Grade::High);
    assert!(back.load(bad).is_err());
    // 环没合上不会有试点火。
    let mut bad = saved;
    bad.commission.trial = true;
    assert!(back.load(bad).is_err());
    assert_eq!(back, gate, "拒绝时原样不动");
}

/// 整段预装件吊上去就算过：没有冷源车也能合上这一位。
#[test]
fn a_prebuilt_sector_needs_no_site_test() {
    let mut gate = WarpGateState::new();
    gate.set_aids(Aids {
        chillers: 0,
        ..FITTED
    });
    let pos = gate.place(Sector::prebuilt(SectorKind::Bearing)).unwrap();
    run(&mut gate, 0, 30_000, 7_000, true, false);
    assert!(gate.ring().is_passed(pos));
    assert_eq!(gate.ring().open(), 0);
}
