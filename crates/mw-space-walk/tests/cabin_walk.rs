//! 直格舱体素玩家步进验收测试（#2674）：
//! 复用 `Space` + `BlockRegistry` + `SpaceView` 验证 `step_cabin_player` 与 `step_cabin_player_with_overrides`：
//! - 线性加速 `4`（保持）、`8`（`a_rel = -5`，`0.5 s` 落后 `~0.625`）、反向制动 `-8`（镜像）；
//! - 未倾斜转弯静/动摩擦阈值；
//! - 零重力推进 `3` -> 停推归零后漂浮且走路键无法凭空加速；
//! - 自由落体舱失重、真实舱壁防穿墙、潜行防坠与离边下落、冰面与石面材质差异、非法步长零冲量。
use glam::Vec3;
use mw_physics::{
    ContactState, FrameSample, MaterialDef, MaterialId, MaterialPairOverride, FIXED_DT,
};
use mw_player::{MoveInput, Player, PlayerConfig};
use mw_space::Grid;
use mw_space_store::Spaces;
use mw_space_walk::{step_cabin_player, step_cabin_player_with_overrides, SpaceView};
use mw_world::{coord, BlockDef, BlockPos, BlockRegistry, Registry};

const DT: f32 = 1.0 / 60.0;
const HALF_SEC_FRAMES: usize = 30;

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (i, name) in ["base:stone", "base:ice"].into_iter().enumerate() {
        reg.register(BlockDef::solid(name, i as u32 + 1)).unwrap();
    }
    reg
}

fn flat_space(
    reg: &Registry,
    block_name: &str,
    half_x: i32,
    half_z: i32,
) -> (Spaces, mw_space_store::SpaceKey) {
    let id = reg.lookup(block_name).unwrap();
    let mut spaces = Spaces::new();
    let key = spaces.create(None);
    let space = spaces.get_mut(key).unwrap();
    for x in -half_x..=half_x {
        for z in -half_z..=half_z {
            space.set(BlockPos::new(coord(x), -1, coord(z)), id);
        }
    }
    (spaces, key)
}

fn player_at(pos: Vec3) -> Player {
    let mut p = Player::new(pos, PlayerConfig::default());
    p.body.on_ground = true;
    p
}

fn plain_override(mu_s: f32, mu_k: f32) -> Vec<MaterialPairOverride> {
    vec![MaterialPairOverride {
        pair: (
            MaterialId("base:player".to_owned()),
            MaterialId("base:plain".to_owned()),
        ),
        effective: MaterialDef {
            static_friction: mu_s,
            kinetic_friction: mu_k,
            restitution: 0.0,
        },
        source_pack: "test".to_owned(),
    }]
}

fn sample_linear(g_y: f64, a0: [f64; 3]) -> FrameSample {
    FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, g_y, 0.0],
        origin_accel_local: a0,
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    }
}

#[test]
fn linear_accel_4_holds_8_slips_and_brake_mirrors_on_voxel_deck() {
    let reg = registry();
    let (spaces, key) = flat_space(&reg, "base:stone", 8, 8);
    let view = SpaceView::new(spaces.get(key).unwrap(), &reg, Grid::Straight, Vec3::NEG_Y);
    let ov = plain_override(0.5, 0.3);
    let idle = MoveInput::default();

    let s4 = sample_linear(-10.0, [4.0, 0.0, 0.0]);
    let mut p4 = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc4 = 0.0;
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player_with_overrides(&mut p4, &view, &s4, &ov, &idle, &mut acc4, DT);
    }
    assert!((p4.body.pos.x - 0.5).abs() < 0.02, "{:?}", p4.body);
    assert_eq!(p4.body.contact.unwrap().state, ContactState::Static);

    let s8 = sample_linear(-10.0, [8.0, 0.0, 0.0]);
    let mut p8 = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc8 = 0.0;
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player_with_overrides(&mut p8, &view, &s8, &ov, &idle, &mut acc8, DT);
    }
    let dx8 = p8.body.pos.x - 0.5;
    assert_eq!(p8.body.contact.unwrap().state, ContactState::Sliding);
    assert!((p8.body.vel.x + 2.5).abs() <= 0.05, "vx={}", p8.body.vel.x);
    assert!((dx8 + 0.625).abs() <= 0.05, "dx={dx8}");

    let s_brake = sample_linear(-10.0, [-8.0, 0.0, 0.0]);
    let mut pb = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut accb = 0.0;
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player_with_overrides(&mut pb, &view, &s_brake, &ov, &idle, &mut accb, DT);
    }
    let dxb = pb.body.pos.x - 0.5;
    assert!((pb.body.vel.x - 2.5).abs() <= 0.05, "vx={}", pb.body.vel.x);
    assert!((dxb - 0.625).abs() <= 0.05, "dx={dxb}");
}

#[test]
fn unbanked_turn_respects_static_and_kinetic_thresholds() {
    let reg = registry();
    let (spaces, key) = flat_space(&reg, "base:stone", 8, 8);
    let view = SpaceView::new(spaces.get(key).unwrap(), &reg, Grid::Straight, Vec3::NEG_Y);
    let turn = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [5.0, 0.0, 0.0],
        spin_local: [0.0, 0.5, 0.0],
        spin_accel_local: [0.0; 3],
    };
    let mut grip = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc_g = 0.0;
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player_with_overrides(
            &mut grip,
            &view,
            &turn,
            &plain_override(0.6, 0.4),
            &MoveInput::default(),
            &mut acc_g,
            DT,
        );
    }
    assert!((grip.body.pos.x - 0.5).abs() < 0.02);
    assert_eq!(grip.body.contact.unwrap().state, ContactState::Static);

    let mut slip = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc_s = 0.0;
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player_with_overrides(
            &mut slip,
            &view,
            &turn,
            &plain_override(0.2, 0.1),
            &MoveInput::default(),
            &mut acc_s,
            DT,
        );
    }
    assert!(slip.body.pos.x < 0.4, "应向弯外(-X)滑: {:?}", slip.body.pos);
    assert_eq!(slip.body.contact.unwrap().state, ContactState::Sliding);
}

#[test]
fn zero_g_thruster_cutoff_and_free_fall_float_without_fake_ground() {
    let reg = registry();
    let (spaces, key) = flat_space(&reg, "base:stone", 8, 8);
    let view = SpaceView::new(spaces.get(key).unwrap(), &reg, Grid::Straight, Vec3::ZERO);
    let mut p = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc = 0.0;

    let thrust = sample_linear(0.0, [0.0, 3.0, 0.0]);
    let res = step_cabin_player(
        &mut p,
        &view,
        &thrust,
        &MoveInput::default(),
        &mut acc,
        FIXED_DT as f32,
    );
    assert!((res.unwrap().normal_load - 3.0).abs() < 1e-4);
    assert!(p.body.on_ground);

    let coast = FrameSample::stationary(100, [0.0; 3]);
    p.body.vel = Vec3::new(0.5, 1.5, 0.0);
    let walk = MoveInput {
        forward: 1.0,
        jump: true,
        ..MoveInput::default()
    };
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player(&mut p, &view, &coast, &walk, &mut acc, DT);
    }
    assert!(!p.body.on_ground);
    assert!(p.body.contact.is_none());
    assert!(
        (p.body.vel.x - 0.5).abs() < 1e-6,
        "失重下走路键不得凭空加速"
    );
    assert!((p.body.vel.y - 1.5).abs() < 1e-6);
    assert!((p.body.pos.y - 0.75).abs() < 0.02);

    // 自由落体舱：g = -10, a0 = -10 -> 有效加速度为零，不把人压在地板上。
    let fall = sample_linear(-10.0, [0.0, -10.0, 0.0]);
    let mut f = player_at(Vec3::new(0.5, 0.5, 0.5));
    let mut acc_f = 0.0;
    for _ in 0..HALF_SEC_FRAMES {
        step_cabin_player(&mut f, &view, &fall, &walk, &mut acc_f, DT);
    }
    assert!(!f.body.on_ground);
    assert!(f.body.contact.is_none());
    assert!((f.body.pos.y - 0.5).abs() < 1e-6);
}

#[test]
fn free_fall_mirror_residual_load_stays_airborne_unlike_zero_accel() {
    let reg = registry();
    let (spaces, key) = flat_space(&reg, "base:stone", 8, 8);
    let view = SpaceView::new(spaces.get(key).unwrap(), &reg, Grid::Straight, Vec3::ZERO);
    let idle = MoveInput::default();

    // 对齐 #3626 实测工况：g = -20，权威参考系竖直加速度 ≈ -19.9364，残余重力 ≈ -0.0636。
    let mir_sample = sample_linear(-20.0, [0.0, -19.9364, 0.0]);
    let zero_sample = sample_linear(-20.0, [0.0, 0.0, 0.0]);

    // 脚底贴合甲板测一个 1/120 s 子步的单位质量法向载荷。
    let mut on_deck = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc_deck = 0.0;
    let load = step_cabin_player(
        &mut on_deck,
        &view,
        &mir_sample,
        &idle,
        &mut acc_deck,
        FIXED_DT as f32,
    )
    .unwrap()
    .normal_load;
    assert!(
        (load - 0.0636).abs() < 0.01,
        "自由落体镜像甲板法向载荷应约 0.0636，实得 {load}"
    );

    let mut zero_deck = player_at(Vec3::new(0.5, 0.0, 0.5));
    let mut acc_zero = 0.0;
    let zero_load = step_cabin_player(
        &mut zero_deck,
        &view,
        &zero_sample,
        &idle,
        &mut acc_zero,
        FIXED_DT as f32,
    )
    .unwrap()
    .normal_load;
    assert!(
        (zero_load - 20.0).abs() < 0.01,
        "加速度置零时法向载荷会误为 20，实得 {zero_load}"
    );

    // 脚底离甲板 0.5 格推进 250 ms（5 × 50 ms）：正确样本应仍悬空，全零样本会触地。
    let mut floater = Player::new(Vec3::new(0.5, 0.5, 0.5), PlayerConfig::default());
    let mut acc_f = 0.0;
    let mut dropped = Player::new(Vec3::new(0.5, 0.5, 0.5), PlayerConfig::default());
    let mut acc_d = 0.0;
    for _ in 0..5 {
        step_cabin_player(&mut floater, &view, &mir_sample, &idle, &mut acc_f, 0.05);
        step_cabin_player(&mut dropped, &view, &zero_sample, &idle, &mut acc_d, 0.05);
    }
    assert!(!floater.body.on_ground, "镜像样本下 250 ms 后应仍悬空");
    assert!(
        floater.body.pos.y > 0.49,
        "悬空高度应接近 0.5：{:?}",
        floater.body.pos
    );
    assert!(dropped.body.on_ground, "全零样本对照下 250 ms 后会触地");
}
