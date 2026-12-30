//! 运行时事件总线与命令/快照接线测试：顺序确定性、重复/非法/过期拒收、步长无关确定性与 64 位 `Coord` 往返。

use mw_runtime::{
    BlockPlaced, BlockPos, BuildError, Builder, CommandError, Context, Coord, MemoryStore, Module,
    ModuleSet, RawCmd, Reader, SaveError, Stage, System, Wake, World, WorldConfig, Writer,
};

const SYS_BUS: &str = "base:bus_producer";
const SYS_SIM: &str = "base:bus_sim_reader";
const SYS_POST: &str = "base:bus_post_reader";

#[derive(Clone, Debug, PartialEq, Eq)]
struct BusEvent(u64, [Coord; 3]);

/// (游戏时刻, 来源标签 0=world/1=bus, 事件或方块编号, 64 位世界坐标)。
type LogEntry = (u64, u8, u64, [Coord; 3]);
type NodeSnap = (u64, Vec<LogEntry>);

fn enc(id: u64, p: [Coord; 3]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(id).u64(p[0] as u64).u64(p[1] as u64).u64(p[2] as u64);
    w.finish()
}

fn dec_pos(r: &mut Reader<'_>) -> Result<[Coord; 3], String> {
    Ok([r.u64()? as Coord, r.u64()? as Coord, r.u64()? as Coord])
}

fn dec(b: &[u8]) -> Result<BusEvent, String> {
    if b.len() != 32 {
        return Err("payload must be 32 bytes".into());
    }
    let mut r = Reader::new(b);
    let id = r.u64()?;
    if id == 0 {
        return Err("event id must be non-zero".into());
    }
    Ok(BusEvent(id, dec_pos(&mut r)?))
}

struct NodeSys {
    sys_name: &'static str,
    stage: Stage,
    start_at: u64,
    counter: u64,
    items: Vec<LogEntry>,
}

fn node(sys_name: &'static str, stage: Stage, start_at: u64) -> NodeSys {
    NodeSys {
        sys_name,
        stage,
        start_at,
        counter: 0,
        items: vec![],
    }
}

impl System for NodeSys {
    type Snapshot = NodeSnap;
    fn name(&self) -> &'static str {
        self.sys_name
    }
    fn stage(&self) -> Stage {
        self.stage
    }
    fn reads(&self) -> &'static [&'static str] {
        if self.stage == Stage::PreSim {
            &[]
        } else {
            &[SYS_BUS]
        }
    }
    fn first_wake(&self) -> Wake {
        Wake::At(self.start_at)
    }
    fn snapshot(&self) -> NodeSnap {
        (self.counter, self.items.clone())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        if self.stage == Stage::PreSim {
            if !self.items.is_empty() {
                for (_, _, id, p) in std::mem::take(&mut self.items) {
                    self.counter += 1;
                    ctx.emit(BusEvent(id, p));
                }
                ctx.changed();
            }
            return Wake::At(now + 50);
        }
        let mut dirty = false;
        if let Some((_, (emitted, _))) = ctx.read::<NodeSnap>(SYS_BUS) {
            if *emitted != self.counter {
                self.counter = *emitted;
                dirty = true;
            }
        }
        for (src, ev) in ctx.events::<BusEvent>() {
            assert_eq!(src, SYS_BUS);
            self.items.push((now, 1, ev.0, ev.1));
            dirty = true;
        }
        for (src, bp) in ctx.events::<BlockPlaced>() {
            assert_eq!(src, "base:world");
            let p = [bp.pos.x, bp.pos.y, bp.pos.z];
            self.items.push((now, 0, u64::from(bp.block), p));
            dirty = true;
        }
        if dirty {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn command(&mut self, _player: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        if self.stage != Stage::PreSim {
            return Err("reader rejects commands".into());
        }
        let ev = dec(payload)?;
        self.items.push((0, 1, ev.0, ev.1));
        Ok(ev.0.to_le_bytes().to_vec())
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.counter).u64(self.items.len() as u64);
        for &(t, tag, id, p) in &self.items {
            w.u64(t).u8(tag).u64(id).bytes(&enc(id, p)[8..]);
        }
        w.finish()
    }
    fn restore(&self, _v: u32, b: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(b);
        let (counter, n) = (r.u64()?, r.u64()? as usize);
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            let (t, tag, id) = (r.u64()?, r.u8()?, r.u64()?);
            let raw = r.bytes()?;
            if raw.len() != 24 {
                return Err("corrupt pos".into());
            }
            items.push((t, tag, id, dec_pos(&mut Reader::new(raw))?));
        }
        Ok(Self {
            sys_name: self.sys_name,
            stage: self.stage,
            start_at: self.start_at,
            counter,
            items,
        })
    }
}

struct BusMod(u64, u64, bool);

impl Module for BusMod {
    fn id(&self) -> &'static str {
        "base:event_bus_wiring"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut nodes = [
            node(SYS_BUS, Stage::PreSim, 50),
            node(SYS_SIM, Stage::Sim, self.0),
            node(SYS_POST, Stage::PostSim, self.1),
        ];
        if self.2 {
            nodes.reverse();
        }
        for n in nodes {
            b.system(n)?;
        }
        Ok(())
    }
}

fn world(threads: usize, sim_at: u64, post_at: u64, rev: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(BusMod(sim_at, post_at, rev));
    set.build(WorldConfig {
        tick_ms: 50,
        threads,
        seed: 0x5EED_6370,
    })
    .unwrap()
}

fn submit_ev(w: &mut World, op: u64, id: u64, pos: [Coord; 3]) {
    let cmd = RawCmd {
        player: 1,
        op,
        expected_revision: w.revision(SYS_BUS).unwrap(),
        target: SYS_BUS.into(),
        payload: enc(id, pos),
    };
    w.submit(cmd).unwrap();
}

fn snap_of(w: &World, name: &str) -> NodeSnap {
    w.snapshot_of::<NodeSnap>(name).unwrap().1.clone()
}

#[test]
fn event_queue_snapshot_and_world_publish_preserve_fifo_order() {
    let run = |threads, rev| {
        let mut w = world(threads, 50, 50, rev);
        submit_ev(&mut w, 1, 10, [1, 2, 3]);
        submit_ev(&mut w, 2, 20, [4, 5, 6]);
        let bp = BlockPos::new(7, 8, 9);
        w.publish(BlockPlaced { pos: bp, block: 99 });
        w.advance(100).unwrap();
        let (sim, post) = (snap_of(&w, SYS_SIM), snap_of(&w, SYS_POST));
        assert_eq!((&sim, sim.0, w.dropped_events()), (&post, 2, 0));
        assert_eq!(
            sim.1.iter().map(|e| (e.1, e.2)).collect::<Vec<_>>(),
            [(1, 10), (1, 20), (0, 99)]
        );
        sim
    };
    let base = run(1, false);
    for (t, r) in [(4, false), (1, true), (4, true)] {
        assert_eq!(run(t, r), base);
    }
}

fn assert_err(w: &mut World, cmd: RawCmd, ok: fn(&CommandError) -> bool) {
    assert!(ok(&w.submit(cmd).unwrap_err()));
}

#[test]
fn duplicate_conflict_stale_invalid_and_expired_requests_are_rejected() {
    let mut w = world(1, 50, 101, false);
    let raw = |op, expected_revision, target: &str, payload| RawCmd {
        player: 1,
        op,
        expected_revision,
        target: target.into(),
        payload,
    };
    let ok = raw(1, 0, SYS_BUS, enc(42, [10, 20, 30]));
    assert_eq!(w.submit(ok.clone()).unwrap(), w.submit(ok).unwrap());
    let dup = raw(1, 0, SYS_BUS, enc(43, [10, 20, 30]));
    assert_err(&mut w, dup, |e| *e == CommandError::Conflict);
    let st = (0, 1);
    let stale = raw(2, 0, SYS_BUS, enc(44, [0, 0, 0]));
    assert!(
        matches!(w.submit(stale), Err(CommandError::Stale { expected, actual }) if (expected, actual) == st)
    );
    let miss = raw(3, 0, "base:missing", enc(45, [0, 0, 0]));
    assert_err(&mut w, miss, |e| {
        matches!(e, CommandError::UnknownTarget(_))
    });
    let short = raw(4, 1, SYS_BUS, vec![1, 2]);
    assert_err(&mut w, short, |e| matches!(e, CommandError::Rejected(_)));
    let zero = raw(5, 1, SYS_BUS, enc(0, [1, 2, 3]));
    assert_err(&mut w, zero, |e| matches!(e, CommandError::Rejected(_)));
    w.advance(50).unwrap();
    let mut store = MemoryStore::default();
    let se = w.save_at_boundary(&mut store).unwrap_err();
    assert!(matches!(se, SaveError::PendingEvents { count: 1 }));
    assert_eq!(snap_of(&w, SYS_SIM).1.len(), 1);
    w.advance(101).unwrap();
    assert_eq!((snap_of(&w, SYS_POST).1.len(), w.pending_events()), (0, 0));
    w.save_at_boundary(&mut store).unwrap();
}

#[test]
fn step_size_and_far_64bit_coord_round_trip_are_deterministic() {
    let far_a: [Coord; 3] = [1_500_000_000_000, -750_000_000_000, 3_000_000_000_000];
    let far_b: [Coord; 3] = [Coord::MIN + 2048, 0, Coord::MAX - 2048];
    let run = |step_ms: u64, threads| {
        let mut w = world(threads, 50, 50, false);
        submit_ev(&mut w, 1, 101, far_a);
        submit_ev(&mut w, 2, 202, far_b);
        w.publish(BlockPlaced {
            pos: BlockPos::new(far_a[0], far_a[1], far_a[2]),
            block: 77,
        });
        for _ in 0..(500 / step_ms) {
            w.advance(step_ms).unwrap();
        }
        (w.digest(), snap_of(&w, SYS_SIM))
    };
    let base = run(50, 1);
    for (step, th) in [(25, 1), (100, 1), (250, 1), (500, 1), (50, 2)] {
        assert_eq!(run(step, th), base);
    }
    let got = &base.1 .1;
    assert_eq!((got[0].3, got[1].3, got[2].3), (far_a, far_b, far_a));
    let mut w = world(1, 50, 50, false);
    submit_ev(&mut w, 1, 101, far_a);
    submit_ev(&mut w, 2, 202, far_b);
    w.advance(500).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut restored = world(1, 50, 50, false);
    restored.load(&mut store).unwrap();
    assert_eq!(
        (restored.digest(), snap_of(&restored, SYS_POST)),
        (w.digest(), snap_of(&w, SYS_POST))
    );
}
