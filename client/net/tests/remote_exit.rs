//! 远端自动拾取有界排队，退服时中断积压的写操作。
#[allow(dead_code)]
mod weak_yard;

use mw_net::{
    Kind, Mode, NetSession, PlayerPose, RemoteChunkSource, RemoteConfig, Request, SessionCmd,
    SessionEvent, SessionState, Trust,
};
use mw_network::netsim;
use std::time::{Duration, Instant};
use weak_yard::Yard;

fn wait_for(session: &NetSession, mut done: impl FnMut(SessionEvent) -> bool) {
    let start = Instant::now();
    loop {
        if session.poll_events().into_iter().any(&mut done) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "等待会话事件超时"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn join(yard: &Yard, config: RemoteConfig) -> NetSession {
    let (source, requests) = RemoteChunkSource::pair();
    let session = NetSession::connect_with_source(config, yard.reg.clone(), source, requests);
    wait_for(&session, |ev| match ev {
        SessionEvent::Spawn { feet } => {
            session.set_pose(Some(PlayerPose {
                feet,
                ..Default::default()
            }));
            false
        }
        // 收到自己的位置确认才算真正入场，握手完成时还没领到租约。
        SessionEvent::Presence { .. } => true,
        SessionEvent::StateChanged(SessionState::Disconnected { reason }) => panic!("{reason}"),
        _ => false,
    });
    session
}

fn select(slot: u16) -> SessionCmd {
    SessionCmd::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

fn setup() -> (Yard, RemoteConfig) {
    let yard = Yard::open(netsim::Line {
        rtt_ms: 100,
        loss: 0.0,
        server_up_mbps: 100.0,
        client_up_mbps: 100.0,
    });
    let request = Request {
        kind: Kind::Register,
        name: "walker",
        password: "secret-1",
        invite: "",
    };
    let addr = yard.proxy.addr;
    let config = RemoteConfig {
        addr,
        ticket: mw_net::sign_in(addr, Mode::Quic, &yard.pin, &request).unwrap(),
        trust: Trust::Pinned(yard.pin.clone()),
        mode: Mode::Quic,
        expected_packs: yard.auth.requirements().clone(),
        appearance_pack: None,
    };
    (yard, config)
}

#[test]
fn disconnect_interrupts_a_batch_and_releases_the_player() {
    let (yard, config) = setup();
    let session = join(&yard, config.clone());
    // 先攒成一批，确保首条往返期间其余操作已经进入工作线程的队列。
    const BATCH: u16 = 8;
    session.hold(true);
    for slot in 1..=BATCH {
        session.send(select(slot)).unwrap();
    }
    session.hold(false);
    let mut confirmed = 0;
    wait_for(&session, |ev| match ev {
        SessionEvent::CommandAck { .. } => {
            confirmed += 1;
            if confirmed == 1 {
                session.disconnect();
            }
            false
        }
        SessionEvent::StateChanged(SessionState::Disconnected { .. }) => true,
        _ => false,
    });
    eprintln!("退服时确认 {confirmed}/{BATCH} 条");
    assert!(
        (1..BATCH).contains(&confirmed),
        "退服前确认了 {confirmed} 条"
    );

    // 首条回执送到主线程时下一条可能已经在途。重进后读服务器续号，防止只丢回执。
    let again = join(&yard, config);
    again.send(select(0)).unwrap();
    wait_for(&again, |ev| match ev {
        SessionEvent::CommandAck { op, .. } => {
            assert!((2..=u64::from(BATCH)).contains(&op.0), "重进后写号 {op:?}");
            true
        }
        SessionEvent::CommandErr { error, .. } => panic!("{error}"),
        _ => false,
    });
    again.disconnect();
}

#[test]
fn stale_drops_cannot_queue_repeated_pickups_ahead_of_manual_actions() {
    use mw_play::{PackConfig, RemoteCmd, RemoteDrop, VoxelGame};
    use mw_world::{Chunk, ChunkPos};

    let (yard, config) = setup();
    let session = join(&yard, config);
    let mut game = VoxelGame::open_remote(
        &Default::default(),
        session.chunk_source(),
        glam::Vec3::ZERO,
        Default::default(),
        PackConfig::default(),
    )
    .unwrap();
    // 模拟刚拆完机器，客户端还看见 64 堆，服务端已经没有这些掉落物。
    let drops = (1..=64).map(|id| RemoteDrop {
        id,
        pos_mm: [500, 600, 500],
        local_pos_mm: [500, 600, 500],
        dim: mw_mod_drops::DEFAULT_DIM.into(),
        space_id: None,
        frame: mw_mod_drops::DEFAULT_FRAME.into(),
        time_ms: 0,
        version: 1,
        item: "base:stone".into(),
        count: 1,
    });
    game.apply_remote_scene(ChunkPos::new(0, 0, 0), 1, Chunk::default(), drops);
    // 暂停发送，连续跨过三轮冷却。发出的请求尚未返回时，不能重复淹没写队列。
    session.hold(true);
    let mut sent = Vec::new();
    for _ in 0..3 {
        for cmd in game.remote_pickups_limited(1_000, session.auto_pickup_limit()) {
            sent.push(session.send(mw_net_glue::session_cmd(cmd)).unwrap());
        }
    }
    eprintln!("64 堆三轮共提交 {} 次拾取", sent.len());
    assert_eq!(sent.len(), 1);
    let manual = session.send(select(1)).unwrap();
    session.hold(false);
    let mut refused = false;
    wait_for(&session, |ev| match ev {
        SessionEvent::CommandErr { prediction, .. } if prediction == sent[0] => {
            refused = true;
            false
        }
        SessionEvent::CommandAck { prediction, op, .. } if prediction == manual => {
            assert!(refused);
            assert_eq!(op.0, 2);
            true
        }
        SessionEvent::StateChanged(SessionState::Reconnecting { last_error, .. }) => {
            panic!("{last_error}")
        }
        _ => false,
    });
    // 被拒的第一堆仍在，下一次应让第二堆先试。
    assert_eq!(
        game.remote_pickups_limited(1_000, session.auto_pickup_limit()),
        [RemoteCmd::Pickup { drop_id: 2 }]
    );
    session.disconnect();
}

#[test]
fn each_batch_sends_its_server_command_and_chat_after_its_writes() {
    let (yard, config) = setup();
    let session = join(&yard, config);
    session.hold(true);
    for slot in 1..=3 {
        session.send(select(slot)).unwrap();
    }
    session.send_server_command("/give sand 1");
    session.send_chat("first");
    session.hold(false);

    let mut confirmed = 0;
    let mut replies = Vec::new();
    wait_for(&session, |ev| match ev {
        SessionEvent::CommandAck { .. } => {
            confirmed += 1;
            if confirmed == 1 {
                // 第一批还没发完，模拟玩家继续操作。
                for slot in 4..=6 {
                    session.send(select(slot)).unwrap();
                }
                session.send_server_command("/give sand 1");
                session.send_chat("second");
            }
            false
        }
        SessionEvent::ServerCommandResult { .. } => {
            replies.push(confirmed);
            false
        }
        SessionEvent::ChatMessage { text, .. } if text == "first" || text == "second" => {
            assert_eq!(confirmed, if text == "first" { 3 } else { 6 });
            text == "second"
        }
        SessionEvent::CommandErr { error, .. } => panic!("{error}"),
        _ => false,
    });
    assert_eq!(replies, [3, 6]);
    session.disconnect();
}
