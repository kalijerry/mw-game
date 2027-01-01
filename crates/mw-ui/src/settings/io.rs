//! 设置的范围收敛与 JSON 序列化/反序列化（从 `settings.rs` 拆出以控制单文件规模）。

use super::picture::BUILTIN_PACK;
use super::{default_sim_distance, sim_distance_bounds, Settings, FPS_CAPS};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

pub(super) fn default_locale() -> String {
    crate::i18n::DEFAULT_LOCALE.to_owned()
}

/// 视距和细节距离的上限（区块）。
pub const MAX_VIEW_CHUNKS: u32 = 64;
/// 视距超过它时，设置页提示内存和加载代价。
pub const HEAVY_VIEW_CHUNKS: u32 = 32;
/// 配置里线程数的上限，只挡住明显写错的值。
pub const MAX_THREADS: u32 = 1024;

pub(super) fn default_true() -> bool {
    true
}

pub(super) fn default_one() -> u32 {
    1
}

impl Settings {
    /// 将所有数值与子结构字段收敛到合法范围。
    pub fn clamped(mut self) -> Self {
        self.locale = crate::i18n::Locale::parse(&self.locale)
            .map_or_else(|_| default_locale(), |l| l.as_str().to_owned());
        self.render_distance = self.render_distance.clamp(2, MAX_VIEW_CHUNKS);
        self.detail_distance = self.detail_distance.clamp(2, MAX_VIEW_CHUNKS);
        let (sim_lo, sim_hi) = sim_distance_bounds(self.render_distance);
        self.simulation_distance = self.simulation_distance.clamp(sim_lo, sim_hi);
        self.fov = self.fov.clamp(50.0, 110.0);
        self.fly_speed = if self.fly_speed > 0.0 {
            self.fly_speed.clamp(2.0, 200.0)
        } else {
            0.0
        };
        self.sensitivity = self.sensitivity.clamp(0.1, 3.0);
        if self.gui_scale > 0.0 {
            self.gui_scale = self.gui_scale.clamp(1.0, 3.0);
        } else {
            self.gui_scale = 0.0;
        }
        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self.sim_threads = self.sim_threads.clamp(1, MAX_THREADS);
        self.chunk_threads = self.chunk_threads.clamp(1, MAX_THREADS);
        self.accessibility = self.accessibility.clamped();
        self.audio = self.audio.clamped();
        self.upscale = self.upscale.clamped();
        self.upscale.needs_smoothing = self.shaders.needs_smoothing();
        self.output_device = self
            .output_device
            .map(|d| d.trim().to_owned())
            .filter(|d| !d.is_empty());
        self.lens.clamp();
        self.camera.clamp();
        self.clouds.clamp();
        for pack in self.parked_packs.values_mut() {
            pack.clouds.clamp();
            pack.lamps.clamp();
        }
        self.optics.clamp();
        self.look.clamp();
        self.lamps.clamp();
        self.sky.clamp();
        self.materials.clamp();
        self.tape.clamp();
        self.water.clamp();
        for pack in self.parked_packs.values_mut() {
            pack.water.clamp();
        }
        if self.shader_pack.is_empty() {
            self.shader_pack = BUILTIN_PACK.to_owned();
        }
        if !FPS_CAPS.contains(&self.fps_cap) {
            self.fps_cap = 0;
        }
        self
    }

    /// 序列化为格式化的 JSON 字符串。
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings must be serializable")
    }

    /// 文件不是 JSON 对象时返回错误，由调用方决定是否改用默认值。
    /// 个别字段写错或是认不出的旧值时只丢那一项。
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        let missing_sim = value
            .as_object()
            .is_some_and(|map| !map.contains_key("simulation_distance"));
        let mut settings: Settings = recover(value)?;
        if missing_sim {
            settings.simulation_distance = default_sim_distance(settings.render_distance);
        }
        Ok(settings.clamped())
    }
}

/// 整体读不进时逐项放回默认对象，只丢读不了的项；子对象同样处理。
fn recover<T: DeserializeOwned>(value: Value) -> Result<T, serde_json::Error> {
    let error = match serde_json::from_value(value.clone()) {
        Ok(parsed) => return Ok(parsed),
        Err(error) => error,
    };
    let Value::Object(map) = value else {
        return Err(error);
    };
    let mut kept = Value::Object(Map::new());
    for (key, item) in map {
        salvage::<T>(&mut kept, &mut vec![key], item);
    }
    serde_json::from_value(kept)
}

/// 把 `item` 放到 `path`；整个放不进而它是对象时，逐个放它的子项。
fn salvage<T: DeserializeOwned>(kept: &mut Value, path: &mut Vec<String>, item: Value) {
    let fits = |kept: &mut Value, item: Value| {
        let mut next = kept.clone();
        let mut at = &mut next;
        for key in path.iter() {
            at = &mut at[key.as_str()];
        }
        *at = item;
        let ok = serde_json::from_value::<T>(next.clone()).is_ok();
        if ok {
            *kept = next;
        }
        ok
    };
    if fits(kept, item.clone()) {
        return;
    }
    let Value::Object(map) = item else {
        return;
    };
    if !fits(kept, Value::Object(Map::new())) {
        return;
    }
    for (key, child) in map {
        path.push(key);
        salvage::<T>(kept, path, child);
        path.pop();
    }
}
