//! 联机附着空间重力方块远端插值绘制/断线重连，以及跨场景统一真实物理重力矩阵回归测试。
mod kit;
use glam::Vec3;
use kit::{cfg, run};
use mw_fleet::{SpaceFallView, VehicleFrame};
use mw_motion::{Drive, Quat, Seat};
use mw_physics::UniformGravity;
use mw_play::{PackConfig, RemoteDecks, RingSpinMode, VoxelGame};
use mw_player::FrameInput;
use mw_ring::RingShape;
use mw_scene::voxel::models::Models;
use mw_space_store::{Space, SpaceKey, Wrap};
use mw_space_walk::{encode_ring, Ring};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord, AIR};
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

fn find_sand_on_deck(
    game: &VoxelGame,
    key: SpaceKey,
    sand: BlockId,
    u0: Coord,
    s0: Coord,
) -> Option<BlockPos> {
    for du in -14..=14 {
        for ds in -2..=2 {
            let p = BlockPos::new(u0 + du, 0, s0 + ds);
            if game.space_block(key, p) == Some(sand) {
                return Some(p);
            }
        }
    }
    None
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
    let packed = ring_space.pack(&*g.registry());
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

#[test]
fn cross_scenario_unified_gravity_matrix() {
    // A. 普通世界(20) / 低重力(5) / 零重力(0) 维度重力矩阵：下落耗时随 g 缩放，0g 恒悬停。
    let measure_overworld_fall = |g_val: f64| -> Option<usize> {
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        run(&mut g, 100);
        let field = if g_val == 0.0 {
            UniformGravity::zero()
        } else {
            UniformGravity::with_accel([0.0, -g_val, 0.0]).unwrap()
        };
        g.set_dimension_gravity("base:overworld", field);
        let sand = g.registry().lookup("base:sand").unwrap();
        let stone = g.registry().lookup("base:stone").unwrap();
        let feet = g.player().body.pos;
        let bx = feet.x.floor() as Coord + 4;
        let bz = feet.z.floor() as Coord;
        let floor_y = (0..128)
            .rev()
            .find(|&y| g.block(BlockPos::new(bx, y, bz)).is_some_and(|b| b != AIR))
            .unwrap();
        g.set_block(BlockPos::new(bx, floor_y, bz), stone);
        for dy in 1..=9 {
            g.set_block(BlockPos::new(bx, floor_y + dy, bz), AIR);
        }
        let start = BlockPos::new(bx, floor_y + 7, bz);
        g.set_block(start, sand);
        for frame in 1..=180 {
            step(&mut g);
            if g.block(BlockPos::new(bx, floor_y + 1, bz)) == Some(sand) {
                return Some(frame);
            }
        }
        None
    };
    let t_std = measure_overworld_fall(20.0).expect("标准重力沙块应落地");
    let t_low = measure_overworld_fall(5.0).expect("低重力沙块应落地");
    let t_zero = measure_overworld_fall(0.0);
    assert!(
        t_low > t_std,
        "低重力下落应明显慢于标准重力：low={t_low}, std={t_std}"
    );
    assert!(t_zero.is_none(), "零重力维度悬空沙块必须恒定悬停");

    // B. 真空旋转大环正转 vs 反转：科里奥利切向漂移对称反向，且外甲板离心甩出离舱。
    let run_ring_spin = |mode: RingSpinMode| -> Coord {
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        run(&mut g, 100);
        let sand = g.registry().lookup("base:sand").unwrap();
        let (key, _) = g.spawn_habitat_test_ring(mode).unwrap();
        g.return_to_ring_entrance(key).unwrap();
        let start = BlockPos::new(2, 8, 10);
        assert!(g.set_space_block(key, start, sand).is_some());
        for _ in 0..240 {
            step(&mut g);
            if g.space_block(key, start) == Some(AIR) && g.space_falling_count() == 0 {
                break;
            }
        }
        find_sand_on_deck(&g, key, sand, 2, 10)
            .expect("旋转真空环沙块应落定内甲板")
            .x
    };
    let u_fwd = run_ring_spin(RingSpinMode::Forward { lap_seconds: 12.0 });
    let u_rev = run_ring_spin(RingSpinMode::Reverse { lap_seconds: 12.0 });
    assert_ne!(
        u_fwd, u_rev,
        "正转({u_fwd})与反转({u_rev})在真空环内甲板应呈相反科里奥利偏转"
    );

    // C. 真空旋转大环外甲板（s 位于外侧分区，+h 指向径向外侧）：离心甩出并交接外层 Fleet::spawn_loose。
    let mut g_outer = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g_outer, 100);
    let sand = g_outer.registry().lookup("base:sand").unwrap();
    let (key, _) = g_outer
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 15.0 })
        .unwrap();
    g_outer.return_to_ring_entrance(key).unwrap();
    let shape = g_outer.ring_shape(key).unwrap();
    let s_outer = (shape.around() / 2 + 10) as Coord;
    let outer_start = BlockPos::new(2, 2, s_outer);
    assert!(g_outer.set_space_block(key, outer_start, sand).is_some());
    let mut saw_outer_loose = false;
    for _ in 0..240 {
        step(&mut g_outer);
        if let Some(loose_key) = g_outer.vehicles().into_iter().next() {
            if let Some(pose) = g_outer.vehicle_pose(loose_key) {
                let speed = (pose.velocity[0].powi(2)
                    + pose.velocity[1].powi(2)
                    + pose.velocity[2].powi(2))
                .sqrt();
                assert!(speed > 1.0, "外甲板甩出外层刚体应携带真实切向速度");
                saw_outer_loose = true;
                break;
            }
        }
    }
    assert!(
        saw_outer_loose,
        "真空大环外侧沙块应受离心力甩出并交接外层刚体"
    );
}
