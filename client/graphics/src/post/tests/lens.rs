//! 镜头几项的数值核对。
use super::*;

/// 曝光补偿加一档等于输入亮一倍；中性值逐字节不变。
#[test]
fn exposure_compensation_counts_in_stops() {
    let Some(mut b) = Bench::new() else { return };
    let up = Look {
        exposure: 1.,
        ..PLAIN
    };
    let lifted = middle(&b.run(up, 16., |_, _| 0.2));
    let doubled = middle(&b.run(PLAIN, 16., |_, _| 0.4));
    assert!(lifted.abs_diff(doubled) <= 1, "{lifted} {doubled}");
}

/// 锁定后倍率不跟着画面走，离屏重置也不重新测；换世界才重测。
#[test]
fn locked_exposure_holds_until_the_world_changes() {
    let Some(mut b) = Bench::new() else { return };
    let auto = Look {
        metering: true,
        ..PLAIN
    };
    let locked = Look {
        locked: true,
        ..auto
    };
    b.run(auto, 16., |_, _| 0.8);
    let adapted = middle(&b.run(auto, 16., |_, _| 0.05));
    b.post.reset();
    let held = middle(&b.run(locked, 16., |_, _| 0.05));
    assert!(held <= adapted, "{held} {adapted}");
    b.post.reset();
    let free = middle(&b.run(auto, 16., |_, _| 0.05));
    assert!(free > held + 3, "{free} {held}");
    b.post.begin_world(&b.s.queue);
    assert_eq!(middle(&b.run(locked, 16., |_, _| 0.05)), free);
}

/// 暗角只压四周，中间不动，关掉时不变。
#[test]
fn vignette_darkens_only_the_edges() {
    let Some(mut b) = Bench::new() else { return };
    let dim = Look {
        vignette: 1.,
        ..PLAIN
    };
    let flat = b.run(PLAIN, 16., |_, _| 0.5);
    let edged = b.run(dim, 16., |_, _| 0.5);
    assert_eq!(middle(&flat), middle(&edged));
    assert!(edged[0] < 10 && flat[0] > 100, "{} {}", edged[0], flat[0]);
}
