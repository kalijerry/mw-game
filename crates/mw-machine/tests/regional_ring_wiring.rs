//! `mw-machine` 区域环网与岛屿接线集成测试：验证多源环网跨区供电与端口同步、
//! 岛屿隔离与限流不外溢、断开/过载/非法拓扑拒收、步长无关性与 64 位远坐标确定性。
mod common;
use common::{port, source, stamp, EventAllocator, ReversePages, ORE, PLATE};
use mw_machine::*;
use mw_power::*;
use mw_world::{coord, BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};
use std::sync::Arc;

const RING_N: usize = 1057;
const RING_NODES: usize = 8;
const RING_POWER: u64 = RING_N as u64 * 20;
const PERIOD: u64 = 11;
const ISL_N: usize = 1025;
const ISL_LAST: usize = ISL_N - 1;
const FAR_CHUNK_X: i64 = 300_000_000;

fn no_orders() -> Arc<OrderSelector> {
    Arc::new(|_, _| None)
}
fn tick_fast(f: &mut Factory, o: &Arc<OrderSelector>, t: u64) {
    f.tick_indexed(t, &ReversePages, o, |_| {}).unwrap();
}
fn cable(a: usize, b: usize, tier: u8, capacity: u64) -> Link {
    let kind = LinkKind::Cable { rated_tier: tier };
    Link {
        a,
        b,
        kind,
        capacity,
    }
}
fn add_m(plant: &mut Plant, p: Port, tier: u8, dur: u64) {
    let mut m = Machine::new(tier, 1, p, Inventory::new(30_000), Inventory::new(30_000));
    m.input.insert(ORE, 30_000);
    let mut r = stamp();
    r.modes[0].duration_ms = dur;
    m.set_order(r, 300, 0).unwrap();
    plant.add_machine(m);
}
fn ring(s: Box<dyn Allocator>) -> Factory {
    let links = (0..RING_NODES)
        .map(|a| cable(a, (a + 1) % RING_NODES, 7, 2 * RING_POWER))
        .collect();
    let sources = [0, 2, 5]
        .map(|n| Source {
            port: Port {
                tier: 7,
                width: 2,
                ..port(n, 0)
            },
            priority: u8::from(n != 2),
            ..source(RING_POWER)
        })
        .to_vec();
    let mut g = Grid::new(GridSpec {
        nodes: RING_NODES,
        links,
        sources,
        stores: vec![],
    });
    g.set_free_output(0, 7_003);
    g.set_free_output(1, 8_007);
    g.set_free_output(2, RING_POWER - 15_010);
    let mut plant = Plant::new(g, s);
    for id in 0..RING_N {
        let p = Port {
            tier: 7,
            width: 2,
            ..port(id * RING_NODES / RING_N, id as u32 + 1)
        };
        add_m(&mut plant, p, 7, PERIOD);
    }
    Factory::new(plant)
}
fn islands(s: Box<dyn Allocator>) -> Factory {
    let sources = (0..ISL_N)
        .map(|n| Source {
            port: Port {
                tier: 1,
                width: 1 + u8::from(n == ISL_LAST - 1),
                ..port(n, 0)
            },
            kind: if n == 1 {
                SourceKind::Free
            } else {
                SourceKind::Fuel
            },
            ..source(60)
        })
        .collect();
    let mut g = Grid::new(GridSpec {
        nodes: ISL_N,
        sources,
        ..Default::default()
    });
    g.set_free_output(1, 60);
    g.add_fuel(0, 220);
    (2..ISL_N).for_each(|n| g.add_fuel(n, 60_000));
    let mut plant = Plant::new(g, s);
    for id in 0..ISL_N {
        let n = id.min(ISL_LAST - 1);
        add_m(
            &mut plant,
            Port {
                tier: 1,
                width: 1,
                ..port(n, 1)
            },
            1,
            [11, 17, 23][id % 3],
        );
    }
    Factory::new(plant)
}

#[test]
fn ring_cross_region_sync_and_live_rewire_keeps_grants() {
    let mut a = ring(Box::new(EventAllocator));
    let mut b = ring(Box::new(FlowAllocator));
    let o = no_orders();
    let mut cur = ProductionCursor::deferred();
    let mut mir = ProductionMirror::default();
    let mut step = |a: &mut Factory, b: &mut Factory, t| {
        a.tick_with_orders(t, &*o).unwrap();
        tick_fast(b, &o, t);
        assert_eq!(b.plant.flows(), a.plant.flows(), "flows at {t}");
        assert!(mir.apply(cur.read(&b.plant, ORE, PLATE, &ReversePages)));
        let snap = a.plant.production_snapshot(ORE, PLATE);
        assert_eq!(b.plant.production_snapshot(ORE, PLATE), snap);
        assert_eq!(mir.row(0).as_ref(), Some(&snap[0]));
    };
    step(&mut a, &mut b, 0);
    let init = b.plant.district_stats().unwrap();
    assert_eq!((init.regions, init.touched, init.rewired), (3, 3, false));
    let mut now = 0;
    for slot in [4, 1, 7] {
        let la = a.plant.remove_cable(slot).unwrap();
        let lb = b.plant.remove_cable(slot).unwrap();
        step(&mut a, &mut b, now);
        assert!(b.plant.district_stats().unwrap().rewired);
        now += PERIOD;
        step(&mut a, &mut b, now);
        a.plant.insert_cable(slot, la).unwrap();
        b.plant.insert_cable(slot, lb).unwrap();
        step(&mut a, &mut b, now);
        let st = b.plant.district_stats().unwrap();
        assert!(st.rewired && st.regions == 3 && st.touched == 0);
    }
}

#[test]
fn island_isolation_and_port_limit_do_not_leak_across_regions() {
    let mut a = islands(Box::new(EventAllocator));
    let mut b = islands(Box::new(FlowAllocator));
    let o = no_orders();
    for t in [0, 5, 11, 22, 34] {
        a.tick_with_orders(t, &*o).unwrap();
        tick_fast(&mut b, &o, t);
        assert_eq!(b.plant.flows(), a.plant.flows(), "flows at {t}");
        assert_eq!(b.plant.flows().loads[ISL_LAST].wait, Wait::PortLimit);
    }
    let p = &b.plant;
    assert_eq!(p.grid().fuel(0), 0);
    assert!(p.machine_state(0).batches.is_empty());
    assert_eq!(p.machine(0).output.count(PLATE), 100);
    assert_eq!(p.machine_state(1).energy_used, 680);
    assert_eq!(p.grid().fuel(2), 59_320);
    assert_eq!(p.grid().fuel(ISL_LAST - 1), 59_320);
}

#[test]
fn disconnect_overload_and_invalid_topology_edits_are_rejected() {
    let mut b = ring(Box::new(FlowAllocator));
    let o = no_orders();
    tick_fast(&mut b, &o, 0);
    let before = b.plant.district_stats().unwrap();
    let c = cable(0, 1, 7, 100);
    let diode = Link {
        kind: LinkKind::Diode,
        ..c
    };
    assert!(b.plant.remove_cable(999).is_err() && b.plant.insert_cable(999, c).is_err());
    assert!(b
        .plant
        .insert_cable(0, cable(0, RING_NODES, 7, 100))
        .is_err());
    assert!(b.plant.insert_cable(0, diode).is_err());
    assert_eq!(b.plant.district_stats().unwrap(), before);
    let dg = GridSpec {
        nodes: 2,
        links: vec![diode],
        sources: vec![source(50)],
        stores: vec![],
    };
    assert_eq!(
        Plant::new(Grid::new(dg), Box::new(FlowAllocator)).remove_cable(0),
        Err("expected a cable")
    );
    let mut g = Grid::new(GridSpec {
        nodes: 2,
        links: vec![cable(0, 1, 3, 20)],
        sources: vec![source(40)],
        stores: vec![],
    });
    g.set_free_output(0, 40);
    let mut ov = Plant::new(g, Box::new(FlowAllocator));
    add_m(
        &mut ov,
        Port {
            tier: 3,
            width: 1,
            ..port(1, 1)
        },
        3,
        PERIOD,
    );
    ov.advance_to(7).unwrap();
    assert_eq!(ov.flows().link_used, [20]);
    let mut lnk = ov.remove_cable(0).unwrap();
    lnk.capacity = 19;
    ov.insert_cable(0, lnk).unwrap();
    ov.advance_to(27).unwrap();
    assert_eq!(ov.flows().link_used, [0]);
    assert_eq!(ov.machine_state(0).energy_used, 140);
}

#[test]
fn step_size_independence_and_far_64_bit_coords() {
    let o = no_orders();
    let mut c = ring(Box::new(FlowAllocator));
    let mut f = ring(Box::new(FlowAllocator));
    for t in [0, 110, 220, 330] {
        tick_fast(&mut c, &o, t);
    }
    for t in (0..=330).step_by(PERIOD as usize) {
        tick_fast(&mut f, &o, t);
    }
    let snap = |p: &Factory| p.plant.production_snapshot(ORE, PLATE).into_owned();
    assert_eq!(c.plant.flows(), f.plant.flows());
    assert_eq!(snap(&c), snap(&f));
    let world_ring = |cx: i64, cz: i64| {
        let mut reg = Registry::new();
        let wire = reg.register(BlockDef::solid("base:wire", 1)).unwrap();
        let gen = reg.register(BlockDef::solid("base:gen", 2)).unwrap();
        let press = reg.register(BlockDef::solid("base:press", 3)).unwrap();
        let g = Grid::new(GridSpec::default());
        let mut fac = Factory::new(Plant::new(g, Box::new(FlowAllocator)));
        let ck = CableKind {
            rated_tier: 1,
            capacity: 120,
        };
        fac.cables.register(wire, ck);
        let gk = GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 60,
            priority: 1,
            fuel: None,
            free: Some(FreeModel::Sun),
        };
        fac.power.register_generator(gen, gk);
        let mk = MachineKind {
            tier: 1,
            slots: 1,
            width: 1,
            input_cap: 100,
            output_cap: 100,
            tanks_in: vec![],
            tanks_out: vec![],
        };
        fac.machines.register(press, mk);
        let mut w = World::new();
        w.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        w.drain_events();
        let o = BlockPos::new(cx * 16 + 4, coord(4), cz * 16 + 4);
        let at = |dx: i64, dz: i64| BlockPos::new(o.x + dx, o.y, o.z + dz);
        for (dx, dz) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            w.set_block(at(dx, dz), wire);
        }
        w.set_block(at(-1, 0), gen);
        w.set_block(at(2, 1), press);
        let ev = w.drain_events();
        fac.on_events(&w, &ev);
        let id = fac.machines.machine_at(at(2, 1)).unwrap();
        fac.plant.machine_mut(id).input.insert(ORE, 500);
        fac.plant.machine_mut(id).set_order(stamp(), 4, 0).unwrap();
        fac.tick_to(20_000).unwrap();
        (fac, o)
    };
    let (near, no) = world_ring(0, 0);
    let (far, fo) = world_ring(FAR_CHUNK_X, -FAR_CHUNK_X);
    assert!(fo.x > i64::from(i32::MAX) && fo.z < -i64::from(i32::MAX) && no.y == fo.y);
    assert_eq!(near.plant.flows(), far.plant.flows());
    assert_eq!(near.plant.grid().spec().links.len(), 4);
    assert_eq!(snap(&near), snap(&far));
}
