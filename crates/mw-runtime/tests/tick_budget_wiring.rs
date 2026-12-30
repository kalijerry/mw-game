//! 运行时帧步、时间预算、累积器、降频追赶（纯游戏时间）、拒收语义与确定性接线测试。

use mw_runtime::{
    BlockPos, BuildError, Builder, CommandError, Context, Coord, MemoryStore, Module, ModuleSet,
    RawCmd, RegionGrid, RunError, Stage, SteadyContext, SteadySpan, System, Wake, World,
    WorldConfig,
};

const SYS_PULSE: &str = "base:budget_pulse";
const SYS_SLOW: &str = "base:budget_slow";
const TICK_MS: u32 = 50;
const SLOW_PERIOD_MS: u64 = 150;

#[derive(Clone, Debug, PartialEq, Eq)]
struct BudgetState {
    ticks: u64,
    accum: u64,
    anchor: [Coord; 3],
}

struct BudgetSys {
    sys_name: &'static str,
    period_ms: u64,
    max_cycles: u64,
    bad_wake: Option<u64>,
    state: BudgetState,
}

fn read_u64(bytes: &[u8], off: usize) -> Result<u64, String> {
    let s = bytes.get(off..off + 8).ok_or("short u64")?;
    Ok(u64::from_le_bytes(s.try_into().map_err(|_| "u64")?))
}

fn encode_anchor(pos: [Coord; 3]) -> Vec<u8> {
    pos.into_iter().flat_map(Coord::to_le_bytes).collect()
}

fn decode_anchor(bytes: &[u8]) -> Result<[Coord; 3], String> {
    if bytes.len() != 24 {
        return Err("anchor payload must be 24 bytes".into());
    }
    let at = |o| read_u64(bytes, o).map(|v| v as Coord);
    Ok([at(0)?, at(8)?, at(16)?])
}

fn step_state(state: &mut BudgetState, delta_ticks: u64) {
    state.ticks = state.ticks.wrapping_add(delta_ticks);
    let mix = state.anchor[0].unsigned_abs().rotate_left(3)
        ^ state.anchor[2].unsigned_abs().rotate_right(5)
        ^ 1;
    state.accum = state.accum.wrapping_add(delta_ticks.wrapping_mul(mix));
}

impl System for BudgetSys {
    type Snapshot = BudgetState;
    fn name(&self) -> &'static str {
        self.sys_name
    }
    fn stage(&self) -> Stage {
        Stage::Sim
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        step_state(&mut self.state, 1);
        ctx.add_work(1);
        ctx.changed();
        self.bad_wake.map_or(Wake::EveryTick, Wake::At)
    }
    fn steady_span(&self, _ctx: &SteadyContext<'_>) -> Option<SteadySpan> {
        Some(SteadySpan {
            period_ms: self.period_ms,
            max_cycles: self.max_cycles,
        })
    }
    fn steady_after(&self, ctx: &SteadyContext<'_>, ms: u64) -> Option<Self> {
        (ms % ctx.tick_ms() == 0).then(|| {
            let mut state = self.state.clone();
            step_state(&mut state, ms / ctx.tick_ms());
            Self { state, ..*self }
        })
    }
    fn command(&mut self, _now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.state.anchor = decode_anchor(payload)?;
        Ok(vec![1])
    }
    fn snapshot(&self) -> BudgetState {
        self.state.clone()
    }
    fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(40);
        out.extend_from_slice(&self.state.ticks.to_le_bytes());
        out.extend_from_slice(&self.state.accum.to_le_bytes());
        out.extend_from_slice(&encode_anchor(self.state.anchor));
        out
    }
    fn restore(&self, _version: u32, bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != 40 {
            return Err("corrupt budget state".into());
        }
        let state = BudgetState {
            ticks: read_u64(bytes, 0)?,
            accum: read_u64(bytes, 8)?,
            anchor: decode_anchor(&bytes[16..40])?,
        };
        Ok(Self { state, ..*self })
    }
}

struct BudgetMod {
    max_cycles: u64,
    bad_wake: Option<u64>,
}

impl Module for BudgetMod {
    fn id(&self) -> &'static str {
        "base:tick_budget"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mk = |sys_name, period_ms, bad_wake, anchor| BudgetSys {
            sys_name,
            period_ms,
            max_cycles: self.max_cycles * (SLOW_PERIOD_MS / period_ms),
            bad_wake,
            state: BudgetState {
                ticks: 0,
                accum: 0,
                anchor,
            },
        };
        let p = u64::from(TICK_MS);
        b.system(mk(SYS_PULSE, p, self.bad_wake, [12, 64, -8]))?;
        b.system(mk(SYS_SLOW, SLOW_PERIOD_MS, None, [-24, 32, 16]))?;
        Ok(())
    }
}

struct FrameBudget {
    step_ms: u64,
    max_steps: u32,
    accum_ms: u64,
}

impl FrameBudget {
    fn pump(&mut self, world: &mut World, frame_ms: u64) -> Result<u32, RunError> {
        self.accum_ms = self
            .accum_ms
            .checked_add(frame_ms)
            .ok_or(RunError::ClockOverflow)?;
        let mut ran = 0u32;
        while self.accum_ms >= self.step_ms && ran < self.max_steps {
            world.advance(self.step_ms)?;
            self.accum_ms -= self.step_ms;
            ran += 1;
        }
        Ok(ran)
    }
}

fn build_world(
    tick_ms: u32,
    threads: usize,
    max_cycles: u64,
    bad_wake: Option<u64>,
) -> Result<World, BuildError> {
    let mut set = ModuleSet::new();
    set.add(BudgetMod {
        max_cycles,
        bad_wake,
    });
    set.build(WorldConfig {
        tick_ms,
        threads,
        seed: 0x5EED_6372,
    })
}

fn set_anchor(w: &mut World, target: &str, op: u64, pos: [Coord; 3]) {
    let expected_revision = w.revision(target).unwrap();
    let payload = encode_anchor(pos);
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision,
        target: target.into(),
        payload,
    })
    .unwrap();
}

#[test]
fn accumulator_budget_catches_up_deterministically_on_game_time() {
    let mut w = build_world(TICK_MS, 1, 20, None).unwrap();
    let mut budget = FrameBudget {
        step_ms: u64::from(TICK_MS),
        max_steps: 2,
        accum_ms: 0,
    };
    let frames = [16, 17, 17, 200, 0, 50, 20];
    let steps: Vec<u32> = frames
        .iter()
        .map(|&dt| budget.pump(&mut w, dt).unwrap())
        .collect();
    assert_eq!(steps, vec![0, 0, 1, 2, 2, 1, 0]);
    assert_eq!((budget.accum_ms, w.now_ms()), (20, 300));
    assert_eq!(w.now_ms() + budget.accum_ms, frames.iter().sum::<u64>());
    assert_eq!(w.snapshot_of::<BudgetState>(SYS_PULSE).unwrap().1.ticks, 6);
    assert_eq!(w.advance(0).unwrap().ticks, 0);
}

#[test]
fn invalid_config_overflow_bad_wake_and_steady_limits_are_rejected() {
    for (tick_ms, threads) in [(0, 1), (33, 1), (50, 0)] {
        let err = build_world(tick_ms, threads, 10, None).err();
        assert_eq!(err, Some(BuildError::InvalidConfig));
    }
    let mut w = build_world(TICK_MS, 1, 2, None).unwrap();
    w.advance(50).unwrap();
    let before = (w.now_ms(), w.digest());
    assert_eq!(w.advance(u64::MAX), Err(RunError::ClockOverflow));
    assert_eq!((w.now_ms(), w.digest()), before);

    let want = SteadySpan {
        period_ms: SLOW_PERIOD_MS,
        max_cycles: 2,
    };
    assert_eq!(w.steady_span(), Some(want));
    assert!(!w.skip_steady(0) && !w.skip_steady(50) && !w.skip_steady(450));
    assert_eq!((w.now_ms(), w.digest()), before);

    let bad_cmd = RawCmd {
        player: 1,
        op: 9,
        expected_revision: w.revision(SYS_PULSE).unwrap(),
        target: SYS_PULSE.into(),
        payload: vec![1, 2, 3],
    };
    assert!(matches!(w.submit(bad_cmd), Err(CommandError::Rejected(_))));
    assert_eq!((w.now_ms(), w.digest()), before);

    let mut bad_world = build_world(TICK_MS, 1, 2, Some(50)).unwrap();
    let wake_err = bad_world.advance(100).unwrap_err();
    assert_eq!(
        wake_err,
        RunError::InvalidWake {
            system: SYS_PULSE,
            at: 50,
            now: 50
        }
    );
}

#[test]
fn step_size_steady_catchup_and_far_64bit_coord_round_trip_match() {
    let far_a: [Coord; 3] = [1_000_000_000_000, -500_000_000_000, 2_500_000_000_000];
    let far_b: [Coord; 3] = [Coord::MIN + 4096, 64, Coord::MAX - 4096];
    let grid = RegionGrid::default();
    let ra = grid.of_block(BlockPos::new(far_a[0], far_a[1], far_a[2]));
    let rb = grid.of_block(BlockPos::new(far_b[0], far_b[1], far_b[2]));
    assert_ne!(ra, rb);

    let setup = |threads: usize| {
        let mut w = build_world(TICK_MS, threads, 100, None).unwrap();
        set_anchor(&mut w, SYS_PULSE, 1, far_a);
        set_anchor(&mut w, SYS_SLOW, 2, far_b);
        w
    };
    let mut base = setup(1);
    for _ in 0..12 {
        base.step().unwrap();
    }
    let expected = (base.now_ms(), base.digest());

    for (step_ms, threads) in [(100, 1), (300, 1), (600, 1), (100, 2)] {
        let mut w = setup(threads);
        for _ in 0..(600 / step_ms) {
            w.advance(step_ms).unwrap();
        }
        assert_eq!((w.now_ms(), w.digest()), expected);
    }

    let mut caught_up = setup(1);
    assert!(caught_up.skip_steady(600));
    assert_eq!((caught_up.now_ms(), caught_up.digest()), expected);

    let mut store = MemoryStore::default();
    caught_up.save(&mut store).unwrap();
    let mut restored = setup(1);
    restored.load(&mut store).unwrap();
    assert_eq!(restored.digest(), expected.1);
    let snap_p = restored.snapshot_of::<BudgetState>(SYS_PULSE).unwrap().1;
    let snap_s = restored.snapshot_of::<BudgetState>(SYS_SLOW).unwrap().1;
    assert_eq!((snap_p.anchor, snap_s.anchor), (far_a, far_b));
}
