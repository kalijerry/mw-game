//! 单目和双目共用场景时间及头部变换。眼间距按世界格填写，投影支持独立的四条视锥边。
use super::Native;
use glam::{DVec3, Vec3};
use mw_scene::{
    delivery::{Camera, Moment},
    scene::Frame,
    voxel::sky::DayCycle,
};

pub(super) fn origin(eye: DVec3) -> [i64; 2] {
    [eye.x, eye.z].map(|v| (v.floor() as i64).div_euclid(256) * 256)
}

pub(super) fn ipd() -> f32 {
    std::env::var("MW_NATIVE_IPD_MM")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|mm| (0.0..=90.0).contains(mm))
        .unwrap_or(64.)
        * 0.001
}

pub(super) fn mask(size: [u32; 2], eyes: u32) -> Vec<u8> {
    if std::env::var("MW_NATIVE_MASK").as_deref() != Ok("lens") {
        return Vec::new();
    }
    let [width, height] = size;
    let w = width / eyes;
    let mut pixels = Vec::with_capacity((w * height * eyes) as usize);
    for eye in 0..eyes {
        let shift = if eyes == 1 {
            0.
        } else if eye == 0 {
            0.035
        } else {
            -0.035
        };
        for y in 0..height {
            let v = 2. * (y as f32 + 0.5) / height as f32 - 1.;
            for x in 0..w {
                let u = 2. * (x as f32 + 0.5) / w as f32 - 1. + shift;
                pixels.push(u8::from(u * u + v * v <= 1.));
            }
        }
    }
    pixels
}

impl Native {
    pub(super) fn view(
        &self,
        f: &Frame<'_>,
        moment: Option<&Moment>,
        counts: [f32; 2],
    ) -> [[f32; 4]; 24] {
        let camera = Camera::drawn(f, origin(f.eye), self.eye_size());
        let mut v = [[0.; 4]; 24];
        let forward = f.forward.normalize_or(Vec3::NEG_Z);
        let right = forward
            .cross(f.up)
            .normalize_or(forward.any_orthonormal_vector());
        let up = right.cross(forward);
        let y = (camera.fov_degrees.to_radians() * 0.5).tan();
        let x = y * camera.size[0] as f32 / camera.size[1] as f32;
        let sky = DayCycle::new(self.day).state();
        let weather = moment.map(|m| m.visual_weather).unwrap_or_default();
        let cloud = (weather.rain * 0.7).max(weather.gloom);
        let tint = |color: [f32; 3]| {
            Vec3::from(color).lerp(Vec3::splat(0.52 * sky.daylight), cloud)
                * (1. - weather.storm * 0.3)
        };
        let sun = Vec3::from(sky.sun_dir);
        let sx = sun.cross(Vec3::Y).normalize_or(Vec3::X);
        let sy = sun.cross(sx).normalize_or(Vec3::Z);
        let snap = |axis: Vec3| {
            let offset = axis.as_dvec3().dot(f.eye);
            axis.extend((offset - (offset * 12.).round() / 12.) as f32)
                .to_array()
        };
        v[0] = right.extend(self.draws.shift.x).to_array();
        v[1] = up.extend(self.draws.shift.y).to_array();
        v[2] = forward.extend(camera.far).to_array();
        v[3] = tint(sky.zenith)
            .extend(sky.daylight * (1. - 0.72 * cloud))
            .to_array();
        v[4] = tint(sky.horizon).extend(self.fog[0]).to_array();
        v[5] = sun.extend(self.fog[1]).to_array();
        v[6] = [f.seconds, weather.wet, cloud, self.day];
        v[7] = [
            counts[0],
            counts[1],
            self.draws.shift.z,
            self.tiles.as_ref().map_or(1., |t| {
                let count = t.1.layers.len();
                let extra = if super::cracks::slot(count).is_some() {
                    mw_scene::scene::crack::CRACK_STAGES
                } else {
                    0
                };
                (count + extra) as f32
            }),
        ];
        v[8] = [
            (self.canvas.hand.len() / 8) as f32,
            self.canvas.indices as f32,
            0.,
            0.,
        ];
        v[9] = snap(sx);
        v[10] = snap(sy);
        v[11] = [1., 1., 0., self.immersed];
        v[12] = tint(sky.fog).extend(self.canvas.lamp).to_array();
        // 图形宿主在填入本次视口和分块数之前，将环境量单独留给光照图。
        let mood = self.fixed_sky.unwrap_or_else(|| {
            mw_scene::voxel::mood::Mood::at(moment.map_or(0, |m| m.day_index), self.day)
        });
        v[8][2] = weather.storm;
        v[8][3] = mood.dust;
        v[11][2] = mood.heaps;
        v[14] = [mood.veils, 0., 0., mood.moon];
        if let Some(water) = self.water {
            v[13][0] = (water.surface - f.eye.y as f32).max(0.);
            v[13][1] = water.sky;
            v[13][2] = water.lamp;
        }
        v[13][3] = (self.draws.lamps.len() / 2) as f32;
        if let Some(m) = moment {
            v[14] = [
                mood.veils,
                m.dt,
                (m.sim_ms % 1_000_000) as f32 / 1000.,
                mood.moon,
            ];
            v[15][3] = weather.rain;
        }
        // 周期性环境纹理使用双精度锚点取余，避免每次实例原点重置时水面和云影跳变。
        let anchor = f.eye + self.draws.shift.as_dvec3();
        v[15][0] = ((anchor.x + 32768.).rem_euclid(65536.) - 32768.) as f32;
        v[15][1] = anchor.y as f32;
        v[15][2] = ((anchor.z + 32768.).rem_euclid(65536.) - 32768.) as f32;
        for eye in 0..2 {
            let base = 16 + eye * 4;
            let offset = if self.eyes == 1 {
                0.
            } else {
                (0.5 - eye as f32) * self.ipd
            };
            v[base] = right.extend(offset).to_array();
            v[base + 1] = up.extend(0.).to_array();
            v[base + 2] = forward.extend(0.).to_array();
            v[base + 3] = [x, x, y, y];
        }
        v
    }
}

pub(super) fn vector(name: &str, fallback: DVec3) -> Result<DVec3, String> {
    if let Ok(raw) = std::env::var(name) {
        let xyz = raw
            .split(',')
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>();
        let xyz = xyz.map_err(|_| format!("{name} 需要三个坐标"))?;
        if xyz.len() != 3 || !xyz.iter().all(|v| v.is_finite()) {
            return Err(format!("{name} 需要三个有限坐标"));
        }
        return Ok(DVec3::from_slice(&xyz));
    }

    Ok(fallback)
}

pub(super) fn fixed_weather(default: Option<&str>) -> Option<mw_scene::voxel::sky::Weather> {
    use mw_scene::voxel::sky::Weather;
    let preset = std::env::var("MW_WEATHER");
    match preset.as_deref().or_else(|_| default.ok_or(())) {
        Ok("clear") => Some(Weather::default()),
        Ok("wet") => Some(Weather {
            wet: 1.,
            ..Default::default()
        }),
        Ok(kind @ ("rain" | "thunder")) => Some(Weather {
            wet: 1.,
            rain: 1.,
            gloom: 0.65,
            storm: if kind == "thunder" { 1. } else { 0. },
        }),
        _ => None,
    }
}
