//! 长往返线路上挥击不等上一下回来；别的写操作仍排在它们后面。
use mw_net::{
    CommandFailure, Mode, NetSession, PredictionId, RemoteChunkSource, RemoteConfig, SessionCmd,
    SessionEvent, Trust,
};
use mw_network::{
    authority::{AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    netsim, Server,
};
use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_world::{BlockPos, Coord};
use std::time::{Duration, Instant};

const TICKET: [u8; 32] = [7; 32];
const RTT: Duration = Duration::from_millis(1000);

fn run(tcp: bool) {
    let line = netsim::Line {
        rtt_ms: RTT.as_millis() as _,
        loss: 0.0,
        server_up_mbps: 100.0,
        client_up_mbps: 100.0,
    };
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spawn = mw_network::authority::create_world(&dir, 2026).unwrap();
    let [x, y, z] = spawn.map(|v| v as Coord);
    let near = [-1, 0, 1].map(|dy| BlockPos::new(x, y + dy, z).chunk());
    let grants = AuthorityGrants::for_owner(&TICKET, "me", near.into()).unwrap();
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants)).unwrap();
    let packs = mw_play::pack_config_from_requirements(auth.requirements()).unwrap();
    let game = VoxelGame::open_remote(
        &Models::default(),
        RemoteChunkSource::pair().0,
        glam::Vec3::ZERO,
        Default::default(),
        packs,
    )
    .unwrap();
    let id = Identity::load_or_create(&tmp.path().join("id")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let proxy = rt.block_on(async {
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
            .await
            .unwrap()
            .with_authority(auth.clone());
        let addr = server.local_addr();
        tokio::spawn(server.run());
        auth.spawn_ticker(Duration::from_millis(50));
        match tcp {
            true => netsim::tcp(addr, line).await.unwrap(),
            false => netsim::udp(addr, line).await.unwrap(),
        }
    });
    let cfg = RemoteConfig {
        expected_packs: auth.requirements().clone(),
        appearance_pack: None,
        addr: proxy.addr,
        trust: Trust::Pinned(id.fingerprint()),
        ticket: TICKET,
        mode: if tcp { Mode::Tcp } else { Mode::Quic },
    };
    let (source, requests) = RemoteChunkSource::pair();
    let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, requests);
    session.set_loaded_chunks(near.to_vec());
    let start = Instant::now();
    while !session
        .poll_events()
        .iter()
        .any(|e| matches!(e, SessionEvent::Spawn { .. }))
    {
        assert!(start.elapsed() < Duration::from_secs(30), "没有进服");
        std::thread::sleep(Duration::from_millis(20));
    }

    // 进服头几秒的一次性同步过去了再量。
    let settle = Instant::now();
    while settle.elapsed() < RTT * 5 {
        session.poll_events();
        std::thread::sleep(Duration::from_millis(20));
    }

    // 第一轮只为把连接建好，量第二轮。
    round(&session, [801, 802, 803]);
    let (swings_done, sent, got) = round(&session, [901, 902, 903]);
    // 排队发的话每下要两个往返（提交加核账），三下至少六个。
    assert!(swings_done < RTT * 9 / 2, "{swings_done:?}");
    assert_eq!(got[3], sent[3], "别的操作不能越过挥击 {got:?}");
    session.disconnect();
}

/// 三下挥击后跟一个别的写操作。打不存在的目标：服务端照样要回“没执行”。
/// 返回三下都回来用了多久、发出和收到的顺序。
fn round(
    session: &NetSession,
    targets: [u64; 3],
) -> (Duration, Vec<PredictionId>, Vec<PredictionId>) {
    let first = Instant::now();
    let mut sent = Vec::new();
    for actor_id in targets {
        sent.push(
            session
                .send(SessionCmd::Attack {
                    actor_id,
                    seen: None,
                })
                .unwrap(),
        );
        std::thread::sleep(Duration::from_millis(400));
    }
    sent.push(session.send(SessionCmd::Respawn).unwrap());
    let mut got = Vec::new();
    let mut swings_done = None;
    while got.len() < sent.len() {
        assert!(
            first.elapsed() < Duration::from_secs(30),
            "回复不全 {got:?}"
        );
        for ev in session.poll_events() {
            let (prediction, unsent) = match ev {
                SessionEvent::CommandAck { prediction, .. } => (prediction, false),
                SessionEvent::CommandErr {
                    prediction,
                    failure,
                    ..
                } => (prediction, failure == CommandFailure::NotSent),
                _ => continue,
            };
            if !sent.contains(&prediction) {
                continue;
            }
            assert!(!unsent, "挥击被顶掉了");
            got.push(prediction);
            if got.len() == 3 {
                swings_done = Some(first.elapsed());
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    (swings_done.unwrap(), sent, got)
}

#[test]
fn swings_overlap_over_quic() {
    run(false);
}

#[test]
fn swings_overlap_over_tcp() {
    run(true);
}
