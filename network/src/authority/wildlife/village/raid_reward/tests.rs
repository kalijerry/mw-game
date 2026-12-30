//! 村落劫掠胜利结算的权威奖励、存档及日志恢复回归覆盖。

use super::*;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::wildlife::village::Village;
use mw_combat::{RaidStepEvent, RaidTriggerArea, VillageRaidState};
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn test_state() -> AuthorityState {
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    let empty = Arc::new(NameTable::from_names(Vec::new()));
    AuthorityState::for_test(
        world,
        Arc::clone(&empty),
        empty,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    )
}

fn won_raid() -> VillageRaidSnapshot {
    let center: [mw_coord::Coord; 3] = [0, 64, 0];
    let raid = VillageRaidState::try_start(
        2,
        center,
        RaidTriggerArea {
            center,
            radius: 32,
            active_village: true,
        },
    )
    .unwrap()
    .with_timings(1, 100);
    let mut snapshot = VillageRaidSnapshot::new(raid);
    for wave in 1..=raid.total_waves {
        let RaidStepEvent::WaveStarted { total_enemies, .. } =
            snapshot.state.advance_ticks(1, true)
        else {
            panic!("expected an active wave");
        };
        snapshot
            .upsert_participant(17, total_enemies, wave)
            .unwrap();
        snapshot.upsert_participant(21, 0, wave).unwrap();
        snapshot.state.record_kills(total_enemies, true);
    }
    snapshot
}

#[test]
fn replay_and_reload_keep_the_original_victory_deadline() {
    let snapshot = won_raid();
    let dir = tempfile::tempdir().unwrap();
    let mut live = test_state();
    live.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    live.wildlife.tick(500).unwrap();
    let victory_ms = live.wildlife.environment().sim_ms();
    live.wildlife.tick(700).unwrap();

    assert!(live.settle_village_raid(1, victory_ms, &snapshot).unwrap());
    let live_village = &live.wildlife.village;
    assert_eq!(live_village.rev, 1);
    let mut store = MemoryStore::default();
    live_village.save(&mut store).unwrap();
    let saved = Village::open(&mut store).unwrap().encode();
    drop(live);

    let mut reloaded = test_state();
    reloaded.wildlife.tick(1_200).unwrap();
    reloaded.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    assert_eq!(recover(&mut reloaded, 0).unwrap().redone, 1);
    assert_eq!(reloaded.wildlife.village.encode(), saved);
    assert_eq!(recover(&mut reloaded, 0).unwrap().skipped, 1);

    reloaded.wildlife.village = Village::open(&mut store).unwrap();
    assert!(!reloaded
        .settle_village_raid(1, victory_ms, &snapshot)
        .unwrap());
    let reloaded_village = &reloaded.wildlife.village;
    let expires = victory_ms + 2_400_000;
    for player in [17, 21] {
        let view = reloaded_village.seen_by(player);
        assert_eq!(view.hero.unwrap().until_ms, expires);
        assert_eq!(view.hero_level(expires - 1), 2);
        assert_eq!(view.hero_level(expires), 0);
    }
    assert_eq!(reloaded_village.seen_by(30).hero, None);
    assert_eq!(reloaded_village.rev, 1);
}

#[test]
fn missing_sequence_and_incomplete_victory_are_refused() {
    let mut state = test_state();
    let snapshot = won_raid();
    let now = state.wildlife.environment().sim_ms();
    assert!(state.settle_village_raid(2, now, &snapshot).is_err());

    let mut incomplete = snapshot;
    incomplete.state.current_wave -= 1;
    incomplete.state.total_kills = 0;
    incomplete.participants.clear();
    assert!(incomplete.validate().is_ok());
    assert!(state.settle_village_raid(1, now, &incomplete).is_err());
    assert_eq!(state.wildlife.village.rev, 0);
    assert!(state.wildlife.village.heroes.is_empty());
}
