//! 客户端掉落物平滑外推、地面钳制、指数收敛与随舱投影单测。

use super::*;
use crate::{PackConfig, RemoteDrop, VoxelGame};
use glam::Vec3;
use mw_physics::UniformGravity;
use mw_scene::voxel::drops::drop_flags;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord};
use std::sync::Arc;

struct PendingSource;
impl ChunkSource for PendingSource {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

pub(super) fn remote() -> VoxelGame {
    VoxelGame::open_remote(
        &Models::default(),
        Arc::new(PendingSource),
        Vec3::ZERO,
        StreamConfig {
            threads: 1,
            radius_h: 1,
            radius_v: 1,
            ..Default::default()
        },
        PackConfig::default(),
    )
    .unwrap()
}

pub(super) fn feed_item(
    id: u64,
    pos_mm: [Coord; 3],
    vel: [f32; 3],
    flags: u8,
    ver: u64,
) -> DropFeedItem {
    DropFeedItem {
        id,
        pos_mm,
        local_pos_mm: pos_mm,
        vel,
        item: "base:stone".into(),
        count: 2,
        age_ms: 1_000,
        delay_ms: 250,
        flags,
        impact_speed: 0.0,
        dim: mw_mod_drops::DEFAULT_DIM.into(),
        space_id: None,
        frame: mw_mod_drops::DEFAULT_FRAME.into(),
        time_ms: ver * 50,
        version: ver,
    }
}

pub(super) fn remote_drop(id: u64, pos_mm: [Coord; 3], ver: u64) -> RemoteDrop {
    RemoteDrop {
        id,
        pos_mm,
        local_pos_mm: pos_mm,
        dim: mw_mod_drops::DEFAULT_DIM.into(),
        space_id: None,
        frame: mw_mod_drops::DEFAULT_FRAME.into(),
        time_ms: ver * 50,
        version: ver,
        item: "base:stone".into(),
        count: 5,
    }
}

#[test]
fn extrapolation_follows_active_dimension_gravity_and_terminal_speed() {
    let mut low = remote();
    let mut high = remote();
    let dim = low.dims.active().as_str().to_owned();
    low.set_dimension_gravity(
        dim.clone(),
        UniformGravity::with_accel([0.0, -5.0, 0.0]).unwrap(),
    );
    high.set_dimension_gravity(dim, UniformGravity::with_accel([0.0, -40.0, 0.0]).unwrap());
    for game in [&mut low, &mut high] {
        game.apply_remote_drop_feed(DropFeedFrame {
            version: 1,
            upserts: vec![feed_item(1, [500, 10_000, 500], [0.0; 3], 0, 1)],
            ..Default::default()
        });
        game.step_remote_drops(0.1);
    }
    let y_low = low.drop_visual_inputs()[0].pos[1];
    let y_high = high.drop_visual_inputs()[0].pos[1];
    assert!(y_high < y_low - 0.15, "high={y_high} low={y_low}");
    let mut fast = remote();
    fast.apply_remote_drop_feed(DropFeedFrame {
        version: 1,
        upserts: vec![feed_item(2, [500, 100_000, 500], [0.0, -29.8, 0.0], 0, 1)],
        ..Default::default()
    });
    fast.step_remote_drops(0.1);
    assert!((fast.drop_visual_inputs()[0].vel[1] + 30.0).abs() < 1e-4);
}

#[test]
fn extrapolation_caps_at_bound_and_clamps_against_64bit_solid_ground() {
    let mut game = remote();
    let floor_pos = BlockPos::new(2, 63, 2);
    let mut c = Chunk::default();
    c.set(
        floor_pos.local(),
        game.registry.lookup("base:stone").unwrap(),
    );
    game.apply_remote_chunk(floor_pos.chunk(), c);
    // 悬空/贴地推进远超 MAX_EXTRAPOLATE_S 后外推目标必须停在上界。
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 1,
        upserts: vec![
            feed_item(
                1,
                [500, 80_000, 500],
                [2.0, 0.0, 0.0],
                drop_flags::ON_GROUND,
                1,
            ),
            feed_item(2, [2_500, 64_200, 2_500], [0.0, -5.0, 0.0], 0, 1),
            feed_item(3, [2_500, 63_500, 2_500], [0.0, -2.0, 0.0], 0, 1),
        ],
        ..Default::default()
    });
    for _ in 0..20 {
        game.step_remote_drops(0.05);
    }
    let life = game.remote_life.as_ref().unwrap();
    let t1 = &life.drop_tracker.tracks[&1];
    assert!((t1.extrap_pos[0] - (0.5 + 2.0 * f64::from(MAX_EXTRAPOLATE_S))).abs() < 1e-5);
    let t2 = &life.drop_tracker.tracks[&2];
    assert!((t2.extrap_pos[1] - 64.0).abs() < 1e-6);
    assert_eq!(t2.extrap_vel[1], 0.0);
    // 起始就在格内（auth_pos[1] < cell_top）不得强行抬升到顶面。
    let t3 = &life.drop_tracker.tracks[&3];
    assert!(t3.extrap_pos[1] < 63.5);
}

#[test]
fn exponential_smoothing_overdistance_snap_and_sleeping_settle() {
    let mut game = remote();
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 1,
        upserts: vec![
            feed_item(1, [1_000, 5_000, 1_000], [0.0; 3], drop_flags::ON_GROUND, 1),
            feed_item(2, [1_000, 5_000, 1_000], [0.0; 3], drop_flags::SLEEPING, 1),
        ],
        ..Default::default()
    });
    // 近距离偏移（1 格，误差平方 <= 16）：指数收敛不瞬移。
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 2,
        upserts: vec![
            feed_item(1, [2_000, 5_000, 1_000], [0.0; 3], drop_flags::ON_GROUND, 2),
            feed_item(2, [1_000, 5_000, 1_000], [0.0; 3], drop_flags::SLEEPING, 2),
        ],
        ..Default::default()
    });
    game.step_remote_drops(0.05);
    let x1 = game.drop_visual_inputs()[0].pos[0];
    let expected = 1.0 + (1.0 - (-0.05_f64 * 22.0).exp());
    assert!((x1 - expected).abs() < 1e-6, "x1={x1} expected={expected}");
    // 权威 drop_meta 保持未平滑的权威坐标。
    assert_eq!(
        game.remote_life.as_ref().unwrap().drop_meta[&1].local_pos_mm[0],
        2_000
    );
    // 超距偏移（5 格，误差平方 25 > 16）：直接 snap 到权威位置。
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 3,
        upserts: vec![feed_item(
            1,
            [7_000, 5_000, 1_000],
            [0.0; 3],
            drop_flags::ON_GROUND,
            3,
        )],
        ..Default::default()
    });
    assert!((game.drop_visual_inputs()[0].pos[0] - 7.0).abs() < 1e-6);
    // 休眠态忽略重力且微小残差直接贴合。
    let life = game.remote_life.as_mut().unwrap();
    life.drop_tracker.tracks.get_mut(&2).unwrap().shown_pos[0] = 1.00005;
    game.step_remote_drops(0.05);
    let t2 = &game.remote_life.as_ref().unwrap().drop_tracker.tracks[&2];
    assert_eq!(t2.shown_pos[0], 1.0);
    assert_eq!(t2.extrap_pos[1], 5.0);
}
