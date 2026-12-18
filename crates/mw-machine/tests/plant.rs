//! Acceptance cases from decision 0004, by integer arithmetic. Energy is milliunits.

use mw_machine::*;
use mw_power::*;

const ORE: ItemId = 1;
const PLATE: ItemId = 2;
const DUST: ItemId = 3;
const STONE: ItemId = 4;
const UNIT: Energy = 1000;

fn port(node: usize, seq: u32) -> Port {
    Port {
        node,
        tier: 0,
        width: 4,
        seq,
    }
}

fn source(avail: Power) -> Source {
    let port = Port {
        node: 0,
        tier: 3,
        width: 4,
        seq: 0,
    };
    Source {
        port,
        kind: SourceKind::Free,
        priority: 1,
        max_output: avail,
    }
}

fn plant(avail: Power) -> Plant {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    spec.sources.push(source(avail));
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, avail);
    Plant::new(grid, Box::new(GreedyAllocator))
}

fn machine(tier: u8, slots: usize, seq: u32, out_cap: u32) -> Machine {
    Machine::new(
        tier,
        slots,
        port(0, 1 + seq),
        Inventory::new(100_000),
        Inventory::new(out_cap),
    )
}

fn stamp() -> Recipe {
    Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ORE, 100)],
        outputs: vec![(PLATE, 100)],
        modes: vec![
            Mode {
                duration_ms: 10_000,
                power: 20,
            },
            Mode {
                duration_ms: 6_000,
                power: 40,
            },
        ],
    }
}

fn run_order(avail: Power, slots: usize, mode: usize) -> (Plant, Vec<u64>) {
    let mut p = plant(avail);
    let mut m = machine(3, slots, 0, 1_000_000);
    m.input.insert(ORE, 100_000);
    m.set_order(stamp(), 10, mode).unwrap();
    p.add_machine(m);
    let mut done_at = vec![];
    for t in (1..=200).map(|s| s * 1000) {
        p.advance_to(t).unwrap();
        if p.machine(0).output.count(PLATE) >= 100 && done_at.is_empty() {
            done_at.push(t);
        }
        if p.machine(0).output.count(PLATE) == 1000 {
            done_at.push(t);
            break;
        }
    }
    (p, done_at)
}

#[test]
fn first_batch_versus_whole_order() {
    // (power, slots, mode, first, whole, energy in units)
    let rows = [
        (32, 1, 0, 10, 100, 2000),
        (80, 2, 0, 10, 50, 2000),
        (80, 4, 0, 10, 30, 2000),
        (80, 4, 1, 6, 30, 2400),
        (160, 4, 1, 6, 18, 2400),
        (32, 4, 0, 10, 100, 2000),
    ];
    for (power, slots, mode, first, whole, energy) in rows {
        let (p, done) = run_order(power, slots, mode);
        // Observed on whole seconds: 6 s and 18 s are whole seconds too.
        assert_eq!(
            done,
            [first * 1000, whole * 1000],
            "row {power}/{slots}/{mode}"
        );
        assert_eq!(p.machine(0).energy_used(), energy * UNIT);
    }
}

#[test]
fn power_too_low_for_overclock_never_starts() {
    let (p, done) = run_order(32, 4, 1);
    assert!(done.is_empty());
    assert_eq!(p.machine(0).input.count(ORE), 100_000);
}

#[test]
fn tier_gates_machine_and_supply() {
    let mut p = plant(100); // supply tier 3
    let mut low = machine(1, 1, 0, 1000);
    let mut r = stamp();
    r.min_tier = 2;
    low.input.insert(ORE, 100);
    low.set_order(r, 1, 0).unwrap();
    let i = p.add_machine(low);
    p.advance_to(0).unwrap();
    assert_eq!(p.machine(i).status(), Status::Idle(Block::TierTooLow));
    // A tier-2 machine on a tier-3 supply is overvolted: only that face is isolated.
    let mut m = machine(2, 1, 1, 1000);
    m.input.insert(ORE, 100);
    m.set_order(stamp(), 1, 0).unwrap();
    let j = p.add_machine(m);
    p.advance_to(1).unwrap();
    assert_eq!(
        p.machine(j).status(),
        Status::Paused(Wait::Status(TermStatus::Overvoltage))
    );
    assert_eq!(p.machine(j).input.count(ORE), 100);
}

#[test]
fn chunking_does_not_change_energy_or_progress() {
    let make = || {
        let mut p = plant(100);
        let mut m = machine(3, 1, 0, 1000);
        m.input.insert(ORE, 100);
        m.set_order(stamp(), 1, 0).unwrap();
        p.add_machine(m);
        p
    };
    let (mut a, mut b) = (make(), make());
    a.advance_to(100).unwrap();
    for t in [20, 40, 60, 80, 100] {
        b.advance_to(t).unwrap();
    }
    assert_eq!(a.machine(0), b.machine(0));
    assert_eq!(a.machine(0).energy_used(), 2 * UNIT);
}

#[test]
fn power_dip_pauses_later_batch_and_keeps_progress() {
    let mut p = plant(40);
    let mut m = machine(3, 2, 0, 1000);
    m.input.insert(ORE, 200);
    m.set_order(stamp(), 2, 0).unwrap();
    p.add_machine(m);
    p.advance_to(4_000).unwrap();
    p.grid_mut().set_free_output(0, 20);
    p.advance_to(8_000).unwrap();
    let views = p.machine(0).batches();
    assert_eq!((views[0].progress_ms, views[1].progress_ms), (8_000, 4_000));
    p.grid_mut().set_free_output(0, 40);
    p.advance_to(10_000).unwrap();
    assert_eq!(p.machine(0).output.count(PLATE), 100);
    p.advance_to(14_000).unwrap();
    assert_eq!(p.machine(0).output.count(PLATE), 200);
    assert_eq!(p.machine(0).energy_used(), 400 * UNIT);
}

#[test]
fn shared_cable_runs_orders_one_after_another() {
    let mut spec = GridSpec {
        nodes: 2,
        ..Default::default()
    };
    spec.sources.push(source(100));
    let link = Link {
        a: 0,
        b: 1,
        kind: LinkKind::Cable { rated_tier: 3 },
        capacity: 32,
    };
    spec.links.push(link);
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 100);
    let mut p = Plant::new(grid, Box::new(GreedyAllocator));
    for seq in 0..2 {
        let mut m = Machine::new(
            3,
            1,
            port(1, 1 + seq),
            Inventory::new(1000),
            Inventory::new(1000),
        );
        m.input.insert(ORE, 100);
        m.set_order(stamp(), 1, 0).unwrap();
        p.add_machine(m);
    }
    p.advance_to(10_000).unwrap();
    assert_eq!(p.machine(0).output.count(PLATE), 100);
    assert_eq!(p.machine(1).status(), Status::Running);
    p.advance_to(20_000).unwrap();
    assert_eq!(p.machine(1).output.count(PLATE), 100);
    let total = p.machine(0).energy_used() + p.machine(1).energy_used();
    assert_eq!(total, 400 * UNIT);
}

fn crusher(stone_cap: u32) -> Plant {
    let mut p = plant(100);
    let mut m = machine(3, 3, 0, 100_000);
    m.output.set_capacity(STONE, stone_cap);
    m.input.insert(ORE, 300);
    let recipe = Recipe {
        id: 2,
        min_tier: 0,
        inputs: vec![(ORE, 100)],
        outputs: vec![(DUST, 180), (STONE, 20)],
        modes: vec![Mode {
            duration_ms: 10_000,
            power: 20,
        }],
    };
    m.set_order(recipe, 3, 0).unwrap();
    p.add_machine(m);
    p
}

#[test]
fn byproduct_space_blocks_third_batch_until_taken() {
    let mut p = crusher(40);
    p.advance_to(0).unwrap();
    let m = p.machine(0);
    assert_eq!((m.batches().len(), m.input.count(ORE)), (2, 100));
    assert_eq!((m.output.reserved(STONE), m.output.count(STONE)), (40, 0));
    assert_eq!(m.status(), Status::Running);
    p.advance_to(10_000).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (360, 40));
    assert_eq!((m.input.count(ORE), m.batches().len()), (100, 0));
    assert_eq!(m.status(), Status::Idle(Block::OutputFull(STONE)));
    assert_eq!(m.energy_used(), 400 * UNIT);
    p.advance_to(15_000).unwrap();
    assert_eq!(p.machine_mut(0).extract(STONE, 20), 20);
    p.advance_to(15_000).unwrap();
    let m = p.machine(0);
    assert_eq!(
        (
            m.input.count(ORE),
            m.output.count(STONE),
            m.output.reserved(STONE)
        ),
        (0, 20, 20)
    );
    p.advance_to(25_000).unwrap();
    let m = p.machine(0);
    assert_eq!(
        (
            m.output.count(DUST),
            m.output.count(STONE),
            m.output.reserved(STONE)
        ),
        (540, 40, 0)
    );
}

#[test]
fn roomy_output_runs_all_three_and_cancel_keeps_started_batches() {
    let mut p = crusher(60);
    p.advance_to(10_000).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (540, 60));
    let mut p = crusher(40);
    p.advance_to(5_000).unwrap();
    p.machine_mut(0).cancel_order();
    p.machine_mut(0).cancel_order();
    p.advance_to(10_000).unwrap();
    let m = p.machine(0);
    assert_eq!(
        (
            m.output.count(DUST),
            m.input.count(ORE),
            m.remaining_batches()
        ),
        (360, 100, 0)
    );
}
