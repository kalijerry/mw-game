//! 冶炼线与合金炉的机器壳按工位共用配方表。预期数量由配方表独立数出，不从实现回填。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::{default_items, Content};
use mw_world::{BlockRegistry, Registry};

fn registry(with_shells: bool) -> Registry {
    let mut reg = Registry::new();
    let mut stone = mw_world::BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    if with_shells {
        register_shell_blocks(&mut reg).unwrap();
    }
    reg
}

#[test]
fn smelting_line_machines_share_one_recipe_list_per_station() {
    let (items, recipes) = default_items().unwrap();
    let full = registry(true);
    let c = Content::load_shell(&items, &recipes, &full).unwrap();
    let id = |n: &str| full.lookup(&format!("base:{n}")).unwrap();
    let key = |item: u32| items.get(mw_items::ItemId(item)).key.clone();
    // 同一工位的各档机器看到同一张配方表。不写条数：加配方不用改这里，删配方由 known_recipes.txt 拦。
    for blocks in [
        vec!["washer_t1", "washer_t2", "washer_t3", "washer_t4"],
        vec![
            "separator_t3",
            "separator_t4",
            "separator_t5",
            "separator_t6",
        ],
        vec!["furnace_t2", "furnace_t3"],
    ] {
        let list = |b: &str| {
            c.recipes_for(id(b))
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>()
        };
        let first = list(blocks[0]);
        assert!(!first.is_empty(), "{}", blocks[0]);
        for b in &blocks[1..] {
            assert_eq!(list(b), first, "{b}");
        }
    }
    // 洗选：3 份粉分出 2 份粉与 1 份尾砂，3000 毫秒，一档功率 1：每 50 毫秒一份，共 60 单位。
    let wash = c
        .recipes_for(id("washer_t1"))
        .iter()
        .find(|r| r.inputs.len() == 1 && key(r.inputs[0].0) == "iron_dust")
        .unwrap();
    let outs: Vec<_> = wash.outputs.iter().map(|&(i, n)| (key(i), n)).collect();
    assert_eq!(
        outs,
        [("iron_dust".to_owned(), 2), ("tailings".to_owned(), 1)]
    );
    assert_eq!(wash.inputs[0].1, 3);
    assert_eq!(wash.modes[0].duration_ms, 3000);
    assert_eq!(wash.modes[0].power, 60 * 1000 / 3000);
    // 熔炼：3 份矿出 2 份锭与 1 份炉渣，4000 毫秒，功率 1：共 80 单位。
    let smelt = c
        .recipes_for(id("furnace_t3"))
        .iter()
        .find(|r| key(r.inputs[0].0) == "copper_ore")
        .unwrap();
    let outs: Vec<_> = smelt.outputs.iter().map(|&(i, n)| (key(i), n)).collect();
    assert_eq!(
        outs,
        [("copper_ingot".to_owned(), 2), ("slag".to_owned(), 1)]
    );
    assert_eq!(smelt.modes[0].power, 80 * 1000 / 4000);
    // 分离：4 份尾砂补收 1 份粉，5000 毫秒，功率 2：共 200 单位。
    let sep = c
        .recipes_for(id("separator_t6"))
        .iter()
        .find(|r| key(r.inputs[0].0) == "tailings")
        .unwrap();
    assert_eq!(
        (key(sep.inputs[0].0), sep.inputs[0].1, sep.outputs.len()),
        ("tailings".to_owned(), 4, 1)
    );
    assert_eq!(sep.modes[0].power, 200 * 1000 / 5000);
    // 九种核心金属配方图真实连通、非自环、无死端：
    // 铁/铜/锡/锌/铅/银/铬/铀均须满足 mined -> powder 且 powder -> 下游锭；
    // 铝土矿严格直供 T4 铝厂房 alum_digester_t4（不经 furnace_t2 捷径）。
    for p in mw_content::shard_items::CORE_METAL_PATHS {
        let mined_id = items.id(p.mined_item).unwrap();
        if let Some(powder) = p.powder_item {
            let powder_id = items.id(powder).unwrap();
            let wash_ok = recipes
                .uses(mined_id)
                .iter()
                .any(|r| r.output.item == powder_id && r.output.item != mined_id);
            assert!(
                wash_ok,
                "{} 缺少 {} -> {powder} 洗选衔接",
                p.metal, p.mined_item
            );
            let target_ingot = match p.metal {
                "iron" => "iron_ingot",
                "copper" => "copper_ingot",
                _ => p.terminal,
            };
            let target_id = items.id(target_ingot).unwrap();
            let smelt_ok = recipes
                .uses(powder_id)
                .iter()
                .any(|r| r.output.item == target_id && r.output.item != powder_id);
            assert!(
                smelt_ok,
                "{} 精粉 {powder} 缺少至 {target_ingot} 的消费配方",
                p.metal
            );
            if let Some(tail) = p.tailings_item {
                let tail_id = items.id(tail).unwrap();
                let sep_ok = recipes
                    .uses(tail_id)
                    .iter()
                    .any(|r| r.output.item == powder_id && r.output.item != tail_id);
                assert!(sep_ok, "{} 尾砂 {tail} 缺少至 {powder} 的分离配方", p.metal);
            }
        } else {
            assert_eq!(
                (p.metal, p.mined_item, p.terminal),
                ("bauxite", "ore_bauxite", "alum_digester_t4")
            );
        }
    }
}

#[test]
fn alloyers_share_one_alloy_list_and_conserve_mass() {
    let (items, recipes) = default_items().unwrap();
    let full = registry(true);
    let c = Content::load_shell(&items, &recipes, &full).unwrap();
    let id = |n: &str| full.lookup(&format!("base:{n}")).unwrap();
    let key = |item: u32| items.get(mw_items::ItemId(item)).key.clone();
    // 一至五档合金炉共用一张配方表。
    let list = |t: u32| {
        let block = id(&format!("alloyer_t{t}"));
        c.recipes_for(block)
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>()
    };
    assert!(!list(1).is_empty());
    for t in 2..=5 {
        assert_eq!(list(t), list(1), "t{t}");
    }
    // 质量守恒：投入锭数等于产出锭数，不损耗。
    for r in c.recipes_for(id("alloyer_t3")) {
        let put: u32 = r.inputs.iter().map(|x| x.1).sum();
        assert_eq!(r.outputs.len(), 1);
        assert_eq!(put, r.outputs[0].1, "{}", key(r.outputs[0].0));
    }
    // 青铜：3 铜锭 + 1 锡锭得 4 青铜锭，4000 毫秒，功率 1：共 80 单位。
    let bronze = c
        .recipes_for(id("alloyer_t1"))
        .iter()
        .find(|r| key(r.outputs[0].0) == "ingot_bronze")
        .unwrap();
    assert_eq!(bronze.modes[0].duration_ms, 4000);
    assert_eq!(bronze.modes[0].power, 80 * 1000 / 4000);
}

#[test]
fn shell_cables_follow_the_tier_capacity_table() {
    let d: serde_json::Value = serde_json::from_str(mw_content::SHELL_JSON).unwrap();
    let cables = d["cables"].as_array().unwrap();
    assert_eq!(cables.len(), 8);
    for (t, c) in cables.iter().enumerate() {
        assert_eq!(c["block"], format!("base:cable_t{t}"));
        assert_eq!(c["tier"], t);
        assert_eq!(c["capacity"], mw_machine::TIER_CAPACITY[t]);
    }
}
