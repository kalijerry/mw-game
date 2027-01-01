//! 影视天气云。两帧使用同一对颜色和运动附件，首帧和失效时整张重画。
use super::super::{effects::Effects, VoxelRenderer};
use crate::{caps::Item, view::View};
use glam::{Mat3, Vec3};
use wgpu::{Color, LoadOp, Queue};

/// 低云的形态与天空采样选项。切换场景级别时保留请求值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherClouds {
    /// 云量、平展度、高度倍率、侵蚀倍率。
    pub shape: [f32; 4],
    pub orders: u8,
    pub km: u16,
    pub checkerboard: bool,
    pub guard: bool,
    pub stained: bool,
}

impl Default for WeatherClouds {
    fn default() -> Self {
        Self {
            shape: [0.58, 0.08, 1.10, 0.90],
            orders: 8,
            km: 80,
            checkerboard: true,
            guard: true,
            stained: true,
        }
    }
}

impl WeatherClouds {
    fn finite(mut self) -> Self {
        let low = [0., 0., 0.5, 0.3];
        let high = [1., 1., 1.5, 1.5];
        for (i, v) in self.shape.iter_mut().enumerate() {
            *v = if v.is_finite() {
                v.clamp(low[i], high[i])
            } else {
                Self::default().shape[i]
            };
        }
        if !matches!(self.orders, 1..=4 | 8) {
            self.orders = 8;
        }
        self.km = self.km.clamp(20, 160);
        self
    }
}

#[derive(Clone, Copy)]
struct Sample {
    /// 稳定投影的前三列，不含相机平移和抗锯齿抖动。
    basis: Mat3,
    eye: Vec3,
    sun: Vec3,
    grey: f32,
    seconds: f64,
    origin: [i64; 2],
    size: [u32; 2],
}

impl Sample {
    fn accepts(&self, old: Self, guard: bool) -> bool {
        if self.origin != old.origin
            || self.size != old.size
            || !(0.0..=0.12).contains(&(self.seconds - old.seconds))
            || self.sun.distance_squared(old.sun) > 0.0001
            || (self.grey - old.grey).abs() > 0.02
        {
            return false;
        }
        // 传送和硬切即使关了自动保护也重画。贴近云层时平移的视差更大。
        let distance = self.eye.distance_squared(old.eye);
        if !guard {
            return distance < 64. && self.basis.abs_diff_eq(old.basis, 0.25);
        }
        let near = (150.0..=1100.).contains(&self.eye.y);
        let shift = if near { 0.025 } else { 0.25 };
        let turn = 1. / self.size[0].max(self.size[1]) as f32;
        distance < shift * shift && self.basis.abs_diff_eq(old.basis, turn)
    }
}

#[derive(Default)]
pub(super) struct History {
    pub(super) prefs: WeatherClouds,
    last: Option<Sample>,
    // 整帧重画为 0。否则取 1 或 2，表示沿用上一帧的棋盘颜色。
    hold: u8,
}

impl History {
    pub(super) fn load(&self) -> LoadOp<Color> {
        if self.hold == 0 {
            LoadOp::Clear(Color::TRANSPARENT)
        } else {
            LoadOp::Load
        }
    }

    pub(super) fn forget(&mut self) {
        self.last = None;
        self.hold = 0;
    }

    fn next(&mut self, frame: Option<Sample>) {
        self.hold = match (frame, self.last) {
            (Some(f), Some(old)) if f.accepts(old, self.prefs.guard) => 1 + self.hold % 2,
            _ => 0,
        };
        self.last = frame;
    }

    fn parameters(&self, active: bool) -> [[f32; 4]; 2] {
        if !active {
            return [[0.; 4]; 2];
        }
        let p = self.prefs;
        [
            p.shape,
            [
                1000. * f32::from(p.km),
                f32::from(p.orders),
                f32::from(p.stained),
                f32::from(self.hold),
            ],
        ]
    }
}

impl VoxelRenderer {
    pub(in crate::voxel) fn forget_cloud_history(&mut self) {
        if let Some(s) = &mut self.shadow {
            s.clouds.history.forget();
        }
    }

    /// 只改云层参数，不重建管线，也不向世界写入天气。
    pub fn set_weather_clouds(&mut self, prefs: WeatherClouds) {
        if let Some(s) = &mut self.shadow {
            let h = &mut s.clouds.history;
            let next = prefs.finite();
            if next != h.prefs {
                h.forget();
                h.prefs = next;
            }
        }
    }

    /// 返回云图缩小倍数。数据和噪声偏移合并成一次上传。
    pub(in crate::voxel) fn cloud_frame(
        &mut self,
        queue: &Queue,
        view: &View,
        size: [u32; 2],
    ) -> u32 {
        let sparks = self.cloud_sparks();
        let scale = self.detail().cloud_shrink;
        let active = self.caps().deferred
            && self.pack.is_builtin()
            && self.shown().has(Effects::CLOUDS)
            && self.pipelines.clouds.is_some()
            && self
                .scene()
                .level(Item::CloudsFog)
                .is_some_and(|l| l.weather_clouds());
        let Some(shadow) = &mut self.shadow else {
            return scale;
        };
        let clouds = &mut shadow.clouds;
        let h = &mut clouds.history;
        let g = &self.globals_now;
        let local = f64::from(g.eye_time[3]);
        let seconds = self.cloud_clock.start(local) + local;
        let origin = self.origin.units();
        let full = active && h.prefs.checkerboard && sparks[0][3] == 0.;
        h.next(full.then(|| Sample {
            basis: Mat3::from_mat4(view.steady),
            eye: Vec3::from_slice(&g.eye_time),
            sun: Vec3::from_slice(&g.sun),
            grey: g.shadow[3],
            seconds,
            origin,
            size,
        }));
        clouds
            .grains
            .write(queue, origin, seconds, h.parameters(active), sparks);
        if full {
            1
        } else {
            scale
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternate_only_valid_cloud_texels() {
        let mut h = History::default();
        let f = Sample {
            basis: Mat3::IDENTITY,
            eye: Vec3::Y * 50.,
            sun: Vec3::Y,
            grey: 0.,
            seconds: 21.,
            origin: [0; 2],
            size: [321, 181],
        };
        for hold in [0, 1, 2, 1] {
            h.next(Some(f));
            assert_eq!(h.hold, hold);
        }
        for stale in [
            Sample {
                basis: Mat3::from_rotation_y(0.1),
                ..f
            },
            Sample {
                size: [322, 181],
                ..f
            },
            Sample { seconds: 21.2, ..f },
            Sample {
                origin: [1, 0],
                ..f
            },
            Sample { grey: 0.5, ..f },
            Sample {
                eye: f.eye + Vec3::X,
                ..f
            },
        ] {
            h.next(Some(stale));
            assert_eq!(h.hold, 0);
            h.next(Some(f));
            assert_eq!(h.hold, 0);
        }
        let flying = Sample {
            eye: Vec3::Y * 450.,
            ..f
        };
        let moved = Sample {
            eye: flying.eye + Vec3::X * 0.05,
            ..f
        };
        assert!(!moved.accepts(flying, true));
        assert!(moved.accepts(flying, false));
        h.next(None);
        h.next(Some(f));
        assert_eq!(h.hold, 0);
        assert_eq!(h.parameters(false), [[0.; 4]; 2]);
    }
}
