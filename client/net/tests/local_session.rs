//! 不开端口也能进世界：客户端直接连本进程里的权威服务，挖一格要能收到确认和新区块。

mod terrain_retry;
use mw_net::{
    LocalConfig, NetSession, PackRequirements, PlayerId, RemoteChunkSource, SessionCmd,
    SessionEvent, SessionState, Transport, ENGINE_VERSION,
};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, ChunkSource, LocalPos, Registry, AIR};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const TICKET: [u8; 32] = [7; 32];

struct Rig {
    _home: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    blocks: Arc<Registry>,
    grants: AuthorityGrants,
}

fn rig() -> Rig {
    rig_with(&[])
}

fn rig_with(extra: &[ChunkPos]) -> Rig {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("world");
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create(&dir, &blocks, WorldMeta::default()).unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    store.put(HOME, &floor);
    let mut grants = AuthorityGrants::new();
    for &pos in extra {
        store.put(pos, &Chunk::default());
        grants
            .grant(hash_ticket(&TICKET), PlayerId(1), 1, pos)
            .unwrap();
    }
    store.flush().unwrap();
    drop(store);
    grants
        .grant(hash_ticket(&TICKET), PlayerId(1), 1, HOME)
        .unwrap();
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants.clone())).unwrap();
    Rig {
        _home: home,
        auth,
        blocks: Arc::new(blocks),
        grants,
    }
}

fn join(rig: &Rig, ticket: [u8; 32]) -> NetSession {
    let cfg = LocalConfig {
        service: rig.auth.clone(),
        ticket,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
    };
    let (source, wanted) = RemoteChunkSource::pair();
    NetSession::connect_local(cfg, rig.blocks.clone(), source, wanted)
}

/// 收事件直到 `done` 说够了；超时即失败，并列出收到过什么。
fn wait(session: &NetSession, what: &str, mut done: impl FnMut(&SessionEvent) -> bool) {
    let start = Instant::now();
    let mut seen = Vec::new();
    while start.elapsed() < Duration::from_secs(10) {
        for event in session.poll_events() {
            if done(&event) {
                return;
            }
            seen.push(format!("{event:.0?}").chars().take(120).collect::<String>());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("没等到{what}，收到：{seen:#?}");
}

#[test]
fn joins_and_digs_without_opening_a_port() {
    let rig = rig();
    let session = join(&rig, TICKET);
    wait(&session, "进程内连接", |e| {
        matches!(
            e,
            SessionEvent::StateChanged(SessionState::Connected {
                transport: Transport::Local,
                ..
            })
        )
    });
    session.set_loaded_chunks(vec![HOME]);
    let sent = session.send(SessionCmd::BreakBlock { pos: [1, 0, 1] });
    let (mut acked, mut gone) = (false, false);
    wait(&session, "挖掉的方块", |e| {
        match e {
            SessionEvent::CommandAck { prediction, .. } => acked |= Some(*prediction) == sent,
            SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == HOME => {
                gone |= chunk.get(LocalPos::new(1, 0, 1)) == AIR;
            }
            _ => {}
        }
        acked && gone
    });
}

#[test]
fn an_unknown_ticket_gets_no_world() {
    let rig = rig();
    let session = join(&rig, [9; 32]);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(1) {
        for event in session.poll_events() {
            assert!(
                !matches!(
                    event,
                    SessionEvent::Spawn { .. }
                        | SessionEvent::ChunkUpdated { .. }
                        | SessionEvent::StateChanged(SessionState::Connected { .. })
                ),
                "没登记的票据进了世界：{event:?}"
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn chunk_burst_spans_frames_and_survives_partial_loaded_reports() {
    let mut wanted = std::collections::BTreeSet::new();
    for x in -5..=5 {
        for y in 1..=5 {
            for z in -5..=5 {
                wanted.insert(ChunkPos::new(x, y, z));
            }
        }
    }
    let rig = rig_with(&wanted.iter().copied().collect::<Vec<_>>());
    let session = join(&rig, TICKET);
    wait(&session, "入场", |event| {
        matches!(event, SessionEvent::Spawn { .. })
    });
    let source = session.chunk_source();
    for &pos in &wanted {
        source.try_generate(pos);
    }
    let timeout = Duration::from_secs(15);
    let deadline = Instant::now() + timeout;
    while session.chunk_stats().received < wanted.len() as u64 {
        assert!(Instant::now() < deadline, "{:?}", session.chunk_stats());
        std::thread::sleep(Duration::from_millis(5));
    }
    // 下载完成后等待会话线程把结果交给主线程，再模拟两帧之间上报部分驻留集合。
    session.sync_wildlife_now().recv_timeout(timeout).unwrap();
    // 先把尚待主线程接收的区块计入后台驻留集合，过早确认它们会导致下一份清单误撤权。
    session.set_loaded_chunks(vec![HOME]);
    session.sync_wildlife_now().recv_timeout(timeout).unwrap();
    let mut loaded = vec![HOME];
    for turn in 0..2 {
        let batch = session.poll_frame_events();
        assert!(batch.len() <= 512);
        for event in batch {
            match event {
                SessionEvent::ChunkUpdated { pos, .. } if wanted.remove(&pos) => loaded.push(pos),
                SessionEvent::ChunkRevoked { pos } => panic!("不应撤回 {pos:?}"),
                _ => {}
            }
        }
        if turn == 0 {
            assert!(loaded.len() > 1 && !wanted.is_empty());
            session.set_loaded_chunks(loaded.clone());
            session.sync_wildlife_now().recv_timeout(timeout).unwrap();
        }
    }
    assert!(wanted.is_empty(), "未交付的区块数 {}", wanted.len());

    // 整片场景离场时，先停下旧位置的交互，再分帧撤销，断线通知在最后。
    session.disconnect();
    let mut clearing = false;
    let deadline = Instant::now() + timeout;
    let mut remaining: std::collections::BTreeSet<_> = loaded.into_iter().collect();
    remaining.remove(&HOME);
    while Instant::now() < deadline {
        let batch = session.poll_frame_events();
        assert!(batch.len() <= 512);
        for event in batch {
            match event {
                SessionEvent::SceneClearing => clearing = true,
                SessionEvent::ChunkRevoked { pos } => {
                    assert!(clearing);
                    remaining.remove(&pos);
                }
                SessionEvent::StateChanged(SessionState::Disconnected { .. }) => {
                    assert!(remaining.is_empty());
                    return;
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("未收到断线通知");
}

#[test]
fn blocked_fall_redelivers_unchanged_ground_across_a_chunk_corner() {
    use mw_net::PlayerPose;
    use mw_network::authority::PullRule;
    use std::collections::BTreeMap;

    let neighbors = [
        ChunkPos::new(-1, 0, 0),
        ChunkPos::new(0, 0, -1),
        ChunkPos::new(-1, 0, -1),
    ];
    let rig = rig_with(&neighbors);
    let session = join(&rig, TICKET);
    assert!(session.set_virtual_clock(true));
    let mut old = BTreeMap::new();
    let mut spawn = None;
    wait(&session, "区块角上的四份基线", |event| {
        match event {
            SessionEvent::Spawn { feet } => {
                spawn = Some(*feet);
                for pos in neighbors.into_iter().chain([HOME]) {
                    session.chunk_source().try_generate(pos);
                }
            }
            SessionEvent::ChunkUpdated { pos, revision, .. } => {
                old.insert(*pos, *revision);
            }
            _ => {}
        }
        spawn.is_some() && old.contains_key(&HOME) && neighbors.iter().all(|p| old.contains_key(p))
    });
    session.set_loaded_chunks(old.keys().copied().collect());
    let send = |feet| {
        session.advance_virtual_clock(50);
        session.set_pose(Some(PlayerPose {
            feet,
            ..Default::default()
        }));
        session.flush_presence();
    };
    let corner = [0.125, 1.0, 0.125];
    for feet in [spawn.unwrap(), corner] {
        send(feet);
        wait(&session, "服务端确认脚底", |event| {
            matches!(event, SessionEvent::Presence { own, settled, .. }
                if own.feet == feet && settled.0 > 0)
        });
    }

    // 贴着区块角尝试下落 5 厘米。世界没有改块，差量查询不会再交付同版本。
    send([corner[0], 0.95, corner[2]]);
    let mut blocked = false;
    wait(&session, "碰撞回退后重交四个区块", |event| {
        match event {
            SessionEvent::Presence {
                why: Some(why),
                correction: Some(c),
                ..
            } => {
                assert_eq!(why.rule, PullRule::Blocked);
                assert_eq!(c.pose.feet, corner);
                blocked = true;
            }
            SessionEvent::ChunkUpdated { pos, revision, .. } if blocked => {
                assert_eq!(old.remove(pos), Some(*revision));
            }
            _ => {}
        }
        blocked && old.is_empty()
    });
}
