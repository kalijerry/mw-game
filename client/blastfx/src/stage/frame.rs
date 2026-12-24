//! 从 `stage` 拆出：`frame`、`work`、`sway` 等。

use super::*;

impl Stage {
    /// 往前走 `dt` 秒，给出这一帧要画的。`fuses` 是正在烧的引信：炸药的位置和烧到几成；
    /// `look` 是镜头朝向，风往画面里侧吹，烟不糊镜头。
    pub fn frame(
        &mut self,
        dt: f32,
        fuses: &[(I64Vec3, f32)],
        look: Vec3,
        solid: &dyn Fn(I64Vec3) -> bool,
    ) -> Show {
        self.quiet += dt;
        self.time += dt;
        self.burnt.iter_mut().for_each(|b| b.age += dt);
        self.burnt.retain(|b| b.age < LINGER);
        self.holes.iter_mut().for_each(|h| h.2 -= dt);
        self.holes.retain(|h| h.2 > 0.);
        if self.quiet >= LINGER {
            self.place = None;
        }
        let idle = self.place.is_none() && self.burnt.is_empty();
        if let Some((first, _)) = fuses.first().filter(|_| idle) {
            self.base = *first;
        }
        let base = self.base;
        self.embers.step(dt, &|p| solid(base + p.as_i64vec3()));
        let mut show = Show {
            base,
            time: self.time,
            flash: self.flash,
            smoky: self.place.is_some(),
            bursts: self
                .burnt
                .iter()
                .map(|b| (b.at.extend(b.reach).to_array(), b.age))
                .collect(),
            fuses: fuses
                .iter()
                .take(FUSES)
                .map(|(p, k)| (*p - base).as_vec3().extend(*k).to_array())
                .collect(),
            sparks: self.embers.sparks(),
            ..Show::default()
        };
        self.embers
            .fuse_sparks(&show.fuses, self.time, &mut show.sparks);
        if let Some(place) = self.place {
            (show.corner, show.cell) = (place.corner.as_vec3(), place.cell);
            show.work = self.work(place, dt, look);
        }
        self.flash *= (-18. * dt).exp();
        self.shake *= (-3.6 * dt).exp();
        self.worn *= (-0.4 * dt).exp();
        show
    }

    pub(super) fn work(&mut self, place: Place, dt: f32, look: Vec3) -> Work {
        self.owed = (self.owed + dt * RATE).min(MOST_STEPS as f32 + 0.99);
        let steps = self.owed.floor();
        self.owed -= steps;
        let feel = Feel::of(place.cell);
        let side = look.with_y(0.).normalize_or(Vec3::X);
        let wind = (side * 0.7 + side.cross(Vec3::Y)).normalize() * feel.wind;
        let hurry = 1.2 * ((self.quiet - THIN_FROM) / 2.).clamp(0., 1.);
        let mut holes = [[0.; 4]; HOLES];
        for (slot, (at, r, _)) in holes.iter_mut().zip(&self.holes) {
            *slot = (*at - place.corner.as_vec3()).extend(*r).to_array();
        }
        let sources = std::mem::take(&mut self.sources);
        let step = Step {
            corner: place.corner.extend(self.holes.len() as i32).to_array(),
            main: [place.cell, 1. / RATE, sources.len() as f32, hurry],
            wind: wind.extend(feel.burst).to_array(),
            rates: [feel.cool, feel.fade, feel.rise, feel.thin],
            more: [feel.swirl, feel.drag, feel.jet, feel.cap],
            sun: [0., 1., 0., 0.],
            remap: place.remap,
            holes,
        };
        self.place = Some(place.settled());
        Work {
            step: Some(step),
            steps: steps as u32,
            sources,
            ..std::mem::take(&mut self.work)
        }
    }

    /// 镜头这一刻往右、往上偏多少弧度。
    pub fn sway(&self) -> [f32; 2] {
        let t = self.time;
        let wave = |f: f32, p: f32| (t * f + p).sin() + 0.5 * (t * f * 2.3 + p * 2.).sin();
        [wave(31., 0.), wave(27., 1.7)].map(|v| v * self.shake * 0.011)
    }

    /// 碎块该飞多快、多大，跟着场的粗细走。没在炸时是最细的格子。
    pub fn cell(&self) -> f32 {
        self.place.map_or(feel::FINEST, |p| p.cell)
    }
}
