//! 铁器时代锻砧与锻打工序测试：覆盖工作台造砧、免电锻板/锻杆配比、与现有配方衔接及不改既有机器配方。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::shard_items::{
    station_balance, ANVIL_STATION, FORGE_PLATE_INGOTS, FORGE_PLATE_MS, FORGE_PLATE_OUTPUT,
    FORGE_ROD_INGOTS, FORGE_ROD_MS, FORGE_ROD_OUTPUT,
};
use mw_content::{default_items, shell_window_blocks, Content};
use mw_items::{Grid, ItemStack, Kind};
use mw_world::{BlockRegistry, Registry};

#[test]
fn anvil_is_crafted_from_iron_ingots_without_steam_machines() {
    let (items, recipes) = default_items().unwrap();
    let recipe = recipes
        .get("shardm_shell_anvil")
        .expect("锻砧应有工作台合成配方");
    assert_eq!(recipe.station, "workbench");
    let iron = items.id("iron_ingot").unwrap();
    let Kind::Shaped { w, h, cells } = &recipe.kind else {
        panic!("锻砧配方应为定形配方");
    };
    assert_eq!((*w, *h), (3, 3));
    assert!(cells.iter().flatten().all(|&id| id == iron));
    assert_eq!(cells.iter().flatten().count(), 7);

    let mut grid = Grid::new(3, 3);
    for (i, c) in cells.iter().enumerate() {
        grid.cells.set(i, c.map(|item| ItemStack::new(item, 1)));
    }
    let made = grid
        .craft_once(&items, &recipes)
        .expect("7 块铁锭应能合成锻砧");
    assert_eq!(items.get(made.item).key, "anvil");
}

#[test]
fn anvil_balance_is_tier_zero_and_requires_no_power() {
    let b = station_balance(ANVIL_STATION).expect("锻砧应登记暂定平衡参数");
    assert_eq!(b.tier, 0);
    assert_eq!(b.power, 0);

    let windows = shell_window_blocks().unwrap();
    assert!(windows.iter().any(|k| k == "base:anvil"));
}

#[test]
fn forging_recipes_produce_existing_plates_and_rods_at_hand_tool_ratios() {
    let (items, recipes) = default_items().unwrap();
    let forged: Vec<_> = recipes
        .all()
        .iter()
        .filter(|r| r.station == ANVIL_STATION && r.id.starts_with("shardm_forge_"))
        .collect();
    assert_eq!(forged.len(), 22, "11 种金属应各有一条锻板和一条锻杆配方");

    for (metal, ingot, plate, rod) in [
        ("iron", "iron_ingot", "iron_plate", "iron_rod"),
        ("copper", "copper_ingot", "copper_plate", "copper_rod"),
        ("tin", "ingot_tin", "plate_tin", "rod_tin"),
        ("lead", "ingot_lead", "plate_lead", "rod_lead"),
        ("zinc", "ingot_zinc", "plate_zinc", "rod_zinc"),
        ("bronze", "ingot_bronze", "plate_bronze", "rod_bronze"),
        ("brass", "ingot_brass", "plate_brass", "rod_brass"),
        ("gold", "ingot_gold", "plate_gold", "rod_gold"),
        ("silver", "ingot_silver", "plate_silver", "rod_silver"),
        ("nickel", "ingot_nickel", "plate_nickel", "rod_nickel"),
        ("steel", "ingot_steel", "plate_steel", "rod_steel"),
    ] {
        let p = recipes
            .get(&format!("shardm_forge_{metal}_plate"))
            .unwrap_or_else(|| panic!("缺少 {metal} 锻板配方"));
        assert_eq!(p.station, ANVIL_STATION);
        assert_eq!(items.get(p.output.item).key, plate);
        assert_eq!(p.output.count, FORGE_PLATE_OUTPUT);
        let Kind::Process {
            inputs,
            time_ms,
            energy,
        } = &p.kind
        else {
            panic!("{} 应为加工配方", p.id);
        };
        assert_eq!(inputs.len(), 1);
        assert_eq!(items.get(inputs[0].item).key, ingot);
        assert_eq!(inputs[0].count, FORGE_PLATE_INGOTS);
        assert_eq!(u64::from(*time_ms), FORGE_PLATE_MS);
        assert_eq!(*energy, 0);

        let r = recipes
            .get(&format!("shardm_forge_{metal}_rod"))
            .unwrap_or_else(|| panic!("缺少 {metal} 锻杆配方"));
        assert_eq!(r.station, ANVIL_STATION);
        assert_eq!(items.get(r.output.item).key, rod);
        assert_eq!(r.output.count, FORGE_ROD_OUTPUT);
        let Kind::Process {
            inputs,
            time_ms,
            energy,
        } = &r.kind
        else {
            panic!("{} 应为加工配方", r.id);
        };
        assert_eq!(inputs.len(), 1);
        assert_eq!(items.get(inputs[0].item).key, ingot);
        assert_eq!(inputs[0].count, FORGE_ROD_INGOTS);
        assert_eq!(u64::from(*time_ms), FORGE_ROD_MS);
        assert_eq!(*energy, 0);
    }

    // 确认已合入的机器配方未被改动。
    let press = recipes.get("press_iron_plate").unwrap();
    assert_eq!(press.station, "press");
    let lathe = recipes.get("lathe_iron_rod").unwrap();
    assert_eq!(lathe.station, "lathe_t1");
}

#[test]
fn anvil_forging_is_loaded_by_shell_content_and_feeds_downstream_recipes() {
    let (items, recipes) = default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();

    let anvil_id = reg.lookup("base:anvil").expect("方块表应包含 base:anvil");
    assert!(reg.is_usable(anvil_id), "锻砧应可右键交互");
    let content = Content::load_shell(&items, &recipes, &reg).unwrap();
    let list = content.recipes_for(anvil_id);
    // 另有一条砷铜打板（好锻，出得多），不在上面 11 种金属的锻打表里。
    // 铁器再加挤渣、两种淬火、制锭、精炼、压玻璃和组灯。
    assert_eq!(list.len(), 22 + 1 + 7);
    assert!(list.iter().all(|r| r.modes[0].power == 0));

    // 锻打产出的铁板、铜板确实被已有机器配方（如装配机联动件）消费。
    let iron_plate = items.id("iron_plate").unwrap();
    assert!(!recipes.uses(iron_plate).is_empty());
    let copper_plate = items.id("copper_plate").unwrap();
    assert!(!recipes.uses(copper_plate).is_empty());
}
