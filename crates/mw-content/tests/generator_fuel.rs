//! 一级发电机烧哪些固体燃料。热值按设计表独立推导。

use mw_content::{default_items, Content};
use mw_items::ItemRegistry;
use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn blocks() -> Registry {
    let text = mw_pack_index::blocks_json(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    )))
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut reg = Registry::new();
    for (i, name) in v["blocks"].as_object().unwrap().keys().enumerate() {
        reg.register(BlockDef::solid(name, i as u32)).unwrap();
    }
    reg
}

fn setup() -> (ItemRegistry, Content, Registry) {
    let (items, recipes) = default_items().unwrap();
    let blocks = blocks();
    let content = Content::load(&items, &recipes, &blocks).unwrap();
    (items, content, blocks)
}

#[test]
fn a_generator_takes_every_log_plank_and_stick() {
    let (items, content, blocks) = setup();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    content.install(&mut f);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let pos = BlockPos::new(0, 0, 0);
    world.set_block(pos, blocks.lookup("base:generator").unwrap());
    let events = world.drain_events();
    f.on_events(&world, &events);
    let src = f.power.source_at(pos).unwrap();
    // 按熔炉的燃烧时长比例：木板是原木的一半，木棒是六分之一。
    let table = [
        ("log_nut", 180),
        ("log_citrus", 180),
        ("log_maple", 180),
        ("log_giant", 180),
        ("log_fruit", 180),
        ("log_frost", 180),
        ("log_palm", 180),
        ("log_resin", 180),
        ("plank", 90),
        ("stick", 30),
    ];
    let mut stored = 0;
    for (key, units) in table {
        let id = items.id(key).unwrap().0;
        assert_eq!(
            f.power.insert_fuel(f.plant.grid_mut(), pos, id, 1),
            1,
            "{key}"
        );
        stored += units * 1000;
        assert_eq!(f.plant.grid().fuel(src), stored, "{key}");
    }
}
