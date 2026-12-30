//! 成型车间的成形、可回收模具、并行开批和游戏时间换模。

mod process_site_kit;

use mw_factory_host::{FORMING_CHANGING, FORMING_DRAINING, FORMING_MISSING_MOLD};
use mw_machine::{MachineView, Recipe};
use mw_world::BlockPos;
use process_site_kit::{Rig, CTRL};

const RACK: BlockPos = BlockPos::new(CTRL.x, CTRL.y + 1, CTRL.z);
const GENERATOR: BlockPos = BlockPos::new(CTRL.x, CTRL.y, CTRL.z + 3);

fn workshop() -> Rig {
    let mut rig = Rig::new();
    rig.set(CTRL, "base:forming_controller_t2");
    rig.set(RACK, "base:port_supply");
    rig.set(CTRL.offset([0, 0, -1]), "base:port_item_in");
    rig.set(CTRL.offset([0, 0, 1]), "base:port_energy_t2");
    rig.set(CTRL.offset([0, 0, 2]), "base:cable_t2");
    rig.set(GENERATOR, "base:generator_t2");
    for x in 1..=5 {
        rig.set(CTRL.offset([x, 0, 0]), "base:shell_t2");
    }
    rig.set(CTRL.offset([6, 0, 0]), "base:port_item_out");
    rig.flush();
    assert_eq!(rig.state.industry.add_fuel(GENERATOR, "coal", 10), 10);
    let view = rig.state.process.view_at(CTRL).unwrap();
    assert!(view.formed);
    assert_eq!((view.segments, view.slots), (5, 2));
    rig
}

fn recipe(rig: &Rig, output: &str) -> Recipe {
    let output = rig.item_id(output);
    let mut recipe = rig
        .state
        .industry
        .shop
        .recipes_at(CTRL)
        .into_iter()
        .find(|r| r.outputs.iter().any(|&(id, _)| id == output))
        .expect("forming recipe");
    // 独立使用设计样例的 4 秒工时，保留实际配方键、产物和耗电。
    recipe.modes[0].duration_ms = 4_000;
    recipe
}

fn install(rig: &mut Rig, mold: &str) -> u32 {
    let item = rig.item_id(mold);
    let inserted = rig
        .state
        .industry
        .with_machine(RACK, |m| m.input.insert(item, 1));
    assert_eq!(inserted, Some(1));
    item
}

fn order(rig: &mut Rig, recipe: Recipe, batches: u32) {
    rig.state
        .industry
        .with_machine(CTRL, |m| {
            for &(input, n) in &recipe.inputs {
                let total = n * batches;
                assert_eq!(m.input.insert(input, total), total);
            }
            m.set_order(recipe, u64::from(batches), 0).unwrap();
        })
        .unwrap();
}

fn energy(rig: &Rig) -> u64 {
    rig.state
        .industry
        .read_machine(CTRL, |m| m.energy_used())
        .unwrap()
}

#[test]
fn absent_mold_blocks_start_and_installed_mold_stays_in_rack() {
    let mut rig = workshop();
    let press = recipe(&rig, "iron_plate");
    order(&mut rig, press, 1);
    rig.state.advance(1_000).unwrap();
    let window = rig.state.machine_window(CTRL, 0).unwrap();
    assert_eq!(window.reason, FORMING_MISSING_MOLD);
    assert_eq!(window.reason_item, "forming_mold_press");
    assert_eq!(energy(&rig), 0);

    let mold = install(&mut rig, "forming_mold_press");
    rig.state.advance(4_100).unwrap();
    assert!(energy(&rig) > 0);
    let stored = rig
        .state
        .industry
        .read_machine(RACK, |m| m.input.count(mold));
    assert_eq!(stored, Some(1));
}

#[test]
fn four_press_then_four_turn_hold_two_slots_and_finish_at_twenty_one_seconds() {
    let mut rig = workshop();
    let press = recipe(&rig, "iron_plate");
    let turn = recipe(&rig, "iron_rod");
    assert_eq!(
        rig.state.forming_preview(CTRL, &[press.id, turn.id]),
        Some((1, 5_000))
    );
    let turning_recipe = turn.id;
    let turning_power = turn.modes[0].power;
    assert!(turning_power > 0);
    install(&mut rig, "forming_mold_press");
    install(&mut rig, "forming_mold_turn");
    order(&mut rig, press, 4);

    rig.state.advance(4_100).unwrap();
    order(&mut rig, turn, 4);
    let window = rig.state.machine_window(CTRL, 0).unwrap();
    assert_eq!(window.reason, FORMING_DRAINING);
    rig.state.advance(3_900).unwrap();
    let before = energy(&rig);
    let window = rig.state.machine_window(CTRL, 0).unwrap();
    assert_eq!(window.reason, FORMING_CHANGING);
    assert_eq!(window.reason_item, "5000");

    rig.state.advance(4_999).unwrap();
    assert_eq!(energy(&rig), before);
    rig.state.advance(1).unwrap();
    let running = rig
        .state
        .industry
        .read_machine(CTRL, |m| m.batches())
        .unwrap();
    assert_eq!(running.len(), 2);
    assert!(running.iter().all(|b| b.recipe_id == turning_recipe));

    rig.state.advance(8_000).unwrap();
    assert_eq!(rig.state.industry.now_ms(), 21_000);
    let paid = turning_power * 4 * 4_000;
    assert_eq!(energy(&rig), before + paid);
    assert_eq!(
        rig.state.industry.read_machine(CTRL, |m| m.batches().len()),
        Some(0)
    );
}
