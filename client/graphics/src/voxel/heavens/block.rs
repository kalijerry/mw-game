//! 着色器读的天光数据块。
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_scene::voxel::daylight::{AirModel, Daylight};
use mw_scene::voxel::environment::EnvironmentPack;
use mw_scene::voxel::mist::Mist;
use mw_scene::voxel::sky::SkyState;

/// 日月看上去的角半径，弧度。比真实的大几倍，方块世界的视野里才像样。
const SUN_RADIUS: f32 = 0.013;
const MOON_RADIUS: f32 = 0.018;

/// 布局与 `shaders/top/daylight.wgsl` 的 `Daylight` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Block {
    sun: [f32; 4],
    sun_light: [f32; 4],
    moon: [f32; 4],
    moon_light: [f32; 4],
    main_light: [f32; 4],
    cloud: [f32; 4],
    night: [f32; 4],
    mist: [f32; 4],
    weather: [f32; 4],
    haze: [f32; 4],
    blush: [f32; 4],
    sky: [[f32; 4]; 9],
    air: [f32; 4],
    air_many: [f32; 4],
}

fn tint_linear(base: Vec3, display_rgb: Option<[f32; 3]>) -> Vec3 {
    let Some(c) = display_rgb else { return base };
    let target = Vec3::new(c[0] * c[0], c[1] * c[1], c[2] * c[2]);
    let scale = base.length().max(0.05);
    let dir = target.normalize_or_zero();
    if dir.length_squared() > 0.0 {
        dir * scale
    } else {
        base
    }
}

impl Block {
    /// `layered` 打开分层的新云。
    pub fn new(day: &Daylight, sky: &SkyState, env: &EnvironmentPack, layered: bool) -> Self {
        let mist = Mist::of_air(sky, day.model);
        let with = |v: Vec3, w: f32| v.extend(w).to_array();
        let height = day.sun.body.dir.y;
        // 日落后天色慢慢暗透，星星才出来。
        let t = ((0.02 - height) / 0.2).clamp(0., 1.);
        let dark = t * t * (3. - 2. * t);
        let led_by_sun = f32::from(day.sun.body.dir.y >= day.moon.body.dir.y);
        let sun_light = tint_linear(day.sun.body.light, env.sun_color);
        let moon_light = tint_linear(day.moon.body.light, env.moon_color);
        let main_base = tint_linear(
            day.main.light,
            if day.by_sun {
                env.sun_color
            } else {
                env.moon_color
            },
        );
        let night = env
            .ambient
            .night
            .or(env.shadow_tint)
            .map_or(Daylight::night(), |c| {
                Vec3::new(c[0] * c[0], c[1] * c[1], c[2] * c[2])
            });
        Self {
            sun: with(day.sun.body.dir, SUN_RADIUS),
            sun_light: with(sun_light, led_by_sun),
            moon: with(day.moon.body.dir, MOON_RADIUS),
            moon_light: with(moon_light, dark),
            main_light: with(mist.gilded(main_base), day.strength()),
            cloud: with(day.cloud, day.overcast),
            night: with(night, 0.),
            mist: [mist.even, mist.low, mist.floor, mist.depth],
            weather: [sky.storm, sky.mood.heaps, sky.mood.veils, day.rich],
            haze: [
                mist.haze,
                mist.haze_depth,
                sky.mood.dust,
                f32::from(day.by_sun),
            ],
            blush: with(day.blush, sky.mood.moon),
            sky: day.sky.map(|c| with(c, 0.)),
            air: [
                f32::from(day.model == AirModel::Physical),
                f32::from(layered),
                day.dust,
                0.,
            ],
            air_many: with(day.many, 0.),
        }
    }
}
