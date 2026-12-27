use mw_process_window::connected;
use std::collections::BTreeSet;

fn near(x: i64) -> [i64; 2] {
    [x - 1, x + 1]
}

/// 工艺库在 0，线铺在 1、2，断开后的 4 接不上。
#[test]
fn a_gap_cuts_the_line() {
    let got = connected(&BTreeSet::from([0]), &BTreeSet::from([1, 2, 4]), near);
    assert_eq!(got, BTreeSet::from([0, 1, 2]));
}

#[test]
fn lines_without_a_library_carry_nothing() {
    assert!(connected(&BTreeSet::new(), &BTreeSet::from([1]), near).is_empty());
}
