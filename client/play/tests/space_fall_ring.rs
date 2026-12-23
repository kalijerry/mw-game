//! 单机附着空间（轨道大环、真空试验环、花园环）接入 `mw-space-fall` 集成测试。
mod kit;
use glam::Vec3;
use kit::{cfg, run};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_play::{RingSpinMode, VoxelGame};
use mw_player::FrameInput;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, AIR};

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
    for du in -10..=10 {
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
fn vacuum_ring_rest_hovers_spin_up_wakes_and_settles_with_render() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 120);
    let sand = g.registry().lookup("base:sand").expect("沙已登记");
    let (key, _) = g.spawn_habitat_test_ring(RingSpinMode::Rest).unwrap();
    g.return_to_ring_entrance(key).unwrap();

    let start = BlockPos::new(2, 5, 10);
    assert!(g.set_space_block(key, start, sand).is_some());
    for _ in 0..60 {
        step(&mut g);
    }
    assert_eq!(
        g.space_block(key, start),
        Some(sand),
        "停转真空环零重力下沙块必须保持悬停"
    );
    assert_eq!(g.space_falling_count(), 0);

    // 启转真空环后，参考系加速度变化应自动唤醒休眠沙块并沿真实离心力向内甲板加速下落。
    g.set_ring_spin(key, RingSpinMode::Forward { lap_seconds: 20.0 }, 0)
        .unwrap();

    let mut saw_falling = false;
    let mut fall_render_id = None;
    let mut max_down_speed = 0.0f64;
    for _ in 0..400 {
        step(&mut g);
        let eye = g.player().camera().eye.as_vec3();
        let draws = g.space_draws(eye, 256.0);
        let bodies = g.space_falling_bodies(key);
        if let Some(b) = bodies.first() {
            saw_falling = true;
            max_down_speed = max_down_speed.max(-b.vel[1]);
            if let Some(frame) = draws
                .frames
                .iter()
                .find(|f| f.bend.is_none() && f.id.0 >= FALL_ID_BASE && f.id.0 < (1 << 31))
            {
                fall_render_id = Some(frame.id);
            }
        } else if saw_falling {
            break;
        }
    }
    assert!(saw_falling, "启转后沙块应自动脱离并进入下落态");
    assert!(
        max_down_speed > 0.5,
        "离心加速度下沙块应产生明显向内甲板的速度，实得 {max_down_speed:.3}"
    );
    let render_id = fall_render_id.expect("活动下落期间 space_draws 应输出独立 SpaceFrame");
    assert_eq!(g.space_block(key, start), Some(AIR), "原格应腾空");
    assert!(
        find_sand_on_deck(&g, key, sand, 2, 10).is_some(),
        "沙块落定后应原子写回大环内甲板"
    );

    // 落定后再画几帧，linger 结束后渲染编号应从 gone 回收（零泄漏、零闪烁）。
    let mut retired = false;
    for _ in 0..6 {
        step(&mut g);
        let draws = g.space_draws(Vec3::ZERO, 256.0);
        if draws.gone.contains(&render_id) {
            retired = true;
            break;
        }
    }
    assert!(
        retired,
        "落定后 linger 结束应通过 SpaceDraws::gone 回收网格"
    );
}

#[test]
fn vacuum_ring_torch_breaks_sand_into_space_drop() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 120);
    let sand = g.registry().lookup("base:sand").unwrap();
    let torch = g.registry().lookup("base:torch_floor").unwrap();
    let (key, _) = g
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 20.0 })
        .unwrap();
    g.return_to_ring_entrance(key).unwrap();

    let torch_at = BlockPos::new(4, 0, 10);
    let sand_at = BlockPos::new(4, 2, 10);
    assert!(g.set_space_block(key, torch_at, torch).is_some());
    assert!(g.set_space_block(key, sand_at, sand).is_some());

    for _ in 0..300 {
        step(&mut g);
        if g.space_block(key, sand_at) == Some(AIR) && g.space_falling_count() == 0 {
            break;
        }
    }
    let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    assert!(
        g.loose_items_in(&loc).next().is_some(),
        "大环上沙块撞到火把应碎裂为同一空间的 DropLocation::in_space 掉落物"
    );
}

#[test]
fn garden_ring_falls_under_combined_real_gravity_and_spin() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 120);
    let sand = g.registry().lookup("base:sand").unwrap();
    let key = g.spawn_garden_ring().unwrap();
    g.return_to_ring_entrance(key).unwrap();

    let start = BlockPos::new(2, 4, 10);
    assert!(g.set_space_block(key, start, sand).is_some());
    let mut saw_falling = false;
    for _ in 0..360 {
        step(&mut g);
        if g.space_falling_count() > 0 {
            saw_falling = true;
        } else if saw_falling {
            break;
        }
    }
    assert!(
        saw_falling,
        "主世界花园环上的悬空沙块应按真实外层重力与旋转叠加下落"
    );
    assert_eq!(g.space_block(key, start), Some(AIR));
    assert!(
        find_sand_on_deck(&g, key, sand, 2, 10).is_some(),
        "花园环沙块应真实落定在环面内甲板"
    );
}

#[test]
fn ring_clear_evacuates_midair_sand_to_outer_fleet_with_velocity() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 120);
    let sand = g.registry().lookup("base:sand").unwrap();
    let (key, _) = g
        .spawn_habitat_test_ring(RingSpinMode::Forward { lap_seconds: 15.0 })
        .unwrap();
    g.return_to_ring_entrance(key).unwrap();
    // 等待大环所在位置周围的外层世界区块流式加载完毕，确保拆环交接后外层刚体处于活态而非冻结。
    for _ in 0..300 {
        let p = g.player().body.pos;
        let ready = (-1..=1).all(|dx| {
            (-1..=1).all(|dz| {
                let c = BlockPos::new(
                    p.x.floor() as Coord + dx * 16,
                    p.y.floor() as Coord,
                    p.z.floor() as Coord + dz * 16,
                );
                g.block(c).is_some()
            })
        });
        if ready {
            break;
        }
        step(&mut g);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    let start = BlockPos::new(2, 6, 10);
    assert!(g.set_space_block(key, start, sand).is_some());
    for _ in 0..40 {
        step(&mut g);
        if g.space_falling_count() > 0 {
            break;
        }
    }
    assert_eq!(
        g.space_falling_count(),
        1,
        "拆环前应有 1 个在空中下落的沙块"
    );

    // 拆环时应将未落定沙块经 leave_frame 与 Fleet::spawn_loose 无缝交接给外层刚体。
    assert_eq!(g.clear_rings(), 1);
    assert_eq!(g.space_falling_count(), 0);
    let loose_key = g
        .vehicles()
        .into_iter()
        .next()
        .expect("拆环后未落定沙块应交接为外层无核心刚体");
    let pose0 = g.vehicle_pose(loose_key).expect("外层刚体姿态可用");
    let speed0 =
        (pose0.velocity[0].powi(2) + pose0.velocity[1].powi(2) + pose0.velocity[2].powi(2)).sqrt();
    assert!(
        speed0 > 1.0,
        "拆环离舱交接的外层刚体应携带旋转大环的真实切向初速度，实得速度 {speed0:.3}"
    );
    for _ in 0..10 {
        step(&mut g);
    }
    if let Some(pose1) = g.vehicle_pose(loose_key) {
        let disp = ((pose1.at[0] - pose0.at[0]).powi(2)
            + (pose1.at[1] - pose0.at[1]).powi(2)
            + (pose1.at[2] - pose0.at[2]).powi(2))
        .sqrt();
        assert!(
            disp > 0.1,
            "离舱交接的外层刚体应携带速度继续在世界运动，实得位移 {disp:.3}"
        );
    }
}
