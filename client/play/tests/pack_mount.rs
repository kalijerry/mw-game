//! 用实际注册回调验证清单顺序，不依靠已排序的模块列表推断执行顺序。运行期回调在服务端，
//! 见 `network/tests/authority_pack_records.rs`。

use mw_items::{Catalog, DataError};
use mw_play::{resolve_pack_plan, GameplayPack, PackConfig, VoxelGame, ENGINE_VERSION};
use mw_runtime::{PackDep, PackManifest};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{ChunkSource, Registry};
use std::sync::{Arc, Mutex};

const SOURCE: PackManifest = PackManifest {
    id: "source",
    version: ENGINE_VERSION,
    engine_min: ENGINE_VERSION,
    deps: &[],
    conflicts: &[],
    namespaces: &[],
    domains: &[],
};

const ADDON: PackManifest = PackManifest {
    id: "addon",
    deps: &[PackDep {
        id: "source",
        min_version: ENGINE_VERSION,
    }],
    ..SOURCE
};

type Trace = Arc<Mutex<Vec<(&'static str, &'static str)>>>;

struct Probe {
    runtime: &'static str,
    manifest: Option<PackManifest>,
    log: Trace,
}

impl Probe {
    fn record(&self, kind: &'static str) {
        self.log.lock().unwrap().push((kind, self.runtime));
    }
}

impl GameplayPack for Probe {
    fn id(&self) -> &'static str {
        self.runtime
    }

    fn manifest(&self) -> Option<PackManifest> {
        self.manifest
    }

    fn register_blocks(&self, _: &mut Registry) -> Result<(), String> {
        self.record("blocks");
        Ok(())
    }

    fn register_items(&self, _: &mut Catalog) -> Result<(), DataError> {
        self.record("items");
        Ok(())
    }
}

fn probe(
    log: &Trace,
    runtime: &'static str,
    manifest: Option<PackManifest>,
) -> Box<dyn GameplayPack> {
    Box::new(Probe {
        runtime,
        manifest,
        log: log.clone(),
    })
}

#[test]
fn duplicate_manifest_or_runtime_id_is_rejected_before_registration() {
    let log = Trace::default();
    for packs in [
        vec![
            probe(&log, "t:a", Some(SOURCE)),
            probe(&log, "t:b", Some(SOURCE)),
        ],
        vec![probe(&log, "t:a", None), probe(&log, "t:a", Some(SOURCE))],
    ] {
        let err = resolve_pack_plan(&PackConfig::with_packs(packs)).unwrap_err();
        assert!(err.contains("重复"), "{err}");
    }
    #[cfg(feature = "farm")]
    {
        let mut cfg = PackConfig::from_flags(false, false, true, false, false);
        cfg.packs.push(mw_play::farm_pack());
        assert!(resolve_pack_plan(&cfg).unwrap_err().contains("重复"));
    }
    assert!(log.lock().unwrap().is_empty());
}

struct NoChunks;

impl ChunkSource for NoChunks {
    fn generate(&self, _: mw_world::ChunkPos) -> mw_world::Chunk {
        Default::default()
    }
}

#[test]
fn registration_follows_manifest_dependencies() {
    let log = Trace::default();
    let cfg = PackConfig::with_packs(vec![
        probe(&log, "t:addon", Some(ADDON)),
        probe(&log, "t:source", Some(SOURCE)),
    ]);
    let game = VoxelGame::open_remote(
        &Models::default(),
        Arc::new(NoChunks),
        Default::default(),
        StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..Default::default()
        },
        cfg,
    )
    .unwrap();
    assert_eq!(game.pack_plan().ordered, [SOURCE, ADDON]);
    let events = log.lock().unwrap();
    for stage in ["blocks", "items"] {
        let order: Vec<_> = events
            .iter()
            .filter(|(s, _)| *s == stage)
            .map(|(_, id)| *id)
            .collect();
        assert_eq!(order, ["t:source", "t:addon"], "{stage}");
    }
}

#[cfg(feature = "vault")]
#[test]
fn vault_without_factory_reports_dependency_error() {
    let bad = PackConfig::from_flags(false, true, false, false, false);
    let err = resolve_pack_plan(&bad).unwrap_err();
    assert!(err.contains("工厂"), "{err}");
}

#[test]
fn builtin_views_follow_features_and_mount_only_once() {
    let mut packs: Vec<Box<dyn GameplayPack>> = vec![];
    mw_play::packs::append_builtin_packs(&mut packs, &[]);
    assert!(packs.is_empty());
    let enabled = PackConfig::default().enabled_ids();
    for _ in 0..2 {
        mw_play::packs::append_builtin_packs(&mut packs, &enabled);
    }
    let ids = packs
        .iter()
        .map(|p| p.manifest().unwrap().id)
        .collect::<Vec<_>>();
    // 注册顺序决定物品和生物编号，不按名称排序。
    let expected: &[&str] = &[
        #[cfg(feature = "farm")]
        "farm",
        #[cfg(feature = "husbandry")]
        "husbandry",
        #[cfg(feature = "combat")]
        "combat",
        #[cfg(feature = "combat")]
        "economy",
    ];
    assert_eq!(ids, expected);
}
