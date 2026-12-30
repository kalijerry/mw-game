use super::*;

#[test]
fn slots_wrap_and_never_collide_inside_one_span() {
    let mut seen = std::collections::HashSet::new();
    for x in -8..8 {
        for y in -4..4 {
            for z in -8..8 {
                assert!(seen.insert(slot([x, y, z])));
            }
        }
    }
    assert_eq!(seen.len() as u64, SLOTS);
    assert_eq!(slot([-1, -1, -1]), slot([15, 7, 15]));
}

#[test]
fn light_bits_do_not_make_air_solid() {
    assert_eq!(cell(7, 15, 20), 7 | 15 << 16 | 15 << 20);
    assert!(!occupied(cell(0, 15, 15)));
    assert!(occupied(cell(1, 0, 0)));
}

#[test]
fn the_mask_marks_the_block_a_cell_sits_in() {
    let mut cells = Box::new([0; CELLS]);
    cells[5 + 9 * 16 + 14 * 256] = cell(1, 0, 0);
    assert_eq!(summary(&cells), (1, 1 << (1 + 2 * 4 + 3 * 16)));
}

#[test]
fn tracing_only_changes_the_direction_word_until_settings_change() {
    let tracing = Tracing::default();
    let packed = |turn| tracing.packed(turn, false).map(f32::to_bits);
    let fixed = packed(None);
    assert_eq!(upload::changed_span(&fixed, &packed(None)), None);
    for (from, to) in [(None, Some(1)), (Some(TURNS), Some(1)), (Some(1), None)] {
        assert_eq!(upload::changed_span(&packed(from), &packed(to)), Some(3..4));
    }
    let off = Tracing::OFF.packed(None, false).map(f32::to_bits);
    assert_eq!(upload::changed_span(&fixed, &off), Some(0..6));
}
