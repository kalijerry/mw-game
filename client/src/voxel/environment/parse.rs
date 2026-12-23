//! JSON parsing and validation for `environment.json`.

use super::{AmbientPack, EnvironmentPack, FogPack, Rgb, SkyPack, TonePack};
use serde::Deserialize;

#[derive(Default, Deserialize)]
struct RawSky {
    day: Option<String>,
    dusk: Option<String>,
    night: Option<String>,
}

#[derive(Default, Deserialize)]
struct RawAmbient {
    day: Option<String>,
    night: Option<String>,
}

#[derive(Default, Deserialize)]
struct RawFog {
    color: Option<String>,
    start: Option<f32>,
    end: Option<f32>,
}

#[derive(Default, Deserialize)]
struct RawTone {
    contrast: Option<f32>,
    saturation: Option<f32>,
}

#[derive(Default, Deserialize)]
struct RawEnvironment {
    #[serde(default)]
    sky: RawSky,
    sun_color: Option<String>,
    moon_color: Option<String>,
    #[serde(default)]
    ambient: RawAmbient,
    #[serde(default)]
    fog: RawFog,
    block_light_color: Option<String>,
    shadow_tint: Option<String>,
    ambient_occlusion: Option<f32>,
    #[serde(default)]
    tone: RawTone,
    water_color: Option<String>,
}

/// Parses `#rrggbb` into display-space RGB in `0.0..=1.0`.
pub fn parse_hex(raw: &str, field: &str) -> Result<Rgb, String> {
    let hex = raw
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| format!("environment.json: {field} 颜色格式无效（{raw}）"))?;
    let byte = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .map(|v| f32::from(v) / 255.0)
            .map_err(|_| format!("environment.json: {field} 颜色解析失败（{raw}）"))
    };
    Ok([byte(0)?, byte(2)?, byte(4)?])
}

fn opt_hex(raw: Option<String>, field: &str) -> Result<Option<Rgb>, String> {
    raw.map(|s| parse_hex(&s, field)).transpose()
}

fn check_unit(v: Option<f32>, field: &str) -> Result<Option<f32>, String> {
    if let Some(x) = v {
        if !x.is_finite() || !(0.0..=1.0).contains(&x) {
            return Err(format!(
                "environment.json: {field} 必须在 0..=1 之间（{x}）"
            ));
        }
    }
    Ok(v)
}

fn check_positive(v: Option<f32>, field: &str) -> Result<Option<f32>, String> {
    if let Some(x) = v {
        if !x.is_finite() || x <= 0.0 {
            return Err(format!("environment.json: {field} 必须大于 0（{x}）"));
        }
    }
    Ok(v)
}

impl EnvironmentPack {
    /// Parses and validates an `environment.json` document.
    pub fn parse(json: &str) -> Result<Self, String> {
        let raw: RawEnvironment =
            serde_json::from_str(json).map_err(|e| format!("environment.json: {e}"))?;
        let start = check_unit(raw.fog.start, "fog.start")?;
        let end = check_unit(raw.fog.end, "fog.end")?;
        if let (Some(s), Some(e)) = (start, end) {
            if s >= e {
                return Err(format!(
                    "environment.json: fog.start ({s}) 必须小于 fog.end ({e})"
                ));
            }
        }
        Ok(Self {
            sky: SkyPack {
                day: opt_hex(raw.sky.day, "sky.day")?,
                dusk: opt_hex(raw.sky.dusk, "sky.dusk")?,
                night: opt_hex(raw.sky.night, "sky.night")?,
            },
            sun_color: opt_hex(raw.sun_color, "sun_color")?,
            moon_color: opt_hex(raw.moon_color, "moon_color")?,
            ambient: AmbientPack {
                day: opt_hex(raw.ambient.day, "ambient.day")?,
                night: opt_hex(raw.ambient.night, "ambient.night")?,
            },
            fog: FogPack {
                color: opt_hex(raw.fog.color, "fog.color")?,
                start,
                end,
            },
            block_light_color: opt_hex(raw.block_light_color, "block_light_color")?,
            shadow_tint: opt_hex(raw.shadow_tint, "shadow_tint")?,
            ambient_occlusion: check_unit(raw.ambient_occlusion, "ambient_occlusion")?,
            tone: TonePack {
                contrast: check_positive(raw.tone.contrast, "tone.contrast")?,
                saturation: check_positive(raw.tone.saturation, "tone.saturation")?,
            },
            water_color: opt_hex(raw.water_color, "water_color")?,
        })
    }
}
