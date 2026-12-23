//! 以独立列举的顺序核对真实接线、开服清单和恢复后的注册表。纯底座同样跑空选项。
use mw_packs::builtin;
use mw_play::{pack_config_from_requirements, resolve_pack_plan, PackConfig};
use mw_runtime::{resolve_packs, PackRequirements, ENGINE_VERSION};

#[test]
fn every_compiled_selection_matches_the_standalone_catalog() {
    let flags = PackConfig::default();
    let available = [
        flags.enable_factory,
        flags.enable_vault,
        flags.enable_farm,
        flags.enable_husbandry,
        flags.enable_combat,
    ];
    for mask in 0u8..32 {
        let enabled = |bit: u8| mask & (1 << bit) != 0;
        if (0..5).any(|bit| enabled(bit) && !available[bit as usize]) {
            continue;
        }
        let config =
            PackConfig::from_flags(enabled(0), enabled(1), enabled(2), enabled(3), enabled(4));
        let result = resolve_pack_plan(&config);
        if enabled(1) && !enabled(0) {
            assert!(result.is_err(), "未启用工厂时不能单独启用库网");
            continue;
        }
        let expected = [
            ("blocks", 0),
            ("combat", 4),
            ("economy", 4),
            ("endgame", 0),
            ("farm", 2),
            ("fluidfield", 0),
            ("husbandry", 3),
            ("logistics", 0),
            ("machine", 0),
            ("magic", 0),
            ("power", 0),
            ("structure", 0),
            ("vault", 1),
        ]
        .into_iter()
        .filter_map(|(id, bit)| enabled(bit).then_some(id))
        .collect::<Vec<_>>();
        let plan = result.unwrap();
        assert_eq!(
            plan.ordered.iter().map(|p| p.id).collect::<Vec<_>>(),
            expected
        );
        let reversed = builtin()
            .manifests()
            .iter()
            .rev()
            .filter(|m| expected.contains(&m.id))
            .copied()
            .collect::<Vec<_>>();
        let host = resolve_packs(ENGINE_VERSION, &reversed).unwrap();
        // 比较完整的清单，防止服务端描述遗漏域、依赖、命名空间或最低版本。
        assert_eq!(plan, host);
        let req = PackRequirements::from_plan(ENGINE_VERSION, &host);
        let restored = pack_config_from_requirements(&req).unwrap();
        assert_eq!(resolve_pack_plan(&restored).unwrap(), plan);
    }
}

/// 全部内置包的标识，按名字排序；多一个少一个都要在这里说清楚。
#[cfg(all(
    feature = "factory",
    feature = "vault",
    feature = "farm",
    feature = "husbandry",
    feature = "combat"
))]
const ALL: [&str; 19] = [
    "blocks",
    "claims",
    "combat",
    "culture",
    "diet",
    "economy",
    "endgame",
    "farm",
    "fluidfield",
    "husbandry",
    "logistics",
    "machine",
    "magic",
    "power",
    "research",
    "structure",
    "survey",
    "vault",
    "waypoints",
];

#[cfg(all(
    feature = "factory",
    feature = "vault",
    feature = "farm",
    feature = "husbandry",
    feature = "combat"
))]
fn ids(plan: &mw_runtime::PackPlan) -> Vec<&str> {
    let mut all: Vec<_> = plan.ordered.iter().map(|p| p.id).collect();
    all.sort_unstable();
    all
}

/// 清单的 `domains` 是各模块自己登记的标识（`base:*`）；写盘的域名由宿主适配层持有，
/// 沿用历史取值，旧档照读。存档的包记录只含标识与版本。
#[cfg(all(
    feature = "factory",
    feature = "vault",
    feature = "farm",
    feature = "husbandry",
    feature = "combat"
))]
#[test]
fn manifests_come_from_the_modules_and_disk_domains_keep_their_names() {
    let plan = resolve_packs(ENGINE_VERSION, &builtin().manifests()).unwrap();
    assert_eq!(ids(&plan), ALL);
    #[cfg(feature = "combat")]
    {
        assert_eq!(
            plan.get("combat").unwrap().domains,
            mw_mod_combat::MANIFEST.domains
        );
        assert_eq!(mw_play::COMBAT_STATE_DOMAIN, "combat_state");
    }
    #[cfg(feature = "farm")]
    {
        assert_eq!(
            plan.get("farm").unwrap().domains,
            mw_mod_farm::MANIFEST.domains
        );
        assert_eq!(mw_play::FARM_PLOTS_DOMAIN, "farm_plots");
    }
    #[cfg(feature = "husbandry")]
    {
        assert_eq!(
            plan.get("husbandry").unwrap().domains,
            mw_mod_husbandry::MANIFEST.domains
        );
        assert_eq!(mw_play::HUSBANDRY_DOMAIN, "husbandry_state");
    }
}

#[cfg(all(
    feature = "factory",
    feature = "vault",
    feature = "farm",
    feature = "husbandry",
    feature = "combat"
))]
#[test]
fn profile_groups_factory_but_requirements_keep_all_manifests() {
    let plan = resolve_packs(ENGINE_VERSION, &builtin().manifests()).unwrap();
    assert_eq!(ids(&plan), ALL);
    assert_eq!(
        mw_pack_host::profile_packs(&plan)
            .into_iter()
            .collect::<Vec<_>>(),
        [
            "claims",
            "combat",
            "culture",
            "diet",
            "economy",
            "factory",
            "farm",
            "husbandry",
            "research",
            "survey",
            "vault",
            "waypoints"
        ]
    );
}

/// 服务端新世界默认带路标包，联机客户端必须能按必需清单还原出同一份计划，否则握手失败。
#[test]
fn a_required_waypoints_pack_is_accepted_and_resolves_to_the_same_plan() {
    let manifest = builtin().get("waypoints").unwrap().manifest;
    let plan = resolve_packs(ENGINE_VERSION, &[manifest]).unwrap();
    let req = PackRequirements::from_plan(ENGINE_VERSION, &plan);
    let cfg = pack_config_from_requirements(&req).unwrap();
    assert!(
        cfg.enable_waypoints
            && !cfg.enable_claims
            && !cfg.enable_diet
            && !cfg.enable_combat
            && !cfg.enable_factory
    );
    assert_eq!(resolve_pack_plan(&cfg).unwrap(), plan);
}

/// 服务端新世界默认带领地包，联机客户端必须能按必需清单还原出同一份计划，否则握手失败。
#[test]
fn a_required_claims_pack_is_accepted_and_resolves_to_the_same_plan() {
    let claims = builtin().get("claims").unwrap().manifest;
    let waypoints = builtin().get("waypoints").unwrap().manifest;
    let plan = resolve_packs(ENGINE_VERSION, &[claims]).unwrap();
    let req = PackRequirements::from_plan(ENGINE_VERSION, &plan);
    let cfg = pack_config_from_requirements(&req).unwrap();
    assert!(
        cfg.enable_claims
            && !cfg.enable_waypoints
            && !cfg.enable_diet
            && !cfg.enable_combat
            && !cfg.enable_factory
    );
    assert_eq!(resolve_pack_plan(&cfg).unwrap(), plan);

    let both_plan = resolve_packs(ENGINE_VERSION, &[claims, waypoints]).unwrap();
    let both_req = PackRequirements::from_plan(ENGINE_VERSION, &both_plan);
    let both_cfg = pack_config_from_requirements(&both_req).unwrap();
    assert!(both_cfg.enable_claims && both_cfg.enable_waypoints);
    assert_eq!(resolve_pack_plan(&both_cfg).unwrap(), both_plan);

    let bad_req = PackRequirements::from_entries(
        ENGINE_VERSION,
        vec![mw_runtime::RequiredPack::new(
            "claims",
            mw_runtime::SemVer::new(9, 0, 0),
        )],
    );
    let err = pack_config_from_requirements(&bad_req)
        .err()
        .expect("应拒绝版本不匹配的领地包");
    assert!(err.contains("版本"), "{err}");
}

/// 服务端新世界默认带饮食包，联机握手与读档必须能还原出同一份计划。
#[test]
fn a_required_diet_pack_is_accepted_and_resolves_to_the_same_plan() {
    let diet = builtin().get("diet").unwrap().manifest;
    let claims = builtin().get("claims").unwrap().manifest;
    let waypoints = builtin().get("waypoints").unwrap().manifest;
    let plan = resolve_packs(ENGINE_VERSION, &[diet]).unwrap();
    let req = PackRequirements::from_plan(ENGINE_VERSION, &plan);
    let cfg = pack_config_from_requirements(&req).unwrap();
    assert!(
        cfg.enable_diet
            && !cfg.enable_claims
            && !cfg.enable_waypoints
            && !cfg.enable_combat
            && !cfg.enable_factory
    );
    assert_eq!(resolve_pack_plan(&cfg).unwrap(), plan);

    let survey = builtin().get("survey").unwrap().manifest;
    let all_plan = resolve_packs(ENGINE_VERSION, &[diet, claims, waypoints, survey]).unwrap();
    let all_req = PackRequirements::from_plan(ENGINE_VERSION, &all_plan);
    let all_cfg = pack_config_from_requirements(&all_req).unwrap();
    assert!(
        all_cfg.enable_diet
            && all_cfg.enable_claims
            && all_cfg.enable_waypoints
            && all_cfg.enable_survey
    );
    assert_eq!(resolve_pack_plan(&all_cfg).unwrap(), all_plan);

    let saved = mw_runtime::SavedPacks::from_plan(&all_plan);
    let from_saved = mw_play::pack_config_from_saved(&saved);
    assert!(from_saved.enable_diet && from_saved.enable_survey);
    assert_eq!(resolve_pack_plan(&from_saved).unwrap(), all_plan);

    let bad_req = PackRequirements::from_entries(
        ENGINE_VERSION,
        vec![mw_runtime::RequiredPack::new(
            "diet",
            mw_runtime::SemVer::new(9, 0, 0),
        )],
    );
    let err = pack_config_from_requirements(&bad_req)
        .err()
        .expect("应拒绝版本不匹配的饮食包");
    assert!(err.contains("版本"), "{err}");
}
