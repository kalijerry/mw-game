//! 炮口喷流、火星和碎片。只有短促的热芯与火星自发光。

use super::geometry::Draw;
use super::{plane, radial, scale, Effect, Kind};
use glam::{Quat, Vec3};

impl Draw {
    pub(super) fn muzzle(&mut self, effect: Effect, dir: Vec3, near: bool) {
        let size = scale(effect);
        let age = effect.age;
        if age < 0.15 {
            let fade = 1. - age / 0.15;
            let start = effect.at + (dir * (0.22 + age * 3.)).as_dvec3();
            self.streak(
                start,
                dir,
                size * (0.19 + 0.41 * fade),
                size * (0.6 + 0.7 * fade),
                self.tiles.fire,
            );
            self.streak(
                start + (dir * size * 0.43).as_dvec3(),
                dir,
                size * 0.21 * fade,
                size * 0.96 * fade,
                self.tiles.core,
            );
            let (right, up) = plane(dir);
            for (i, [x, y]) in radial(near) {
                let outward = right * x + up * y;
                let burst = dir * (0.53 + 0.09 * (i % 3) as f32) + outward * 0.55;
                let tip = start + (burst * size * (0.51 + age * 3.1)).as_dvec3();
                self.streak(
                    tip,
                    burst,
                    size * (0.06 + 0.14 * fade),
                    size * 0.7 * fade,
                    self.tiles.ember,
                );
            }
        }
        self.smoke(effect, dir, near, true);
    }

    pub(super) fn smoke(&mut self, effect: Effect, dir: Vec3, near: bool, muzzle: bool) {
        let size = scale(effect);
        let (right, up) = plane(dir);
        let forward = if muzzle { 1.9 } else { 0.72 };
        // 先紧贴火源，再分段推远、上浮和缩掉体素边角。
        for (i, [x, y]) in radial(near) {
            let age = effect.age - 0.035 - 0.027 * (i % 3) as f32;
            if !(0. ..1.24).contains(&age) {
                continue;
            }
            let t = age / 1.24;
            let drift = dir * (0.18 + forward * t)
                + (right * x + up * y) * (0.08 + t * size * (0.38 + 0.12 * (i % 3) as f32))
                + Vec3::Y * (t * (0.38 + 0.89 * t));
            let diameter = size * (0.22 + 0.72 * t) * (1. - t * t);
            let shade = if i % 3 == 0 {
                self.tiles.dust
            } else {
                self.tiles.smoke
            };
            self.block(
                effect.at + drift.as_dvec3(),
                Vec3::new(diameter, diameter * 0.82, diameter * 1.12),
                Quat::IDENTITY,
                shade,
            );
        }
    }

    pub(super) fn impact(&mut self, effect: Effect, normal: Vec3, near: bool) {
        let age = effect.age;
        let size = scale(effect);
        let (right, up) = plane(normal);
        let steel = effect.kind != Kind::Hit;
        if age < 0.13 {
            let fade = 1. - age / 0.13;
            let at = effect.at + (normal * (0.13 + 0.11 * size)).as_dvec3();
            self.streak(
                at,
                normal,
                size * (0.1 + 0.27 * fade),
                size * 0.58 * fade,
                self.tiles.fire,
            );
        }
        if age >= 0.87 {
            return;
        }
        for (i, [x, y]) in radial(near) {
            let outward = right * x + up * y;
            let variation = (i % 3) as f32;
            let speed = normal * (1.25 + 0.38 * variation) + outward * (2.3 + 0.77 * variation);
            let fall = Vec3::Y * (4.4 * age * age);
            if age < 0.49 {
                let fade = 1. - age / 0.49;
                let point = effect.at + (normal * 0.16 + speed * (size * age) - fall).as_dvec3();
                let tile = if i % 3 == 0 {
                    self.tiles.ember
                } else {
                    self.tiles.fire
                };
                self.streak(
                    point,
                    speed * size - Vec3::Y * (8.8 * age),
                    size * (0.035 + 0.058 * fade),
                    size * (0.11 + 0.52 * fade),
                    tile,
                );
            }
            if i % 3 != 1 {
                let fade = 1. - age / 0.87;
                let point = effect.at
                    + (normal * 0.21 + speed * (0.68 * size * age) - fall * 0.82).as_dvec3();
                let width = size * (0.055 + 0.14 * fade);
                let spin =
                    Quat::from_rotation_x(8.6 * age + i as f32) * Quat::from_rotation_z(6.2 * age);
                let tile = if steel || i % 2 == 0 {
                    self.tiles.steel
                } else {
                    self.tiles.dust
                };
                self.block(
                    point,
                    Vec3::new(width * 1.4, width * 0.72, width),
                    spin,
                    tile,
                );
            }
        }
    }

    pub(super) fn seam(&mut self, effect: Effect, normal: Vec3, near: bool) {
        let fade = (1. - effect.age / 1.46).clamp(0., 1.);
        if fade <= 0. {
            return;
        }
        let size = scale(effect);
        let (right, up) = plane(normal);
        let at = effect.at + (normal * 0.035).as_dvec3();
        // 装甲层绘制实际接缝和凹陷，短暂的明暗斑和翘起碎边给断缝定位。
        let segments = [
            (up * -0.36 + right * 0.10, up * 0.19 + right * 0.05),
            (up * -0.17 + right * 0.15, up * 0.17 - right * 0.12),
            (right * 0.03, up * 0.19 + right * 0.11),
            (up * 0.19 + right * 0.14, up * 0.22 - right * 0.06),
        ];
        for (i, (start, edge)) in segments.into_iter().enumerate() {
            let middle = (start + edge * 0.5) * size;
            let point = at + middle.as_dvec3();
            self.streak(
                point,
                edge,
                size * (0.04 + 0.035 * fade),
                edge.length() * size,
                self.tiles.slag,
            );
            if near && effect.age < 0.23 && i % 2 == 0 {
                let highlight = (normal * 0.026 + right * 0.042).as_dvec3();
                self.streak(
                    point + highlight,
                    edge,
                    0.035,
                    edge.length() * size * 0.62,
                    self.tiles.ember,
                );
            }
        }
        self.impact(effect, normal, near);
    }
}
