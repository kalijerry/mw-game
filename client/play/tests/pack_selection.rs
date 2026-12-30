//! 存档里记下的玩法包组合怎么读、默认物品按什么次序排。
//! 开档、记录、降级拒开与休眠的服务端用例在 `network/tests/authority_packs.rs` 与 `authority_pack_records.rs`。

use mw_pack_host::ACTIVE_KEY;
use mw_play::{read_saved_pack_config, resolve_pack_plan, SAVED_PACKS_RECORD_KEY};
use mw_save::{DirStore, WorldMeta};

#[test]
fn saved_selection_preview_honors_explicit_empty() {
    let path = std::env::temp_dir().join(format!("mw-select-preview-{}", std::process::id()));
    let mut meta = WorldMeta::default();
    meta.records.insert(ACTIVE_KEY.into(), String::new());
    meta.records.insert(
        SAVED_PACKS_RECORD_KEY.into(),
        "farm@9.0.0,other@0.1.0".into(),
    );
    DirStore::create(path.clone(), &mw_world::Registry::new(), meta).unwrap();
    assert!(resolve_pack_plan(&read_saved_pack_config(&path))
        .unwrap()
        .is_empty());
    std::fs::remove_dir_all(path).unwrap();
}

#[cfg(all(feature = "farm", feature = "combat", feature = "husbandry"))]
#[test]
fn default_items_keep_the_pack_order() {
    let (defaults, _) = mw_play::default_items().unwrap();
    let index = |key| {
        defaults
            .ids()
            .position(|id| defaults.get(id).key == key)
            .unwrap()
    };
    assert!(index("wooden_hoe") < index(mw_play::FODDER_ITEM));
    assert!(index(mw_play::FODDER_ITEM) < index("wooden_sword"));
}

/// 服务端下发的清单里带轻量版时，本端装同一版配方，清单也原样对得上。
#[cfg(feature = "factory")]
#[test]
fn the_server_edition_reaches_the_client() {
    for edition in mw_play::Edition::ALL {
        let cfg = mw_play::PackConfig {
            edition,
            ..Default::default()
        };
        let plan = resolve_pack_plan(&cfg).unwrap();
        let required = mw_play::PackRequirements::from_plan(mw_play::ENGINE_VERSION, &plan);
        let got = mw_play::pack_config_from_requirements(&required).unwrap();
        assert_eq!(got.edition, edition);
    }
}

#[test]
fn vault_requirements_keep_feature_gating_and_error_order() {
    use mw_runtime::{PackRequirements, RequiredPack, SemVer, ENGINE_VERSION};

    let err_for = |entries| {
        let req = PackRequirements::from_entries(ENGINE_VERSION, entries);
        mw_play::pack_config_from_requirements(&req).err().unwrap()
    };
    let vault = RequiredPack::new("vault", ENGINE_VERSION);
    assert_eq!(
        err_for(vec![RequiredPack::new("vault", SemVer::new(0, 3, 0))]),
        format!("玩法包版本不匹配：vault 服务端 0.3.0，本地 {ENGINE_VERSION}")
    );
    #[cfg(feature = "vault")]
    {
        let expected = "库网玩法包依赖工厂玩法包，请同时启用工厂";
        assert_eq!(err_for(vec![vault.clone()]), expected);
        let config = mw_play::PackConfig::from_flags(false, true, false, false, false);
        assert_eq!(resolve_pack_plan(&config).unwrap_err(), expected);
        let partial = vec![vault.clone(), RequiredPack::new("power", ENGINE_VERSION)];
        assert_eq!(err_for(partial), "服务端工厂玩法包清单不完整");
        assert_eq!(
            err_for(vec![
                vault,
                RequiredPack::new("unavailable", ENGINE_VERSION)
            ]),
            format!("本地未包含服务端必需的玩法包：unavailable@{ENGINE_VERSION}")
        );
    }
    #[cfg(not(feature = "vault"))]
    assert_eq!(
        err_for(vec![vault]),
        format!("本地未包含服务端必需的玩法包：vault@{ENGINE_VERSION}")
    );
}

/// 按历史清单独立核对开关、读档和握手，缺少任何一项都不能开始联机。
#[cfg(feature = "factory")]
#[test]
fn factory_group_round_trip_and_partial_rejection() {
    use mw_runtime::{PackRequirements, SavedPacks, ENGINE_VERSION};

    let expected = [
        "blocks",
        "endgame",
        "fluidfield",
        "logistics",
        "machine",
        "magic",
        "power",
        "structure",
    ];
    let cfg = mw_play::PackConfig::from_flags(true, false, false, false, false);
    assert_eq!(cfg.enabled_ids(), expected);
    let plan = resolve_pack_plan(&cfg).unwrap();
    let saved = SavedPacks::from_plan(&plan);
    assert_eq!(
        mw_play::pack_config_from_saved(&saved).enabled_ids(),
        expected
    );
    let req = PackRequirements::from_plan(ENGINE_VERSION, &plan);
    let restore = mw_play::pack_config_from_requirements;
    assert_eq!(restore(&req).unwrap().enabled_ids(), expected);
    for missing in expected {
        let mut entries = req.required.clone();
        entries.retain(|entry| entry.id != missing);
        let partial = PackRequirements::from_entries(ENGINE_VERSION, entries.clone());
        assert_eq!(
            restore(&partial).err().as_deref(),
            Some("服务端工厂玩法包清单不完整"),
            "{missing}"
        );
        // 直接构造的清单可能带重复项，重复项不能填补缺失的工厂包。
        entries.push(entries[0].clone());
        let duplicate = PackRequirements::from_entries(ENGINE_VERSION, entries);
        assert_eq!(
            restore(&duplicate).err().as_deref(),
            Some("服务端工厂玩法包清单不完整"),
            "{missing}"
        );
    }
}
