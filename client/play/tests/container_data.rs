//! 箱、炉里的带数据物品：按值归并，普通搬运不碰，区块换出换入不丢。
use mw_items::{ItemData, ItemRegistry, ItemStack, TOOL_WEAR_KEY};
use mw_play::{Chest, Furnace};
use mw_world::{BlockPos, BlockRegistry};
use std::sync::Arc;

fn tagged(items: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    items.with_entry(
        ItemStack::new(items.id(key).unwrap(), 1),
        TOOL_WEAR_KEY,
        Some(n.to_le_bytes().to_vec()),
    )
}
fn assert_wear(items: &ItemRegistry, s: ItemStack, n: u32) {
    assert_eq!(s.count, 1);
    assert_eq!(items.entry(s, TOOL_WEAR_KEY).unwrap(), n.to_le_bytes());
}

#[test]
fn data_is_interned_by_value_and_ordinary_transport_skips_it() {
    let (items, _) = mw_play::default_items().unwrap();
    let items = Arc::new(items);
    let mut chest = Chest::new(5, items.clone());
    let s = tagged(&items, "stone", 7);
    let a = items.with_entry(s, "other", Some(vec![]));
    let mut data = ItemData::new();
    data.insert("other".into(), vec![]);
    data.insert(TOOL_WEAR_KEY.into(), 7u32.to_le_bytes().to_vec());
    let id = items.intern_data(data);
    assert!(id.is_some());
    assert_eq!(id, a.data);
    assert!(a.same_kind(&ItemStack { data: id, ..s }));
    assert_eq!(items.intern_data(ItemData::new()), None);
    let b = tagged(&items, "stone", 8);
    assert_ne!(s.data, b.data);
    for stack in [s, b, s, a] {
        assert_eq!(chest.give(stack), 1);
    }
    assert_eq!(
        chest.slots()[..3],
        [Some(s.with_count(2)), Some(b), Some(a)]
    );
    assert_eq!(chest.peek(&|_| true), None);
    assert_eq!(chest.take(64, &|_| true), None);
    let plain = ItemStack::new(s.item, 5);
    assert_eq!(chest.give(plain), 5);
    assert_eq!(chest.peek(&|_| true), Some(plain));
    assert_eq!(chest.take(3, &|_| true), Some(plain.with_count(3)));
    assert_eq!(chest.slots()[0], Some(s.with_count(2)));
    let tool = tagged(&items, "wooden_pick", 12);
    assert_eq!(chest.give(tool.with_count(3)), 1);
}

#[test]
fn data_fuel_inputs_and_incompatible_outputs_never_burn_or_merge() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let ore = ItemStack::new(items.id("copper_ore").unwrap(), 1);
    let fuel = ItemStack::new(items.id("coal").unwrap(), 1);
    for (slot, key) in [(0, "copper_ore"), (2, "coal"), (3, "copper_ingot")] {
        let mut f = Furnace {
            inputs: [Some(ore), None],
            fuel: Some(fuel),
            ..Default::default()
        };
        f.set_slot(slot, Some(tagged(&items, key, 7)), 64);
        let before = f.clone();
        f.step(&items, &recipes, 30000);
        assert_eq!(f, before);
    }
    let mut f = Furnace {
        inputs: [Some(ore), None],
        fuel: Some(fuel),
        ..Default::default()
    };
    f.step(&items, &recipes, 2999);
    f.output = Some(tagged(&items, "copper_ingot", 10));
    let heat = f.fuel_left_ms;
    f.step(&items, &recipes, 1);
    assert_eq!(f.fuel_left_ms, heat - 1);
    assert_eq!(f.inputs[0], Some(ore));
    assert_wear(&items, f.output.take().unwrap(), 10);
    f.step(&items, &recipes, 1);
    assert!(f.inputs[0].is_none());
    assert_eq!(f.output.unwrap().data, None);
}

#[test]
fn pending_placement_followed_by_eviction_preserves_both_containers() {
    use mw_play::{Chests, Furnaces};
    use mw_world::{Chunk, World};
    let blocks = mw_play::default_blocks().unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let items = Arc::new(items);
    let tagged = tagged(&items, "wooden_pick", 12);
    let mut chests = Chests::new(&blocks, items);
    let mut furnaces = Furnaces::new(&blocks);
    let mut world = World::new();
    let a = BlockPos::new(1, 2, 1);
    let b = a.offset([1, 0, 0]);
    world.insert_chunk(a.chunk(), Chunk::default());
    world.set_block(a, blocks.lookup("base:chest").unwrap());
    world.set_block(b, blocks.lookup("base:furnace").unwrap());
    chests
        .chest_at(&world, a)
        .unwrap()
        .write()
        .unwrap()
        .give(tagged);
    furnaces
        .furnace_at(&world, b)
        .unwrap()
        .write()
        .unwrap()
        .output = Some(tagged);
    world.remove_chunk(a.chunk());
    let events = world.drain_events();
    assert!(chests.on_events(&world, &events).is_empty());
    assert!(furnaces.on_events(&world, &events).is_empty());
    assert_eq!(
        chests.chest_at(&world, a).unwrap().read().unwrap().slots()[0],
        Some(tagged)
    );
    assert_eq!(
        furnaces.peek(b).unwrap().read().unwrap().output,
        Some(tagged)
    );
}
