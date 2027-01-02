//! 光影包 v1 的字段顺序、默认值、步距与显示单位。文件中保存实际值。
use super::{label, Result};
use mw_ui::shader_packs::{Parameter, ParameterGroup};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) type Values = BTreeMap<String, u16>;
pub(super) const OUTPUTS: [[u32; 2]; 10] = [
    [0, 0],
    [960, 540],
    [1280, 720],
    [1600, 900],
    [1920, 1080],
    [1920, 1200],
    [2560, 1440],
    [2560, 1600],
    [3440, 1440],
    [3840, 2160],
];
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Resolution,
    Switch,
    Grade,
    Percent,
    Exposure,
    Look,
    Debug,
}
use Kind::*;

const ORDER: &[(&str, &str, Kind, u16)] = &[
    ("render", "quality", Grade, 3),
    ("render", "ray", Switch, 1),
    ("render", "denoise", Switch, 1),
    ("render", "taa", Switch, 1),
    ("render", "output", Resolution, 0),
    ("render", "hdr", Switch, 0),
    ("render", "sr", Switch, 0),
    ("render", "percent", Percent, 33),
    ("render", "fg", Switch, 0),
    ("air", "cloudAmount", Look, 100),
    ("air", "cloudSpeed", Look, 100),
    ("air", "cloudShadow", Look, 100),
    ("air", "silver", Look, 100),
    ("air", "fogDensity", Look, 100),
    ("air", "caveFog", Look, 100),
    ("air", "shafts", Look, 100),
    ("air", "nightShafts", Look, 100),
    ("sky", "sun", Look, 100),
    ("sky", "moon", Look, 100),
    ("sky", "stars", Look, 100),
    ("sky", "nebula", Look, 100),
    ("sky", "aurora", Look, 100),
    ("sky", "rainbow", Look, 100),
    ("sky", "wind", Look, 100),
    ("sky", "particles", Look, 100),
    ("sky", "rain", Look, 100),
    ("water", "waveSlope", Look, 100),
    ("water", "waveSpeed", Look, 100),
    ("water", "caustics", Look, 100),
    ("water", "foam", Look, 100),
    ("water", "waterFog", Look, 100),
    ("water", "underwater", Look, 32),
    ("water", "ripples", Look, 100),
    ("water", "puddles", Look, 100),
    ("light", "bounce", Look, 100),
    ("light", "ambient", Look, 100),
    ("light", "reflection", Look, 100),
    ("light", "contact", Look, 100),
    ("light", "emission", Look, 100),
    ("light", "lampHaze", Look, 100),
    ("light", "flicker", Look, 38),
    ("light", "handLight", Look, 100),
    ("surface", "relief", Look, 56),
    ("surface", "normal", Look, 100),
    ("surface", "parallax", Look, 0),
    ("surface", "anisotropy", Look, 100),
    ("grade", "exposure", Exposure, 7),
    ("grade", "saturation", Look, 102),
    ("grade", "contrast", Look, 100),
    ("grade", "bloom", Look, 100),
    ("grade", "glare", Look, 58),
    ("grade", "sharpen", Look, 11),
    ("grade", "vignette", Look, 12),
    ("grade", "grain", Look, 0),
    ("lens", "aperture", Look, 0),
    ("lens", "focus", Look, 0),
    ("lens", "shutter", Look, 0),
    ("lens", "aberration", Look, 0),
    ("tools", "debug", Debug, 0),
];

impl Kind {
    fn last(self) -> u16 {
        match self {
            Switch => 1,
            Grade => 5,
            Resolution => OUTPUTS.len() as u16 - 1,
            Percent => 66,
            Exposure => 63,
            Look => 200,
            Debug => 22,
        }
    }
    fn encode(self, tick: u16) -> Value {
        match self {
            Resolution => json!(OUTPUTS[tick as usize]),
            Switch => json!(tick == 1),
            Percent => json!(34 + tick),
            Exposure => json!((tick + 1) as f64 / 8.0),
            Look => json!(tick as f64 / 100.0),
            _ => json!(tick),
        }
    }
    fn parse(self, v: &Value) -> Option<u16> {
        let step = match self {
            Resolution => {
                return OUTPUTS
                    .iter()
                    .position(|r| *v == json!(r))
                    .map(|i| i as u16)
            }
            Switch => return v.as_bool().map(u16::from),
            Percent => v.as_f64()? - 34.,
            Exposure => v.as_f64()? * 8. - 1.,
            Look => v.as_f64()? * 100.,
            _ => v.as_f64()?,
        };
        (step >= 0. && step <= self.last() as f64 && (step - step.round()).abs() < 0.00001)
            .then(|| step.round() as u16)
    }
    fn display(self, tick: u16) -> String {
        match self {
            Resolution => {
                if tick == 0 {
                    label("auto")
                } else {
                    let [w, h] = OUTPUTS[tick as usize];
                    format!("{w}×{h}")
                }
            }
            Switch => label(if tick == 1 { "on" } else { "off" }),
            Percent => format!("{}%", tick + 34),
            Exposure => format!("×{}", (tick + 1) as f64 / 8.0),
            Look => format!("{tick}%"),
            Grade => label(&format!("q{tick}")),
            Debug => format!("{tick} {}", label(&format!("d{tick}"))),
        }
    }
}

pub(super) fn defaults() -> Values {
    ORDER
        .iter()
        .map(|&(_, id, _, tick)| (id.to_owned(), tick))
        .collect()
}

pub(super) fn parse(fields: &Value, mut base: Values) -> Result<Values> {
    let invalid = || label("invalid");
    for (id, v) in fields.as_object().ok_or_else(invalid)? {
        let kind = ORDER.iter().find(|f| f.1 == id).ok_or_else(invalid)?.2;
        base.insert(
            id.clone(),
            kind.parse(v)
                .ok_or_else(|| format!("{} · {id}", invalid()))?,
        );
    }
    Ok(base)
}

pub(super) fn encode(values: &Values, render: bool) -> Value {
    let mut out = json!({});
    let mut look = json!({});
    for &(_, id, kind, _) in ORDER {
        let v = kind.encode(values[id]);
        if render && kind == Look {
            look[id] = v
        } else {
            out[id] = v
        }
    }
    if render {
        out["look"] = look;
    }
    out
}

pub(super) struct Limits {
    pub sr: bool,
    pub fg: bool,
    pub active: u32,
    pub selected: bool,
}

pub(super) fn groups(values: &Values, limits: &Limits) -> Vec<ParameterGroup> {
    let mut groups: Vec<ParameterGroup> = vec![];
    let mut current = "";
    let sr = limits.selected && limits.active & 64 != 0;
    for &(group, id, kind, _) in ORDER {
        if current != group {
            groups.push(ParameterGroup {
                label: label(group),
                fields: vec![],
            });
            current = group;
        }
        let tick = values[id];
        let mut enabled = true;
        let hint = match id {
            "sr" if !limits.sr => {
                enabled = tick != 0;
                label("no_sr")
            }
            "percent" if !limits.sr => {
                enabled = false;
                String::new()
            }
            "fg" if !limits.fg => {
                enabled = tick != 0;
                label("no_fg")
            }
            "sr" if sr => label("sr_active"),
            "hdr" if limits.selected && tick != 0 && limits.active & 256 == 0 => label("sdr"),
            "ray" if values["quality"] < 2 => label("low"),
            "ray" if limits.selected && tick == 1 && limits.active & 512 == 0 => label("raster"),
            "taa" | "sharpen" if sr => {
                enabled = false;
                label("covered")
            }
            _ => String::new(),
        };
        groups.last_mut().unwrap().fields.push(Parameter {
            id: id.into(),
            label: label(id),
            display: kind.display(tick),
            tick,
            last: kind.last(),
            choices: if kind == Grade {
                (0..=kind.last()).map(|i| kind.display(i)).collect()
            } else {
                vec![]
            },
            toggle: kind == Switch,
            enabled,
            hint,
        });
    }
    groups
}

pub(super) fn set(values: &mut Values, id: &str, tick: u16) -> Result<()> {
    let Some(field) = ORDER.iter().find(|f| f.1 == id) else {
        return Err(label("invalid"));
    };
    if tick > field.2.last() {
        return Err(label("invalid"));
    }
    values.insert(id.to_owned(), tick);
    Ok(())
}
