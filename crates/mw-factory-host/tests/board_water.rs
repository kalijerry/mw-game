//! 覆铜板到回流焊与水筒到刻蚀：按真实设备、配方和厂房核对。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out};
use hall_kit::Hall;
use mw_world::BlockPos;

/// 在本来的光刻设备旁接快洗支线。满洁净时水质分别允许六、七、八枚合格。
#[test]
fn rinse_water_caps_yield_and_scrap_is_conserved() {
    for (rig, water, good) in [
        ("rinse_surface", "water_ro", 6),
        ("rinse_ion", "water_di", 7),
        ("rinse_pure", "water_up", 8),
    ] {
        let mut hall = Hall::open(None);
        let rows = [
            "plant_control+plant_power",
            // 不放拉晶炉：放了的话碎晶会留在厂里回炉，这里要在出料口清点。
            "wafer_saw_t5+wafer_cleaner_t5+wafer_cleaner_t5+plant_control+plant_power",
        ];
        let far = build(&mut hall, "plant_terminal_wafer", &["hydrogen"], &rows);
        let port = out(far);
        hall.put(BlockPos::new(4, 2, 4), rig);
        hall.flush();
        hall.run(120_000);
        let goods = [("wafer_g2", 1), (water, 1)];
        load(&mut hall, &goods, &[("hydrogen", 50)]);
        hall.run(120_000);
        assert_eq!(hall.output(port, "chip_g2"), good, "{rig}");
        assert_eq!(hall.output(port, "fines_silicon"), 8 - good, "{rig}");
    }
}

/// 配方和厂内设备交替推导，钢、芯片和过滤耗材都从世界原料起步。
#[test]
fn standalone_boards_and_the_water_cycle_are_reachable() {
    use mw_content::survival::{reachable_from, RAW};
    use std::collections::BTreeSet;

    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let mut raw: BTreeSet<_> = RAW.split_whitespace().collect();
    // 树脂可由树木采集，尾砂是洗矿副产，两者都不在单产物表里。
    raw.extend(["resin", "tailings"]);
    let have = loop {
        let seeds = raw.iter().copied();
        let have = reachable_from(&items, &recipes, seeds, |_| true).unwrap();
        let before = raw.len();
        for step in mw_factory_host::plant_steps() {
            if have.contains(step.block) && step.inputs.iter().all(|(k, _)| have.contains(*k)) {
                let made = step.outputs.iter().map(|(k, _)| *k);
                raw.extend(made.filter(|k| items.id(k).is_some()));
            }
        }
        if before == raw.len() {
            break have;
        }
    };
    // 上游金属和硅料可以来自其他工厂，但不能把板厂中间产物直接送给装配机。
    let inputs = [
        "assembler",
        "crusher",
        "plate_rubber",
        "plate_resin",
        "copper_plate",
        "rod_titanium",
        "gear_aluminum",
        "raw_silicon",
        "ingot_tin",
        "circuit",
        "lye",
        "powder_sulfur",
        "iron_rod",
        "wire",
        "powder_coal",
    ];
    for key in inputs {
        assert!(have.contains(key), "上游缺少 {key}");
    }
    let mut feed: BTreeSet<_> = RAW.split_whitespace().collect();
    feed.extend(inputs);
    feed.insert("resin");
    let standalone = reachable_from(&items, &recipes, feed, |_| true).unwrap();
    for key in [
        "copper_foil",
        "pcb_laminate",
        "via_seed",
        "smd_cap",
        "pcb_soldered",
        "smd_rework",
        "smd_panel",
        "scrubber",
    ] {
        assert!(standalone.contains(key), "{key}");
    }
    for key in [
        "water_up",
        "ion_spent",
        "ion_clean",
        "rinse_pure",
        "via_bath",
        "via_plater",
        "via_etch_t4",
        "smd_cool",
        "chip_g2",
    ] {
        assert!(have.contains(key), "{key}");
    }
    let reclaim = recipes.all().iter().find(|r| r.id.ends_with("ion_elute"));
    let reclaimed = reclaim.unwrap();
    assert_eq!(items.get(reclaimed.output.item).key, "ion_clean");
    assert_eq!(reclaimed.output.count, 4);
}

/// 一根软化柱供十六筒，反渗透排掉四分之一，混床和抛光不再损失水。
#[test]
fn two_litres_make_twelve_polished_portions() {
    let mut hall = Hall::open(None);
    let rows = [
        "plant_control+plant_power",
        "water_settler_t4+water_aerator_t4+water_filter_t4+plant_control+plant_power",
    ];
    let far = build(&mut hall, "plant_terminal_water", &["water"], &rows);
    let port = out(far);
    let stations = ["ion_softener", "ion_membrane", "ion_exchange", "ion_polish"];
    for (x, rig) in (3..).zip(stations) {
        hall.put(BlockPos::new(x, 2, 4), rig);
    }
    hall.flush();
    hall.run(60_000);
    let parts = [
        ("filter_t1", 1),
        ("filter_t2", 1),
        ("filter_t3", 1),
        ("ion_beads", 1),
    ];
    load(&mut hall, &parts, &[("water", 2_000)]);
    hall.run(180_000);
    assert_eq!(hall.output(port, "water_up"), 12);
    assert_eq!(hall.output(port, "ion_spent"), 1);
}

/// 四块钻孔板沉铜电镀再蚀刻，接原有印刷机，料带和锡走新三段回流焊。
#[test]
fn plated_panels_enter_the_existing_test_flow() {
    let mut hall = Hall::open(None);
    let rows = [
        "plant_control+plant_power",
        "plant_control+plant_power",
        "pcb_printer_t4+pcb_press_t4+pcb_drill_t4+pcb_foil_mill_t4+plant_loader+plant_control+plant_power",
    ];
    let liquids = ["sulfuric_acid", "molten_tin"];
    let port = out(build(&mut hall, "plant_terminal_pcb", &liquids, &rows));
    let plating = ["via_bath", "via_plater", "via_etch_t4"];
    let reflow = ["smd_feeder", "smd_preheat", "smd_peak", "smd_cool"];
    for (x, rig) in (3..).zip(plating).chain((9..).zip(reflow)) {
        hall.put(BlockPos::new(x, 2, 4), rig);
    }
    hall.flush();
    hall.run(60_000);
    let parts = [
        ("pcb_drilled", 4),
        ("copper_foil", 1),
        ("copper_plate", 1),
        ("powder_resin", 1),
        ("smd_part", 4),
    ];
    let feed = [("sulfuric_acid", 100), ("molten_tin", 40)];
    load(&mut hall, &parts, &feed);
    hall.run(180_000);
    assert_eq!(hall.output(port, "pcb_soldered"), 4);
}
