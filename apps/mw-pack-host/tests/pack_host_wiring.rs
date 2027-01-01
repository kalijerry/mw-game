//! `mw-pack-host` 集成测试：验证存档键、工厂包分组校验、`PackGroupError` 语义与 `profile_packs` 映射。

use mw_pack_host::{
    profile_packs, validate_pack_groups, PackGroupError, ACTIVE_KEY, FACTORY_PACKS,
};
use mw_runtime::{resolve_packs, PackManifest, PackPlan, SemVer, ENGINE_VERSION};
use std::collections::BTreeSet;
use std::error::Error;

fn manifest(id: &'static str) -> PackManifest {
    PackManifest {
        id,
        version: SemVer::new(1, 0, 0),
        engine_min: SemVer::new(0, 1, 0),
        deps: &[],
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

fn raw_plan(ids: &[&'static str]) -> PackPlan {
    PackPlan {
        ordered: ids.iter().copied().map(manifest).collect(),
    }
}

fn set_of(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn active_key_and_factory_manifest_invariants() {
    assert_eq!(ACTIVE_KEY, "packs.active");
    assert!(!ACTIVE_KEY.is_empty());

    assert_eq!(
        FACTORY_PACKS,
        &[
            "blocks",
            "endgame",
            "fluidfield",
            "logistics",
            "machine",
            "magic",
            "power",
            "structure",
        ]
    );

    let unique: BTreeSet<&str> = FACTORY_PACKS.iter().copied().collect();
    assert_eq!(unique.len(), FACTORY_PACKS.len());
    assert!(!unique.contains("factory"));
    assert!(!unique.contains("vault"));

    for id in FACTORY_PACKS {
        assert!(!id.is_empty());
        assert!(id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
    }
}

#[test]
fn validate_accepts_empty_unrelated_full_factory_and_vault_with_factory() {
    assert_eq!(validate_pack_groups(|_| false), Ok(()));

    let unrelated = set_of(&["sandbox", "weather"]);
    assert_eq!(validate_pack_groups(|id| unrelated.contains(id)), Ok(()));

    let mut full = set_of(FACTORY_PACKS);
    assert_eq!(validate_pack_groups(|id| full.contains(id)), Ok(()));

    full.insert("vault".to_owned());
    assert_eq!(validate_pack_groups(|id| full.contains(id)), Ok(()));

    full.insert("weather".to_owned());
    assert_eq!(validate_pack_groups(|id| full.contains(id)), Ok(()));
}

#[test]
fn validate_rejects_every_single_factory_pack_in_isolation() {
    for &only in FACTORY_PACKS {
        let selected = set_of(&[only]);
        assert_eq!(
            validate_pack_groups(|id| selected.contains(id)),
            Err(PackGroupError::IncompleteFactory),
            "single factory pack `{only}` must be rejected"
        );
    }
}

#[test]
fn validate_rejects_every_missing_one_factory_subset() {
    for &omitted in FACTORY_PACKS {
        let selected: BTreeSet<&str> = FACTORY_PACKS
            .iter()
            .copied()
            .filter(|&id| id != omitted)
            .collect();
        assert_eq!(selected.len(), FACTORY_PACKS.len() - 1);
        assert_eq!(
            validate_pack_groups(|id| selected.contains(id)),
            Err(PackGroupError::IncompleteFactory),
            "factory set missing `{omitted}` must be rejected"
        );
    }
}

#[test]
fn validate_rejects_vault_without_factory_and_prioritizes_incomplete_factory() {
    let vault_only = set_of(&["vault"]);
    assert_eq!(
        validate_pack_groups(|id| vault_only.contains(id)),
        Err(PackGroupError::VaultNeedsFactory)
    );

    let vault_with_unrelated = set_of(&["vault", "sandbox"]);
    assert_eq!(
        validate_pack_groups(|id| vault_with_unrelated.contains(id)),
        Err(PackGroupError::VaultNeedsFactory)
    );

    let mut vault_with_partial = set_of(&FACTORY_PACKS[..3]);
    vault_with_partial.insert("vault".to_owned());
    assert_eq!(
        validate_pack_groups(|id| vault_with_partial.contains(id)),
        Err(PackGroupError::IncompleteFactory)
    );

    let mut vault_with_seven = set_of(&FACTORY_PACKS[..FACTORY_PACKS.len() - 1]);
    vault_with_seven.insert("vault".to_owned());
    assert_eq!(
        validate_pack_groups(|id| vault_with_seven.contains(id)),
        Err(PackGroupError::IncompleteFactory)
    );
}

#[test]
fn validate_uses_exact_case_sensitive_pack_ids() {
    let near_misses = set_of(&["Blocks", "blocks_extra", "vault_addon", "VAULT", "factory"]);
    assert_eq!(validate_pack_groups(|id| near_misses.contains(id)), Ok(()));
}

#[test]
fn pack_group_error_implements_display_error_and_value_traits() {
    let incomplete = PackGroupError::IncompleteFactory;
    let vault = PackGroupError::VaultNeedsFactory;

    // Copy + Clone + Eq
    let copied = incomplete;
    assert_eq!(copied, incomplete);
    assert_ne!(incomplete, vault);

    let incomplete_msg = incomplete.to_string();
    let vault_msg = vault.to_string();
    assert!(!incomplete_msg.is_empty());
    assert!(!vault_msg.is_empty());
    assert_ne!(incomplete_msg, vault_msg);
    assert!(vault_msg.contains("vault"));

    assert!(incomplete.source().is_none());
    assert!(vault.source().is_none());
    assert!(!format!("{incomplete:?}").is_empty());
    assert!(!format!("{vault:?}").is_empty());
}

#[test]
fn profile_packs_maps_empty_non_factory_and_mixed_plans() {
    assert!(profile_packs(&raw_plan(&[])).is_empty());

    assert_eq!(
        profile_packs(&raw_plan(&["zeta", "alpha"])),
        set_of(&["alpha", "zeta"])
    );

    let mut full_with_extras: Vec<&'static str> = FACTORY_PACKS.to_vec();
    full_with_extras.extend(["vault", "alpha", "zeta"]);
    let plan = raw_plan(&full_with_extras);
    assert_eq!(validate_pack_groups(|id| plan.contains(id)), Ok(()));
    assert_eq!(
        profile_packs(&plan),
        set_of(&["alpha", "factory", "vault", "zeta"])
    );
}

#[test]
fn profile_packs_collapses_partial_and_duplicate_factory_entries() {
    let partial = raw_plan(&["power", "machine"]);
    assert_eq!(
        validate_pack_groups(|id| partial.contains(id)),
        Err(PackGroupError::IncompleteFactory)
    );
    assert_eq!(profile_packs(&partial), set_of(&["factory"]));

    let duplicated = raw_plan(&["blocks", "blocks", "vault", "vault"]);
    assert_eq!(profile_packs(&duplicated), set_of(&["factory", "vault"]));
}

#[test]
fn resolve_packs_and_profile_packs_are_order_independent_and_deterministic() {
    let forward: Vec<PackManifest> = FACTORY_PACKS
        .iter()
        .copied()
        .chain(["vault", "alpha"])
        .map(manifest)
        .collect();
    let mut reverse = forward.clone();
    reverse.reverse();

    let plan_fwd = resolve_packs(ENGINE_VERSION, &forward).expect("forward plan resolves");
    let plan_rev = resolve_packs(ENGINE_VERSION, &reverse).expect("reverse plan resolves");

    assert_eq!(plan_fwd, plan_rev);
    assert_eq!(validate_pack_groups(|id| plan_fwd.contains(id)), Ok(()));
    assert_eq!(validate_pack_groups(|id| plan_rev.contains(id)), Ok(()));

    let prof_fwd = profile_packs(&plan_fwd);
    let prof_rev = profile_packs(&plan_rev);
    assert_eq!(prof_fwd, prof_rev);
    assert_eq!(prof_fwd, set_of(&["alpha", "factory", "vault"]));
}
