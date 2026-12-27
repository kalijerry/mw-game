//! 石器和青铜时代的土窑与磨坊：不接电也能在工场里运转，烧陶/砖、磨粉并副产麸皮。
#![cfg(feature = "factory")]

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    reg
}

fn run_unpowered(block: &str, inputs: &[(&str, u32)], secs: f32, outputs: &[&str]) -> Vec<u32> {
    let (items, _) = mw_content::default_items().unwrap();
    let reg = registry();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let pos = BlockPos::new(2, 1, 1);
    world.set_block(pos, reg.lookup(block).unwrap());
    let events = world.drain_events();
    assert!(ind.apply(&world, &events).is_empty());
    assert!(ind.is_machine(pos), "{block} 应作为站点机器加载");
    let target = items.id(outputs[0]).unwrap().0;
    let recipe = ind
        .shop
        .recipes_at(pos)
        .into_iter()
        .find(|r| r.outputs.iter().any(|&(id, _)| id == target))
        .unwrap_or_else(|| panic!("{block} 缺少产出 {} 的配方", outputs[0]));
    ind.set_machine_recipe(pos, Some(recipe.id)).unwrap();
    for &(k, n) in inputs {
        let in_id = items.id(k).unwrap().0;
        ind.with_machine(pos, |m| mw_machine::ItemIo::insert(m, in_id, n))
            .unwrap();
    }
    ind.tick(secs);
    outputs
        .iter()
        .map(|k| {
            let id = items.id(k).unwrap().0;
            ind.with_machine(pos, |m| m.output.count(id)).unwrap()
        })
        .collect()
}

#[test]
fn earth_kiln_fires_clay_into_bricks_without_power() {
    assert_eq!(
        run_unpowered("base:earth_kiln", &[("clay", 2)], 10.0, &["brick"]),
        [2]
    );
}

#[test]
fn earth_kiln_fires_clay_into_pottery_without_power() {
    assert_eq!(
        run_unpowered("base:earth_kiln", &[("clay", 2)], 6.0, &["clay_jar"]),
        [1]
    );
}

#[test]
fn earth_kiln_fires_clay_and_sand_into_ceramic_tile_without_power() {
    assert_eq!(
        run_unpowered(
            "base:earth_kiln",
            &[("clay", 2), ("sand", 1)],
            7.0,
            &["ceramic_tile"]
        ),
        [4]
    );
}

#[cfg(feature = "farm")]
#[test]
fn grain_mill_uses_farm_wheat_in_both_editions() {
    use mw_items::{ItemStack, Kind};
    use mw_play::Edition;

    for edition in [Edition::Full, Edition::Light] {
        let (items, recipes) = mw_play::edition_items(edition).unwrap();
        let wheat = items.id("produce_wheat").unwrap();
        let flour = items.id("flour_wheat").unwrap();
        let r = recipes
            .get("shardm_era_mill_wheat")
            .expect("磨坊缺少小麦配方");
        assert_eq!(r.station, "grain_mill");
        assert_eq!(r.output, ItemStack::new(flour, 4));
        assert_eq!(
            r.kind,
            Kind::Process {
                inputs: vec![ItemStack::new(wheat, 4)],
                time_ms: 3_000,
                energy: 0,
            }
        );
        let reg = registry();
        let shell = mw_content::Content::load_shell(&items, &recipes, &reg).unwrap();
        let mill = reg.lookup("base:grain_mill").unwrap();
        let batch = shell
            .recipes_for(mill)
            .iter()
            .find(|batch| batch.inputs == [(wheat.0, 4)])
            .expect("磨坊没有接上小麦");
        assert_eq!(
            batch.outputs,
            [(flour.0, 4), (items.id("bran").unwrap().0, 1)]
        );
    }
}

#[test]
fn grain_mill_does_not_invent_wheat_without_farm_items() {
    let (items, recipes) = mw_content::default_items().unwrap();
    assert!(items.id("produce_wheat").is_none());
    assert!(recipes.get("shardm_era_mill_wheat").is_none());
    assert!(recipes.get("shardm_era_mill_barley").is_some());
}

#[test]
fn grain_mill_grinds_barley_into_flour_and_bran_without_power() {
    assert_eq!(
        run_unpowered(
            "base:grain_mill",
            &[("produce_barley", 4)],
            5.0,
            &["flour_barley", "bran"]
        ),
        [4, 1]
    );
}

#[test]
fn grain_mill_grinds_stone_and_bone_without_power() {
    for (input, output, count) in [
        ("bone", "bone_meal", 3),
        ("cobble", "gravel", 1),
        ("gravel", "sand", 1),
    ] {
        assert_eq!(
            run_unpowered("base:grain_mill", &[(input, 1)], 4.0, &[output]),
            [count],
            "{input} → {output}"
        );
    }
}
