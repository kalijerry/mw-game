//! 落水的水柱、溅滴和白沫，以及船舱裂口附近的急流。

use super::geometry::Draw;
use super::{plane, radial, scale, Effect};
use glam::{Quat, Vec3};

impl Draw {
    pub(super) fn splash(&mut self, effect: Effect, near: bool) {
        let t = effect.age / 1.32;
        if t >= 1. {
            return;
        }
        let size = scale(effect);
        let at = effect.at + glam::DVec3::Y * 0.08;
        // 先形成挤起的柱体，随后整柱回落，剩下散滴和贴着水面的白沫。
        let column_t = (effect.age / 0.85).min(1.);
        let rise = 4. * column_t * (1. - column_t);
        if rise > 0.035 {
            // 两束重叠的主流、一条偏斜侧流和脱开的浪冠。各束顶点错开，避免白沫分层。
            let height = size * 4.2 * rise;
            let width = size * (0.36 + 0.64 * rise);
            let split = column_t * column_t;
            let spin = Quat::from_rotation_y((at.x.rem_euclid(9.) * 1.7) as f32);
            let jets = [
                (0., 0., 0., 0.50, 0.71, 0.04),
                (0.09, -0.07, 0.22, 0.85, 0.43, -0.08),
                (0.21, -0.18, 0.85 + 0.14 * split, 1., 0.22, -0.25),
                (-0.24, 0.12, 0.07, 0.64, 0.26, 0.19),
                (-0.54, 0.21, 0.66 + 0.21 * split, 0.78, 0.13, 0.31),
            ];
            let count = if near { 5 } else { 3 };
            for (x, z, low, high, radius, tilt) in jets.into_iter().take(count) {
                let base = low.min(high - 0.025);
                let center = spin * Vec3::new(x * rise, height * (high + base) * 0.5, z * rise);
                let shade = if low > 0.6 {
                    self.tiles.foam
                } else {
                    self.tiles.water
                };
                self.block(
                    at + center.as_dvec3(),
                    Vec3::new(
                        width * radius,
                        height * (high - base),
                        width * radius * 0.84,
                    ),
                    spin * Quat::from_rotation_z(tilt),
                    shade,
                );
            }
        }
        for (i, [x, z]) in radial(near) {
            let spread = Vec3::new(x, 0., z);
            let wave = (0.59 + t * 3.67 + 0.19 * (i % 3) as f32) * size;
            let w = size * (1. - t) * 0.84;
            let foam_at = at + (spread * wave).as_dvec3();
            let tangent = Vec3::new(-z, 0., x);
            self.streak(foam_at, tangent, w * 0.15, w, self.tiles.foam);

            let age = effect.age;
            let up = [4.1, 2.7, 5.9, 3.4, 5.3, 3.1, 4.8, 6.1][i] * size;
            let height = 0.21 + age * (up - 6.0 * age);
            if height > 0. {
                let speed = [2.9, 3.6, 1.3, 2.5, 2.4, 3.2, 1.8, 1.5][i];
                let droplet = spread * (0.29 + age * speed * size) + Vec3::Y * height;
                let along = spread * speed + Vec3::Y * (up - 12. * age);
                let shade = if i % 3 == 0 {
                    self.tiles.foam
                } else {
                    self.tiles.water
                };
                self.streak(
                    at + droplet.as_dvec3(),
                    along,
                    size * (0.1 + 0.14 * (1. - t)),
                    size * (0.22 + 0.55 * (1. - t)),
                    shade,
                );
            }
        }
    }

    pub(super) fn leak(&mut self, effect: Effect, dir: Vec3, near: bool) {
        let strength = scale(effect);
        let fade = (1. - effect.age / 1.5).clamp(0., 1.);
        if fade <= 0. {
            return;
        }

        let into_hull = (dir + Vec3::NEG_Y * 0.18)
            .try_normalize()
            .unwrap_or(Vec3::NEG_Y);
        let (right, up) = plane(into_hull);
        let at = effect.at;
        self.streak(
            at + (into_hull * 0.19).as_dvec3(),
            into_hull,
            strength * (0.18 + 0.09 * fade),
            0.53 * strength,
            self.tiles.water,
        );
        let count = if near { 10 } else { 5 };
        for i in 0..count {
            let t = (effect.age * 2.4 + i as f32 / count as f32).fract();
            let lateral = (i % 3) as f32 - 1.;
            let spread = (right * lateral + up * (0.42 - (i % 2) as f32)) * (0.14 + t * 0.28);
            let jet = into_hull * (0.29 + t * 1.61 * strength);
            let fall = Vec3::NEG_Y * (1.22 * t * t);
            let point = at + (jet + spread * strength + fall).as_dvec3();
            let motion = into_hull * (1.61 * strength) + Vec3::NEG_Y * (2.44 * t);
            let foam = i % 3 == 0 || t > 0.77;
            let shade = if foam {
                self.tiles.foam
            } else {
                self.tiles.water
            };
            let width = strength * (0.09 + 0.09 * (1. - t)) * (0.66 + 0.34 * fade);
            self.streak(
                point,
                motion,
                width,
                width * if foam { 1.4 } else { 3.5 },
                shade,
            );
        }
    }
}
