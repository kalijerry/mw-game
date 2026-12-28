//! 从 `tests_path` 拆出：`a_teleport_discards_paths_already_on_the_way`、`standing_still_keeps_the_player_online`、`a_mount_keeps_up_when_the_line_stalls_and_the_boarding_order_comes_late` 等。

use super::*;

#[test]
fn a_teleport_discards_paths_already_on_the_way() -> Result<()> {
    let mut rig = rig(&[])?;
    rig.wait(1000);
    let first = rig.steps(&[[1.7, 1., 1.5]]);
    rig.send(first, false);
    assert!(rig.st.teleport_player(ME, &TICKET, [9.5, 1., 9.5]));
    rig.wait(500);
    let old = rig.steps(&[[1.9, 1., 1.5]]);
    let seen = rig.send(old, false);
    assert_eq!((seen.turn, seen.pose.feet), (1, [9.5, 1., 9.5]));
    Ok(())
}

#[test]
fn standing_still_keeps_the_player_online() -> Result<()> {
    let mut rig = rig(&[])?;
    let still = PlayerMove {
        lease: rig.lease,
        sequence: 1,
        pose: Some(PlayerPose {
            feet: [1.5, 1., 1.5],
            ..Default::default()
        }),
    };
    // 每次都是同一份上报，合起来远超过租约时长。
    for _ in 0..4 {
        rig.st.update_presence(&TICKET, &DimScope::main(), still)?;
        rig.st.server.started -= Duration::from_millis(LEASE_MS - 500);
    }
    rig.st.expire_players();
    assert!(rig.st.presence.has_lease(ME));
    Ok(())
}

#[test]
fn a_mount_keeps_up_when_the_line_stalls_and_the_boarding_order_comes_late() -> Result<()> {
    use mw_transport::{MOUNT_KIND, MOUNT_SEAT_UP};
    let mut r = rig(&[])?;
    let ship =
        r.st.wildlife
            .spawn_vehicle(MOUNT_KIND, [2_500, 1_000, 1_500], 0);
    let ship = ship.expect("生成坐骑");
    let ride = |from: u8, to: u8| -> Vec<[f64; 3]> {
        let x = (from..=to).map(|i| 2.5 + f64::from(i) * 0.15);
        x.map(|x| [x, 1. + f64::from(MOUNT_SEAT_UP), 1.5]).collect()
    };
    let at = |r: &Rig| r.st.wildlife.vehicle(ship).map(|(_, p)| p.pos_mm[0]);
    // 人已经骑出去三格，“上去”才到。
    r.wait(1000);
    let steps = r.steps(&ride(0, 20));
    r.send(steps, false);
    assert_eq!(at(&r), Some(2_500));
    r.st.wildlife.set_rider(ME.0, Some(ship));
    let steps = r.steps(&ride(21, 21));
    r.wait(50);
    r.send(steps, false);
    assert_eq!(at(&r), Some(5_650));
    // 卡住一秒，攒下的步子一次到齐。
    r.wait(1000);
    let steps = r.steps(&ride(22, 60));
    r.send(steps, false);
    assert_eq!(at(&r), Some(11_500));
    // “下来”比最后几步先到：坐骑跟到停下的地方，人走开以后不再跟。
    r.st.wildlife.leave_vehicle(ME.0);
    r.wait(200);
    let mut last = ride(61, 66);
    last.push([13.8, 1., 1.5]);
    let steps = r.steps(&last);
    r.send(steps, false);
    assert_eq!(at(&r), Some(12_400));
    assert!(!r.st.wildlife.rides(ME.0));
    Ok(())
}

#[test]
fn a_block_placed_under_a_jumping_player_does_not_trap_them() -> Result<()> {
    // 服务端还记着人在半空 1.85 格，脚下那格已经放上了方块。
    let mut rig = rig(&[[1, 1, 1]])?;
    rig.st.presence.0.get_mut(&ME).unwrap().pose.feet = [1.5, 1.62, 1.5];
    rig.wait(1000);
    // 第一步还埋着，第二步才出来。
    let steps = rig.steps(&[
        [1.5, 1.85, 1.5],
        [1.5, 2.1, 1.5],
        [1.5, 2., 1.5],
        [1.8, 2., 1.5],
    ]);
    let seen = rig.send(steps, false);
    assert_eq!((seen.turn, seen.pose.feet), (0, [1.8, 2., 1.5]));
    Ok(())
}

#[test]
fn standing_still_while_buried_is_not_pulled_back() -> Result<()> {
    // 塌下来的沙子盖住了人：原地不动什么也没要，不算撞墙。
    let mut rig = rig(&[[1, 1, 1]])?;
    rig.st.presence.0.get_mut(&ME).unwrap().pose.feet = [1.5, 1., 1.5];
    rig.wait(1000);
    let steps = rig.steps(&[[1.5, 1., 1.5]]);
    let seen = rig.send(steps, false);
    assert_eq!((seen.turn, seen.pose.feet), (0, [1.5, 1., 1.5]));
    // 往旁边挪仍然不行。
    rig.wait(1000);
    let steps = rig.steps(&[[1.8, 1., 1.5]]);
    assert_eq!(rig.send(steps, false).turn, 1);
    Ok(())
}

#[test]
fn a_block_placed_against_a_backing_player_lets_them_walk_away() -> Result<()> {
    // 边退边放：方块到了服务端时，记着的人还压着它两分米。
    let mut rig = rig(&[[1, 1, 1]])?;
    rig.st.presence.0.get_mut(&ME).unwrap().pose.feet = [2.1, 1., 1.5];
    rig.wait(1000);
    // 第一步还压着，第二步才出来。
    let steps = rig.steps(&[[2.17, 1., 1.5], [2.4, 1., 1.5]]);
    let seen = rig.send(steps, false);
    assert_eq!((seen.turn, seen.pose.feet), (0, [2.4, 1., 1.5]));
    Ok(())
}

#[test]
fn a_player_pressed_into_a_block_cannot_walk_further_in() -> Result<()> {
    let mut rig = rig(&[[1, 1, 1]])?;
    rig.st.presence.0.get_mut(&ME).unwrap().pose.feet = [2.1, 1., 1.5];
    rig.wait(1000);
    let steps = rig.steps(&[[1.9, 1., 1.5]]);
    assert_eq!(rig.send(steps, false).turn, 1);
    Ok(())
}
