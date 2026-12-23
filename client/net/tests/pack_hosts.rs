//! 固定输入建出新世界，真实服务端两次启动，独立断言每次装配的依赖顺序。
use mw_network::{
    authority::{
        create_world_with, hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient, NewWorldSpec,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_save::{ChunkStore, DirStore};
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct Pending;
impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!("这个测试用不到区块")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 联机客户端按这份启用清单装出来的依赖清单和方块表。
fn client(packs: PackConfig) -> VoxelGame {
    VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Pending),
        glam::Vec3::ZERO,
        Default::default(),
        packs,
    )
    .unwrap()
}

#[test]
fn the_server_opens_the_same_order_and_the_client_reads_the_scene() {
    let home = tempfile::tempdir().unwrap();
    let key = [17; 32];
    let pos = ChunkPos::new(0, 0, 0);
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&key), PlayerId(7), 1, pos)
        .unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let identity = Identity::load_or_create(&home.path().join("cert")).unwrap();
    for (index, expected) in [
        vec![],
        vec!["farm", "husbandry"],
        vec![
            "blocks",
            "combat",
            "economy",
            "endgame",
            "fluidfield",
            "logistics",
            "machine",
            "magic",
            "power",
            "structure",
            "vault",
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let config =
            || PackConfig::from_flags(index == 2, index == 2, index == 1, index == 1, index == 2);
        let dir = home.path().join(format!("world-{index}"));
        let ids = config().enabled_ids().into_iter().map(Into::into).collect();
        let spec = NewWorldSpec {
            packs: Some(ids),
            ..NewWorldSpec::new(7)
        };
        create_world_with(&dir, &spec).unwrap();
        let local = client(config());
        let ordered: Vec<_> = local.pack_plan().ordered.iter().map(|p| p.id).collect();
        assert_eq!(ordered, expected);
        let requirements = local.pack_requirements().clone();
        let plan = local.pack_plan().clone();
        let blocks = local.registry_arc();
        drop(local);
        let mut store = DirStore::open(&dir, &*blocks).unwrap();
        store.put(pos, &Chunk::default());
        store.flush().unwrap();
        drop(store);
        let saved = mw_save::read_world_meta(&dir).unwrap().records;
        let mut cfg = AuthorityConfig::from_saved(&dir, grants.clone());
        cfg.packs.reverse();
        let host = AuthorityService::open(cfg.clone()).unwrap();
        assert_eq!(host.requirements(), &requirements);
        let config = mw_play::pack_config_from_requirements(host.requirements()).unwrap();
        assert_eq!(mw_play::resolve_pack_plan(&config).unwrap(), plan);
        assert!(host.dormant_packs().is_empty());
        let server = runtime
            .block_on(Server::bind(
                "127.0.0.1:0".parse().unwrap(),
                Mode::Tcp,
                &identity,
            ))
            .unwrap()
            .with_authority(host.clone());
        let client = LiveClient::new(
            server.local_addr(),
            Trust::Pinned(identity.fingerprint()),
            key,
        );
        let stop = server.shutdown_handle();
        let task = runtime.spawn(server.run());
        let (_, advertised) = runtime
            .block_on(client.fetch_requirements(Mode::Tcp, Some("local-look")))
            .unwrap();
        assert_eq!(advertised, requirements);
        let (_, reply) = runtime
            .block_on(client.handshake_packs(Mode::Tcp, &requirements, Some("local-look")))
            .unwrap();
        assert_eq!(
            reply.verify_for_entry(&requirements).unwrap(),
            &requirements
        );
        runtime
            .block_on(client.fetch_scene(Mode::Tcp, OpId(100), pos, None, &*blocks, None))
            .unwrap();
        stop.trigger();
        runtime.block_on(task).unwrap().unwrap();
        host.tick().unwrap();
        host.save_at_boundary(&dir).unwrap();
        drop(host);
        let again = AuthorityService::open(cfg).unwrap();
        assert_eq!(again.requirements(), &requirements);
        drop(again);
        let after = mw_save::read_world_meta(&dir).unwrap().records;
        for key in ["packs", "packs.active", "profile"] {
            assert_eq!(after.get(key), saved.get(key), "{key}");
        }
    }
}
