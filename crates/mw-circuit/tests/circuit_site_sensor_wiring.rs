//! 站点、芯片、侦测器、振动、传感器与存档接线集成测试。

use mw_circuit::{
    Cell, ChipSource, Gate, Look, Piece, Senses, Sensor, SheetError, Site, Switch, VibrationKind,
    DOMAIN, MAX_VIBRATION_EVENTS_PER_STEP, MOB_RADIUS, PLAYER_RADIUS, RECEIVERS, STEP_MS,
    VIBRATION_PULSE_STEPS, VIBRATION_RADIUS,
};
use mw_save::Writer;
use mw_world::Coord;

const NORTH: u8 = 0;
const EAST: u8 = 1;
const WEST: u8 = 3;
const UP: u8 = 4;
const FAR_A: Cell = [5_000_000_000, 128, -6_000_000_000];
const FAR_B: Cell = [-9_000_000_000, -2_500_000_000, 8_000_000_000];

const fn obs(front: u8) -> Piece {
    Piece::Observer { on: false, front }
}
const fn chip(set: bool, front: u8) -> Piece {
    Piece::Chip { set, front }
}
const VIB_OFF: Piece = Piece::VibrationSensor { on: false };

fn pass_sheet() -> Vec<u8> {
    let mut s = Site::new();
    s.edit([0, 0, 0], Some(Piece::Gate(Gate::Pin, Look::Off, NORTH)));
    s.edit([0, 0, 1], Some(Piece::Wire(0)));
    s.edit([0, 0, 2], Some(Piece::Gate(Gate::Pin, Look::Off, NORTH)));
    s.capture([0, 0, 0], [0, 0, 2], NORTH).unwrap()
}

fn receiver(name: &str) -> Piece {
    Piece::Receiver(RECEIVERS.iter().position(|&n| n == name).unwrap() as u8)
}

fn advance_steps(site: &mut Site, now: &mut u64, steps: u64) -> Vec<mw_circuit::Change> {
    let mut signals = Vec::new();
    for _ in 0..steps {
        *now += STEP_MS;
        let out = site.advance(*now, &[]);
        signals.extend(out.signals);
        for (cell, piece) in out.writes {
            site.edit(cell, Some(piece));
        }
    }
    signals
}

#[test]
fn observer_chip_receiver_and_vibration_full_chain_wiring() {
    let (obs_c, front) = (FAR_A, [FAR_A[0], FAR_A[1], FAR_A[2] - 1]);
    let chip_c: Cell = [FAR_A[0], FAR_A[1], FAR_A[2] + 1];
    let wire_c: Cell = [FAR_A[0], FAR_A[1], FAR_A[2] + 2];
    let disp_c: Cell = [FAR_A[0], FAR_A[1], FAR_A[2] + 3];
    let vib_c: Cell = [FAR_A[0] + 4, FAR_A[1], FAR_A[2]];
    let sheet = pass_sheet();

    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit(obs_c, Some(obs(NORTH)));
    site.init_observer_front(obs_c, 100);
    site.edit(chip_c, Some(chip(false, NORTH)));
    assert_eq!(site.program(chip_c, &sheet), Ok(chip(true, NORTH)));
    site.edit(wire_c, Some(Piece::Wire(0)));
    site.edit(disp_c, Some(receiver("base:dispenser")));
    site.edit(vib_c, Some(VIB_OFF));
    site.set_emitter_next_slot(disp_c, 3);

    let mut now = 0;
    assert!(advance_steps(&mut site, &mut now, 1).is_empty());
    assert!(site.watches_cell(front));
    assert_eq!(site.observer_front(obs_c), Some(front));

    // 正面变更触发侦测器单步脉冲，经芯片与信号线送达发射器上升沿。
    site.notify_block(front, 101);
    let mut got_rise = false;
    for _ in 0..8 {
        let sigs = advance_steps(&mut site, &mut now, 1);
        got_rise |= sigs.iter().any(|c| c.cell == disp_c && c.new > c.old);
    }
    assert!(got_rise, "侦测器脉冲应经芯片传导至发射器上升沿");
    assert_eq!(site.emitter_next_slot(disp_c), 3);

    // 振动事件精确保持 VIBRATION_PULSE_STEPS 步后归零。
    let freq = VibrationKind::ProjectileHit.frequency();
    site.emit_vibration([vib_c[0] + 2, vib_c[1], vib_c[2]], freq, |_| false);
    advance_steps(&mut site, &mut now, 1);
    assert_eq!(site.level(vib_c), freq);
    assert_eq!(site.signal_probe(vib_c).unwrap().vibration_freq, Some(freq));
    advance_steps(&mut site, &mut now, VIBRATION_PULSE_STEPS - 1);
    assert_eq!(site.level(vib_c), freq);
    advance_steps(&mut site, &mut now, 1);
    assert_eq!(site.level(vib_c), 0);
}

#[test]
fn sensor_tuned_vibration_chip_copy_and_observer_save_roundtrip() {
    let [ox, oy, oz] = FAR_B;
    let moon: Cell = [ox - 1, oy, oz];
    let tuned: Cell = [ox, oy, oz];
    let obs_c: Cell = [ox + 2, oy, oz];
    let src_chip: Cell = [ox + 4, oy, oz];
    let dst_chip: Cell = [ox + 5, oy, oz];
    let disp: Cell = [ox + 6, oy, oz];
    let tuned_p = Piece::TunedVibrationSensor {
        on: false,
        front: NORTH,
    };
    let dropper_p = receiver("base:dropper:up");
    let sheet = pass_sheet();

    let setup = || {
        let mut s = Site::new();
        s.advance(0, &[]);
        s.edit(moon, Some(Piece::Sensor(Sensor::Moon)));
        s.edit(tuned, Some(tuned_p));
        s.edit(obs_c, Some(obs(UP)));
        s.init_observer_front(obs_c, 12);
        s.edit(src_chip, Some(chip(false, NORTH)));
        s.program(src_chip, &sheet).unwrap();
        s.edit(dst_chip, Some(chip(false, EAST)));
        assert_eq!(
            s.fill(dst_chip, ChipSource::Copy(src_chip)),
            Ok(chip(true, EAST))
        );
        s.edit(disp, Some(dropper_p));
        s.set_emitter_next_slot(disp, 5);
        s.sense(Senses {
            night: true,
            moon: 5, // 输出强度 6，匹配 ProjectileHit。
            players: vec![[ox + PLAYER_RADIUS, oy, oz]],
            mobs: vec![[ox, oy, oz + MOB_RADIUS]],
        });
        s
    };

    let (mut whole, mut reloaded) = (setup(), setup());
    let (mut t_whole, mut t_reload) = (0, 0);
    advance_steps(&mut whole, &mut t_whole, 2);
    advance_steps(&mut reloaded, &mut t_reload, 2);

    let freq = VibrationKind::ProjectileHit.frequency();
    whole.emit_vibration([ox, oy, oz + 3], freq, |_| false);
    reloaded.emit_vibration([ox, oy, oz + 3], freq, |_| false);
    whole.notify_block([ox + 2, oy + 1, oz], 13);
    reloaded.notify_block([ox + 2, oy + 1, oz], 13);

    let saved = reloaded.save().expect("含多模块状态的站点应可保存");
    assert_eq!(DOMAIN, "signal-circuit");
    let mut back = Site::load(&saved).expect("v5 存档应可恢复");
    assert_eq!(back.save().as_deref(), Some(saved.as_slice()));
    assert_eq!(back.emitter_next_slot(disp), 5);
    assert_eq!(back.sheet(dst_chip).as_deref(), Some(sheet.as_slice()));
    assert_eq!(back.signal_probe(tuned).unwrap().vibration_freq, Some(freq));

    let present = [
        (moon, Piece::Sensor(Sensor::Moon)),
        (tuned, tuned_p),
        (obs_c, obs(UP)),
        (src_chip, chip(true, NORTH)),
        (dst_chip, chip(true, EAST)),
        (disp, dropper_p),
    ];
    back.load_chunk([ox - 4, oy - 4, oz - 4], 16, &present);

    advance_steps(&mut whole, &mut t_whole, 4);
    advance_steps(&mut back, &mut t_reload, 4);
    assert_eq!(back.level(tuned), whole.level(tuned));
    assert_eq!(back.level(obs_c), whole.level(obs_c));
    assert_eq!(back.level([ox + 2, oy - 1, oz]), 0);
}

#[test]
fn rejection_paths_for_vibration_chips_probe_and_corrupt_saves() {
    let mut site = Site::new();
    assert_eq!(site.save(), None);
    assert_eq!(site.signal_probe([0, 0, 0]), None);
    assert_eq!(site.observer_front([0, 0, 0]), None);
    assert_eq!(
        site.draft([0, 0, 0], ChipSource::Copy([1, 0, 0])),
        Err(SheetError::NotChip)
    );
    site.edit([0, 0, 0], Some(chip(false, NORTH)));
    site.edit([1, 0, 0], Some(chip(false, NORTH)));
    assert_eq!(
        site.fill([0, 0, 0], ChipSource::Copy([1, 0, 0])),
        Err(SheetError::NoSource)
    );

    let sensor_at: Cell = [10, 0, 0];
    site.edit(sensor_at, Some(VIB_OFF));
    site.advance(0, &[]);
    // 非法频率与超距振动必须被忽略。
    site.emit_vibration(sensor_at, 0, |_| false);
    site.emit_vibration(sensor_at, 16, |_| false);
    site.emit_vibration([sensor_at[0] + VIBRATION_RADIUS + 1, 0, 0], 7, |_| false);
    assert_eq!(site.level(sensor_at), 0);

    // 同一步超过上限的振动事件被限流，下一步恢复接收。
    for _ in 0..MAX_VIBRATION_EVENTS_PER_STEP {
        site.emit_vibration(sensor_at, 4, |_| false);
    }
    site.emit_vibration(sensor_at, 12, |_| false);
    assert_eq!(site.level(sensor_at), 4);
    site.advance(STEP_MS, &[]);
    site.emit_vibration(sensor_at, 12, |_| false);
    assert_eq!(site.level(sensor_at), 12);

    // 损坏/越界存档拒收。
    let valid = site.save().unwrap();
    let mut bad_ver = valid.clone();
    bad_ver[0] = 99;
    assert!(Site::load(&bad_ver).is_err());
    let mut trailing = valid;
    trailing.push(0);
    assert!(Site::load(&trailing).is_err());

    let mut overflow_done = Writer::new();
    overflow_done.u8(5).u64(u64::MAX / STEP_MS + 1);
    assert!(Site::load(&overflow_done.finish()).is_err());
}

#[test]
fn step_granularity_and_meter_sync_order_are_deterministic() {
    let build = || {
        let mut s = Site::new();
        s.advance(0, &[]);
        s.edit([0, 0, 0], Some(Piece::Sensor(Sensor::Clock(0))));
        s.edit(
            [1, 0, 0],
            Some(Piece::Sensor(Sensor::Daylight { inverted: false })),
        );
        s.edit([2, 0, 0], Some(VIB_OFF));
        s.edit([3, 0, 0], Some(Piece::Switch(Switch::Lever, true)));
        s.sync_meters(&[([4, 0, 0], 9), ([5, 0, 0], 3)]);
        s
    };
    let (mut fine, mut coarse) = (build(), build());
    for now in (13..=1_000).step_by(13) {
        fine.advance(now, &[]);
        if now == 260 {
            fine.emit_vibration([2, 0, 1], 7, |_| false);
        }
    }
    fine.advance(1_000, &[]);
    coarse.advance(260, &[]);
    coarse.emit_vibration([2, 0, 1], 7, |_| false);
    coarse.advance(1_000, &[]);
    assert_eq!(fine.level([0, 0, 0]), coarse.level([0, 0, 0]));
    assert_eq!(fine.level([2, 0, 0]), coarse.level([2, 0, 0]));
    assert_eq!(fine.save(), coarse.save());

    // 反向顺序同步比较器读数并清除已移除格。
    fine.sync_meters(&[([5, 0, 0], 3), ([4, 0, 0], 9)]);
    assert_eq!(fine.meter([4, 0, 0]), 9);
    assert_eq!(fine.meter([5, 0, 0]), 3);
    fine.sync_meters(&[([5, 0, 0], 3)]);
    assert_eq!(fine.meter([4, 0, 0]), 0);
}

#[test]
fn extreme_64bit_coord_edges_never_overflow_or_panic() {
    let (max_edge, min_edge): (Cell, Cell) = ([Coord::MAX, 0, 0], [Coord::MIN, 0, 0]);
    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit(max_edge, Some(obs(EAST)));
    site.edit(min_edge, Some(obs(WEST)));
    // observer_front 使用 wrapping offset_cell，不发生 panic；checked 版本在边界返回 None。
    assert_eq!(site.observer_front(max_edge), Some(min_edge));
    assert_eq!(site.observer_front(min_edge), Some(max_edge));
    assert_eq!(mw_circuit::offset_cell_checked(max_edge, 0), None);
    assert_eq!(mw_circuit::offset_cell_checked(min_edge, 1), None);

    site.edit([Coord::MAX, 1, 0], Some(VIB_OFF));
    site.edit([Coord::MAX, 2, 0], Some(Piece::ResonanceCrystal));
    site.emit_vibration([Coord::MAX, 1, 0], 8, |_| false);
    site.advance(STEP_MS, &[]);
    assert_eq!(site.level([Coord::MAX, 1, 0]), 8);

    // 远离原点的 64 位坐标传感器判定。
    let far_player: Cell = [FAR_A[0] + PLAYER_RADIUS, FAR_A[1], FAR_A[2]];
    let mut p_site = Site::new();
    p_site.edit(FAR_A, Some(Piece::Sensor(Sensor::Player)));
    p_site.advance(0, &[]);
    p_site.sense(Senses {
        players: vec![far_player],
        ..Senses::default()
    });
    p_site.advance(STEP_MS, &[]);
    assert_eq!(p_site.level(FAR_A), 15);
    p_site.sense(Senses {
        players: vec![[far_player[0] + 1, far_player[1], far_player[2]]],
        ..Senses::default()
    });
    p_site.advance(STEP_MS * 2, &[]);
    assert_eq!(p_site.level(FAR_A), 0);
}
