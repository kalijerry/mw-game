//! 难熔件（#5436 第一段）：钨锭要经过锻打和退火，没有别的路；压模挤杆比浇铸省料。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::Content;
use mw_world::{BlockRegistry, Registry};

/// 钨粉只在钨还原炉里还原，造炉子要五档控制板，它的成品芯片出自封装厂工序，本包当外部供料。
/// 炉子和信息时代工程本身不用钨，由 mw-play 的 era_parts 核对。
fn raw() -> impl Iterator<Item = &'static str> {
    use mw_content::survival::{PLANT_CHIPS, RAW};
    [RAW, PLANT_CHIPS]
        .into_iter()
        .flat_map(str::split_whitespace)
}

#[test]
fn tungsten_ingots_need_forging_and_annealing() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let reach = |banned: &str| {
        let raw = raw();
        mw_content::survival::reachable_from(&items, &recipes, raw, |s| s != banned).unwrap()
    };
    let all = reach("");
    for key in ["w_forged", "ingot_tungsten", "die_tungsten", "rod_tungsten"] {
        assert!(all.contains(key), "{key} 从原料做不出来");
    }
    for station in ["press", "annealing_furnace"] {
        let left = reach(station);
        assert!(!left.contains("ingot_tungsten"), "不用 {station} 也出钨锭");
    }
}

#[test]
fn each_step_runs_on_its_machine_and_the_die_saves_stock() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let chem = Content::load_shell_chem(&items, &recipes, &reg).unwrap();
    let id = |key: &str| items.id(key).unwrap().0;
    let find = |block: &str, out: &str| {
        let block = reg.lookup(block).unwrap();
        let list = chem.recipes_for(block);
        list.iter()
            .find(|r| r.outputs.first().is_some_and(|o| o.0 == id(out)))
            .unwrap_or_else(|| panic!("缺 {out} 的配方"))
    };
    let forge = find("base:press_t5", "w_forged");
    assert_eq!(forge.inputs, [(id("w_bar"), 1)]);
    let anneal = find("base:annealing_furnace", "ingot_tungsten");
    assert_eq!(anneal.inputs, [(id("w_forged"), 1)]);
    assert_eq!(anneal.outputs, [(id("ingot_tungsten"), 2)]);
    let scrap = find("base:crusher_t5", "powder_tungsten");
    assert!(scrap.outputs[0].1 <= 2, "回粉不能比锻坯用的料多");
    // 浇铸一锭出 2 根杆；压模整批连做压模的 4 锭算上仍然多出。
    let rod = find("base:press_t5", "rod_tungsten");
    assert!(rod.outputs[0].1 > (24 + 4) * 2);
}

#[test]
fn the_fitting_line_has_a_good_and_a_degraded_way_for_each_part() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let chem = Content::load_shell_chem(&items, &recipes, &reg).unwrap();
    let line = reg.lookup("base:component_line_controller_t6").unwrap();
    let id = |key: &str| items.id(key).unwrap().0;
    let find = |out: &str| {
        let list = chem.recipes_for(line);
        (list.iter().position(|r| r.outputs[0].0 == id(out)))
            .unwrap_or_else(|| panic!("组件线缺 {out}"))
    };
    for part in ["casing", "drive", "actuator"] {
        let good = find(&format!("{part}_t6"));
        let off = find(&format!("{part}_off_t6"));
        let list = chem.recipes_for(line);
        assert_eq!(list[good].inputs, list[off].inputs, "{part} 两条用料要一样");
        // 同料时恒温做法排在前面，不恒温时它被跳过。
        assert!(good < off);
    }
    // 驱动件的料里含执行件那一套，五样齐了要先做驱动件。
    assert!(find("drive_t6") < find("actuator_t6"));
}
