use super::*;
use crate::Cell;
use mw_coord::Coord;
use std::collections::BTreeMap;

fn cell(x: Coord, y: Coord, z: Coord) -> Cell {
    [x, y, z]
}

#[test]
fn piston_extend_chain_moves_farthest_first() {
    let mut world = BTreeMap::new();
    world.insert(cell(1, 0, 0), 10);
    world.insert(cell(2, 0, 0), 20);
    world.insert(cell(3, 0, 0), 30);

    let plan = plan_piston_push(
        cell(0, 0, 0),
        0,
        false,
        true,
        false,
        |c| world.get(&c).copied(),
        |id| id != 99,
    )
    .expect("应成功规划")
    .expect("应产生伸出动作");

    assert_eq!(plan.action, PistonAction::Extend);
    assert!(!plan.sticky);
    assert_eq!(
        plan.moves,
        vec![
            PistonMove {
                from: cell(3, 0, 0),
                to: cell(4, 0, 0),
                block_id: 30
            },
            PistonMove {
                from: cell(2, 0, 0),
                to: cell(3, 0, 0),
                block_id: 20
            },
            PistonMove {
                from: cell(1, 0, 0),
                to: cell(2, 0, 0),
                block_id: 10
            },
        ]
    );
}

#[test]
fn piston_rejects_immovable_and_over_limit() {
    let mut world = BTreeMap::new();
    world.insert(cell(1, 0, 0), 1);
    world.insert(cell(2, 0, 0), 99);

    let err = plan_piston_push(
        cell(0, 0, 0),
        0,
        false,
        true,
        false,
        |c| world.get(&c).copied(),
        |id| id != 99,
    )
    .unwrap_err();
    assert_eq!(
        err,
        PistonReject::ImmovableBlock {
            cell: cell(2, 0, 0),
            block_id: 99
        }
    );

    let mut exact = BTreeMap::new();
    for i in 1..=(PISTON_PUSH_LIMIT as i64) {
        exact.insert(cell(i, 0, 0), i as u32);
    }
    let ok = plan_piston_push(
        cell(0, 0, 0),
        0,
        false,
        true,
        false,
        |c| exact.get(&c).copied(),
        |_| true,
    )
    .expect("恰好 12 格应允许")
    .expect("应产生动作");
    assert_eq!(ok.moves.len(), PISTON_PUSH_LIMIT);

    exact.insert(cell(PISTON_PUSH_LIMIT as i64 + 1, 0, 0), 13);
    let err = plan_piston_push(
        cell(0, 0, 0),
        0,
        false,
        true,
        false,
        |c| exact.get(&c).copied(),
        |_| true,
    )
    .unwrap_err();
    assert_eq!(
        err,
        PistonReject::PushLimitExceeded {
            count: PISTON_PUSH_LIMIT + 1
        }
    );
}

#[test]
fn piston_sticky_retract_and_idle_states() {
    let mut world = BTreeMap::new();
    world.insert(cell(0, 0, 2), 42);

    let retract = plan_piston_push(
        cell(0, 0, 0),
        4,
        true,
        false,
        true,
        |c| world.get(&c).copied(),
        |id| id != 99,
    )
    .expect("粘性收回不应失败")
    .expect("应产生收回动作");
    assert_eq!(retract.action, PistonAction::Retract);
    assert!(retract.sticky);
    assert_eq!(
        retract.moves,
        vec![PistonMove {
            from: cell(0, 0, 2),
            to: cell(0, 0, 1),
            block_id: 42
        }]
    );

    world.insert(cell(0, 0, 1), 7);
    let occupied = plan_piston_push(
        cell(0, 0, 0),
        4,
        true,
        false,
        true,
        |c| world.get(&c).copied(),
        |_| true,
    )
    .unwrap()
    .unwrap();
    assert_eq!(occupied.action, PistonAction::Retract);
    assert!(occupied.moves.is_empty());
    world.remove(&cell(0, 0, 1));

    world.insert(cell(0, 0, 2), 99);
    let blocked_pull = plan_piston_push(
        cell(0, 0, 0),
        4,
        true,
        false,
        true,
        |c| world.get(&c).copied(),
        |id| id != 99,
    )
    .expect("不可拉回方块时仍可空收回")
    .expect("应产生收回动作");
    assert!(blocked_pull.moves.is_empty());

    let normal_retract = plan_piston_push(
        cell(0, 0, 0),
        4,
        false,
        false,
        true,
        |c| world.get(&c).copied(),
        |_| true,
    )
    .unwrap()
    .unwrap();
    assert!(!normal_retract.sticky);
    assert!(normal_retract.moves.is_empty());

    let idle = plan_piston_push(cell(0, 0, 0), 0, true, true, true, |_| None, |_| true).unwrap();
    assert!(idle.is_none());

    assert_eq!(
        plan_piston_push(cell(0, 0, 0), 6, false, true, false, |_| None, |_| true).unwrap_err(),
        PistonReject::InvalidDirection
    );
}

#[test]
fn piston_supports_large_64bit_coordinates() {
    let base: Coord = 1 << 42;
    let mut world = BTreeMap::new();
    world.insert(cell(base + 1, -base, base), 7);

    let plan = plan_piston_push(
        cell(base, -base, base),
        0,
        false,
        true,
        false,
        |c| world.get(&c).copied(),
        |_| true,
    )
    .unwrap()
    .unwrap();

    assert_eq!(
        plan.moves,
        vec![PistonMove {
            from: cell(base + 1, -base, base),
            to: cell(base + 2, -base, base),
            block_id: 7
        }]
    );
}

#[test]
fn observer_emits_single_and_multi_tick_pulses() {
    let mut obs = ObserverState::new(1);
    assert_eq!(obs.observe(1), 0);
    assert_eq!(obs.observe(2), MAX_LEVEL);
    assert_eq!(obs.last_block(), 2);
    assert!(!obs.is_pulsing());
    assert_eq!(obs.observe(2), 0);
    assert_eq!(obs.observe(1), MAX_LEVEL);
    assert_eq!(obs.observe(1), 0);

    let mut two_tick = ObserverState::with_pulse_ticks(0, 2);
    assert_eq!(two_tick.observe(5), MAX_LEVEL);
    assert_eq!(two_tick.pulse_remaining(), 1);
    assert!(two_tick.is_pulsing());
    assert_eq!(two_tick.observe(5), MAX_LEVEL);
    assert_eq!(two_tick.pulse_remaining(), 0);
    assert_eq!(two_tick.observe(5), 0);
}

#[test]
fn dispenser_round_robins_non_empty_slots() {
    let mut disp = DispenserState::new();
    assert_eq!(disp.select_next(&[]), None);
    assert_eq!(disp.select_next(&[0, 0, 0]), None);

    let mut slots = [0_u32, 2, 0, 1, 0];
    assert_eq!(disp.select_next(&slots), Some(1));
    slots[1] -= 1;
    assert_eq!(disp.select_next(&slots), Some(3));
    slots[3] -= 1;
    assert_eq!(disp.select_next(&slots), Some(1));
    slots[1] -= 1;
    assert_eq!(disp.select_next(&slots), None);

    disp.reset();
    assert_eq!(disp.next_slot(), 0);
}

#[test]
fn note_pitch_steps_ratios_and_names() {
    assert_eq!(NotePitch::new(25), None);
    assert_eq!(NotePitch::from_clamped(99).value(), 24);

    let p0 = NotePitch::new(0).unwrap();
    let p12 = NotePitch::new(12).unwrap();
    let p24 = NotePitch::new(24).unwrap();

    assert_eq!(p0.prev(), p24);
    assert_eq!(p24.next(), p0);
    assert_eq!(p0.octave(), 3);
    assert_eq!(p12.octave(), 4);
    assert_eq!(p24.octave(), 5);
    assert_eq!(p0.note_name(), "F#3");
    assert_eq!(p12.note_name(), "F#4");
    assert_eq!(p24.note_name(), "F#5");
    assert_eq!(p0.pitch_class(), "F#");
    assert_eq!(NotePitch::new(6).unwrap().note_name(), "C4");
    assert_eq!(NotePitch::new(6).unwrap().pitch_class(), "C");

    assert!((p0.freq_ratio() - 0.5).abs() < 1e-12);
    assert!((p12.freq_ratio() - 1.0).abs() < 1e-12);
    assert!((p24.freq_ratio() - 2.0).abs() < 1e-12);

    for step in 0..NotePitch::MAX {
        let low = NotePitch::new(step).unwrap();
        let high = NotePitch::new(step + 1).unwrap();
        assert!(high.freq_ratio() > low.freq_ratio());
    }
}
