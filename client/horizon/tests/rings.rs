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

#[test]
fn edits_share_natural_heights_across_rebuilds_and_motion() {
    let mut sampler = RingSampler::default();
    let center = [-(1 << 40), 1 << 40];
    let mut view = sampler
        .sample(center, || false, |_, _| (95., Some([5; 3])))
        .unwrap();
    // 各层落在同一格片。低屋不能削平山头，较低建筑也不能覆盖高塔。
    assert!(!view.raise(center, 90., [9; 3]));
    assert!(view.raise([center[0] - 32, center[1] + 31], 190., [6; 3]));
    assert!(!view.raise(center, 189., [2; 3]));
    assert!(!view.raise([i64::MAX, i64::MIN], 200., [9; 3]));
    assert!(!view.raise(center, f32::INFINITY, [9; 3]));
    // 撤下旧塔。同机位不再次查询生成器，交叠部分也不会继承旧塔。
    let mut fresh = sampler
        .sample(center, || false, |_, _| panic!("同机位重采"))
        .unwrap();
    assert!(fresh.raise(center, 100., [8; 3]));
    let mut calls = 0;
    let mut moved = sampler
        .sample(
            [center[0] + 1024, center[1]],
            || false,
            |_, _| {
                calls += 1;
                (95., None)
            },
        )
        .unwrap();
    assert_eq!(calls, (16 + 4 + 1) * 160);
    assert!(moved.raise(center, 98., [2; 3]));
    assert!(!view.raise(center, 110., [8; 3]));
}
