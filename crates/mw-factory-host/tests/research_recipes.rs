//! 每条研究做法都从料走到成品：研究前按它的料和工时出不了这么多，研究后出得来。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use serde_json::Value;

const SPOT: BlockPos = BlockPos::new(4, 1, 4);
const CABLE: BlockPos = BlockPos::new(5, 1, 4);
const SOURCE: BlockPos = BlockPos::new(6, 1, 4);

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

/// 做这个工位的一台机器：方块与它要的供电档位。
fn machine(reg: &Registry, station: &str) -> (mw_world::BlockId, u8) {
    // 时代入口设备登记在专题表里，和化工外壳一起查档位。
    let shells: Vec<Value> = [
        include_str!("../../mw-content/data/shell_machines.json"),
        include_str!("../../mw-content/data/topics/era_devices.json"),
    ]
    .iter()
    .map(|text| serde_json::from_str(text).unwrap())
    .collect();
    let stem = station.strip_suffix("_t1").unwrap_or(station);
    let names = [station.to_owned(), stem.to_owned()];
    let names = names
        .into_iter()
        .chain((2..=5).map(|t| format!("{stem}_t{t}")));
    for name in names {
        let block = format!("base:{name}");
        if let Some(id) = reg.lookup(&block) {
            let mut rows = shells
                .iter()
                .flat_map(|t| t["machines"].as_array().unwrap());
            let tier = rows.find(|m| m["block"] == block.as_str());
            let tier = tier.and_then(|m| m["tier"].as_u64());
            return (id, tier.unwrap_or(1) as u8);
        }
    }
    panic!("没有做 {station} 的机器");
}

/// 放一台机器、同档线缆和电源，投料跑一批的工时，返回成品数。
fn run(reg: &Registry, row: &Value, researched: bool) -> u32 {
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(reg, items, &recipes, 1, None).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let (block, tier) = machine(reg, row["station"].as_str().unwrap());
    world.set_block(SPOT, block);
    let cable = match tier {
        1 => "base:cable".to_owned(),
        t => format!("base:cable_t{t}"),
    };
    world.set_block(CABLE, reg.lookup(&cable).unwrap());
    world.set_block(SOURCE, reg.lookup("base:creative_source").unwrap());
    let events = world.drain_events();
    state.on_events(&world, &events, &mut Containers::new(reg, 64));
    let factory = &mut state.industry.shop.factory;
    factory.set_creative_tier(SOURCE, tier).unwrap();
    if researched {
        let id = row["id"].as_str().unwrap();
        state.industry.shop.set_researched([id]);
    }
    let id = |state: &FactoryState, v: &Value| {
        let key = v["item"].as_str().unwrap();
        state.industry.items().id(key).unwrap().0
    };
    // 硅晶锭默认车成硅棒，切电池片要在机器上指定原做法；研究后指定它就按新切法做。
    if row["id"] == "shardm_lab_solar_cut" {
        let out = id(&state, &row["output"]);
        let industry = &mut state.industry;
        let base = industry
            .machine_recipe_options(SPOT)
            .into_iter()
            .find(|&r| {
                let made = &industry.shop.recipes_at(SPOT);
                made.iter().any(|m| m.id == r && m.outputs[0].0 == out)
            })
            .unwrap();
        industry.set_machine_recipe(SPOT, Some(base)).unwrap();
    }
    // 同料能做几种东西的机器：有和这一行投料一致的做法就点它，否则点同产物的原做法。
    {
        let out = id(&state, &row["output"]);
        let inputs = row["inputs"].as_array().unwrap();
        let mine: Vec<u32> = inputs.iter().map(|v| id(&state, v)).collect();
        let made: Vec<_> = state
            .industry
            .shop
            .recipes_at(SPOT)
            .into_iter()
            .filter(|r| r.outputs.first().is_some_and(|&(i, _)| i == out))
            .collect();
        let exact = made
            .iter()
            .find(|r| r.inputs.iter().all(|(i, _)| mine.contains(i)));
        let wanted = exact.or_else(|| made.first());
        if let Some(recipe) = wanted.filter(|r| state.industry.shop.needs_choice_at(SPOT, r.id)) {
            let industry = &mut state.industry;
            industry.set_machine_recipe(SPOT, Some(recipe.id)).unwrap();
        }
    }
    for input in row["inputs"].as_array().unwrap() {
        let item = id(&state, input);
        let count = input["count"].as_u64().unwrap() as u32;
        state
            .industry
            .with_machine(SPOT, |m| m.input.insert(item, count))
            .unwrap_or_else(|| panic!("{} 的工位不是机器", row["id"]));
    }
    for _ in 0..(row["time_ms"].as_u64().unwrap() + 100) / 50 {
        state.advance(50).unwrap();
    }
    let out = id(&state, &row["output"]);
    state
        .industry
        .read_machine(SPOT, |m| m.output.count(out))
        .unwrap()
}

#[test]
fn every_researched_method_runs_from_inputs_to_product_only_after_research() {
    let reg = registry();
    let rows: Vec<Value> =
        serde_json::from_str(include_str!("../../mw-content/data/research_recipes.json")).unwrap();
    let mut wrong = Vec::new();
    for row in &rows {
        let want = row["output"]["count"].as_u64().unwrap() as u32;
        let (before, after) = (run(&reg, row, false), run(&reg, row, true));
        if before >= want || after != want {
            wrong.push(format!(
                "{} 研究前 {before} 研究后 {after} 应为 {want}",
                row["id"]
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
