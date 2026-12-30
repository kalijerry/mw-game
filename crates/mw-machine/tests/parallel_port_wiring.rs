//! 并行端口同步、混合窗口、副产物回路与远坐标 64 位 `Coord` 接线确定性测试。
mod common;
use common::*;
use mw_logistics::{
    belt::{Line, Segment},
    client::{FluidLink, ItemLink},
    fluid::{FluidLine, FluidSegment},
    links::{LinkSet, SharedLinks},
    store::{Chest, ItemStore, Tank},
    Stack,
};
use mw_machine::*;
use mw_power::*;
use mw_world::{BlockId, BlockPos, Coord, WorldEvent};
use std::sync::{Arc, RwLock};

const FAR: BlockPos = BlockPos::new(1_000_000_000_000 as Coord, 64, -2_500_000_000_000 as Coord);
const LOOP: u32 = 3_000;

fn ore(count: u32) -> Stack {
    Stack { item: ORE, count }
}
fn flow(p: Power) -> Plant {
    let mut g = Grid::new(GridSpec {
        nodes: 1,
        sources: vec![source(p)],
        ..Default::default()
    });
    g.set_free_output(0, p);
    Plant::new(g, Box::new(FlowAllocator))
}

fn byprod() -> Recipe {
    let mut r = stamp();
    r.outputs = vec![(DUST, 180), (STONE, 20)];
    r.modes.truncate(1);
    r.modes[0].duration_ms = 2_000;
    r
}

fn frx(id: u32, i: &[(FluidId, u32)], o: &[(FluidId, u32)], ms: u64, source: bool) -> Recipe {
    let fluids = FluidIo {
        inputs: i.into(),
        outputs: o.into(),
        source,
    };
    let modes = vec![Mode {
        duration_ms: ms,
        power: 20,
    }];
    Recipe {
        id,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids,
        modes,
    }
}

struct Win(Arc<RwLock<(Port, u64)>>);
impl PowerClient for Win {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        let port = self.0.read().unwrap().0;
        vec![LoadReq {
            id: 0,
            port,
            min_tier: 0,
            demand: 25,
        }]
    }
    fn next_event_ms(&self, t: u64) -> Option<u64> {
        Some((t / 500 + 1) * 500)
    }
    fn step(&mut self, _: u64, g: &[Power]) {
        self.0.write().unwrap().1 += g[0];
    }
    fn supports_parallel_window(&self) -> bool {
        true
    }
}

struct GateCap(u32);
impl SourceGate for GateCap {
    fn draw(&mut self, _: BlockPos, _: FluidId, want: u32) -> u32 {
        let k = self.0.min(want);
        self.0 -= k;
        k
    }
}

fn step_par(f: &mut Factory, t: u64, ps: usize) {
    let st = f.tick_to_parallel(t, &ReversePages, ps).unwrap();
    assert_eq!(st.fallback_solves, 0);
}

type Rig = (
    Factory,
    Arc<RwLock<Tank>>,
    Arc<RwLock<LinkSet>>,
    Arc<RwLock<(Port, u64)>>,
    [usize; 3],
);
fn rig() -> Rig {
    let mut f = Factory::new(flow(10_000));
    let mut r = machine(3, 2, 0, 100).with_tanks(&[4_000], &[6_000, 600]);
    r.tanks_in[0].write().unwrap().fill(1, LOOP).unwrap();
    r.set_order(
        frx(30, &[(1, 500)], &[(2, 300), (3, 200)], 2_000, false),
        20,
        0,
    )
    .unwrap();
    let mut c = machine(3, 1, 1, 100).with_tanks(&[600], &[2_000]);
    c.set_order(frx(31, &[(3, 200)], &[(1, 200)], 1_000, false), 20, 0)
        .unwrap();
    let mut w = machine(3, 1, 2, 0).with_tanks(&[], &[10_000]);
    w.set_gate(Arc::new(RwLock::new(GateCap(8_000))), FAR);
    w.set_order(frx(99, &[], &[(1, 400)], 1_000, true), 20, 0)
        .unwrap();
    let ids = [r, c, w].map(|m| f.plant.add_machine(m));
    let tank = Arc::new(RwLock::new(Tank::new(10_000)));
    let fl = |src, dst| FluidLink {
        line: FluidLine::new(vec![FluidSegment::tier(1)]),
        src,
        dst,
    };
    let t_out = |i, k| f.machine_tank(ids[i], true, k).unwrap();
    let t_in = |i, k| f.machine_tank(ids[i], false, k).unwrap();
    let fls = vec![
        fl(t_out(0, 1), t_in(1, 0)),
        fl(t_out(1, 0), t_in(0, 0)),
        fl(t_out(2, 0), tank.clone()),
    ];
    let ls = Arc::new(RwLock::new(LinkSet::new(vec![], fls)));
    f.plant.add_client(Box::new(SharedLinks(ls.clone())));
    let ld = Arc::new(RwLock::new((
        Port {
            node: 0,
            tier: 3,
            width: 1,
            seq: 99,
        },
        0,
    )));
    f.plant.add_client(Box::new(Win(ld.clone())));
    assert!(!f.plant.is_exposed());
    (f, tank, ls, ld, ids)
}

#[test]
fn mixed_window_loop_and_step_independence() {
    let mass = |f: &Factory, ls: &Arc<RwLock<LinkSet>>, ids: &[usize; 3]| {
        let m = |i| {
            f.plant
                .machine(i)
                .fluids()
                .iter()
                .map(|&(_, k)| k)
                .sum::<u32>()
        };
        let p: u32 = ls.read().unwrap().fluids[..2]
            .iter()
            .map(|l| l.line.in_transit())
            .sum();
        m(ids[0]) + m(ids[1]) + p
    };
    let (mut s, mut p) = (rig(), rig());
    for t in [50, 250, 1_000, 2_350, 6_000, 12_000] {
        s.0.tick_to(t).unwrap();
        step_par(&mut p.0, t, 2);
        s.4.iter()
            .for_each(|&i| assert_eq!(*s.0.plant.machine(i), *p.0.plant.machine(i)));
        assert_eq!(
            (mass(&s.0, &s.2, &s.4), mass(&p.0, &p.2, &p.4)),
            (LOOP, LOOP)
        );
        assert_eq!(s.1.read().unwrap().amount(), p.1.read().unwrap().amount());
        assert_eq!(s.3.read().unwrap().1, p.3.read().unwrap().1);
    }
    let solid = |steps: &[u64], ps| {
        let mut f = Factory::new(flow(200));
        for i in 0..3u32 {
            let mut m = machine(3, 1, i, 10_000);
            m.output.set_capacity(STONE, 20 * (i + 1));
            m.input.insert(ORE, 1_000);
            m.set_order(byprod(), 10, 0).unwrap();
            f.plant.add_machine(m);
        }
        for &t in steps {
            let _ = f.plant.advance_parallel(t, &ReversePages, ps).unwrap();
        }
        [0, 1, 2].map(|i| f.plant.machine(i).capture())
    };
    let fine: Vec<u64> = (1..=24).map(|i| i * 500).collect();
    let coarse = solid(&[12_000], 1);
    assert_eq!(coarse, solid(&[1, 37, 997, 2_000, 4_001, 12_000], 2));
    assert_eq!(coarse, solid(&fine, 3));
}

#[test]
fn port_sync_rejection_and_far_coord_wiring() {
    let mut f = Factory::new(flow(200));
    let mut m = machine(3, 2, 0, 10_000);
    let (mut hi, mut low) = (byprod(), machine(1, 1, 9, 100));
    hi.min_tier = 3;
    assert!(m.set_order(byprod(), 1, 9).is_err());
    low.set_order(hi, 1, 0).unwrap();
    assert_eq!(low.status(), Status::Idle(Block::TierTooLow));
    m.output.set_capacity(STONE, 20);
    m.input.insert(ORE, 250);
    m.set_order(byprod(), 5, 0).unwrap();
    let id = f.plant.add_machine(m);
    let face = f.machine_face(id, vec![DUST, STONE]).unwrap();
    f.plant.machine_mut(id).output.insert(PLATE, 5);
    assert!(face.read().unwrap().takeable(PLATE).is_none());
    assert!(face.write().unwrap().take(5, &|_| true).is_none());
    assert_eq!(face.write().unwrap().give(ore(3)), 0);
    f.plant.sync_ports();
    assert_eq!(f.plant.machine_mut(id).output.extract(PLATE, 5), 5);
    f.plant.sync_ports();
    f.tick_to(2_000).unwrap();
    let (e, out) = (f.plant.machine(id).energy_used(), Block::OutputFull(STONE));
    assert_eq!(f.plant.machine(id).status(), Status::Idle(out));
    f.tick_to(5_000).unwrap();
    assert_eq!(f.plant.machine(id).energy_used(), e);
    assert_eq!(f.plant.machine_mut(id).extract(STONE, 20), 20);
    f.tick_to(7_000).unwrap();
    let miss = Block::MissingInput(ORE);
    assert_eq!(f.plant.machine(id).status(), Status::Idle(miss));
    assert_eq!(f.plant.machine(id).input.count(ORE), 50);
    assert!(f.plant.remove_machine(id).is_some());
    assert_eq!(face.write().unwrap().give(ore(1)), 0);

    let wr = |pos: BlockPos| {
        let mut wf = Factory::new(flow(200));
        let kind = MachineKind {
            tier: 3,
            slots: 1,
            width: 1,
            input_cap: 1_000,
            output_cap: 1_000,
            tanks_in: vec![],
            tanks_out: vec![],
        };
        wf.machines.register(BlockId(7), kind);
        wf.set_source_gate(Arc::new(RwLock::new(GateCap(5_000))));
        let ev = WorldEvent::BlockChanged {
            pos,
            old: BlockId(0),
            new: BlockId(7),
        };
        wf.machines.sync(&mut wf.plant, |_| 0, &[ev]);
        let wid = wf.machines.machine_at(pos).unwrap();
        let g = Arc::new(RwLock::new(GateCap(5_000)));
        assert!(wf.set_gate_at(pos, g) && wf.plant.machine(wid).has_gate());
        assert!(wf.clear_gate_at(pos) && !wf.plant.machine(wid).has_gate());
        let src = Arc::new(RwLock::new(Chest::new(1, 200)));
        src.write().unwrap().give(ore(100));
        let (line, dst) = (
            Line::new(vec![Segment::FAST]),
            wf.sided_face(wid, 8, Some(2)).unwrap(),
        );
        let ls = LinkSet::new(
            vec![ItemLink {
                line,
                pump: None,
                motor: None,
                src,
                dst,
            }],
            vec![],
        );
        wf.plant
            .add_client(Box::new(SharedLinks(Arc::new(RwLock::new(ls)))));
        let mut wm = wf.plant.machine_mut(wid);
        wm.set_face_mode(2, FaceMode::Out);
        wm.input.insert(ORE, 100);
        wm.set_order(byprod(), 5, 0).unwrap();
        drop(wm);
        (wf, wid)
    };
    let ((mut near, nid), (mut far, fid)) = (wr(BlockPos::new(0, 64, 0)), wr(FAR));
    near.tick_to(2_000).unwrap();
    step_par(&mut far, 2_000, 4);
    let (nr, fr) = (
        near.machine_face(nid, vec![DUST]).unwrap(),
        far.machine_face(fid, vec![DUST]).unwrap(),
    );
    assert_eq!(nr.write().unwrap().give(ore(200)), 200);
    assert_eq!(fr.write().unwrap().give(ore(200)), 200);
    assert_eq!(near.plant.machine(nid).input.count(ORE), 200);
    assert_eq!(far.plant.machine(fid).input.count(ORE), 200);
    near.tick_to(6_000).unwrap();
    step_par(&mut far, 6_000, 2);
    assert_eq!(
        near.plant.machine(nid).capture(),
        far.plant.machine(fid).capture()
    );
}
