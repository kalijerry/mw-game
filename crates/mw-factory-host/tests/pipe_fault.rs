//! 流体管接不成线时要说得出原因：一根管只连两端两台，第三台贴上来整段停。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{PIPE_BRANCH_IDLE, PIPE_CROWDED_IDLE, PIPE_OPEN_IDLE};
use mw_machine::Machine;
use mw_mod_logistics::site::Conduits;
use mw_world::BlockPos;

const PIPE: BlockPos = BlockPos::new(20, 3, 20);
const PORT: BlockPos = BlockPos::new(21, 3, 20);
const FIRST: BlockPos = BlockPos::new(19, 3, 20);
const THIRD: BlockPos = BlockPos::new(20, 3, 21);

/// 一格管子，左边蒸馏器、右边进液口。
fn line(hall: &mut Hall) -> Conduits {
    hall.put(FIRST, "solar_still_t0");
    hall.put(PIPE, "fluid_pipe_t4");
    hall.put(PORT, "port_fluid_in_t4");
    Conduits::new(&hall.reg)
}

fn run(hall: &mut Hall, conduits: &mut Conduits, ms: u64) {
    let mut events = hall.world.drain_events();
    mw_world::body::mend(&mut hall.world, &hall.reg, &events);
    events.extend(hall.world.drain_events());
    for _ in 0..ms / 50 {
        let industry = &mut hall.state.industry;
        industry.apply_with_pipes(&hall.world, conduits, &mut hall.chests, &events);
        events.clear();
        hall.state.advance(50).unwrap();
    }
}

/// 窗口给的原因码；那一格没话可说为 `None`。
fn reason(hall: &Hall, at: BlockPos) -> Option<u8> {
    let at = hall.at(at);
    let window = hall.state.pipe_fault_window(&hall.world, at, 0);
    window.map(|w| w.reason)
}

fn received(hall: &Hall) -> u32 {
    let at = hall.at(PORT);
    let read = |m: &Machine| m.tanks_in[0].read().unwrap().amount();
    hall.state.industry.read_machine(at, read).unwrap()
}

#[test]
fn a_third_machine_on_the_end_stops_the_pipe_and_says_so() {
    let mut hall = Hall::open(None);
    let mut conduits = line(&mut hall);
    hall.put(THIRD, "solar_still_t0");
    run(&mut hall, &mut conduits, 40_000);
    assert_eq!(received(&hall), 0);
    assert_eq!(reason(&hall, PIPE), Some(PIPE_CROWDED_IDLE));

    hall.world.set_block(hall.at(THIRD), mw_world::AIR);
    run(&mut hall, &mut conduits, 40_000);
    assert!(received(&hall) > 0);
    assert_eq!(reason(&hall, PIPE), None);
}

#[test]
fn a_machine_beside_the_middle_of_a_run_changes_nothing() {
    let mut hall = Hall::open(None);
    hall.put(FIRST, "solar_still_t0");
    for dx in 0..3 {
        hall.put(PIPE.offset([dx, 0, 0]), "fluid_pipe_t4");
    }
    hall.put(PIPE.offset([3, 0, 0]), "port_fluid_in_t4");
    hall.put(PIPE.offset([1, 0, 1]), "solar_still_t0");
    let mut conduits = Conduits::new(&hall.reg);
    run(&mut hall, &mut conduits, 1_000);
    assert_eq!(reason(&hall, PIPE.offset([1, 0, 0])), None);
}

#[test]
fn a_loose_end_and_a_fork_are_told_apart() {
    let mut hall = Hall::open(None);
    hall.put(FIRST, "solar_still_t0");
    hall.put(PIPE, "fluid_pipe_t4");
    let mut conduits = Conduits::new(&hall.reg);
    run(&mut hall, &mut conduits, 500);
    assert_eq!(reason(&hall, PIPE), Some(PIPE_OPEN_IDLE));
    assert_eq!(reason(&hall, FIRST), None);

    for cell in [[1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        hall.put(PIPE.offset(cell), "fluid_pipe_t4");
    }
    run(&mut hall, &mut conduits, 500);
    assert_eq!(reason(&hall, PIPE), Some(PIPE_BRANCH_IDLE));
}
