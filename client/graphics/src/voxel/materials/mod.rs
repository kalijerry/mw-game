//! 材质分图、按纹理分组和随降水变化的表面水膜。切换参数无需换管线。
pub(super) mod channels;
pub(super) mod table;
#[cfg(test)]
mod tests;
use super::{pack::Tier, VoxelRenderer};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// 留空跟随实际档次，避免设备降级后继续启用额外采样。
    pub enabled: Option<bool>,
    pub normals: f32,
    pub metals: f32,
    pub scatter: f32,
    pub parallax: bool,
    pub wetness: f32,
    pub pools: f32,
    pub ripples: f32,
    pub soak_seconds: f32,
    pub dry_seconds: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: None,
            normals: 0.65,
            metals: 0.85,
            scatter: 0.6,
            parallax: true,
            wetness: 1.,
            pools: 0.65,
            ripples: 1.,
            soak_seconds: 8.,
            dry_seconds: 60.,
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    settings: Settings,
    pub rain: f32,
    pub cover: bool,
    previous: Option<f32>,
    wet: f32,
}

impl State {
    pub fn reset(&mut self) {
        *self = Self {
            settings: self.settings,
            ..Self::default()
        };
    }
    pub fn frame(&mut self, active: bool, seconds: f32, wet: &mut f32) -> ([f32; 4], [f32; 4]) {
        if !active {
            self.previous = None;
            self.cover = false;
            return ([0.; 4], [0.; 4]);
        }
        let p = self.settings;
        let now = if seconds.is_finite() { seconds } else { 0. };
        let rain = self.rain.clamp(0., 1.);
        match self.previous.replace(now) {
            Some(last) if now >= last => {
                // 指数趋近不依赖帧率。暂停或一帧内多个视角不重复推进。
                let half = if rain > self.wet {
                    p.soak_seconds
                } else {
                    p.dry_seconds
                };
                self.wet = rain + (self.wet - rain) * ((last - now) / half).exp2();
            }
            _ => self.wet = wet.clamp(0., 1.),
        }
        // 低于几何贴图半个量化级时直接收干，雨后恢复干燥分支的开销。
        if rain == 0. && self.wet < 1. / 512. {
            self.wet = 0.;
        }
        *wet = self.wet * p.wetness;
        (
            [p.normals, p.metals, p.scatter, f32::from(p.parallax)],
            [1., p.pools, p.ripples * rain, f32::from(self.cover)],
        )
    }
}

impl VoxelRenderer {
    pub fn set_material_settings(&mut self, mut p: Settings) {
        let d = Settings::default();
        let limit = |v: f32, fallback: f32, lo, hi| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fallback
            }
        };
        p.normals = limit(p.normals, d.normals, 0., 1.);
        p.metals = limit(p.metals, d.metals, 0., 1.);
        p.scatter = limit(p.scatter, d.scatter, 0., 1.);
        p.wetness = limit(p.wetness, d.wetness, 0., 1.);
        p.pools = limit(p.pools, d.pools, 0., 1.);
        p.ripples = limit(p.ripples, d.ripples, 0., 2.);
        p.soak_seconds = limit(p.soak_seconds, d.soak_seconds, 1., 60.);
        p.dry_seconds = limit(p.dry_seconds, d.dry_seconds, 1., 300.);
        self.material_state.settings = p;
    }
    pub(super) fn enhanced_materials(&self) -> bool {
        self.layered()
            && self.pack.is_builtin()
            && self
                .material_state
                .settings
                .enabled
                .unwrap_or(self.tier() == Tier::Cinema)
    }
    pub(crate) fn hand_materials(&self) -> [f32; 3] {
        [
            if self.effects.has(super::effects::Effects::RELIEF) {
                self.globals_now.physical[0]
            } else {
                0.
            },
            self.globals_now.physical[1],
            self.globals_now.rain_surface[0] * self.globals_now.far[3],
        ]
    }
}
