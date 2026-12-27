use mw_tolerance::{overhead_ms, reading, Grade, Layout, Pass};
use mw_yield::grade;

fn good(machine: u8, pass: Pass, required: u8) -> Option<u32> {
    let r = reading(Grade::new(machine), pass, Grade::new(required))?;
    grade(8, &[r]).map(|b| b.good)
}

#[test]
fn a_tool_makes_the_parts_that_build_the_next_better_tool() {
    let mut tool = Grade::COARSE;
    for expected in [2, 3, 4, 4] {
        let part = tool.best_reference();
        tool = Grade::of_machine(part, part);
        assert_eq!(tool.value(), expected);
    }
    assert_eq!(
        Grade::of_machine(Grade::new(3), Grade::new(1)),
        Grade::COARSE
    );
}

#[test]
fn rough_passes_are_fast_and_only_fit_loose_parts() {
    assert_eq!(Pass::Rough.duration_ms(9_001), 4_501);
    assert_eq!(good(3, Pass::Finish, 2), Some(8));
    assert_eq!(good(2, Pass::Finish, 2), Some(7));
    assert_eq!(good(2, Pass::Rough, 2), Some(6));
    assert_eq!(good(1, Pass::Finish, 3), None);
}

#[test]
fn product_lines_run_one_part_fastest_and_groups_change_over_fastest() {
    let lone = Layout::default();
    let line = Layout {
        feeds_next: true,
        grouped: false,
    };
    let group = Layout {
        feeds_next: false,
        grouped: true,
    };
    // 一直做同一种零件：流水线最好。
    assert!(overhead_ms(line, false) < overhead_ms(group, false));
    // 每批都换零件：机群最好。
    assert!(overhead_ms(group, true) < overhead_ms(line, true));
    assert_eq!(overhead_ms(lone, true), 10_000);
}
