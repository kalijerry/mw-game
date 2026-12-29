//! 篝火直烤/浇灭/复燃/信号炊烟、坐垫坐下、蛋糕 7 次进食与比较器、草席床与睡眠比例集成测试。

use super::campfire::Campfires;
use super::camping::read_cake_comparator;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_coord::Coord;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_sandbox::campfire::{CAMPFIRE, CAMPFIRE_UNLIT};
use mw_sandbox::campfire_cook::{CAMPFIRE_COOK_MS, SMOKE_HEIGHT_NORMAL, SMOKE_HEIGHT_SIGNAL};
use mw_sandbox::camping::{CAKE, HAY_BALE};
use mw_session::PlayerId;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry, AIR};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn build_state() -> (AuthorityState, Registry) {
    let mut reg = Registry::new();
    mw_worldgen::Palette::register(&mut reg).unwrap();
    mw_sandbox::blocks::register_basic_blocks(&mut reg).unwrap();
    mw_sandbox::bed::register_bed_block(&mut reg).unwrap();
    mw_sandbox::campfire::register_campfire_blocks(&mut reg).unwrap();
    mw_sandbox::utility_blocks::register_utility_blocks(&mut reg).unwrap();
    mw_sandbox::camping::register_camping_tail(&mut reg).unwrap();

    let blocks = Arc::new(NameTable::from_registry(&reg));
    let (item_reg, _) = mw_sandbox::builtin().unwrap();
    let item_names = Arc::new(NameTable::from_names(
        item_reg
            .ids()
            .map(|id| item_reg.get(id).key.clone())
            .collect(),
    ));
    let mut set = ModuleSet::new();
    let chunk = Chunk::filled(AIR);
    set.add(TerrainModule::new(
        (*blocks).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let st = AuthorityState::for_test(
        world,
        blocks,
        item_names,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    (st, reg)
}

#[test]
fn campfire_cook_codec_and_smoke_height_above_hay_bale() {
    let (mut st, reg) = build_state();
    let fire_id = reg.lookup(CAMPFIRE).unwrap();
    let hay_id = reg.lookup(HAY_BALE).unwrap();
    let dirt_id = reg.lookup("base:dirt").unwrap();
    let unlit_id = reg.lookup(CAMPFIRE_UNLIT).unwrap();
    let pos: [Coord; 3] = [4, 5, 4];
    let below: [Coord; 3] = [4, 4, 4];

    st.land_block_edits(vec![
        (BlockPos::new(below[0], below[1], below[2]), dirt_id),
        (BlockPos::new(pos[0], pos[1], pos[2]), fire_id),
    ]);
    assert_eq!(st.campfire_smoke_height(pos), Some(SMOKE_HEIGHT_NORMAL));
    st.land_block_edits(vec![(BlockPos::new(below[0], below[1], below[2]), hay_id)]);
    assert_eq!(st.campfire_smoke_height(pos), Some(SMOKE_HEIGHT_SIGNAL));

    let dim = DimensionId::main();
    let mut cook = mw_sandbox::campfire_cook::CampfireCook::default();
    assert!(cook.push("raw_fish"));
    assert!(cook.push("raw_fish"));
    st.tools.campfires.cooking.insert(
        (dim.clone(), pos),
        super::campfire_cook::CookingFire {
            cook,
            last_ms: st.world.now_ms(),
        },
    );
    assert_eq!(st.tools.campfires.cook_len(&dim, pos), 2);
    let mut store = MemoryStore::default();
    st.tools.campfires.save(&mut store).unwrap();
    let loaded = Campfires::open(&mut store).unwrap();
    assert_eq!(loaded.cook_len(&dim, pos), 2);

    // 熄灭时停止推进；复燃后烤熟清空。
    st.land_block_edits(vec![(BlockPos::new(pos[0], pos[1], pos[2]), unlit_id)]);
    assert_eq!(st.campfire_smoke_height(pos), None);
    let entry = st
        .tools
        .campfires
        .cooking
        .get_mut(&(dim.clone(), pos))
        .unwrap();
    entry.last_ms = 0;
    st.step_campfire_cooking().unwrap();
    assert_eq!(st.tools.campfires.cook_len(&dim, pos), 2);

    st.land_block_edits(vec![(BlockPos::new(pos[0], pos[1], pos[2]), fire_id)]);
    assert!(
        st.tools
            .campfires
            .cooking
            .get_mut(&(dim.clone(), pos))
            .unwrap()
            .cook
            .advance(CAMPFIRE_COOK_MS)
            .len()
            == 2
    );
}

#[test]
fn cake_comparator_tracks_seven_bites_and_sleep_pct_gates_two_players() {
    let (mut st, reg) = build_state();
    let pos: [Coord; 3] = [2, 3, 2];
    for (idx, &cake) in mw_sandbox::camping::CAKE_BLOCKS.iter().enumerate() {
        let id = reg.lookup(cake).unwrap();
        st.land_block_edits(vec![(BlockPos::new(pos[0], pos[1], pos[2]), id)]);
        assert_eq!(read_cake_comparator(&st, pos), Some((7 - idx as u8) * 2));
    }
    st.land_block_edits(vec![(BlockPos::new(pos[0], pos[1], pos[2]), AIR)]);
    assert_eq!(read_cake_comparator(&st, pos), Some(0));
    assert!(reg.lookup(CAKE).is_some());

    // 两名在线玩家：100% 时单人不可跳夜，调整至 50% 时单人即可跳夜。
    let p1 = PlayerId(1);
    let p2 = PlayerId(2);
    let wall = st.server.started.elapsed().as_millis() as u64;
    for p in [p1, p2] {
        st.players.admit(p, None, [0.0, 64.0, 0.0], 0);
        st.life.vitals.admit(p.0, 0);
        st.life.diets.admit(p.0);
        st.online.active_players.insert(p, wall);
    }
    assert_eq!(
        st.server.srv_world.gamerules.players_sleeping_percentage,
        100
    );
    assert!(!st.all_asleep_with(p1));
    st.server.srv_world.gamerules.players_sleeping_percentage = 50;
    assert!(st.all_asleep_with(p1));
    st.server.srv_world.gamerules.players_sleeping_percentage = 101;
    assert!(!st.all_asleep_with(p1));
}

#[test]
fn campfire_cook_and_extinguish_defer_memory_mutation_until_commit() {
    use crate::authority::act_terrain::LocalTerrain;
    use crate::authority::act_views::DropsSnap;
    use crate::authority::fishing::Used;
    use crate::authority::hand_use::campfire_cook::{apply_effect, plan_cook_or_toggle};
    use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
    use mw_actions::base::BaseViews;
    use mw_items::ItemStack;
    use mw_mod_player::Mode;
    use std::collections::VecDeque;

    let (mut st, reg) = build_state();
    let fire_id = reg.lookup(CAMPFIRE).unwrap();
    let pos: [Coord; 3] = [4, 5, 4];
    st.land_block_edits(vec![(BlockPos::new(pos[0], pos[1], pos[2]), fire_id)]);

    let p = PlayerId(7);
    let feet = [4.5, 5.0, 4.5];
    st.players.admit(p, None, feet, 0);
    let fish = st.players.reg.id("raw_fish").unwrap();
    let shovel = st.players.reg.id("iron_shovel").unwrap();
    let mut core = st.players.core(p).unwrap().clone();
    core.mode = Mode::Survival;
    core.survival.inv.set(0, Some(ItemStack::new(fish, 1)));
    core.survival.inv.set(1, Some(ItemStack::new(shovel, 1)));
    core.survival.selected = 0;
    let mut pstate = mw_mod_player::PlayersState::new(st.players.reg.clone());
    pstate.insert(p.0, core, 0);

    // 预留一个变色篝火记录，验证熄灭计划失败/未提交前不会提前清空。
    let dim = DimensionId::main();
    st.tools.campfires.color.push(super::campfire::Burning {
        dim: dim.clone(),
        at: pos,
        by: p,
        until_ms: 9_999,
        next: VecDeque::new(),
        soil: false,
    });

    let tsnap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    let terrain = LocalTerrain::gather(
        tsnap,
        &st.catalog.block_table,
        &st.chunk_revs,
        [0, 0, 0],
        [8, 8, 8],
    );
    let boxes = st.chests.snap(&[]);
    let drops = DropsSnap::new(None, 0);
    let views = BaseViews {
        player: &pstate,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let used = plan_cook_or_toggle(&mut st, &views, p, pos).unwrap();
    assert!(matches!(used, Some(Used::Campfire(_, _))));
    assert_eq!(
        st.tools.campfires.cook_len(&dim, pos),
        0,
        "提交前不得写入挂烤"
    );
    assert_eq!(st.tools.campfires.color.len(), 1, "不得提前清掉变色");

    // 模拟提交成功后执行 apply_effect。
    if let Some(Used::Campfire(_, effect)) = used {
        apply_effect(&mut st, effect);
    }
    assert_eq!(st.tools.campfires.cook_len(&dim, pos), 1);

    // 切到铁铲熄灭：同样在提交前不清空 color，提交后才清空。
    let mut core = pstate.core(p.0).unwrap().clone();
    core.survival.selected = 1;
    pstate.insert(p.0, core, 1);
    let views = BaseViews {
        player: &pstate,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let used = plan_cook_or_toggle(&mut st, &views, p, pos).unwrap();
    assert!(matches!(used, Some(Used::Campfire(_, _))));
    assert_eq!(st.tools.campfires.color.len(), 1, "提交前不得清空火色");
    if let Some(Used::Campfire(_, effect)) = used {
        apply_effect(&mut st, effect);
    }
    assert!(st.tools.campfires.color.is_empty());

    // 站远超出触达导致 check_aim 失败：零污染。
    let mut core = pstate.core(p.0).unwrap().clone();
    core.pose.pos = [40.0, 5.0, 40.0];
    core.survival.selected = 0;
    pstate.insert(p.0, core, 2);
    let views = BaseViews {
        player: &pstate,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    assert!(plan_cook_or_toggle(&mut st, &views, p, pos).is_err());
    assert_eq!(st.tools.campfires.cook_len(&dim, pos), 1);
}
