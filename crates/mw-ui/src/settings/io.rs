//! 设置的范围收敛与 JSON 序列化/反序列化（从 `settings.rs` 拆出以控制单文件规模）。

use super::{
    default_locale, default_sim_distance, sim_distance_bounds, Settings, FPS_CAPS, MAX_THREADS,
    MAX_VIEW_CHUNKS,
};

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
        if !FPS_CAPS.contains(&self.fps_cap) {
            self.fps_cap = 0;
        }
        self
    }

    /// 序列化为格式化的 JSON 字符串。
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings must be serializable")
    }

    /// 文件损坏时返回错误，由调用方决定是否改用默认值。
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        let missing_sim = value
            .as_object()
            .is_some_and(|map| !map.contains_key("simulation_distance"));
        let mut settings: Settings = serde_json::from_value(value)?;
        if missing_sim {
            settings.simulation_distance = default_sim_distance(settings.render_distance);
        }
        Ok(settings.clamped())
    }
}
