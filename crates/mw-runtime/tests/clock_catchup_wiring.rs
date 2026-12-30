//! 运行时多级时钟、追赶、稳态跳过、暂停恢复、非法/溢出拒收与 64 位坐标确定性接线测试。

use mw_runtime::local::{Hook, Interval, LocalState, LocalWorld};
use mw_runtime::{
    put3, take3, BuildError, Builder, Context, Coord, MemoryStore, Module, ModuleSet, RawCmd,
    RunError, Stage, StateStore, SteadyContext, SteadySpan, System, Wake, World, WorldConfig,
};
use std::time::Duration;

const FAR: [Coord; 3] = [9_000_000_000_123, -4_500_000_000_456, 7_200_000_000_789];
const NEG: [Coord; 3] = [-8_100_000_000_777, 1_234_567_890_000, -9_876_543_210_321];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snap(u64, [Coord; 3], bool);

#[derive(Clone)]
struct Clk {
    name: &'static str,
    period: u64,
    sub: Option<u64>,
    cycles: u64,
    abort: bool,
    bad: Option<u64>,
    paused: bool,
    ticks: u64,
    pos: [Coord; 3],
}

impl Clk {
    fn new(name: &'static str, period: u64, cycles: u64, pos: [Coord; 3]) -> Self {
        Self {
            name,
            period,
            sub: None,
            cycles,
            abort: false,
            bad: None,
            paused: false,
            ticks: 0,
            pos,
        }
    }
}

impl System for Clk {
    type Snapshot = Snap;
    fn name(&self) -> &'static str {
        self.name
    }
    fn first_wake(&self) -> Wake {
        if self.paused {
            Wake::Idle
        } else {
            self.sub.map_or(Wake::EveryTick, Wake::At)
        }
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if let Some(at) = self.bad {
            return Wake::At(at);
        }
        self.ticks += 1;
        ctx.changed();
        if self.paused {
            Wake::Idle
        } else {
            self.sub
                .map_or(Wake::EveryTick, |s| Wake::At(ctx.now_ms() + s))
        }
    }
    fn steady_span(&self, ctx: &SteadyContext<'_>) -> Option<SteadySpan> {
        let ok = !self.paused
            && self.sub.is_none()
            && self.bad.is_none()
            && ctx.now_ms() % ctx.tick_ms() == 0;
        ok.then_some(SteadySpan {
            period_ms: self.period,
            max_cycles: self.cycles,
        })
    }
    fn steady_after(&self, ctx: &SteadyContext<'_>, ms: u64) -> Option<Self> {
        (!self.abort).then(|| Self {
            ticks: self.ticks + ms / ctx.tick_ms(),
            ..self.clone()
        })
    }
    fn command(&mut self, _: u64, p: &[u8]) -> Result<Vec<u8>, String> {
        self.paused = match p {
            b"pause" => true,
            b"resume" => false,
            _ => return Err("unknown cmd".into()),
        };
        Ok(vec![u8::from(self.paused)])
    }
    fn wake_after_command(&self, now: u64) -> Option<Wake> {
        Some(if self.paused {
            Wake::Idle
        } else {
            Wake::At(now + self.period)
        })
    }
    fn snapshot(&self) -> Snap {
        Snap(self.ticks, self.pos, self.paused)
    }
    fn save(&self) -> Vec<u8> {
        let mut out = self.ticks.to_le_bytes().to_vec();
        put3(&mut out, self.pos);
        out.push(u8::from(self.paused));
        out
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        if b.len() < 9 {
            return Err("bad len".into());
        }
        let ticks = u64::from_le_bytes(b[0..8].try_into().unwrap());
        let mut rest = &b[8..];
        let pos = take3(&mut rest).map_err(|_| "bad coord")?;
        if rest.len() != 1 {
            return Err("bad tail".into());
        }
        Ok(Self {
            ticks,
            pos,
            paused: rest[0] != 0,
            ..self.clone()
        })
    }
}

struct Pack(Vec<Clk>);
impl Module for Pack {
    fn id(&self) -> &'static str {
        "base:clock"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        self.0.iter().try_for_each(|s| b.system(s.clone()))
    }
}
fn world(s: Vec<Clk>, threads: usize) -> World {
    let mut m = ModuleSet::new();
    m.add(Pack(s));
    let cfg = WorldConfig {
        tick_ms: 50,
        threads,
        seed: 42,
    };
    m.build(cfg).unwrap()
}
fn snap<'a>(w: &'a World, name: &str) -> &'a Snap {
    w.snapshot_of::<Snap>(name).unwrap().1
}
fn cmd(t: &str, op: u64, expected_revision: u64, p: &[u8]) -> RawCmd {
    RawCmd {
        target: t.into(),
        player: 1,
        op,
        expected_revision,
        payload: p.to_vec(),
    }
}

#[derive(Default)]
struct Bench(u64, u64, [Coord; 3]);
fn sim(s: &mut Bench, _: &mut (), iv: Interval) -> bool {
    s.0 += iv.to - iv.from;
    iv.to > iv.from
}
fn post(s: &mut Bench, _: &mut (), iv: Interval) -> bool {
    s.1 += iv.to - iv.from;
    iv.to > iv.from
}
impl LocalState for Bench {
    type Frame<'a> = ();
    type View = (u64, u64, [Coord; 3]);
    fn hooks() -> Vec<Hook<Self>> {
        vec![
            Hook("base:sim", Stage::Sim, sim),
            Hook("base:post", Stage::PostSim, post),
        ]
    }
    fn command(&mut self, _: &RawCmd, _: u64) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn view(&self, _: u64) -> Self::View {
        (self.0, self.1, self.2)
    }
    fn save_domains(&mut self, _: &mut dyn StateStore) -> Vec<String> {
        vec![]
    }
}

#[test]
fn steady_skip_lcm_rejections_and_atomic_abort() {
    let mk = || {
        world(
            vec![
                Clk::new("base:a", 50, 10, FAR),
                Clk::new("base:b", 100, 4, NEG),
            ],
            1,
        )
    };
    let (mut sk, mut st) = (mk(), mk());
    sk.step().unwrap();
    st.step().unwrap();
    let sp = sk.steady_span().unwrap();
    assert_eq!((sp.period_ms, sp.max_cycles), (100, 4));
    assert!(!sk.skip_steady(0) && !sk.skip_steady(50) && !sk.skip_steady(500));
    assert_eq!((sk.now_ms(), sk.revision("base:a")), (50, Some(1)));
    assert!(sk.skip_steady(300));
    st.advance(300).unwrap();
    assert_eq!((sk.now_ms(), sk.digest()), (350, st.digest()));
    assert_eq!((snap(&sk, "base:a").1, snap(&sk, "base:a").0), (FAR, 7));

    let ab = Clk {
        abort: true,
        ..Clk::new("base:ab", 50, 5, FAR)
    };
    let mut w_ab = world(vec![ab], 1);
    w_ab.step().unwrap();
    assert!(!w_ab.skip_steady(100));
    assert_eq!((w_ab.now_ms(), w_ab.revision("base:ab")), (50, Some(1)));

    let tm = Clk {
        sub: Some(220),
        ..Clk::new("base:tm", 50, 10, NEG)
    };
    let mut w_cap = world(vec![Clk::new("base:m", 50, 10, FAR), tm], 1);
    w_cap.step().unwrap();
    let cap = w_cap.steady_span().unwrap();
    assert!(cap.period_ms * cap.max_cycles < 220);
}

#[test]
fn multi_tier_catchup_pause_resume_and_errors() {
    let mut sub = Clk::new("base:sub", 25, 1, FAR);
    sub.sub = Some(25);
    let mut w = world(vec![sub, Clk::new("base:p", 50, 1, NEG)], 2);
    w.submit(cmd("base:p", 1, 0, b"pause")).unwrap();
    w.advance(200).unwrap();
    assert_eq!((snap(&w, "base:sub").0, snap(&w, "base:p").0), (8, 0));
    w.submit(cmd("base:p", 2, 1, b"resume")).unwrap();
    assert_eq!(w.next_wake_ms(), Some(225));
    w.advance(100).unwrap();
    assert_eq!((snap(&w, "base:p").0, w.now_ms()), (2, 300));
    assert_eq!(w.advance(u64::MAX), Err(RunError::ClockOverflow));
    let mut bad = Clk::new("base:bad", 50, 1, FAR);
    bad.bad = Some(50);
    let exp = RunError::InvalidWake {
        system: "base:bad",
        at: 50,
        now: 50,
    };
    assert_eq!(world(vec![bad], 1).step(), Err(exp));
}

#[test]
fn step_thread_determinism_local_subms_and_coord_roundtrip() {
    let mk = |t| {
        let mut fast = Clk::new("base:f", 13, 1, FAR);
        fast.sub = Some(13);
        world(vec![fast, Clk::new("base:t", 50, 20, NEG)], t)
    };
    let (mut w1, mut w2, mut w3) = (mk(1), mk(4), mk(4));
    for _ in 0..10 {
        w1.step().unwrap();
    }
    w2.advance(500).unwrap();
    for c in [13_u64, 37, 100, 17, 83, 250] {
        w3.advance(c).unwrap();
    }
    assert_eq!((w1.digest(), w2.digest()), (w2.digest(), w3.digest()));
    let mut store = MemoryStore::default();
    w2.save(&mut store).unwrap();
    let mut loaded = mk(1);
    loaded.load(&mut store).unwrap();
    assert_eq!(loaded.digest(), w2.digest());
    assert_eq!(snap(&loaded, "base:f").1, FAR);
    assert_eq!(snap(&loaded, "base:t").1, NEG);

    let mut lw = LocalWorld::new(Bench(0, 0, FAR), 0).unwrap();
    assert!(lw.disable("x").is_err() && !lw.set_remainder_ns(1_000_000));
    assert!(lw.set_remainder_ns(250_000));
    let iv = lw.preview_interval(Duration::from_nanos(900_000));
    assert_eq!((iv.from, iv.to), (0, 1));
    lw.advance(Duration::from_nanos(900_000), &mut ());
    assert_eq!((lw.now_ms(), lw.remainder_ns()), (1, 150_000));
    lw.advance_where(Duration::from_millis(5), &mut (), |id, _| id == "base:sim");
    assert_eq!(
        (lw.snapshot(), lw.revision("base:post")),
        ((6, 1, FAR), Some(1))
    );
    lw.disable("base:post").unwrap();
    assert_eq!(lw.enabled_modules(), vec!["base:sim"]);
    lw.advance(Duration::from_millis(4), &mut ());
    assert_eq!(lw.snapshot(), (10, 1, FAR));
}
