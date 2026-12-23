//! 外表面受的水阻力与舱室提供的浮力（空气寄生阻力见 `aero_drag.rs`，气囊浮力耦合见 `propulsion.rs`）。
use crate::body::Frame;
use crate::cell::{Cell3, Part, DIRS};
use crate::dense::Dense;
use crate::grid::{mid, step, Grid};
use crate::propulsion::gas_lift_per_cell;
use crate::seal::Room;
use crate::tune::Tune;
use mw_physics::MediumSample;
use rapier3d::prelude::Vector;

/// 露在外面的一个面。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub at: Vector,
    pub dir: u8,
    /// 水阻有效面积，0 到 1。
    pub area: f32,
    /// 寄生空气阻力有效面积（翼面正面为 0，由 `aero.rs` 结算）。
    pub aero_area: f32,
    /// 该面所属方块的外形阻力系数 `C_D`。
    pub drag_coeff: f32,
}

/// 一个会进水的舱室，或密闭室。
#[derive(Clone, Debug)]
pub(crate) struct Hold {
    pub lip: Option<Vector>,
    pub cells: Vec<Vector>,
    pub center: Vector,
    pub gas: bool,
    /// 进了多少水，0 到 1。
    pub flood: f32,
}

pub(crate) fn point(p: [f32; 3]) -> Vector {
    Vector::new(p[0], p[1], p[2])
}

fn center(c: Cell3) -> Vector {
    point(mid(c))
}

/// 外表面。舱室里的面不算，那里的空气和水跟着船走。
pub(crate) fn faces(grid: &Grid, dense: &Dense, rooms: &[Room]) -> Vec<Face> {
    let mut inside = vec![false; dense.len()];
    for &c in rooms.iter().flat_map(|r| &r.cells) {
        inside[dense.slot(c)] = true;
    }
    let strides = dense.strides();
    let mut out = Vec::new();
    for (c, cell) in grid.iter().filter(|(_, cell)| cell.solid) {
        let own = dense.slot(c);
        for (i, d) in DIRS.iter().enumerate() {
            let n = own.wrapping_add_signed(strides[i]);
            if dense.solid(n) || inside[n] {
                continue;
            }
            let dir = Vector::new(d[0] as f32, d[1] as f32, d[2] as f32);
            let is_thin = thin(cell.part, i);
            let is_broad_foil = matches!((cell.part, i / 2), (Part::Wing, 1) | (Part::Fin, 0));
            let shaded = if is_thin {
                0.08
            } else {
                shade(dense, step(c, *d), *d)
            };
            out.push(Face {
                at: center(c) + dir * 0.5,
                dir: i as u8,
                area: shaded,
                aero_area: if is_broad_foil { 0.0 } else { shaded },
                drag_coeff: cell.drag_coeff,
            });
        }
    }
    out
}

/// 翼面和舵面的薄边几乎不挡风，正面的力由 [`crate::drive`] 按迎角算。
fn thin(part: Part, dir: usize) -> bool {
    match part {
        Part::Wing => dir / 2 != 1,
        Part::Fin => dir / 2 != 0,
        _ => false,
    }
}

/// 前面几格内有东西挡着，迎风就小得多。
fn shade(dense: &Dense, mut at: Cell3, d: Cell3) -> f32 {
    for _ in 0..5 {
        at = step(at, d);
        if !dense.inside(at) {
            break;
        }
        if dense.solid(dense.slot(at)) {
            return 0.15;
        }
    }
    1.0
}

pub(crate) fn holds(rooms: &[Room]) -> Vec<Hold> {
    rooms
        .iter()
        .map(|r| {
            let cells: Vec<Vector> = r.cells.iter().map(|&c| center(c)).collect();
            let sum: Vector = cells.iter().copied().sum();
            Hold {
                lip: r.lip.map(center),
                center: sum / cells.len().max(1) as f32,
                cells,
                gas: r.gas,
                flood: 0.0,
            }
        })
        .collect()
}

/// 水表面阻力（仅作用于水下部分；空气寄生阻力见 [`crate::aero_drag`]）。
pub(crate) fn drag(f: &mut Frame, faces: &[Face], tune: &Tune) {
    if !f.near_water() {
        return;
    }
    let normals: [Vector; 6] =
        DIRS.map(|d| f.turn(Vector::new(d[0] as f32, d[1] as f32, d[2] as f32)));
    let slow = f.velocity.length() < 0.02 && f.spin.length() < 0.02;
    if slow {
        return;
    }
    for face in faces {
        let n = normals[face.dir as usize];
        let p = f.out(face.at);
        let into = f.velocity_at(p).dot(n);
        if into <= 0.0 {
            continue;
        }
        let wet = f.wet(p);
        if wet <= 0.0 {
            continue;
        }
        // 水里另加一点与速度成正比的阻力，低速时也停得下来。
        let push = 0.5 * (tune.water * wet) * into * into + tune.water_damp * wet * into;
        f.push_at(n * (-push * face.area), p);
    }
}

/// 水的浮力和气室的热力/轻气浮力（耦合当地介质空气密度与 `gas_buoyancy_delta`）。`dt` 用来让舱室逐渐进水。
pub(crate) fn lift(
    f: &mut Frame,
    solids: &[Vector],
    holds: &mut [Hold],
    heat: f32,
    dt: f32,
    med: &MediumSample,
    tune: &Tune,
) {
    let up = Vector::new(0.0, tune.gravity * tune.water, 0.0);
    if f.near_water() {
        for &c in solids {
            let p = f.out(c);
            let wet = f.wet(p);
            if wet > 0.0 {
                f.push_at(up * wet, p);
            }
        }
    }
    let gas_cell = gas_lift_per_cell(med, tune.gravity, heat);
    for h in holds {
        if h.gas && gas_cell > 0.0 {
            let p = f.out(h.center);
            f.push_at(Vector::new(0.0, gas_cell * h.cells.len() as f32, 0.0), p);
        }
        if !f.near_water() {
            // 离开水面后慢慢流干。
            h.flood = (h.flood - dt * 0.2).max(0.0);
            continue;
        }
        if let Some(lip) = h.lip {
            let over = f.wet(f.out(lip) - Vector::new(0.0, 0.5, 0.0));
            // 边沿没入越深进得越快；只要高出水面就慢慢排干。
            let rate = if over > 0.0 { over * 0.6 } else { -0.05 };
            h.flood = (h.flood + rate * dt).clamp(0.0, 1.0);
        }
        let dry = 1.0 - h.flood;
        if dry <= 0.0 {
            continue;
        }
        for &c in &h.cells {
            let p = f.out(c);
            let wet = f.wet(p);
            if wet > 0.0 {
                f.push_at(up * wet * dry, p);
            }
        }
    }
}
