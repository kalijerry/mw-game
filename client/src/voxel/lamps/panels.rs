//! 同朝向、同一层、同亮度和颜色的发光面，逐行切成无孔的矩形。
//! 每行 16 位。即使灯板跨过点光的小块边界，也只占一个灯影名额。
use super::{Lamp, OUT};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Panels {
    planes: BTreeMap<Plane, [u16; 16]>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Plane {
    side: [i8; 3],
    depth: u8,
    color: [u8; 3],
    level: u8,
}

// 法线轴，平面内两轴按 X、Y、Z 的先后，和 panel_light.wgsl 一致。
fn axes(side: [i8; 3]) -> [usize; 3] {
    match side {
        [0, 0, _] => [2, 0, 1],
        [0, _, 0] => [1, 0, 2],
        _ => [0, 1, 2],
    }
}

impl Panels {
    pub(super) fn add(&mut self, lamp: Lamp) {
        let [n, u, v] = axes(lamp.side);
        let plane = Plane {
            side: lamp.side,
            depth: lamp.at[n] as u8,
            color: lamp.color,
            level: lamp.level,
        };
        self.planes.entry(plane).or_default()[lamp.at[v] as usize] |= 1 << (lamp.at[u] as u8);
    }

    pub(super) fn append_to(self, lights: &mut Vec<Lamp>) {
        for (plane, mut rows) in self.planes {
            let [n, u, v] = axes(plane.side);
            for y in 0..16 {
                while rows[y] != 0 {
                    let x = rows[y].trailing_zeros();
                    let width = (rows[y] >> x).trailing_ones();
                    // 整行亮时宽度恰好是 16，不能用 1u16 << width。
                    let mask = (u16::MAX >> (16 - width)) << x;
                    let mut height = 0u8;
                    for row in &mut rows[y..] {
                        if *row & mask != mask {
                            break;
                        }
                        *row &= !mask;
                        height += 1;
                    }
                    let mut at = [0.; 3];
                    at[n] = f32::from(plane.depth) + 0.5 + f32::from(plane.side[n]) * OUT;
                    at[u] = x as f32 + width as f32 * 0.5;
                    at[v] = y as f32 + f32::from(height) * 0.5;
                    lights.push(Lamp {
                        at,
                        side: plane.side,
                        color: plane.color,
                        level: plane.level,
                        panel: [width as u8, height],
                    });
                }
            }
        }
    }
}
