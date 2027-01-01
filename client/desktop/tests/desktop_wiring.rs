//! 桌面端（`mw-desktop`）纯 CPU 集成接线测试：覆盖粒子宿主事件分流、
//! 节流与复位、高 64 位 `Coord` 边界、确定性步进，以及试衣间会话守卫。

use mw_desktop::fitting::{Motion, Room};
use mw_desktop::particles::ParticleHost;
use mw_play::{Boom, FxEvent, NavalFxCue, NavalFxKind, PackConfig, VoxelGame};
use mw_stream::StreamConfig;
use mw_ui::settings::ParticleDensity;
use mw_world::{BlockPos, Chunk, ChunkPos, ChunkSource, Coord};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct EmptyChunks;

impl ChunkSource for EmptyChunks {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn blank_game() -> VoxelGame {
    VoxelGame::open_remote(
        &Default::default(),
        Arc::new(EmptyChunks),
        glam::Vec3::ZERO,
        StreamConfig::default(),
        PackConfig::default(),
    )
    .expect("open blank remote game")
}

fn base_pack() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default")
}

fn sample_boom(spots: u8) -> Boom {
    let mut samples = [[0.0; 3]; 24];
    for (i, slot) in samples.iter_mut().enumerate().take(usize::from(spots)) {
        *slot = [i as f64 * 2.0 + 0.5, 4.5, 0.5];
    }
    Boom {
        at: [0.5, 4.5, 0.5],
        charges: 4,
        samples,
        spots,
    }
}

fn naval(kind: NavalFxKind, at: [f64; 3], heavy: bool) -> FxEvent {
    FxEvent::Naval(NavalFxCue {
        kind,
        at,
        dir: [0.0, 1.0, 0.0],
        intensity: if heavy { 1.0 } else { 0.6 },
        space: u32::from(heavy),
        heavy,
    })
}

fn firework_burst(at: [f64; 3], shape: u8, twinkle: bool) -> FxEvent {
    FxEvent::FireworkBurst {
        at,
        color: [0.3, 0.7, 1.0],
        shape,
        twinkle,
    }
}

#[test]
fn particle_host_boom_skip_flag_sample_capping_and_silent_events() {
    let game = blank_game();
    let mut host = ParticleHost::default();
    let at = [0.0, 4.0, 0.0];

    // 非粒子类事件不生成任何粒子。
    let silent = [
        FxEvent::WaterExit { at },
        FxEvent::EatFinish {
            at,
            item_key: "base:bread".into(),
            tile: Some(1),
        },
        FxEvent::Hurt {
            at,
            amount: 2,
            from: Some([1.0, 4.0, 0.0]),
        },
        FxEvent::Death { at },
    ];
    host.ingest_and_step(&game, &silent, 1.0 / 60.0);
    assert_eq!(host.active_count(), 0);

    // skip_booms 打开时忽略爆炸粒子。
    let boom_ev = FxEvent::Boom {
        boom: Box::new(sample_boom(12)),
    };
    host.skip_booms = true;
    host.ingest_and_step(&game, std::slice::from_ref(&boom_ev), 1.0 / 60.0);
    assert_eq!(host.active_count(), 0);

    // 无采样点时在 boom.at 发射烟雾与碎屑。
    host.skip_booms = false;
    let zero_spot = FxEvent::Boom {
        boom: Box::new(sample_boom(0)),
    };
    host.ingest_and_step(&game, &[zero_spot], 1.0 / 60.0);
    let single_spot_count = host.active_count();
    assert!(single_spot_count > 0);

    // 多个采样点按上限均匀抽取，不随采样数线性膨胀。
    host.clear();
    host.ingest_and_step(&game, &[boom_ev], 1.0 / 60.0);
    let capped_count = host.active_count();
    assert!(capped_count >= single_spot_count);
    assert!(
        capped_count <= single_spot_count * 4,
        "expected <= 4 spots worth of particles, got {capped_count} vs {single_spot_count}"
    );
}

#[test]
fn particle_host_continuous_event_throttling_and_clear_reset() {
    let game = blank_game();
    let mut host = ParticleHost::default();
    let dig = FxEvent::DigProgress {
        at: [0.5, 4.5, 0.5],
        block: None,
        tile: Some(1),
        name: "base:stone".into(),
        progress: 0.4,
    };
    let bubble = FxEvent::UnderwaterBubble {
        at: [0.5, 5.0, 0.5],
    };
    let crumb = FxEvent::EatingCrumb {
        at: [0.5, 5.5, 0.5],
        item_key: "base:bread".into(),
        tile: Some(2),
    };

    // 同一帧内重复提交只触发一次；短步长内计时器未归零不新增。
    let burst = [
        dig.clone(),
        dig.clone(),
        bubble.clone(),
        bubble,
        crumb.clone(),
        crumb,
    ];
    host.ingest_and_step(&game, &burst, 1.0 / 60.0);
    let first = host.active_count();
    assert!(first > 0);
    host.ingest_and_step(&game, &burst, 0.02);
    assert_eq!(host.active_count(), first);

    // clear() 同时清零粒子与发射计时器，下一帧立即允许再次发射。
    host.clear();
    assert_eq!(host.active_count(), 0);
    host.ingest_and_step(&game, &[dig], 1.0 / 60.0);
    assert!(host.active_count() > 0);
}

#[test]
fn particle_host_fireworks_fishing_naval_and_high_64bit_coords() {
    // 验证高 64 位 Coord / BlockPos 无截断。
    let high_x: Coord = (1_i64 << 42) + 19;
    let high_z: Coord = -(1_i64 << 41) - 7;
    let pos = BlockPos::new(high_x, 64, high_z);
    assert_eq!((pos.x, pos.y, pos.z), (high_x, 64, high_z));
    let at = [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5];

    let game = blank_game();
    let mut host = ParticleHost::default();
    let events = [
        FxEvent::BlockPlace {
            at,
            block: None,
            tile: Some(1),
            name: "base:stone".into(),
        },
        FxEvent::WaterEnter { at, speed: 4.0 },
        FxEvent::FishingSplash { at, strength: 1.2 },
        FxEvent::FishingTrail {
            at,
            vel: [0.5, 0.2, -0.3],
        },
        FxEvent::FishingBite { at },
        FxEvent::ActorHit { at },
        FxEvent::ActorDeath { at },
        FxEvent::FireworkTrail {
            at,
            color: [1.0, 0.5, 0.2],
        },
        firework_burst(at, 0, false),
        firework_burst(at, 1, true),
        firework_burst(at, 2, false),
        firework_burst(at, 3, true),
        naval(NavalFxKind::MuzzleHeavy, at, true),
        naval(NavalFxKind::ArmorSpark, at, false),
        naval(NavalFxKind::ArmorSmoke, at, false),
        naval(NavalFxKind::SeamBurst, at, true),
        naval(NavalFxKind::GroundHit, at, false),
        naval(NavalFxKind::WaterColumn, at, false),
        naval(NavalFxKind::FloodRush, at, true),
        naval(NavalFxKind::FloodLap, at, false),
    ];

    host.ingest_and_step(&game, &events, 1.0 / 60.0);
    let all_count = host.active_count();
    assert!(all_count > 50, "unexpectedly low count: {all_count}");

    host.clear();
    host.set_density(ParticleDensity::Reduced);
    host.ingest_and_step(&game, &events, 1.0 / 60.0);
    let reduced_count = host.active_count();
    assert!(reduced_count > 0 && reduced_count < all_count);
}

#[test]
fn particle_host_is_deterministic_for_identical_inputs() {
    let game = blank_game();
    let script = vec![
        FxEvent::BlockBreak {
            at: [1.5, 4.5, 2.5],
            block: None,
            tile: Some(1),
            name: "base:stone".into(),
        },
        FxEvent::ActorHit {
            at: [2.0, 4.5, 2.0],
        },
        firework_burst([3.0, 8.0, 1.0], 1, true),
    ];

    let mut a = ParticleHost::default();
    let mut b = ParticleHost::default();
    for _ in 0..10 {
        a.ingest_and_step(&game, &script, 1.0 / 60.0);
        b.ingest_and_step(&game, &script, 1.0 / 60.0);
        assert_eq!(a.active_count(), b.active_count());
    }
}

#[test]
fn fitting_room_camera_guards_clamping_wrapping_and_apply_contract() {
    let layers = vec![base_pack()];
    let mut room = Room::open(&layers, "nonexistent_outfit").expect("open default fitting room");
    assert_eq!(room.selected(), "smith");
    assert!(!room.select(""));
    assert!(!room.select("unknown_outfit_id"));
    assert!(room.ids("  ").any(|id| id == "smith"));
    assert!(room.author("smith").is_none());

    // 非有限机位参数必须被忽略。
    room.camera(0.32, 1.0);
    let base_img = room.picture(Motion::Idle, 0.0);
    room.camera(f32::NAN, 1.0);
    room.camera(f32::INFINITY, 1.0);
    room.camera(0.5, f32::NAN);
    assert!(room.picture(Motion::Idle, 0.0).pixels == base_img.pixels);

    // 偏航角按 TAU 取模归一化（用精确值避免浮点加法舍入误差）。
    room.camera(0.0, 1.0);
    let front_img = room.picture(Motion::Idle, 0.0);
    room.camera(TAU, 1.0);
    assert!(room.picture(Motion::Idle, 0.0).pixels == front_img.pixels);
    let neg_yaw = -0.5_f32;
    room.camera(neg_yaw, 1.0);
    let neg_img = room.picture(Motion::Idle, 0.0);
    room.camera(neg_yaw.rem_euclid(TAU), 1.0);
    assert!(neg_img.pixels == room.picture(Motion::Idle, 0.0).pixels);

    // 缩放系数钳制在 [0.45, 2.0]。
    room.camera(0.32, 0.01);
    let min_clamped = room.picture(Motion::Idle, 0.0);
    room.camera(0.32, 0.45);
    assert!(min_clamped.pixels == room.picture(Motion::Idle, 0.0).pixels);

    room.camera(0.32, 100.0);
    let max_clamped = room.picture(Motion::Idle, 0.0);
    room.camera(0.32, 2.0);
    assert!(max_clamped.pixels == room.picture(Motion::Idle, 0.0).pixels);

    // apply 透传当前标识并原样传播错误；空层重载失败且不破坏当前状态。
    let mut applied = String::new();
    room.apply(|id| {
        applied = id.to_owned();
        Ok(())
    })
    .unwrap();
    assert_eq!(applied, "smith");
    assert_eq!(
        room.apply(|_| Err("save denied".into())).unwrap_err(),
        "save denied"
    );
    assert!(room.reload(&[]).is_err());
    assert_eq!(room.selected(), "smith");
}
