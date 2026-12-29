//! 玩家表的单元测试。

use super::*;

fn players() -> Players {
    Players::new(Arc::new(mw_sandbox::builtin().unwrap().0), Arc::default())
}

#[test]
fn give_changes_revision_and_rejects_unknown_or_missing_player() {
    let mut p = players();
    let id = PlayerId(1);
    assert!(p.give(id, "stone", 1, 0).is_err(), "not admitted");
    p.admit(id, None, [0.0; 3], 0);
    let r0 = p.rev(id);
    let r1 = p.give(id, "base:stone", 5, 10).unwrap();
    assert!(r1 > r0);
    assert!(p.give(id, "base:nothing", 1, 11).is_err());
    assert!(p.give(id, "stone", 0, 12).is_err());
    assert_eq!(p.rev(id), r1, "rejections leave state untouched");
    assert!(p.core(id).is_some());
}

#[test]
fn full_inventory_rejects_whole_give() {
    let mut p = players();
    let id = PlayerId(1);
    p.admit(id, None, [0.0; 3], 0);
    let rev = p.rev(id);
    assert!(p.give(id, "stone", 1_000_000, 1).is_err());
    assert_eq!(p.rev(id), rev);
}

#[test]
fn dirty_tracks_saves_and_revision_never_regresses_after_reload() {
    let mut p = players();
    let id = PlayerId(1);
    p.admit(id, None, [0.0; 3], 0);
    assert_eq!(p.dirty().unwrap().len(), 1, "new player needs a first save");
    p.give(id, "stone", 1, 1).unwrap();
    let dirty = p.dirty().unwrap();
    let saved_rev = dirty[0].0.revision;
    p.mark_saved(&dirty);
    assert!(p.dirty().unwrap().is_empty());

    let mut q = players();
    q.admit(id, Some(dirty[0].0.clone()), [0.0; 3], 0);
    assert!(q.dirty().unwrap().is_empty(), "loaded shard is not dirty");
    let stable_before = q.stable_rev(id);
    q.with_stats_mut(id, true, |s| s.add_jump(3));
    assert_eq!(
        q.stable_rev(id),
        stable_before,
        "stats must not shift stable_rev"
    );
    let stats_dirty = q.dirty().unwrap();
    assert_eq!(stats_dirty.len(), 1);
    assert!(stats_dirty[0].0.revision > saved_rev);
    assert_eq!(stats_dirty[0].0.journal_rev, Some(stable_before));
    q.mark_saved(&stats_dirty);
    assert!(q.dirty().unwrap().is_empty());
    q.give(id, "stone", 1, 2).unwrap();
    assert!(q.dirty().unwrap()[0].0.revision > stats_dirty[0].0.revision);
}

fn players_with(records: &[(&str, &str)]) -> Players {
    let map: BTreeMap<String, String> = records
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    Players::for_world(
        Arc::new(mw_sandbox::builtin().unwrap().0),
        Arc::default(),
        &map,
    )
}

#[test]
fn for_world_admits_new_players_in_world_default_mode() {
    let id = PlayerId(1);
    let mut creative = players_with(&[(super::super::new_world::GAMEMODE_KEY, "creative")]);
    creative.admit(id, None, [0.0; 3], 0);
    assert_eq!(creative.core(id).unwrap().mode, Mode::Creative);

    let mut missing = players_with(&[]);
    missing.admit(id, None, [0.0; 3], 0);
    assert_eq!(missing.core(id).unwrap().mode, Mode::Survival);

    let mut survival = players_with(&[(super::super::new_world::GAMEMODE_KEY, "survival")]);
    survival.admit(id, None, [0.0; 3], 0);
    assert_eq!(survival.core(id).unwrap().mode, Mode::Survival);
}

#[test]
fn stored_player_mode_overrides_creative_world_default() {
    let id = PlayerId(1);
    let mut survival_world = players_with(&[]);
    survival_world.admit(id, None, [0.0; 3], 0);
    let saved = survival_world.dirty().unwrap()[0].0.clone();
    assert_eq!(saved.mode, StoreMode::Survival);

    let mut creative_world = players_with(&[(super::super::new_world::GAMEMODE_KEY, "creative")]);
    creative_world.admit(id, Some(saved), [0.0; 3], 0);
    assert_eq!(creative_world.core(id).unwrap().mode, Mode::Survival);
}
