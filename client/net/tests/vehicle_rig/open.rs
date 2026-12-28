//! 开服务端、写存档、让两个客户端进场；中间可以夹一条慢线路。
use super::{chunks, terrain, trunk_bytes, Client, Stage, FLOOR};
use glam::Vec3;
use mw_net::{Mode, PlayerId, RemoteChunkSource, RemoteConfig, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm},
    identity::Identity,
    netsim, Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_runtime::actors_save::{encode_actor_names, ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN};
use mw_runtime::{ActorBook, ActorPose, ActorSpec, NameTable, Residency, Writer};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_scene::voxel::models::Models;
use mw_world::Coord;
use std::time::{Duration, Instant};

pub const MOUNT: &str = "base:mount";

/// 只有一只坐骑的生物存档。
fn saddled(pos_mm: [Coord; 3]) -> [(&'static str, Vec<u8>); 2] {
    let names = NameTable::from_names(vec![MOUNT.to_owned()]).unwrap();
    let spec = ActorSpec {
        half_width_mm: 450,
        height_mm: 1_100,
        speed_mm_s: 0,
        residency: Residency::Persistent,
    };
    let pose = ActorPose {
        pos_mm,
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let mut book = ActorBook::new();
    let id = book.spawn(names.handle(MOUNT).unwrap(), spec, pose, 0);
    book.set_next_turn_ms(id, u64::MAX);
    let mut raw = Writer::new();
    book.encode(&mut raw);
    [
        (ACTORS_DOMAIN, raw.finish()),
        (ACTOR_NAMES_DOMAIN, encode_actor_names(&names)),
    ]
}

impl Stage {
    pub fn open(mode: Mode, line: Option<netsim::Line>) -> Self {
        Self::open_with(mode, line, None)
    }

    /// 存档里先在 `mount`（毫米）站一只上好鞍的坐骑。
    pub fn open_with(mode: Mode, line: Option<netsim::Line>, mount: Option<[Coord; 3]>) -> Self {
        Self::open_map(
            mode,
            line,
            mount,
            terrain,
            Vec::new(),
            [12, i64::from(FLOOR), 9],
        )
    }

    pub fn open_map(
        mode: Mode,
        line: Option<netsim::Line>,
        mount: Option<[Coord; 3]>,
        terrain: impl FnOnce(
            &mw_world::Registry,
        ) -> std::collections::BTreeMap<mw_world::ChunkPos, mw_world::Chunk>,
        packs: Vec<mw_runtime::PackManifest>,
        spawn: [Coord; 3],
    ) -> Self {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("live");
        let probe = RemoteChunkSource::pair().0;
        let blocks = VoxelGame::open_remote(
            &Models::default(),
            probe,
            Vec3::ZERO,
            Default::default(),
            PackConfig::default(),
        )
        .unwrap();
        let meta = WorldMeta {
            spawn: Some(spawn),
            ..WorldMeta::default()
        };
        let mut store = DirStore::create_generational(&dir, blocks.registry(), meta).unwrap();
        store.begin_batch();
        for (pos, chunk) in &terrain(blocks.registry()) {
            store.put(*pos, chunk);
        }
        store.write_state("chests", &trunk_bytes()).unwrap();
        for (name, bytes) in mount.map(saddled).into_iter().flatten() {
            store.write_state(name, &bytes).unwrap();
        }
        store.flush().unwrap();
        drop(store);

        let mut grants = AuthorityGrants::new();
        let keys = [[31; 32], [32; 32]];
        for (key, id) in keys.iter().zip(1..) {
            for c in chunks() {
                grants.grant(hash_ticket(key), PlayerId(id), 1, c).unwrap();
            }
        }
        for id in 1..=2 {
            grants.grant_commands(PlayerId(id), [CommandPerm::Give]);
        }
        let mut cfg = AuthorityConfig::new(&dir, grants);
        cfg.packs = packs;
        let bus = AuthorityService::open(cfg).unwrap();
        let id = Identity::load_or_create(&home.path().join("cert")).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let server = rt
            .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), mode, &id))
            .unwrap()
            .with_authority(bus.clone());
        let real = server.local_addr();
        rt.spawn(server.run());
        let proxy = line.map(|line| {
            rt.block_on(async {
                let tcp = mode == Mode::Tcp;
                let made = if tcp {
                    netsim::tcp(real, line).await
                } else {
                    netsim::udp(real, line).await
                };
                made.unwrap()
            })
        });
        let addr = proxy.as_ref().map_or(real, |p| p.addr);
        let all = keys.map(|ticket| {
            Client::join(RemoteConfig {
                expected_packs: bus.requirements().clone(),
                appearance_pack: None,
                addr,
                trust: Trust::Pinned(id.fingerprint()),
                ticket,
                mode,
            })
        });
        Self {
            bus,
            all,
            last: Instant::now(),
            due: Duration::ZERO,
            keep: Box::new((home, rt, proxy)),
        }
    }
}
