//! 两个无头客户端连同一服务端：一人按几种死因死掉，另一人的聊天栏各收到一条死讯。

use super::{pair, report_spawn, wait_for};
use mw_net::{NetSession, PlayerId, PlayerPose, SessionEvent};
use std::time::{Duration, Instant};

#[test]
fn the_other_player_reads_each_death_in_chat() {
    let (a, b, room) = pair();
    // 正式开服时由时钟线程推进世界，环境伤害靠它结算。
    let _ticker = {
        let _runtime = room.rt.enter();
        room.auth.spawn_ticker(Duration::from_millis(50))
    };
    report_spawn(&a, 0.5);
    report_spawn(&b, 0.2);
    let mut heard = Vec::new();

    a.send_server_command("/kill");
    die_and_respawn(&a, &b, &mut heard, None);

    a.send_server_command("/tp 13 1 13");
    die_and_respawn(&a, &b, &mut heard, None);

    // 从高处落到石台上，一次摔不死就再来一次。
    a.send_server_command("/tp 7.5 12 7.5");
    die_and_respawn(&a, &b, &mut heard, Some([7.5, 12., 7.5]));

    assert_eq!(
        heard,
        ["林间 被命令终结了", "林间 被熔岩烧死了", "林间 摔死了"]
    );
    a.disconnect();
    b.disconnect();
    room.task.abort();
}

/// 等 `a` 死掉、`b` 收到死讯，再让 `a` 重生。
/// 等 `a` 死掉、`b` 收到死讯，再让 `a` 重生。给了 `ledge` 就从那里反复往下落。
fn die_and_respawn(
    a: &NetSession,
    b: &NetSession,
    heard: &mut Vec<String>,
    ledge: Option<[f64; 3]>,
) {
    let before = heard.len();
    let (mut died, mut own, mut height) = (false, Vec::new(), None);
    // 摔死要来回落几趟，单独给长一点的期限。
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        assert!(
            Instant::now() < deadline,
            "等待超时：第 {} 次死讯",
            before + 1
        );

        for event in a.poll_events() {
            match event {
                // 和桌面端一样跟着传送报新位置，服务端按它结算环境伤害。
                SessionEvent::Spawn { feet } => {
                    stand(a, feet);
                    height = ledge.map(|at| at[1]);
                }
                SessionEvent::Died { .. } => died = true,
                SessionEvent::ChatMessage {
                    sender: PlayerId(0),
                    text,
                    ..
                } if text != "岩石 进入了游戏" => {
                    own.push(text);
                }
                _ => {}
            }
        }
        if let (Some(at), Some(y), false) = (ledge, height, died) {
            stand(a, [at[0], y, at[2]]);
            std::thread::sleep(Duration::from_millis(120));
            if y > 1. {
                height = Some(y - 1.);
            } else {
                // 落地后回到高处，下一次摔。
                std::thread::sleep(Duration::from_millis(400));
                a.send_server_command("/tp 7.5 12 7.5");
                height = None;
            }
        }
        for event in b.poll_events() {
            if let SessionEvent::ChatMessage { sender, text, .. } = event {
                assert_eq!(sender, PlayerId(0), "死讯是系统消息");
                if text != "林间 进入了游戏" {
                    heard.push(text);
                }
            }
        }
        if died && heard.len() > before {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(own.is_empty(), "死者不再收到重复的一行：{own:?}");
    a.respawn();
    wait_for("重生", || {
        let mut back = false;
        for event in a.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => stand(a, feet),
                SessionEvent::CommandAck { .. } => back = true,
                _ => {}
            }
        }
        let _ = b.poll_events();
        back
    });
}

fn stand(session: &NetSession, feet: [f64; 3]) {
    session.set_pose(Some(PlayerPose {
        feet,
        yaw: 0.,
        pitch: 0.,
        aboard: None,
        lift: None,
        crouching: false,
        prone: false,
        swinging: false,
        hand: Default::default(),
    }));
}
