//! 联机镜像的权威参考系采样回归（#3626）：
//! 核对自由落体、水平加速、制动、首次接收、重复时间戳、大间隔重连/冻结、
//! 切空间清理、`reset_motion_anchor` 与渲染插值独立性。
use super::frame;
use crate::common::{Yard, CAR};
use mw_fleet::{Controls, Fleet, Heading, Playback, SpaceKey, Spaces, Tune, VehicleFrame};
use mw_world::BlockRegistry;

fn make_mirror() -> (Fleet, Spaces, Playback) {
    (
        Fleet::new(Tune::default()),
        Spaces::new(),
        Playback::default(),
    )
}

fn frame_unmanned(y: &Yard, key: SpaceKey, now_ms: u64, blocks: bool) -> VehicleFrame {
    let mut f = frame(y, key, now_ms, blocks);
    f.vehicles[0].driver = None;
    f.vehicles[0].telemetry = y.fleet.telemetry_view(key);
    f
}

fn frame_with_telemetry(y: &Yard, key: SpaceKey, now_ms: u64, blocks: bool) -> VehicleFrame {
    let mut f = frame(y, key, now_ms, blocks);
    f.vehicles[0].telemetry = y.fleet.telemetry_view(key);
    f
}

fn step_both(
    y: &mut Yard,
    key: SpaceKey,
    mirror: (&mut Fleet, &mut Spaces, &mut Playback),
    now_ms: u64,
    unmanned: bool,
) {
    let (fleet, spaces, playback) = mirror;
    y.ms = now_ms;
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    let f = if unmanned {
        frame_unmanned(y, key, y.ms, false)
    } else {
        frame_with_telemetry(y, key, y.ms, false)
    };
    playback.take(fleet, spaces, &y.catalog, &f, &|n| y.registry.lookup(n));
    for _ in 0..4 {
        playback.show(fleet, 0.0125);
    }
}

#[test]
fn free_fall_mirror_sample_matches_live_without_interpolation_deriv() {
    let mut y = Yard::new();
    let core = y.car(CAR.offset([0, 20, 0]));
    let key = y.launch(core, Heading::North).unwrap();
    let (mut fleet, mut spaces, mut playback) = make_mirror();

    let first = frame_unmanned(&y, key, y.ms, true);
    playback.take(&mut fleet, &mut spaces, &y.catalog, &first, &|n| {
        y.registry.lookup(n)
    });
    for _ in 0..4 {
        playback.show(&mut fleet, 0.0125);
    }
    let s0 = fleet.frame_sample(key).unwrap();
    assert_eq!(s0.origin_accel_local, [0.0; 3], "首次接收不得产生加速度");
    assert_eq!(s0.spin_accel_local, [0.0; 3], "首次接收不得产生角加速度");
    assert_eq!(s0.time_ms, y.ms);

    let start_ms = y.ms;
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

    let live_100 = y.fleet.frame_sample(key).unwrap();
    let mir_100 = fleet.frame_sample(key).unwrap();
    let live_v = y.fleet.pose(key).unwrap().velocity[1];
    assert_eq!(mir_100.time_ms, start_ms + 100);
    assert!(
        (mir_100.origin_accel_local[1] - live_100.origin_accel_local[1]).abs() < 0.5,
        "100 ms 自由落体镜像加速度应逼近权威物理值: live={live_100:?}, mir={mir_100:?}, vy={live_v}"
    );
    let eff_y = mir_100.gravity_local[1] - mir_100.origin_accel_local[1];
    assert!(
        eff_y.abs() < 0.5,
        "自由落体镜像有效竖直加速度应接近失重: {eff_y}"
    );

    // 仅推进渲染插值（show）不应改变物理参考系样本。
    for _ in 0..4 {
        playback.show(&mut fleet, 0.0125);
    }
    let after_show = fleet.frame_sample(key).unwrap();
    assert_eq!(mir_100, after_show, "渲染插值不得改变镜像参考系样本");

    // 重复同一时刻的帧不得把已有有效加速度覆盖为零。
    let dup = frame_unmanned(&y, key, start_ms + 100, false);
    playback.take(&mut fleet, &mut spaces, &y.catalog, &dup, &|n| {
        y.registry.lookup(n)
    });
    assert_eq!(fleet.frame_sample(key).unwrap(), mir_100);
}

#[test]
fn horizontal_accel_and_brake_mirror_samples_follow_live_and_heading() {
    for heading in [Heading::North, Heading::East] {
        let mut y = Yard::new();
        let core = y.car(CAR);
        let key = y.launch(core, heading).unwrap();
        let (mut fleet, mut spaces, mut playback) = make_mirror();
        let start_ms = y.ms;
        let first = frame_with_telemetry(&y, key, start_ms, true);
        playback.take(&mut fleet, &mut spaces, &y.catalog, &first, &|n| {
            y.registry.lookup(n)
        });

        let drive = Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        };
        y.fleet.control(key, drive);
        let mut t = start_ms;
        let mut saw_accel = false;
        for _ in 0..10 {
            t += 50;
            step_both(
                &mut y,
                key,
                (&mut fleet, &mut spaces, &mut playback),
                t,
                false,
            );
            let live_s = y.fleet.frame_sample(key).unwrap();
            let mir_s = fleet.frame_sample(key).unwrap();
            // 车体前进方向在空间坐标中随 Heading 旋转：North 为 -z，East 为 +x。
            let (axis, sign) = match heading {
                Heading::North => (2, -1.0),
                Heading::East => (0, 1.0),
                _ => unreachable!(),
            };
            if live_s.origin_accel_local[axis] * sign > 2.0 {
                assert!(
                    mir_s.origin_accel_local[axis] * sign > 1.0,
                    "{heading:?} 加速期间镜像应采到同向水平加速度: live={live_s:?}, mir={mir_s:?}"
                );
                saw_accel = true;
            }
        }
        assert!(saw_accel, "{heading:?} 加速阶段应观察到非零前向加速度");

        // 制动阶段。
        y.fleet.control(
            key,
            Controls {
                throttle: 0.0,
                brake: true,
                manned: true,
                ..Controls::default()
            },
        );
        let mut saw_brake = false;
        for _ in 0..8 {
            t += 50;
            step_both(
                &mut y,
                key,
                (&mut fleet, &mut spaces, &mut playback),
                t,
                false,
            );
            let live_s = y.fleet.frame_sample(key).unwrap();
            let mir_s = fleet.frame_sample(key).unwrap();
            let axis = match heading {
                Heading::North => 2,
                Heading::East => 0,
                _ => unreachable!(),
            };
            let sign = match heading {
                Heading::North => -1.0,
                Heading::East => 1.0,
                _ => unreachable!(),
            };
            if live_s.origin_accel_local[axis] * sign < -1.0 {
                assert!(
                    mir_s.origin_accel_local[axis] * sign < -0.5,
                    "{heading:?} 制动期间镜像应采到反向减速度: live={live_s:?}, mir={mir_s:?}"
                );
                saw_brake = true;
            }
        }
        assert!(saw_brake, "{heading:?} 制动阶段应观察到反向减速度");
    }
}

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
