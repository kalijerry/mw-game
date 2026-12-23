//! 服务端建出的新世界和旧单机建出的逐项比对（#3349）。

use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, NewWorldSpec,
};
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_save::WorldMeta;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// 旧单机存盘时顺带写的玩家状态；服务端另有玩家表，不比。
const PLAYER_ONLY: [&str; 3] = ["player", "player.motion", "respawn"];

fn records(meta: &WorldMeta) -> BTreeMap<String, String> {
    let mut all: BTreeMap<String, String> = meta
        .records
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    all.retain(|k, _| !PLAYER_ONLY.contains(&k.as_str()));
    all
}

fn block_names(dir: &Path) -> BTreeSet<String> {
    let game = VoxelGame::open(Some(dir.to_path_buf()), 0, cfg()).unwrap();
    let registry = game.registry_arc();
    (0..registry.len() as u32)
        .filter_map(|i| registry.def(BlockId(i)).map(|d| d.name.clone()))
        .collect()
}

fn cfg() -> mw_stream::StreamConfig {
    mw_stream::StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    }
}

fn old_world(dir: &Path, seed: i64, profile: WorldProfile, packs: PackConfig, preset: &str) {
    let mut game = VoxelGame::open_with_preset(
        &Default::default(),
        Some(dir.to_path_buf()),
        seed,
        cfg(),
        profile,
        packs,
        preset,
    )
    .unwrap();
    game.save().unwrap();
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
fn every_choice_matches_the_old_new_world_flow() {
    let flags = [
        (true, true, true, true, true),
        (false, false, false, false, false),
        (true, false, true, false, false),
        (false, false, true, true, true),
    ];
    let presets = [
        mw_worldgen::versioning::DEFAULT_PRESET,
        mw_worldgen::FLAT_PRESET,
        mw_play::EXPEDITION_PRESET,
    ];
    let tmp = tempfile::tempdir().unwrap();
    let mut n = 0;
    for (factory, vault, farm, husbandry, combat) in flags {
        for preset in presets {
            // 固定地图的方块随工厂内容走。
            if preset == mw_play::EXPEDITION_PRESET && !factory {
                continue;
            }
            {
                n += 1;
                // 两种世界类型轮着来。
                let profile = if n % 2 == 0 {
                    WorldProfile::test()
                } else {
                    WorldProfile::stable()
                };
                let config = || PackConfig::from_flags(factory, vault, farm, husbandry, combat);
                let old = tmp.path().join(format!("old-{n}"));
                let new = tmp.path().join(format!("new-{n}"));
                let seed = 1000 + n;
                old_world(&old, seed, profile.clone(), config(), preset);
                let spec = NewWorldSpec {
                    preset: preset.into(),
                    profile,
                    packs: Some(config().enabled_ids().into_iter().map(Into::into).collect()),
                    ..NewWorldSpec::new(seed)
                };
                create_world_with(&new, &spec).unwrap();
                let a = mw_save::read_world_meta(&old).unwrap();
                let b = mw_save::read_world_meta(&new).unwrap();
                let case = format!("{preset} {config:?}", config = config().enabled_ids());
                assert_eq!((b.seed, b.spawn), (a.seed, a.spawn), "{case}");
                assert_eq!(records(&b), records(&a), "{case}");
                let (old_names, new_names) = (block_names(&old), block_names(&new));
                let lost: Vec<_> = old_names.difference(&new_names).collect();
                assert!(lost.is_empty(), "{case} missing {lost:?}");
                serve(&new, b.spawn.unwrap());
            }
        }
    }
}
