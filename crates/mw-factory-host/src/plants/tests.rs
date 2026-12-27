//! 厂房对照表自身的检查：每个方块只担一道工序，每道工序都装得上。

use std::collections::BTreeSet;

use super::{catalog, PLANTS};

/// 各厂做出来、由玩法包声明的载具物品。
pub(super) fn vehicle_items() -> String {
    let steps = PLANTS.iter().flat_map(|p| p.all_steps());
    let made = steps.flat_map(|s| s.outputs).map(|o| o.0);
    let mut keys: BTreeSet<_> = made.filter(|k| k.starts_with("vehicle_")).collect();
    keys.insert("vehicle_burner"); // 飞艇要、厂里不做的部件
    let one = |k| format!(r#"{{"key": "{k}", "name": "{k}", "category": "device"}}"#);
    let items: Vec<_> = keys.into_iter().map(one).collect();
    format!(r#"{{"items": [{}]}}"#, items.join(","))
}

/// 一个方块只归一座工厂；同一座厂里写两行算轮着做两份配方，配方号不能重。
#[test]
fn every_block_has_one_role() {
    let mut seen = BTreeSet::new();
    for plant in PLANTS {
        assert!(seen.insert(plant.terminal), "{}", plant.terminal);
        let mut own = BTreeSet::new();
        let mut recipes = BTreeSet::new();
        for step in plant.all_steps() {
            assert!(recipes.insert((step.block, step.recipe)), "{}", step.block);
            if own.insert(step.block) {
                assert!(seen.insert(step.block), "{}", step.block);
            }
            assert!(step.ms > 0, "{}", step.block);
            let made = step.outputs.len() + step.fluids_out.len();
            // 只有火炬一类的设备和风冷机柜可以只吃不产：服务器在架上服役到报废，风冷不接水。
            let burns = step.block.contains("flare") && !step.fluids_in.is_empty();
            let burns = burns || step.block == "dc_rack_air";
            assert!(made > 0 || burns, "{}", step.block);
            assert!(!step.graded || !step.outputs.is_empty(), "{}", step.block);
        }
    }
}

/// 名字写错的工序会被跳过；每一道都装上才说明方块、物品和流体名全对。
#[test]
fn every_step_resolves() {
    let mut reg = mw_world::Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    // 跃迁门的组件由终局包声明，这张精简表里要和载具物品一样补上。
    let extra = vehicle_items().replace(
        r#"{"items": ["#,
        &format!(r#"{{"items": [{}"#, super::gate::tests::piece_items()),
    );
    let (items, recipes) = mw_content::default_items_with(&extra).unwrap();
    let (state, _) = crate::FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let ready = catalog(&reg, &state.industry).devices;
    let ready: BTreeSet<_> = ready.iter().map(|d| d.model.to_string()).collect();
    let steps = PLANTS.iter().flat_map(|p| p.all_steps());
    let lost: Vec<_> = steps
        .map(|s| s.block)
        .filter(|b| !ready.contains(*b))
        .collect();
    assert!(lost.is_empty(), "{lost:?}");
}
