//! 村庄方块、居民作息、工位认领、交易接线与傀儡结构在 `mw-play` 层的集成测试。
//! 覆盖异常请求拒收、步长/时刻确定性、远坐标隔离及 64 位 `Coord` 约束。

mod kit;

use mw_items::{ItemStack, PlayerInv};
use mw_play::village::{Profession, Side};
use mw_play::{default_blocks, default_items, Mode, Survival, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_village::village_styles::WorkstationKind;
use mw_village::villager_life::{
    choose_activity, day_phase, match_iron_golem_pattern, match_snow_golem_pattern, try_breed,
    DayPhase, LifeRecord, RestockTracker, VillagerActivity, BREED_FOOD_THRESHOLD,
    CARVED_GOURD_BLOCK, IRON_BLOCK_ID, SNOW_BLOCK_ID,
};
use mw_village::{walk_villager, VillageState, Walker, VILLAGER_STEP_MS};
use mw_world::environment::DEFAULT_DAY_MS;
use mw_world::{coord, BlockAccess, BlockPos, BlockRegistry, Chunk, Coord, World, AIR};

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Z: Coord = coord(-1_000_000_005);
fn far_pos(dx: Coord, y: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, y, FAR_Z + dz)
}

fn setup_game() -> VoxelGame {
    kit::blank_remote(&Models::default())
}

fn survival<'a>(inv: &'a mut PlayerInv, items: &'a mw_items::ItemRegistry) -> Survival<'a> {
    Survival {
        inv,
        items,
        mode: Mode::Survival,
    }
}

#[test]
fn village_workstations_and_golem_patterns_wire_at_far_coords() {
    let blocks = default_blocks().unwrap();

    // 13 种工位与 13 行当一一对应，含 grindstone/decarver 别名解析。
    assert_eq!(WorkstationKind::ALL.len(), Profession::ALL.len());
    for (ws, prof) in WorkstationKind::ALL.iter().zip(Profession::ALL.iter()) {
        assert_eq!(ws.profession(), *prof);
        assert_eq!(WorkstationKind::for_profession(*prof), *ws);
        assert_eq!(WorkstationKind::from_block_id(ws.block_id()), Some(*ws));
    }
    assert_eq!(
        WorkstationKind::from_block_id("decarver"),
        Some(WorkstationKind::Grindstone)
    );
    assert_eq!(WorkstationKind::from_block_id("unknown_station"), None);

    // 核心底座方块可从 mw-play 默认注册表查出。
    for key in [
        "base:composter",
        "base:blast_furnace",
        "base:smoker",
        "base:loom",
        "base:cartography_table",
        "base:brewing_stand",
        "base:cauldron",
        "base:iron_block",
        "base:snow",
    ] {
        assert!(blocks.lookup(key).is_some(), "缺少底座方块 {key}");
    }

    // 在 64 位远坐标区块中匹配铁傀儡（X/Z 双轴）与雪傀儡结构。
    let iron = blocks.lookup("base:iron_block").unwrap();
    let snow = blocks.lookup("base:snow").unwrap();
    let stone = blocks.lookup("base:stone").unwrap();
    let mut world = World::new();
    let base = far_pos(0, 10, 0);
    world.insert_chunk(base.chunk(), Chunk::filled(AIR));
    world.set_block(base, iron);
    world.set_block(far_pos(0, 11, 0), iron);
    world.set_block(far_pos(-1, 11, 0), iron);
    world.set_block(far_pos(1, 11, 0), iron);
    world.set_block(far_pos(0, 12, 0), stone);

    fn read_golem<'a>(
        w: &'a World,
        b: mw_world::BlockId,
        k: &'static str,
        h: mw_world::BlockId,
    ) -> impl Fn([Coord; 3]) -> Option<&'static str> + 'a {
        move |p: [Coord; 3]| match w.block(BlockPos::new(p[0], p[1], p[2])) {
            Some(id) if id == b => Some(k),
            Some(id) if id == h => Some(CARVED_GOURD_BLOCK),
            _ => None,
        }
    }
    let head = [FAR_X, 12, FAR_Z];
    assert!(
        match_iron_golem_pattern(head, read_golem(&world, iron, IRON_BLOCK_ID, stone)).is_some()
    );
    assert!(match_iron_golem_pattern(
        [FAR_X, 11, FAR_Z],
        read_golem(&world, iron, IRON_BLOCK_ID, stone)
    )
    .is_none());
    world.set_block(far_pos(-1, 11, 0), AIR);
    world.set_block(far_pos(1, 11, 0), AIR);
    world.set_block(far_pos(0, 11, -1), iron);
    world.set_block(far_pos(0, 11, 1), iron);
    assert!(
        match_iron_golem_pattern(head, read_golem(&world, iron, IRON_BLOCK_ID, stone)).is_some()
    );
    world.set_block(far_pos(0, 11, 1), AIR);
    assert!(
        match_iron_golem_pattern(head, read_golem(&world, iron, IRON_BLOCK_ID, stone)).is_none()
    );
    world.set_block(far_pos(4, 10, 0), snow);
    world.set_block(far_pos(4, 11, 0), snow);
    world.set_block(far_pos(4, 12, 0), stone);
    assert!(match_snow_golem_pattern(
        [FAR_X + 4, 12, FAR_Z],
        read_golem(&world, snow, SNOW_BLOCK_ID, stone)
    )
    .is_some());
}

#[test]
fn village_adopt_rejects_corrupt_bytes_and_invalid_trades() {
    let (items, _) = default_items().unwrap();
    let (mut inv, mut game) = (PlayerInv::new(), setup_game());
    let mut s = survival(&mut inv, &items);
    assert_eq!(game.coins(), 0);
    assert!(game.villager(42).is_none() && game.trader_summary(42).is_none());
    assert!(game.villager_offers(42, &s).is_empty());
    assert!(!game.trade(42, "no_such_offer", &mut s));
    assert!(!game.trade_batch(42, "no_such_offer", 0, &mut s));
    // 采纳远坐标村庄状态，损坏字节不得覆盖既有状态。
    let home = [FAR_X, 64, FAR_Z];
    let mut state = VillageState::default();
    state.coins = 50;
    state.settle(1, home);
    game.adopt_village(&state.encode());
    assert_eq!((game.coins(), game.villager(1).unwrap().home), (50, home));
    let summary = game.trader_summary(1).unwrap();
    assert!(!summary.is_wandering && summary.xp == 0);
    assert_eq!(summary.profession, Some(Profession::Farmer));
    game.adopt_village(b"not-a-valid-village-payload");
    assert_eq!((game.coins(), game.villager(1).unwrap().home), (50, home));
    // 异常商人编号、未知条目与空背包快捷手数均拒收。
    assert!(!game.trade(999, "no_such_offer", &mut s));
    assert!(!game.trade(1, "no_such_offer", &mut s));
    assert!(!game.trade_batch(1, "no_such_offer", 0, &mut s));
    let sell = game
        .villager_offers(1, &s)
        .into_iter()
        .find(|o| o.side == Side::Sell)
        .unwrap();
    assert!(!sell.ready && sell.quick_lots == 0);
    assert!(!game.trade(1, &sell.offer, &mut s));
    assert!(!game.trade_batch(1, &sell.offer, 0, &mut s));
    assert_eq!((game.coins(), game.trader_summary(1).unwrap().xp), (50, 0));
}

#[test]
fn village_trade_and_batch_exhaust_daily_window_atomically() {
    let (items, _) = default_items().unwrap();
    let (mut inv, mut game) = (PlayerInv::new(), setup_game());
    let mut s = survival(&mut inv, &items);
    let mut state = VillageState::default();
    state.settle(7, [FAR_X, 64, FAR_Z]);
    game.adopt_village(&state.encode());
    let book = mw_village::OfferBook::with_present_items(
        mw_village::OFFERS_JSON,
        mw_village::OPTIONAL_OFFERS_JSON,
        |k| items.id(k).is_some(),
    )
    .unwrap();
    let row = game
        .villager_offers(7, &s)
        .into_iter()
        .find(|o| o.side == Side::Sell && o.predictable)
        .unwrap();
    let def = book.get(&row.offer).unwrap();
    let item_id = items.id(&def.item).unwrap();
    let (total_need, max_stack) = (def.count * def.daily_limit, items.max_stack(item_id).max(1));
    let mut left = total_need;
    while left > 0 {
        let n = left.min(max_stack);
        s.inv.give(&items, ItemStack::new(item_id, n));
        left -= n;
    }
    // 联机端发出交易请求返回真，服务端同步前不提前改写本地状态。
    assert!(game.trade(7, &row.offer, &mut s));
    assert_eq!((game.coins(), game.trader_summary(7).unwrap().xp), (0, 0));
    assert_eq!(s.inv.inv.count(item_id), total_need);
    // 权威账本原子成交并耗尽当期窗口，再同步回客户端。
    let (day, slot) = mw_village::day_window(0, DEFAULT_DAY_MS);
    let q1 = state
        .quote_at(&book, 7, &row.offer, 1, 0, day, slot, 0)
        .unwrap();
    assert!(state.try_commit(&book, 7, &q1).is_ok());
    if def.daily_limit > 1 {
        let n = def.daily_limit - 1;
        let qr = state
            .quote_at(&book, 7, &row.offer, n, 0, day, slot, 0)
            .unwrap();
        assert!(state.try_commit(&book, 7, &qr).is_ok());
    }
    let (xp_done, coins_done) = (state.member(7).unwrap().xp, state.coins);
    assert!(coins_done > 0 && xp_done > 0);
    assert!(state
        .quote_at(&book, 7, &row.offer, 1, 0, day, slot, 0)
        .is_err());
    game.adopt_village(&state.encode());
    assert_eq!(
        (game.coins(), game.trader_summary(7).unwrap().xp),
        (coins_done, xp_done)
    );
    let r = game
        .villager_offers(7, &s)
        .into_iter()
        .find(|o| o.offer == row.offer)
        .unwrap();
    assert!(r.sold_out && !r.ready && r.remaining == 0);
    assert!(!game.trade(7, &row.offer, &mut s) && !game.trade_batch(7, &row.offer, 0, &mut s));
    assert_eq!(
        (game.coins(), game.trader_summary(7).unwrap().xp),
        (coins_done, xp_done)
    );
}

#[test]
fn village_life_schedule_restock_breed_and_far_walk_are_deterministic() {
    let day = DEFAULT_DAY_MS;
    assert_eq!(day_phase(day * 6 / 24, day), DayPhase::Wake);
    assert_eq!(day_phase(day * 9 / 24, day), DayPhase::Work);
    assert_eq!(day_phase(day * 12 / 24, day), DayPhase::Gather);
    assert_eq!(day_phase(day * 18 / 24, day), DayPhase::Idle);
    assert_eq!(day_phase(day * 22 / 24, day), DayPhase::Sleep);
    assert_eq!(
        choose_activity(DayPhase::Work, true),
        VillagerActivity::Flee
    );

    let mut restock = RestockTracker::default();
    assert!(!restock.try_restock(day * 9 / 24, day, false, DayPhase::Work));
    assert!(!restock.try_restock(day * 22 / 24, day, true, DayPhase::Sleep));
    assert!(restock.try_restock(day * 9 / 24, day, true, DayPhase::Work));
    assert!(!restock.try_restock(day * 10 / 24, day, true, DayPhase::Work));
    assert!(restock.try_restock(day * 15 / 24, day, true, DayPhase::Work));
    assert!(!restock.try_restock(day * 16 / 24, day, true, DayPhase::Work));
    assert!(restock.try_restock(day + day * 9 / 24, day, true, DayPhase::Work));

    // 工位认领与经验锁职。
    let mut child = LifeRecord::new_adult(1);
    child.is_child = true;
    assert!(!child.claim_workstation([FAR_X, 64, FAR_Z], WorkstationKind::Loom));
    let mut adult = LifeRecord::new_adult(2);
    assert!(adult.claim_workstation([FAR_X, 64, FAR_Z], WorkstationKind::Loom));
    assert_eq!(adult.profession, Some(Profession::Shepherd));
    adult.release_workstation();
    assert_eq!(adult.profession, None);
    assert!(adult.claim_workstation([FAR_X, 64, FAR_Z], WorkstationKind::Composter));
    adult.xp = 10;
    assert!(!adult.claim_workstation([FAR_X + 1, 64, FAR_Z], WorkstationKind::Barrel));
    adult.release_workstation();
    assert_eq!(adult.profession, Some(Profession::Farmer));

    // 繁殖条件与食物扣除。
    let (mut p1, mut p2) = (LifeRecord::new_adult(10), LifeRecord::new_adult(11));
    assert!(try_breed(&mut p1, &mut p2, 1, 12).is_none());
    p1.food_points = BREED_FOOD_THRESHOLD;
    p2.food_points = BREED_FOOD_THRESHOLD;
    assert!(try_breed(&mut p1, &mut p2, 0, 12).is_none());
    assert!(try_breed(&mut p1, &mut p2, 1, 12).unwrap().is_child);
    assert_eq!((p1.food_points, p2.food_points), (0, 0));

    // 64 位远坐标与原点村民行走相对位移完全一致。
    let flat = |p: [Coord; 3]| {
        Some(mw_behavior::Cell {
            solid: p[1] <= 0,
            liquid: false,
            top_mm: if p[1] <= 0 { 1_000 } else { 0 },
        })
    };
    let run = |home: [Coord; 3]| {
        let base = [home[0] * 1_000, home[1] * 1_000, home[2] * 1_000];
        let mut feet = [base[0] + 500, base[1], base[2] + 500];
        let mut yaw = 0;
        let who = Walker { seed: 77, id: 9 };
        assert_eq!(walk_villager(who, home, 0, 0, feet, yaw, &flat), (feet, 0));
        for step in 0..40_u64 {
            let now = step * VILLAGER_STEP_MS;
            (feet, yaw) = walk_villager(who, home, now, VILLAGER_STEP_MS, feet, yaw, &flat);
        }
        (
            [feet[0] - base[0], feet[1] - base[1], feet[2] - base[2]],
            yaw,
        )
    };
    assert_eq!(run([0, 1, 0]), run([FAR_X, 1, FAR_Z]));
}
