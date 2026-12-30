//! `/reload` 热重载原子事务规划器（摘要对比、加载计划、冲突检测与回滚快照）的集成测试。

use std::collections::BTreeMap;

use mw_cheats::datapack::tx::{
    ConflictPolicy, PackChangeKind, PackDigest, PackSummary, ReloadAction, ReloadTransaction,
    ReloadTxError, ReloadTxState,
};
use mw_cheats::datapack::{
    DataPack, DataPackEntry, DataPackManifest, PackOrder, ReloadableRegistry, ResourceCategory,
    CURRENT_PACK_FORMAT,
};

fn pack(id: &str, enabled: bool, entries: &[(&str, ResourceCategory, &str)]) -> DataPack {
    let categories = entries.iter().map(|(_, c, _)| *c).collect();
    DataPack {
        manifest: DataPackManifest {
            id: id.to_owned(),
            format_version: CURRENT_PACK_FORMAT,
            description: format!("test pack {id}"),
            enabled,
            categories,
        },
        entries: entries
            .iter()
            .map(|(eid, c, payload)| DataPackEntry {
                category: *c,
                id: (*eid).to_owned(),
                payload: (*payload).to_owned(),
            })
            .collect(),
    }
}

fn summaries(packs: &[&DataPack]) -> BTreeMap<String, PackSummary> {
    packs
        .iter()
        .map(|p| (p.manifest.id.clone(), PackSummary::from_pack(p)))
        .collect()
}

fn parse(_cat: ResourceCategory, _id: &str, payload: &str) -> Result<String, String> {
    if payload.starts_with("BAD") {
        Err("invalid payload".to_owned())
    } else {
        Ok(payload.to_owned())
    }
}

#[test]
fn pack_digest_is_deterministic_and_order_independent() {
    let (r, t) = (ResourceCategory::Recipes, ResourceCategory::Tags);
    let a = pack("base", true, &[("core:gear", r, "v1"), ("core:m", t, "i")]);
    let b = pack("base", true, &[("core:m", t, "i"), ("core:gear", r, "v1")]);
    let c = pack("base", true, &[("core:gear", r, "v2"), ("core:m", t, "i")]);
    assert_eq!(PackDigest::of_pack(&a), PackDigest::of_pack(&b));
    assert_ne!(PackDigest::of_pack(&a), PackDigest::of_pack(&c));
    assert_eq!(PackDigest::of_pack(&a).to_hex().len(), 16);
}

#[test]
fn planner_diffs_packs_and_orders_actions_deterministically() {
    let r = ResourceCategory::Recipes;
    let t = ResourceCategory::Tags;
    let old_base = pack("base", true, &[("core:gear", r, "v1")]);
    let old_keep = pack("keep", true, &[("core:wood", t, "oak")]);
    let old_rm = pack(
        "old_pack",
        true,
        &[("fn:hi", ResourceCategory::Functions, "hi")],
    );
    let old_off = pack("off", true, &[("p:day", ResourceCategory::Predicates, "d")]);
    let old_on = pack("on", false, &[("m:s", ResourceCategory::Milestones, "s")]);
    let old_sum = summaries(&[&old_base, &old_keep, &old_rm, &old_off, &old_on]);

    let new_base = pack("base", true, &[("core:gear", r, "v2")]);
    let new_add = pack("added", true, &[("l:c", ResourceCategory::LootTables, "a")]);
    let new_off = pack(
        "off",
        false,
        &[("p:day", ResourceCategory::Predicates, "d")],
    );
    let new_on = pack("on", true, &[("m:s", ResourceCategory::Milestones, "s")]);
    let packs = vec![new_base, old_keep, new_add, new_off, new_on];
    let order = PackOrder::new(
        vec!["base", "keep", "on", "added"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    );

    let reg: ReloadableRegistry<String> = ReloadableRegistry::new(CURRENT_PACK_FORMAT);
    let tx = ReloadTransaction::plan(
        &reg,
        &old_sum,
        &order,
        &packs,
        ConflictPolicy::AllowOverride,
    )
    .expect("plan should succeed");
    let plan = tx.plan_info();
    assert!(plan.has_changes() && !plan.has_conflicts());
    assert_eq!((plan.from_generation, plan.to_generation), (0, 1));

    let kind_of = |id: &str| plan.diffs.iter().find(|d| d.pack_id == id).unwrap().kind;
    assert_eq!(kind_of("base"), PackChangeKind::Modified);
    assert_eq!(kind_of("keep"), PackChangeKind::Unchanged);
    assert_eq!(kind_of("old_pack"), PackChangeKind::Removed);
    assert_eq!(kind_of("off"), PackChangeKind::Disabled);
    assert_eq!(kind_of("on"), PackChangeKind::Enabled);
    assert_eq!(kind_of("added"), PackChangeKind::Added);

    assert_eq!(
        plan.actions,
        vec![
            ReloadAction::Unload {
                pack_id: "off".to_owned()
            },
            ReloadAction::Unload {
                pack_id: "old_pack".to_owned()
            },
            ReloadAction::Reload {
                pack_id: "base".to_owned()
            },
            ReloadAction::Keep {
                pack_id: "keep".to_owned()
            },
            ReloadAction::Load {
                pack_id: "on".to_owned()
            },
            ReloadAction::Load {
                pack_id: "added".to_owned()
            },
        ]
    );
}

#[test]
fn detects_and_optionally_rejects_cross_pack_conflicts() {
    let r = ResourceCategory::Recipes;
    let packs = vec![
        pack("base", true, &[("core:gear", r, "base_v1")]),
        pack("patch", true, &[("core:gear", r, "patch_v1")]),
    ];
    let order = PackOrder::new(vec!["base".to_owned(), "patch".to_owned()]);
    let reg: ReloadableRegistry<String> = ReloadableRegistry::new(CURRENT_PACK_FORMAT);
    let empty = BTreeMap::new();

    let allowed =
        ReloadTransaction::plan(&reg, &empty, &order, &packs, ConflictPolicy::AllowOverride)
            .expect("AllowOverride should succeed");
    assert!(allowed.plan_info().has_conflicts());
    assert_eq!(allowed.plan_info().conflicts[0].winner, "patch");
    assert_eq!(
        allowed.plan_info().conflicts[0].pack_ids,
        vec!["base", "patch"]
    );

    let err = ReloadTransaction::plan(
        &reg,
        &empty,
        &order,
        &packs,
        ConflictPolicy::RejectConflicts,
    )
    .expect_err("RejectConflicts must fail");
    assert!(matches!(err, ReloadTxError::ConflictsDetected(ref c) if c.len() == 1));
}

#[test]
fn failed_commit_and_stale_generation_preserve_old_snapshot() {
    let r = ResourceCategory::Recipes;
    let v1 = vec![pack("base", true, &[("core:gear", r, "v1")])];
    let order = PackOrder::new(vec!["base".to_owned()]);
    let mut reg = ReloadableRegistry::new(CURRENT_PACK_FORMAT);

    let mut tx1 = ReloadTransaction::plan(
        &reg,
        &BTreeMap::new(),
        &order,
        &v1,
        ConflictPolicy::AllowOverride,
    )
    .expect("plan v1");
    let report = tx1.commit(&mut reg, &order, &v1, parse).expect("commit v1");
    assert_eq!(report.generation, 1);
    assert_eq!(tx1.state(), ReloadTxState::Committed);
    assert!(matches!(
        tx1.rollback(),
        Err(ReloadTxError::AlreadyFinalized(ReloadTxState::Committed))
    ));

    let v1_sum = tx1.new_summaries().clone();
    let old_snap = reg.snapshot().clone();

    let bad_v2 = vec![pack("base", true, &[("core:gear", r, "BAD")])];
    let mut tx2 = ReloadTransaction::plan(
        &reg,
        &v1_sum,
        &order,
        &bad_v2,
        ConflictPolicy::AllowOverride,
    )
    .expect("plan bad_v2");
    assert!(matches!(
        tx2.commit(&mut reg, &order, &bad_v2, parse),
        Err(ReloadTxError::DataPack(_))
    ));
    assert_eq!(tx2.state(), ReloadTxState::RolledBack);
    assert_eq!(reg.generation(), 1);
    assert_eq!(reg.snapshot(), &old_snap);
    assert_eq!(tx2.rollback_snapshot().saved_at_generation, 1);
    assert_eq!(tx2.rollback_snapshot().summaries, v1_sum);

    let mut stale =
        ReloadTransaction::plan(&reg, &v1_sum, &order, &[], ConflictPolicy::AllowOverride)
            .expect("plan stale");
    reg.reload(&order, &[], parse).expect("advance gen");
    assert_eq!(
        stale.commit(&mut reg, &order, &[], parse),
        Err(ReloadTxError::StaleGeneration {
            expected: 1,
            found: 2
        })
    );
    assert_eq!(stale.state(), ReloadTxState::RolledBack);
}
