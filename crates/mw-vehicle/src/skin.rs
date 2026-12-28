//! 载具外表面提取（空气寄生阻力见 `aero_drag.rs`，水动力浮力与阻力见 `hydro.rs`，进水见 `flood.rs`）。
use crate::cell::{Cell3, Part, DIRS};
use crate::dense::Dense;
use crate::grid::{mid, step, Grid};
use crate::seal::Room;
use rapier3d::prelude::Vector;

/// 露在外面的一个面。
#[derive(Clone, Copy, Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct Face {
    pub at: Vector,
    pub dir: u8,
    /// 水阻有效面积，0 到 1。
    pub area: f32,
    /// 寄生空气阻力有效面积（翼面正面为 0，由 `aero.rs` 结算）。
    pub aero_area: f32,
    /// 是否为翼面或舵面的宽面（水下舵面力矩由 `aero.rs` 结算，避免重复计算）。
    pub broad_foil: bool,
    /// 该面所属方块的外形阻力系数 `C_D`。
    pub drag_coeff: f32,
}

pub(crate) fn point(p: [f32; 3]) -> Vector {
    Vector::new(p[0], p[1], p[2])
}

pub(crate) fn center(c: Cell3) -> Vector {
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
            let broad_foil = matches!((cell.part, i / 2), (Part::Wing, 1) | (Part::Fin, 0));
            let shaded = if is_thin {
                0.08
            } else {
                shade(dense, step(c, *d), *d)
            };
            out.push(Face {
                at: center(c) + dir * 0.5,
                dir: i as u8,
                area: shaded,
                aero_area: if broad_foil { 0.0 } else { shaded },
                broad_foil,
                drag_coeff: cell.drag_coeff,
            });
        }
    }
    out
}

/// 翼面和舵面的薄边几乎不挡风，正面的力由 [`crate::aero`] 按迎角算。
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
