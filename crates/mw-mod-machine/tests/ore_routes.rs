//! 矿石路线端到端：原矿水洗、浮选、磁选、热离心、精矿熔炼，以及冶炼渣回收，全在机器里推进游戏时间跑通。
//! 期望件数按 `ore_route_recipes` 表的投入产出手算。

use mw_content::default_items;
use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const NOON_MS: u64 = 200_000;

fn blocks() -> Registry {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    reg
}

/// 同档光伏、同档电缆、被测机器依次相邻。电网档位须等于机器档位（低于配方下限、高于端口都不供电）。
/// 光伏满功率：二档 24、三档 96 单位每秒，足够一台冶炼线机器（洗选 20、熔炼 20、分离 40）。
fn place(device: &str, tier: u8, wired: bool) -> (Workshop, BlockPos) {
    let reg = blocks();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(NOON_MS).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [
        (0, format!("base:solar_panel_t{tier}")),
        (1, format!("base:cable_t{tier}")),
        (2, device.to_owned()),
    ] {
        if wired || x != 1 {
            world.set_block(BlockPos::new(x, 1, 1), reg.lookup(&name).unwrap());
        }
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    (shop, BlockPos::new(2, 1, 1))
}

fn id(key: &str) -> u32 {
    default_items().unwrap().0.id(key).unwrap().0
}

/// 要先选配方的机器点上用 `first` 做 `out` 的那条。
fn pick(shop: &mut Workshop, spot: BlockPos, first: &str, out: &str) {
    if !shop.must_pick_at(spot) {
        return;
    }
    let (first, out) = (id(first), id(out));
    let wanted = shop.recipes_at(spot).into_iter().find(|r| {
        r.inputs.iter().any(|&(i, _)| i == first) && r.outputs.iter().any(|&(i, _)| i == out)
    });
    shop.set_recipe_choice(spot, Some(wanted.unwrap().id))
        .unwrap();
}

/// 放一台机器，灌齐一批的各样投料，推进 30 秒，返回各产物的件数；投料须用尽。
fn batch(device: &str, inputs: &[(&str, u32)], outs: &[&str]) -> Vec<u32> {
    // 供电档位须和机器一致：键尾的档位数，没有的按三档。
    let tier = device.rsplit_once("_t").and_then(|(_, t)| t.parse().ok());
    let (mut shop, spot) = place(device, tier.unwrap_or(3).max(2), true);
    for (key, n) in inputs {
        let item = id(key);
        assert_eq!(
            shop.with_machine(spot, |m| m.insert(item, *n)),
            Some(*n),
            "{device} 收 {key}"
        );
    }
    pick(&mut shop, spot, inputs[0].0, outs[0]);
    shop.advance(30_000).unwrap();
    for (key, _) in inputs {
        let item = id(key);
        assert_eq!(
            shop.with_machine(spot, |m| m.input.count(item)),
            Some(0),
            "{device} 用掉 {key}"
        );
    }
    outs.iter()
        .map(|o| shop.with_machine(spot, |m| m.output.count(id(o))).unwrap())
        .collect()
}

/// 一条精选路线：机器、投料、伴生。
type Route = (&'static str, &'static [(&'static str, u32)], &'static str);

#[test]
fn iron_ore_reaches_ingots_by_each_of_the_three_routes() {
    let washed = batch(
        "base:washer_t3",
        &[("iron_ore", 8)],
        &["washed_iron", "tailings"],
    );
    assert_eq!(washed, [12, 4]);
    let routes: [Route; 3] = [
        (
            "base:flotation_t3",
            &[("washed_iron", 4), ("flotation_reagent", 1)],
            "powder_sulfur",
        ),
        ("base:separator_t3", &[("washed_iron", 4)], "powder_quartz"),
        ("base:centrifuge_t3", &[("washed_iron", 4)], "powder_nickel"),
    ];
    for (device, inputs, side) in routes {
        let got = batch(device, inputs, &["concentrate_iron", side]);
        assert_eq!(got, [4, 1], "{device}");
    }
    let smelted = batch(
        "base:furnace_t3",
        &[("concentrate_iron", 4)],
        &["iron_ingot", "soot"],
    );
    assert_eq!(smelted, [4, 2]);
}

#[test]
fn nickel_concentrate_gives_cobalt_through_matte() {
    let matte = batch(
        "base:assembler_t3",
        &[("concentrate_nickel", 4), ("powder_sulfur", 1)],
        &["nickel_matte"],
    );
    assert_eq!(matte, [4]);
    let got = batch(
        "base:separator_t3",
        &[("nickel_matte", 4)],
        &["ingot_nickel", "powder_cobalt"],
    );
    assert_eq!(got, [4, 1]);
}

#[test]
fn slag_red_mud_soot_and_tailings_are_recovered() {
    let vanadium = batch(
        "base:assembler_t3",
        &[("slag", 8), ("lye", 1)],
        &["powder_vanadium"],
    );
    assert_eq!(vanadium, [1]);
    let gallium = batch(
        "base:assembler_t3",
        &[("red_mud", 8), ("lye", 1)],
        &["powder_gallium"],
    );
    assert_eq!(gallium, [1]);
    let zinc = batch("base:separator_t3", &[("soot", 8)], &["powder_zinc"]);
    assert_eq!(zinc, [2]);
    let heavy = batch(
        "base:washer_t3",
        &[("tailings", 8)],
        &["heavy_sand", "powder_quartz"],
    );
    assert_eq!(heavy, [1, 2]);
}

#[test]
fn rough_ore_goes_through_sieve_then_wash_and_table_or_jig() {
    let sized = batch(
        "base:sieve_t2",
        &[("copper_ore", 4)],
        &["sized_copper", "tailings"],
    );
    assert_eq!(sized, [7, 1]);
    let washed = batch("base:washer_t3", &[("sized_copper", 7)], &["washed_copper"]);
    assert_eq!(washed, [7]);
    let table = batch(
        "base:shaking_table_t2",
        &[("washed_copper", 8)],
        &["concentrate_copper", "heavy_sand"],
    );
    assert_eq!(table, [8, 1]);
    let jig = batch(
        "base:jig_t2",
        &[("sized_copper", 5)],
        &["concentrate_copper", "powder_gold"],
    );
    assert_eq!(jig, [4, 1]);
}

#[test]
fn roasting_gives_sulfur_and_one_more_ingot() {
    let roasted = batch(
        "base:roaster_t2",
        &[("concentrate_lead", 4)],
        &["roasted_lead", "powder_sulfur"],
    );
    assert_eq!(roasted, [4, 1]);
    let ingots = batch("base:furnace_t2", &[("roasted_lead", 4)], &["ingot_lead"]);
    assert_eq!(ingots, [5]);
}

#[test]
fn slag_can_be_quenched_into_concrete() {
    let grain = batch("base:washer_t3", &[("slag", 4)], &["granulated_slag"]);
    assert_eq!(grain, [4]);
    let concrete = batch(
        "base:assembler_t3",
        &[("granulated_slag", 4), ("sand", 2)],
        &["concrete"],
    );
    assert_eq!(concrete, [8]);
}

#[test]
fn every_route_recipe_is_registered() {
    // 料在装配时还没登记的配方会被悄悄跳过，这里逐条核对。
    let all = mw_content::shard_items::ore_route_recipes(&|_| true);
    let (_, recipes) = default_items().unwrap();
    let missing: Vec<&str> = all
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .filter(|&id| !recipes.all().iter().any(|have| have.id == id))
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn a_different_reagent_floats_a_different_metal() {
    let zinc = batch(
        "base:flotation_t3",
        &[("washed_lead", 8), ("reagent_activator", 1)],
        &["concentrate_zinc", "powder_silver"],
    );
    assert_eq!(zinc, [5, 1]);
}
