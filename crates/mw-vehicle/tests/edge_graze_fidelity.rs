//! 棱边接触过滤不能破坏真实物理：轻微搭边翻滚、柱顶稳停、竖直叠放、微重力、纯旋转撞墙与斜向碰壁。
mod common;

use common::{at, run, slab, Land, DT};
use mw_motion::Pose;
use mw_vehicle::{Cell, Cell3, Tune, World};

fn spin_mag(p: &Pose) -> f64 {
    (p.spin[0].powi(2) + p.spin[1].powi(2) + p.spin[2].powi(2)).sqrt()
}

fn clean_world(gravity: f32) -> World {
    World::new(
        DT,
        Tune {
            gravity,
            air: 0.0,
            break_craft: false,
            break_ground: false,
            ..Tune::default()
        },
    )
}

#[test]
fn real_slight_overlap_catches_ledge_and_tumbles() {
    let wall =
        Land::new(|c: Cell3| c[1] < 0 || (c[0] == 1 && c[2] == 0 && (0..=5).contains(&c[1])));
    let mut w = clean_world(Tune::default().gravity);
    let id = w
        .add(
            slab([1, 1, 1], Cell::block(1.0, 60.0)),
            &at(0.05, 10.0, 0.0),
        )
        .unwrap();
    let mut max_spin = 0.0f64;
    for _ in 0..120 {
        w.step(&wall);
        max_spin = max_spin.max(spin_mag(&w.pose(id).unwrap()));
    }
    assert!(max_spin > 2.0, "真实搭边 0.05 格应挂边翻滚：{max_spin:.3}");
}

#[test]
fn unit_craft_lands_squarely_on_unit_pillar() {
    let pillar = Land::new(|c: Cell3| c[0] == 0 && c[2] == 0 && (0..=5).contains(&c[1]));
    let mut w = clean_world(Tune::default().gravity);
    let id = w
        .add(slab([1, 1, 1], Cell::block(1.0, 60.0)), &at(0.0, 10.0, 0.0))
        .unwrap();
    run(&mut w, &pillar, 200);
    let p = w.pose(id).unwrap();
    assert!(
        (p.at[1] - 6.0).abs() < 0.01,
        "1x1 精准落柱顶应稳停在 y=6：{:?}",
        p.at
    );
    assert!(w.status(id).unwrap().asleep, "停稳后应休眠");
}

#[test]
fn three_assembled_crafts_stack_stably_without_sinking() {
    let floor = Land::flat();
    let unit = slab([1, 1, 1], Cell::block(1.0, 60.0));
    let mut w = clean_world(Tune::default().gravity);
    let a = w.add(unit.clone(), &at(0.0, 0.1, 0.0)).unwrap();
    let b = w.add(unit.clone(), &at(0.0, 1.3, 0.0)).unwrap();
    let c = w.add(unit, &at(0.0, 2.6, 0.0)).unwrap();
    run(&mut w, &floor, 260);
    for (idx, (id, expect_y)) in [(a, 0.0), (b, 1.0), (c, 2.0)].into_iter().enumerate() {
        let p = w.pose(id).unwrap();
        assert!(
            (p.at[1] - expect_y).abs() < 0.015,
            "第 {idx} 块叠放高度偏移：{:?}（期望 {expect_y}）",
            p.at
        );
        assert!(w.status(id).unwrap().asleep, "第 {idx} 块应休眠");
    }
}

#[test]
fn microgravity_landing_and_pure_rotation_into_wall_stay_accurate() {
    let floor = Land::flat();
    let unit = slab([1, 1, 1], Cell::block(1.0, 60.0));
    let mut w = clean_world(0.2);
    let id = w.add(unit.clone(), &at(0.0, 0.05, 0.0)).unwrap();
    run(&mut w, &floor, 240);
    let p = w.pose(id).unwrap();
    assert!(
        p.at[1] >= -0.005 && p.at[1] <= 0.05,
        "微重力落地异常：{:?}",
        p.at
    );

    let wall = Land::new(|c: Cell3| c[0] == 1 && c[2] == 0 && (0..=5).contains(&c[1]));
    let mut w = clean_world(0.0);
    let id = w
        .add(
            unit,
            &Pose {
                spin: [0.0, 0.0, -6.0],
                ..at(-0.02, 2.0, 0.0)
            },
        )
        .unwrap();
    run(&mut w, &wall, 10);
    let oc = w.origin_and_center(id).unwrap();
    assert!(
        oc.center_vel[0] < -0.5,
        "纯旋转撞墙质心应向 -x 弹开：{oc:?}"
    );
    assert!(oc.spin[2] > -3.0, "纯旋转撞墙应消耗/反转角速度：{oc:?}");
}

#[test]
fn diagonal_side_wall_hit_near_top_corner_does_not_bounce_upward() {
    let wall =
        Land::new(|c: Cell3| c[1] < 0 || (c[0] == 1 && c[2] == 0 && (0..=5).contains(&c[1])));
    let mut w = clean_world(Tune::default().gravity);
    // 位于墙顶上方 0.05 格、左侧 0.02 格，以 vx=+2, vy=-12 斜向落入墙侧面而非顶面。
    let id = w
        .add(
            slab([1, 1, 1], Cell::block(1.0, 60.0)),
            &Pose {
                velocity: [2.0, -12.0, 0.0],
                ..at(-0.02, 6.05, 0.0)
            },
        )
        .unwrap();
    let mut prev_vy = -12.0;
    let g_step = f64::from(Tune::default().gravity * DT);
    for step in 1..=6 {
        w.step(&wall);
        let p = w.pose(id).unwrap();
        let dv_up = p.velocity[1] - (prev_vy - g_step);
        // 撞击侧面时允许真实库仑滑动摩擦（μ·Jn ≈ 1.7），但不应出现未对齐时的虚假上弹（> 5.0）。
        assert!(
            dv_up < 2.2,
            "step={step}: 斜向撞墙侧面不应产生虚假上弹 dv_up={dv_up:.3}, vel={:?}",
            p.velocity
        );
        assert!(
            p.velocity[0] > -1.0,
            "step={step}: 不应被斜向角法线猛烈弹偏：{:?}",
            p.velocity
        );
        prev_vy = p.velocity[1];
    }
    let fin = w.pose(id).unwrap();
    assert!(fin.at[0] <= 0.01, "不应穿透墙侧面：{:?}", fin.at);
    assert!(fin.at[1] < 5.0, "应继续顺墙下落：{:?}", fin.at);
}
