//! 真服务端加两个真客户端：一人挖硬方块时，另一人实时收到逐级加深的裂纹并在停手后清除。

use mw_net::{DigMark, Mode, NetSession, PlayerId, PlayerPose, RemoteConfig, SessionEvent, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::time::{Duration, Instant};

const ORIGIN: ChunkPos = ChunkPos::new(0, 0, 0);
const TARGET: [mw_world::Coord; 3] = [3, 1, 2];

fn make_save(dir: &std::path::Path, reg: &Registry) {
    let mut store = DirStore::create(dir, reg, WorldMeta::default()).unwrap();
    let stone = reg.lookup("base:stone").unwrap();
    let mut chunk = Chunk::default();
    for x in 0..8 {
        for z in 0..8 {
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    chunk.set(LocalPos::new(3, 1, 2), stone);
    store.put(ORIGIN, &chunk);
    store.flush().unwrap();
}

fn wait_dig(a: &NetSession, b: &NetSession, expected: &[(u64, DigMark)]) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut last = None;
    while Instant::now() < deadline {
        let _ = a.poll_events();
        for ev in b.poll_events() {
            if let SessionEvent::Dig(list) = ev {
                if list == expected {
                    return;
                }
                last = Some(list);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timeout waiting for remote dig {expected:?}, last={last:?}");
}

#[test]
fn two_clients_sync_mining_crack_stages_and_clear_on_stop() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("save");
    let cert = home.path().join("cert");
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let reg = std::sync::Arc::new(reg);
    make_save(&dir, &reg);

    let keys = [[51; 32], [52; 32]];
    let mut grants = AuthorityGrants::new();
    for (key, id) in keys.iter().zip(1u64..) {
        grants
            .grant(hash_ticket(key), PlayerId(id), 1, ORIGIN)
            .unwrap();
    }
    let bus = AuthorityService::open(AuthorityConfig::new(&dir, grants)).unwrap();
    let id = Identity::load_or_create(&cert).unwrap();
    let fp = id.fingerprint();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id))
        .unwrap()
        .with_authority(bus);
    let addr = server.local_addr();
    let task = rt.spawn(server.run());

    let cfg = |ticket| RemoteConfig {
        expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
        appearance_pack: None,
        addr,
        trust: Trust::Pinned(fp.clone()),
        ticket,
        mode: Mode::Tcp,
    };
    let a = NetSession::connect(cfg(keys[0]), reg.clone());
    let b = NetSession::connect(cfg(keys[1]), reg);
    let (mut spawn_a, mut spawn_b) = (None, None);

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && (spawn_a.is_none() || spawn_b.is_none()) {
        for ev in a.poll_events() {
            if let SessionEvent::Spawn { feet } = ev {
                spawn_a = Some(feet);
            }
        }
        for ev in b.poll_events() {
            if let SessionEvent::Spawn { feet } = ev {
                spawn_b = Some(feet);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let pose = |feet: [f64; 3]| PlayerPose {
        feet,
        ..Default::default()
    };
    a.set_pose(Some(pose(spawn_a.expect("spawn a"))));
    b.set_pose(Some(pose(spawn_b.expect("spawn b"))));

    let (mut seen_a, mut seen_b) = (false, false);
    let seen_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < seen_deadline && !(seen_a && seen_b) {
        for ev in a.poll_events() {
            if let SessionEvent::Presence { players, .. } = ev {
                seen_a |= players.iter().any(|p| p.id == 2);
            }
        }
        for ev in b.poll_events() {
            if let SessionEvent::Presence { players, .. } = ev {
                seen_b |= players.iter().any(|p| p.id == 1);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(seen_a && seen_b, "players must see each other");

    let stage2 = DigMark {
        space: None,
        cell: TARGET,
        stage: 2,
    };
    let stage6 = DigMark { stage: 6, ..stage2 };

    // 开始挖掘阶段 2。
    a.set_dig(Some(stage2));
    wait_dig(&a, &b, &[(1, stage2)]);

    // 裂纹加深到阶段 6。
    a.set_dig(Some(stage6));
    wait_dig(&a, &b, &[(1, stage6)]);

    // 停手后裂纹清空。
    a.set_dig(None);
    wait_dig(&a, &b, &[]);

    drop(a);
    drop(b);
    task.abort();
}
