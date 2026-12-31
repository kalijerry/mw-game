//! 平行扩容、副产闭环与堵塞回压的跨模块组合契约测试。

mod common;

use common::*;
use mw_logistics::client::FluidLink;
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_machine::*;
use mw_power::*;
use std::sync::{Arc, RwLock};

const WATER: FluidId = 1;
const HYDROGEN: FluidId = 2;
const OXYGEN: FluidId = 3;
const BATCH_MS: u64 = 4_000;
const BATCH_POWER: Power = 20;
const LOOP_FLUID: u32 = 3_000;

fn solid_byproduct() -> Recipe {
    Recipe {
        id: 20,
        min_tier: 0,
        inputs: vec![(ORE, 100)],
        outputs: vec![(DUST, 180), (STONE, 20)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: BATCH_MS,
            power: BATCH_POWER,
        }],
    }
}

fn fluid_rx(id: u32, ins: &[(FluidId, u32)], outs: &[(FluidId, u32)], ms: u64) -> Recipe {
    Recipe {
        id,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: FluidIo {
            inputs: ins.to_vec(),
            outputs: outs.to_vec(),
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: ms,
            power: BATCH_POWER,
        }],
    }
}

fn flow_plant(avail: Power) -> Plant {
    let spec = GridSpec {
        nodes: 1,
        sources: vec![source(avail)],
        ..Default::default()
    };
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, avail);
    Plant::new(grid, Box::new(FlowAllocator))
}

fn solid_plant(slots: usize, stone_cap: u32, ore: u32, batches: u64) -> Plant {
    let mut p = plant(BATCH_POWER * slots as Power);
    let mut m = machine(3, slots, 0, 10_000);
    m.output.set_capacity(STONE, stone_cap);
    m.input.insert(ORE, ore);
    m.set_order(solid_byproduct(), batches, 0).unwrap();
    p.add_machine(m);
    p
}

fn out_amt(f: &Factory, id: usize, idx: usize) -> u32 {
    f.machine_tank(id, true, idx)
        .unwrap()
        .read()
        .unwrap()
        .amount()
}

#[test]
fn parallel_slots_scale_energy_inputs_and_byproduct() {
    let total = 8u64;
    for slots in [1usize, 2, 4] {
        let mut p = solid_plant(slots, 10_000, 1_000, total);
        p.advance_to(0).unwrap();
        let (m, n) = (p.machine(0), slots as u32);
        assert_eq!(m.batches().len(), slots);
        assert_eq!(m.input.count(ORE), 1_000 - n * 100);
        assert_eq!(
            (m.output.reserved(DUST), m.output.reserved(STONE)),
            (n * 180, n * 20)
        );
        drop(m);

        p.advance_to(BATCH_MS).unwrap();
        let m = p.machine(0);
        assert_eq!(
            (m.output.count(DUST), m.output.count(STONE)),
            (n * 180, n * 20)
        );
        assert_eq!(m.energy_used(), slots as u64 * BATCH_POWER * BATCH_MS);
        drop(m);

        p.advance_to(BATCH_MS * (total / slots as u64)).unwrap();
        let m = p.machine(0);
        assert_eq!((m.input.count(ORE), m.output.count(DUST)), (200, 1_440));
        assert_eq!((m.output.count(STONE), m.batches().len()), (160, 0));
        assert_eq!((m.output.reserved(DUST), m.output.reserved(STONE)), (0, 0));
        assert_eq!(m.energy_used(), total * BATCH_POWER * BATCH_MS);
    }
}

#[test]
fn byproduct_backpressure_clogs_parallel_slots_then_recovers() {
    let mut p = solid_plant(4, 40, 500, 5);
    p.advance_to(0).unwrap();
    let m = p.machine(0);
    assert_eq!((m.batches().len(), m.input.count(ORE)), (2, 300));
    assert_eq!(
        (m.output.reserved(STONE), m.status()),
        (40, Status::Running)
    );
    drop(m);

    p.advance_to(BATCH_MS).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (360, 40));
    assert_eq!(m.status(), Status::Idle(Block::OutputFull(STONE)));
    let clog_e = 2 * BATCH_POWER * BATCH_MS;
    assert_eq!(m.energy_used(), clog_e);
    drop(m);

    p.advance_to(BATCH_MS + 5_000).unwrap();
    let m = p.machine(0);
    assert_eq!((m.energy_used(), m.input.count(ORE)), (clog_e, 300));
    drop(m);

    let mut taken = p.machine_mut(0).extract(STONE, 20);
    assert_eq!(taken, 20);
    p.advance_to(BATCH_MS * 2 + 5_000).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (540, 40));
    assert_eq!(m.status(), Status::Idle(Block::OutputFull(STONE)));
    drop(m);

    taken += p.machine_mut(0).extract(STONE, 40);
    p.advance_to(BATCH_MS * 3 + 5_000).unwrap();
    let m = p.machine(0);
    assert_eq!((m.input.count(ORE), m.output.count(DUST)), (0, 900));
    assert_eq!(m.output.count(STONE) + taken, 100);
    assert_eq!((m.output.reserved(DUST), m.output.reserved(STONE)), (0, 0));
    assert_eq!(m.energy_used(), 5 * BATCH_POWER * BATCH_MS);
}

#[test]
fn bulk_parallel_recipe_scales_byproduct_and_clamps_to_room() {
    let mut p = solid_plant(1, 120, 600, 6);
    p.machine_mut(0).set_bulk(4);
    p.advance_to(BATCH_MS).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (720, 80));
    assert_eq!((m.input.count(ORE), m.output.reserved(STONE)), (0, 40));
    assert_eq!(m.energy_used(), BATCH_POWER * BATCH_MS);
    drop(m);

    p.advance_to(BATCH_MS * 2).unwrap();
    let m = p.machine(0);
    assert_eq!((m.output.count(DUST), m.output.count(STONE)), (1_080, 120));
    assert_eq!((m.input.count(ORE), m.output.reserved(STONE)), (0, 0));
    assert_eq!(m.energy_used(), 2 * BATCH_POWER * BATCH_MS);
}

fn build_fluid_loop(held: bool) -> (Factory, usize, usize, Arc<RwLock<LinkSet>>) {
    let mut f = Factory::new(flow_plant(200));
    let mut reactor = machine(3, 2, 0, 100).with_tanks(&[4_000], &[6_000, 400]);
    reactor.tanks_in[0]
        .write()
        .unwrap()
        .fill(WATER, LOOP_FLUID)
        .unwrap();
    let r_rx = fluid_rx(
        30,
        &[(WATER, 500)],
        &[(HYDROGEN, 300), (OXYGEN, 200)],
        2_000,
    );
    reactor.set_order(r_rx, 20, 0).unwrap();
    let mut recycler = machine(3, 1, 1, 100).with_tanks(&[400], &[2_000]);
    let c_rx = fluid_rx(31, &[(OXYGEN, 200)], &[(WATER, 200)], 1_000);
    recycler.set_order(c_rx, 20, 0).unwrap();
    recycler.set_held(held);
    let (r_id, c_id) = (f.plant.add_machine(reactor), f.plant.add_machine(recycler));
    let link = |src, dst| FluidLink {
        line: FluidLine::new(vec![FluidSegment::tier(1)]),
        src,
        dst,
    };
    let r_out = f.machine_tank(r_id, true, 1).unwrap();
    let c_in = f.machine_tank(c_id, false, 0).unwrap();
    let c_out = f.machine_tank(c_id, true, 0).unwrap();
    let r_in = f.machine_tank(r_id, false, 0).unwrap();
    let set = LinkSet::new(vec![], vec![link(r_out, c_in), link(c_out, r_in)]);
    let links = Arc::new(RwLock::new(set));
    f.plant.add_client(Box::new(SharedLinks(links.clone())));
    (f, r_id, c_id, links)
}

fn loop_total(f: &Factory, r: usize, c: usize, links: &Arc<RwLock<LinkSet>>) -> u32 {
    let sum = |id: usize| {
        f.plant
            .machine(id)
            .fluids()
            .iter()
            .map(|&(_, k)| k)
            .sum::<u32>()
    };
    let pipes: u32 = links
        .read()
        .unwrap()
        .fluids
        .iter()
        .map(|l| l.line.in_transit())
        .sum();
    sum(r) + sum(c) + pipes
}

#[test]
fn fluid_byproduct_loop_backpressure_and_mass_conservation() {
    let (mut f, r_id, c_id, links) = build_fluid_loop(true);
    f.tick_to(20_000).unwrap();
    assert_eq!(loop_total(&f, r_id, c_id, &links), LOOP_FLUID);
    let (h_paused, e_paused) = (out_amt(&f, r_id, 0), f.plant.machine(r_id).energy_used());
    assert!(h_paused >= 600);

    f.plant.machine_mut(c_id).set_held(false);
    f.tick_to(40_000).unwrap();
    assert_eq!(loop_total(&f, r_id, c_id, &links), LOOP_FLUID);
    let h_after = out_amt(&f, r_id, 0);
    assert!(
        h_after > h_paused,
        "恢复后主产未增长: {h_paused} -> {h_after}"
    );
    assert!(f.plant.machine(r_id).energy_used() > e_paused);
}

#[test]
fn step_frequency_independence_and_parallel_advance_parity() {
    let build_plant = || {
        let mut p = flow_plant(BATCH_POWER * 4);
        for i in 0..4usize {
            let mut m = machine(3, 1, i as u32, 10_000);
            m.output.set_capacity(STONE, 20 * (i as u32 + 1));
            m.input.insert(ORE, 1_000);
            m.set_order(solid_byproduct(), 10, 0).unwrap();
            p.add_machine(m);
        }
        p
    };
    let run_solid = |steps: &[u64]| {
        let mut p = build_plant();
        for &t in steps {
            p.advance_to(t).unwrap();
        }
        (0..4).map(|i| p.machine(i).capture()).collect::<Vec<_>>()
    };
    let whole = run_solid(&[24_000]);
    let fine: Vec<u64> = (1..=96).map(|i| i * 250).collect();
    assert_eq!(whole, run_solid(&fine));
    assert_eq!(
        whole,
        run_solid(&[1, 37, 997, 4_000, 4_001, 11_333, 24_000])
    );

    let mut par = build_plant();
    par.advance_parallel(24_000, &ReversePages, 2).unwrap();
    for (i, state) in whole.iter().enumerate() {
        assert_eq!(&par.machine(i).capture(), state, "machine {i}");
    }
}
