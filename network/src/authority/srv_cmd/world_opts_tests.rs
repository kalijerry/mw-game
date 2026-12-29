//! `/difficulty` 持久化、极限硬核锁定、游戏模式指令权限与旁观/冒险权威语义测试。

use super::super::grants::CommandPerm;
use super::super::srv_cmd_parse::ServerWorldState;
use super::super::state::AuthorityState;
use super::{extra, ServerCommand};
use mw_cheats::{Cheat, Difficulty, GameMode, WorldOptions, WORLD_OPTIONS_DOMAIN};
use mw_mod_player::{Mode, PlayerCore, Pose};
use mw_mod_vitals::{DamageSource, VitalsRec};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{SaveError, StateStore};
use mw_session::PlayerId;
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[derive(Default)]
struct MemStore(BTreeMap<String, Vec<u8>>);

impl StateStore for MemStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.0.remove(domain);
        Ok(())
    }
}

fn test_state() -> AuthorityState {
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    let empty = Arc::new(NameTable::from_names(Vec::new()));
    AuthorityState::for_test(
        world,
        empty.clone(),
        empty,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    )
}

#[test]
fn difficulty_persists_across_save_and_load() {
    let mut st = test_state();
    let receipt = extra::run_difficulty(&mut st, Some(Difficulty::Hard)).unwrap();
    assert_eq!(receipt.message, "difficulty set to hard");

    let mut store = MemStore::default();
    st.server.srv_world.save_rules(&mut store).unwrap();
    assert!(store.0.contains_key(WORLD_OPTIONS_DOMAIN));

    let mut loaded = ServerWorldState::default();
    loaded.load_world_options(&mut store, None).unwrap();
    assert_eq!(loaded.difficulty, Difficulty::Hard);
    assert_eq!(
        loaded.world_options.effective_difficulty(),
        Difficulty::Hard
    );
}

#[test]
fn hardcore_locks_difficulty_and_persists_fallen_players() {
    let mut st = test_state();
    st.server.srv_world.world_options = WorldOptions {
        hardcore: true,
        difficulty: Difficulty::Peaceful,
        ..WorldOptions::default()
    };
    st.server.srv_world.difficulty = st.server.srv_world.world_options.effective_difficulty();
    st.server.srv_world.hardcore_fallen.insert(9);

    let q = extra::run_difficulty(&mut st, None).unwrap();
    assert_eq!(q.message, "difficulty is hard (hardcore)");
    assert!(extra::run_difficulty(&mut st, Some(Difficulty::Easy)).is_err());
    assert!(extra::run_difficulty(&mut st, Some(Difficulty::Hard)).is_ok());

    let mut store = MemStore::default();
    st.server.srv_world.save_rules(&mut store).unwrap();
    let mut loaded = ServerWorldState::default();
    loaded.load_world_options(&mut store, None).unwrap();
    assert!(loaded.world_options.hardcore);
    assert_eq!(loaded.difficulty, Difficulty::Hard);
    assert!(loaded.hardcore_fallen.contains(&9));
}

#[test]
fn gamemode_commands_parse_and_require_creative_perm() {
    for (line, expected) in [
        ("/gamemode adventure", GameMode::Adventure),
        ("/gm a", GameMode::Adventure),
        ("/gamemode 2", GameMode::Adventure),
        ("/gamemode spectator", GameMode::Spectator),
        ("/gm sp", GameMode::Spectator),
        ("/gamemode 3", GameMode::Spectator),
    ] {
        let cmd = ServerCommand::parse(line).unwrap();
        assert_eq!(cmd, ServerCommand::Cheat(Cheat::Gamemode(expected)));
        assert_eq!(cmd.required_perm(), CommandPerm::Creative);
    }
}

#[test]
fn spectator_is_exempt_from_non_command_damage() {
    let mut st = test_state();
    let mut core = PlayerCore::new(Pose {
        pos: [0.0, 64.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
    });
    core.mode = Mode::Spectator;
    st.players.state.insert(1, core, 0);
    let rec = VitalsRec::fresh(st.life.vitals.state.config());
    st.life.vitals.state.insert(1, rec, 0);
    let plan = st.plan_hurt(PlayerId(1), 5, DamageSource::Fall).unwrap();
    assert!(plan.is_empty());
    assert!(st.spectator(PlayerId(1)));
}
