//! 研究模组接线集成测试：节点联动、算力投喂、空闲/刷新、编解码校验、步长确定性与远坐标隔离。

use mw_mod_research::{
    ResearchModule, ResearchSnapshot, ResearchSystem, ResearchUnlocked, Wanted, RESEARCH_ID,
};
use mw_runtime::{
    BuildError, Builder, Coord, MemoryStore, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

const WIRING_GRAPH: &str = "graph_load \
    alpha|基础工装|100|-|-|r_alpha,place.mk1|0;\
    beta|中阶精炼|200|sample_x|alpha|r_beta,place.mk2|2";

fn cfg(seed: u64, tick_ms: u32) -> WorldConfig {
    WorldConfig {
        seed,
        tick_ms,
        threads: 1,
    }
}
fn cmd(w: &World, op: u64, text: &str) -> RawCmd {
    RawCmd {
        target: RESEARCH_ID.into(),
        player: 1,
        op,
        expected_revision: w.revision(RESEARCH_ID).unwrap(),
        payload: text.as_bytes().to_vec(),
    }
}
fn snap(w: &World) -> &ResearchSnapshot {
    w.snapshot::<ResearchSnapshot>().unwrap().1
}
fn build_world(tick_ms: u32) -> World {
    let mut set = ModuleSet::new();
    set.add(ResearchModule);
    set.build(cfg(73, tick_ms)).unwrap()
}
fn restored_snapshot(w: &mut World, tick_ms: u32) -> ResearchSnapshot {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut fresh = build_world(tick_ms);
    fresh.load(&mut store).unwrap();
    snap(&fresh).clone()
}

#[derive(Clone, Default)]
struct UnlockRecorder(Arc<Mutex<Vec<ResearchUnlocked>>>);

impl System for UnlockRecorder {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:wiring_unlock_recorder"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut mw_runtime::Context<'_>) -> Wake {
        let mut guard = self.0.lock().unwrap();
        let before = guard.len();
        for (_, ev) in ctx.events::<ResearchUnlocked>() {
            guard.push(ev.clone());
        }
        let changed = guard.len() > before;
        drop(guard);
        if changed {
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
        Ok(Self::default())
    }
}

struct RecorderModule(UnlockRecorder);
impl Module for RecorderModule {
    fn id(&self) -> &'static str {
        "base:wiring_unlock_recorder"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

#[test]
fn compute_feed_wanted_locked_places_cancel_and_refresh() {
    let recorder = UnlockRecorder::default();
    let mut set = ModuleSet::new();
    set.add(ResearchModule)
        .add(RecorderModule(recorder.clone()));
    let mut w = set.build(cfg(73, 50)).unwrap();

    w.submit(cmd(&w, 1, WIRING_GRAPH)).unwrap();
    w.submit(cmd(&w, 2, "tier_set 2")).unwrap();
    w.submit(cmd(&w, 3, "enqueue 1 alpha")).unwrap();
    w.step().unwrap();

    let initial = snap(&w);
    assert_eq!(initial.active_names, vec![("基础工装".to_owned(), 100)]);
    assert_eq!(initial.locked_places, vec!["mk1", "mk2"]);
    assert!(initial.wanted.is_empty());

    // 取消后进入空闲态，再次投入算力不会推进不存在的任务。
    w.submit(cmd(&w, 4, "cancel 1")).unwrap();
    w.submit(cmd(&w, 5, "compute_feed 100")).unwrap();
    w.step().unwrap();
    assert!(snap(&w).active_jobs.is_empty());
    assert!(snap(&w).done.is_empty());
    assert!(recorder.0.lock().unwrap().is_empty());

    // 重新入队后通过 compute_feed 直接完成，并在下一刻释放解锁事件。
    w.submit(cmd(&w, 6, "enqueue 1 alpha")).unwrap();
    w.submit(cmd(&w, 7, "compute_feed 100")).unwrap();
    w.step().unwrap();

    let mid = snap(&w);
    assert_eq!(mid.done, vec!["alpha"]);
    assert_eq!(mid.done_names, vec!["基础工装"]);
    assert_eq!(mid.locked_places, vec!["mk2"]);
    assert_eq!(
        mid.wanted,
        vec![Wanted {
            research: "beta".to_owned(),
            name: "中阶精炼".to_owned(),
            sample: "sample_x".to_owned(),
            bench: 2,
            tier: 2,
        }]
    );
    assert_eq!(
        *recorder.0.lock().unwrap(),
        vec![ResearchUnlocked {
            research_id: "alpha".to_owned(),
            unlocks: vec!["place.mk1".to_owned(), "r_alpha".to_owned()],
        }]
    );

    // 缺样品入队被拒且不污染快照；补料并投喂算力后刷新与存档重建一致。
    assert!(w.submit(cmd(&w, 8, "enqueue 2 beta")).is_err());
    w.submit(cmd(&w, 9, "material_add sample_x 1")).unwrap();
    w.submit(cmd(&w, 10, "enqueue 2 beta")).unwrap();
    w.submit(cmd(&w, 11, "compute_feed 60")).unwrap();
    w.step().unwrap();
    assert_eq!(snap(&w).active_jobs[0].progress_milli, 60_000);
    assert_eq!(snap(&w).clone(), restored_snapshot(&mut w, 50));

    w.submit(cmd(&w, 12, "compute_feed 140")).unwrap();
    w.step().unwrap();
    let final_snap = snap(&w);
    assert_eq!(final_snap.done, vec!["alpha", "beta"]);
    assert!(final_snap.locked_places.is_empty());
    assert!(final_snap.active_jobs.is_empty());
    assert_eq!(final_snap.clone(), restored_snapshot(&mut w, 50));

    // 无活跃任务且无脏标记时再次步进，研究系统保持空闲唤醒。
    w.step().unwrap();
    assert_eq!(snap(&w).clone(), restored_snapshot(&mut w, 50));
}

fn build_encoded_state() -> (ResearchSystem, Vec<u8>) {
    let mut sys = ResearchSystem::empty();
    let far_x: Coord = (1_i64 << 42) + 17;
    let far_z: Coord = -(1_i64 << 43) - 9;
    let place = format!("place {far_x} 64 {far_z}");
    for payload in [
        WIRING_GRAPH,
        "compute_set 100",
        "tier_set 2",
        "material_add sample_x 2",
        "enqueue 1 alpha",
        "bench_sample 1 0",
        &place,
    ] {
        sys.command(0, payload.as_bytes()).unwrap();
    }
    let saved = sys.save();
    (sys, saved)
}

fn find_field_offsets(bytes: &[u8]) -> (usize, usize, usize) {
    let mut r = mw_runtime::Reader::new(bytes);
    let now = r.u64().unwrap();
    let graph = r.str().unwrap();
    let lab = r.bytes().unwrap();
    let compute = r.u64().unwrap();
    let mut prefix = mw_runtime::Writer::new();
    prefix.u64(now).str(graph).bytes(lab).u64(compute);
    let tier_off = prefix.finish().len();
    let dirty_off = tier_off + 4;
    let sample_off = dirty_off + 4 + 4 + 4;
    (tier_off, dirty_off, sample_off)
}

#[test]
fn codec_roundtrip_and_rejects_corrupted_truncated_or_invalid_payloads() {
    let (sys, saved) = build_encoded_state();
    let restored = sys.restore(sys.version(), &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert_eq!(restored.snapshot(), sys.snapshot());

    // 版本不匹配拒收。
    assert!(sys.restore(sys.version() + 1, &saved).is_err());

    // 截断载荷拒收。
    for cut in [0, 1, 8, saved.len() / 2, saved.len() - 1] {
        assert!(sys.restore(sys.version(), &saved[..cut]).is_err());
    }

    // 多余尾部字节拒收。
    let mut trailing = saved.clone();
    trailing.push(0xAA);
    assert!(sys.restore(sys.version(), &trailing).is_err());

    // 精准篡改 power_tier / dirty / sample_present 字段均拒收。
    let (tier_off, dirty_off, sample_off) = find_field_offsets(&saved);
    for (off, bad_val) in [(tier_off, 8u32), (dirty_off, 2u32), (sample_off, 2u32)] {
        let mut tampered = saved.clone();
        tampered[off..off + 4].copy_from_slice(&bad_val.to_le_bytes());
        assert!(sys.restore(sys.version(), &tampered).is_err());
    }

    // 非法 UTF-8 与非法命令载荷拒收。
    let mut sys_mut = ResearchSystem::empty();
    assert!(sys_mut.command(0, &[0xFF, 0xFE]).is_err());
    assert!(sys_mut.command(0, b"place 1 2").is_err());
    assert!(sys_mut.command(0, b"bench_sample 1 2").is_err());
    assert!(sys_mut.command(0, b"gate_check press 1 1 1 2 1 2").is_err());
}

fn drive_with_step(tick_ms: u32, chunk_ms: u64) -> (u64, ResearchSnapshot) {
    let mut w = build_world(tick_ms);
    w.submit(cmd(&w, 1, WIRING_GRAPH)).unwrap();
    w.submit(cmd(&w, 2, "compute_set 50")).unwrap();
    w.submit(cmd(&w, 3, "tier_set 2")).unwrap();
    w.submit(cmd(&w, 4, "material_add sample_x 1")).unwrap();
    w.submit(cmd(&w, 5, "enqueue 1 alpha")).unwrap();
    let mut elapsed = 0_u64;
    while elapsed < 2_000 {
        let step = chunk_ms.min(2_000 - elapsed);
        w.advance(step).unwrap();
        elapsed += step;
    }
    w.submit(cmd(&w, 6, "enqueue 2 beta")).unwrap();
    w.advance(1_500).unwrap();
    (w.digest(), snap(&w).clone())
}

#[test]
fn step_size_independence_and_far_coord_terminal_isolation() {
    let (d_ref, s_ref) = drive_with_step(50, 2_000);
    for (tick_ms, chunk_ms) in [(25, 25), (50, 50), (100, 100), (50, 350)] {
        let (d, s) = drive_with_step(tick_ms, chunk_ms);
        assert_eq!(s, s_ref, "tick_ms={tick_ms} chunk_ms={chunk_ms}");
        if tick_ms == 50 {
            assert_eq!(d, d_ref, "tick_ms={tick_ms} chunk_ms={chunk_ms}");
        }
    }

    // 64 位 Coord 远坐标隔离与存读档保真。
    let mut w = build_world(50);
    let p_a: [Coord; 3] = [-(1_i64 << 45) + 3, 12, (1_i64 << 44) - 7];
    let p_b: [Coord; 3] = [(1_i64 << 46) - 11, -30, -(1_i64 << 45) + 5];
    let p_c: [Coord; 3] = [Coord::MIN + 1, 0, Coord::MAX - 1];

    let cmd_a = format!("place {} {} {}", p_a[0], p_a[1], p_a[2]);
    let cmd_b = format!("place {} {} {}", p_b[0], p_b[1], p_b[2]);
    let cmd_c = format!("place {} {} {}", p_c[0], p_c[1], p_c[2]);
    w.submit(cmd(&w, 1, &cmd_b)).unwrap();
    w.submit(cmd(&w, 2, &cmd_a)).unwrap();
    w.submit(cmd(&w, 3, &cmd_c)).unwrap();
    // 重复登记被拒。
    assert!(w.submit(cmd(&w, 4, &cmd_a)).is_err());
    w.step().unwrap();

    assert_eq!(snap(&w).terminals, vec![p_c, p_a, p_b]);
    assert_eq!(snap(&w).clone(), restored_snapshot(&mut w, 50));

    // 拆除不存在的远坐标被拒，且不影响既有终端。
    let missing = format!("dismantle {} {} {}", p_a[0] + 1, p_a[1], p_a[2]);
    assert!(w.submit(cmd(&w, 5, &missing)).is_err());
    let rm_a = format!("dismantle {} {} {}", p_a[0], p_a[1], p_a[2]);
    w.submit(cmd(&w, 6, &rm_a)).unwrap();
    assert!(w.submit(cmd(&w, 7, &rm_a)).is_err());
    w.step().unwrap();

    assert_eq!(snap(&w).terminals, vec![p_c, p_b]);
    assert_eq!(snap(&w).clone(), restored_snapshot(&mut w, 50));
}
