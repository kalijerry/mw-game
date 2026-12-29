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

#[test]
fn adventure_blocks_bucket_and_farm_terrain_edits_without_allowlist() {
    use super::super::act_terrain::LocalTerrain;
    use super::super::act_views::DropsSnap;
    use super::super::command::AuthorityCommand;
    use super::super::exec_act::{check_use_terrain, run_act};
    use super::super::grants::hash_ticket;
    use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
    use super::super::TerrainModule;
    use mw_actions::base::BaseViews;
    use mw_items::{Catalog, ItemStack};
    use mw_mod_terrain::TerrainStage;
    use mw_session::{Digest, OpId};
    use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};

    let names = vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:water".to_owned(),
        "base:dirt".to_owned(),
    ];
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 0, 0), BlockId(1)); // stone at (1, 64, 0)
    chunk.set(LocalPos::new(0, 0, 1), BlockId(2)); // water at (0, 64, 1)
    chunk.set(LocalPos::new(1, 0, 1), BlockId(3)); // dirt at (1, 64, 1)
    let mut chunks = BTreeMap::new();
    chunks.insert(ChunkPos::new(0, 4, 0), chunk);

    let blocks = Arc::new(mw_world::NameTable::from_names(names.clone()));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*blocks).clone(), chunks));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut cat = Catalog::default();
    cat.append(
        r#"{"items":[{"key":"bucket","name":"Bucket","category":"other","stack":1},{"key":"bucket_water","name":"Water Bucket","category":"other","stack":1}]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    let (items, recipes) = cat.build().unwrap();
    let items = Arc::new(items);
    let item_names = Arc::new(mw_world::NameTable::from_names(vec![
        "base:bucket".into(),
        "base:bucket_water".into(),
    ]));
    let mut st = AuthorityState::for_test(
        world,
        blocks,
        item_names,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    st.players = super::super::players::Players::new(items.clone(), Arc::new(recipes));
    let p = PlayerId(5);
    let ticket = [5u8; 32];
    st.grants
        .grant(hash_ticket(&ticket), p, 1, ChunkPos::new(0, 4, 0))
        .unwrap();
    st.players.admit(p, None, [0.5, 64.0, 0.5], 0);
    st.ensure_player(p, &ticket, 0).unwrap();
    st.stand_for_test(p, [0.5, 64.0, 0.5]);

    let set_held = |st: &mut AuthorityState, stack: ItemStack| {
        let mut core = st.players.state.core(p.0).unwrap().clone();
        core.mode = Mode::Adventure;
        core.active_mut().inv.set(0, Some(stack));
        core.active_mut().selected = 0;
        st.players.state.insert(p.0, core, 1);
    };
    let block_at = |st: &AuthorityState, pos: [i64; 3]| {
        let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
        let c = ChunkPos::new(
            pos[0].div_euclid(16),
            pos[1].div_euclid(16),
            pos[2].div_euclid(16),
        );
        let l = LocalPos::new(
            pos[0].rem_euclid(16) as u8,
            pos[1].rem_euclid(16) as u8,
            pos[2].rem_euclid(16) as u8,
        );
        snap.chunks[&c].get(l)
    };
    let empty_id = items.id("bucket").unwrap();
    let water_id = items.id("bucket_water").unwrap();
    let use_cmd = |pos, face| AuthorityCommand::Use {
        pos,
        face,
        hand: 0,
        look: mw_world::LOOK_NONE,
        expect_chunk_rev: 0,
    };

    let run_use = |st: &mut AuthorityState, op: u64, pos, face| {
        if matches!(
            st.online.sessions.phase(p),
            mw_session::Phase::Suspended { .. }
        ) {
            st.online.sessions.resume(p, 1, 0, 0, 0).unwrap();
        } else {
            st.online.sessions.secure_verified(p);
            st.online.sessions.authenticated(p, 1).unwrap();
        }
        let _ = st.online.sessions.submit(p, OpId(op), Digest(0));
        run_act(
            st,
            &ticket,
            (p, OpId(op), Digest(0)),
            (&use_cmd(pos, face), false, None),
            0,
        )
    };

    // 无标签空桶舀水与满桶倒水均须拒绝且不改地形。
    set_held(&mut st, ItemStack::new(empty_id, 1));
    assert!(run_use(&mut st, 1, [0, 64, 1], 2).is_err());
    assert_eq!(block_at(&st, [0, 64, 1]), BlockId(2));

    set_held(&mut st, ItemStack::new(water_id, 1));
    assert!(run_use(&mut st, 2, [1, 64, 0], 2).is_err());
    assert_eq!(block_at(&st, [1, 65, 0]), BlockId(0));

    // 带 CanPlaceOn / CanDestroy 白名单时对应操作放行。
    let tagged_water = items
        .with_can_place_on(ItemStack::new(water_id, 1), &["base:stone"])
        .unwrap();
    set_held(&mut st, tagged_water);
    let r3 = run_use(&mut st, 3, [1, 64, 0], 2);
    assert!(r3.is_ok(), "tagged pour failed: {r3:?}");
    assert_eq!(block_at(&st, [1, 65, 0]), BlockId(2));

    let tagged_empty = items
        .with_can_destroy(ItemStack::new(empty_id, 1), &["base:water"])
        .unwrap();
    set_held(&mut st, tagged_empty);
    let r4 = run_use(&mut st, 4, [0, 64, 1], 2);
    assert!(r4.is_ok(), "tagged scoop failed: {r4:?}");
    assert_eq!(block_at(&st, [0, 64, 1]), BlockId(0));

    // 农耕（无白名单将 dirt 改为 farmland）拒绝；原地重写（无实际变化）放行。
    set_held(&mut st, ItemStack::new(empty_id, 1));
    let psnap = st.players.snap(p, Some([0.5, 64.0, 0.5]));
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let terrain = LocalTerrain::gather(
        snap,
        &st.catalog.block_table,
        &st.chunk_revs,
        [0, 64, 0],
        [2, 65, 2],
    );
    let boxes = st.chests.snap_at(&[], 0);
    let drops = DropsSnap::new(None, 0);
    let rules = st.place_rules();
    let views = BaseViews {
        player: &psnap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    let mut farm_stage = TerrainStage::default();
    farm_stage.set([1, 64, 1], BlockId(1));
    assert!(check_use_terrain(&st, &views, p, ([1, 64, 1], 0), &farm_stage).is_err());
    let mut noop_stage = TerrainStage::default();
    noop_stage.set([1, 64, 0], BlockId(1));
    assert!(check_use_terrain(&st, &views, p, ([1, 64, 0], 0), &noop_stage).is_ok());
}
