//! 运行时资源读写图、依赖拓扑、阶段调度、非法拓扑拒收、顺序/步长无关与远坐标确定性接线测试。

use mw_runtime::{
    put3, take3, BlockPlaced, BlockPos, BuildError, Builder, Context, Coord, MemoryStore, Module,
    ModuleSet, Stage, System, Wake, World, WorldConfig,
};
use std::sync::{Arc, Mutex};

const FAR: [Coord; 3] = [120_000_000_456, -450_000_000_789, 85_000_000_321];
type GraphSnap = (u64, u64, Option<[Coord; 3]>);
type Deps = &'static [&'static str];
type Trace = Arc<Mutex<Vec<&'static str>>>;

#[derive(Clone)]
struct GraphNode {
    name: &'static str,
    stage: Stage,
    after: Deps,
    reads: Deps,
    writes: Deps,
    state: GraphSnap,
    trace: Option<Trace>,
}

impl GraphNode {
    fn new(name: &'static str, stage: Stage) -> Self {
        let (after, reads, writes) = (&[][..], &[][..], &[][..]);
        Self {
            name,
            stage,
            after,
            reads,
            writes,
            state: (0, 0, None),
            trace: None,
        }
    }
    fn deps(mut self, after: Deps, reads: Deps, writes: Deps) -> Self {
        (self.after, self.reads, self.writes) = (after, reads, writes);
        self
    }
    fn traced(mut self, trace: &Trace) -> Self {
        self.trace = Some(trace.clone());
        self
    }
}

macro_rules! meta {
    ($f:ident -> $t:ty: $k:ident) => {
        fn $f(&self) -> $t {
            self.$k
        }
    };
}
macro_rules! expect_err {
    ($expr:expr, $pat:pat) => {
        assert!(matches!($expr, Err($pat)), "unexpected result");
    };
}

impl System for GraphNode {
    type Snapshot = GraphSnap;
    meta!(name -> &'static str: name);
    meta!(stage -> Stage: stage);
    meta!(after -> &[&'static str]: after);
    meta!(reads -> &[&'static str]: reads);
    meta!(writes -> &[&'static str]: writes);
    meta!(snapshot -> GraphSnap: state);
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if let Some(t) = &self.trace {
            t.lock().unwrap().push(self.name);
        }
        let mut acc = ctx.now_ms().wrapping_add(ctx.seed() & 0xff);
        let mut seen_rev = 0_u64;
        for &src in self.reads {
            if let Some((rev, up)) = ctx.read::<GraphSnap>(src) {
                acc = acc.wrapping_add(up.0.wrapping_mul(3).wrapping_add(rev));
                seen_rev = seen_rev.wrapping_add(rev);
                if up.2.is_some() {
                    self.state.2 = up.2;
                }
            }
        }
        for (_, placed) in ctx.events::<BlockPlaced>() {
            self.state.2 = Some([placed.pos.x, placed.pos.y, placed.pos.z]);
            acc = acc.wrapping_add(u64::from(placed.block));
        }
        self.state.0 = self.state.0.wrapping_add(acc);
        self.state.1 = seen_rev;
        ctx.changed();
        Wake::EveryTick
    }
    fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(41);
        out.extend_from_slice(&self.state.0.to_le_bytes());
        out.extend_from_slice(&self.state.1.to_le_bytes());
        out.push(u8::from(self.state.2.is_some()));
        if let Some(pos) = self.state.2 {
            put3(&mut out, pos);
        }
        out
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        if b.len() < 17 {
            return Err("short bytes".into());
        }
        let acc = u64::from_le_bytes(b[0..8].try_into().map_err(|_| "acc")?);
        let seen = u64::from_le_bytes(b[8..16].try_into().map_err(|_| "seen")?);
        let pos = (b[16] == 1)
            .then(|| take3(&mut &b[17..]))
            .transpose()
            .map_err(|_| "pos")?;
        Ok(Self {
            state: (acc, seen, pos),
            ..self.clone()
        })
    }
}

struct GraphMod<F>(&'static str, Deps, F);
impl<F: Fn(&mut Builder) -> Result<(), BuildError> + Send + Sync + 'static> Module for GraphMod<F> {
    fn id(&self) -> &'static str {
        self.0
    }
    fn after(&self) -> &[&'static str] {
        self.1
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        (self.2)(b)
    }
}
fn mod_of<F: Fn(&mut Builder) -> Result<(), BuildError> + Send + Sync + 'static>(
    id: &'static str,
    after: Deps,
    f: F,
) -> GraphMod<F> {
    GraphMod(id, after, f)
}
const fn world_cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        tick_ms: 50,
        threads,
        seed: 13,
    }
}
fn snap_of(w: &World, name: &str) -> GraphSnap {
    *w.snapshot_of::<GraphSnap>(name).unwrap().1
}
fn build_nodes(nodes: Vec<GraphNode>) -> Result<World, BuildError> {
    let mut s = ModuleSet::new();
    s.add(mod_of("base:case", &[], move |b| {
        nodes.iter().try_for_each(|n| b.system(n.clone()))
    }));
    s.build(world_cfg(1))
}

#[test]
fn stage_batches_diamond_topology_and_ordered_shared_writers() {
    let trace = Trace::default();
    let t = trace.clone();
    let mut set = ModuleSet::new();
    set.add(mod_of("base:topo", &[], move |b| {
        let specs: [(&str, Stage, Deps, Deps, Deps); 9] = [
            ("base:cmd", Stage::Commands, &[], &[], &[]),
            ("base:pre", Stage::PreSim, &[], &[], &["shared_res"]),
            // 同一阶段菱形拓扑：base:src 写入 r_a，base:l/base:r 并行读 r_a，base:sink 汇聚二者
            ("base:src", Stage::Sim, &[], &[], &["r_a"]),
            ("base:l", Stage::Sim, &[], &["r_a", "base:src"], &["r_l"]),
            ("base:r", Stage::Sim, &[], &["r_a", "base:src"], &["r_r"]),
            (
                "base:sink",
                Stage::Sim,
                &[],
                &["r_l", "r_r", "base:l", "base:r"],
                &[],
            ),
            // PostSim 两个写者通过显式 after 串行化，合法无冲突
            ("base:post_a", Stage::PostSim, &[], &[], &["shared_out"]),
            (
                "base:post_b",
                Stage::PostSim,
                &["base:post_a"],
                &[],
                &["shared_out"],
            ),
            (
                "base:snap",
                Stage::Snapshot,
                &[],
                &["base:sink", "base:post_b"],
                &[],
            ),
        ];
        for (name, stage, a, r, w) in specs {
            b.system(GraphNode::new(name, stage).deps(a, r, w).traced(&t))?;
        }
        Ok(())
    }));
    let mut w = set.build(world_cfg(1)).unwrap();
    let rep = w.step().unwrap();
    // 批次：Commands(1) + PreSim(1) + Sim([src],[l,r],[sink])(3) + PostSim([a],[b])(2) + Snapshot(1) = 8
    assert_eq!((rep.batches, rep.systems_run), (8, 9));
    let ord = trace.lock().unwrap().clone();
    assert_eq!(&ord[0..3], &["base:cmd", "base:pre", "base:src"]);
    assert_eq!(&ord[3..5], &["base:l", "base:r"]);
    assert_eq!(
        &ord[5..],
        &["base:sink", "base:post_a", "base:post_b", "base:snap"]
    );
    let revs = (
        snap_of(&w, "base:l").1,
        snap_of(&w, "base:sink").1,
        snap_of(&w, "base:snap").1,
    );
    assert_eq!(revs, (1, 2, 2));
}

#[test]
fn rejects_cycles_missing_deps_duplicate_systems_and_write_conflicts() {
    use BuildError::{Conflict, Cycle, Duplicate, MissingAfter};
    let n = |name, stage, a, r, w| GraphNode::new(name, stage).deps(a, r, w);
    let mut dis = ModuleSet::new();
    dis.add(mod_of("base:m1", &[], |b| {
        b.system(GraphNode::new("base:s1", Stage::Sim))
    }));
    dis.add(mod_of("base:m2", &["base:m1"], |b| {
        b.system(GraphNode::new("base:s2", Stage::Sim))
    }));
    dis.disable("base:m1");
    expect_err!(dis.build(world_cfg(1)), MissingAfter(_));
    let (e, l) = (
        n("base:e", Stage::PreSim, &["base:l"], &[], &[]),
        n("base:l", Stage::PostSim, &[], &[], &[]),
    );
    let (x, y) = (
        n("base:x", Stage::Sim, &[], &["r2"], &["r1"]),
        n("base:y", Stage::Sim, &[], &["r1"], &["r2"]),
    );
    let (rd, wr) = (
        n("base:rd", Stage::PreSim, &[], &["rx"], &[]),
        n("base:wr", Stage::PostSim, &[], &[], &["rx"]),
    );
    let (w1, w2) = (
        n("base:w1", Stage::Sim, &[], &[], &["sr"]),
        n("base:w2", Stage::Sim, &[], &[], &["sr"]),
    );
    expect_err!(
        build_nodes(vec![n("base:a", Stage::Sim, &["base:no"], &[], &[])]),
        MissingAfter(_)
    );
    expect_err!(
        build_nodes(vec![
            n("base:d", Stage::Sim, &[], &[], &[]),
            n("base:d", Stage::PostSim, &[], &[], &[])
        ]),
        Duplicate(_)
    );
    expect_err!(
        build_nodes(vec![n("base:self", Stage::Sim, &["base:self"], &[], &[])]),
        Cycle(_)
    );
    expect_err!(build_nodes(vec![e, l]), Cycle(_));
    expect_err!(build_nodes(vec![x, y]), Cycle(_));
    expect_err!(build_nodes(vec![rd, wr]), Cycle(_));
    expect_err!(build_nodes(vec![w1, w2]), Conflict { .. });
}

#[test]
fn order_threads_step_size_and_far_coord_64bit_determinism() {
    let run = |reverse: bool, threads: usize, steps: &[u64]| {
        let out_r = &["bus_a", "bus_b", "base:mid_a", "base:mid_b"][..];
        let mut specs = [
            GraphNode::new("base:in", Stage::PreSim).deps(&[], &[], &["bus_0"]),
            GraphNode::new("base:mid_a", Stage::Sim).deps(&[], &["bus_0", "base:in"], &["bus_a"]),
            GraphNode::new("base:mid_b", Stage::Sim).deps(&[], &["bus_0", "base:in"], &["bus_b"]),
            GraphNode::new("base:out", Stage::PostSim).deps(&[], out_r, &[]),
        ];
        if reverse {
            specs.reverse();
        }
        let mut set = ModuleSet::new();
        set.add(mod_of("base:det", &[], move |b| {
            specs.iter().try_for_each(|n| b.system(n.clone()))
        }));
        let mut w = set.build(world_cfg(threads)).unwrap();
        let pos = BlockPos::new(FAR[0], FAR[1], FAR[2]);
        w.publish(BlockPlaced { pos, block: 9 });
        assert!(steps.iter().all(|&ms| w.advance(ms).is_ok()));
        w
    };
    let (a, b) = (run(false, 1, &[500]), run(true, 4, &[25; 20]));
    let exp = (a.digest(), snap_of(&a, "base:out"));
    assert_eq!((b.digest(), snap_of(&b, "base:out")), exp);
    assert_eq!(exp.1 .2, Some(FAR));
    let mut store = MemoryStore::default();
    a.save_at_boundary(&mut store).unwrap();
    let mut c = run(false, 1, &[]);
    c.load(&mut store).unwrap();
    assert_eq!((c.digest(), snap_of(&c, "base:out").2), (exp.0, Some(FAR)));
}
