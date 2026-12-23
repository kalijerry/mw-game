//! Resource-pack atmosphere and lighting overrides from `environment.json`.
//! Pure data and math; reading files happens in the desktop host.

mod parse;

pub use parse::parse_hex;

use super::sky::SkyState;

/// RGB color in display space (`0.0..=1.0`).
pub type Rgb = [f32; 3];

/// Sky color overrides (`sky` section of `environment.json`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkyPack {
    /// Zenith/horizon tint during clear daylight.
    pub day: Option<Rgb>,
    /// Warm tint near the horizon during sunrise/sunset.
    pub dusk: Option<Rgb>,
    /// Zenith/horizon tint at night.
    pub night: Option<Rgb>,
}

/// Ambient light color overrides (`ambient` section of `environment.json`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AmbientPack {
    /// Ambient tint during daylight.
    pub day: Option<Rgb>,
    /// Ambient tint at night.
    pub night: Option<Rgb>,
}

/// Distance fog overrides (`fog` section of `environment.json`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FogPack {
    /// Fog RGB tint in display space.
    pub color: Option<Rgb>,
    /// Fog start distance as a fraction of the view distance (`0.0..=1.0`).
    pub start: Option<f32>,
    /// Fog end distance as a fraction of the view distance (`0.0..=1.0`).
    pub end: Option<f32>,
}

/// Post-tone-mapping adjustment multipliers (`tone` section of `environment.json`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TonePack {
    /// Contrast multiplier (`> 0.0`).
    pub contrast: Option<f32>,
    /// Saturation multiplier (`> 0.0`).
    pub saturation: Option<f32>,
}

/// Parsed and validated overrides from one or more stacked `environment.json` files.
///
/// Every field is optional: when omitted (or equal to the built-in default pack
/// after [`Self::diff_from`]), the renderer keeps its exact built-in defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnvironmentPack {
    /// Sky day/dusk/night colors.
    pub sky: SkyPack,
    /// Direct sunlight color override.
    pub sun_color: Option<Rgb>,
    /// Direct moonlight color override.
    pub moon_color: Option<Rgb>,
    /// Ambient day/night colors.
    pub ambient: AmbientPack,
    /// Distance fog color and start/end multipliers.
    pub fog: FogPack,
    /// Emissive/block-light color override.
    pub block_light_color: Option<Rgb>,
    /// Shadow tint override.
    pub shadow_tint: Option<Rgb>,
    /// Ambient occlusion strength (`0.0..=1.0`).
    pub ambient_occlusion: Option<f32>,
    /// Contrast and saturation multipliers.
    pub tone: TonePack,
    /// Optional water color tint override.
    pub water_color: Option<Rgb>,
}

fn mix3(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn keep_diff<T: PartialEq + Copy>(val: Option<T>, base: Option<T>) -> Option<T> {
    match (val, base) {
        (Some(v), Some(b)) if v == b => None,
        (v, _) => v,
    }
}

impl EnvironmentPack {
    /// Returns `true` when no override field is set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Overlays every specified field from `top` onto `self`.
    pub fn merge_overlay(&mut self, top: &Self) {
        macro_rules! take {
            ($($field:tt).+) => {
                if top.$($field).+.is_some() {
                    self.$($field).+ = top.$($field).+;
                }
            };
        }
        take!(sky.day);
        take!(sky.dusk);
        take!(sky.night);
        take!(sun_color);
        take!(moon_color);
        take!(ambient.day);
        take!(ambient.night);
        take!(fog.color);
        take!(fog.start);
        take!(fog.end);
        take!(block_light_color);
        take!(shadow_tint);
        take!(ambient_occlusion);
        take!(tone.contrast);
        take!(tone.saturation);
        take!(water_color);
    }

    /// Keeps only fields that differ from `base` (e.g. the built-in default pack).
    pub fn diff_from(&self, base: &Self) -> Self {
        Self {
            sky: SkyPack {
                day: keep_diff(self.sky.day, base.sky.day),
                dusk: keep_diff(self.sky.dusk, base.sky.dusk),
                night: keep_diff(self.sky.night, base.sky.night),
            },
            sun_color: keep_diff(self.sun_color, base.sun_color),
            moon_color: keep_diff(self.moon_color, base.moon_color),
            ambient: AmbientPack {
                day: keep_diff(self.ambient.day, base.ambient.day),
                night: keep_diff(self.ambient.night, base.ambient.night),
            },
            fog: FogPack {
                color: keep_diff(self.fog.color, base.fog.color),
                start: keep_diff(self.fog.start, base.fog.start),
                end: keep_diff(self.fog.end, base.fog.end),
            },
            block_light_color: keep_diff(self.block_light_color, base.block_light_color),
            shadow_tint: keep_diff(self.shadow_tint, base.shadow_tint),
            ambient_occlusion: keep_diff(self.ambient_occlusion, base.ambient_occlusion),
            tone: TonePack {
                contrast: keep_diff(self.tone.contrast, base.tone.contrast),
                saturation: keep_diff(self.tone.saturation, base.tone.saturation),
            },
            water_color: keep_diff(self.water_color, base.water_color),
        }
    }

    /// Applies sky, dusk, ambient, and fog color overrides to `sky`.
    /// When [`Self::is_empty`] is true, `sky` is left completely untouched.
    pub fn apply_to_sky(&self, sky: &mut SkyState) {
        if self.is_empty() {
            return;
        }
        let day = smooth(-0.12, 0.25, sky.sun_dir[1]);
        let clear = 1.0 - sky.overcast * 0.7;
        if self.sky.day.is_some() || self.sky.night.is_some() {
            let day_top = self.sky.day.map_or(sky.zenith, |c| c.map(|v| v * 0.78));
            let day_low = self.sky.day.unwrap_or(sky.horizon);
            let night_top = self.sky.night.unwrap_or(sky.zenith);
            let night_low = self.sky.night.map_or(sky.horizon, |c| c.map(|v| v * 1.15));
            let target_top = mix3(night_top, day_top, day);
            let target_low = mix3(night_low, day_low, day);
            sky.zenith = mix3(sky.zenith, target_top, clear);
            sky.horizon = mix3(sky.horizon, target_low, clear);
        }
        if let Some(dusk_col) = self.sky.dusk {
            let w = (sky.dusk * 0.85 * clear).clamp(0.0, 1.0);
            sky.horizon = mix3(sky.horizon, dusk_col, w);
        }
        if let Some(amb_col) = self
            .ambient
            .day
            .map(|d| mix3(self.ambient.night.unwrap_or(d), d, day))
            .or(self.ambient.night)
        {
            sky.zenith = mix3(sky.zenith, amb_col, 0.18);
        }
        if let Some(fog_col) = self.fog.color {
            let lit = 0.22 + 0.78 * day;
            let tinted = fog_col.map(|v| v * lit);
            sky.fog = mix3(sky.fog, tinted, 1.0);
            // Low/High tiers blend distance haze toward sky_glow, so shift horizon gently too.
            sky.horizon = mix3(sky.horizon, tinted, 0.45);
        }
    }

    /// Computes `[start, end]` fog distances from the caller's `[default_start, view_end]`.
    pub fn fog_range(&self, default_range: [f32; 2]) -> [f32; 2] {
        let reach = default_range[1].max(0.0);
        let start = self.fog.start.map_or(default_range[0], |f| reach * f);
        let end = self.fog.end.map_or(default_range[1], |f| reach * f);
        if end > start {
            [start, end]
        } else {
            default_range
        }
    }
}

#[cfg(test)]
mod tests;
