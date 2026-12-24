//! 从 `remote_chat` 拆出：`wait_for_peer`、`teleport_keeps_presence_while_waiting_for_collision_and_disconnect_removes_it`。

use super::*;

pub(super) fn wait_for_peer(session: &NetSession, id: u64, name: &str, pose: PlayerPose) {
    let expected = vec![mw_net::VisiblePlayer {
        id,
        name: name.into(),
        pose,
    }];
    wait_for("同伴的姓名和位姿", || {
        session.poll_events().into_iter().any(|event| {
            matches!(event, SessionEvent::Presence { players, correction: None, .. } if players == expected)
        })
    });
}

#[test]
fn teleport_keeps_presence_while_waiting_for_collision_and_disconnect_removes_it() {
    let (a, b, room) = pair();
    let before = report_spawn(&a, 0.75);
    let peer = report_spawn(&b, 5.75);
    wait_for_peer(&b, 7, "林间", before);
    wait_for_peer(&a, 8, "岩石", peer);

    let target = [10.5, 2., 3.5];
    a.send_server_command("/tp 10.5 2 3.5");
    // 暂缓主线程收取新出生点。旧帧仍在上报，不能把传送撤回或触发纠正。
    let arrival = PlayerPose {
        feet: target,
        ..before
    };
    wait_for_peer(&b, 7, "林间", arrival);
    std::thread::sleep(Duration::from_millis(150));
    let (mut spawned, mut confirmed, mut loaded) = (false, false, false);
    wait_for("传送确认及新碰撞快照", || {
        for event in a.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => {
                    assert_eq!(feet, target);
                    a.set_pose(None);
                    spawned = true;
                }
                SessionEvent::ServerCommandResult { ok, .. } => {
                    assert!(ok);
                    confirmed = true;
                }
                SessionEvent::ChunkUpdated { pos, .. } if spawned => {
                    loaded |= pos == ChunkPos::new(0, 0, 0);
                }
                SessionEvent::Presence { correction, .. } => {
                    // 校正可能先于出生点到达，但只会指向传送的目的地。
                    assert!(correction.is_none_or(|c| c.pose.feet == target && c.after.is_empty()))
                }
                _ => {}
            }
        }
        spawned && confirmed && loaded
    });

    // 模拟网格与碰撞安装跨过多个心跳。重新上报时转身，确保读到的是新输入。
    std::thread::sleep(Duration::from_millis(200));
    let after = PlayerPose {
        yaw: 1.5,
        ..arrival
    };
    a.set_pose(Some(after));
    wait_for("暂停后仍使用传送位置", || {
        let mut turned = false;
        // 宿主每帧都收事件：传送后的新校正号由它带给会话。
        a.poll_events();
        for event in b.poll_events() {
            if let SessionEvent::Presence { players, .. } = event {
                assert_eq!(players.len(), 1, "等待碰撞期间不能离场");
                let player = &players[0];
                assert_eq!((player.id, player.name.as_str()), (7, "林间"));
                assert_eq!(player.pose.feet, target);
                turned |= player.pose == after;
            }
        }
        turned
    });
    a.disconnect();
    let left = Instant::now();
    wait_for("主动离场", || {
        b.poll_events().into_iter().any(
            |event| matches!(event, SessionEvent::Presence { players, .. } if players.is_empty()),
        )
    });
    assert!(
        left.elapsed() < Duration::from_millis(3500),
        "不应等租约到期"
    );
    b.disconnect();
    room.task.abort();
}
