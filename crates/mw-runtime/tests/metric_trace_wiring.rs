//! 运行时调度指标、热点追踪、拒收语义、观察性隔离与远坐标 64 位 `Coord` 接线测试。

use mw_runtime::{
    BlockPos, BuildError, Builder, CommandError, Context, Coord, MemoryStore, Module, ModuleSet,
    RawCmd, RegionGrid, RunError, Stage, System, Wake, World, WorldConfig,
};

const SYS_A: &str = "base:metric_trace_a";
const SYS_B: &str = "base:metric_trace_b";
const TICK_MS: u32 = 50;
const FAR_A: [Coord; 3] = [1_200_000_000_000, -32_768, -2_400_000_000_000];
const FAR_B: [Coord; 3] = [Coord::MAX - 8192, 128, Coord::MIN + 8192];

#[derive(Clone, Debug, PartialEq, Eq)]
struct PulseEvent(u64);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MetricState {
    ticks: u64,
    work_total: u64,
    anchor: [Coord; 3],
}

struct MetricSys {
    sys_name: &'static str,
    period_ms: u64,
    emit_event: bool,
    work_per_tick: u64,
    bad_wake: Option<u64>,
    grid: RegionGrid,
    state: MetricState,
}

fn read_u64(b: &[u8], off: usize) -> Result<u64, String> {
    let s = b.get(off..off + 8).ok_or("short u64")?;
    Ok(u64::from_le_bytes(s.try_into().map_err(|_| "u64")?))
}

fn enc_anchor(pos: [Coord; 3]) -> Vec<u8> {
    pos.into_iter().flat_map(Coord::to_le_bytes).collect()
}

fn dec_anchor(b: &[u8]) -> Result<[Coord; 3], String> {
    if b.len() != 24 {
        return Err("anchor must be 24 bytes".into());
    }
    Ok([read_u64(b, 0)?, read_u64(b, 8)?, read_u64(b, 16)?].map(|v| v as Coord))
}

impl System for MetricSys {
    type Snapshot = MetricState;
    fn name(&self) -> &'static str {
        self.sys_name
    }
    fn stage(&self) -> Stage {
        Stage::Sim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(self.period_ms)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let (mut batch, clk) = (ctx.hot().batch(), ctx.hot().site_clock());
        self.state.ticks = self.state.ticks.wrapping_add(1);
        self.state.work_total = self.state.work_total.wrapping_add(self.work_per_tick);
        let [x, y, z] = self.state.anchor;
        if self.emit_event {
            ctx.emit(PulseEvent(
                x.unsigned_abs().rotate_left(3)
                    ^ z.unsigned_abs().rotate_right(5)
                    ^ self.state.ticks,
            ));
        }
        ctx.add_work(self.work_per_tick);
        ctx.changed();
        let pos = BlockPos::new(x, y, z);
        let reg = self.grid.of_block(pos);
        batch.site_in(clk, self.sys_name, reg, self.grid, pos);
        ctx.hot().flush(batch);
        self.bad_wake
            .map_or(Wake::At(ctx.now_ms() + self.period_ms), Wake::At)
    }
    fn command(&mut self, _now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.state.anchor = dec_anchor(payload)?;
        Ok(vec![1])
    }
    fn snapshot(&self) -> MetricState {
        self.state.clone()
    }
    fn save(&self) -> Vec<u8> {
        let s = &self.state;
        [s.ticks, s.work_total]
            .into_iter()
            .flat_map(u64::to_le_bytes)
            .chain(enc_anchor(s.anchor))
            .collect()
    }
    fn restore(&self, _version: u32, b: &[u8]) -> Result<Self, String> {
        if b.len() != 40 {
            return Err("corrupt metric state".into());
        }
        let state = MetricState {
            ticks: read_u64(b, 0)?,
            work_total: read_u64(b, 8)?,
            anchor: dec_anchor(&b[16..40])?,
        };
        Ok(Self { state, ..*self })
    }
}

struct MetricMod(Option<u64>);

impl Module for MetricMod {
    fn id(&self) -> &'static str {
        "base:metric_trace"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let grid = RegionGrid::default();
        let mk = |sys_name, period_ms, emit_event, work_per_tick, bad_wake, anchor| MetricSys {
            sys_name,
            period_ms,
            emit_event,
            work_per_tick,
            bad_wake,
            grid,
            state: MetricState {
                anchor,
                ..Default::default()
            },
        };
        b.system(mk(SYS_A, u64::from(TICK_MS), true, 3, self.0, FAR_A))?;
        b.system(mk(SYS_B, 100, false, 7, None, FAR_B))
    }
}

fn build_world(tick_ms: u32, threads: usize, bad_wake: Option<u64>) -> Result<World, BuildError> {
    let mut set = ModuleSet::new();
    set.add(MetricMod(bad_wake));
    set.build(WorldConfig {
        tick_ms,
        threads,
        seed: 0x5EED_6370,
    })
}

fn raw_cmd(op: u64, expected_revision: u64, target: &str, payload: Vec<u8>) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        expected_revision,
        target: target.into(),
        payload,
    }
}

#[test]
fn step_report_and_dropped_events_track_schedule_summary() {
    let mut w = build_world(TICK_MS, 1, None).unwrap();
    assert_eq!(w.next_wake_ms(), Some(50));
    let idle = w.advance(0).unwrap();
    assert_eq!((idle.ticks, idle.systems_run, idle.batches), (0, 0, 0));
    let r = w.advance(250).unwrap();
    assert_eq!((r.ticks, r.systems_run, r.batches), (5, 7, 5));
    assert_eq!(
        (w.now_ms(), w.next_wake_ms(), w.dropped_events()),
        (250, Some(300), 4)
    );
    let (rev_a, a) = w.snapshot_of::<MetricState>(SYS_A).unwrap();
    let (rev_b, b) = w.snapshot_of::<MetricState>(SYS_B).unwrap();
    assert_eq!((rev_a, a.ticks, a.work_total), (5, 5, 15));
    assert_eq!((rev_b, b.ticks, b.work_total), (2, 2, 14));
}

#[test]
fn invalid_config_overflow_and_bad_commands_leave_metrics_untouched() {
    for (tick_ms, threads) in [(0, 1), (33, 1), (50, 0)] {
        assert_eq!(
            build_world(tick_ms, threads, None).err(),
            Some(BuildError::InvalidConfig)
        );
    }
    let mut w = build_world(TICK_MS, 1, None).unwrap();
    w.advance(100).unwrap();
    let before = (w.now_ms(), w.digest(), w.dropped_events());
    assert_eq!(w.advance(u64::MAX), Err(RunError::ClockOverflow));
    let rev = w.revision(SYS_A).unwrap();
    assert!(matches!(
        w.submit(raw_cmd(1, rev, SYS_A, vec![1, 2, 3])),
        Err(CommandError::Rejected(_))
    ));
    assert!(matches!(
        w.submit(raw_cmd(2, rev - 1, SYS_A, enc_anchor(FAR_A))),
        Err(CommandError::Stale { .. })
    ));
    assert!(matches!(
        w.submit(raw_cmd(3, 0, "base:missing_metric", vec![])),
        Err(CommandError::UnknownTarget(_))
    ));
    assert_eq!((w.now_ms(), w.digest(), w.dropped_events()), before);
    let mut bad = build_world(TICK_MS, 1, Some(50)).unwrap();
    let want = RunError::InvalidWake {
        system: SYS_A,
        at: 50,
        now: 50,
    };
    assert_eq!(bad.advance(100).unwrap_err(), want);
}

#[cfg(feature = "telemetry")]
#[test]
fn telemetry_and_hotspot_tracing_are_observationally_isolated() {
    use mw_telemetry::Telemetry;
    let run = |threads: usize, hub: Option<&Telemetry>| {
        let mut w = build_world(TICK_MS, threads, None).unwrap();
        if let Some(h) = hub {
            w.set_telemetry(h.clone());
        }
        w.advance(300).unwrap();
        (w.now_ms(), w.digest(), w.dropped_events())
    };
    let base = run(1, None);
    let disabled = Telemetry::new(16, 16);
    assert_eq!(run(2, Some(&disabled)), base);
    let empty = disabled.hotspots().report(4);
    assert_eq!(
        (
            empty["ticks"].as_u64(),
            empty["systems"].as_array().unwrap().len()
        ),
        (Some(0), 0)
    );
    let hub = Telemetry::new(16, 16);
    hub.hotspots().set_enabled(true);
    hub.hotspots().set_sample_every(0);
    assert_eq!(hub.hotspots().sample_every(), 1);
    assert_eq!(run(2, Some(&hub)), base);
    let rep = hub.hotspots().report(4);
    assert_eq!(
        (rep["ticks"].as_u64(), rep["sampled_ticks"].as_u64()),
        (Some(6), Some(6))
    );
    let sys = rep["systems"].as_array().unwrap();
    let stat = |n: &str| {
        let s = sys.iter().find(|s| s["system"] == n)?;
        Some((s["calls"].as_u64()?, s["work"].as_u64()?))
    };
    assert_eq!((stat(SYS_A), stat(SYS_B)), (Some((6, 18)), Some((3, 21))));
    let sites = rep["sites"].as_array().unwrap();
    let has = |pos: [Coord; 3]| {
        sites.iter().any(|s| {
            let p = s["pos"].as_array().unwrap();
            p.iter().filter_map(|v| v.as_i64()).collect::<Vec<_>>() == pos
        })
    };
    assert!(has(FAR_A) && has(FAR_B));
    hub.hotspots().reset();
    assert!(hub.hotspots().enabled() && hub.hotspots().report(4)["ticks"] == 0);

    hub.record_frame(1_000, &[("runtime.tick", 400)]);
    hub.record_frame(3_000, &[("runtime.tick", 800)]);
    hub.gauge("runtime.queue", 2.0);
    hub.count("runtime.ticks", 6);
    let st = hub.stats(0);
    assert_eq!(hub.gauge_value("runtime.queue"), Some(2.0));
    assert_eq!((st.count, st.min_ms, st.max_ms), (2, 1.0, 3.0));
}

#[test]
fn far_64bit_coord_metric_wiring_round_trip_and_determinism() {
    let grid = RegionGrid::default();
    let ra = grid.of_block(BlockPos::new(FAR_A[0], FAR_A[1], FAR_A[2]));
    let rb = grid.of_block(BlockPos::new(FAR_B[0], FAR_B[1], FAR_B[2]));
    assert_ne!(ra, rb);
    let setup = |threads: usize| {
        let mut w = build_world(TICK_MS, threads, None).unwrap();
        let (rev_a, rev_b) = (w.revision(SYS_A).unwrap(), w.revision(SYS_B).unwrap());
        w.submit(raw_cmd(1, rev_a, SYS_A, enc_anchor(FAR_A)))
            .unwrap();
        w.submit(raw_cmd(2, rev_b, SYS_B, enc_anchor(FAR_B)))
            .unwrap();
        w
    };
    let mut base = setup(1);
    base.advance(500).unwrap();
    let want = (base.now_ms(), base.digest(), base.dropped_events());
    for (step_ms, threads) in [(50, 1), (100, 1), (250, 1), (100, 2)] {
        let mut w = setup(threads);
        for _ in 0..(500 / step_ms) {
            w.advance(step_ms).unwrap();
        }
        assert_eq!((w.now_ms(), w.digest(), w.dropped_events()), want);
    }
    let mut store = MemoryStore::default();
    base.save(&mut store).unwrap();
    let mut back = setup(1);
    back.load(&mut store).unwrap();
    assert_eq!(back.digest(), want.1);
    let a = back.snapshot_of::<MetricState>(SYS_A).unwrap().1.anchor;
    let b = back.snapshot_of::<MetricState>(SYS_B).unwrap().1.anchor;
    assert_eq!((a, b), (FAR_A, FAR_B));
}
