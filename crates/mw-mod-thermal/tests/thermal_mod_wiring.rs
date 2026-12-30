//! 热工模组层管线/分片刷新联动、编解码校验、步长无关确定性及 64 位坐标隔离集成测试。

use mw_mod_thermal::{
    cluster_region, ShardedThermalSystem, ThermalGenerated, ThermalModule, ThermalSnapshot,
    ThermalSystem, TurbineLimit, MANIFEST, THERMAL_ID,
};
use mw_runtime::profile::WorldProfile;
use mw_runtime::{
    BuildError, Builder, Context, Coord, MemoryStore, Module, ModuleSet, RawCmd, Reader, RegionId,
    Stage, System, Wake, World, WorldConfig, Writer,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

fn send_raw(w: &mut World, op: u64, rev: u64, payload: &[u8]) -> Result<u64, String> {
    let cmd = RawCmd {
        target: THERMAL_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.to_vec(),
    };
    w.submit(cmd)
        .map(|r| r.revision)
        .map_err(|e| format!("{e:?}"))
}

fn exec(w: &mut World, op: &mut u64, text: &str) {
    *op += 1;
    let rev = w.revision(THERMAL_ID).unwrap();
    send_raw(w, *op, rev, text.as_bytes()).unwrap();
}

fn snap(w: &World) -> &ThermalSnapshot {
    w.snapshot::<ThermalSnapshot>().unwrap().1
}

#[derive(Clone, Default)]
struct Tap(Arc<Mutex<Vec<ThermalGenerated>>>);

impl System for Tap {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:thermal_wiring_tap"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut g = self.0.lock().unwrap();
        let n = g.len();
        g.extend(ctx.events::<ThermalGenerated>().map(|(_, e)| *e));
        if g.len() > n {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(self.clone())
    }
}

impl Module for Tap {
    fn id(&self) -> &'static str {
        "base:thermal_wiring_tap"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.clone())
    }
}

fn build_world(sharded: bool, tick_ms: u32, threads: usize, tap: Option<Tap>) -> World {
    let profile = &[WorldProfile::stable(), WorldProfile::test()][usize::from(sharded)];
    let configured = ThermalModule::for_profile(profile);
    assert_eq!(configured.is_sharded(), sharded);
    let mut set = ModuleSet::new();
    set.add(configured);
    if let Some(t) = tap {
        set.add(t);
    }
    let cfg = WorldConfig {
        seed: 73,
        tick_ms,
        threads,
    };
    set.build(cfg).unwrap()
}

fn setup_pipeline(w: &mut World, op: &mut u64) {
    let lines = [
        "boiler_add 1 2 3000 160 160",
        "fuel_add 1 coal 8",
        "boiler_add 32 1 1200 80 80",
        "fuel_add 32 coke 4",
        "turbine_add 17 iron 1 200 110 200",
        "turbine_add 48 steel 32 180 90 180",
        "turbine_add 64 iron none 150 80 150",
        "generator_add 18 liquid 40",
        "generator_fuel 18 refined_fuel 2",
        "solar_add 3 25",
        "wind_add 35 12 20 15",
        "river_add 50 150 6",
    ];
    for line in lines {
        exec(w, op, line);
    }
}

#[test]
fn manifest_and_sharded_refresh_pipeline_wiring() {
    assert_eq!(MANIFEST.id, "thermal");
    assert_eq!(MANIFEST.namespaces, &["thermal"]);
    assert_eq!(MANIFEST.domains, &[THERMAL_ID]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let tap = Tap::default();
    let mut w = build_world(true, 50, 2, Some(tap.clone()));
    let mut op = 0;
    setup_pipeline(&mut w, &mut op);
    w.advance(12_000).unwrap();

    let live = snap(&w).clone();
    assert_eq!((live.boiler_count, live.turbine_count), (2, 3));
    assert_eq!(live.renewable_count, 3);
    assert!(live.total_steam_ml > 0 && live.total_energy_mu > 0);
    let unbound = live.turbines.iter().find(|t| t.id == 64).unwrap();
    assert_eq!((unbound.boiler_id, unbound.steam_tank_ml), (None, 0));
    assert_eq!(unbound.last_limit, TurbineLimit::Steam);

    let evs = tap.0.lock().unwrap();
    assert!(evs.iter().any(|e| e.kind == 0 && e.id == 17));
    assert!(evs.iter().any(|e| e.kind == 0 && e.id == 48));
    assert!(evs.iter().any(|e| e.kind == 4 && e.id == 18));
    assert!(!evs.iter().any(|e| e.id == 64));
    drop(evs);

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut reloaded = build_world(false, 50, 1, None);
    reloaded.load(&mut store).unwrap();
    assert_eq!(live, *snap(&reloaded));

    let mut sys = ThermalSystem::empty();
    sys.command(0, b"boiler_add 1 1 500 20 20").unwrap();
    sys.command(0, b"fuel_add 1 firewood 3").unwrap();
    let saved = sys.save();
    let mut sharded = ShardedThermalSystem::empty().restore(1, &saved).unwrap();
    let mut refreshed = ThermalSnapshot::default();
    sharded.refresh_snapshot(&mut refreshed);
    assert_eq!(refreshed, sharded.snapshot());
    assert_eq!(sharded.inner().save(), saved);
}

#[test]
fn command_rejection_leaves_state_and_revision_unchanged() {
    let mut w = build_world(false, 50, 1, None);
    let mut op = 0;
    for s in ["boiler_add 1 1 600 40 40", "solar_add 2 10"] {
        exec(&mut w, &mut op, s);
    }
    exec(&mut w, &mut op, "generator_add 3 liquid 20");
    let (rev, digest) = (w.revision(THERMAL_ID).unwrap(), w.digest());
    for payload in [
        b"\xff\xfe".as_slice(),
        b"solar_add 9 10 99",
        b"boiler_add 1 1 600 40 40",
        b"boiler_add 4 0 600 40 40",
        b"boiler_add 4 1 0 40 40",
        b"fuel_add 1 coal 0",
        b"fuel_add 99 coal 1",
        b"turbine_add 5 iron 99 100 50 100",
        b"rotor_swap 99 steel",
        b"solar_add 2 5",
        b"solar_add 6 0",
        b"river_add 7 0 4",
        b"river_add 7 100 10",
        b"generator_add 8 nuclear 10",
        b"generator_fuel 2 refined_fuel 1",
        b"generator_fuel 3 refined_fuel 0",
        b"wind_add 10 0 5 0",
    ] {
        op += 1;
        assert!(send_raw(&mut w, op, rev, payload).is_err(), "{payload:?}");
    }
    assert_eq!((w.revision(THERMAL_ID).unwrap(), w.digest()), (rev, digest));
}

#[test]
fn codec_roundtrip_and_corrupt_truncated_invalid_payloads() {
    let mut sys = ThermalSystem::empty();
    for line in [
        b"boiler_add 1 2 2000 100 100".as_slice(),
        b"fuel_add 1 coal 5",
        b"turbine_add 2 iron 1 200 100 200",
        b"turbine_add 3 steel none 100 50 100",
        b"solar_add 4 15",
        b"wind_add 5 11 18 7",
        b"river_add 6 125 3",
        b"generator_add 7 liquid 30",
        b"generator_fuel 7 light_oil 2",
    ] {
        sys.command(0, line).unwrap();
    }
    let bytes = sys.save();
    assert_eq!(sys.restore(1, &bytes).unwrap().save(), bytes);
    let srt = ShardedThermalSystem::empty().restore(1, &bytes).unwrap();
    assert_eq!(srt.save(), bytes);
    for v in [0, 2, u32::MAX] {
        assert!(sys.restore(v, &bytes).is_err());
    }
    for cut in [0, 4, 16, bytes.len() / 2, bytes.len() - 1] {
        assert!(sys.restore(1, &bytes[..cut]).is_err(), "cut={cut}");
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(sys.restore(1, &extra).is_err());
    let mut bad_dirty = bytes.clone();
    bad_dirty[24..28].copy_from_slice(&2u32.to_le_bytes());
    assert!(sys.restore(1, &bad_dirty).is_err());

    let mut r = Reader::new(&bytes);
    let hdr = (r.u64().unwrap(), r.u64().unwrap(), r.u64().unwrap());
    let dirty = r.u32().unwrap();
    let base = || {
        let mut w = Writer::new();
        w.u64(hdr.0).u64(hdr.1).u64(hdr.2).u32(dirty).u32(0).u32(0);
        w
    };
    let (mut bad_u, mut bad_w, mut bad_r) = (base(), base(), base());
    bad_u.u32(1).u32(6).u32(4);
    bad_w.u32(1).u32(9).u32(1).u64(10).u32(0).u32(101).u64(0);
    bad_r.u32(1).u32(9).u32(2).u64(100).u32(10).u64(0);
    for payload in [bad_u.finish(), bad_w.finish(), bad_r.finish()] {
        assert!(sys.restore(1, &payload).is_err());
    }
}

#[test]
fn step_size_independent_determinism_and_far_coord_isolation() {
    let run = |sharded: bool, tick_ms: u32, threads: usize, chunks: &[u64]| {
        let mut w = build_world(sharded, tick_ms, threads, None);
        let mut op = 0;
        setup_pipeline(&mut w, &mut op);
        for &dt in chunks {
            w.advance(dt).unwrap();
        }
        (w.digest(), snap(&w).clone())
    };
    let single = run(false, 50, 1, &[10_000]);
    let irregular = [1, 13, 37, 49, 50, 99, 101, 250, 1_000, 3_400, 5_000];
    assert_eq!(run(false, 50, 1, &irregular), single);
    assert_eq!(run(false, 25, 1, &irregular), single);
    assert_eq!(run(true, 50, 4, &irregular), single);
    assert_eq!(run(true, 25, 4, &[10_000]), single);

    let (origin, edge, next) = (cluster_region(0), cluster_region(15), cluster_region(16));
    let far_id = cluster_region(u32::MAX);
    assert_eq!(origin, edge);
    assert_eq!(next.x - origin.x, 1);
    assert_eq!((far_id.x, far_id.z), ((u32::MAX / 16) as Coord, 0));
    let far_pos = RegionId {
        x: (1_i64 << 40) + 7,
        z: -(1_i64 << 39) - 3,
    };
    let map = BTreeMap::from([(origin, 1u8), (far_id, 2), (far_pos, 3)]);
    assert_eq!((map.len(), map[&far_pos]), (3, 3));

    let mut w = build_world(true, 50, 2, None);
    let (mut op, far_b, far_t) = (0, u32::MAX - 1, u32::MAX);
    for line in [
        "boiler_add 1 1 800 50 50".to_owned(),
        "fuel_add 1 coal 4".to_owned(),
        "turbine_add 2 iron 1 100 60 100".to_owned(),
        format!("boiler_add {far_b} 1 800 50 50"),
        format!("turbine_add {far_t} iron {far_b} 100 60 100"),
    ] {
        exec(&mut w, &mut op, &line);
    }
    w.advance(3_000).unwrap();
    let s = snap(&w);
    let b_origin = s.boilers.iter().find(|b| b.id == 1).unwrap();
    let b_far = s.boilers.iter().find(|b| b.id == far_b).unwrap();
    assert!(b_origin.heat_permille > 0);
    assert_eq!((b_far.heat_permille, b_far.steam_ml), (0, 0));
    assert_eq!(s.turbines.iter().find(|t| t.id == far_t).unwrap().run_ms, 0);
}
