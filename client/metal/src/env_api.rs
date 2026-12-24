//! `Renderer` 的环境视觉特效公开接口：方向光阴影、天气云雨雪、水下/熔岩浸没与天空覆盖。
use mw_scene::voxel::sky::SkyState;

use crate::shadow::{ShadowConfig, ShadowQuality, ShadowStats};
use crate::water_fx::SubmergedState;
use crate::weather::WeatherState;
use crate::Renderer;

impl Renderer {
    /// 设置方向光阴影质量档位（支持 [`ShadowQuality::Off`] 安全关闭）。
    pub fn set_shadow_quality(&mut self, quality: ShadowQuality) {
        self.inner.set_shadow_quality(quality);
    }

    /// 设置完整的方向光阴影配置（质量、偏移与强度）。
    pub fn set_shadow_config(&mut self, config: ShadowConfig) {
        self.inner.set_shadow_config(config);
    }

    /// 返回当前方向光阴影统计（分辨率与累计重绘次数）。
    pub fn shadow_stats(&self) -> ShadowStats {
        self.inner.shadow_stats()
    }

    /// 设置天气状态（云层遮蔽、雨雪强度、雷暴、湿润度与云钟）。
    pub fn set_weather(&mut self, state: WeatherState) {
        self.inner.set_weather(state);
    }

    /// 上传天气 `RainCover` 高度表（32×32）与降雪列位图（32 个 `u32`）。
    pub fn set_rain_cover(&mut self, heights: &[f32], snow_bits: &[u32]) {
        self.inner.set_rain_cover(heights, snow_bits);
    }

    /// 设置由 `SkyState::with_weather` 等算出的天气覆盖天空状态；传 `None` 恢复纯昼夜循环。
    pub fn set_sky_override(&mut self, sky: Option<SkyState>) {
        self.inner.set_sky_override(sky);
    }

    /// 设置当前帧水下或熔岩浸没后处理状态。
    pub fn set_submerged(&mut self, state: SubmergedState) {
        self.inner.set_submerged(state);
    }

    /// 开关云层绘制（默认开启）。
    pub fn set_clouds_enabled(&mut self, on: bool) {
        self.inner.set_clouds_enabled(on);
    }
}
