//! 跨模块接线集成：内燃罐车、设备与变电所登记、远坐标、存档坏数据拒收及分步确定性。

mod kit;

use kit::*;
use mw_coord::Coord;
use mw_railway::{
    capacity, Cargo, Equipment, Loco, Pos, Railway, Stall, Wagon, MAX_LINE, MAX_NEED, MAX_SLOT,
    TICK_MS,
};

const TANK: u32 = 21;
const OIL: u32 = 3;
const FAR_X: Coord = 10_000_000_000_000;
const FAR_Y: Coord = 5_000_000_000;
const FAR_Z: Coord = -20_000_000_000_000;

fn far_line(length: Coord) -> (Railway, Pos, Pos) {
    let mut r = Railway::new(RULES);
    for dx in 0..=length {
        r.set_rail([FAR_X + dx, FAR_Y, FAR_Z], BEDDED);
    }
    let a = [FAR_X, FAR_Y, FAR_Z - 1];
    let b = [FAR_X + length, FAR_Y, FAR_Z - 1];
    r.add_station(a);
    r.add_station(b);
    assert!(r.set_line(a, 1));
    assert!(r.set_line(b, 1));
    r.add_equipment([FAR_X + 1, FAR_Y, FAR_Z - 2], Equipment::Chute);
    r.add_equipment([FAR_X + length - 1, FAR_Y, FAR_Z - 2], Equipment::Tippler);
    (r, a, b)
}

#[test]
fn diesel_tank_requires_fuel_and_arm_then_delivers_fluid() {
    let mut r = Railway::new(RULES);
    lay(&mut r, 0..=160, 0);
    let a: Pos = [0, 0, -1];
    let b: Pos = [160, 0, -1];
    r.add_station(a);
    r.add_station(b);
    assert!(r.set_line(a, 1));
    assert!(r.set_line(b, 1));

    let mut yard = Yard::default();
    yard.give(a, DIESEL_LOCO, 1);
    yard.give(a, TANK, 2);
    yard.pour(a, OIL, 20_000);

    // 缺鹤管先停在 NoLoader(Wagon::Tank)。
    run(&mut r, &mut yard, 5);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoLoader(Wagon::Tank)));
    assert_eq!(r.view(a).unwrap().train.unwrap().0, Loco::Diesel);

    // 确认装卸设备匹配关系，装上鹤管后缺柴油停在 NoFuel。
    assert!(Equipment::Arm.serves(Wagon::Tank, true));
    assert!(Equipment::Arm.serves(Wagon::Tank, false));
    assert!(!Equipment::Chute.serves(Wagon::Tank, true));
    assert_eq!(capacity(Loco::Diesel.pull(), 0), Loco::Diesel.pull() * 1000);

    r.add_equipment([1, 0, -2], Equipment::Arm);
    r.add_equipment([159, 0, -2], Equipment::Arm);
    run(&mut r, &mut yard, 25);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoFuel));

    // 补柴油后顺利交付流体。
    yard.pour(a, DIESEL, 50_000);
    run(&mut r, &mut yard, 120);
    assert_eq!(
        yard.output.get(&(b, Cargo::Fluid(OIL))).copied(),
        Some(20_000)
    );
    assert!(r.take_delivered().trips[1] > 0);
}

#[test]
fn station_bounds_and_fixture_registration_wire_cleanly() {
    let mut r = Railway::new(RULES);
    lay(&mut r, 0..=40, 0);
    let a = station(&mut r, 0, 0, 1);
    let b = station(&mut r, 40, 0, 1);
    let sub: Pos = [20, 0, 3];
    r.add_substation(sub);
    r.set_powered(sub, true);

    assert_eq!(r.stations().count(), 2);
    assert_eq!(r.substations().collect::<Vec<_>>(), vec![sub]);
    assert_eq!(r.fixtures().count(), 5);
    assert!(!r.set_line(a, MAX_LINE + 1));
    assert!(!r.set_slot(a, MAX_SLOT + 1));
    assert!(!r.set_need(a, MAX_NEED + 1));
    assert!(!r.set_line([99, 0, 99], 1));
    assert!(r.view([99, 0, 99]).is_none());

    assert!(r.set_slot(a, 60));
    assert!(r.set_wait_full(a, true));
    assert!(r.set_priority(b, true));
    assert!(r.set_need(b, MAX_NEED));
    assert!(r.set_takes(b, 1));
    let view = r.view(a).unwrap();
    assert_eq!(
        (view.line, view.slot, view.full, view.stops),
        (1, 60, true, 2)
    );
    assert_eq!(view.partner, Some(b));
    assert_eq!(view.equipment[0], 1);
    assert_eq!(view.equipment[1], 1);

    // 移除设备与变电所后立刻反映在查询视图和迭代器中。
    r.remove_fixture([1, 0, -2]);
    r.remove_fixture(sub);
    assert_eq!(r.view(a).unwrap().equipment[0], 0);
    assert_eq!(r.substations().count(), 0);
    assert_eq!(r.fixtures().count(), 3);
}

#[test]
fn far_coord_round_trip_marks_and_save_reload() {
    let (mut r, a, b) = far_line(180);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 2);
    yard.fuel(a);
    yard.give(a, ORE, 1024);

    run(&mut r, &mut yard, 18);
    let near = r.marks(a, 300);
    assert_eq!(near.len(), 1);
    let mark = &near[0];
    let clamped = mark.clone().after(60_000);
    assert_eq!(clamped.head, clamped.stop);
    assert!(r.marks([0, 0, 0], 500).is_empty());

    let bytes = r.save();
    let mut loaded = Railway::load(RULES, &bytes).expect("远坐标存档应可完整读回");
    assert_eq!(loaded.stations().collect::<Vec<_>>(), vec![a, b]);
    let mut yard_copy = yard.clone();
    run(&mut r, &mut yard, 120);
    run(&mut loaded, &mut yard_copy, 120);
    assert_eq!(r.save(), loaded.save());
    assert_eq!(yard, yard_copy);
    assert_eq!(yard.got(b, ORE), 1024);
}

#[test]
fn load_rejects_truncated_trailing_and_corrupted_saves() {
    let (mut r, a, _) = far_line(60);
    r.add_substation([FAR_X + 30, FAR_Y, FAR_Z + 3]);
    r.set_powered([FAR_X + 30, FAR_Y, FAR_Z + 3], true);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 1);
    yard.fuel(a);
    yard.give(a, ORE, 128);
    run(&mut r, &mut yard, 12);

    let good = r.save();
    assert!(Railway::load(RULES, &good).is_ok());
    assert!(Railway::load(RULES, &[]).is_err());
    assert!(Railway::load(RULES, &good[..good.len() - 1]).is_err());
    assert!(Railway::load(RULES, &good[..good.len() / 2]).is_err());

    let mut bad_ver = good.clone();
    bad_ver[0] ^= 0xFF;
    assert!(Railway::load(RULES, &bad_ver).is_err());

    let mut trailing = good.clone();
    trailing.push(0);
    assert!(Railway::load(RULES, &trailing).is_err());

    // 从单站存档精确篡改 takes 与 need 越界值。
    let mut small = Railway::new(RULES);
    let st: Pos = [10, 2, -4];
    small.add_station(st);
    let st_bytes = small.save();
    // 布局：ver(1) + clock(8) + rest(8) + tracks_len(8) + stations_len(8) + pos(24) + line(2) + slot(2) + flags(1) + takes(1) + need(2)
    let takes_idx = 1 + 8 + 8 + 8 + 8 + 24 + 2 + 2 + 1;
    let mut bad_takes = st_bytes.clone();
    bad_takes[takes_idx] = (Wagon::ALL.len() + 1) as u8;
    assert!(Railway::load(RULES, &bad_takes).is_err());

    let mut bad_need = st_bytes;
    let need_bytes = (MAX_NEED + 1).to_le_bytes();
    bad_need[takes_idx + 1] = need_bytes[0];
    bad_need[takes_idx + 2] = need_bytes[1];
    assert!(Railway::load(RULES, &bad_need).is_err());
}

#[test]
fn stepped_advancement_is_deterministic_with_signals_and_siding() {
    let build = || {
        let mut r = Railway::new(RULES);
        let len: Coord = 160;
        for x in 0..=len {
            let rail = if x == 20 || x == len - 20 {
                SIGNAL
            } else {
                BEDDED
            };
            r.set_rail([x, 0, 0], rail);
        }
        // 中段会让轨。
        for x in 60..=100 {
            let rail = if x == 62 || x == 98 {
                SIGNAL
            } else if x == 80 {
                SIDING
            } else {
                BEDDED
            };
            r.set_rail([x, 0, 2], rail);
        }
        r.set_rail([60, 0, 1], BEDDED);
        r.set_rail([100, 0, 1], BEDDED);
        let a = station(&mut r, 0, 0, 1);
        let b = station(&mut r, len, 0, 1);
        assert!(r.set_priority(a, true));
        let mut yard = Yard::default();
        yard.steam_train(a, BULK, 2);
        yard.fuel(a);
        yard.give(a, ORE, 2000);
        let _ = b;
        (r, yard)
    };

    let (mut fine, mut y_fine) = build();
    let (mut coarse, mut y_coarse) = build();
    let total_ms: u64 = 90_000;
    for _ in 0..(total_ms / TICK_MS) {
        fine.advance(TICK_MS, &mut y_fine);
    }
    let step: u64 = 1130;
    let mut left = total_ms;
    while left > 0 {
        let dt = left.min(step);
        coarse.advance(dt, &mut y_coarse);
        left -= dt;
    }
    assert_eq!(fine.save(), coarse.save());
    assert_eq!(y_fine, y_coarse);
}

#[test]
fn electric_line_tracks_wire_and_substation_fixture_changes() {
    let mut r = Railway::new(RULES);
    for x in 0..=100_i64 {
        let mut rail = BEDDED;
        rail.wired = true;
        r.set_rail([x, 0, 0], rail);
    }
    let a = station(&mut r, 0, 0, 1);
    let b = station(&mut r, 100, 0, 1);
    let sub: Pos = [50, 0, 3];
    r.add_substation(sub);

    let mut yard = Yard::default();
    yard.give(a, ELECTRIC, 1);
    yard.give(a, BULK, 2);
    yard.give(a, ORE, 256);

    run(&mut r, &mut yard, 5);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoPower));

    r.set_powered(sub, true);
    run(&mut r, &mut yard, 40);
    assert_eq!(yard.got(b, ORE), 256);

    // 拆掉变电所并补充新货后，下次发车重新检测缺电。
    r.remove_fixture(sub);
    yard.give(a, ORE, 256);
    run(&mut r, &mut yard, 25);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoPower));
    assert_eq!(yard.got(b, ORE), 256);
}
