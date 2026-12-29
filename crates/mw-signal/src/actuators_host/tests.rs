//! 宿主适配辅助测试：覆盖执行器键名、六向映射、64 位坐标与投掷器轮询。

use super::*;
use crate::MAX_LEVEL;
use mw_coord::Coord;

#[test]
fn actuator_kind_key_roundtrip_and_suffixes() {
    for kind in ActuatorKind::ALL {
        let key = kind.as_key();
        assert_eq!(ActuatorKind::from_key(key), Some(kind));
        assert_eq!(ActuatorKind::from_block_name(key), Some(kind));
    }
    assert_eq!(
        ActuatorKind::from_block_name("piston:north"),
        Some(ActuatorKind::Piston)
    );
    assert_eq!(
        ActuatorKind::from_block_name("sticky_piston_on:up"),
        Some(ActuatorKind::StickyPiston)
    );
    assert_eq!(
        ActuatorKind::from_block_name("observer_on:east"),
        Some(ActuatorKind::Observer)
    );
    assert_eq!(
        ActuatorKind::from_block_name("dispenser_busy:west"),
        Some(ActuatorKind::Dispenser)
    );
    assert_eq!(
        ActuatorKind::from_block_name("dropper:up"),
        Some(ActuatorKind::Dropper)
    );
    assert_eq!(
        ActuatorKind::from_block_name("note_block_on"),
        Some(ActuatorKind::NoteBlock)
    );
    assert_eq!(ActuatorKind::from_key("piston:north"), None);
    assert_eq!(ActuatorKind::from_key("unknown"), None);
    assert!(ActuatorKind::Piston.is_piston());
    assert!(!ActuatorKind::Piston.is_sticky_piston());
    assert!(ActuatorKind::StickyPiston.is_piston());
    assert!(ActuatorKind::StickyPiston.is_sticky_piston());
    assert!(!ActuatorKind::Observer.is_piston());
    assert!(!ActuatorKind::Dropper.is_piston());
}

#[test]
fn facing6_and_opposite_map_all_six_directions() {
    let expected = [
        (0, 5, 4, [0, 0, -1]),
        (1, 0, 1, [1, 0, 0]),
        (2, 4, 5, [0, 0, 1]),
        (3, 1, 0, [-1, 0, 0]),
        (4, 2, 3, [0, 1, 0]),
        (5, 3, 2, [0, -1, 0]),
    ];
    for (facing, face, back, offset) in expected {
        assert_eq!(facing6_to_face(facing), Some(face));
        assert_eq!(opposite_face(face), Some(back));
        assert_eq!(opposite_face(back), Some(face));
        assert_eq!(face_offset(face), Some(offset));
    }
    assert_eq!(facing6_to_face(6), None);
    assert_eq!(opposite_face(6), None);
}

#[test]
fn face_offset_supports_large_64bit_coords() {
    assert_eq!(face_index_from_name("east"), Some(0));
    assert_eq!(face_index_from_name("-x"), Some(1));
    assert_eq!(face_index_from_name("up"), Some(2));
    assert_eq!(face_index_from_name("down"), Some(3));
    assert_eq!(face_index_from_name("south"), Some(4));
    assert_eq!(face_index_from_name("north"), Some(5));
    assert_eq!(face_index_from_name("diagonal"), None);
    assert_eq!(face_offset(6), None);

    let large: Cell = [Coord::MAX, 0, Coord::MIN];
    assert_eq!(offset_cell(large, 0), Some([Coord::MIN, 0, Coord::MIN]));
    assert_eq!(offset_cell_checked(large, 0), None);
    assert_eq!(offset_cell_checked(large, 5), None);
    assert_eq!(
        offset_cell_checked(large, 2),
        Some([Coord::MAX, 1, Coord::MIN])
    );

    let far: Cell = [1_000_000_000_000, -5_000_000_000, 9_000_000_000_000];
    assert_eq!(
        offset_cell(far, 4),
        Some([1_000_000_000_000, -5_000_000_000, 9_000_000_000_001])
    );
    assert_eq!(offset_cell(far, 99), None);
}

#[test]
fn step_observer_cell_detects_edge_and_invalid_face() {
    let origin: Cell = [10_000_000_000, 64, -20_000_000_000];
    let target: Cell = [10_000_000_001, 64, -20_000_000_000];
    let mut observer = ObserverState::new(0);

    assert_eq!(
        step_observer_cell(&mut observer, origin, 0, |c| {
            assert_eq!(c, target);
            None
        }),
        Some(0)
    );
    assert_eq!(
        step_observer_cell(&mut observer, origin, 0, |_| Some(42)),
        Some(MAX_LEVEL)
    );
    assert_eq!(
        step_observer_cell(&mut observer, origin, 0, |_| Some(42)),
        Some(0)
    );
    assert_eq!(
        step_observer_cell(&mut observer, origin, 6, |_| Some(99)),
        None
    );
}

#[test]
fn step_dispenser_and_dropper_poll_non_empty_slots() {
    let origin: Cell = [Coord::MAX - 1, 12, -3_000_000_000];
    let expected_target: Cell = [Coord::MAX, 12, -3_000_000_000];
    let mut dispenser = DispenserState::with_next_slot(2);
    let slots = [0, 3, 0, 1];

    assert_eq!(
        step_dispenser_slot(&mut dispenser, origin, 0, &slots),
        Some((3, expected_target))
    );
    assert_eq!(
        step_dropper_slot(&mut dispenser, origin, 0, &slots),
        Some((1, expected_target))
    );
    assert_eq!(
        step_dispenser_slot(&mut dispenser, origin, 0, &slots),
        Some((3, expected_target))
    );
    assert_eq!(
        step_dropper_slot(&mut dispenser, origin, 0, &[0, 0, 0]),
        None
    );
    assert_eq!(step_dispenser_slot(&mut dispenser, origin, 7, &slots), None);
}
