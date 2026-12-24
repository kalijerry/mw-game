//! 联机附着空间重力方块：客户端插值、绘制和断线重连。
use glam::Vec3;
use mw_fleet::{SpaceFallView, VehicleFrame};
use mw_motion::{Drive, Quat, Seat};
use mw_play::{PackConfig, RemoteDecks, VoxelGame};
use mw_player::FrameInput;
use mw_ring::RingShape;
use mw_scene::voxel::models::Models;
use mw_space_store::{Space, SpaceKey, Wrap};
use mw_space_walk::{encode_ring, Ring};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, AIR};
use mw_worldgen::dimension::DimensionId;
use std::sync::Arc;
use std::time::Instant;

struct PendingSource;
impl ChunkSource for PendingSource {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::filled(AIR)
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

const DT: f32 = 1.0 / 60.0;
const FALL_ID_BASE: u32 = 1 << 30;

fn step(game: &mut VoxelGame) {
    game.frame(&FrameInput::default(), DT);
}

#[test]
fn remote_space_fall_sync_interpolation_render_and_reconnect() {
    let mut g = VoxelGame::open_remote(
        &Models::default(),
        Arc::new(PendingSource),
        Vec3::new(0.0, 200.0, 0.0),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    g.apply_remote_spawn([0.0, 200.0, 0.0]);
    for cx in -1..=1 {
        for cy in 11..=13 {
            for cz in -1..=1 {
                g.apply_remote_scene(ChunkPos::new(cx, cy, cz), 1, Chunk::filled(AIR), []);
            }
        }
    }
    assert!(g.remote_ready(), "远端出生点区块到齐后应进入活跃推进状态");
    let stone = g.registry().lookup("base:stone").unwrap();

    // 1. 安装服务端下发的大环清单与体素块。
    let shape = RingShape::legacy();
    let wrap = Wrap::new(shape.along(), shape.around()).unwrap();
    let mut ring_space = Space::looped(wrap);
    ring_space.set(BlockPos::new(2, -1, 10), stone);
    let packed = ring_space.pack(g.registry());
    let ring = Ring {
        seat: Seat {
            at: [0.0, 200.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, 1.0 / 20.0),
    };
    let decks = RemoteDecks {
        now_ms: 1000,
        received: Instant::now(),
        rings: vec![(7, encode_ring(&ring, None))],
        forges: Vec::new(),
        towers: Vec::new(),
    };
    g.apply_remote_deck_blocks(7, &packed).unwrap();
    g.apply_remote_decks(&decks).unwrap();

    // 2. 注入服务端 `MWU1` 下发的空间下落体快照，验证平滑插值推进与 `SpaceDraws` 输出。
    let frame1 = VehicleFrame {
        now_ms: 1050,
        dim: "base:overworld".into(),
        space_falls: vec![SpaceFallView {
            id: 9,
            host: 7,
            pos: [2.0, 6.0, 10.0],
            vel: [0.0, -4.0, 0.0],
            cells: vec![([0, 0, 0], "base:sand".into())],
        }],
        ..VehicleFrame::default()
    };
    g.apply_remote_vehicles(&frame1);
    assert_eq!(g.space_falling_count(), 1);
    let y0 = g.space_falling_bodies(SpaceKey(7))[0].pos[1];
    for _ in 0..4 {
        step(&mut g);
    }
    let y1 = g.space_falling_bodies(SpaceKey(7))[0].pos[1];
    assert!(
        y1 < y0 - 0.05 && y1 > y0 - 0.5,
        "客户端应按帧率平滑外推远端下落体位置，而不是静止或跳变：{y0:.3} -> {y1:.3}"
    );
    let draws = g.space_draws(Vec3::new(0.0, 200.0, 0.0), 256.0);
    assert!(
        draws
            .frames
            .iter()
            .any(|f| f.id.0 >= FALL_ID_BASE && f.bend.is_none()),
        "联机远端空间下落体应经既有 SpaceDraws(bend: None) 绘制"
    );

    // 3. 模拟断线/切换维度清空远端缓存，再重连恢复同一快照：不重复、不滞留。
    g.enter_remote_dimension(&DimensionId::main());
    assert_eq!(g.space_falling_count(), 0);
    g.apply_remote_deck_blocks(7, &packed).unwrap();
    g.apply_remote_decks(&decks).unwrap();
    let frame2 = VehicleFrame {
        now_ms: 1100,
        dim: "base:overworld".into(),
        space_falls: vec![SpaceFallView {
            id: 9,
            host: 7,
            pos: [2.0, 5.2, 10.0],
            vel: [0.0, -5.0, 0.0],
            cells: vec![([0, 0, 0], "base:sand".into())],
        }],
        ..VehicleFrame::default()
    };
    g.apply_remote_vehicles(&frame2);
    assert_eq!(g.space_falling_count(), 1);
    assert!((g.space_falling_bodies(SpaceKey(7))[0].pos[1] - 5.2).abs() < 1e-6);
}
