//! 只登记本地目录。成品只描述固定管线的参数、变体摘要和允许的端口。
use super::{
    fields::{self, Values},
    label, Device, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub(super) const LIGHT: &str = "builtin:light";
pub(super) const ADVANCED: &str = "builtin:advanced";

#[derive(Clone)]
pub(super) struct Module {
    pub slot: Option<usize>,
    pub manifest: String,
    pub required: bool,
    pub check: Result<Value>,
}
impl Module {
    pub fn id(&self) -> &str {
        self.check
            .as_ref()
            .ok()
            .and_then(|m| m["files"][0]["path"].as_str())
            .unwrap_or(&self.manifest)
    }
    pub fn fields(&self) -> &'static [&'static str] {
        match self.slot {
            None => &["sr", "fg"],
            Some(0) => &["palette0"],
            _ => &["palette1"],
        }
    }
    pub fn inspect(&mut self, device: &mut Device, root: &Path) {
        self.check = device.query(if self.slot.is_some() {
            json!({"op":"palette","root":root,"manifest":self.manifest})
        } else {
            json!({"op":"reconstruction"})
        });
    }
}

#[derive(Clone)]
pub(super) struct Pack {
    pub key: String,
    pub title: String,
    pub version: String,
    pub advanced: bool,
    pub origin: Option<PathBuf>,
    pub raw: Value,
    pub modules: Vec<Module>,
    pub defaults: Values,
    pub saved: Values,
    pub draft: Values,
    pub pending: bool,
    pub problem: Option<String>,
    pub notice: String,
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !s.starts_with('.')
        && !s.ends_with('.')
}
pub(super) fn check_keys(v: &Value, known: &[&str]) -> Result<()> {
    if v.as_object()
        .is_none_or(|o| o.keys().any(|k| !known.contains(&k.as_str())))
    {
        return Err(label("invalid"));
    }
    Ok(())
}
impl Pack {
    pub fn builtin(advanced: bool, sdk: bool) -> Self {
        let mut defaults = fields::defaults();
        if !advanced {
            defaults.insert("saturation".into(), 100);
        }
        let mut p = Self {
            key: if advanced { ADVANCED } else { LIGHT }.into(),
            title: String::new(),
            version: "1.0".into(),
            advanced,
            origin: None,
            raw: Value::Null,
            modules: vec![],
            saved: defaults.clone(),
            draft: defaults.clone(),
            defaults,
            problem: None,
            notice: String::new(),
            pending: false,
        };
        if advanced && sdk {
            p.modules.push(Module {
                slot: None,
                manifest: "reconstruction/pass.json".into(),
                required: false,
                check: Err(label("pending")),
            });
        }
        p
    }
    pub fn name(&self) -> String {
        match self.key.as_str() {
            ADVANCED => label("advanced"),
            LIGHT => label("base"),
            _ => self.title.clone(),
        }
    }
    pub fn source(&self) -> String {
        self.origin
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| mw_ui::i18n::tr("shaderpack.builtin.source"))
    }
    pub fn broken(key: &str, path: &Path, why: String) -> Self {
        let mut p = Self::builtin(false, false);
        p.origin = Some(path.to_owned());
        p.key = key.into();
        p.title = key.trim_start_matches("local:").into();
        p.version.clear();
        p.problem = Some(why);
        p
    }
    pub fn open(device: &mut Device, path: &Path, advanced: bool, sdk: bool) -> Result<Self> {
        let doc = device.query(json!({"op":"pack","root":path}))?;
        check_keys(
            &doc,
            &[
                "format",
                "name",
                "id",
                "version",
                "base",
                "settings",
                "extensions",
                "plans",
            ],
        )?;
        let key = |k: &str| doc[k].as_str().ok_or_else(|| label("invalid"));
        let id = key("id")?;
        let title = key("name")?.trim();
        let version = key("version")?;
        if doc["format"] != 1
            || !token(id)
            || !token(version)
            || title.is_empty()
            || title.chars().count() > 52
            || title.chars().any(|c| {
                c.is_control()
                    || ('\u{202a}'..='\u{202e}').contains(&c)
                    || ('\u{2066}'..='\u{2069}').contains(&c)
            })
        {
            return Err(label("invalid"));
        }
        let high = match key("base")? {
            "advanced" if advanced => true,
            "light" => false,
            _ => return Err(label("incompatible")),
        };
        let custom = doc.get("plans").is_some();
        let mut p = Self::builtin(high, sdk && !custom);
        p.key = format!("local:{id}");
        p.version = version.into();
        p.title = title.into();
        p.origin = Some(path.to_owned());
        if custom {
            let plans = doc["plans"].as_object().ok_or_else(|| label("invalid"))?;
            let names = if high {
                [
                    "aurora",
                    "aurora_pair",
                    "aurora_raster",
                    "aurora_pair_raster",
                ]
            } else {
                ["default", "single", "stereo", "inspect"]
            };
            if plans.len() != 4
                || names.iter().any(|n| {
                    !plans
                        .get(*n)
                        .and_then(Value::as_str)
                        .is_some_and(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
                })
            {
                return Err(label("invalid"));
            }
        }
        if let Some(ext) = doc.get("extensions") {
            for e in ext.as_array().ok_or_else(|| label("invalid"))? {
                check_keys(e, &["manifest", "slot", "required"])?;
                let slot = e["slot"].as_u64().ok_or_else(|| label("invalid"))? as usize;
                if high || slot >= 2 || p.modules.iter().any(|m| m.slot == Some(slot)) {
                    return Err(label("incompatible"));
                }
                let required = e["required"].as_bool().ok_or_else(|| label("invalid"))?;
                let manifest = e["manifest"]
                    .as_str()
                    .ok_or_else(|| label("invalid"))?
                    .to_owned();
                p.modules.push(Module {
                    slot: Some(slot),
                    manifest,
                    required,
                    check: Err(label("pending")),
                });
                p.defaults
                    .insert(format!("palette{slot}"), u16::from(required));
            }
        }
        if let Some(settings) = doc.get("settings") {
            p.defaults = p.parse(settings)?;
        }
        p.saved = p.defaults.clone();
        p.draft = p.defaults.clone();
        p.raw = doc;
        Ok(p)
    }
    pub fn encode(&self, values: &Values) -> Value {
        let mut data = fields::encode(values, false);
        if !self.advanced {
            data.as_object_mut()
                .unwrap()
                .retain(|id, _| matches!(id.as_str(), "output" | "exposure" | "saturation"));
        }
        for m in &self.modules {
            if let Some(i) = m.slot {
                let id = format!("palette{i}");
                data[&id] = json!(values[&id] != 0);
            }
        }
        data
    }
    pub fn parse(&self, values: &Value) -> Result<Values> {
        let mut data = values.clone();
        let obj = data.as_object_mut().ok_or_else(|| label("invalid"))?;
        let mut defaults = self.defaults.clone();
        if !self.advanced {
            for m in &self.modules {
                let id = m.fields()[0];
                if let Some(v) = obj.remove(id) {
                    let enabled = v.as_bool().ok_or_else(|| label("invalid"))?;
                    defaults.insert(id.into(), u16::from(enabled || m.required));
                }
            }
            check_keys(&data, &["output", "exposure", "saturation"])?;
        }
        fields::parse(&data, defaults)
    }
    pub fn restore(&mut self, profiles: &Value) {
        if let Some(data) = profiles.get(&self.key) {
            match self.parse(data) {
                Ok(v) => {
                    self.saved = v.clone();
                    self.draft = v;
                }
                Err(reason) => self.notice = reason,
            }
        }
    }
    pub fn inspect(&mut self, device: &mut Device) {
        for m in &mut self.modules {
            m.inspect(device, self.origin.as_deref().unwrap_or(Path::new("")))
        }
    }
}

pub(super) type Catalog = BTreeMap<String, Pack>;
