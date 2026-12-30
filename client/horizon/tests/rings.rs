//! 外围三层取样重定位与取消。不需要窗口。
use mw_horizon::{ring_center, RingSampler};
use std::cell::Cell;

#[test]
fn moves_only_replace_the_entering_strips() {
    let mut s = RingSampler::default();
    let mut count = 0;
    let mut high = 0;
    let mut low = 0;
    s.sample(
        [0, 0],
        || false,
        |x, z| {
            count += 1;
            high = high.max(x);
            low = low.min(z);
            (64., Some([0; 3]))
        },
    )
    .unwrap();
    assert_eq!(count, 3 * 160 * 160);
    assert!(high >= 65536 && low <= -65536);
    assert_eq!(ring_center([-513, 511]), [-1024, 0]);
    count = 0;
    s.sample(
        [-1024, 0],
        || false,
        |x, _| {
            count += 1;
            assert!(x < 0);
            (64., Some([0; 3]))
        },
    )
    .unwrap();
    assert_eq!(count, (16 + 4 + 1) * 160);
}

#[test]
fn cancelled_updates_do_not_poison_the_previous_center() {
    let mut s = RingSampler::default();
    let origin = [-4_294_967_296, 4_294_967_296];
    s.sample(origin, || false, |_, _| (32., Some([4; 3])))
        .unwrap();
    let count = Cell::new(0);
    assert!(s
        .sample(
            [0, 0],
            || count.get() >= 160,
            |_, _| {
                count.set(count.get() + 1);
                (24., Some([3; 3]))
            }
        )
        .is_none());
    assert_eq!(count.get(), 160);
    s.sample(origin, || false, |_, _| panic!("旧图应可复用"))
        .unwrap();
}
