//! 内置倒影的几何只保留切面另一侧。整行或整列都背向切面时，跳过光栅化。
use crate::view::Rays;
use glam::Vec3;
use std::sync::OnceLock;

pub(super) fn scissor(
    rays: &Rays,
    size: [u32; 2],
    eye: f32,
    cut: f32,
    builtin: bool,
) -> Option<[u32; 4]> {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if !builtin
        || !*ENABLED.get_or_init(|| std::env::var_os("MW_PLANAR_SCISSOR").is_some_and(|v| v == "1"))
    {
        return None;
    }
    bounds(rays, size, eye, cut)
}

// 与 water_planar.wgsl 的 above_water 一致。深度换出的前向距离总为正，
// 因此朝向切面的纵分量加上容差仍为负时，任意深度都过不了切面。
fn bounds(r: &Rays, [w, h]: [u32; 2], eye: f32, cut: f32) -> Option<[u32; 4]> {
    if !eye.is_finite() || !cut.is_finite() || eye == cut || w == 0 || h == 0 {
        return None;
    }
    let side = if eye > cut { -1. } else { 1. };
    let [a, dx, dy] = [r.corner[1], r.right[1], r.down[1]].map(|v| v * side);
    let down = Vec3::from_slice(&r.down).length();
    // 片元会在岸边放宽 1.5 像素。这里多留一倍以上，并覆盖方向插值误差。
    let pad = 4. * down / h as f32 + 16. * f32::EPSILON * (1. + a.abs() + dx.abs() + dy.abs());
    if !pad.is_finite() || down == 0. {
        return None;
    }
    // 横滚后地平线可能倾斜。对另一轴取最大值，保证整个矩形包住有效半平面。
    let (x, width) = span(a + pad + dy.max(0.), dx, w);
    let (y, height) = span(a + pad + dx.max(0.), dy, h);
    (width != w || height != h).then_some([x, y, width, height])
}

// 保留 start + t * step >= 0 的区间，按像素向外取整。完全背向时仍留一个像素。
fn span(start: f32, step: f32, size: u32) -> (u32, u32) {
    if start < 0. && step > 0. {
        let first = ((-start / step * size as f32).floor() as u32).min(size - 1);
        (first, size - first)
    } else if start + step < 0. && step < 0. {
        let end = (-start / step * size as f32).ceil() as u32;
        (0, end.clamp(1, size))
    } else {
        (0, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Lens;
    use glam::{Quat, Vec2};

    fn rays(pitch: f32, roll: f32) -> Rays {
        let forward = Vec3::new(0., pitch.sin(), -pitch.cos());
        Lens {
            eye: Vec3::ZERO.into(),
            forward,
            up: Quat::from_axis_angle(forward, roll) * Vec3::Y,
            fovy: 1.35,
            aspect: 1.6,
            far: 4096.,
            seconds: 0.,
        }
        .rays(Vec2::ZERO)
    }

    #[test]
    fn horizontal_view_keeps_the_bank_on_either_side() {
        let r = rays(0., 0.);
        let size = [1024, 512];
        let [_, top, _, rows] = bounds(&r, size, 60., 62.).unwrap();
        assert_eq!(top, 0);
        assert!((258..265).contains(&rows));
        let [_, top, _, rows] = bounds(&r, size, 64., 62.).unwrap();
        assert_eq!(top + rows, 512);
        assert!((258..265).contains(&rows));
        assert_eq!(bounds(&r, size, 62., 62.), None);
        assert_eq!(bounds(&r, [1, 1], 60., 62.), None);
        assert_eq!(scissor(&r, size, 60., 62., false), None);
    }

    #[test]
    fn no_pixel_that_passes_the_fragment_cut_is_scissored() {
        let (w, h) = (93, 55);
        for pitch in [-1.3, -0.5, 0., 0.75, 1.4] {
            for roll in [-2.9, -1.57, -0.34, 0., 0.5, 1.57, 3.] {
                let r = rays(pitch, roll);
                let down = Vec3::from_slice(&r.down).length();
                for eye in [61., 61.999, 62.001, 120.] {
                    let side = if eye > 62. { -1. } else { 1. };
                    let Some([x, y, width, height]) = bounds(&r, [w, h], eye, 62.) else {
                        continue;
                    };
                    assert!(width > 0 && height > 0 && x + width <= w && y + height <= h);
                    for j in 0..h {
                        for i in 0..w {
                            if (x..x + width).contains(&i) && (y..y + height).contains(&j) {
                                continue;
                            }
                            let u = (i as f32 + 0.5) / w as f32;
                            let v = (j as f32 + 0.5) / h as f32;
                            let ray = r.corner[1] + r.right[1] * u + r.down[1] * v;
                            for d in [0.05, 1., 32., 4096.] {
                                let lap = 1.5 * down * d / h as f32;
                                assert!((eye + ray * d - 62.) * side < -lap);
                            }
                        }
                    }
                }
            }
        }
    }
}
