//! 默认物品的来源。

mod legacy_support;

use legacy_support::base_sources;
use mw_content::default_items;
use mw_content::shard::load_shard;
use mw_content::shard_items::{item_key, INDUSTRY_GROUPS};

/// 底座以外的地形、植物与特产方块：只能在世界里开采或采集。
const WILD: &str = "\
    creative_source ruin_brick ruin_brick_cracked ruin_floor ruin_pillar ruin_marker \
    ruin_stair ruin_door_t1 ruin_door_t2 ruin_door_t3 regolith_t1 regolith_t2 regolith_t3 \
    slag_rock glassy_rock vacuum_dust clump_rock clump_crust reef_crystal_rock \
    reef_slag_rock reef_tundra_soil reef_bridge_plank realm_ground_1 realm_ground_2 \
    realm_ground_3 realm_ground_4 realm_ground_5 realm_ground_6 specialty_near_spore_bloom \
    specialty_near_rime_flower specialty_far_ash_cap specialty_far_slag_bloom \
    specialty_deep_glow_lichen specialty_reef_crystal specialty_reef_slag \
    specialty_reef_tundra specialty_realm_1 specialty_realm_2 specialty_realm_3 \
    specialty_realm_4 specialty_realm_5 specialty_realm_6 \
    ore_uranium ore_bauxite ore_chromium ore_gold ore_lead ore_silver ore_titanium \
    ore_iridium ore_reef_crystal ore_reef_slag geothermal_vent \
    hot_steel cooling_steel \
";

#[test]
fn builtin_data_loads_and_every_item_is_reachable_or_raw() {
    let (items, recipes) = default_items().unwrap();
    assert!(items.len() > 20 && recipes.all().len() > 15);
    // 底座物品的来处写在主题文件的 sources 里。
    let base = base_sources();
    let raw = [
        // 库网：矿脉方块只能开采，创造盘只来自创造模式。
        "vault_ore_resonite",
        "vault_ore_resonite_charged",
        "vault_disk_creative",
        // 算力单元：机房控制器按流体配方产出，宿主随即取走投给研究系统。
        "compute_unit",
        // 硝化中间体：化工控制器按流体配方产出。
        "nitro_compound",
        // 远行燃料的氧化剂：化工控制器按流体配方产出。
        "oxidizer",
        // 纯碱：化工控制器脱碳的副产（玻璃厂另有整套做法）。
        "soda_ash",
        // 制磷酸的副产石膏：化工控制器按流体配方产出。
        "gypsum",
        // 钛、硅提纯链的中间料：只由流体配方产出，整条链另见 refining_chain。
        "titanium_sponge",
        "magnesium",
        "magnesium_chloride",
        "raw_silicon",
        "polysilicon",
        // 赤泥：混合机溶出铝土矿时按流体配方产出。
        "red_mud",
        // 残极：电解机按流体配方换下。
        "anode_butt",
        // 生胶：混合机按流体配方凝出。
        "raw_rubber",
        "refining_slag",
        "chloride_residue",
        // 铀富集线：化工控制器、离心机和铸造控制器按流体配方产出。
        "yellowcake",
        "depleted_uranium",
        "uranium_pellet",
        // 钨处理线的中间料：化工控制器按流体配方产出。
        "tungsten_oxide",
        // 由封装厂的进给总成检测工位产出。
        "bench_pass",
        // 七档部件的半成品：包铂、烧结和浇注都在化工表里，整条链由 staged_reachability 核对。
        "tungsten_platinum_powder",
        "tungsten_platinum_billet",
        "ceramic_green",
        "ceramic_substrate",
        "rotor_blank",
        // 超重元素线：靶材和安瓿走流体配方，核素和废靶由热线设备产出，整条链由 mw-factory-host 的 hot_line 核对。
        "heavy_salt",
        "heavy_feed_pure",
        "heavy_target_thin",
        "heavy_target_medium",
        "heavy_target_thick",
        "heavy_target_spent",
        "light_ion_ampoule",
        "neutron_capsule",
        "island_nuclide",
        "long_heavy_nuclide",
        "nuclide_shards",
        "superheavy_alloy_ingot",
        // 量子线：芯片工序都带流体，配比卡由控制柜产出，整条链由 mw-factory-host 的 quantum 核对。
        "quantum_substrate",
        "film_wafer",
        "junction_wafer",
        "qubit_die",
        "qubit_pair",
        "qubit_odd",
        "quantum_sensor",
        "control_harness_mux",
        "helium3_charge",
        "ratio_card",
        // 耐火窑按流体配方产出，整条链另见 mw-mod-machine 的 steam_steel。
        "silica_brick",
        "magnesia",
        "magnesia_brick",
        // 熄焦、烧结也是流体配方，见同一个测试。
        "hot_coke",
        "sinter",
        "dried_fireclay_brick",
        // 单晶叶片线的中间料：铸造厂与化工控制器按流体配方产出。
        "nickel_master_alloy",
        "superalloy_ingot",
        "wax_pattern",
        "ceramic_shell",
        "cast_blade",
        "gating_scrap",
        // 焊缝探伤挑出的箱体，重焊一次。
        "flawed_case_t5",
        "flawed_weldment",
        "turbine_blade",
        // 光模块线的中间料。
        "fiber_preform",
        "optical_fiber",
        "waveguide_blank",
        "waveguide_chip",
        "laser_source",
        "optical_module",
        "optical_scrap",
        // 工业满桶走化工控制器的流体配方，另测装卸守恒。
        "bucket_hydrogen",
        "bucket_oxygen",
        "bucket_crude_oil",
        // 刷石机只在空岛版有配方（editions/sky/recipes/start.json）。
        "cobble_maker",
        // 暂存块还没有作用，先撤了配方。
        "vault_proc_buffer_t1",
        "vault_proc_buffer_t2",
        "vault_proc_buffer_t3",
        "vault_proc_buffer_t4",
    ];
    // 工业分片物品里许多是开采或机器产出，对应方块与机器接入前没有来源，
    // 这里只统计数量；旧表物品仍须有来源。
    let shard_keys: std::collections::BTreeSet<String> = INDUSTRY_GROUPS
        .iter()
        .flat_map(|g| load_shard(g.json).unwrap().entries)
        .filter(|e| e.kind == "item")
        .map(|e| item_key(&e.id).to_owned())
        // 机器壳的放置物品已有暂定合成配方，不在此豁免，须走下面的来源断言。
        // 物流方块的放置物品暂无合成配方。
        .chain(
            mw_content::logistics_blocks::logistics_blocks()
                .into_iter()
                .map(|b| b.key),
        )
        // 终局与魔法分组里的物品与方块的放置物品暂无合成配方，规则模块接线时补。
        .chain(
            mw_content::shard_items::ENDGAME_GROUPS
                .iter()
                .chain(mw_content::shard_items::MAGIC_GROUPS)
                .flat_map(|g| load_shard(g.json).unwrap().entries)
                .filter(|e| e.kind == "item" || e.kind == "block")
                .map(|e| item_key(&e.id).to_owned()),
        )
        // 生物档案由采样针从活物身上取。
        .chain(["bird", "hoofed", "predator", "shore", "beast"].map(|g| format!("archive_{g}")))
        // 绝缘子和变压器芯体改由厂房工序产出。
        .chain(["insulator", "transformer_unit"].map(str::to_owned))
        // 各厂的中间料和成品由厂房工序产出。
        .chain(mw_content::whole_machines::goods_keys().map(str::to_owned))
        // 工艺图纸由时代工程结给，做不做得到由 mw-play 的 era_parts 核对。
        .chain(["electric", "info", "smart", "beyond"].map(|e| format!("era_plan_{e}")))
        // 热锭是冷却器的输入，目前没有产出途径（待设计），同样只统计数量。
        .chain(
            mw_content::shard_items::HOT_INGOTS
                .iter()
                .map(|h| h.0.to_owned()),
        )
        .collect();
    // 浇铸等流体配方产出的物品不在单产物配方表里。
    let book = mw_content::station_book().unwrap();
    let poured: std::collections::BTreeSet<&str> = book
        .fluids()
        .iter()
        .flat_map(|r| r.items_out.iter().map(|(k, _)| k.as_str()))
        .collect();
    let mut sourceless = 0;
    for id in items.ids() {
        let d = items.get(id);
        if shard_keys.contains(&d.key) {
            sourceless += usize::from(recipes.makers(id).is_empty());
            continue;
        }
        assert!(
            poured.contains(d.key.as_str())
                || raw.contains(&d.key.as_str())
                || base.contains(&d.key)
                || WILD.split_whitespace().any(|k| k == d.key)
                || !recipes.makers(id).is_empty()
                // 蜂巢由蜂箱产出，品系能否配出由蜂场线的测试核对。
                || d.key.starts_with("comb_"),
            "{} 无来源",
            d.key
        );
    }
    println!("分片物品无配方来源：{sourceless}");
}
