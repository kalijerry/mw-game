//! 装配方块与无核心下落体擦过方块棱边（墙顶、竖井、门框、悬挑、其他装配体）时须顺滑无卡滞。
mod common;

use common::{at, slab, Land, DT};
use mw_motion::{Pose, Quat};
use mw_vehicle::{Cell, Cell3, Grid, Tune, World};

const PHASES: &[f64] = &[
    6.0, 6.001, 6.005, 6.01, 6.02, 6.05, 6.1, 6.25, 6.5, 7.0, 9.90, 9.95, 10.0, 10.05, 10.10,
    10.15, 10.20, 10.25,
];

fn free_fall_world() -> World {
    World::new(
        DT,
        Tune {
            break_craft: false,
            break_ground: false,
            air: 0.0,
            ..Tune::default()
        },
    )
}

fn spin_mag(p: &Pose) -> f64 {
    (p.spin[0].powi(2) + p.spin[1].powi(2) + p.spin[2].powi(2)).sqrt()
}

fn assert_smooth_drop(label: &str, grid: &Grid, x0: f64, loose: bool, land: &Land, phases: &[f64]) {
    let g_step = f64::from(Tune::default().gravity * DT);
    for &y0 in phases {
        let mut w = free_fall_world();
        let id = if loose {
            w.add_loose(grid.clone(), &at(x0, y0, 0.0)).unwrap()
        } else {
            w.add(grid.clone(), &at(x0, y0, 0.0)).unwrap()
        };
        let mut prev_vy = 0.0;
        let mut max_dv = 0.0f64;
        let mut max_spin = 0.0f64;
        let mut max_dx = 0.0f64;
        for _ in 0..180 {
            w.step(land);
            let p = w.pose(id).unwrap();
            if p.at[1] > 1.2 {
                let dv_up = p.velocity[1] - (prev_vy - g_step);
                max_dv = max_dv.max(dv_up);
                max_spin = max_spin.max(spin_mag(&p));
                max_dx = max_dx.max((p.at[0] - x0).abs());
            }
            prev_vy = p.velocity[1];
        }
        let fin = w.pose(id).unwrap();
        assert!(
            max_dv < 0.02,
            "{label} y0={y0}: 擦边出现向上减速 dv_up={max_dv:.4}"
        );
        assert!(
            max_spin < 0.01,
            "{label} y0={y0}: 擦边出现虚假角速度 spin={max_spin:.4}"
        );
        assert!(
            max_dx < 0.01,
            "{label} y0={y0}: 擦边出现横向弹偏 dx={max_dx:.4}"
        );
        assert!(
            fin.at[1] < 1.2 && fin.at[1] > -0.05,
            "{label} y0={y0}: 未落至地面 fin={:?}",
            fin.at
        );
    }
}

fn l_shape() -> Grid {
    let block = Cell::block(1.0, 60.0);
    let mut g = Grid::new();
    for cell in [[0, 0, 0], [1, 0, 0], [1, 1, 0], [1, 2, 0]] {
        g.set(cell, block);
    }
    g
}

#[test]
fn assembled_and_loose_blocks_graze_single_wall_smoothly_across_phases() {
    let wall =
        Land::new(|c: Cell3| c[1] < 0 || (c[0] == 1 && c[2] == 0 && (0..=5).contains(&c[1])));
    let unit = slab([1, 1, 1], Cell::block(1.0, 60.0));
    for gap in [0.0, 0.01, 0.05] {
        assert_smooth_drop("craft 1x1 wall", &unit, -gap, false, &wall, PHASES);
    }
    assert_smooth_drop("loose 1x1 wall", &unit, 0.0, true, &wall, PHASES);
}

#[test]
fn assembled_and_loose_blocks_drop_cleanly_through_narrow_shafts() {
    let shaft2 = Land::new(|c: Cell3| {
        c[1] < 0 || ((c[0] == 1 || c[0] == -1) && c[2] == 0 && (0..=5).contains(&c[1]))
    });
    let shaft4 = Land::new(|c: Cell3| {
        c[1] < 0
            || ((0..=5).contains(&c[1])
                && (((c[0] == 1 || c[0] == -1) && c[2] == 0)
                    || (c[0] == 0 && (c[2] == 1 || c[2] == -1))))
    });
    let unit = slab([1, 1, 1], Cell::block(1.0, 60.0));
    assert_smooth_drop("craft 1x1 shaft2", &unit, 0.0, false, &shaft2, PHASES);
    assert_smooth_drop("craft 1x1 shaft4", &unit, 0.0, false, &shaft4, PHASES);
    assert_smooth_drop("loose 1x1 shaft4", &unit, 0.0, true, &shaft4, PHASES);
}

#[test]
fn multiblock_crafts_graze_ledge_without_snagging() {
    let wall =
        Land::new(|c: Cell3| c[1] < 0 || (c[0] == 1 && c[2] == 0 && (0..=5).contains(&c[1])));
    let box2 = slab([2, 2, 2], Cell::block(1.0, 60.0));
    assert_smooth_drop("craft 2x2x2 wall", &box2, -1.0, false, &wall, PHASES);
    let shape_l = l_shape();
    assert_smooth_drop("craft L-shape wall", &shape_l, -1.0, false, &wall, PHASES);
}

#[test]
fn craft_grazing_another_craft_falls_smoothly() {
    let floor = Land::flat();
    let unit = slab([1, 1, 1], Cell::block(1.0, 60.0));
    let pillar = slab([1, 5, 1], Cell::block(1.0, 60.0));
    let g_step = f64::from(Tune::default().gravity * DT);
    for &y0 in &[5.0, 5.01, 6.0, 9.0, 9.05] {
        let mut w = free_fall_world();
        w.add_loose(pillar.clone(), &at(1.0, 0.0, 0.0)).unwrap();
        let a = w.add(unit.clone(), &at(0.0, y0, 0.0)).unwrap();
        let mut prev_vy = 0.0;
        let mut max_dv = 0.0f64;
        let mut max_spin = 0.0f64;
        for _ in 0..140 {
            w.step(&floor);
            let p = w.pose(a).unwrap();
            if p.at[1] > 1.2 {
                max_dv = max_dv.max(p.velocity[1] - (prev_vy - g_step));
                max_spin = max_spin.max(spin_mag(&p));
            }
            prev_vy = p.velocity[1];
        }
        let fin = w.pose(a).unwrap();
        assert!(fin.at[1].abs() < 0.05, "y0={y0}: fin={:?}", fin.at);
        assert!(max_dv < 0.02, "y0={y0}: craft-vs-craft dv_up={max_dv:.4}");
        assert!(
            max_spin < 0.01,
            "y0={y0}: craft-vs-craft spin={max_spin:.4}"
        );
    }
}

#[test]
fn horizontal_doorway_and_rising_overhang_graze_smoothly() {
    let unit = slab([1, 1, 1], Cell::block(1.0, 60.0));
    let zero_g = || {
        World::new(
            DT,
            Tune {
                gravity: 0.0,
                air: 0.0,
                break_craft: false,
                break_ground: false,
                ..Tune::default()
            },
        )
    };
    let doorway = Land::new(|c: Cell3| c == [5, 0, 1]);
    let mut w = zero_g();
    let id = w
        .add(
            unit.clone(),
            &Pose {
                velocity: [12.0, 0.0, 0.0],
                ..at(0.0, 0.0, 0.0)
            },
        )
        .unwrap();
    for _ in 0..60 {
        w.step(&doorway);
        let p = w.pose(id).unwrap();
        assert!((p.velocity[0] - 12.0).abs() < 0.02, "水平擦门框减速：{p:?}");
        assert!(spin_mag(&p) < 0.01, "水平擦门框产生旋转：{p:?}");
    }
    assert!((w.pose(id).unwrap().at[0] - 12.0).abs() < 0.05);

    let overhang = Land::new(|c: Cell3| c == [1, 5, 0]);
    let mut w = zero_g();
    let id = w
        .add(
            unit,
            &Pose {
                velocity: [0.0, 12.0, 0.0],
                ..at(0.0, 0.0, 0.0)
            },
        )
        .unwrap();
    for _ in 0..60 {
        w.step(&overhang);
        let p = w.pose(id).unwrap();
        assert!((p.velocity[1] - 12.0).abs() < 0.02, "上升擦悬挑减速：{p:?}");
        assert!(spin_mag(&p) < 0.01, "上升擦悬挑产生旋转：{p:?}");
    }
    assert!((w.pose(id).unwrap().at[1] - 12.0).abs() < 0.05);
}

#[test]
fn rotated_craft_clears_when_disjoint_and_clips_when_overlapping() {
    let wall =
        Land::new(|c: Cell3| c[1] < 0 || (c[0] == 1 && c[2] == 0 && (0..=5).contains(&c[1])));
    let unit = slab([1, 1, 1], Cell::block(1.0, 60.0));
    let half = (30.0_f64.to_radians()) * 0.5;
    let rot_z30 = Quat([0.0, 0.0, half.sin(), half.cos()]);
    let g_step = f64::from(Tune::default().gravity * DT);

    let mut w = free_fall_world();
    let clear = w
        .add(
            unit.clone(),
            &Pose {
                at: [-0.5, 10.0, 0.0],
                turn: rot_z30,
                ..Pose::REST
            },
        )
        .unwrap();
    let mut prev_vy = 0.0;
    for _ in 0..90 {
        w.step(&wall);
        let p = w.pose(clear).unwrap();
        if p.at[1] > 2.0 {
            let dv_up = p.velocity[1] - (prev_vy - g_step);
            assert!(dv_up < 0.02, "旋转未重叠却卡滞 dv_up={dv_up:.4}");
            assert!(spin_mag(&p) < 0.01, "旋转未重叠却起转");
        }
        prev_vy = p.velocity[1];
    }

    let mut w = free_fall_world();
    let clip = w
        .add(
            unit,
            &Pose {
                at: [0.2, 10.0, 0.0],
                turn: rot_z30,
                ..Pose::REST
            },
        )
        .unwrap();
    let mut max_spin = 0.0f64;
    for _ in 0..90 {
        w.step(&wall);
        max_spin = max_spin.max(spin_mag(&w.pose(clip).unwrap()));
    }
    assert!(max_spin > 2.0, "旋转真实碰角应触发翻滚：{max_spin:.3}");
}

#[test]
fn loose_multiblock_slab_flush_with_coplanar_ledge_drops_without_snagging() {
    // 复现 #4029：多格无核心下落体底面与周围台阶顶面（y = 6）齐平，正下方全空。
    // 相邻共面台阶不得产生 dist < 0 的竖向幽灵接触把下落体卡死在原地。
    let ledge = Land::new(|c: Cell3| {
        c[1] < 0
            || (c[1] == 5 && ((c[2] == 1 && (0..=2).contains(&c[0])) || (c[0] == -1 && c[2] == 0)))
    });
    let wide = slab([2, 2, 1], Cell::block(1.0, 60.0));
    assert_smooth_drop("loose 2x2x1 flush ledge", &wide, 0.0, true, &ledge, &[6.0]);
    assert_smooth_drop("craft 2x2x1 flush ledge", &wide, 0.0, false, &ledge, &[6.0]);
    // 同步核对真实底面支撑仍可稳稳托住，不会穿地。
    let mut w = free_fall_world();
    let id = w.add_loose(wide, &at(0.0, 6.0, 0.0)).unwrap();
    for _ in 0..240 {
        w.step(&ledge);
    }
    let fin = w.pose(id).unwrap();
    assert!(fin.at[1].abs() < 0.02, "应稳落至 y=0 地面：{:?}", fin.at);
}
