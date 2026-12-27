//! 每样东西用自己时代的料：早的不要后面的料，晚的不拿前面的料顶替。

/// 炼铝之前就要用到的东西不能反过来要铝；电气时代的器件不能用铁顶替。
#[test]
fn electric_parts_wait_for_aluminum_but_the_way_to_it_does_not() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let uses = |out: &str, part: &str| {
        let makers = recipes.makers(items.id(out).unwrap());
        assert!(!makers.is_empty(), "{out} 没有配方");
        makers.iter().all(|r| {
            r.ingredients()
                .iter()
                .any(|s| items.get(s.item).key == part)
        })
    };
    for k in [
        "battery",
        "grid_switch",
        "grid_meter",
        "charge_priority_controller",
        "transformer_t4",
    ] {
        assert!(uses(k, "plate_aluminum"), "{k} 应当用铝");
    }
    for k in ["transformer_t2", "transformer_t3", "electrolyzer_t3"] {
        assert!(!uses(k, "plate_aluminum"), "{k} 在炼铝之前就要用");
    }
}

/// 早期机器靠联动件，不用继电器。
#[test]
fn early_machines_use_linkages_instead_of_relays() {
    let (items, recipes) = mw_content::default_items().unwrap();
    for k in [
        "press",
        "crusher",
        "assembler",
        "lathe_t1",
        "wire_drawer_t1",
        "former_t1",
        "press_t2",
        "press_t3",
        "crusher_t3",
    ] {
        for r in recipes.makers(items.id(k).unwrap()) {
            assert!(
                r.ingredients()
                    .iter()
                    .all(|s| items.get(s.item).key != "circuit"),
                "{} 还在用继电器",
                r.id
            );
        }
    }
}

/// 蒸汽时代及以前没有电缆：那时的机器经传动轴，电缆只进电气设备。
#[test]
fn nothing_up_to_the_steam_age_is_built_from_cable_except_electrics() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let wired = |out: &str| {
        let makers = recipes.makers(items.id(out).unwrap());
        assert!(!makers.is_empty(), "{out} 没有配方");
        makers.iter().any(|r| {
            r.ingredients()
                .iter()
                .any(|s| items.get(s.item).key.starts_with("cable"))
        })
    };
    for k in [
        "water_pump_t0",
        "boiler_small_t0",
        "boiler_brick_controller_t2",
        "steam_engine_t0",
        "steam_engine_t1",
        "steam_engine_t2",
        "press_t2",
        "crusher_t2",
        "crusher_t3",
        "furnace_t2",
        "assembler_t3",
    ] {
        assert!(!wired(k), "{k} 不该要电缆");
    }
    for k in ["generator_t2", "transformer_t2"] {
        assert!(wired(k), "{k} 是电气设备，应当要电缆");
    }
}

/// 机器壳用自己时代的金属：早的不能要后面的料，晚的不能还用铁。
#[test]
fn shells_are_built_from_the_metal_of_their_era() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let plate = |out: &str| -> String {
        let r = recipes.get(&format!("shardm_shell_{out}")).unwrap();
        r.ingredients()
            .iter()
            .map(|s| items.get(s.item).key.clone())
            .find(|k| k.contains("plate"))
            .unwrap()
    };
    for (k, want) in [
        ("smelter_controller_t3", "iron_plate"),
        ("electrolyzer_t3", "iron_plate"),
        ("transformer_t3", "iron_plate"),
        ("centrifuge_t2", "plate_aluminum"),
        ("gas_generator_t1", "plate_aluminum"),
        ("electrolyzer_t4", "plate_aluminum"),
        ("pump_rig_t1", "plate_aluminum"),
        ("threshold_switch", "plate_aluminum"),
        ("cleanroom_panel", "plate_titanium"),
        ("fission_core_controller_t3", "plate_titanium"),
        ("culture_controller_t2", "plate_titanium"),
        ("chem_controller_t5", "plate_titanium"),
        ("wafer_stepper_t5", "plate_titanium"),
        ("chem_controller_t6", "plate_tungsten"),
        ("wafer_stepper_t6", "plate_tungsten"),
        ("foundry_controller_t6", "plate_tungsten"),
        ("assembly_line_controller_t7", "plate_platinum"),
        ("wafer_stepper_t7", "plate_platinum"),
        ("stack_bonder_t7", "plate_platinum"),
    ] {
        assert_eq!(plate(k), want, "{k}");
    }
}

/// 半自动从蒸汽时代起：在黄铜之前只有漏斗，物品管各档跟着主金属走。
#[test]
fn pipes_and_belts_wait_for_brass_while_hoppers_do_not() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let uses = |out: &str, part: &str| {
        let makers = recipes.makers(items.id(out).unwrap());
        assert!(!makers.is_empty(), "{out} 没有配方");
        makers.iter().all(|r| {
            r.ingredients()
                .iter()
                .any(|s| items.get(s.item).key == part)
        })
    };
    for (part, outs) in [
        (
            "plate_brass",
            &[
                "pipe",
                "pipe_t1",
                "pipe_t2",
                "conveyor",
                "robot_arm",
                "quarry",
            ][..],
        ),
        ("plate_aluminum", &["pipe_t3", "pipe_t4"]),
        ("plate_titanium", &["pipe_t5", "pipe_t6", "pipe_t7"]),
        ("iron_ingot", &["hopper"]),
    ] {
        for out in outs {
            assert!(uses(out, part), "{out} 应当用 {part}");
        }
    }
}

/// 石器和青铜时代的土窑与磨坊无需电力、不用金属与电路，从采料到烧陶/砖、磨粉在生存里走得通。
#[test]
fn stone_era_earth_kiln_and_grain_mill_work_without_power_or_metal() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let book = mw_content::station_book().unwrap();
    assert_eq!(book.tier("earth_kiln"), Some(0));
    assert_eq!(book.tier("grain_mill"), Some(0));

    // 两个站点都在工作台做，只用石器时代原料（不含金属、电路、电缆、联动件）。
    for station in ["earth_kiln", "grain_mill"] {
        let r = recipes.get(&format!("shardm_shell_{station}")).unwrap();
        assert_eq!(r.station, "workbench", "{station} 应在工作台做");
        for s in r.ingredients() {
            let k = items.get(s.item).key.as_str();
            assert!(
                matches!(k, "clay" | "cobble" | "sand" | "log" | "plank" | "stick"),
                "{station} 用了非石器时代材料 {k}"
            );
        }
    }

    // 烧制与磨粉配方均不耗电。
    for station in ["earth_kiln", "grain_mill"] {
        let list: Vec<_> = recipes.at_station(station).collect();
        assert!(!list.is_empty(), "{station} 缺少配方");
        for r in list {
            let mw_items::Kind::Process { energy, .. } = &r.kind else {
                panic!("{} 应为加工配方", r.id);
            };
            assert_eq!(*energy, 0, "{} 不应耗电", r.id);
        }
    }

    // 只靠手工、工作台、土窑（无需电力和熔炉）就能从采料烧出砖和陶器。
    let by_kiln = mw_content::survival::reachable(&items, &recipes, |s| s == "earth_kiln").unwrap();
    for k in [
        "earth_kiln",
        "brick",
        "clay_jar",
        "cookware_clay_pot",
        "flower_pot",
        "tile_ceramic",
        "ceramic_tile",
    ] {
        assert!(by_kiln.contains(k), "只靠土窑够不到 {k}");
    }

    // 磨坊把谷物、咖啡豆、可可豆磨成粉；麸皮副产挂在每条谷物磨粉配方上。
    let crops = [
        ("produce_rye", "flour_rye"),
        ("produce_rice", "flour_rice"),
        ("produce_maize", "flour_maize"),
        ("produce_barley", "flour_barley"),
        ("produce_coffee", "coffee_ground"),
        ("produce_cocoa", "cocoa_powder"),
    ];
    for (src, dst) in crops {
        let dst_id = items.id(dst).unwrap();
        let src_id = items.id(src).unwrap();
        let maker = recipes
            .makers(dst_id)
            .into_iter()
            .find(|r| r.station == "grain_mill")
            .unwrap_or_else(|| panic!("{dst} 缺少磨坊配方"));
        assert_eq!(maker.ingredients()[0].item, src_id, "{dst} 输入应为 {src}");
    }
    let known = |k: &str| items.id(k).is_some();
    let sides = mw_content::shard_items::era_byproducts(&known);
    // 水力石磨那几条另算，每份同样出 1 份麸皮（见 water_mill 测试）。
    let bran: Vec<_> = sides
        .iter()
        .filter(|(id, k, _)| k == "bran" && !id.contains("water_"))
        .collect();
    assert_eq!(bran.len(), 4, "默认物品表里的四类谷物应各副产 1 份麸皮");
    assert!(bran.iter().all(|(.., n)| *n == 1));
}

/// 整件放下的六、七档厂房设备用本时代的料：没有钨就一台也造不出来。
#[test]
fn late_plant_equipment_needs_the_metal_of_its_era() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let late: Vec<&str> = mw_content::whole_machines::machine_keys()
        .filter(|k| k.ends_with("_t6") || k.ends_with("_t7"))
        .collect();
    assert!(!late.is_empty());
    let reach = |skip: &str| {
        use mw_content::survival::{PLANT_CHIPS, RAW};
        // 成品芯片出自封装厂工序，这里当外部供料。
        let raw = RAW.split_whitespace().chain(PLANT_CHIPS.split_whitespace());
        mw_content::survival::reachable_from(&items, &recipes, raw.filter(|k| *k != skip), |_| true)
            .unwrap()
    };
    let (all, no_tungsten) = (reach(""), reach("ore_tungsten"));
    for k in late {
        assert!(all.contains(k), "{k} 从矿石做不出来");
        assert!(!no_tungsten.contains(k), "{k} 不用钨就能造");
    }
}

/// 装配机每种料最多收 64 件，超过的配方永远开不了工。
#[test]
fn assembler_recipes_fit_in_the_input_buffer() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    for r in recipes.all().iter().filter(|r| r.station == "assembler") {
        for s in r.ingredients() {
            let key = &items.get(s.item).key;
            assert!(s.count <= 64, "{} 要 {} 个 {key}", r.id, s.count);
        }
    }
}
