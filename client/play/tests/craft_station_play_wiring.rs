//! 工作台、合成工位与容器在 `mw-play` 层的接线集成测试：
//! 覆盖容器与合成器槽位契约、异常请求拒收、步长无关确定性、拆毁掉落守恒及 64 位 `Coord` 远坐标。

use mw_items::{ItemRegistry, ItemStack};
use mw_play::{
    default_blocks, default_items, Chest, Chests, Furnaces, CRAFTER_SLOTS, FURNACE_FUEL_SLOT,
    FURNACE_OUTPUT_SLOT, FURNACE_SLOTS,
};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::sync::Arc;

const FAR_X: mw_world::Coord = coord(1_000_000_003);
const FAR_Z: mw_world::Coord = coord(-1_000_000_005);

fn far_pos(dx: mw_world::Coord, y: mw_world::Coord, dz: mw_world::Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, y, FAR_Z + dz)
}

fn stack(items: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(items.id(key).unwrap(), count)
}

fn setup_far_world() -> (World, BlockPos) {
    let origin = far_pos(0, 1, 0);
    let mut world = World::new();
    world.insert_chunk(origin.chunk(), Chunk::filled(AIR));
    world.drain_events();
    (world, origin)
}

#[test]
fn crafter_and_storage_containers_wire_slots_and_reject_bad_ops() {
    let blocks = default_blocks().unwrap();
    let (items, _) = default_items().unwrap();
    let items = Arc::new(items);
    let mut chests = Chests::new(&blocks, items.clone());
    let (mut world, crafter_pos) = setup_far_world();
    let (chest_pos, stone_pos) = (far_pos(1, 1, 0), far_pos(2, 1, 0));
    let unloaded_pos = far_pos(64, 1, 64);
    world.set_block(crafter_pos, blocks.lookup("base:crafter").unwrap());
    world.set_block(chest_pos, blocks.lookup("base:chest").unwrap());
    world.set_block(stone_pos, blocks.lookup("base:stone").unwrap());
    world.drain_events();

    assert!(chests.is_chest(&world, crafter_pos) && chests.is_chest(&world, chest_pos));
    assert!(!chests.is_chest(&world, stone_pos) && !chests.is_chest(&world, unloaded_pos));
    assert!(chests.chest_at(&world, stone_pos).is_none());
    assert!(chests.chest_at(&world, unloaded_pos).is_none());

    let crafter = chests.chest_at(&world, crafter_pos).unwrap();
    let chest = chests.chest_at(&world, chest_pos).unwrap();
    assert_eq!(crafter.read().unwrap().slots().len(), CRAFTER_SLOTS);
    assert_eq!(chests.len(), 2);

    let (plank, over) = (stack(&items, "plank", 5), stack(&items, "plank", 70));
    {
        let mut c = crafter.write().unwrap();
        assert_eq!(c.set_slot(CRAFTER_SLOTS, Some(plank)), Some(plank));
        assert_eq!(c.set_slot(0, Some(over)), Some(stack(&items, "plank", 6)));
        assert_eq!(c.count_of(plank.item.0), 64);
        assert_eq!(c.set_slot(0, Some(stack(&items, "plank", 0))), None);
        assert_eq!(c.count_of(plank.item.0), 0);
        assert!(!c.restore_slots(vec![None; CRAFTER_SLOTS + 1]));
        assert!(c.restore_slots(vec![Some(plank); CRAFTER_SLOTS]));
        assert_eq!(c.total(), (CRAFTER_SLOTS as u32) * 5);
    }

    let mut scratch = Chest::new(3, items.clone());
    assert_eq!(scratch.set_slot(9, Some(plank)), Some(plank));
    assert!(scratch.restore_slots(vec![None, Some(plank), None]));
    assert_eq!(scratch.count_of(plank.item.0), 5);

    let stone_id = items.id("stone").unwrap().0;
    let stone_stack = Some(stack(&items, "stone", 12));
    chest.write().unwrap().set_slot(0, stone_stack);
    world.set_block(chest_pos, AIR);
    let events = world.drain_events();
    let drops = chests.on_events(&world, &events);
    assert_eq!(drops.len(), 1);
    assert_eq!(
        (drops[0].pos, &drops[0].items),
        (chest_pos, &vec![(stone_id, 12)])
    );
    assert!(chests.on_events(&world, &events).is_empty());
    assert_eq!(chests.len(), 1);
}

#[test]
fn furnace_stepping_is_step_independent_and_rejects_bad_slot_writes() {
    let blocks = default_blocks().unwrap();
    let (items, recipes) = default_items().unwrap();
    let furnace_block = blocks.lookup("base:furnace").unwrap();
    let (mut world_a, pos_a) = setup_far_world();
    let mut world_b = World::new();
    let pos_b = far_pos(1, 1, 0);
    world_b.insert_chunk(pos_b.chunk(), Chunk::filled(AIR));
    world_a.set_block(pos_a, furnace_block);
    world_b.set_block(pos_b, furnace_block);
    world_a.drain_events();
    world_b.drain_events();

    let (mut fa, mut fb) = (Furnaces::new(&blocks), Furnaces::new(&blocks));
    let cell_a = fa.furnace_at(&world_a, pos_a).unwrap();
    let cell_b = fb.furnace_at(&world_b, pos_b).unwrap();
    let (ore, coal) = (stack(&items, "copper_ore", 4), stack(&items, "coal", 2));
    let excess = stack(&items, "coal", 10);
    {
        let mut g = cell_a.write().unwrap();
        assert_eq!(g.set_slot(FURNACE_SLOTS, Some(ore), 64), Some(ore));
        assert_eq!(
            g.set_slot(FURNACE_OUTPUT_SLOT + 1, Some(coal), 64),
            Some(coal)
        );
        assert_eq!(
            g.set_slot(FURNACE_FUEL_SLOT, Some(excess), 4),
            Some(stack(&items, "coal", 6))
        );
        g.set_slot(0, Some(ore), 64);
        g.set_slot(FURNACE_FUEL_SLOT, Some(coal), 64);
    }
    {
        let mut g = cell_b.write().unwrap();
        g.set_slot(0, Some(ore), 64);
        g.set_slot(FURNACE_FUEL_SLOT, Some(coal), 64);
    }

    for _ in 0..120 {
        fa.step(&items, &recipes, 100);
    }
    for _ in 0..24 {
        fb.step(&items, &recipes, 500);
    }
    assert_eq!(*cell_a.read().unwrap(), *cell_b.read().unwrap());
    assert!(cell_a.read().unwrap().output.is_some());

    world_a.set_block(pos_a, AIR);
    let events = world_a.drain_events();
    let drops = fa.on_events(&world_a, &events);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].pos, pos_a);
    assert!(fa.on_events(&world_a, &events).is_empty() && fa.is_empty());
}

#[cfg(feature = "factory")]
fn station_registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    reg
}

#[cfg(feature = "factory")]
#[test]
fn station_recipe_assignment_rejects_invalid_targets_and_recipes() {
    let reg = station_registry();
    let mut ind = mw_play::Industry::new(&reg).unwrap();
    let (mut world, anvil_pos) = setup_far_world();
    let (kiln_pos, empty_pos, unloaded_pos) =
        (far_pos(1, 1, 0), far_pos(3, 1, 0), far_pos(-64, 1, -64));
    world.set_block(anvil_pos, reg.lookup("base:anvil").unwrap());
    world.set_block(kiln_pos, reg.lookup("base:earth_kiln").unwrap());
    let events = world.drain_events();
    assert!(ind.apply(&world, &events).is_empty());

    assert!(ind.set_machine_recipe(empty_pos, None).is_err());
    assert!(ind.set_machine_recipe(unloaded_pos, None).is_err());
    assert!(ind.set_machine_recipe(anvil_pos, Some(u32::MAX)).is_err());
    assert!(!ind.usable(empty_pos) && !ind.use_block(empty_pos));
    assert!(!ind.usable(unloaded_pos) && !ind.use_block(unloaded_pos));

    let kiln_recipe = ind.machine_recipe_options(kiln_pos)[0];
    let anvil_recipe = ind.machine_recipe_options(anvil_pos)[0];
    assert_ne!(kiln_recipe, anvil_recipe);
    assert!(ind
        .set_machine_recipe(anvil_pos, Some(kiln_recipe))
        .is_err());
    assert_eq!(ind.machine_recipe(anvil_pos), None);
    ind.set_machine_recipe(anvil_pos, Some(anvil_recipe))
        .unwrap();
    assert_eq!(ind.machine_recipe(anvil_pos), Some(anvil_recipe));
    ind.set_machine_recipe(anvil_pos, None).unwrap();
    assert_eq!(ind.machine_recipe(anvil_pos), None);
}

#[cfg(feature = "factory")]
#[test]
fn station_crafting_is_step_size_independent_at_far_coords() {
    let (items, _) = mw_content::default_items().unwrap();
    let reg = station_registry();
    let (mut world, kiln_pos) = setup_far_world();
    let mill_pos = far_pos(1, 1, 0);
    world.set_block(kiln_pos, reg.lookup("base:earth_kiln").unwrap());
    world.set_block(mill_pos, reg.lookup("base:grain_mill").unwrap());
    let events = world.drain_events();

    let mut ind_fine = mw_play::Industry::new(&reg).unwrap();
    let mut ind_coarse = mw_play::Industry::new(&reg).unwrap();
    assert!(ind_fine.apply(&world, &events).is_empty());
    assert!(ind_coarse.apply(&world, &events).is_empty());

    let (log, dirt) = (items.id("log").unwrap().0, items.id("dirt").unwrap().0);
    let charcoal = items.id("charcoal").unwrap().0;
    let (stone, polished) = (
        items.id("stone").unwrap().0,
        items.id("polished_stone").unwrap().0,
    );
    for ind in [&mut ind_fine, &mut ind_coarse] {
        ind.with_machine(kiln_pos, |m| {
            mw_machine::ItemIo::insert(m, log, 4);
            mw_machine::ItemIo::insert(m, dirt, 1);
        })
        .unwrap();
        ind.with_machine(mill_pos, |m| mw_machine::ItemIo::insert(m, stone, 4))
            .unwrap();
    }
    for _ in 0..300 {
        ind_fine.tick(0.1);
    }
    for _ in 0..60 {
        ind_coarse.tick(0.5);
    }
    assert!(ind_fine.now_ms().abs_diff(ind_coarse.now_ms()) <= 1);
    let snap = |ind: &mw_play::Industry| {
        (
            ind.read_machine(kiln_pos, |m| {
                (
                    m.input.count(log),
                    m.input.count(dirt),
                    m.output.count(charcoal),
                )
            }),
            ind.read_machine(mill_pos, |m| {
                (m.input.count(stone), m.output.count(polished))
            }),
        )
    };
    let (fine, coarse) = (snap(&ind_fine), snap(&ind_coarse));
    assert_eq!(fine, coarse);
    assert_eq!(fine, (Some((0, 0, 5)), Some((0, 4))));
}

#[cfg(feature = "factory")]
#[test]
fn station_break_returns_remaining_inputs_and_outputs_without_loss() {
    let (items, _) = mw_content::default_items().unwrap();
    let reg = station_registry();
    let mut ind = mw_play::Industry::new(&reg).unwrap();
    let (mut world, kiln_pos) = setup_far_world();
    world.set_block(kiln_pos, reg.lookup("base:earth_kiln").unwrap());
    let events = world.drain_events();
    assert!(ind.apply(&world, &events).is_empty());

    let (clay, brick) = (items.id("clay").unwrap().0, items.id("brick").unwrap().0);
    let brick_recipe = ind
        .shop
        .recipes_at(kiln_pos)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|&(id, _)| id == brick))
        .unwrap();
    ind.set_machine_recipe(kiln_pos, Some(brick_recipe.id))
        .unwrap();
    ind.with_machine(kiln_pos, |m| mw_machine::ItemIo::insert(m, clay, 3))
        .unwrap();
    ind.tick(10.0);
    world.set_block(kiln_pos, AIR);
    let break_events = world.drain_events();
    let drops = ind.apply(&world, &break_events);
    let count_of = |id: u32| -> u32 {
        drops
            .iter()
            .flat_map(|d| &d.items)
            .filter(|i| i.0 == id)
            .map(|i| i.1)
            .sum()
    };
    assert_eq!((count_of(brick), count_of(clay)), (2, 1));
    assert!(!ind.is_machine(kiln_pos));
    assert!(ind.apply(&world, &break_events).is_empty());
}
