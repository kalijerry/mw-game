//! 两个真实会话经不同传输互聊、互见，覆盖重复命令及传送后重新等待碰撞区块。

use mw_net::{Mode, NetSession, OpId, PlayerId, PlayerPose, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::{
    fmt::Write,
    sync::Arc,
    time::{Duration, Instant},
};
mod death_notice;
mod wait_for_peer_ops;

fn ticket_hex(id: u8) -> String {
    let mut key = String::new();
    for byte in hash_ticket(&[id; 32]) {
        write!(key, "{byte:02x}").unwrap();
    }
    key
}

#[derive(Default)]
struct Seen {
    lines: Vec<(PlayerId, String)>,
    feedback: Vec<bool>,
}

impl Seen {
    fn read(&mut self, session: &NetSession) {
        for event in session.poll_events() {
            match event {
                SessionEvent::ChatMessage { sender, text, .. } => self.lines.push((sender, text)),
                SessionEvent::ServerCommandResult { ok, .. } => self.feedback.push(ok),
                _ => {}
            }
        }
    }
}

struct Room {
    duplicate: LiveClient,
    auth: Arc<AuthorityService>,
    registry: Arc<Registry>,
    stone: BlockId,
    task: tokio::task::AbortHandle,
    rt: tokio::runtime::Runtime,
    _home: tempfile::TempDir,
}

fn pair() -> (NetSession, NetSession, Room) {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut molten = BlockDef::solid("base:lava", 3);
    (molten.solid, molten.liquid) = (false, true);
    let lava = registry.register(molten).unwrap();
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(2, 1, 3), stone);
    chunk.set(LocalPos::new(10, 1, 3), stone);
    for x in 6..9 {
        for z in 6..9 {
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    for x in 12..16 {
        for z in 12..16 {
            chunk.set(LocalPos::new(x, 0, z), stone);
            chunk.set(LocalPos::new(x, 1, z), lava);
        }
    }
    let mut store = DirStore::create(root.join("save"), &registry, WorldMeta::default()).unwrap();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush().unwrap();
    drop(store);
    let access = format!(
        "revision 1\n{} 7 1 0 0 0\n{} 8 1 0 0 0\nallow 7 setblock\nallow 7 tp\nallow 7 give\nname 7 林间\nname 8 岩石\n",
        ticket_hex(7),
        ticket_hex(8)
    );
    std::fs::write(root.join("access"), access).unwrap();
    let (_, grants) = AuthorityGrants::from_access_file(&root.join("access")).unwrap();
    let auth = AuthorityService::open(AuthorityConfig::new(root.join("save"), grants)).unwrap();
    let id = Identity::load_or_create(&root.join("id")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind(
            "127.0.0.1:0".parse().unwrap(),
            Mode::Auto,
            &id,
        ))
        .unwrap()
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let task = rt.spawn(server.run());
    let registry = Arc::new(registry);
    let join = |ticket, mode| {
        NetSession::connect(
            RemoteConfig {
                expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
                appearance_pack: None,
                addr,
                mode,
                ticket: [ticket; 32],
                trust: Trust::Pinned(id.fingerprint()),
            },
            registry.clone(),
        )
    };
    let a = join(7, Mode::Quic);
    let b = join(8, Mode::Tcp);
    let duplicate = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), [7; 32]);
    let room = Room {
        duplicate,
        auth,
        registry,
        stone,
        task: task.abort_handle(),
        rt,
        _home: home,
    };
    (a, b, room)
}

#[test]
fn two_clients_exchange_chat_and_commands_remain_private() {
    let (a, b, room) = pair();
    report_spawn(&a, 0.5);
    report_spawn(&b, 0.2);
    a.send_chat("山脚见");
    b.send_chat("好");
    let cmd = "/setblock 3 1 1 stone";
    a.send_server_command(cmd);
    b.send_server_command("/setblock 5 1 1 stone");
    let (mut a_seen, mut b_seen) = (Seen::default(), Seen::default());
    wait_for("两端的聊天与指令结果", || {
        a_seen.read(&a);
        b_seen.read(&b);
        a_seen.lines.len() >= 2
            && b_seen.lines.len() >= 2
            && !a_seen.feedback.is_empty()
            && !b_seen.feedback.is_empty()
    });
    assert_eq!(a_seen.lines, b_seen.lines);
    assert_eq!(a_seen.lines.len(), 2);
    assert!(a_seen.lines.contains(&(PlayerId(7), "山脚见".into())));
    assert!(a_seen.lines.contains(&(PlayerId(8), "好".into())));
    assert_eq!(a_seen.feedback, vec![true]);
    assert_eq!(b_seen.feedback, vec![false]);
    assert_eq!(room.auth.placements().unwrap(), 1);
    room.rt.block_on(async {
        let duplicate = &room.duplicate;
        let spawn = duplicate.fetch_spawn(Mode::Tcp).await.unwrap();
        assert_eq!(spawn.server_commands, OpId(1));
        duplicate
            .submit_server_command(Mode::Tcp, spawn.server_commands, cmd)
            .await
            .unwrap();
        let (_, _, view) = duplicate
            .fetch_scene(
                Mode::Tcp,
                OpId(100),
                ChunkPos::new(0, 0, 0),
                None,
                &*room.registry,
                None,
            )
            .await
            .unwrap();
        assert_eq!(view.scene().chunk.get(LocalPos::new(3, 1, 1)), room.stone);
        assert_eq!(
            view.scene().chunk.get(LocalPos::new(5, 1, 1)),
            mw_world::AIR
        );
    });
    assert_eq!(room.auth.placements().unwrap(), 1);
    a.disconnect();
    b.disconnect();
    room.task.abort();
}

fn wait_for(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !check() {
        assert!(Instant::now() < deadline, "等待超时：{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn report_spawn(session: &NetSession, yaw: f32) -> PlayerPose {
    let mut feet = None;
    let mut loaded = false;
    wait_for("入场位置及碰撞区块", || {
        for event in session.poll_events() {
            match event {
                SessionEvent::Spawn { feet: pos } => feet = Some(pos),
                SessionEvent::ChunkUpdated { pos, .. } => loaded |= pos == ChunkPos::new(0, 0, 0),
                _ => {}
            }
        }
        feet.is_some() && loaded
    });
    let pose = PlayerPose {
        feet: feet.unwrap(),
        yaw,
        pitch: 0.25,
        aboard: None,
        lift: None,
        crouching: false,
        prone: false,
        swinging: false,
        hand: Default::default(),
    };
    assert_eq!(pose.feet, [2.5, 2., 3.5]);
    session.set_pose(Some(pose));
    pose
}
