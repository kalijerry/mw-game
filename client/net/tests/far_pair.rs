//! 一个服务端、两个客户端都站在世界尽头：互相看见、挖掉的方块对方看得到、箱子内容一致，
//! 断线再进还在原地（#2477）。同一串操作在原点也做一遍，两处用同一套断言。

use mw_net::{
    Mode, NetSession, PlayerId, PlayerPose, RemoteConfig, SessionCmd, SessionEvent, Trust,
};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Coord, LocalPos, Registry, AIR};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

/// 水平上限前一亿格。
const EDGE: Coord = 99_900_000_000;
const PAST_32_BITS: Coord = (1 << 31) + 4096;
const KEYS: [[u8; 32]; 2] = [[41; 32], [42; 32]];

/// 第四版旧档由两人同时读取，第五版回包仅在有合成配方时追加槽位掩码。
/// 普通箱子两版布局相同，格 0 为 8 个 `cobble`，格 1 为空。
fn one_chest(at: BlockPos, version: u8) -> Vec<u8> {
    let mut out = vec![version];
    out.extend(1u32.to_le_bytes());
    mw_world::put_pos(&mut out, at);
    out.extend(2u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(6u16.to_le_bytes());
    out.extend(b"cobble");
    out.extend(8u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

struct Client {
    session: NetSession,
    chunks: BTreeMap<ChunkPos, Chunk>,
    spawn: Option<[f64; 3]>,
    others: Vec<(u64, [f64; 3])>,
    chest: Option<Option<Vec<u8>>>,
}

impl Client {
    fn join(cfg: RemoteConfig, blocks: &Arc<Registry>, chunk: ChunkPos) -> Self {
        let session = NetSession::connect(cfg, blocks.clone());
        session.set_loaded_chunks(vec![chunk]);
        Self {
            session,
            chunks: BTreeMap::new(),
            spawn: None,
            others: Vec::new(),
            chest: None,
        }
    }

    fn poll(&mut self) {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => {
                    self.spawn = Some(feet);
                    self.stand(feet);
                }
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    self.chunks.insert(pos, chunk);
                }
                SessionEvent::Presence { players, .. } => {
                    self.others = players.iter().map(|p| (p.id, p.pose.feet)).collect();
                }
                SessionEvent::ChestContents { data, .. } => self.chest = Some(data),
                SessionEvent::ChestQueryFailed { pos, .. } => panic!("箱子查不到：{pos:?}"),
                _ => {}
            }
        }
    }

    fn stand(&self, feet: [f64; 3]) {
        self.session.set_pose(Some(PlayerPose {
            feet,
            ..Default::default()
        }));
    }

    fn block(&self, at: BlockPos) -> Option<mw_world::BlockId> {
        Some(self.chunks.get(&at.chunk())?.get(at.local()))
    }
}

struct Stage {
    auth: Arc<AuthorityService>,
    all: [Client; 2],
}

impl Stage {
    fn until(&mut self, what: &str, mut done: impl FnMut(&[Client; 2]) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.all.iter_mut().for_each(Client::poll);
            if done(&self.all) {
                return;
            }
            assert!(Instant::now() < deadline, "等待超时：{what}");
            self.auth.tick().unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn play_at(x: Coord, z: Coord) {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("live");
    let corner = BlockPos::new(x, 0, z).chunk().origin();
    let at = |dx: Coord, y: Coord, dz: Coord| BlockPos::new(corner.x + dx, y, corner.z + dz);
    let (chest, dug) = (at(4, 1, 8), at(9, 0, 9));
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([corner.x + 7, 1, corner.z + 7]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create(&dir, &blocks, meta).unwrap();
    let mut floor = Chunk::default();
    for dx in 0..16 {
        for dz in 0..16 {
            floor.set(LocalPos::new(dx, 0, dz), stone);
        }
    }
    store.put(corner.chunk(), &floor);
    store.write_state("chests", &one_chest(chest, 4)).unwrap();
    store.flush().unwrap();
    drop(store);

    let mut grants = AuthorityGrants::new();
    for (key, id) in KEYS.iter().zip(1..) {
        let ticket = hash_ticket(key);
        grants
            .grant(ticket, PlayerId(id), 1, corner.chunk())
            .unwrap();
    }
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants)).unwrap();
    let id = Identity::load_or_create(&home.path().join("cert")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id))
        .unwrap()
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let task = rt.spawn(server.run());
    let blocks = Arc::new(blocks);
    let join = |ticket| {
        let cfg = RemoteConfig {
            expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
            appearance_pack: None,
            addr,
            trust: Trust::Pinned(id.fingerprint()),
            ticket,
            mode: Mode::Tcp,
        };
        Client::join(cfg, &blocks, corner.chunk())
    };

    let mut s = Stage {
        auth,
        all: KEYS.map(join),
    };
    s.until("两人进场、收到地面", |all| {
        all.iter()
            .all(|c| c.spawn.is_some() && c.block(dug) == Some(stone))
    });
    for c in &s.all {
        let [px, _, pz] = c.spawn.unwrap();
        assert_eq!(
            [px - corner.x as f64, pz - corner.z as f64],
            [7.5, 7.5],
            "出生点"
        );
    }

    // 甲走开一格，乙看到的位置要精确到同一点。
    let feet = [corner.x as f64 + 8.25, 1.0, corner.z as f64 + 7.75];
    s.all[0].stand(feet);
    s.until("乙看见甲走到新位置", |all| {
        all[1].others == [(1, feet)]
    });

    s.all[0].session.send(SessionCmd::BreakBlock {
        pos: [dug.x, dug.y, dug.z],
    });
    s.until("两人都看到方块没了", |all| {
        all.iter().all(|c| c.block(dug) == Some(AIR))
    });

    for c in &s.all {
        c.session.query_chest([chest.x, chest.y, chest.z]);
    }
    s.until("两人都看到箱子", |all| {
        all.iter().all(|c| c.chest.is_some())
    });
    for c in &s.all {
        assert_eq!(c.chest, Some(Some(one_chest(chest, 5))));
    }

    s.all[0].session.disconnect();
    s.until("乙看见甲离线", |all| all[1].others.is_empty());
    s.all[0] = join(KEYS[0]);
    s.until("甲回到离开的地方，坑还在", |all| {
        all[0].spawn == Some(feet) && all[0].block(dug) == Some(AIR) && all[1].others == [(1, feet)]
    });
    s.all.iter().for_each(|c| c.session.disconnect());
    task.abort();
}

#[test]
fn two_players_share_the_origin() {
    play_at(0, 0);
}

#[test]
fn two_players_share_a_place_past_32_bits() {
    play_at(1_000_000, -1_000_000);
    play_at(2_000_000_000, -2_000_000_000);
    play_at(PAST_32_BITS, -PAST_32_BITS);
}

#[test]
fn two_players_share_the_edge_of_the_world() {
    play_at(EDGE, -EDGE);
    play_at(-EDGE, EDGE);
}
