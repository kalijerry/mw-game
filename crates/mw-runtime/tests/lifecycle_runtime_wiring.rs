//! 运行时模块与节点生命周期、事件分发顺序、冲突拒收、步长无关与远坐标确定性接线测试。

use mw_runtime::{
    put3, take3, BlockPlaced, BlockPos, BuildError, Builder, CommandError, Context, Coord,
    MemoryStore, Module, ModuleSet, RawCmd, RunError, SaveError, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

const FAR: [Coord; 3] = [50_000_000_123, -300_000_000_456, 90_000_000_789];
type Snap = (u64, Option<[Coord; 3]>, Vec<(&'static str, u32)>);

#[derive(Clone)]
struct Node {
    name: &'static str,
    stage: Stage,
    reads: &'static [&'static str],
    writes: &'static [&'static str],
    emit: &'static [u32],
    bad_wake: Option<u64>,
    state: Snap,
    hits: Arc<Mutex<u64>>,
}

impl Node {
    fn new(name: &'static str, stage: Stage) -> Self {
        let (reads, writes, emit, bad_wake) = (&[][..], &[][..], &[][..], None);
        let (state, hits) = (Snap::default(), Arc::new(Mutex::new(0)));
        Self {
            name,
            stage,
            reads,
            writes,
            emit,
            bad_wake,
            state,
            hits,
        }
    }
    fn w(mut self, writes: &'static [&'static str]) -> Self {
        self.writes = writes;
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
macro_rules! err {
    ($e:expr, $p:pat) => {
        assert!(matches!($e, Err($p)));
    };
}

impl System for Node {
    type Snapshot = Snap;
    meta!(name -> &'static str: name);
    meta!(stage -> Stage: stage);
    meta!(reads -> &[&'static str]: reads);
    meta!(writes -> &[&'static str]: writes);
    fn snapshot(&self) -> Snap {
        self.state.clone()
    }
    fn upstream_replaced(&mut self) {
        *self.hits.lock().unwrap() += 1;
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if let Some(at) = self.bad_wake {
            return Wake::At(at);
        }
        self.emit.iter().for_each(|&v| ctx.emit(v));
        self.state
            .2
            .extend(ctx.events::<u32>().map(|(s, v)| (s, *v)));
        let mut d = ctx.now_ms().wrapping_add(ctx.seed() & 0xff);
        for &src in self.reads {
            d = d.wrapping_add(ctx.read::<Snap>(src).map_or(0, |(_, s)| s.0));
        }
        for (_, p) in ctx.events::<BlockPlaced>() {
            self.state.1 = Some([p.pos.x, p.pos.y, p.pos.z]);
            d = d.wrapping_add(u64::from(p.block));
        }
        self.state.0 = self.state.0.wrapping_add(d);
        ctx.changed();
        if self.emit.is_empty() {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let b: [u8; 8] = payload.try_into().map_err(|_| "bad len")?;
        self.state.0 = self.state.0.wrapping_add(u64::from_le_bytes(b));
        Ok(self.state.0.to_le_bytes().to_vec())
    }
    fn save(&self) -> Vec<u8> {
        let mut out = self.state.0.to_le_bytes().to_vec();
        out.push(u8::from(self.state.1.is_some()));
        if let Some(p) = self.state.1 {
            put3(&mut out, p);
        }
        out
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        let v = u64::from_le_bytes(b[0..8].try_into().map_err(|_| "val")?);
        let p = (b[8] == 1)
            .then(|| take3(&mut &b[9..]))
            .transpose()
            .map_err(|_| "pos")?;
        Ok(Self {
            state: (v, p, vec![]),
            ..self.clone()
        })
    }
}

struct Mod<F>(&'static str, &'static [&'static str], F);
impl<F: Fn(&mut Builder) -> Result<(), BuildError> + Send + Sync + 'static> Module for Mod<F> {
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
fn reg<F: Fn(&mut Builder) -> Result<(), BuildError> + Send + Sync + 'static>(
    id: &'static str,
    after: &'static [&'static str],
    f: F,
) -> Mod<F> {
    Mod(id, after, f)
}
const fn cfg(threads: usize) -> WorldConfig {
    let (tick_ms, seed) = (50, 7);
    WorldConfig {
        tick_ms,
        threads,
        seed,
    }
}
fn snap<'a>(w: &'a World, name: &str) -> &'a Snap {
    w.snapshot_of::<Snap>(name).unwrap().1
}
fn cmd(op: u64, target: &str, expected_revision: u64, payload: Vec<u8>) -> RawCmd {
    let (player, target) = (1, target.into());
    RawCmd {
        player,
        op,
        expected_revision,
        target,
        payload,
    }
}
fn chain_set(log: &Arc<Mutex<Vec<&'static str>>>) -> ModuleSet {
    let mut set = ModuleSet::new();
    for (id, after, sys, st) in [
        ("base:g", &["base:b"][..], "base:c", Stage::PostSim),
        ("base:a", &[][..], "base:a", Stage::PreSim),
        ("base:b", &["base:a"][..], "base:b", Stage::Sim),
    ] {
        let log = log.clone();
        set.add(reg(id, after, move |b| {
            log.lock().unwrap().push(id);
            b.system(Node::new(sys, st))
        }));
    }
    set
}

#[test]
fn module_and_node_lifecycle_orders_assembly_and_roundtrips() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut w = chain_set(&log).build(cfg(1)).unwrap();
    assert_eq!(*log.lock().unwrap(), vec!["base:a", "base:b", "base:g"]);
    assert_eq!(w.revision("base:a"), Some(0));
    w.advance(150).unwrap();
    assert_eq!(w.revision("base:a"), Some(3));
    let mut store = MemoryStore::default();
    w.save_at_boundary(&mut store).unwrap();
    let hits = Arc::new(Mutex::new(0));
    let h = hits.clone();
    let mut s2 = chain_set(&Arc::new(Mutex::new(Vec::new())));
    s2.add(reg("base:x", &[], move |b| {
        let mut n = Node::new("base:x", Stage::Snapshot);
        n.hits = h.clone();
        b.system(n)
    }));
    let mut w2 = s2.build(cfg(1)).unwrap();
    w2.load(&mut store).unwrap();
    assert_eq!((w2.now_ms(), *hits.lock().unwrap()), (150, 1));
    assert_eq!(snap(&w2, "base:a").0, snap(&w, "base:a").0);
}

#[test]
fn event_dispatch_preserves_stage_order_and_boundary_save() {
    let mut s = ModuleSet::new();
    s.add(reg("base:ev", &[], |b| {
        for (n, st, ev) in [
            ("base:z", Stage::Sim, &[1, 2][..]),
            ("base:a", Stage::Sim, &[3][..]),
            ("base:c", Stage::Commands, &[9][..]),
            ("base:post", Stage::PostSim, &[][..]),
            ("base:pre", Stage::PreSim, &[][..]),
        ] {
            let mut node = Node::new(n, st);
            node.emit = ev;
            b.system(node)?;
        }
        Ok(())
    }));
    let mut w = s.build(cfg(2)).unwrap();
    w.advance(50).unwrap();
    let exp = vec![("base:c", 9), ("base:a", 3), ("base:z", 1), ("base:z", 2)];
    let mut store = MemoryStore::default();
    assert_eq!(snap(&w, "base:post").2, exp);
    let saved = w.save_at_boundary(&mut store);
    err!(saved, SaveError::PendingEvents { .. });
    w.advance(50).unwrap();
    assert_eq!((&snap(&w, "base:pre").2, w.dropped_events()), (&exp, 0));
    w.save_at_boundary(&mut store).unwrap();
}

#[test]
fn invalid_registration_conflicts_and_bad_wake_are_rejected() {
    use BuildError::{Conflict, Cycle, Duplicate, InvalidConfig, MissingAfter};
    use CommandError::{Conflict as CmdCf, Stale, UnknownTarget};
    let mb = |list: &[(&'static str, &'static [&'static str], &'static str)]| {
        let mut s = ModuleSet::new();
        for &(id, a, sys) in list {
            s.add(reg(id, a, move |b| b.system(Node::new(sys, Stage::Sim))));
        }
        s.build(cfg(1))
    };
    let z = WorldConfig {
        tick_ms: 0,
        ..cfg(1)
    };
    err!(ModuleSet::new().build(z), InvalidConfig);
    err!(ModuleSet::new().build(cfg(0)), InvalidConfig);
    let d = mb(&[("base:d", &[], "base:1"), ("base:d", &[], "base:2")]);
    err!(d, Duplicate(_));
    err!(mb(&[("base:n", &["base:x"], "base:1")]), MissingAfter(_));
    let cyc = mb(&[
        ("base:p", &["base:q"], "base:1"),
        ("base:q", &["base:p"], "base:2"),
    ]);
    err!(cyc, Cycle(_));
    let mut cf = ModuleSet::new();
    cf.add(reg("base:cf", &[], |b| {
        b.system(Node::new("base:x", Stage::Sim).w(&["r"]))?;
        b.system(Node::new("base:y", Stage::Sim).w(&["r"]))
    }));
    err!(cf.build(cfg(1)), Conflict { .. });
    let mut bw = ModuleSet::new();
    bw.add(reg("base:bw", &[], |b| {
        let mut n = Node::new("base:x", Stage::Sim);
        n.bad_wake = Some(50);
        b.system(n)
    }));
    let mut w = bw.build(cfg(1)).unwrap();
    err!(w.step(), RunError::InvalidWake { at: 50, .. });
    let c = cmd(1, "base:x", 0, 42_u64.to_le_bytes().to_vec());
    assert_eq!(w.submit(c.clone()).unwrap(), w.submit(c).unwrap());
    err!(w.submit(cmd(1, "base:x", 0, vec![9; 8])), CmdCf);
    err!(w.submit(cmd(2, "base:x", 0, vec![])), Stale { .. });
    err!(w.submit(cmd(3, "base:no", 0, vec![])), UnknownTarget(_));
}

#[test]
fn step_size_and_far_coord_64bit_determinism() {
    let run = |threads, steps: &[u64]| {
        let mut s = ModuleSet::new();
        s.add(reg("base:c", &[], |b| {
            b.system(Node::new("base:src", Stage::PreSim))?;
            let mut d = Node::new("base:dst", Stage::PostSim);
            d.reads = &["base:src"];
            b.system(d)
        }));
        let mut w = s.build(cfg(threads)).unwrap();
        let pos = BlockPos::new(FAR[0], FAR[1], FAR[2]);
        w.publish(BlockPlaced { pos, block: 5 });
        assert!(steps.iter().all(|&ms| w.advance(ms).is_ok()));
        w
    };
    let (a, b) = (run(1, &[500]), run(2, &[25; 20]));
    let exp = (a.digest(), Some(FAR));
    assert_eq!((b.digest(), snap(&a, "base:dst").1), exp);
    let mut store = MemoryStore::default();
    a.save_at_boundary(&mut store).unwrap();
    let mut c = run(1, &[]);
    c.load(&mut store).unwrap();
    assert_eq!((c.digest(), snap(&c, "base:dst").1), exp);
}
