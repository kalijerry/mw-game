//! 蒸汽时代从黏土和煤走到钢锭：每台设备由蒸汽机经传动轴带动，只给上一道工序做得出的料。
//! 数量照 `data/coke_chem.json` 的配方手算（暂定值）。

mod kit;
use kit::{fill, out_tank};
use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const SPOT: BlockPos = BlockPos::new(2, 1, 1);
const ENGINE: BlockPos = BlockPos::new(0, 1, 1);

/// 蒸汽机、传动轴、被测设备依次相邻。
fn place(device: &str) -> Workshop {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(1_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (pos, name) in [
        (ENGINE, "base:steam_engine_t1"),
        (BlockPos::new(1, 1, 1), "base:drive_shaft"),
        (SPOT, device),
    ] {
        world.set_block(pos, reg.lookup(name).expect(name));
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    fill(&mut shop, ENGINE, 0, "steam", 2_000);
    assert!(shop.is_machine(SPOT), "{device} 放下后应登记为机器");
    shop
}

/// 选定名为 `output` 的物品或首个流体出料、并吃下 `input` 物品的配方。
fn choose(shop: &mut Workshop, input: Option<&str>, output: &str) {
    let item = |k: &str| shop.items().id(k).map(|i| i.0);
    let (input, out_item) = (input.and_then(item), item(output));
    let out_fluid = shop.fluid_id(output);
    let found = shop.recipes_at(SPOT).into_iter().find(|r| {
        let takes = input.is_none_or(|i| r.inputs.iter().any(|x| x.0 == i));
        let makes = r.outputs.iter().any(|o| Some(o.0) == out_item)
            || r.fluids.outputs.iter().any(|o| Some(o.0) == out_fluid);
        takes && makes
    });
    let id = found
        .unwrap_or_else(|| panic!("缺少产出 {output} 的配方"))
        .id;
    shop.set_recipe_choice(SPOT, Some(id)).unwrap();
}

fn put(shop: &mut Workshop, key: &str, n: u32) {
    let id = shop.items().id(key).unwrap().0;
    shop.with_machine(SPOT, |m| ItemIo::insert(m, id, n))
        .unwrap();
}

fn run(shop: &mut Workshop) {
    for second in 2..40 {
        fill(shop, ENGINE, 0, "steam", 100);
        shop.advance(second * 1_000).unwrap();
    }
}

fn made(shop: &Workshop, key: &str) -> u32 {
    let id = shop.items().id(key).unwrap().0;
    shop.read_machine(SPOT, |m| m.output.count(id)).unwrap()
}

fn tank(fluid: &str, ml: u32) -> Option<(String, u32)> {
    Some((fluid.into(), ml))
}

#[test]
fn a_coke_oven_splits_washed_coal_three_ways() {
    let mut shop = place("base:coke_oven");
    choose(&mut shop, Some("washed_coal"), "coke");
    put(&mut shop, "washed_coal", 4);
    run(&mut shop);
    assert_eq!(made(&shop, "coke"), 4);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("coal_tar", 100));
    assert_eq!(out_tank(&shop, SPOT, 1), tank("coal_gas", 600));
}

#[test]
fn coal_gas_raises_steam_without_any_power() {
    let mut shop = place("base:gas_boiler");
    fill(&mut shop, SPOT, 0, "coal_gas", 200);
    fill(&mut shop, SPOT, 1, "water", 1_000);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("steam", 1_000));
}

#[test]
fn the_kiln_fires_each_brick_from_what_the_step_before_made() {
    let mut shop = place("base:tunnel_kiln");
    choose(&mut shop, Some("green_silica_brick"), "silica_brick");
    put(&mut shop, "green_silica_brick", 4);
    fill(&mut shop, SPOT, 0, "coal_gas", 800);
    run(&mut shop);
    assert_eq!(made(&shop, "silica_brick"), 4);

    let mut shop = place("base:tunnel_kiln");
    choose(&mut shop, Some("magnesia"), "magnesia_brick");
    put(&mut shop, "magnesia", 4);
    fill(&mut shop, SPOT, 0, "coal_tar", 400);
    run(&mut shop);
    assert_eq!(made(&shop, "magnesia_brick"), 4);
}

#[test]
fn ore_goes_through_blast_ladle_converter_and_mould_into_steel() {
    let mut shop = place("base:hot_stove");
    fill(&mut shop, SPOT, 0, "coal_gas", 400);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("hot_blast", 1_200));

    let mut shop = place("base:iron_blast_furnace");
    choose(&mut shop, Some("iron_ore"), "molten_iron");
    for (k, n) in [("iron_ore", 6), ("coke", 4), ("limestone", 1)] {
        put(&mut shop, k, n);
    }
    // 不送热风也能炼，多费一倍焦。
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("molten_iron", 500));
    assert_eq!(made(&shop, "slag"), 2);

    let mut shop = place("base:desulfur_ladle");
    put(&mut shop, "limestone", 1);
    fill(&mut shop, SPOT, 0, "molten_iron", 500);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("desulfurized_iron", 500));

    let mut shop = place("base:acid_converter");
    fill(&mut shop, SPOT, 0, "desulfurized_iron", 500);
    fill(&mut shop, SPOT, 1, "hot_blast", 1_200);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("molten_steel", 500));

    let mut shop = place("base:ingot_mould");
    choose(&mut shop, None, "ingot_steel");
    fill(&mut shop, SPOT, 0, "molten_steel", 500);
    run(&mut shop);
    assert_eq!(made(&shop, "ingot_steel"), 5);
}

#[test]
fn a_magnesia_lining_takes_raw_iron_and_a_silica_lining_does_not() {
    let mut shop = place("base:steel_converter");
    put(&mut shop, "limestone", 2);
    fill(&mut shop, SPOT, 0, "molten_iron", 500);
    fill(&mut shop, SPOT, 1, "hot_blast", 1_200);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), tank("molten_steel", 500));
    assert_eq!(made(&shop, "slag"), 2);

    let mut shop = place("base:acid_converter");
    fill(&mut shop, SPOT, 0, "molten_iron", 500);
    fill(&mut shop, SPOT, 1, "hot_blast", 1_200);
    run(&mut shop);
    assert_eq!(out_tank(&shop, SPOT, 0), None);
}
