//! 实际投料，检验两档炉温、挤渣、淬火和同轴换料。
#![cfg(feature = "factory")]

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

/// 要先选配方的工位（锻砧）点上用 `first` 做 `output` 的那条。
fn pick(ind: &mut Industry, pos: BlockPos, first: &str, output: &str) {
    if !ind.shop.must_pick_at(pos) {
        return;
    }
    let id = ind.items().id(output).unwrap().0;
    let from = ind.items().id(first).unwrap().0;
    let recipe = ind
        .shop
        .recipes_at(pos)
        .into_iter()
        .find(|r| {
            r.inputs.first().is_some_and(|&(i, _)| i == from)
                && r.outputs.first().is_some_and(|&(i, _)| i == id)
        })
        .unwrap();
    ind.set_machine_recipe(pos, Some(recipe.id)).unwrap();
}

fn batch(station: &str, powered: bool, inputs: &[(&str, u32)], outputs: &[(&str, u32)]) {
    let reg = mw_play::default_blocks().unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    let pos = BlockPos::new(7, 1, 1);
    w.set_block(pos, reg.lookup(&format!("base:{station}")).unwrap());
    if powered {
        w.set_block(
            BlockPos::new(5, 1, 1),
            reg.lookup("base:waterwheel_t0").unwrap(),
        );
        w.set_block(
            BlockPos::new(6, 1, 1),
            reg.lookup("base:drive_shaft:x").unwrap(),
        );
        for (x, y, z) in [
            (5, 2, 1),
            (5, 0, 1),
            (5, 1, 0),
            (5, 1, 2),
            (4, 2, 1),
            (6, 2, 1),
        ] {
            w.set_block(BlockPos::new(x, y, z), reg.lookup("base:water").unwrap());
        }
    }
    let events = w.drain_events();
    assert!(ind.apply(&w, &events).is_empty());
    ind.tick(0.1);
    pick(&mut ind, pos, inputs[0].0, outputs[0].0);
    for &(key, n) in inputs {
        let id = ind.items().id(key).unwrap().0;
        ind.with_machine(pos, |m| mw_machine::ItemIo::insert(m, id, n))
            .unwrap();
    }
    for _ in 0..600 {
        ind.tick(0.1);
    }
    for &(key, n) in outputs {
        let id = ind.items().id(key).unwrap().0;
        assert_eq!(
            ind.read_machine(pos, |m| m.output.count(id)),
            Some(n),
            "{station}: {key}"
        );
    }
}

#[test]
fn bloom_to_quenched_plate() {
    batch(
        "bloomery",
        false,
        &[("iron_ore", 8), ("charcoal", 4)],
        &[("iron_bloom", 8)],
    );
    batch(
        "anvil",
        false,
        &[("iron_bloom", 8)],
        &[("wrought_iron", 8), ("slag", 2)],
    );
    batch(
        "bloomery",
        false,
        &[("slag", 2), ("clay", 4)],
        &[("brick", 6)],
    );
    batch(
        "bloomery",
        false,
        &[("wrought_iron", 4), ("charcoal", 1)],
        &[("case_iron", 4)],
    );
    batch(
        "anvil",
        false,
        &[("case_iron", 4), ("seed_oil", 1)],
        &[("iron_plate", 6)],
    );
    batch("anvil", false, &[("wrought_iron", 4)], &[("iron_ingot", 4)]);
}

#[test]
fn blast_needs_power_and_yields_cast_or_refined_iron() {
    for powered in [false, true] {
        batch(
            "wheel_blast",
            powered,
            &[("iron_ore", 6), ("charcoal", 2)],
            &[("pig_iron", if powered { 6 } else { 0 })],
        );
    }
    batch(
        "bloomery",
        false,
        &[("pig_iron", 3), ("clay", 1)],
        &[("gear", 3)],
    );
    batch(
        "anvil",
        false,
        &[("pig_iron", 3)],
        &[("wrought_iron", 2), ("slag", 1)],
    );
}

#[test]
fn ash_to_windows_lamps_and_tiles() {
    batch(
        "bloomery",
        false,
        &[("sand", 8), ("ash_plant", 2), ("charcoal", 2)],
        &[("glass_melt", 8)],
    );
    batch("anvil", false, &[("glass_melt", 4)], &[("glass", 6)]);
    batch(
        "wheel_blast",
        true,
        &[("glass_melt", 2)],
        &[("blown_flask", 2)],
    );
    batch(
        "anvil",
        false,
        &[("blown_flask", 2), ("seed_oil", 1), ("iron_rod", 1)],
        &[("lantern", 2)],
    );
    batch(
        "bloomery",
        false,
        &[("ash_plant", 1), ("quartz", 1)],
        &[("ash_glaze", 4)],
    );
    batch(
        "bloomery",
        false,
        &[("ash_glaze", 4), ("clay", 4)],
        &[("tile_ceramic", 8)],
    );
}

#[test]
fn shaft_workshop_processes_four_feeds() {
    batch(
        "shaft_workshop",
        true,
        &[("log", 4)],
        &[("plank", 20), ("sawdust", 2)],
    );
    batch(
        "shaft_workshop",
        true,
        &[("produce_rye", 8)],
        &[("flour_rye", 8), ("bran", 2)],
    );
    batch(
        "shaft_workshop",
        true,
        &[("produce_maize", 4)],
        &[("seed_oil", 2)],
    );
    batch(
        "shaft_workshop",
        true,
        &[("hide", 4), ("ash_plant", 2)],
        &[("tanned_leather", 6)],
    );
}
