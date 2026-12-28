//! 快烧过烧和三步耐磨轴：在单台机器上从料做到成品。

use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const HOME: BlockPos = BlockPos::new(2, 1, 4);

/// 电缆接着 `tool`。
fn shop(tool: &str) -> Workshop {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(HOME.chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 电缆和发电板跟设备同档。
    let tier = &tool[tool.len() - 1..];
    let (panel, cable) = (
        format!("base:solar_panel_t{tier}"),
        format!("base:cable_t{tier}"),
    );
    let blocks = vec![
        (BlockPos::new(0, 1, 4), panel.as_str()),
        (BlockPos::new(1, 1, 3), panel.as_str()),
        (BlockPos::new(1, 2, 4), panel.as_str()),
        (BlockPos::new(1, 1, 4), cable.as_str()),
        (HOME, tool),
    ];
    for (pos, name) in blocks {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    shop
}

fn put(shop: &mut Workshop, items: &[(&str, u32)], fluid: Option<&str>) {
    for &(key, n) in items {
        let item = shop.items().id(key).unwrap().0;
        shop.with_machine(HOME, |m| ItemIo::insert(m, item, n))
            .unwrap();
    }
    if let Some(fluid) = fluid {
        let id = shop.fluid_id(fluid).unwrap();
        shop.with_machine(HOME, |m| {
            m.tanks_in[0].write().unwrap().fill(id, 4000).unwrap();
        })
        .unwrap();
    }
}

fn count(shop: &mut Workshop, key: &str) -> u64 {
    let item = shop.items().id(key).unwrap().0;
    shop.read_machine(HOME, |m| u64::from(m.output.count(item)))
        .unwrap()
}

/// 在 `tool` 上做一批，返回各产物的件数。
fn run<const N: usize>(
    tool: &str,
    items: &[(&str, u32)],
    fluid: Option<&str>,
    out: [&str; N],
) -> [u64; N] {
    let mut shop = shop(tool);
    put(&mut shop, items, fluid);
    shop.advance(120_000).unwrap();
    out.map(|key| count(&mut shop, key))
}

#[test]
fn rushing_the_furnace_overburns_one_billet_in_eight() {
    let feed = [("ingot_steel", 8), ("coke", 2)];
    let out = ["hot_billet", "billet_overburnt"];
    assert_eq!(run("base:forge_furnace_t3", &feed, None, out), [7, 1]);
    // 不掺焦炭照常慢烧，不过烧。
    let feed = [("ingot_steel", 8)];
    assert_eq!(run("base:forge_furnace_t3", &feed, None, out), [8, 0]);
}

#[test]
fn a_wear_shaft_is_carburised_quenched_then_tempered() {
    let heat = "base:heat_treat_t3";
    let feed = [("forging_upset", 2), ("coke", 1)];
    assert_eq!(run(heat, &feed, None, ["shaft_carburized"]), [2]);
    let feed = [("shaft_carburized", 2)];
    let oil = Some("quench_oil");
    assert_eq!(run(heat, &feed, oil, ["shaft_quenched"]), [2]);
    let feed = [("shaft_quenched", 2)];
    assert_eq!(run(heat, &feed, None, ["shaft_hardened"]), [2]);
}
