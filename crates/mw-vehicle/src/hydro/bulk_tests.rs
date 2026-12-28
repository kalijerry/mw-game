//! 分块汇总和逐格逐面算的对照。
use super::*;
use crate::body::Frame;
use crate::cell::{Cell, Cell3};
use crate::hydro_geom::water_footprint;
use crate::tune::Tune;
use crate::{aero_drag, Grid, Ground, World};
use mw_motion::{Pose, Quat};
use mw_physics::UniformMedium;

const DT: f32 = 1.0 / 120.0;

struct Sea;

impl Ground for Sea {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < -200
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, _: Cell3, _: i32) -> Option<f32> {
        Some(0.0)
    }
}

/// 只有 `z < 3` 有水：块里水面不一致时要退回逐格。
struct Shore;

impl Ground for Shore {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < -200
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, at: Cell3, _: i32) -> Option<f32> {
        (at[2] < 3).then_some(0.0)
    }
}

/// 带隔舱和中层甲板、顶上敞口的钢壳船。
fn hull() -> Grid {
    let steel = Cell::block(1.56, 120.0).with_physics(0.2, 1.05, true);
    let mut g = Grid::new();
    let [l, h, w] = [70, 14, 24];
    for x in 0..l {
        for y in 0..h {
            for z in 0..w {
                let shell = z == 0 || z == w - 1 || y == 0 || x == 0 || x == l - 1;
                let inner = x % 12 == 0 || (y == 7 && x < 30);
                if shell || inner {
                    g.set([x, y, z], steel);
                }
            }
        }
    }
    g
}

struct Run {
    status: HydroStatus,
    buoyancy: [Vector; 2],
    water: [Vector; 2],
    air: [Vector; 2],
}

fn pose(y: f64, roll: f64, pitch: f64) -> Pose {
    let (sr, cr) = (roll * 0.5).sin_cos();
    let (sp, cp) = (pitch * 0.5).sin_cos();
    Pose {
        at: [-35.0, y, -12.0],
        turn: Quat([sr * cp, sr * sp, cr * sp, cr * cp]),
        velocity: [6.0, -1.0, 2.0],
        spin: [0.05, 0.08, -0.04],
    }
}

fn near(a: f32, b: f32, slack: f32, what: &str) {
    assert!((a - b).abs() <= slack, "{what}: 分块 {a}，逐格 {b}");
}

fn close(a: Vector, b: Vector, rel: f32, what: &str) {
    let slack = rel * b.length() + 1e-2;
    assert!((a - b).length() <= slack, "{what}: 分块 {a:?}，逐格 {b:?}");
}

#[test]
fn bulk_matches_per_cell() {
    let poses = [
        pose(-5.2, 0.0, 0.0),
        pose(-5.2, 0.2, 0.05),
        pose(-7.5, -0.6, 0.15),
        pose(-40.0, 0.3, 0.3),
        pose(2.0, 0.0, 0.0),
        pose(-3.0, 1.4, -0.4),
    ];
    let seas: [&dyn Ground; 2] = [&Sea, &Shore];
    for (which, ground) in seas.into_iter().enumerate() {
        for (i, pose) in poses.iter().enumerate() {
            let mut world = World::new(DT, Tune::default());
            let id = world.add(hull(), pose).expect("放得下");
            let body = world.bodies[world.crafts[&id].body].clone();
            let c = world.crafts.get_mut(&id).expect("还在");
            assert!(c.holds.len() > 3, "应当分出好几个舱");
            c.holds[0].flood = 0.4;
            c.holds[1].breached = true;
            c.holds[1].flood = 0.25;
            let HydroCells::Bulk { solids, .. } = &c.hydro_cells else {
                panic!("这条船应当走分块");
            };
            let cells = solids.items.clone();
            let Skin::Bulk(tree) = &c.faces else {
                panic!("这条船的面应当走分块");
            };
            let faces = Skin::Each(tree.items.clone());
            let run = |cells: &HydroCells, skin: &Skin| {
                let gravity = Vector::new(0.0, -20.0, 0.0);
                let medium = UniformMedium::overworld();
                let med = mw_physics::MediumField::sample(&medium, "x", [0.0; 3], 0);
                let frame = || {
                    let bounds = c.grid.bounds();
                    Frame::new(
                        &body,
                        water_footprint(bounds, &body, ground, gravity, c.reach),
                    )
                };
                let mut f = frame();
                let status = apply_buoyancy(&mut f, cells, &c.holds, 0.0, &med, gravity, 0.0);
                let buoyancy = [f.force, f.torque];
                let mut f = frame();
                let rho = med.water_density as f32;
                apply_water_drag(&mut f, skin, rho, DT, &world.tune);
                let water = [f.force, f.torque];
                let mut f = frame();
                aero_drag::apply(&mut f, skin, med.air_density as f32, Vector::ZERO, DT);
                Run {
                    status,
                    buoyancy,
                    water,
                    air: [f.force, f.torque],
                }
            };
            let each = run(&HydroCells::Each(cells), &faces);
            let bulk = run(&c.hydro_cells, &c.faces);
            let tag = format!("海 {which} 姿态 {i}");
            let (a, b) = (bulk.status, each.status);
            near(
                a.displacement,
                b.displacement,
                b.displacement * 1e-4 + 1e-3,
                &tag,
            );
            near(a.draft, b.draft, 1e-3, &format!("{tag} 吃水"));
            near(a.freeboard, b.freeboard, 1e-3, &format!("{tag} 干舷"));
            near(
                a.gm_transverse,
                b.gm_transverse,
                0.02,
                &format!("{tag} 横稳"),
            );
            near(
                a.gm_longitudinal,
                b.gm_longitudinal,
                0.05,
                &format!("{tag} 纵稳"),
            );
            near(
                a.cavity_air_submerged,
                b.cavity_air_submerged,
                b.cavity_air_submerged * 1e-4 + 1e-3,
                &format!("{tag} 舱内空气"),
            );
            close(
                bulk.buoyancy[0],
                each.buoyancy[0],
                1e-4,
                &format!("{tag} 浮力"),
            );
            close(
                bulk.buoyancy[1],
                each.buoyancy[1],
                1e-4,
                &format!("{tag} 浮力矩"),
            );
            close(bulk.water[0], each.water[0], 0.005, &format!("{tag} 水阻"));
            close(
                bulk.water[1],
                each.water[1],
                0.035,
                &format!("{tag} 水阻矩"),
            );
            close(bulk.air[0], each.air[0], 0.005, &format!("{tag} 气阻"));
            close(bulk.air[1], each.air[1], 0.02, &format!("{tag} 气阻矩"));
        }
    }
}
