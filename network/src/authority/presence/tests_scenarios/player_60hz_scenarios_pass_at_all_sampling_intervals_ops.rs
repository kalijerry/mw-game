//! 从 `tests_scenarios` 拆出：`player_60hz_scenarios_pass_at_all_sampling_intervals`、`crouch_low_gap_and_counter_examples_and_reject_counts`。

use super::*;

#[test]
fn player_60hz_scenarios_pass_at_all_sampling_intervals() {
    let fwd = |jump, sneak, sprint| MoveInput {
        forward: 1.0,
        jump,
        sneak,
        sprint,
        ..Default::default()
    };
    let yaw_pos_x = std::f32::consts::FRAC_PI_2;

    // 1. 按住前进跳上一格台阶。
    let mut blocks = flat(0, 10, 0, 0, 5);
    blocks.extend(flat(4, 10, 1, 0, 5));
    let trace = record(&blocks, Vec3::new(1.5, 1.0, 2.5), yaw_pos_x, 90, |i| {
        fwd((25..=35).contains(&i), false, false)
    });
    assert!(trace.iter().any(|p| p.1[0] > 4.5 && p.1[1] >= 2.0));
    check_sampled("jump_onto_step", &blocks, &trace);

    // 2. 走下 1 格边缘。
    let mut blocks = flat(0, 3, 1, 0, 5);
    blocks.extend(flat(0, 10, 0, 0, 5));
    let trace = record(&blocks, Vec3::new(1.5, 2.0, 2.5), yaw_pos_x, 90, |_| {
        fwd(false, false, false)
    });
    assert!(trace.last().unwrap().1[1] <= 1.01);
    check_sampled("walk_off_1_ledge", &blocks, &trace);

    // 3. 走下 2 格边缘。
    let mut blocks = flat(0, 3, 2, 0, 5);
    blocks.extend(flat(0, 10, 0, 0, 5));
    let trace = record(&blocks, Vec3::new(1.5, 3.0, 2.5), yaw_pos_x, 90, |_| {
        fwd(false, false, false)
    });
    assert!(trace.last().unwrap().1[1] <= 1.01);
    check_sampled("walk_off_2_ledge", &blocks, &trace);

    // 4. 潜行沿边缘走（确认不会掉下且服务端接受）。
    let blocks = flat(0, 4, 2, 0, 2);
    let trace = record(&blocks, Vec3::new(2.0, 3.0, 2.5), yaw_pos_x, 120, |_| {
        fwd(false, true, false)
    });
    assert!(trace.iter().all(|p| p.1[1] >= 2.99), "潜行护边不能坠落");
    check_sampled("sneak_along_edge", &blocks, &trace);

    // 5. 疾跑上楼梯。
    let mut blocks = flat(0, 10, 0, 0, 5);
    for step in 0..3 {
        blocks.extend(flat(3 + step, 10, 1 + step, 0, 5));
    }
    let trace = record(&blocks, Vec3::new(1.5, 1.0, 2.5), yaw_pos_x, 120, |i| {
        fwd(i % 28 == 10 || i % 28 == 11, false, true)
    });
    check_sampled("sprint_up_stairs", &blocks, &trace);

    // 6. 贴墙走。
    let mut blocks = flat(0, 10, 0, 0, 5);
    blocks.extend(flat(0, 10, 1, 3, 3));
    blocks.extend(flat(0, 10, 2, 3, 3));
    let trace = record(&blocks, Vec3::new(1.5, 1.0, 2.6), yaw_pos_x, 90, |_| {
        MoveInput {
            forward: 1.0,
            right: 0.4,
            ..Default::default()
        }
    });
    check_sampled("walk_along_wall", &blocks, &trace);

    // 7. 绕外墙角。
    let mut blocks = flat(0, 10, 0, 0, 8);
    blocks.extend(flat(4, 6, 1, 4, 6));
    blocks.extend(flat(4, 6, 2, 4, 6));
    let trace = record(&blocks, Vec3::new(2.5, 1.0, 3.6), yaw_pos_x, 120, |i| {
        if i < 65 {
            fwd(false, false, false)
        } else {
            MoveInput {
                right: 1.0,
                ..Default::default()
            }
        }
    });
    check_sampled("round_outer_corner", &blocks, &trace);
}

#[test]
fn crouch_low_gap_and_counter_examples_and_reject_counts() -> Result<()> {
    let mut blocks = flat(0, 10, 0, 0, 5);
    // 1.6 格矮缝：人站在 y=1.4，上方天花板底面在 y=3.0（潜行 1.5 可过，站立 1.8 被拒）。
    blocks.extend(flat(3, 6, 3, 0, 5));
    let mut rig = rig_from_blocks(&blocks, [1.5, 1.4, 2.5])?;
    rig.wait(500);
    let pose = |feet, crouching| PlayerPose {
        feet,
        crouching,
        ..Default::default()
    };
    let ok = rig.send_one(pose([4.5, 1.4, 2.5], true), 0);
    assert_eq!((ok.turn, ok.pose.feet), (0, [4.5, 1.4, 2.5]));
    let bad = rig.send_one(pose([4.5, 1.4, 2.5], false), 0);
    assert_eq!(bad.turn, 1);
    assert_eq!(rig.st.presence.reject_counts().collision, 1);

    let mut wall = flat(0, 14, 0, 0, 5);
    wall.extend((1..=4).flat_map(|y| (0..=5).map(move |z| [4, y, z])));
    let mut rig = rig_from_blocks(&wall, [2.5, 1.0, 2.5])?;
    rig.wait(500);
    assert_eq!(rig.send_one(pose([5.5, 1.0, 2.5], false), 0).turn, 1);
    assert_eq!(rig.st.presence.reject_counts().collision, 1);
    rig.turn = 1;
    rig.wait(500);
    assert_eq!(rig.send_one(pose([12.5, 1.0, 2.5], false), 0).turn, 2);
    assert_eq!(rig.st.presence.reject_counts().speed, 1);
    rig.turn = 2;
    rig.wait(500);
    assert_eq!(rig.send_one(pose([2.5, 10.0, 2.5], false), 0).turn, 3);
    assert_eq!(rig.st.presence.reject_counts().speed, 2);
    assert_eq!(rig.st.presence.reject_counts().total(), 3);
    Ok(())
}
