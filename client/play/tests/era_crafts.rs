//! 石器和青铜时代的闷炭、鞣皮、劈骨、石灰和筛砾：工位不接电，只放料就按默认配方出货（筛分台要手筛）。
#![cfg(feature = "factory")]

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

/// 放一台工位、投料、走 `secs` 秒，返回各产出的数量。不手选配方。
fn run(block: &str, inputs: &[(&str, u32)], secs: f32, outputs: &[&str]) -> Vec<u32> {
    let (items, _) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let pos = BlockPos::new(2, 1, 1);
    world.set_block(pos, reg.lookup(block).unwrap());
    let events = world.drain_events();
    assert!(ind.apply(&world, &events).is_empty());
    // 锻砧要先点上做什么。
    if ind.shop.must_pick_at(pos) {
        let made = items.id(outputs[0]).unwrap().0;
        let recipe = ind
            .shop
            .recipes_at(pos)
            .into_iter()
            .find(|r| r.outputs.first().is_some_and(|&(i, _)| i == made))
            .unwrap();
        ind.set_machine_recipe(pos, Some(recipe.id)).unwrap();
    }
    for &(k, n) in inputs {
        let id = items.id(k).unwrap().0;
        ind.with_machine(pos, |m| mw_machine::ItemIo::insert(m, id, n))
            .unwrap();
    }
    for _ in 0..(secs * 10.0) as u32 {
        ind.tick(0.1);
        // 筛分台没接传动时要人手筛：等着手筛就右键一下。
        if ind.usable(pos) {
            ind.use_block(pos);
        }
    }
    outputs
        .iter()
        .map(|k| {
            let id = items.id(k).unwrap().0;
            ind.with_machine(pos, |m| m.output.count(id)).unwrap()
        })
        .collect()
}

#[test]
fn logs_alone_burn_open_and_leave_ash() {
    let got = run(
        "base:earth_kiln",
        &[("log", 8)],
        30.0,
        &["charcoal", "ash_plant"],
    );
    assert_eq!(got, [6, 2]);
}

#[test]
fn logs_covered_with_dirt_give_more_charcoal() {
    let got = run(
        "base:earth_kiln",
        &[("log_pine", 4), ("dirt", 1)],
        30.0,
        &["charcoal"],
    );
    assert_eq!(got, [5]);
}

#[test]
fn the_vat_tans_more_than_hand_work() {
    let got = run(
        "base:tanning_vat",
        &[("hide", 4), ("ash_plant", 2)],
        30.0,
        &["tanned_leather"],
    );
    assert_eq!(got, [6]);
}

#[test]
fn the_bench_splits_antler_into_shards() {
    let got = run("base:bone_bench", &[("antler", 2)], 20.0, &["bone_shard"]);
    assert_eq!(got, [8]);
}

#[test]
fn every_leather_and_bone_part_has_a_recipe() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "tanned_leather",
        "bone_shard",
        "lining_leather",
        "plate_chest_leather",
        "blade_mattock_bone",
    ] {
        let id = items.id(key).unwrap();
        assert!(
            recipes.all().iter().any(|r| r.output.item == id),
            "{key} 做不出来"
        );
    }
}

#[test]
fn limestone_burns_slakes_and_mixes_into_mortar() {
    let got = run(
        "base:lime_kiln",
        &[("limestone", 4), ("charcoal", 2)],
        30.0,
        &["quicklime"],
    );
    assert_eq!(got, [6]);
    let got = run("base:lime_pit", &[("quicklime", 4)], 20.0, &["slaked_lime"]);
    assert_eq!(got, [4]);
    let got = run(
        "base:lime_pit",
        &[("slaked_lime", 2), ("sand", 4)],
        20.0,
        &["lime_mortar"],
    );
    assert_eq!(got, [6]);
}

#[test]
fn the_sieve_splits_gravel_into_sand_and_flint() {
    let got = run("base:sieve", &[("gravel", 8)], 20.0, &["sand", "flint"]);
    assert_eq!(got, [6, 2]);
}

#[test]
fn slaked_lime_tans_and_glazes_better() {
    let got = run(
        "base:tanning_vat",
        &[("hide", 4), ("slaked_lime", 2)],
        40.0,
        &["tanned_leather"],
    );
    assert_eq!(got, [8]);
    let got = run(
        "base:earth_kiln",
        &[("brick", 4), ("slaked_lime", 1)],
        20.0,
        &["glazed_brick"],
    );
    assert_eq!(got, [4]);
}

#[test]
fn the_crucible_makes_three_bronzes_and_casts_gears() {
    for (inputs, out, n) in [
        ([("copper_ingot", 6), ("ingot_tin", 2)], "ingot_bronze", 8),
        (
            [("copper_ingot", 6), ("ingot_lead", 2)],
            "ingot_leaded_bronze",
            8,
        ),
        (
            [("copper_ingot", 8), ("realgar", 2)],
            "ingot_arsenic_copper",
            8,
        ),
        ([("ore_lead", 4), ("charcoal", 2)], "ingot_lead", 4),
    ] {
        let got = run("base:crucible_furnace", &inputs, 30.0, &[out]);
        assert_eq!(got, [n], "{out}");
    }
    let got = run(
        "base:crucible_furnace",
        &[("ingot_leaded_bronze", 4)],
        30.0,
        &["gear_bronze"],
    );
    assert_eq!(got, [6]);
}

#[test]
fn arsenic_copper_forges_more_plate_and_realgar_comes_out_of_ore() {
    let got = run(
        "base:anvil",
        &[("ingot_arsenic_copper", 4)],
        30.0,
        &["plate_bronze"],
    );
    assert_eq!(got, [6]);
    let got = run(
        "base:sieve",
        &[("copper_ore", 8)],
        20.0,
        &["copper_dust", "realgar"],
    );
    assert_eq!(got, [8, 2]);
}

#[test]
fn the_mill_polishes_stone() {
    let got = run(
        "base:grain_mill",
        &[("stone", 4)],
        20.0,
        &["polished_stone"],
    );
    assert_eq!(got, [4]);
}

#[test]
fn the_mill_grinds_ore_for_a_quarter_more_metal() {
    let got = run("base:grain_mill", &[("iron_ore", 8)], 30.0, &["iron_dust"]);
    assert_eq!(got, [10]);
}
