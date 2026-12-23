//! 底座燃料熔炉的规则：燃料表、熔炼、缺料暂停与木炭火把。接服务端的部分见
//! `client/glue/tests/hosted/factory/furnace_base.rs`；缺燃料的准星卡本地服务还做不到，先用旧单机测。

mod kit;
use kit::{cfg, settle_above as settle};
use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry};
use mw_play::{
    fuel_burn_ms, FurnaceStack, Furnaces, PackConfig, SharedFurnace, VoxelGame, FURNACE_FUEL_SLOT,
};
use mw_player::{FrameInput, Hit};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

/// 一座刚放下、不开世界的熔炉。
fn lone_furnace() -> (Furnaces, SharedFurnace) {
    let mut reg = Registry::new();
    let id = reg.register(BlockDef::solid("base:furnace", 0)).unwrap();
    let pos = BlockPos::new(1, 1, 1);
    let mut world = World::new();
    world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
    world.set_block(pos, id);
    let mut furnaces = Furnaces::new(&reg);
    let f = furnaces.furnace_at(&world, pos).unwrap();
    (furnaces, f)
}

/// 按 500 毫秒一步走过 `ms` 毫秒。
fn step_ms(furnaces: &mut Furnaces, items: &ItemRegistry, recipes: &RecipeRegistry, mut ms: u64) {
    while ms > 0 {
        let step = ms.min(500);
        furnaces.step(items, recipes, step);
        ms -= step;
    }
}

fn put(f: &SharedFurnace, slot: usize, item: u32, count: u32) {
    f.write().unwrap().set_slot(
        slot,
        Some(FurnaceStack::new(mw_items::ItemId(item), count)),
        64,
    );
}

fn stack(item: u32, count: u32) -> Option<FurnaceStack> {
    Some(FurnaceStack::new(mw_items::ItemId(item), count))
}

#[test]
fn fuel_burn_table_matches_defaults() {
    assert_eq!(fuel_burn_ms("coal"), Some(32_000));
    assert_eq!(fuel_burn_ms("charcoal"), Some(24_000));
    for log in ["log", "log_birch", "log_pine", "log_steam"] {
        assert_eq!(fuel_burn_ms(log), Some(12_000), "{log}");
    }
    assert_eq!(fuel_burn_ms("plank"), Some(6_000));
    assert_eq!(fuel_burn_ms("stick"), Some(2_000));
    assert_eq!(fuel_burn_ms("stone"), None);
}

#[test]
fn smelts_copper_iron_glass_stone_and_charcoal() {
    let cases = [
        ("copper_ore", "copper_ingot", 3_000),
        ("iron_ore", "iron_ingot", 4_000),
        ("sand", "glass", 3_000),
        ("cobble", "stone", 3_000),
        ("log", "charcoal", 4_000),
    ];
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let id = |k: &str| items.id(k).unwrap().0;
    for (in_key, out_key, time_ms) in cases {
        let (mut furnaces, f) = lone_furnace();
        put(&f, 0, id(in_key), 1);
        put(&f, FURNACE_FUEL_SLOT, id("coal"), 1);
        step_ms(&mut furnaces, &items, &recipes, time_ms);
        let guard = f.read().unwrap();
        assert_eq!(guard.output, stack(id(out_key), 1), "{in_key} -> {out_key}");
        assert!(guard.inputs[0].is_none());
    }
}

/// 默认配方里没有双输入的熔炉配方，这里用一条自备的核对规则。
#[test]
fn supports_two_input_furnace_recipe() {
    let items = ItemRegistry::from_json(
        r#"{"items": [
            {"key": "sand", "name": "沙子", "category": "material", "max_stack": 64, "color": 1},
            {"key": "coal", "name": "煤", "category": "material", "max_stack": 64, "color": 2},
            {"key": "glass", "name": "玻璃", "category": "material", "max_stack": 64, "color": 3}
        ]}"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes": [{"id": "two_inputs", "station": "furnace",
            "inputs": [{"item": "sand", "count": 2}, {"item": "coal", "count": 1}],
            "time_ms": 6000, "energy": 0, "output": {"item": "glass", "count": 1}}]}"#,
    )
    .unwrap();
    let key = |k: &str| items.id(k).unwrap().0;
    let (mut furnaces, f) = lone_furnace();
    put(&f, 0, key("sand"), 2);
    put(&f, 1, key("coal"), 1);
    put(&f, FURNACE_FUEL_SLOT, key("coal"), 1);
    for _ in 0..12 {
        furnaces.step(&items, &recipes, 500);
    }
    let guard = f.read().unwrap();
    assert_eq!(guard.output, stack(key("glass"), 1));
    assert!(guard.inputs.iter().all(Option::is_none));
}

#[test]
fn pauses_on_fuel_exhaustion_and_resumes_when_refueled() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let id = |k: &str| items.id(k).unwrap().0;
    let (mut furnaces, f) = lone_furnace();
    put(&f, 0, id("iron_ore"), 1);
    put(&f, FURNACE_FUEL_SLOT, id("stick"), 1);
    step_ms(&mut furnaces, &items, &recipes, 2_500);
    {
        let guard = f.read().unwrap();
        assert_eq!((guard.fuel_left_ms, guard.progress_ms), (0, 2_000));
        assert_eq!(guard.duration_ms, 4_000);
        assert_eq!(guard.active_recipe.as_deref(), Some("smelt_iron"));
        assert!(guard.output.is_none());
    }
    put(&f, FURNACE_FUEL_SLOT, id("stick"), 1);
    step_ms(&mut furnaces, &items, &recipes, 2_000);
    assert_eq!(f.read().unwrap().output, stack(id("iron_ingot"), 1));
}

#[test]
fn charcoal_crafts_torches() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut grid = Grid::new(2, 2);
    grid.cells
        .set(0, Some(ItemStack::new(items.id("charcoal").unwrap(), 1)));
    grid.cells
        .set(2, Some(ItemStack::new(items.id("stick").unwrap(), 1)));
    let crafted = grid.craft_once(&recipes).expect("木炭应能合成火把");
    let key = items.get(crafted.item).key.as_str();
    assert_eq!((key, crafted.count), ("torch", 4));
}

#[test]
fn the_look_card_of_a_paused_furnace_says_it_lacks_fuel() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let pos = settle(&mut g);
    let id = g.registry().lookup("base:furnace").unwrap();
    g.set_block(pos, id).unwrap();
    let iron_ore = g.items().id("iron_ore").unwrap().0;
    let stick = g.items().id("stick").unwrap().0;
    let f = g.furnace_at(pos).unwrap();
    put(&f, 0, iron_ore, 1);
    put(&f, FURNACE_FUEL_SLOT, stick, 1);
    for _ in 0..5 {
        g.frame(&FrameInput::default(), 0.5);
    }
    let hit = Hit {
        cell: mw_player::CellVec::new(pos.x, pos.y, pos.z),
        normal: mw_player::CellVec::Y,
        distance: 1.0,
    };
    let info = g.look_info(Some(hit), true).unwrap();
    assert!(info.lines.iter().any(|l| l.contains("缺少燃料")));
}
