//! 两种车间布局的差别。

use mw_tolerance::{overhead_ms, Layout, CARRY_MS, SETUP_MS, SHAKE_MS};

const LINE: Layout = Layout {
    shaken: false,
    feeds_next: true,
    grouped: false,
};
const GROUP: Layout = Layout {
    shaken: false,
    feeds_next: false,
    grouped: true,
};

#[test]
fn a_line_wins_when_the_part_never_changes() {
    assert_eq!(overhead_ms(LINE, false), 0);
    assert_eq!(overhead_ms(GROUP, false), CARRY_MS);
}

#[test]
fn a_group_wins_when_the_part_keeps_changing() {
    assert_eq!(overhead_ms(LINE, true), SETUP_MS);
    assert_eq!(overhead_ms(GROUP, true), CARRY_MS + SETUP_MS / 2);
}

#[test]
fn a_shaken_grinder_sets_up_again() {
    let shaken = Layout {
        shaken: true,
        ..LINE
    };
    assert_eq!(overhead_ms(shaken, false), SHAKE_MS);
}
