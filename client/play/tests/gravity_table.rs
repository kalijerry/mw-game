//! 单机统一维度重力表（`mw_physics::GravityTable`）回归测试：
//! - 零重力维度放置悬空沙块不触发沿 `-Y` 下落，恢复重力后正常下落并落地；
//! - 低重力维度下玩家、掉落物、车队与体素重力模拟共享同一重力加速度 `g`；
//! - 维度切换后活动维度的重力自动同步至各子系统。
mod kit;
use kit::{cfg, run};
use mw_items::{ItemId, ItemStack};
use mw_physics::{GravityField, UniformGravity};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, Coord, AIR};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

fn step(game: &mut VoxelGame, dt: f32) {
    game.frame(&FrameInput::default(), dt);
}

fn ground_y(game: &VoxelGame, x: Coord, z: Coord, from: Coord) -> Coord {
    (0..from)
        .rev()
        .find(|&y| game.block(BlockPos::new(x, y, z)).is_some_and(|b| b != AIR))
        .expect("脚下应有实心地面")
}

#[test]
fn zero_gravity_dimension_does_not_drop_floating_sand() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let main = DimensionId::main().as_str().to_owned();
    g.set_dimension_gravity(main.clone(), UniformGravity::zero());

    assert_eq!(g.active_gravity(), UniformGravity::zero());
    assert_eq!(g.voxel_physics_gravity(), [0.0, 0.0, 0.0]);
    assert_eq!(g.player().cfg.gravity, 0.0);
    assert_eq!(
        g.fleet_gravity_sample([0.0; 3], 0).unwrap().accel,
        [0.0, 0.0, 0.0]
    );

    let sand = g.registry().lookup("base:sand").expect("沙已登记");
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as Coord + 2, f.z.floor() as Coord);
    let top = f.y.floor() as Coord + 8;
    let ground = ground_y(&g, x, z, top);
    // 地面上可能长着草丛：沙子落在上面会碎成掉落物，不是这里要看的事，先清掉。
    let tuft = g.registry().lookup("base:grass_tuft").expect("草丛已登记");
    let ground = if g.block(BlockPos::new(x, ground, z)) == Some(tuft) {
        g.set_block(BlockPos::new(x, ground, z), AIR);
        ground - 1
    } else {
        ground
    };
    let start = BlockPos::new(x, top, z);
    let rest = BlockPos::new(x, ground + 1, z);
    g.set_block(start, sand);

    for _ in 0..120 {
        step(&mut g, 1.0 / 60.0);
    }
    assert_eq!(
        g.block(start),
        Some(sand),
        "零重力维度下悬空沙块不得沿 -Y 下落"
    );
    assert!(g.vehicles().is_empty(), "零重力维度下不得生成下落刚体");

    // 恢复标准重力后，此前入队的悬空沙块应开始下落并落回地面。
    g.set_dimension_gravity(main, UniformGravity::overworld());
    assert_eq!(g.voxel_physics_gravity(), [0.0, -20.0, 0.0]);
    for _ in 0..360 {
        step(&mut g, 1.0 / 60.0);
        if g.block(rest) == Some(sand) && g.vehicles().is_empty() {
            break;
        }
    }
    assert_eq!(g.block(start), Some(AIR), "恢复重力后原格应腾空");
    assert_eq!(g.block(rest), Some(sand), "恢复重力后沙块应落定在地面");
}

#[test]
fn low_gravity_dimension_shares_same_g_across_player_drops_fleet_and_voxel_sim() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let low = UniformGravity::new(20.0, 0.25, [0.0, -1.0, 0.0]).unwrap();
    let expected = low.sample(DimensionId::main().as_str(), [0.0; 3], 0).accel;
    assert_eq!(expected, [0.0, -5.0, 0.0]);

    g.set_dimension_gravity(DimensionId::main().as_str(), low);
    assert_eq!(g.active_gravity(), low);
    assert_eq!(g.voxel_physics_gravity(), expected);
    assert!((g.player().cfg.gravity - 5.0).abs() < 1e-6);
    assert_eq!(g.fleet_gravity_sample([0.0; 3], 0).unwrap().accel, expected);

    // 检验普通世界掉落物按统一低重力 g = 5.0 自由落体（而非写死 g = 20.0）。
    let f = g.player().body.pos;
    let drop_at = [f.x as f32 + 3.0, f.y as f32 + 12.0, f.z as f32];
    g.drop_item(drop_at, ItemStack::new(ItemId(0), 1), 64, 10.0);
    let init_vy = g.loose_items().next().expect("应生成测试掉落物").vel[1];
    let frames = 15;
    let dt = 1.0 / 60.0;
    for _ in 0..frames {
        step(&mut g, dt);
    }
    let after_vy = g.loose_items().next().expect("掉落物仍在空中").vel[1];
    let dv = after_vy - init_vy;
    let expected_dv = -5.0 * (frames as f32 * dt);
    assert!(
        (dv - expected_dv).abs() < 0.4,
        "掉落物速度变化应匹配低重力 g=5.0：实得 {dv:.3}，期望 {expected_dv:.3}"
    );

    // 检验玩家空中自由落体加速度同样匹配低重力 g = 5.0。
    let high = [f.x, f.y + 12.0, f.z];
    g.teleport(high);
    step(&mut g, dt);
    let vy0 = g.player().body.vel.y;
    for _ in 0..frames {
        step(&mut g, dt);
    }
    let vy1 = g.player().body.vel.y;
    let player_dv = vy1 - vy0;
    assert!(
        (player_dv - expected_dv).abs() < 0.4,
        "玩家自由落体速度变化应匹配低重力 g=5.0：实得 {player_dv:.3}，期望 {expected_dv:.3}"
    );
}

#[test]
fn switching_dimensions_syncs_gravity_from_table() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 120);
    let orbit = DimensionId::parse("base:orbit").unwrap();
    g.set_dimension_gravity(orbit.as_str(), UniformGravity::zero());
    g.create_dimension(DimensionDef {
        id: orbit.clone(),
        pin: GeneratorPin::default(),
        spawn: None,
    })
    .unwrap();

    assert_eq!(g.voxel_physics_gravity(), [0.0, -20.0, 0.0]);
    g.switch_dimension(&orbit).unwrap();
    assert_eq!(g.active_gravity(), UniformGravity::zero());
    assert_eq!(g.voxel_physics_gravity(), [0.0, 0.0, 0.0]);
    assert_eq!(g.player().cfg.gravity, 0.0);
    assert_eq!(
        g.fleet_gravity_sample([0.0; 3], 0).unwrap().accel,
        [0.0, 0.0, 0.0]
    );

    g.switch_dimension(&DimensionId::main()).unwrap();
    assert_eq!(g.active_gravity(), UniformGravity::overworld());
    assert_eq!(g.voxel_physics_gravity(), [0.0, -20.0, 0.0]);
    assert!((g.player().cfg.gravity - 20.0).abs() < 1e-6);
    assert_eq!(
        g.fleet_gravity_sample([0.0; 3], 0).unwrap().accel,
        [0.0, -20.0, 0.0]
    );
}
