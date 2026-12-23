//! 玩法包记录随服务端建档、读档与拒开：空组合、旧档、休眠保留与改选。

use anyhow::Result;
use mw_network::authority::{
    create_world_with, hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService,
    NewWorldSpec,
};
use mw_pack_host::ACTIVE_KEY;
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{
    resolve_packs, MissingPackPolicy, PackRequirements, SavedPacks, ENGINE_VERSION,
    SAVED_PACKS_RECORD_KEY,
};
use mw_save::{read_world_meta, ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
use std::path::Path;

fn grants() -> AuthorityGrants {
    let mut g = AuthorityGrants::new();
    g.grant(
        hash_ticket(&[5; 32]),
        PlayerId(1),
        1,
        ChunkPos::new(0, 0, 0),
    )
    .unwrap();
    g
}

fn make_save(dir: &Path, records: &[(&str, &str)]) -> Result<()> {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow::anyhow!(e))?;
    let mut meta = WorldMeta::default();
    for (key, value) in records {
        meta.records.insert((*key).into(), (*value).into());
    }
    let mut store = DirStore::create(dir.to_path_buf(), &reg, meta)?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    Ok(())
}

fn refusing(dir: &Path) -> AuthorityConfig {
    let mut cfg = AuthorityConfig::new(dir, grants());
    cfg.missing_pack_policy = MissingPackPolicy::Refuse;
    cfg
}

#[test]
fn an_empty_selection_is_recorded_saved_and_reloaded() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let spec = NewWorldSpec {
        packs: Some(Vec::new()),
        ..NewWorldSpec::new(2026)
    };
    create_world_with(dir, &spec)?;
    let mut store = DirStore::open(dir, &Registry::new())?;
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    drop(store);

    let auth = AuthorityService::open(refusing(dir))?;
    assert_eq!(
        auth.requirements(),
        &PackRequirements::empty(ENGINE_VERSION)
    );
    assert!(auth.dormant_packs().is_empty());
    auth.save_at_boundary(dir)?;
    drop(auth);
    let records = read_world_meta(dir)?.records;
    assert_eq!(records[SAVED_PACKS_RECORD_KEY], "");

    let again = AuthorityService::open(refusing(dir))?;
    assert!(again.requirements().required.is_empty());
    assert!(again.dormant_packs().is_empty());
    Ok(())
}

#[test]
fn a_save_without_a_packs_record_gains_one_on_save() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    make_save(dir, &[])?;
    assert!(!read_world_meta(dir)?
        .records
        .contains_key(SAVED_PACKS_RECORD_KEY));
    let auth = AuthorityService::open(refusing(dir))?;
    auth.save_at_boundary(dir)?;
    assert!(read_world_meta(dir)?
        .records
        .contains_key(SAVED_PACKS_RECORD_KEY));
    Ok(())
}

#[test]
fn a_combination_is_ordered_recorded_and_kept_dormant() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    make_save(dir, &[])?;
    let builtin = mw_packs::builtin();
    let packs = ["farm", "economy", "combat"].map(|id| builtin.get(id).unwrap().manifest);
    let mut reversed = packs;
    reversed.reverse();
    let plan = resolve_packs(ENGINE_VERSION, &reversed).map_err(|e| anyhow::anyhow!("{e:?}"))?;

    let mut cfg = refusing(dir);
    cfg.packs = packs.to_vec();
    let auth = AuthorityService::open(cfg)?;
    assert_eq!(
        auth.requirements(),
        &PackRequirements::from_plan(ENGINE_VERSION, &plan)
    );
    assert_eq!(
        auth.requirements().ordered_ids(),
        ["combat", "economy", "farm"]
    );
    auth.save_at_boundary(dir)?;
    drop(auth);
    assert_eq!(
        read_world_meta(dir)?.records[SAVED_PACKS_RECORD_KEY],
        "combat@0.2.0,economy@0.2.0,farm@0.2.0"
    );

    let err = AuthorityService::open(refusing(dir))
        .err()
        .expect("缺少已存包必须拒开");
    assert!(err.to_string().contains("combat"), "{err}");

    let dormant = AuthorityService::open(AuthorityConfig::new(dir, grants()))?;
    assert_eq!(dormant.dormant_packs(), ["combat", "economy", "farm"]);
    assert!(dormant.requirements().required.is_empty());
    dormant.save_at_boundary(dir)?;
    drop(dormant);
    let saved = SavedPacks::decode_text(&read_world_meta(dir)?.records[SAVED_PACKS_RECORD_KEY])
        .map_err(|e| anyhow::anyhow!(e))?;
    for id in ["combat", "economy", "farm"] {
        assert_eq!(saved.version_of(id), Some(ENGINE_VERSION), "{id}");
    }
    Ok(())
}

#[test]
fn automatic_reopen_preserves_empty_selection_dormant_versions_and_profile() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let history = "farm@9.0.0,other@0.1.0";
    let profile = WorldProfile::test().encode();
    make_save(
        dir,
        &[
            (ACTIVE_KEY, ""),
            (SAVED_PACKS_RECORD_KEY, history),
            (RECORD_KEY, &profile),
        ],
    )?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, grants()))?;
    assert!(auth.requirements().required.is_empty());
    assert!(auth.dormant_packs().iter().any(|id| id == "other"));
    auth.save_at_boundary(dir)?;
    drop(auth);
    let records = read_world_meta(dir)?.records;
    assert_eq!(records[ACTIVE_KEY], "");
    assert_eq!(records[SAVED_PACKS_RECORD_KEY], history);
    assert_eq!(
        WorldProfile::decode(&records[RECORD_KEY]).unwrap(),
        WorldProfile::test()
    );
    Ok(())
}

#[test]
fn missing_or_broken_selection_fails_without_changing_metadata() -> Result<()> {
    for (active, history, cause) in [
        (Some("other@0.1.0"), Some(""), "other"),
        (None, Some("other@0.1.0"), "other"),
        (Some("broken"), Some(""), ACTIVE_KEY),
        (Some(""), Some("broken"), SAVED_PACKS_RECORD_KEY),
        (Some("machine@0.2.0"), Some(""), "不完整"),
    ] {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let records: Vec<_> = [(ACTIVE_KEY, active), (SAVED_PACKS_RECORD_KEY, history)]
            .into_iter()
            .filter_map(|(key, value)| value.map(|v| (key, v)))
            .collect();
        make_save(dir, &records)?;
        let before = read_world_meta(dir)?;
        let err = AuthorityService::open(AuthorityConfig::from_saved(dir, grants()))
            .err()
            .expect("应拒绝开档");
        assert!(err.to_string().contains(cause), "{err}");
        assert_eq!(read_world_meta(dir)?, before);
    }
    Ok(())
}

#[test]
fn explicit_reselection_keeps_the_newer_dormant_version() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    make_save(
        dir,
        &[
            (ACTIVE_KEY, "other@0.3.0"),
            (SAVED_PACKS_RECORD_KEY, "other@0.1.0"),
        ],
    )?;
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants()))?;
    auth.save_at_boundary(dir)?;
    drop(auth);
    let records = read_world_meta(dir)?.records;
    assert_eq!(records[ACTIVE_KEY], "");
    assert_eq!(records[SAVED_PACKS_RECORD_KEY], "other@0.3.0");
    Ok(())
}
