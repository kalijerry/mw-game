//! 服务端建出的新世界按固定清单核对（#3349）。清单抄自删改前旧单机建同样世界的结果。

use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, NewWorldSpec,
};
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::collections::BTreeSet;
use std::path::Path;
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

/// 联机客户端按这组玩法包认得的方块名（保留登记顺序，供核对编号一致）。
fn client_blocks(packs: PackConfig) -> Vec<String> {
    let game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Pending),
        glam::Vec3::ZERO,
        Default::default(),
        packs,
    )
    .unwrap();
    let registry = game.registry_arc();
    (0..registry.len() as u32)
        .map(|i| {
            registry
                .def(BlockId(i))
                .expect("client block id should exist")
                .name
                .clone()
        })
        .collect()
}

/// 一组玩法开关和它应当记进存档的内容。
struct Choice {
    flags: [bool; 5],
    /// 存档记下的启用包。
    packs: &'static str,
    /// 世界类型记录里的包。
    profile_packs: &'static str,
    /// 这组开关下要建的地图：预设、出生点、地形覆盖。
    maps: &'static [(&'static str, [i64; 3], &'static str)],
}

const STANDARD: &str = mw_worldgen::versioning::DEFAULT_PRESET;
const FLAT: &str = mw_worldgen::FLAT_PRESET;
const EXPEDITION: &str = mw_play::EXPEDITION_PRESET;
const ORIGIN: [i64; 3] = [0, 64, 0];

const CHOICES: [Choice; 4] = [
    Choice {
        flags: [true, true, true, true, true],
        packs: "blocks,combat,economy,endgame,farm,fluidfield,husbandry,logistics,machine,magic,power,structure,vault",
        profile_packs: "combat,economy,factory,farm,husbandry,vault",
        maps: &[
            (STANDARD, [148, 65, -93], "1001 176 -65\n1000 148 -153\n2000 160 -81\n2001 148 -115\n2002 178 -93\n"),
            (FLAT, ORIGIN, ""),
            (EXPEDITION, ORIGIN, ""),
        ],
    },
    Choice {
        flags: [false, false, false, false, false],
        packs: "",
        profile_packs: "",
        // 固定地图的方块随工厂内容走，关掉工厂就不建。
        maps: &[
            (STANDARD, [-124, 66, 0], "0 384 0\n1001 -164 0\n1000 -124 60\n2000 -142 0\n2001 -109 -15\n2002 -124 30\n"),
            (FLAT, ORIGIN, ""),
        ],
    },
    Choice {
        flags: [true, false, true, false, false],
        packs: "blocks,endgame,farm,fluidfield,logistics,machine,magic,power,structure",
        profile_packs: "factory,farm",
        maps: &[
            (STANDARD, [160, 72, 215], "1001 188 187\n1000 202 257\n2000 160 197\n2001 175 230\n2002 139 194\n"),
            (FLAT, ORIGIN, ""),
            (EXPEDITION, ORIGIN, ""),
        ],
    },
    Choice {
        flags: [false, false, true, true, true],
        packs: "combat,economy,farm,husbandry",
        profile_packs: "combat,economy,farm,husbandry",
        maps: &[
            (STANDARD, [-63, 71, 151], "1001 -91 179\n1000 -105 109\n2000 -51 163\n2001 -78 136\n2002 -42 130\n"),
            (FLAT, ORIGIN, ""),
        ],
    },
];

/// 启用清单只比包名，版本号另有包清单的测试管。
fn pack_ids(record: &str) -> String {
    let ids: Vec<_> = record
        .split(',')
        .filter_map(|p| p.split('@').next())
        .collect();
    ids.join(",")
}

/// 建出来的世界服务端能按存档里的启用清单开起来。
fn serve(dir: &Path, [x, y, z]: [i64; 3]) {
    let at = |v: i64| mw_world::from_i64(v).unwrap();
    let chunk = BlockPos::new(at(x), at(y), at(z)).chunk();
    let grants = AuthorityGrants::for_owner(&[7; 32], "player", [chunk].into()).unwrap();
    AuthorityService::open(AuthorityConfig::from_saved(dir, grants))
        .unwrap()
        .close();
}

/// 不认识的预设和没编进来的玩法包要报错，不能建出半个世界。
#[test]
fn unknown_choices_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    for spec in [
        NewWorldSpec {
            preset: "no-such-preset".into(),
            ..NewWorldSpec::new(1)
        },
        NewWorldSpec {
            packs: Some(vec!["no-such-pack".into()]),
            ..NewWorldSpec::new(1)
        },
        NewWorldSpec {
            packs: Some(vec!["vault".into()]),
            ..NewWorldSpec::new(1)
        },
    ] {
        let dir = tmp.path().join("w");
        assert!(create_world_with(&dir, &spec).is_err(), "{spec:?}");
        assert!(!dir.join("world.txt").exists(), "{spec:?}");
    }
}

#[test]
fn every_choice_writes_the_expected_world() {
    let tmp = tempfile::tempdir().unwrap();
    let mut n = 0;
    for choice in &CHOICES {
        let [factory, vault, farm, husbandry, combat] = choice.flags;
        let config = || PackConfig::from_flags(factory, vault, farm, husbandry, combat);
        let known = client_blocks(config());
        for &(preset, spawn, overrides) in choice.maps {
            n += 1;
            // 两种世界类型轮着来。
            let (profile, kind, sim) = if n % 2 == 0 {
                (WorldProfile::test(), "base:test", "test")
            } else {
                (WorldProfile::stable(), "base:stable", "stable")
            };
            let dir = tmp.path().join(format!("world-{n}"));
            let seed = 1000 + n;
            let spec = NewWorldSpec {
                preset: preset.into(),
                profile,
                packs: Some(config().enabled_ids().into_iter().map(Into::into).collect()),
                ..NewWorldSpec::new(seed)
            };
            create_world_with(&dir, &spec).unwrap();
            let meta = mw_save::read_world_meta(&dir).unwrap();
            let case = format!("{preset} {}", choice.packs);
            assert_eq!((meta.seed, meta.spawn), (seed, Some(spawn)), "{case}");
            let keys: Vec<_> = meta.records.keys().map(String::as_str).collect();
            let expected = [
                "generator.preset",
                "generator.version",
                "overrides",
                "packs",
                "packs.active",
                "profile",
            ];
            assert_eq!(keys, expected, "{case}");
            let record = |key: &str| meta.records[key].as_str();
            assert_eq!(record("generator.preset"), preset, "{case}");
            assert_eq!(record("generator.version"), "1", "{case}");
            assert_eq!(record("overrides"), overrides, "{case}");
            assert_eq!(pack_ids(record("packs")), choice.packs, "{case}");
            assert_eq!(pack_ids(record("packs.active")), choice.packs, "{case}");
            let world_kind = format!("{kind} sim={sim} packs={}", choice.profile_packs);
            assert_eq!(record("profile"), world_kind, "{case}");
            let saved: BTreeSet<String> = meta.names.names().iter().cloned().collect();
            let lost: Vec<_> = known.iter().filter(|n| !saved.contains(*n)).collect();
            assert!(lost.is_empty(), "{case} missing {lost:?}");
            // 全量默认包建出的新世界须与客户端方块编号逐项一致，进程内直传才可零拷贝共享。
            if choice.flags == [true, true, true, true, true] {
                let server = meta.names.names();
                let diff = server.iter().zip(&known).position(|(s, c)| s != c);
                assert!(
                    diff.is_none() && server.len() == known.len(),
                    "{case} block order mismatch at {diff:?}: srv_len={} cli_len={}",
                    server.len(),
                    known.len()
                );
            }
            serve(&dir, spawn);
        }
    }
}

#[test]
fn creative_world_records_gamemode_and_admits_in_creative() {
    use mw_net::{
        LocalConfig, NetSession, PackRequirements, RemoteChunkSource, SessionEvent, SessionState,
        ENGINE_VERSION,
    };
    use std::time::{Duration, Instant};

    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("creative-flat");
    let spec = NewWorldSpec {
        preset: FLAT.into(),
        packs: Some(vec![]),
        creative: true,
        ..NewWorldSpec::new(42)
    };
    let [x, y, z] = create_world_with(&dir, &spec).unwrap();
    let meta = mw_save::read_world_meta(&dir).unwrap();
    assert_eq!(
        meta.records.get("gamemode").map(String::as_str),
        Some("creative")
    );

    let at = |v: i64| mw_world::from_i64(v).unwrap();
    let chunk = BlockPos::new(at(x), at(y), at(z)).chunk();
    let ticket = [9; 32];
    let grants = AuthorityGrants::for_owner(&ticket, "player", [chunk].into()).unwrap();
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants)).unwrap();
    let game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Pending),
        glam::Vec3::ZERO,
        Default::default(),
        PackConfig::from_flags(false, false, false, false, false),
    )
    .unwrap();
    let (source, wanted) = RemoteChunkSource::pair();
    let cfg = LocalConfig {
        service: auth.clone(),
        ticket,
        expected_packs: PackRequirements::empty(ENGINE_VERSION),
    };
    let session = NetSession::connect_local(cfg, game.registry_arc(), source, wanted);
    let start = Instant::now();
    let mut got_creative = None;
    while got_creative.is_none() {
        for event in session.poll_events() {
            match event {
                SessionEvent::Inventory { creative, .. } => got_creative = Some(creative),
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    panic!("disconnected: {reason}")
                }
                SessionEvent::HandshakeRejected { mismatch, .. } => {
                    panic!("handshake rejected: {mismatch}")
                }
                _ => {}
            }
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "timeout waiting for Inventory"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(got_creative, Some(true));
    drop(session);
    auth.close();
}
