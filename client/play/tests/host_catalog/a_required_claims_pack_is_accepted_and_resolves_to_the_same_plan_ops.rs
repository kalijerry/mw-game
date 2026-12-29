//! 从 `host_catalog` 拆出：`a_required_claims_pack_is_accepted_and_resolves_to_the_same_plan`、`a_required_diet_pack_is_accepted_and_resolves_to_the_same_plan`。

use super::*;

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
    let gates = builtin().get("gates").unwrap().manifest;
    let all_plan =
        resolve_packs(ENGINE_VERSION, &[diet, claims, waypoints, survey, gates]).unwrap();
    let all_req = PackRequirements::from_plan(ENGINE_VERSION, &all_plan);
    let all_cfg = pack_config_from_requirements(&all_req).unwrap();
    assert!(
        all_cfg.enable_diet
            && all_cfg.enable_claims
            && all_cfg.enable_waypoints
            && all_cfg.enable_survey
            && all_cfg.enable_gates
    );
    assert_eq!(resolve_pack_plan(&all_cfg).unwrap(), all_plan);

    let saved = mw_runtime::SavedPacks::from_plan(&all_plan);
    let from_saved = mw_play::pack_config_from_saved(&saved);
    assert!(from_saved.enable_diet && from_saved.enable_survey && from_saved.enable_gates);
    assert_eq!(resolve_pack_plan(&from_saved).unwrap(), all_plan);

    let bad_req = PackRequirements::from_entries(
        ENGINE_VERSION,
        vec![mw_runtime::RequiredPack::new(
            "gates",
            mw_runtime::SemVer::new(9, 0, 0),
        )],
    );
    let err = pack_config_from_requirements(&bad_req)
        .err()
        .expect("应拒绝版本不匹配的门网络包");
    assert!(err.contains("版本"), "{err}");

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
