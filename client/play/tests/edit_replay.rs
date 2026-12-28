//! 已载入的平地上重放车体进出、权威重发、成片填充、爆炸与蓝图落地。
use mw_fleet::{BlockUpdate, Heading, VehicleBlocks, VehicleFrame, VehicleView, CORE};
use mw_motion::{Pose, Quat};
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, LocalPos, AIR};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

struct Deferred;
impl ChunkSource for Deferred {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!()
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

fn world(wide: bool) -> (VoxelGame, BlockId) {
    let mut game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Deferred),
        glam::Vec3::ZERO,
        StreamConfig {
            radius_h: if wide { 32 } else { 2 },
            radius_v: if wide { 6 } else { 2 },
            threads: 3,
            ..Default::default()
        },
        PackConfig::default(),
    )
    .unwrap();
    game.apply_remote_spawn([8.5, 16., 8.5]);
    let solid = game.registry().lookup("base:stone").unwrap();
    for at in game.target_chunks() {
        game.apply_remote_chunk(
            at,
            if at.y == 0 {
                Chunk::filled(solid)
            } else {
                Chunk::default()
            },
        );
    }
    assert!(game.remote_ready());
    (game, solid)
}

fn craft(g: &mut VoxelGame, appear: bool) {
    let mut f = VehicleFrame {
        dim: "base:overworld".into(),
        now_ms: if appear { 1000 } else { 1250 },
        ..Default::default()
    };
    if appear {
        f.driving = Some(1);
        let cells = (-24..24)
            .flat_map(|x| (-24..24).map(move |z| ([x, 0, z], u16::from(x != 0 || z != 0))))
            .collect();
        f.vehicles.push(VehicleView {
            key: 1,
            revision: 1,
            core: Some([0; 3]),
            heading: Heading::North,
            driver: None,
            levers: [0.; 3],
            pose: Pose {
                at: [8., 20., 8.],
                turn: Quat::about([0., 1., 0.], 0.05),
                velocity: [0.; 3],
                spin: [0.; 3],
            },
            blocks: Some(BlockUpdate::whole(
                1,
                VehicleBlocks {
                    names: vec![CORE.into(), "base:stone".into()],
                    cells,
                },
            )),
            telemetry: None,
        });
    }
    let refresh = g.apply_remote_vehicles(&f);
    eprintln!("craft {appear} refresh {}", refresh.len());
    assert!(!refresh.is_empty());
    for p in refresh {
        assert_eq!(p.y, 1);
        g.apply_remote_chunk(p, Chunk::default());
    }
}

fn measure(g: &mut VoxelGame, label: &str) {
    let limit = Instant::now() + Duration::from_secs(240);
    let mut peak = Duration::ZERO;
    let mut meshes = 0;
    let mut slow = 0;
    for frame in 0.. {
        let t = g.stream_timings();
        let now = Instant::now();
        let out = g.frame(&FrameInput::default(), 0.016);
        let elapsed = now.elapsed();
        let s = g.stream_timings();
        meshes += out.meshes.len();
        if elapsed > peak || elapsed > Duration::from_millis(16) {
            if elapsed > Duration::from_millis(16) {
                slow += 1;
            }
            peak = peak.max(elapsed);
            eprintln!(
                "{label} {frame} {elapsed:?} plan {:?} collect {:?} insert {:?} light {:?} mesh {:?} parts {:?} {:?}",
                s.plan - t.plan, s.collect - t.collect, s.insert - t.insert,
                s.light - t.light, s.meshes - t.meshes, g.step_times(), g.stats()
            );
        }
        if frame >= 30 && frame % 5 == 0 && g.stream_is_idle() {
            eprintln!("done {label} {frame} {peak:?} slow {slow} meshes {meshes}");
            break;
        }
        assert!(Instant::now() < limit, "{label} {:?}", g.stats());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn edit_replay() {
    if std::env::var_os("MW_VIEW_32").is_none() {
        return;
    }
    let (mut g, solid) = world(true);
    measure(&mut g, "load");
    assert_eq!(g.stats().loaded, 41_717);
    craft(&mut g, true);
    measure(&mut g, "launch");
    craft(&mut g, false);
    measure(&mut g, "land");
    let mut filled = Chunk::filled(solid);
    filled.set(
        LocalPos::new(4, 8, 4),
        g.registry().lookup(mw_mod_blast::CHARGE_LIT_BLOCK).unwrap(),
    );
    let mut blueprint = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            blueprint.set(LocalPos::new(x, 2, z), solid);
        }
    }
    for (label, y, chunk) in [
        ("refresh", 0, Chunk::filled(solid)),
        ("fill", 2, filled),
        ("blast", 2, Chunk::default()),
        ("paste", 2, blueprint),
    ] {
        let start = Instant::now();
        for x in -8..8 {
            for z in -8..8 {
                g.apply_remote_chunk(ChunkPos::new(x, y, z), chunk.clone());
            }
        }
        eprintln!("receive {label} {:?}", start.elapsed());
        if label == "blast" {
            let (last, recent) = g.booms_after(0);
            assert_eq!(last, 256);
            assert!(recent.iter().all(|boom| boom.charges == 1));
        }
        measure(&mut g, label);
    }
}

/// 等到上一轮画面都已交还。只断言可观察结果，不把共享机器的负载写成单测条件。
fn settle(g: &mut VoxelGame, key: ChunkPos) -> bool {
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut drawn = false;
    loop {
        let frame = g.frame(&FrameInput::default(), 0.016);
        drawn |= frame.meshes.iter().any(|m| m.key == [key.x, key.y, key.z]);
        if g.stream_is_idle() {
            return drawn;
        }
        assert!(Instant::now() < deadline, "网格未交付 {:?}", g.stats());
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn repeated_ground_does_not_rebuild_but_real_edits_change_mesh_and_collision() {
    let (mut g, solid) = world(false);
    let floor = BlockPos::new(8, 15, 8);
    let key = floor.chunk();
    assert!(settle(&mut g, key));
    assert!(g.player().body.on_ground);
    g.set_chunk_diag_enabled(true);
    g.mark_chunks_uploaded(&[[key.x, key.y, key.z]]);
    let shown = mw_stream::StreamDiagEvent::Stage(key, mw_stream::StreamChunkStage::Shown);
    assert_eq!(g.drain_chunk_diag_events(), [shown]);
    // 修订号、调色板和表示都可能不同。相同内容不再重算地形和所有邻块。
    let mut same = Chunk::filled(solid);
    same.set(floor.local(), AIR);
    same.set(floor.local(), solid);
    g.apply_remote_chunk(key, same);
    // 强制重取可能刚清掉会话侧旧行。既没有新网格，也要再交付一次已显示。
    assert_eq!(g.drain_chunk_diag_events(), [shown]);
    let out = g.frame(&FrameInput::default(), 0.016);
    assert!(g.frame_events().1.is_empty());
    assert!(out.meshes.is_empty() && out.removed.is_empty());
    assert!(g.stream_is_idle());
    let parts: Vec<_> = g.step_times().iter().map(|p| p.0).collect();
    assert_eq!(
        parts,
        [
            "vehicles",
            "input",
            "player",
            "edit",
            "streamer",
            "structures",
            "rigs",
            "actors"
        ]
    );

    // 同为修订 0 的整块快照也可能完全不同，移走地面要立刻失去支撑。
    g.apply_remote_chunk(key, Chunk::default());
    assert_eq!(g.block(floor), Some(AIR));
    let mut removed = false;
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut dt = 0.016;
    loop {
        let frame = g.frame(&FrameInput::default(), dt);
        dt = 0.;
        assert!(!g.player().body.on_ground);
        removed |= frame.removed.contains(&[0, 0, 0]);
        if g.stream_is_idle() {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(removed);
    g.apply_remote_chunk(key, Chunk::filled(solid));
    assert_eq!(g.block(floor), Some(solid));
    assert!(settle(&mut g, key));
    g.suspend_remote();
    g.frame(&FrameInput::default(), 0.016);
    assert_eq!(g.step_times().len(), 1);
    assert_eq!(g.step_times()[0].0, "frozen");
}

#[test]
fn blast_samples_survive_full_removal_at_the_debris_threshold() {
    let (mut g, solid) = world(false);
    let key = ChunkPos::new(-1, 1, 0);
    let lit = g.registry().lookup(mw_mod_blast::CHARGE_LIT_BLOCK).unwrap();
    let plain = g.registry().lookup(mw_mod_blast::CHARGE_BLOCK).unwrap();
    let mut seen = 0;
    for size in [17, 18, mw_world::CHUNK_VOLUME] {
        for (first, second, detonated) in [
            (plain, solid, false),
            (plain, plain, true),
            (lit, plain, true),
        ] {
            let mut chunk = Chunk::default();
            for n in 0..size {
                chunk.set(LocalPos::from_index(n), solid);
            }
            chunk.set(LocalPos::new(0, 0, 0), first);
            chunk.set(LocalPos::new(1, 0, 0), second);
            g.apply_remote_chunk(key, chunk);
            g.apply_remote_chunk(key, Chunk::default());
            let (last, events) = g.booms_after(seen);
            assert_eq!(last - seen, u64::from(detonated));
            assert_eq!(events.len(), usize::from(detonated));
            if let [boom] = &events[..] {
                assert_eq!(boom.charges, 2);
                assert_eq!(boom.at, [-15., 16.5, 0.5]);
            }
            seen = last;
        }
    }
}
