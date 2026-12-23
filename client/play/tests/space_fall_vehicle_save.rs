//! 单机方块载具重力方块下落、离舱转主世界与半空存档往返集成测试。
mod kit;
use kit::{cfg, run};
use mw_physics::UniformGravity;
use mw_play::{PackConfig, RingSpinMode, VoxelGame};
use mw_player::FrameInput;
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, BlockRegistry, Coord, AIR};
use mw_worldgen::dimension::DimensionId;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const DT: f32 = 1.0 / 60.0;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn step(game: &mut VoxelGame) {
    game.frame(&FrameInput::default(), DT);
}

fn temp_dir(label: &str) -> PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-3203-{label}-{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// 在玩家附近平坦地面上方造一辆带侧壁立柱的 5×5 木板小车并启动为附着空间载具。
fn launch_platform_vehicle(g: &mut VoxelGame) -> (SpaceKey, BlockPos) {
    let planks = g.registry().lookup("base:planks").unwrap();
    let core = g.registry().lookup("base:vehicle_core").unwrap();
    let engine = g.registry().lookup("base:vehicle_engine").unwrap();
    let wheel = g.registry().lookup("base:vehicle_wheel").unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();

    let f = g.player().body.pos;
    let (cx, cz) = (f.x.floor() as Coord + 6, f.z.floor() as Coord);
    let gy = f.y.floor() as Coord + 6;
    // 铺一块平坦石台保证 4 个车轮稳稳着地，且上方空旷无遮挡。
    for dx in -5..=5 {
        for dz in -5..=5 {
            g.set_block(BlockPos::new(cx + dx, gy, cz + dz), stone);
            for dy in 1..=12 {
                g.set_block(BlockPos::new(cx + dx, gy + dy, cz + dz), AIR);
            }
        }
    }
    let deck_y = gy + 2;
    let core_pos = BlockPos::new(cx, deck_y, cz);
    for dx in -2..=2 {
        for dz in -2..=2 {
            let b = match (dx, dz) {
                (0, 0) => core,
                (1, 0) => engine,
                _ => planks,
            };
            g.set_block(BlockPos::new(cx + dx, deck_y, cz + dz), b);
            if dx.abs() == 2 && dz.abs() == 2 {
                g.set_block(BlockPos::new(cx + dx, deck_y - 1, cz + dz), wheel);
            }
        }
    }
    // 舱侧壁立柱（x = -2, z = 0..=1, y = 1..=4），使贴墙放置的悬空沙块与车体连通。
    for dz in 0..=1 {
        for dy in 1..=4 {
            g.set_block(BlockPos::new(cx - 2, deck_y + dy, cz + dz), planks);
        }
    }
    run(g, 10);
    let key = g.launch_vehicle(core_pos).expect("载具应成功出发");
    g.leave_vehicle();
    for _ in 0..30 {
        step(g);
    }
    (key, BlockPos::new(0, 0, 0))
}

#[test]
fn vehicle_cabin_sand_falls_settles_and_zero_gravity_hovers() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let sand = g.registry().lookup("base:sand").unwrap();
    let (key, core) = launch_platform_vehicle(&mut g);

    // 1. 标准重力下：贴舱壁悬空放置的沙块应经 mw-space-fall 下落并落定写回载具甲板。
    let start = core.offset([-1, 4, 0]);
    let rest = core.offset([-1, 1, 0]);
    assert!(g.set_space_block(key, start, sand).is_some());
    let mut saw_falling = false;
    for _ in 0..240 {
        step(&mut g);
        if g.space_falling_count() > 0 {
            saw_falling = true;
        } else if saw_falling {
            break;
        }
    }
    assert!(saw_falling, "载具内悬空沙块应进入真实下落");
    assert_eq!(g.space_block(key, start), Some(AIR), "原格应腾空");
    assert_eq!(
        g.space_block(key, rest),
        Some(sand),
        "沙块应落定写回载具甲板"
    );

    // 2. 切到零重力维度：载具内贴舱壁新放的悬空沙块应失重悬停不落。
    g.set_dimension_gravity(DimensionId::main().as_str(), UniformGravity::zero());
    for _ in 0..10 {
        step(&mut g);
    }
    let float_at = core.offset([-1, 4, 1]);
    assert!(g.set_space_block(key, float_at, sand).is_some());
    for _ in 0..90 {
        step(&mut g);
    }
    assert_eq!(
        g.space_block(key, float_at),
        Some(sand),
        "零重力维度下载具内静止沙块应保持失重悬停"
    );
    assert_eq!(g.space_falling_count(), 0);
}

#[test]
fn vehicle_bottom_hole_exits_to_overworld_and_lands() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let sand = g.registry().lookup("base:sand").unwrap();
    let (key, core) = launch_platform_vehicle(&mut g);

    // 挖开载具舱底一洞，贴侧壁在其上方放沙：先在载具附着空间内进入 mw-space-fall，穿过洞口越界后交接外层。
    let hole = core.offset([-1, 0, 1]);
    assert!(g.set_space_block(key, hole, AIR).is_some());
    let start = core.offset([-1, 3, 1]);
    assert!(g.set_space_block(key, start, sand).is_some());

    let mut saw_in_space = false;
    let mut saw_outer_handoff = false;
    for _ in 0..360 {
        step(&mut g);
        if g.space_falling_count() > 0 {
            saw_in_space = true;
        }
        if g.vehicles().len() >= 2 {
            saw_outer_handoff = true;
        } else if saw_outer_handoff && g.space_falling_count() == 0 {
            break;
        }
    }
    assert!(
        saw_in_space,
        "沙块应先在载具附着空间内由 mw-space-fall 推进下落"
    );
    assert!(
        saw_outer_handoff,
        "漏出载具舱底的沙块应经 Fleet::spawn_loose 无缝转为外层刚体"
    );
    assert_eq!(g.space_block(key, start), Some(AIR));
    assert_eq!(g.space_block(key, hole), Some(AIR));
    assert_eq!(g.space_falling_count(), 0);
}

fn open_sandbox(dir: PathBuf) -> VoxelGame {
    VoxelGame::open_with_packs_and_budget(
        &Default::default(),
        Some(dir),
        2026,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
        mw_runtime::ThreadBudget::auto(2),
    )
    .unwrap()
}

#[test]
fn space_fall_save_reload_preserves_midair_state_without_impulse() {
    let dir = temp_dir("ring-save");
    let mut g = open_sandbox(dir.clone());
    run(&mut g, 120);
    let sand = g.registry().lookup("base:sand").unwrap();
    let (key, _) = g
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 20.0 })
        .unwrap();
    g.return_to_ring_entrance(key).unwrap();

    let start = BlockPos::new(2, 8, 10);
    assert!(g.set_space_block(key, start, sand).is_some());
    for _ in 0..35 {
        step(&mut g);
        if let Some(b) = g.space_falling_bodies(key).first() {
            if b.pos[1] < 7.5 && b.vel[1] < -0.5 {
                break;
            }
        }
    }
    let saved = g
        .space_falling_bodies(key)
        .into_iter()
        .next()
        .expect("保存前应存在正在下落的沙块");
    g.save().unwrap();
    drop(g);

    // 重新开档：未落定下落体应原样保留位置与速度，首帧不产生补帧冲量，最终正常落定。
    let mut g2 = open_sandbox(dir.clone());
    let restored = g2
        .space_falling_bodies(key)
        .into_iter()
        .next()
        .expect("读档后未落定下落体不应丢失");
    assert_eq!(restored.pos, saved.pos, "读档位置应位级一致");
    assert_eq!(restored.vel, saved.vel, "读档速度应位级一致");

    step(&mut g2);
    if let Some(after_one) = g2.space_falling_bodies(key).first() {
        let dv = (after_one.vel[1] - saved.vel[1]).abs();
        assert!(
            dv < 1.5,
            "读档首帧不得产生额外补帧冲量：saved vy={:.3}, after vy={:.3}",
            saved.vel[1],
            after_one.vel[1]
        );
    }

    for _ in 0..400 {
        step(&mut g2);
        if g2.space_falling_count() == 0 {
            break;
        }
    }
    assert_eq!(g2.space_falling_count(), 0, "读档后沙块应继续平滑落定");
    let mut landed = false;
    for du in -10..=10 {
        for ds in -2..=2 {
            if g2.space_block(key, BlockPos::new(2 + du, 0, 10 + ds)) == Some(sand) {
                landed = true;
            }
        }
    }
    assert!(landed, "读档落定后沙块应原子写回大环甲板不丢方块");
    let _ = std::fs::remove_dir_all(&dir);
}
