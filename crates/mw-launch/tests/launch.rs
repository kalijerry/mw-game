//! 发射只结算一次、读档接着飞、拆台不丢货、分步不影响结果。

use mw_launch::{Launches, Model, Phase, Pos, CAN_MS, CLIMB_MS, COUNT_MS, LAND_MS, TANK, TICK_MS};

const PAD: Pos = [0, 64, 0];
const OTHER: Pos = [500, 64, 0];
/// 一次性火箭、可回收火箭、回来的助推级、星际微粒。
const ONCE: u32 = 10;
const AGAIN: u32 = 11;
const USED: u32 = 12;
const DUST: u32 = 13;
const ROAD: u64 = 100;

fn models() -> Vec<Model> {
    let one = |rocket, booster| Model {
        cargo: None,
        rocket,
        cans: 8,
        mission_ms: 120_000,
        batches: 1,
        batch_gap_ms: 0,
        gains: vec![(DUST, 6)],
        booster,
    };
    vec![one(ONCE, None), one(AGAIN, Some(USED))]
}

/// 一座齐全、加满推进剂的台。
fn site() -> Launches {
    let mut l = Launches::new(models());
    l.add_pad(PAD);
    l.set_site(PAD, Some(ROAD), true);
    assert_eq!(l.refill(PAD, 1000), TANK);
    l
}

/// 从坞里出发到点火要多久：开过去、加 8 罐、转入倒计时的一刻、倒计时。
fn to_ignition() -> u64 {
    ROAD * TICK_MS + 8 * CAN_MS + COUNT_MS + TICK_MS
}

fn bay(l: &Launches, item: u32) -> u64 {
    let view = l.view(PAD).unwrap();
    view.bay.get(&item).copied().unwrap_or(0)
}

#[test]
fn a_rocket_rolls_out_fuels_counts_down_and_pays_once() {
    let mut l = site();
    assert!(!l.roll_out(PAD, DUST), "不是火箭");
    assert!(l.roll_out(PAD, ONCE) && !l.roll_out(PAD, ONCE));
    l.advance(to_ignition() - TICK_MS);
    assert!(l.view(PAD).unwrap().flights.is_empty());
    l.advance(TICK_MS);
    let up = l.view(PAD).unwrap();
    assert!(matches!(up.phase, Phase::Climb { .. }));
    assert_eq!((up.flights.len(), up.tank), (1, TANK - 8));
    l.advance(120_000 - TICK_MS);
    assert_eq!(bay(&l, DUST), 0);
    l.advance(TICK_MS);
    assert_eq!(bay(&l, DUST), 6);
    l.advance(1_000_000);
    assert_eq!(bay(&l, DUST), 6, "只交一次");
    assert_eq!((l.collect(PAD, DUST, 4), l.collect(PAD, DUST, 4)), (4, 2));
}

#[test]
fn a_two_batch_mission_lands_twice_and_keeps_the_later_batch_across_a_save() {
    let mut m = models();
    (m[0].batches, m[0].batch_gap_ms) = (2, 30_000);
    let mut l = Launches::new(m.clone());
    l.add_pad(PAD);
    l.set_site(PAD, Some(ROAD), true);
    l.refill(PAD, TANK);
    assert!(l.roll_out(PAD, ONCE));
    l.advance(to_ignition() + 120_000);
    assert_eq!(bay(&l, DUST), 6);
    let mut l = Launches::load(m, &l.save()).unwrap();
    l.advance(30_000 - TICK_MS);
    assert_eq!(bay(&l, DUST), 6);
    l.advance(TICK_MS);
    assert_eq!(bay(&l, DUST), 12);
    assert!(l.view(PAD).unwrap().flights.is_empty());
}

#[test]
fn the_booster_lands_back_and_keeps_the_pad_busy_until_it_does() {
    let mut l = site();
    l.roll_out(PAD, AGAIN);
    l.advance(to_ignition() + CLIMB_MS + LAND_MS - TICK_MS);
    let v = l.view(PAD).unwrap();
    assert_eq!((v.phase, bay(&l, USED)), (Phase::Empty, 0));
    assert!(!l.wants_rocket(PAD), "助推级还没落地");
    l.advance(TICK_MS);
    assert_eq!(bay(&l, USED), 1);
    assert!(!l.roll_out(PAD, AGAIN), "回收区没清空不出下一枚");
    l.collect(PAD, USED, 1);
    assert!(l.roll_out(PAD, AGAIN));
}

#[test]
fn loading_at_any_moment_never_repeats_or_loses_a_launch() {
    let total = to_ignition() + 130_000;
    for cut in (0..total).step_by(3_950) {
        let mut l = site();
        l.roll_out(PAD, AGAIN);
        l.advance(cut);
        let mut back = Launches::load(models(), &l.save()).unwrap();
        assert_eq!(back, l);
        back.advance(total - cut);
        assert_eq!((bay(&back, DUST), bay(&back, USED)), (6, 1), "{cut}");
        assert_eq!(back.view(PAD).unwrap().tank, TANK - 8);
    }
}

#[test]
fn step_size_does_not_matter() {
    let run = |step: u64| {
        let mut l = site();
        l.roll_out(PAD, AGAIN);
        for _ in 0..90_090 / step {
            l.advance(step);
        }
        l
    };
    assert_eq!(run(7), run(90_090));
    assert_eq!(run(1_001), run(90_090));
}

#[test]
fn missing_parts_hold_the_rocket_and_the_countdown_starts_over() {
    let mut l = site();
    l.set_site(PAD, Some(ROAD), false);
    assert!(!l.roll_out(PAD, ONCE), "塔架、控制台或电没齐");
    l.set_site(PAD, None, true);
    assert!(!l.roll_out(PAD, ONCE), "没有转运坞");
    l.set_site(PAD, Some(ROAD), true);
    l.roll_out(PAD, ONCE);
    l.advance(to_ignition() - 1_000);
    l.set_site(PAD, Some(ROAD), false);
    l.advance(60_000);
    l.set_site(PAD, Some(ROAD), true);
    l.advance(COUNT_MS - TICK_MS);
    assert!(matches!(
        l.view(PAD).unwrap().phase,
        Phase::Count { left: 1, .. }
    ));
}

#[test]
fn a_held_rocket_waits_for_the_button_each_time() {
    let mut l = site();
    l.set_hold(PAD, true);
    l.roll_out(PAD, ONCE);
    assert!(!l.go(PAD), "还没加满");
    l.advance(600_000);
    assert!(l.view(PAD).unwrap().flights.is_empty());
    assert!(l.go(PAD));
    l.advance(COUNT_MS);
    assert_eq!(l.view(PAD).unwrap().flights.len(), 1);
    l.advance(200_000);
    l.collect(PAD, DUST, 6);
    assert!(l.roll_out(PAD, ONCE));
    l.advance(200_000);
    assert!(l.view(PAD).unwrap().flights.is_empty(), "下一枚要再按");
}

#[test]
fn scrapping_a_pad_returns_what_is_on_the_ground_and_the_sky_lands_elsewhere() {
    for (after, ground) in [(1_000, 1), (to_ignition() - 1_000, 1), (to_ignition(), 0)] {
        let mut l = site();
        l.roll_out(PAD, ONCE);
        l.advance(after);
        let got = l.remove_pad(PAD);
        assert_eq!(got.goods.get(&ONCE).copied().unwrap_or(0), ground);
        assert_eq!(got.cans, TANK - 8 * (1 - ground));
        l.advance(500_000);
        l.add_pad(OTHER);
        l.advance(TICK_MS);
        let bay = l.view(OTHER).unwrap().bay;
        assert_eq!(bay.get(&DUST).copied().unwrap_or(0), 6 * (1 - ground));
    }
}

#[test]
fn damaged_saves_are_refused() {
    let mut l = site();
    l.roll_out(PAD, AGAIN);
    l.advance(to_ignition());
    let bytes = l.save();
    for cut in 0..bytes.len() {
        assert!(Launches::load(models(), &bytes[..cut]).is_err());
    }
    assert!(Launches::load(models()[..1].to_vec(), &bytes).is_err());
}

#[test]
fn version_one_starts_with_an_empty_orbit() {
    // 版本、零头、台数、飞行数，旧版没有舱段和批数。
    let mut bytes = [0; 25];
    bytes[0] = 1;
    assert_eq!(
        Launches::load(models(), &bytes).unwrap(),
        Launches::new(models())
    );
}

#[test]
fn orbit_waits_through_reload_and_each_supply_batch_is_spent_once() {
    use mw_launch::Cargo::*;
    let kinds = [Hub, Grid, Air, Lab, Batteries, Water, Process];
    let fleet: Vec<_> = kinds
        .iter()
        .enumerate()
        .map(|(index, &cargo)| Model {
            rocket: 100 + index as u32,
            cargo: Some(cargo),
            gains: if cargo == Process {
                vec![(DUST, 4)]
            } else {
                vec![]
            },
            ..models().remove(0)
        })
        .collect();
    let mut l = Launches::new(fleet.clone());
    l.add_pad(PAD);
    l.set_site(PAD, Some(ROAD), true);
    l.refill(PAD, TANK);
    let send = |l: &mut Launches, kind| {
        assert!(l.roll_out(PAD, kind));
        l.advance(160_000);
    };
    // 两趟核心不能顶替实验舱，三批货排队；只有两批氧。
    for kind in [100, 100, 101, 102, 104, 105, 106, 106, 106] {
        send(&mut l, kind);
    }
    assert_eq!(bay(&l, DUST), 0);
    assert_eq!(l.view(PAD).unwrap().flights.len(), 3);
    let mut back = Launches::load(fleet.clone(), &l.save()).unwrap();
    send(&mut l, 103);
    assert!(back.roll_out(PAD, 103));
    for _ in 0..1000 {
        back.advance(160);
    }
    assert_eq!(l, back);
    assert_eq!(l.collect(PAD, DUST, 99), 8);
    assert_eq!(l.view(PAD).unwrap().orbit.power, 1);
    let mut l = Launches::load(fleet, &l.save()).unwrap();
    send(&mut l, 105);
    assert_eq!(l.collect(PAD, DUST, 99), 4);
    send(&mut l, 106);
    assert_eq!(bay(&l, DUST), 0);
    send(&mut l, 104);
    assert_eq!(l.collect(PAD, DUST, 99), 4);
    assert_eq!(l.view(PAD).unwrap().orbit.oxygen, 0);
    assert!(l.view(PAD).unwrap().flights.is_empty());
}
