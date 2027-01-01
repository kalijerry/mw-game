//! 高级镜头要的相机和日月信息。
use crate::effect::FrameInputs;
use crate::lens::SkySource;
use crate::view::{Lens, View};
use crate::{Frame, Renderer};
use glam::Vec3;
use mw_scene::voxel::sky::DayCycle;

use crate::voxel::sky_astro::Disc;

impl Renderer {
    /// 这一帧的相机输入，以及太阳和月亮在画面上的样子。
    pub(super) fn lens_frame(
        &self,
        frame: &Frame<'_>,
        view: &View,
        lens: &Lens,
    ) -> (FrameInputs, [SkySource; 2]) {
        let images = &self.stage.targets;
        let sky = DayCycle::new(self.time_of_day).state();
        let inputs = FrameInputs {
            format: self.stage.output().format,
            linear: self.stage.linear(),
            samples: images.depth.texture.sample_count(),
            size: images.render,
            eye_proj: view.eye_proj,
            eye: frame.eye.as_vec3(),
            origin: self.origin.blocks(),
            sun: sky.sun_dir.into(),
            daylight: sky.daylight,
            plain: None,
        };
        let day = self.voxel.as_ref().and_then(|v| v.daylight());
        let tall = 2. * (lens.fovy / 2.).tan();
        let source = |radius: f32, body: Option<(Vec3, Vec3)>| {
            let (dir, color) = body.unwrap_or_default();
            SkySource {
                at: body.and_then(|_| SkySource::project(view.eye_proj, dir)),
                radius: radius / tall,
                color: color.into(),
            }
        };
        let clear = |light: Vec3, overcast: f32| light * (1. - overcast.clamp(0., 1.));
        let sun = day.map(|d| (d.sun.body.dir, clear(d.sun.body.light, d.overcast)));
        let moon = day.map(|d| (d.moon.body.dir, clear(d.moon.body.light, d.overcast)));
        let [sun_radius, moon_radius] = self
            .voxel
            .as_ref()
            .and_then(|v| v.astronomy())
            .map_or(Disc::Round, |s| s.disc)
            .radii();
        (inputs, [source(sun_radius, sun), source(moon_radius, moon)])
    }
}
