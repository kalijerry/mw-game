//! 产量读数：做完的批次数和每批产出，长时间推进的快路径上也对得上库存。
mod common;
use common::*;
use mw_machine::*;

const ACID: FluidId = 2;

fn recipe(outputs: Vec<(u32, u32)>, fluids: Vec<(FluidId, u32)>) -> Recipe {
    Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![],
        outputs,
        fluids: FluidIo {
            outputs: fluids,
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: 2_000,
            power: 20,
        }],
    }
}

#[test]
fn finished_batches_are_counted_and_a_running_one_is_not() {
    let mut f = Factory::new(plant(1_000));
    let mut m = machine(3, 1, 0, 100).with_tanks(&[], &[100_000]);
    m.set_order(recipe(vec![], vec![(ACID, 500)]), 1_000, 0)
        .unwrap();
    let id = f.plant.add_machine(m);
    assert_eq!(f.plant.machine(id).produced().done, 0);
    f.tick_to(11_000).unwrap();
    let made = f.plant.machine(id).produced();
    let tank = f.machine_tank(id, true, 0).unwrap();
    let amount = tank.read().unwrap().amount();
    assert_eq!(made.fluids, [(ACID, 500)]);
    assert_eq!(made.done * 500, u64::from(amount));
    assert!(made.done >= 4);
}

#[test]
fn the_count_follows_solid_output_through_a_long_tick() {
    let mut f = Factory::new(plant(1_000));
    let mut m = machine(3, 1, 0, 100);
    m.set_order(recipe(vec![(1, 2)], vec![]), 1_000, 0).unwrap();
    let id = f.plant.add_machine(m);
    f.tick_to(60_000).unwrap();
    let view = f.plant.machine(id);
    let made = view.produced();
    assert_eq!(made.items, [(1, 2)]);
    assert!(made.running);
    assert_eq!(made.done * 2, u64::from(view.output.count(1)));
    assert!(made.done >= 20);
}

#[test]
fn the_reading_names_what_the_batch_takes() {
    let mut f = Factory::new(plant(1_000));
    let mut r = recipe(vec![(1, 2)], vec![]);
    r.inputs = vec![(7, 1)];
    let mut m = machine(3, 1, 0, 100);
    m.set_order(r, 5, 0).unwrap();
    let id = f.plant.add_machine(m);
    let idle = f.plant.machine(id).produced();
    assert_eq!((idle.used_items, idle.running), (vec![(7, 1)], false));
}
