//! 从 `mirror_sample` 拆出：`reconnect_gap_clear_remoor_and_anchor_reset_prevent_fake_impulse`。

use super::*;

#[test]
fn reconnect_gap_clear_remoor_and_anchor_reset_prevent_fake_impulse() {
    let mut y = Yard::new();
    let core = y.car(CAR.offset([0, 20, 0]));
    let key = y.launch(core, Heading::North).unwrap();
    let (mut fleet, mut spaces, mut playback) = make_mirror();
    let start_ms = y.ms;
    let first = frame_unmanned(&y, key, start_ms, true);
    playback.take(&mut fleet, &mut spaces, &y.catalog, &first, &|n| {
        y.registry.lookup(n)
    });
    step_both(
        &mut y,
        key,
        (&mut fleet, &mut spaces, &mut playback),
        start_ms + 50,
        true,
    );
    step_both(
        &mut y,
        key,
        (&mut fleet, &mut spaces, &mut playback),
        start_ms + 100,
        true,
    );
    assert!(fleet.frame_sample(key).unwrap().origin_accel_local[1] < -10.0);

    // 方块修订重绑（blocks=Some）应保留连续性，不会清零正在下落的加速度。
    y.ms = start_ms + 150;
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    let remoor_now = frame_unmanned(&y, key, y.ms, true);
    playback.take(&mut fleet, &mut spaces, &y.catalog, &remoor_now, &|n| {
        y.registry.lookup(n)
    });
    assert!(
        fleet.frame_sample(key).unwrap().origin_accel_local[1] < -10.0,
        "连续镜像收到方块更新时不应丢失加速度"
    );

    // 显式重置采样锚点后，立即归零，且下一帧也按首次采样处理。
    fleet.reset_motion_anchor(key);
    let cleared = fleet.frame_sample(key).unwrap();
    assert_eq!(cleared.origin_accel_local, [0.0; 3]);
    assert_eq!(cleared.spin_accel_local, [0.0; 3]);
    step_both(
        &mut y,
        key,
        (&mut fleet, &mut spaces, &mut playback),
        start_ms + 200,
        true,
    );
    assert_eq!(
        fleet.frame_sample(key).unwrap().origin_accel_local,
        [0.0; 3]
    );
    step_both(
        &mut y,
        key,
        (&mut fleet, &mut spaces, &mut playback),
        start_ms + 250,
        true,
    );
    assert!(fleet.frame_sample(key).unwrap().origin_accel_local[1] < -10.0);

    // 大时间间隔（> 500 ms，模拟断线/冻结/重连）应重置锚点，防止跨间隔虚假冲量。
    step_both(
        &mut y,
        key,
        (&mut fleet, &mut spaces, &mut playback),
        start_ms + 900,
        true,
    );
    let after_gap = fleet.frame_sample(key).unwrap();
    assert_eq!(after_gap.origin_accel_local, [0.0; 3]);
    assert_eq!(after_gap.spin_accel_local, [0.0; 3]);

    // 切空间 / clear 后重新接收首帧加速度为零。
    playback.clear(&mut fleet, &mut spaces);
    let reenter = frame_unmanned(&y, key, start_ms + 950, true);
    playback.take(&mut fleet, &mut spaces, &y.catalog, &reenter, &|n| {
        y.registry.lookup(n)
    });
    assert_eq!(
        fleet.frame_sample(key).unwrap().origin_accel_local,
        [0.0; 3]
    );
}
