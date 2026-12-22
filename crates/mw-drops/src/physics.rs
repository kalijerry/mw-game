//! 掉落物的一步物理：重力、水流与浮力、碰撞、地面摩擦。

use crate::drops::{ItemDrop, Params};

/// 掉落物脚下的世界。`cell` 是整数格坐标。
pub trait Field {
    /// 该格是否实心，会挡住掉落物。
    fn solid(&self, cell: [i32; 3]) -> bool;
    /// 该格是否有水（任何液体）。
    fn wet(&self, cell: [i32; 3]) -> bool;
    /// 该格水平水流（x、z 方向，格每秒）；静水为零。
    fn flow(&self, cell: [i32; 3]) -> [f32; 2];
    /// 附着空间 `space` 里的一格是否实心。不认识这个空间时为 `None`，躺在那里的掉落物原地不动。
    fn deck_solid(&self, _space: u32, _cell: [i32; 3]) -> Option<bool> {
        None
    }
    /// 主世界里的掉落物此刻该归哪个附着空间。每步推进前问一次。
    fn board(&self, _pos: [f32; 3], _vel: [f32; 3]) -> Option<Boarding> {
        None
    }
}

/// 掉落物进了一个附着空间：哪一个，以及在那里的位置和速度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boarding {
    pub space: u32,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
}

fn cell_of(p: [f32; 3]) -> [i32; 3] {
    [
        p[0].floor() as i32,
        p[1].floor() as i32,
        p[2].floor() as i32,
    ]
}

/// 掉落物半径（格）。
pub const RADIUS: f32 = 0.125;

/// 推进一个掉落物 `dt` 秒。
pub(crate) fn step(d: &mut ItemDrop, dt: f32, field: &dyn Field, p: &Params) {
    if d.space.is_none() {
        if let Some(b) = field.board(d.pos, d.vel) {
            (d.space, d.pos, d.vel) = (Some(b.space), b.pos, b.vel);
        }
    }
    let here = cell_of(d.pos);
    if d.space.is_some_and(|s| field.deck_solid(s, here).is_none()) {
        return;
    }
    let wet = d.space.is_none() && field.wet(here);
    if wet {
        let f = field.flow(here);
        d.vel[0] += (f[0] - d.vel[0]) * (3.0 * dt).min(1.0);
        d.vel[2] += (f[1] - d.vel[2]) * (3.0 * dt).min(1.0);
        // 水里缓慢上浮，不会沉到底。
        d.vel[1] += (p.float_speed - d.vel[1]) * (3.0 * dt).min(1.0);
    } else {
        d.vel[1] -= p.gravity * dt;
        d.vel[1] = d.vel[1].max(-p.terminal);
    }
    let mut grounded = false;
    for axis in 0..3 {
        let mut next = d.pos;
        next[axis] += d.vel[axis] * dt;
        if blocked(field, d.space, next) {
            if axis == 1 && d.vel[1] < 0.0 {
                grounded = true;
            }
            d.vel[axis] = 0.0;
        } else {
            d.pos = next;
        }
    }
    if grounded && !wet {
        let keep = (1.0 - p.ground_friction * dt).max(0.0);
        d.vel[0] *= keep;
        d.vel[2] *= keep;
    }
}

/// 掉落物（一个小立方体）放在 `at` 是否嵌进实心格。
fn blocked(field: &dyn Field, space: Option<u32>, at: [f32; 3]) -> bool {
    let solid = |cell| match space {
        None => field.solid(cell),
        Some(s) => field.deck_solid(s, cell).unwrap_or(true),
    };
    for dx in [-RADIUS, RADIUS] {
        for dy in [-RADIUS, RADIUS] {
            for dz in [-RADIUS, RADIUS] {
                if solid(cell_of([at[0] + dx, at[1] + dy, at[2] + dz])) {
                    return true;
                }
            }
        }
    }
    false
}
