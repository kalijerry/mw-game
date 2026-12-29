use crate::authority::command::AuthorityCommand;
use crate::authority::exec_act::run_act;
use crate::authority::grants::{hash_ticket, CommandPerm};
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use crate::authority::wildlife::Wildlife;
use mw_coord::Coord;
use mw_items::{Catalog, ItemStack};
use mw_mod_player::Mode;
use mw_runtime::{ActorSpec, MemoryStore, ModuleSet, Residency, WorldConfig};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

const PLAYER: PlayerId = PlayerId(9);
const TICKET: [u8; 32] = [9u8; 32];

const TEST_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 1_000,
    speed_mm_s: 0,
    residency: Residency::Persistent,
};

fn build_state(
    grant_creative: bool,
) -> (
    AuthorityState,
    Arc<mw_items::ItemRegistry>,
    Arc<mw_items::RecipeRegistry>,
) {
    let names = vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:water".to_owned(),
    ];
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(2, 0, 0), BlockId(1)); // stone ground at (2, 64, 0)
    chunk.set(LocalPos::new(2, 1, 0), BlockId(1)); // stone wall at (2, 65, 0)
    chunk.set(LocalPos::new(0, 0, 2), BlockId(2)); // water at (0, 64, 2)
    chunk.set(LocalPos::new(1, 0, 2), BlockId(1)); // bank stone beside water at (1, 64, 2)
    let mut chunks = BTreeMap::new();
    let home = ChunkPos::new(0, 4, 0);
    chunks.insert(home, chunk);

    let blocks = Arc::new(mw_world::NameTable::from_names(names));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*blocks).clone(), chunks));
    let world = modules.build(WorldConfig::default()).unwrap();

    let mut cat = Catalog::default();
    let enabled = ["husbandry", "combat"];
    mw_packs::spawn_eggs::append_for_ids(&mut cat, &enabled).unwrap();
    let (items, recipes) = cat.build().unwrap();
    let items = Arc::new(items);
    let recipes = Arc::new(recipes);
    let item_names = Arc::new(mw_world::NameTable::from_names(
        items
            .ids()
            .map(|id| format!("base:{}", items.get(id).key))
            .collect(),
    ));

    let mut st = AuthorityState::for_test(
        world,
        blocks,
        item_names,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    st.players = Players::new(items.clone(), recipes.clone());

    let extra_kinds: Vec<(&'static str, ActorSpec)> =
        ["base:fauna_boar", "base:fauna_frog", "base:mob_wanderer"]
            .into_iter()
            .map(|k| (k, TEST_SPEC))
            .collect();
    let mut loaded = BTreeSet::new();
    loaded.insert(home);
    st.wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        0,
        0,
        &loaded,
        Default::default(),
        &extra_kinds,
    )
    .unwrap();

    st.grants
        .grant(hash_ticket(&TICKET), PLAYER, 1, home)
        .unwrap();
    if grant_creative {
        st.grants.grant_command(PLAYER, CommandPerm::Creative);
    }
    st.players.admit(PLAYER, None, [0.5, 64.0, 0.5], 0);
    st.ensure_player(PLAYER, &TICKET, 0).unwrap();
    st.stand_for_test(PLAYER, [0.5, 64.0, 0.5]);
    (st, items, recipes)
}

fn set_held(
    st: &mut AuthorityState,
    mode: Mode,
    items: &mw_items::ItemRegistry,
    key: &str,
    n: u32,
) {
    let mut core = st.players.state.core(PLAYER.0).unwrap().clone();
    core.mode = mode;
    let id = items
        .id(key)
        .unwrap_or_else(|| panic!("missing item {key}"));
    core.active_mut().inv.set(0, Some(ItemStack::new(id, n)));
    core.active_mut().selected = 0;
    st.players.state.insert(PLAYER.0, core, 1);
}

fn held_count(st: &AuthorityState, items: &mw_items::ItemRegistry, key: &str) -> u32 {
    let id = items.id(key).unwrap();
    st.players
        .state
        .core(PLAYER.0)
        .unwrap()
        .active()
        .inv
        .get(0)
        .filter(|s| s.item == id)
        .map_or(0, |s| s.count)
}

fn use_at(st: &mut AuthorityState, op: u64, pos: [Coord; 3], face: u8) -> anyhow::Result<()> {
    if matches!(
        st.online.sessions.phase(PLAYER),
        mw_session::Phase::Suspended { .. }
    ) {
        st.online.sessions.resume(PLAYER, 1, 0, op, 0).unwrap();
    } else {
        st.online.sessions.secure_verified(PLAYER);
        st.online.sessions.authenticated(PLAYER, 1).unwrap();
    }
    let _ = st.online.sessions.submit(PLAYER, OpId(op), Digest(0));
    let cmd = AuthorityCommand::Use {
        pos,
        face,
        hand: 0,
        look: mw_world::LOOK_NONE,
        expect_chunk_rev: 0,
    };
    run_act(
        st,
        &TICKET,
        (PLAYER, OpId(op), Digest(0)),
        (&cmd, false, None),
        op,
    )
    .map(|_| ())
}

#[test]
fn creative_spawns_on_ground_and_side_without_consuming() {
    let (mut st, items, _) = build_state(true);
    set_held(&mut st, Mode::Creative, &items, "spawn_egg_fauna_boar", 1);
    use_at(&mut st, 1, [2, 65, 0], 2).unwrap(); // top face -> (2.5, 66.0, 0.5)
    assert_eq!(held_count(&st, &items, "spawn_egg_fauna_boar"), 1);
    let spawned = st.wildlife.active_actors();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].1, "base:fauna_boar");
    assert_eq!(spawned[0].2, [2_500, 66_000, 500]);

    use_at(&mut st, 2, [2, 65, 0], 1).unwrap(); // -X side -> (1.5, 65.0, 0.5)
    assert_eq!(held_count(&st, &items, "spawn_egg_fauna_boar"), 1);
    let spawned = st.wildlife.active_actors();
    assert_eq!(spawned.len(), 2);
    assert!(spawned.iter().any(|a| a.2 == [1_500, 65_000, 500]));
}

#[test]
fn survival_spawns_once_and_consumes_one_egg() {
    let (mut st, items, recipes) = build_state(true);
    let egg = items.id("spawn_egg_villager").unwrap();
    assert!(recipes.makers(egg).is_empty());
    set_held(&mut st, Mode::Survival, &items, "spawn_egg_villager", 2);
    use_at(&mut st, 1, [2, 65, 0], 2).unwrap();
    assert_eq!(held_count(&st, &items, "spawn_egg_villager"), 1);
    let spawned = st.wildlife.active_actors();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].1, "base:villager");
}

#[test]
fn water_allows_aquatic_and_rejects_land_creatures_without_consuming() {
    let (mut st, items, _) = build_state(true);
    // 陆地生物点水面不放进水里、不扣数量。
    set_held(&mut st, Mode::Survival, &items, "spawn_egg_fauna_boar", 2);
    use_at(&mut st, 1, [0, 64, 2], 2).unwrap();
    assert!(st.wildlife.active_actors().is_empty());
    assert_eq!(held_count(&st, &items, "spawn_egg_fauna_boar"), 2);

    // 陆地生物点岸边方块侧面（相邻格是水）同样不放进水里。
    use_at(&mut st, 2, [1, 64, 2], 1).unwrap();
    assert!(st.wildlife.active_actors().is_empty());
    assert_eq!(held_count(&st, &items, "spawn_egg_fauna_boar"), 2);

    // 水生生物点水面直接放进水里并扣一枚。
    set_held(&mut st, Mode::Survival, &items, "spawn_egg_fauna_frog", 2);
    use_at(&mut st, 3, [0, 64, 2], 2).unwrap();
    assert_eq!(held_count(&st, &items, "spawn_egg_fauna_frog"), 1);
    let spawned = st.wildlife.active_actors();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].1, "base:fauna_frog");
    assert_eq!(spawned[0].2, [500, 64_000, 2_500]);
}

#[test]
fn player_without_creative_perm_is_rejected_without_consuming() {
    let (mut st, items, _) = build_state(false);
    set_held(&mut st, Mode::Survival, &items, "spawn_egg_villager", 3);
    assert!(use_at(&mut st, 1, [2, 65, 0], 2).is_err());
    assert!(st.wildlife.active_actors().is_empty());
    assert_eq!(held_count(&st, &items, "spawn_egg_villager"), 3);

    // 非房主即使处于创造模式，没有 CommandPerm::Creative 也必须拒绝。
    set_held(&mut st, Mode::Creative, &items, "spawn_egg_villager", 3);
    assert!(use_at(&mut st, 2, [2, 65, 0], 2).is_err());
    assert!(st.wildlife.active_actors().is_empty());
    assert_eq!(held_count(&st, &items, "spawn_egg_villager"), 3);
}

#[test]
fn host_in_creative_without_cheats_may_place_without_consuming() {
    let (mut st, items, _) = build_state(false);
    st.grants.set_host(PLAYER, false);
    set_held(&mut st, Mode::Creative, &items, "spawn_egg_villager", 1);
    use_at(&mut st, 1, [2, 65, 0], 2).unwrap();
    assert_eq!(held_count(&st, &items, "spawn_egg_villager"), 1);
    let spawned = st.wildlife.active_actors();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].1, "base:villager");
}

#[test]
fn peaceful_difficulty_blocks_hostile_egg_without_consuming() {
    let (mut st, items, _) = build_state(true);
    st.server.srv_world.difficulty = mw_cheats::Difficulty::Peaceful;
    set_held(&mut st, Mode::Survival, &items, "spawn_egg_mob_wanderer", 2);
    assert!(use_at(&mut st, 1, [2, 65, 0], 2).is_err());
    assert!(st.wildlife.active_actors().is_empty());
    assert_eq!(held_count(&st, &items, "spawn_egg_mob_wanderer"), 2);
}
