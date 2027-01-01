//! `mw-signal` 跨模块接线集成测试：执行器宿主适配与电路联调、多源线网冲突仲裁、
//! 存档规范化与坏数据拒收、64 位远坐标边界、粘性活塞与振动感应协作。

use mw_coord::{coord, Coord, HORIZONTAL_LIMIT};
use mw_signal::*;

fn gate(op: Op, dir: Dir, delay: u8) -> Part {
    Part::Gate { op, dir, delay }
}

fn mv(from: Cell, to: Cell, block_id: u32) -> PistonMove {
    PistonMove { from, to, block_id }
}

#[test]
fn observer_drives_circuit_delay_to_piston_dispenser_and_note_pitch() {
    assert_eq!(
        ActuatorKind::from_block_name("observer:east_on"),
        Some(ActuatorKind::Observer)
    );
    assert_eq!(
        ActuatorKind::from_block_name("sticky_piston:south_busy"),
        Some(ActuatorKind::StickyPiston)
    );
    let obs_face = facing6_to_face(1).unwrap();
    let pface = piston_face_from_block_name("base:sticky_piston:east").unwrap();
    assert_eq!(obs_face, pface);
    assert_eq!(opposite_face(pface), face_index_from_name("west"));

    let mut circuit = Circuit::new();
    let (src, sink): (Cell, Cell) = ([0, 0, 0], [3, 0, 0]);
    circuit.place(src, Some(Part::Source));
    circuit.place([1, 0, 0], Some(Part::Wire { color: 0 }));
    circuit.place([2, 0, 0], Some(gate(Op::Pass, Dir::East, 2)));
    circuit.place(sink, Some(Part::Sink));

    let mut obs = ObserverState::with_pulse_ticks(1, OBSERVER_PULSE_TICKS);
    let mut disp = DispenserState::new();
    let (obs_at, pis_at, head, tail): (Cell, Cell, Cell, Cell) =
        ([-2, 0, 0], [4, 0, 0], [5, 0, 0], [6, 0, 0]);
    let slots = [0_u32, 3, 0, 2];

    assert_eq!(
        step_observer_cell(&mut obs, obs_at, obs_face, |_| Some(1)),
        Some(0)
    );
    circuit.set_source(src, 0);
    assert!(circuit.step().is_empty());

    let pulse = step_observer_cell(&mut obs, obs_at, obs_face, |_| Some(2)).unwrap();
    assert_eq!(pulse, MAX_LEVEL);
    circuit.set_source(src, pulse);
    assert!(circuit.step().is_empty() && circuit.step().is_empty());
    let ch = circuit.step();
    assert_eq!(ch.len(), 1);
    assert_eq!((ch[0].cell, ch[0].old, ch[0].new), (sink, 0, MAX_LEVEL));

    let world = |c: Cell| {
        if c == head {
            Some(10)
        } else if c == tail {
            Some(11)
        } else {
            None
        }
    };
    let plan = plan_piston_push(pis_at, pface, true, ch[0].new > 0, false, world, |_| true)
        .unwrap()
        .unwrap();
    assert_eq!(plan.action, PistonAction::Extend);
    assert_eq!(plan.moves, [mv(tail, [7, 0, 0], 11), mv(head, tail, 10)]);
    assert_eq!(
        step_dispenser_slot(&mut disp, pis_at, pface, &slots),
        Some((1, head))
    );
    assert_eq!(
        step_dropper_slot(&mut disp, pis_at, pface, &slots),
        Some((3, head))
    );
    let pitch = NotePitch::new(NotePitch::MAX).unwrap().next();
    assert_eq!(pitch.value(), 0);
    assert!((pitch.freq_ratio() - 0.5).abs() < 1e-9);

    let idle = step_observer_cell(&mut obs, obs_at, obs_face, |_| Some(2)).unwrap();
    circuit.set_source(src, idle);
    circuit.step();
    circuit.step();
    assert_eq!(circuit.step()[0].new, 0);
    let back = plan_piston_push(
        pis_at,
        pface,
        true,
        false,
        true,
        |c| (c == tail).then_some(10),
        |_| true,
    )
    .unwrap()
    .unwrap();
    assert_eq!(back.action, PistonAction::Retract);
    assert_eq!(back.moves, [mv(tail, head, 10)]);
}

#[test]
fn wire_conflict_arbitration_color_isolation_and_meter_wiring() {
    let mut c = Circuit::new();
    let (src_a, src_b, wire_main): (Cell, Cell, Cell) = ([0, 0, 0], [2, 0, 0], [1, 0, 0]);
    let (wire_alt, sink): (Cell, Cell) = ([1, 0, 1], [1, 0, -1]);
    let (meter_cell, comp, side_src): (Cell, Cell, Cell) = ([10, 0, 0], [11, 0, 0], [11, 0, 1]);
    c.place(src_a, Some(Part::Source));
    c.place(src_b, Some(Part::Source));
    c.place(wire_main, Some(Part::Wire { color: 0 }));
    c.place(wire_alt, Some(Part::Wire { color: 1 }));
    c.place(sink, Some(Part::Sink));
    c.place(comp, Some(gate(Op::Subtract, Dir::East, 1)));
    c.place(side_src, Some(Part::Source));

    c.set_source(src_a, 6);
    c.set_source(src_b, 13);
    c.set_meter(meter_cell, 11);
    c.set_source(side_src, 4);
    c.step();
    c.step();
    assert_eq!(
        (c.level(wire_main), c.level(sink), c.level(wire_alt)),
        (13, 13, 0)
    );
    assert_eq!((c.meter(meter_cell), c.level(comp)), (11, 7));

    c.set_source(src_b, 4);
    c.step();
    assert_eq!(
        (c.level(wire_main), c.level(sink), c.level(wire_alt)),
        (6, 6, 0)
    );
}

#[test]
fn save_roundtrip_is_canonical_and_rejects_corrupted_bytes() {
    let parts = [
        ([0, 0, 0], Part::Source),
        ([1, 0, 0], Part::Wire { color: 0 }),
        ([2, 0, 0], gate(Op::Compare, Dir::East, 3)),
        ([3, 0, 0], Part::Sink),
        ([1, 0, 1], Part::Port { outs: 1, ins: 2 }),
    ];
    let build = |rev: bool| {
        let mut c = Circuit::new();
        let mut list = parts.to_vec();
        if rev {
            list.reverse();
        }
        for (cell, part) in list {
            c.place(cell, Some(part));
        }
        c.set_source([0, 0, 0], 12);
        c.set_port([1, 0, 1], 0, 9);
        assert!(c.set_back_analog([2, 0, 0], 7));
        c.step();
        c
    };
    let (mut a, mut b) = (build(false), build(true));
    let (bytes_a, bytes_b) = (a.save(), b.save());
    assert_eq!(bytes_a, bytes_b, "不同摆放顺序应产出相同规范字节");

    let mut restored = Circuit::load(&bytes_a).unwrap();
    for _ in 0..5 {
        assert_eq!(restored.step(), a.step());
        assert_eq!(restored.port_changes(), a.port_changes());
    }
    assert_eq!(
        (restored.back_analog([2, 0, 0]), restored.level([3, 0, 0])),
        (7, a.level([3, 0, 0]))
    );

    assert!(Circuit::load(&[]).is_err());
    for ver in [0_u8, 4] {
        let mut bad = bytes_a.clone();
        bad[0] = ver;
        assert!(Circuit::load(&bad).is_err());
    }
    assert!(Circuit::load(&bytes_a[..bytes_a.len() - 1]).is_err());
    let mut trailing = bytes_a.clone();
    trailing.push(0);
    assert!(Circuit::load(&trailing).is_err());
    let mut bad_now = bytes_a;
    bad_now[1..9].copy_from_slice(&(u64::MAX / 2 + 1).to_le_bytes());
    assert!(Circuit::load(&bad_now).is_err());
}

#[test]
fn far_coord_64bit_boundaries_and_vibration_rules() {
    let far = Coord::try_from(HORIZONTAL_LIMIT).unwrap() - 8;
    let sensor: Cell = [far, 64, -far];
    let origin: Cell = [far + VIBRATION_RADIUS, 64, -far];
    let freq = VibrationKind::DoorToggle.frequency();
    let ev = VibrationEvent {
        origin,
        freq,
        hops: 0,
    };
    assert_eq!(
        VibrationKind::from_frequency(ev.freq),
        Some(VibrationKind::DoorToggle)
    );
    assert!(within_vibration_radius(ev.origin, sensor, VIBRATION_RADIUS));
    let out: Cell = [far + VIBRATION_RADIUS + 1, 64, -far];
    assert!(!within_vibration_radius(out, sensor, VIBRATION_RADIUS));
    assert!(
        sensor_accepts(freq, 0) && sensor_accepts(freq, freq) && !sensor_accepts(freq, freq + 1)
    );
    assert!(line_blocked_by_wool(origin, sensor, |c| c == [far + 4, 64, -far]));
    assert!(!line_blocked_by_wool(origin, sensor, |c| c == [far + 4, 65, -far]));

    let edge: Cell = [i64::MAX, 0, i64::MIN];
    let east = face_index_from_name("east").unwrap();
    let west = face_index_from_name("west").unwrap();
    assert_eq!(offset_cell_checked(edge, east), None);
    assert_eq!(
        offset_cell_checked(edge, west),
        Some([i64::MAX - 1, 0, i64::MIN])
    );
    let (lo, hi): (Cell, Cell) = ([i64::MIN, 0, i64::MIN], [i64::MAX, 0, i64::MAX]);
    assert!(!within_vibration_radius(lo, hi, VIBRATION_RADIUS));
    let _ = coord(0);
}

#[test]
fn piston_limits_and_sticky_slime_honey_isolation() {
    let origin: Cell = [0, 0, 0];
    let east = face_index_from_name("east").unwrap();
    let bad_dir = plan_piston_push(origin, 6, false, true, false, |_| None, |_| true);
    assert_eq!(bad_dir, Err(PistonReject::InvalidDirection));
    let blocked = plan_piston_push(
        origin,
        east,
        false,
        true,
        false,
        |c| match c {
            [1, 0, 0] => Some(1),
            [2, 0, 0] => Some(99),
            _ => None,
        },
        |id| id != 99,
    );
    assert_eq!(
        blocked,
        Err(PistonReject::ImmovableBlock {
            cell: [2, 0, 0],
            block_id: 99
        })
    );

    let limit = PISTON_PUSH_LIMIT as Coord;
    let chain = |len: Coord| {
        plan_piston_push(
            origin,
            east,
            false,
            true,
            false,
            |c| (c[1] == 0 && c[2] == 0 && (1..=len).contains(&c[0])).then_some(1),
            |_| true,
        )
    };
    assert!(chain(limit).is_ok());
    assert_eq!(
        chain(limit + 1),
        Err(PistonReject::PushLimitExceeded {
            count: PISTON_PUSH_LIMIT + 1
        })
    );

    let sticky = plan_sticky_piston_push(
        origin,
        east,
        true,
        true,
        false,
        |c| match c {
            [1, 0, 0] => Some(2),
            [1, 1, 0] => Some(1),
            [1, -1, 0] => Some(3),
            _ => None,
        },
        |_| true,
        |id| match id {
            2 => StickyKind::Slime,
            3 => StickyKind::Honey,
            _ => StickyKind::None,
        },
    )
    .unwrap()
    .unwrap();
    let moved: Vec<u32> = sticky.moves.iter().map(|m| m.block_id).collect();
    assert!(moved.contains(&2) && moved.contains(&1) && !moved.contains(&3));
}
