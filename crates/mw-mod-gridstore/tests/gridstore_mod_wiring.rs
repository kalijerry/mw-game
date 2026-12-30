//! 模组层电网储能管线、编解码拒收、步长无关确定性与 64 位远坐标隔离集成测试。

use mw_gridstore::power_monitoring_later::{OutageEvent, OutageReason, OutageRecorder};
use mw_gridstore::{Cabinet, HeadPolicy, Meter, Station, CABINETS};
use mw_mod_gridstore::{
    GridStoreDispatched, GridStoreModule, GridStoreSnapshot, GridStoreSystem, GRIDSTORE_ID,
    MANIFEST,
};
use mw_runtime::{
    BuildError, Builder, Context, Coord, MemoryStore, Module, ModuleSet, RawCmd, Stage, System,
    Wake, World, WorldConfig, Writer,
};

const FAR_X: Coord = 10_000_000_000;
const FAR_Z: Coord = -8_000_000_000;
const DAY_MS: u64 = 86_400_000;

fn world(threads: usize) -> World {
    let cfg = WorldConfig {
        seed: 71,
        tick_ms: 50,
        threads,
    };
    ModuleSet::new().add(GridStoreModule).build(cfg).unwrap()
}

fn send(w: &mut World, op: u64, payload: impl AsRef<[u8]>) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(GRIDSTORE_ID).unwrap();
    let payload = payload.as_ref().to_vec();
    let cmd = RawCmd {
        target: GRIDSTORE_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload,
    };
    w.submit(cmd)
        .map(|r| r.output)
        .map_err(|e| format!("{e:?}"))
}

fn snap(w: &World) -> &GridStoreSnapshot {
    w.snapshot::<GridStoreSnapshot>().unwrap().1
}

#[derive(Clone, Default)]
struct EventLedger(usize, u64, u64);

impl System for EventLedger {
    type Snapshot = (usize, u64, u64);
    fn name(&self) -> &'static str {
        "base:gridstore_ledger"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut hit = false;
        for (_, ev) in ctx.events::<GridStoreDispatched>() {
            self.0 += 1;
            self.1 = self.1.saturating_add(ev.charged_mu);
            self.2 = self.2.saturating_add(ev.discharged_mu);
            hit = true;
        }
        if hit {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> Self::Snapshot {
        (self.0, self.1, self.2)
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

struct LedgerMod;

impl Module for LedgerMod {
    fn id(&self) -> &'static str {
        "base:gridstore_ledger"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(EventLedger::default())
    }
}

#[test]
fn manifest_priority_pipeline_events_and_refresh_reuse() {
    assert_eq!(MANIFEST.id, "gridstore");
    assert_eq!(MANIFEST.domains, &[GRIDSTORE_ID]);
    let mut set = ModuleSet::new();
    set.add(GridStoreModule).add(LedgerMod);
    let mut w = set.build(WorldConfig::default()).unwrap();

    // 1 级单线容量 60：1 号柜优先占满 60，2 号柜与电站本刻分不到余量。
    let setup = [
        "cabinet_add 1 2",
        "cabinet_add 2 2",
        "cabinet_mode 1 60 0",
        "cabinet_mode 2 60 0",
        "pumped_add 10 500 8 recompute",
        "pumped_mode 10 60 0",
        "line_add 1 1 1 1",
    ];
    let mut cap = Vec::new();
    for (i, c) in setup.iter().enumerate() {
        cap = send(&mut w, i as u64 + 1, c).unwrap();
    }
    assert_eq!(u64::from_le_bytes(cap.try_into().unwrap()), 60);
    w.advance(500).unwrap();
    let s = snap(&w).clone();
    assert_eq!(s.cabinets[0].stored_mu, 30_000);
    assert_eq!((s.cabinets[1].stored_mu, s.stations[0].stored_mu), (0, 0));
    assert_eq!((s.total_stored_mu, s.meter_last_power), (30_000, 60));
    let ledger = *w.snapshot::<(usize, u64, u64)>().unwrap().1;
    assert!(ledger.0 > 0 && ledger.1 == s.total_charged_mu && ledger.2 == s.total_discharged_mu);

    // 同一柜同时下达充放电时，放电优先于充电；随后置零水头应进入空闲。
    send(&mut w, 8, "cabinet_mode 1 90 20").unwrap();
    w.advance(500).unwrap();
    let after = snap(&w).clone();
    assert_eq!(after.cabinets[0].stored_mu, 20_000);
    assert_eq!(after.cabinets[1].stored_mu, 20_000);
    assert_eq!(after.total_discharged_mu, 10_000);
    for (i, c) in [
        "cabinet_mode 1 0 0",
        "cabinet_mode 2 0 0",
        "pumped_head 10 0",
    ]
    .iter()
    .enumerate()
    {
        send(&mut w, i as u64 + 9, c).unwrap();
    }
    assert_eq!(w.step().unwrap().systems_run, 2);
    assert_eq!(w.step().unwrap().systems_run, 1);

    // 复用非空缓冲调用 refresh_snapshot，须与全新 snapshot 逐字段一致。
    let mut sys = GridStoreSystem::empty();
    for c in [
        "cabinet_add 5 3",
        "pumped_add 9 400 6 bookkeep",
        "line_add 2 2 2 2",
    ] {
        sys.command(0, c.as_bytes()).unwrap();
    }
    let mut reused = after;
    sys.refresh_snapshot(&mut reused);
    assert_eq!(reused, sys.snapshot());
    assert_eq!((reused.cabinet_count, reused.pumped_count), (1, 1));
    assert_eq!((reused.line_count, reused.line_capacity_sum), (1, 480));
}

#[test]
fn codec_roundtrip_corruption_truncation_and_command_rejection() {
    let mut sys = GridStoreSystem::empty();
    for c in [
        "cabinet_add 1 1",
        "cabinet_add 2 3",
        "cabinet_mode 1 25 0",
        "pumped_add 3 600 10 recompute",
        "pumped_add 4 800 12 bookkeep",
        "pumped_broken 4 1",
        "line_add 1 2 2 1",
        "line_add 2 3 1 3",
    ] {
        sys.command(0, c.as_bytes()).unwrap();
    }
    let (ver, saved) = (sys.version(), sys.save());
    let restored = sys.restore(ver, &saved).unwrap();
    assert_eq!(
        (restored.save(), restored.snapshot()),
        (saved.clone(), sys.snapshot())
    );
    assert!(sys.restore(ver, &[]).is_err() && sys.restore(ver + 1, &saved).is_err());
    for cut in [1, 8, 24, saved.len() / 2, saved.len() - 1] {
        assert!(sys.restore(ver, &saved[..cut]).is_err());
    }
    let mut trailing = saved;
    trailing.push(0xAA);
    assert!(sys.restore(ver, &trailing).is_err());

    let (meter, cab) = (Meter::new().encode(), Cabinet::new(CABINETS[0]).encode());
    let sta = Station::new(500, 10, HeadPolicy::Recompute).encode();
    let hdr = |dirty: u32| {
        let mut w = Writer::new();
        w.u64(0).u64(0).u64(0).u32(dirty).bytes(&meter);
        w
    };
    let mut w = hdr(2);
    w.u32(0).u32(0).u32(0);
    assert!(sys.restore(ver, &w.finish()).is_err());
    let mut w = hdr(0);
    w.u32(1)
        .u32(1)
        .u32(4)
        .bytes(&cab)
        .u64(0)
        .u64(0)
        .u32(0)
        .u32(0);
    assert!(sys.restore(ver, &w.finish()).is_err());
    for (broken, pol) in [(2u32, 0u32), (0, 2)] {
        let mut w = hdr(0);
        w.u32(0).u32(1).u32(1).u32(10).u32(broken).u32(pol);
        w.bytes(&sta).u64(0).u64(0).u32(0);
        assert!(sys.restore(ver, &w.finish()).is_err());
    }
    for (tier, count, seg) in [(1u32, 1u32, 2u32), (2, 3, 1)] {
        let mut w = hdr(0);
        w.u32(0).u32(0).u32(1).u32(1).u32(tier).u32(count).u32(seg);
        assert!(sys.restore(ver, &w.finish()).is_err());
    }

    let mut w = world(1);
    assert!(send(&mut w, 1, [0xFFu8, 0xFE]).is_err());
    for (i, c) in [
        "cabinet_add 1 1 extra",
        "pumped_add 1 0 10 recompute",
        "pumped_add 1 100 0 bookkeep",
        "pumped_add 1 100 10 bad_policy",
        "cabinet_mode 9 10 0",
    ]
    .iter()
    .enumerate()
    {
        assert!(send(&mut w, i as u64 + 2, c).is_err());
    }
    send(&mut w, 7, "pumped_add 1 100 10 bookkeep").unwrap();
    assert!(send(&mut w, 8, "pumped_broken 1 2").is_err());
}

fn run_chunked(chunks: &[u64], threads: usize) -> (u64, GridStoreSnapshot) {
    let mut w = world(threads);
    let cmds = [
        "cabinet_add 1 2",
        "cabinet_mode 1 70 0",
        "pumped_add 2 800 9 bookkeep",
        "pumped_mode 2 50 0",
        "line_add 1 2 1 2",
    ];
    for (i, c) in cmds.iter().enumerate() {
        send(&mut w, i as u64 + 1, c).unwrap();
    }
    for &dt in chunks {
        w.advance(dt).unwrap();
    }
    (w.digest(), snap(&w).clone())
}

#[test]
fn step_size_determinism_and_far_coord_isolation() {
    let base = run_chunked(&[1_000], 1);
    assert_eq!(run_chunked(&[50; 20], 2), base);
    assert_eq!(run_chunked(&[37, 113, 211, 139, 500], 4), base);

    let mut w = world(1);
    send(&mut w, 1, "cabinet_add 1 2").unwrap();
    send(&mut w, 2, "cabinet_mode 1 60 0").unwrap();
    w.advance(400).unwrap();
    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    let mut resumed = world(4);
    resumed.load(&mut save).unwrap();
    assert_eq!(snap(&resumed), snap(&w));
    w.advance(600).unwrap();
    for dt in [17, 183, 400] {
        resumed.advance(dt).unwrap();
    }
    assert_eq!((snap(&resumed), resumed.digest()), (snap(&w), w.digest()));

    // 远坐标 64 位隔离：远端停电记录与原点记录互不截断、互不串位。
    assert_eq!(std::mem::size_of::<Coord>(), 8);
    let mut rec = OutageRecorder::new();
    let (origin, far_a, far_b) = (
        [0 as Coord, 64, 0],
        [FAR_X, 64, FAR_Z],
        [-FAR_X, -64, FAR_Z],
    );
    for (at_ms, pos, reason) in [
        (1_000, origin, OutageReason::Paused),
        (DAY_MS, far_a, OutageReason::Blackout),
        (DAY_MS + 500, far_b, OutageReason::Paused),
    ] {
        rec.record(OutageEvent { at_ms, pos, reason });
    }
    let now = DAY_MS + 1_000;
    assert_eq!(rec.locate(now, 0), Some(far_b));
    assert_eq!(rec.locate(now, 1), Some(far_a));
    assert_eq!(rec.locate(now, 2), None);
}
