//! 终局与魔法分组的接入：物品、占位方块、中文名与顺序。期望值由各分组条目数手算，不取自实现。

use std::collections::BTreeSet;

use mw_content::shard_extra::{
    append_extra_items, extra_blocks, register_extra_blocks, DECLARED_BY_MODULE,
};
use mw_content::shard_items::{item_key, ENDGAME_GROUPS, INDUSTRY_GROUPS, MAGIC_GROUPS};
use mw_content::shard_names::zh_name;
use mw_items::Catalog;
use mw_world::{BlockRegistry, Registry};

/// 各分组的 (目录名, item 数, block 数)，按分组表顺序。
const ENDGAME: [(&str, usize, usize); 10] = [
    ("endgame-cls-component-1", 33, 0),
    ("endgame-cls-component-2", 21, 0),
    ("endgame-cls-component-later", 8, 0),
    ("endgame-cls-decor-later", 0, 32),
    ("endgame-cls-dense-core", 13, 0),
    ("endgame-cls-reward", 11, 0),
    ("endgame-cls-reward-later", 12, 0),
    ("endgame-cls-structure-1", 0, 45),
    ("endgame-cls-structure-2", 0, 41),
    ("endgame-cls-structure-later", 0, 31),
];
const MAGIC: [(&str, usize, usize); 23] = [
    ("magic-enchantment-overcharge-later", 6, 0),
    ("magic-essence-network-storage-later", 2, 4),
    ("magic-essence-research-later", 7, 2),
    ("magic-flower-mana-network-later", 1, 7),
    ("magic-life-essence-altar-later", 6, 6),
    ("magic-misc-later", 20, 9),
    ("magic-ritual-circles-later", 9, 13),
    ("magic-automation-arms", 2, 4),
    ("magic-body-augment-slots", 3, 1),
    ("magic-corruption-tier-gear", 7, 0),
    ("magic-enchantment-overcharge", 11, 0),
    ("magic-essence-network-storage", 4, 4),
    ("magic-essence-research-1", 4, 8),
    ("magic-essence-research-2", 3, 0),
    ("magic-fiber-weaving-equipment", 17, 3),
    ("magic-flower-mana-network", 0, 8),
    ("magic-infusion-interface", 0, 8),
    ("magic-life-essence-altar", 5, 13),
    ("magic-life-essence-gear", 30, 0),
    ("magic-misc", 9, 18),
    ("magic-ritual-circles-1", 31, 7),
    ("magic-ritual-circles-2", 5, 12),
    ("magic-wand-industrial-assembly", 15, 2),
];

/// 要登记的条目；停用的只留在分片里。
fn keys(groups: &[mw_content::shard_items::ShardGroup], kind: &str) -> Vec<String> {
    let retired: BTreeSet<String> = mw_content::retired_keys().collect();
    groups
        .iter()
        .flat_map(|g| mw_content::shard::load_shard(g.json).unwrap().entries)
        .filter(|e| e.kind == kind)
        .map(|e| item_key(&e.id).to_owned())
        .filter(|k| !retired.contains(k))
        .collect()
}

#[test]
fn tables_list_the_expected_groups_in_order() {
    let names =
        |g: &[mw_content::shard_items::ShardGroup]| g.iter().map(|g| g.name).collect::<Vec<_>>();
    assert_eq!(names(ENDGAME_GROUPS), ENDGAME.map(|g| g.0));
    assert_eq!(names(MAGIC_GROUPS), MAGIC.map(|g| g.0));
    for (groups, expect) in [(ENDGAME_GROUPS, &ENDGAME[..]), (MAGIC_GROUPS, &MAGIC[..])] {
        for (g, (_, items, blocks)) in groups.iter().zip(expect) {
            let shard = mw_content::shard::load_shard(g.json).unwrap();
            let n = |k: &str| shard.entries.iter().filter(|e| e.kind == k).count();
            assert_eq!((n("item"), n("block")), (*items, *blocks), "{}", g.name);
        }
    }
}

#[test]
fn items_and_placement_items_are_appended_with_chinese_names() {
    let base = || {
        let mut c = Catalog::default();
        mw_sandbox::append_items(&mut c).unwrap();
        c
    };
    let mut c = base();
    let known = base().build().unwrap().0;
    let before = known.len();
    let e = append_extra_items(&mut c, &known, ENDGAME_GROUPS).unwrap();
    let m = append_extra_items(&mut c, &known, MAGIC_GROUPS).unwrap();
    // 终局 item 81 = 33+21+8+13+11+12 减 17 件展示物，block 143 = 32+45+41+31，再减去停用的 6 个。
    // 魔法 23 组：item 197 = 各组 item 之和（组间无重复），block 129 = 各组 block 之和，其中 essence_pot、infusion_pedestal_center、infusion_pedestal_side 3 个由玩法模块声明，跳过。
    // 故放置物品 129 - 3 = 126，跳过数为 3。停用的 18 个（见 shard_items/retired.rs）不再登记。
    assert_eq!(
        (e.items_added, e.placement_items_added, e.skipped),
        (81, 143, 0)
    );
    assert_eq!(
        (m.items_added, m.placement_items_added, m.skipped),
        (177, 122, 3)
    );
    let (reg, _) = c.build().unwrap();
    assert_eq!(reg.len(), before + 81 + 143 + 177 + 122);
    // 顺序：同表内先全部 item，再全部放置物品，保持分组内条目顺序。
    let mut expect = keys(ENDGAME_GROUPS, "item");
    let retired: BTreeSet<_> = mw_content::retired_keys().collect();
    expect.retain(|key| !retired.contains(key));
    expect.extend(keys(ENDGAME_GROUPS, "block"));
    let retired: BTreeSet<String> = mw_content::shard_items::retired_keys().collect();
    expect.extend(
        keys(MAGIC_GROUPS, "item")
            .into_iter()
            .filter(|k| !retired.contains(k)),
    );
    // 玩法模块声明的 3 个方块不登记，也没有放置物品。
    expect.extend(
        keys(MAGIC_GROUPS, "block")
            .into_iter()
            .filter(|k| !DECLARED_BY_MODULE.contains(&k.as_str()) && !retired.contains(k)),
    );
    for (i, key) in expect.iter().enumerate() {
        assert_eq!(reg.id(key).unwrap().0 as usize, before + i, "{key}");
    }
    let mut seen = BTreeSet::new();
    for key in &expect {
        let name = zh_name(key).unwrap_or_else(|| panic!("缺少中文名 {key}"));
        assert!(!name.is_ascii());
        assert_eq!(reg.get(reg.id(key).unwrap()).name, name);
        assert!(seen.insert(name), "显示名重复：{name}");
    }
}

#[test]
fn no_key_collides_with_industry_shards_or_each_other() {
    let industry: BTreeSet<String> = ["item", "block"]
        .iter()
        .flat_map(|k| keys(INDUSTRY_GROUPS, k))
        .collect();
    let mut all = BTreeSet::new();
    for g in [ENDGAME_GROUPS, MAGIC_GROUPS] {
        for k in ["item", "block"] {
            for key in keys(g, k) {
                assert!(!industry.contains(&key), "{key} 与工业分片重名");
                assert!(all.insert(key.clone()), "{key} 重复");
            }
        }
    }
    assert_eq!(all.len(), 81 + 143 + 177 + 125);
}

const CUBES: &[&str] = &[
    "contract_desk",
    "contract_bench",
    "contract_site",
    "cooling_water_pipe",
    "cooling_water_main",
    "cold_pipe",
    "cold_pipe_lagged",
    "cold_main",
    "cold_main_lagged",
    "cooling_tower_wet_t4",
    "air_cooler_bank_t4",
    "river_intake_t4",
    "chiller_water_t4",
    "chiller_brine_t4",
    "jacket_reactor_t4",
    "cold_exchanger_t4",
    "quench_tank_t4",
    "brine_freezer_t4",
    "cryo_pipe",
    "cryo_pipe_vacuum",
    "helium_refrigerator_t6",
    "sc_magnet",
    "nitrogen_liquefier_t6",
    "helium_separator_t6",
    "helium_purifier_t6",
    "tape_coater_t6",
    "oxygen_anneal_t6",
    "sc_cable_ln2_t6",
    "sc_cable_lhe_t6",
    "plant_hvac",
    "plant_esd_floor",
    "flare_t3",
    "waste_disposer_t3",
    "via_bath",
    "via_plater",
    "via_etch_t4",
    "smd_feeder",
    "smd_preheat",
    "smd_peak",
    "smd_cool",
    "ion_softener",
    "ion_membrane",
    "ion_exchange",
    "ion_polish",
    "rinse_surface",
    "rinse_ion",
    "rinse_pure",
    "generator_rare_earth_t3",
    // 同位素车间的设备是整格方块。
    "iso_target_press",
    "iso_core_channel",
    "iso_beam_target",
    "iso_pool",
    "iso_hot_cell",
    "iso_hot_cell_heavy",
    "iso_manipulator",
    "iso_dispenser",
    "weld_rt_source_t4",
];

#[test]
fn blocks_register_after_existing_ones_and_skip_known() {
    let mut reg = Registry::new();
    let base = reg.len();
    let first = register_extra_blocks(&mut reg, ENDGAME_GROUPS).unwrap();
    let second = register_extra_blocks(&mut reg, MAGIC_GROUPS).unwrap();
    // 156 个终局方块（含跃迁门核心、四种引力加工设备、统筹台和厂务口），加整件放下的大型设备；后者的数量从总表数，加设备不用改这里。
    let whole: Vec<_> = mw_content::whole_machines::machine_keys().collect();
    assert_eq!((first.len(), second.len()), (156 + whole.len(), 122));
    // 能转向的各多三个朝向：大型设备里只有终端和天仪控制器是一格不转向的，终局方块里有致密压缩机、
    // 燃料合成机、冷却机、三档钻机和三型熔炉炉膛。头一次登记时带上共用的占位格（7×7×4 去掉主格自己）。
    let turning = { whole.iter() }
        // 合同的三种台子、稀土发电机、精密空调、防静电地板、火炬、废料处理炉和制冷设备是整格方块，没有造型，也不转向。
        .filter(|k| {
            !k.starts_with("plant_terminal_")
                && **k != "gyro_forge_controller"
                && !CUBES.contains(k)
                // 跃迁门的专用线工位和工装也是整格方块。
                && !k.starts_with("gate_")
        })
        .count();
    assert_eq!(
        reg.len(),
        base + 156 + whole.len() + 122 + (turning + 9) * 3 + (7 * 7 * 4 - 1)
    );
    let blocks = extra_blocks(ENDGAME_GROUPS).unwrap();
    assert_eq!(reg.lookup(&blocks[0].id).unwrap().0 as usize, base);
    // 重复调用不再登记。
    assert!(register_extra_blocks(&mut reg, ENDGAME_GROUPS)
        .unwrap()
        .is_empty());
}

/// 设计表里写着“仅发光”的装饰和名字叫灯的方块，放下去要真的照亮四周。
#[test]
fn decorative_lights_give_light() {
    let mut reg = Registry::new();
    register_extra_blocks(&mut reg, ENDGAME_GROUPS).unwrap();
    register_extra_blocks(&mut reg, MAGIC_GROUPS).unwrap();
    for key in [
        "lamp",
        "chandelier",
        "crystal_lamp",
        "float_candle",
        "glow_stone",
        "star_lamp",
        "resolver_ring_lamp",
    ] {
        let id = reg.lookup(&format!("base:deco_{key}")).expect(key);
        assert!(reg.emission(id) >= 11, "{key} 不发光");
    }
}
