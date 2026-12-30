//! `/spectatetp` 鉴权、`/give` 白名单标签解析、`MWO1` 状态行模式/极限标识与生态排除旁观回归测试。

use super::super::death_query;
use super::super::exec_srv;
use super::super::grants::CommandPerm;
use super::super::state::AuthorityState;
use super::ServerCommand;
use mw_cheats::{Difficulty, WorldOptions};
use mw_items::access_tags::{allowlist_contains, CAN_DESTROY_KEY, CAN_PLACE_ON_KEY};
use mw_mod_player::{Mode, PlayerCore, Pose};
use mw_mod_vitals::VitalsRec;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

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
fn death_query_status_emits_mode_and_hardcore_only_when_non_default() {
    let mut st = test_state();
    let p = PlayerId(1);
    let core = PlayerCore::new(Pose {
        pos: [0.0, 64.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
    });
    st.players.state.insert(p.0, core, 0);
    st.life
        .vitals
        .state
        .insert(p.0, VitalsRec::fresh(st.life.vitals.state.config()), 0);

    let default_status = death_query::status(&st, p);
    assert_eq!(default_status.lines().count(), 1);
    assert!(!default_status.contains("\nmode "));
    assert!(!default_status.contains("\nhardcore "));

    let mut adv = st.players.state.core(p.0).unwrap().clone();
    adv.mode = Mode::Adventure;
    st.players.state.insert(p.0, adv, 1);
    st.server.srv_world.world_options = WorldOptions {
        hardcore: true,
        difficulty: Difficulty::Hard,
        ..WorldOptions::default()
    };
    let adv_status = death_query::status(&st, p);
    assert!(adv_status.lines().any(|l| l == "mode adventure"));
    assert!(adv_status.lines().any(|l| l == "hardcore 1"));

    let mut spec = st.players.state.core(p.0).unwrap().clone();
    spec.mode = Mode::Spectator;
    st.players.state.insert(p.0, spec, 2);
    let spec_status = death_query::status(&st, p);
    assert!(spec_status.lines().any(|l| l == "mode spectator"));
    assert!(spec_status.lines().any(|l| l == "hardcore 1"));
}

#[test]
fn give_parses_can_destroy_and_can_place_on_and_rejects_invalid_tags() {
    let cmd =
        ServerCommand::parse("/give pickaxe 1 can_destroy=stone,base:iron_ore can_place_on=dirt")
            .unwrap();
    let ServerCommand::Give {
        item,
        count,
        ench,
        access,
    } = cmd
    else {
        panic!("expected Give");
    };
    assert_eq!(item, "pickaxe");
    assert_eq!(count, 1);
    assert!(ench.is_none());
    assert_eq!(access.len(), 2);
    let destroy = access
        .iter()
        .find(|(k, _)| k == CAN_DESTROY_KEY)
        .map(|(_, v)| v.as_slice())
        .unwrap();
    assert!(allowlist_contains(destroy, "base:stone"));
    assert!(allowlist_contains(destroy, "iron_ore"));
    let place = access
        .iter()
        .find(|(k, _)| k == CAN_PLACE_ON_KEY)
        .map(|(_, v)| v.as_slice())
        .unwrap();
    assert!(allowlist_contains(place, "base:dirt"));

    assert!(ServerCommand::parse("/give pickaxe 1 can_destroy=").is_err());
    assert!(ServerCommand::parse("/give pickaxe 1 can_destroy=stone,").is_err());
    assert!(ServerCommand::parse("/give pickaxe 1 unknown_tag=stone").is_err());
    assert!(ServerCommand::parse("/give pickaxe 1 can_destroy=stone can_destroy=dirt").is_err());
}

#[test]
fn spectatetp_requires_spectator_mode_and_moves_only_self() {
    use super::super::grants::hash_ticket;
    use super::super::TerrainModule;
    use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};

    let cmd = ServerCommand::parse("/spectatetp #2").unwrap();
    assert_eq!(cmd.required_perm(), CommandPerm::Player);
    assert!(ServerCommand::parse("/spectatetp").is_err());
    assert!(ServerCommand::parse("/spectatetp #1 #2").is_err());

    let names = vec!["base:air".to_owned(), "base:stone".to_owned()];
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    let c0 = ChunkPos::new(0, 4, 0);
    let blocks = Arc::new(mw_world::NameTable::from_names(names.clone()));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*blocks).clone(), [(c0, chunk)].into()));
    let mut st = AuthorityState::for_test(
        modules.build(WorldConfig::default()).unwrap(),
        blocks.clone(),
        blocks,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    let (p1, p2) = (PlayerId(1), PlayerId(2));
    let (t1, t2) = ([1u8; 32], [2u8; 32]);
    for y in [3, 4, 5] {
        st.grants
            .grant(hash_ticket(&t1), p1, 1, ChunkPos::new(0, y, 0))
            .unwrap();
        st.grants
            .grant(hash_ticket(&t2), p2, 1, ChunkPos::new(0, y, 0))
            .unwrap();
    }
    st.players.admit(p1, None, [0.5, 65.0, 0.5], 0);
    st.players.admit(p2, None, [8.5, 65.0, 8.5], 0);
    st.stand_for_test(p1, [0.5, 65.0, 0.5]);
    st.stand_for_test(p2, [8.5, 65.0, 8.5]);
    st.online.sessions.secure_verified(p1);
    st.online.sessions.authenticated(p1, 1).unwrap();
    let _ = st.online.sessions.submit(p1, OpId(1), Digest(0));

    // 非旁观玩家调用必须拒绝。
    let denied = exec_srv::target::spectate_teleport(&mut st, (p1, OpId(1), 0, Digest(0)), "#2");
    assert!(denied.is_err());

    // 旁观玩家可传送到其他在线玩家，不能传自己。
    let mut spec = st.players.state.core(p1.0).unwrap().clone();
    spec.mode = Mode::Spectator;
    st.players.state.insert(p1.0, spec, 1);
    assert!(
        exec_srv::target::spectate_teleport(&mut st, (p1, OpId(2), 0, Digest(0)), "#1").is_err()
    );
    let ok = exec_srv::target::spectate_teleport(&mut st, (p1, OpId(3), 0, Digest(0)), "#2");
    assert!(ok.is_ok(), "spectatetp failed: {ok:?}");
    assert_eq!(st.joined_feet(p1), Some([8.5, 65.0, 8.5]));
}
