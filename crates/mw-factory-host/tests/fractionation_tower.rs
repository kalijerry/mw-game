//! 验证分馏塔按实际出口收料，塔底残油可进入更高的塔，且满口阻止开工。

mod fractionation_tower_kit;
mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::MachineWindow;
use mw_world::{BlockPos, Coord};

fn fluid(hall: &Hall, key: &str) -> u32 {
    hall.state.industry.shop.fluid_id(key).unwrap()
}

fn choose_input(hall: &mut Hall, tower: BlockPos, key: &str, ml: u32) {
    let input = fluid(hall, key);
    let shop = &mut hall.state.industry.shop;
    let recipe = shop
        .recipes_at(tower)
        .into_iter()
        .find(|r| r.fluids.inputs == [(input, ml)])
        .unwrap();
    shop.set_recipe_choice(tower, Some(recipe.id)).unwrap();
}

fn power(hall: &mut Hall, tower: BlockPos, tier: Coord) {
    hall.put(tower.offset([0, 0, 2]), &format!("cable_t{tier}"));
    hall.put(tower.offset([0, 0, 3]), "creative_source");
}

fn load(hall: &mut Hall, tower: BlockPos, input: u32, ml: u32) {
    let inlet = tower.offset([1, 0, 0]);
    let filled = hall
        .state
        .industry
        .with_machine(inlet, |m| m.tanks_in[0].write().unwrap().fill(input, ml))
        .unwrap();
    assert_eq!(filled.unwrap(), ml);
}

fn drain(hall: &mut Hall, tower: BlockPos, layer: Coord) -> Option<(u32, u32)> {
    hall.state
        .industry
        .with_machine(tower.offset([-1, layer, 0]), |m| {
            m.tanks_out[0].write().unwrap().drain(u32::MAX)
        })
        .unwrap()
}

fn fill_outlet(hall: &mut Hall, tower: BlockPos, layer: Coord, fluid: u32) -> u32 {
    hall.state
        .industry
        .with_machine(tower.offset([-1, layer, 0]), |m| {
            let mut output = m.tanks_out[0].write().unwrap();
            let capacity = output.capacity();
            assert!(capacity > 0);
            assert_eq!(output.fill(fluid, capacity).unwrap(), capacity);
            capacity
        })
        .unwrap()
}

fn blocked_outlets(hall: &Hall, tower: BlockPos) -> Vec<u8> {
    let window = hall.state.machine_window(tower, 0).unwrap();
    let process = MachineWindow::decode(&window.encode())
        .unwrap()
        .process
        .unwrap();
    let mut indices: Vec<_> = process
        .ports
        .iter()
        .filter(|port| process.fractionation_outlet_blocked(port))
        .map(|port| port.index)
        .collect();
    indices.sort_unstable();
    indices
}

#[test]
fn blocked_outlet_pauses_new_batches_and_taller_tower_recovers_remaining_fractions() {
    let mut hall = Hall::open(None);
    let short = BlockPos::new(3, 2, 4);
    let tall = BlockPos::new(10, 2, 4);
    fractionation_tower_kit::build(&mut hall, short, 3);
    fractionation_tower_kit::build(&mut hall, tall, 5);
    power(&mut hall, short, 3);
    power(&mut hall, tall, 5);
    hall.flush();
    for (tower, tier) in [(short, 3), (tall, 5)] {
        let factory = &mut hall.state.industry.shop.factory;
        assert_eq!(
            factory.set_creative_tier(tower.offset([0, 0, 3]), tier),
            Some(tier)
        );
    }

    let gas = fluid(&hall, "light_gas");
    let crude = fluid(&hall, "crude_oil");
    let residue = fluid(&hall, "residue_k3");
    choose_input(&mut hall, short, "crude_oil", 1_000);
    choose_input(&mut hall, tall, "residue_k3", 350);
    let full = fill_outlet(&mut hall, short, 1, gas);
    let batch_seq = |hall: &Hall| hall.state.industry.read_machine(short, |m| m.next_seq());
    let before = batch_seq(&hall).unwrap();
    load(&mut hall, short, crude, 1_000);
    hall.run(10_000);
    assert_eq!(batch_seq(&hall), Some(before));
    assert_eq!(drain(&mut hall, short, 0), None);
    let full_bottom = fill_outlet(&mut hall, short, 0, residue);
    assert_eq!(blocked_outlets(&hall, short), [0, 3]);
    assert_eq!(drain(&mut hall, short, 1), Some((gas, full)));
    assert_eq!(blocked_outlets(&hall, short), [3]);
    assert_eq!(drain(&mut hall, short, 0), Some((residue, full_bottom)));
    assert!(blocked_outlets(&hall, short).is_empty());

    hall.run(10_000);
    assert_eq!(drain(&mut hall, short, 1), Some((gas, 100)));
    let naphtha = fluid(&hall, "naphtha");
    let light_oil = fluid(&hall, "light_oil");
    assert_eq!(drain(&mut hall, short, 2), Some((naphtha, 300)));
    assert_eq!(drain(&mut hall, short, 3), Some((light_oil, 250)));
    let bottom = drain(&mut hall, short, 0).unwrap();
    assert_eq!(bottom, (residue, 350));

    load(&mut hall, tall, bottom.0, bottom.1);
    hall.run(10_000);
    for layer in 1..=3 {
        assert_eq!(drain(&mut hall, tall, layer), None);
    }
    let heavy_oil = fluid(&hall, "heavy_oil");
    let bitumen = fluid(&hall, "bitumen");
    assert_eq!(drain(&mut hall, tall, 4), Some((heavy_oil, 250)));
    assert_eq!(drain(&mut hall, tall, 5), Some((bitumen, 100)));
}
