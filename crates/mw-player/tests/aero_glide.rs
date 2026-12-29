//! 气动滑翔翼集成测试：俯仰动能转换、失速下沉、烟花火箭推进、1 格孔洞穿行与撞墙伤害。

use glam::{DVec3, Vec3};
use mw_coord::Coord;
use mw_player::testing::GridView;
use mw_player::{
    step_aero_glide, wall_impact_damage, AeroGlideConfig, Body, FireworkBoost, MoveInput,
    PlayerConfig, Posture,
};

fn cfg_with_wing() -> PlayerConfig {
    PlayerConfig {
        aero_glide: true,
        ..PlayerConfig::default()
    }
}

fn fly_airborne_body(pos: [f64; 3], cfg: &PlayerConfig) -> Body {
    let mut b = Body::new(DVec3::from_array(pos), cfg);
    b.on_ground = false;
    b.gliding = true;
    b.prone = true;
    b.vel = Vec3::new(0.0, -1.0, -6.0);
    b
}

#[test]
fn dive_converts_height_to_speed_and_pull_up_recovers_altitude() {
    let world = GridView::flat();
    let cfg = cfg_with_wing();
    let mut body = fly_airborne_body([0.5, 80.0, 0.5], &cfg);
    let dt = 1.0 / 60.0;
    let idle = MoveInput::default();

    // 俯冲 2.0 秒加速
    for _ in 0..120 {
        body.step_with_pitch(&world, &cfg, 0.0, -0.65, &idle, dt);
    }
    let bottom_y = body.pos.y;
    let dive_speed = body.vel.length();
    assert!(bottom_y < 68.0, "俯冲应明显下降: bottom_y={bottom_y}");
    assert!(dive_speed > 20.0, "俯冲应明显加速: dive_speed={dive_speed}");

    // 抬头拉升 1.5 秒把动能换回高度
    let mut peak_y = bottom_y;
    for _ in 0..90 {
        body.step_with_pitch(&world, &cfg, 0.0, 0.55, &idle, dt);
        peak_y = peak_y.max(body.pos.y);
    }
    let gained = peak_y - bottom_y;
    assert!(gained > 8.0, "抬头拉升应显著恢复高度: gained={gained}");
    assert!(
        peak_y < 80.0,
        "不得凭空超过初始高度形成永动机: peak_y={peak_y}"
    );
}

#[test]
fn low_speed_stall_sinks_naturally() {
    let cfg = AeroGlideConfig::default();
    let mut vel = Vec3::new(0.0, 0.0, -1.0);
    for _ in 0..60 {
        vel = step_aero_glide(vel, 0.0, 0.1, &cfg, None, 1.0 / 60.0);
    }
    assert!(vel.y < -5.0, "低速失速应自然下沉: vel={vel:?}");
}

#[test]
fn double_jump_opens_and_landing_closes_glide() {
    let world = GridView::flat();
    let cfg = cfg_with_wing();
    let mut body = Body::new(DVec3::new(0.5, 0.0, 0.5), &cfg);
    body.on_ground = true;
    let dt = 1.0 / 60.0;
    let jump = MoveInput {
        jump: true,
        ..Default::default()
    };
    let idle = MoveInput::default();

    // 起跳帧不应立即张翼
    body.step_with_pitch(&world, &cfg, 0.0, 0.0, &jump, dt);
    assert!(!body.gliding);
    // 松开并越过土狼时间
    for _ in 0..10 {
        body.step_with_pitch(&world, &cfg, 0.0, 0.0, &idle, dt);
    }
    assert!(!body.on_ground);
    // 空中第二次按跳张翼
    let rep = body.step_with_pitch(&world, &cfg, 0.0, 0.0, &jump, dt);
    assert!(body.gliding);
    assert_eq!(rep.glide_toggled, Some(true));
    assert_eq!(body.posture(), Posture::Prone);

    // 落回地面自动收翼
    for _ in 0..180 {
        body.step_with_pitch(&world, &cfg, 0.0, 0.0, &idle, dt);
        if body.on_ground {
            break;
        }
    }
    assert!(body.on_ground);
    assert!(!body.gliding);
}

#[test]
fn tier3_firework_boost_flies_through_one_block_hole() {
    let mut world = GridView::flat();
    // 在 z = -6 建一面墙，仅在 y = 10 处留 1 格高孔洞（y = 9 和 y = 11 为实心）。
    for x in -3..=3 {
        for y in 7..=13 {
            if !(x == 0 && y == 10) {
                world.block(x as Coord, y as Coord, -6 as Coord);
            }
        }
    }
    // 3 档火箭在 1 格洞（y=10）入口处起推，平飞穿行。
    let cfg = cfg_with_wing();
    let mut body = fly_airborne_body([0.5, 10.2, 0.5], &cfg);
    body.vel = Vec3::new(0.0, 0.0, -6.0);
    assert!(body.set_glide_boost(FireworkBoost::from_tier(3, [1.0, 0.3, 0.2])));
    let idle = MoveInput::default();
    for _ in 0..45 {
        body.step_with_pitch(&world, &cfg, 0.0, 0.0, &idle, 1.0 / 60.0);
    }
    assert!(
        body.pos.z < -7.0,
        "应借助 3 档火箭穿过 1 格洞: z={}",
        body.pos.z
    );
    assert!(
        body.vel.length() > 25.0,
        "3 档火箭应保持高速推进: vel={:?}",
        body.vel
    );
    assert!(body.glide_boost.is_some(), "3.2s 火箭在 0.75s 后应仍在推进");
}

#[test]
fn wall_impact_hurts_only_above_safe_speed_drop() {
    let cfg = AeroGlideConfig::default();
    assert_eq!(wall_impact_damage(20.0, 18.0, &cfg), 0, "低角擦墙应免伤");
    assert!(
        wall_impact_damage(30.0, 0.0, &cfg) >= 8,
        "高速撞墙应显著扣血"
    );

    let mut world = GridView::flat();
    for x in -2..=2 {
        for y in 8..=13 {
            world.block(x as Coord, y as Coord, -4 as Coord);
        }
    }
    let cfg = cfg_with_wing();
    let mut body = fly_airborne_body([0.5, 10.2, 0.5], &cfg);
    body.vel = Vec3::new(0.0, 0.0, -30.0);
    let mut hit = None;
    for _ in 0..20 {
        let rep = body.step_with_pitch(&world, &cfg, 0.0, 0.0, &MoveInput::default(), 1.0 / 60.0);
        if rep.wall_impact.is_some() {
            hit = rep.wall_impact;
            break;
        }
    }
    let impact = hit.expect("高速撞墙应触发 wall_impact");
    assert!(impact.damage >= 5);
    assert_eq!(impact.axis, 2);
}
