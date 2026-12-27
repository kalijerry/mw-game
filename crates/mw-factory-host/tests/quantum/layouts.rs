//! 摆法和条件：旁边的大电机、屏蔽板、普通线和复用线、冷水、电网档位。

use super::*;
use mw_factory_host::Motion;

/// 芯片座那一层，塔脚旁边一圈。
fn beside(n: usize, level: i32) -> BlockPos {
    const RING: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    let [x, z] = RING[n];
    CABINET.offset([x, -5 - level, z])
}

/// 装法不同的一座塔，算完三道配比题要几秒。
fn seconds(build: impl FnOnce(&mut Lab)) -> u64 {
    let mut lab = Lab::general();
    build(&mut lab);
    lab.flush();
    lab.stock("problem_tape", 3);
    lab.until(3, 20_000)
}

#[test]
fn motors_nearby_slow_it_down_and_shields_win_it_back() {
    let motor = |lab: &mut Lab| lab.put(CABINET.offset([5, -5, 0]), "turbine_unit_t2");
    let quiet = seconds(|_| {});
    let noisy = seconds(motor);
    let shielded = seconds(|lab| {
        motor(lab);
        (0..2).for_each(|n| lab.put(beside(n, 0), "mu_panel"));
    });
    let far = seconds(|lab| lab.put(CABINET.offset([12, -5, 0]), "turbine_unit_t2"));
    assert!(noisy > quiet, "吵 {noisy}，静 {quiet}");
    assert_eq!((shielded, far), (quiet, quiet));
}

#[test]
fn plain_harnesses_bring_more_heat_than_muxed_ones() {
    let mut lab = Lab::tower("quantum_cabinet", 4);
    lab.stock("qubit_pair", 4);
    lab.stock("helium3_charge", 4);
    lab.stock("control_harness", 8);
    lab.run(5_000, 1_000);
    let plain = lab.read().rig.state().unwrap();
    let mut lab = Lab::general();
    lab.run(5_000, 1_000);
    let muxed = lab.read().rig.state().unwrap();
    assert_eq!(plain.physical, muxed.physical);
    assert_eq!((plain.heat, muxed.heat), (280, 180));
}

#[test]
fn it_waits_for_cold_water_parts_and_a_strong_grid() {
    let mut lab = Lab::general();
    lab.stock("problem_tape", 1);
    lab.power(5, 5_000);
    lab.run(5_000, 1_000);
    assert_eq!(lab.read().wait, Some(Block::Power));
    lab.power(6, 5_000);
    let pipe = BlockPos::new(10, 12, 5);
    lab.put(pipe, "plant_wall");
    lab.flush();
    lab.run(5_000, 1_000);
    assert_eq!(lab.read().wait, Some(Block::Cooling));
    lab.put(pipe, "cold_pipe_lagged");
    let stage = CABINET.offset([0, -2, 0]);
    lab.put(stage, "plant_wall");
    lab.flush();
    lab.run(5_000, 1_000);
    assert_eq!(lab.read().wait, Some(Block::Stages));
    lab.put(stage, "dilution_stage");
    lab.flush();
    lab.until(1, 1_000);
}

#[test]
fn a_full_tray_stops_the_next_problem() {
    let mut lab = Lab::general();
    let card = lab.item("ratio_card");
    let room = lab.machine(CABINET, |m| m.output.insert(card, 1_000));
    lab.stock("problem_tape", 3);
    lab.until(1, 1_000);
    lab.run(300_000, 1_000);
    assert!(lab.read().full);
    assert_eq!(lab.read().runner.made, 1);
    lab.machine(CABINET, |m| m.output.extract(card, room));
    lab.until(3, 1_000);
}

#[test]
fn the_cabinet_lamp_follows_the_problem_it_is_working_on() {
    let mut lab = Lab::general();
    assert_eq!(lab.state.motion(CABINET), Motion::Idle);
    lab.stock("problem_tape", 1);
    while lab.read().runner.running.is_none() {
        lab.run(1_000, 1_000);
    }
    assert_eq!(lab.state.motion(CABINET), Motion::Run);
}
