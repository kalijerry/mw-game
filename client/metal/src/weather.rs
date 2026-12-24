//! 天气状态、云钟与雨雪覆盖数据打包（跨平台公共类型）。
//!
//! macOS 实机 GPU 云层与雨雪粒子渲染通道位于 [`gpu`] 子模块。

use bytemuck::{Pod, Zeroable};

#[cfg(target_os = "macos")]
mod gpu;
#[cfg(target_os = "macos")]
pub(crate) use self::gpu::WeatherPass;

/// `RainCover` 单边列数（与 `mw_scene::voxel::rain::SIDE` 对齐）。
pub const RAIN_COVER_SIDE: usize = 32;
/// `RainCover` 总列数（`32×32 = 1024`）。
pub const RAIN_COVER_CELLS: usize = RAIN_COVER_SIDE * RAIN_COVER_SIDE;
/// 雨丝与雪花默认最大绘制实例数。
pub const DEFAULT_RAIN_INSTANCES: u32 = 3072;

/// 传入 `mw-metal` 的每帧天气状态快照。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherState {
    /// 天光扣减程度（`0.0..=1.0`）。
    pub gloom: f32,
    /// 降雨/降雪粒子强度（`0.0..=1.0`）。
    pub rain: f32,
    /// 雷暴阴沉强度（`0.0..=1.0`）。
    pub storm: f32,
    /// 露天表面湿润度（`0.0..=1.0`）。
    pub wet: f32,
    /// 云层遮蔽率（`0.0..=1.0`）。
    pub overcast: f32,
    /// 云层连续飘移时钟（秒）。
    pub cloud_clock: f32,
    /// 风向斜率 `[x, z]`（正值沿对应轴倾斜）。
    pub wind: [f32; 2],
    /// 是否强制全区域按雪花渲染（便于无覆盖数据测试或高寒场景）。
    pub force_snow: bool,
    /// 渲染原点相对世界整数格的 XZ 模 32 偏移（对齐 `RainCover` 取模索引）。
    pub origin_mod32: [f32; 2],
}

impl Default for WeatherState {
    fn default() -> Self {
        Self {
            gloom: 0.0,
            rain: 0.0,
            storm: 0.0,
            wet: 0.0,
            overcast: 0.0,
            cloud_clock: 0.0,
            wind: [0.06, 0.03],
            force_snow: false,
            origin_mod32: [0.0, 0.0],
        }
    }
}

/// GPU 端雨雪统一缓冲结构（与 `weather.wgsl` 精确对齐，共 4256 字节）。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct RainUniforms {
    /// `[rain_amount, wind_x, wind_z, thickness]`。
    pub info: [f32; 4],
    /// `[origin_mod_x, 0.0, origin_mod_z, force_snow]`。
    pub origin: [f32; 4],
    /// 32×32 露天最低高度（打包为 256 个 `vec4<f32>`）。
    pub cover: [[f32; 4]; 256],
    /// 32 行降雪位图（打包为 8 个 `vec4<u32>`）。
    pub snow: [[u32; 4]; 8],
}

impl Default for RainUniforms {
    fn default() -> Self {
        Self {
            info: [0.0, 0.06, 0.03, 1.0],
            origin: [0.0, 0.0, 0.0, 0.0],
            cover: [[-1024.0; 4]; 256],
            snow: [[0; 4]; 8],
        }
    }
}

impl RainUniforms {
    /// 将 `WeatherState` 与可选的 `RainCover` 高度/雪位图打包为 GPU 统一数据。
    pub fn pack(state: &WeatherState, heights: Option<&[f32]>, snow_bits: Option<&[u32]>) -> Self {
        let mut out = Self {
            info: [
                state.rain.clamp(0.0, 1.0),
                state.wind[0],
                state.wind[1],
                1.0,
            ],
            origin: [
                state.origin_mod32[0],
                0.0,
                state.origin_mod32[1],
                if state.force_snow { 1.0 } else { 0.0 },
            ],
            cover: [[-1024.0; 4]; 256],
            snow: [[0; 4]; 8],
        };
        if let Some(h) = heights {
            let n = h.len().min(RAIN_COVER_CELLS);
            for (i, &val) in h.iter().take(n).enumerate() {
                out.cover[i / 4][i % 4] = val;
            }
        }
        if let Some(bits) = snow_bits {
            for (i, &word) in bits.iter().take(RAIN_COVER_SIDE).enumerate() {
                out.snow[i / 4][i % 4] = word;
            }
        }
        out
    }
}

/// 按天气状态生成 `SceneUniforms.weather_params`（`[overcast, wet, storm, rain]`）。
pub fn weather_uniform_params(state: &WeatherState) -> [f32; 4] {
    [
        state.overcast.clamp(0.0, 1.0),
        state.wet.clamp(0.0, 1.0),
        state.storm.clamp(0.0, 1.0),
        state.rain.clamp(0.0, 1.0),
    ]
}

/// 按天气状态和当前日光生成 `SceneUniforms.cloud_params`（`[clock, overcast, storm, day]`）。
pub fn cloud_uniform_params(state: &WeatherState, daylight: f32) -> [f32; 4] {
    [
        state.cloud_clock,
        state.overcast.clamp(0.0, 1.0),
        state.storm.clamp(0.0, 1.0),
        daylight.clamp(0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_uniforms_layout_and_packing() {
        assert_eq!(std::mem::size_of::<RainUniforms>(), 4256);
        let state = WeatherState {
            rain: 0.75,
            overcast: 0.9,
            wet: 0.5,
            storm: 0.25,
            force_snow: true,
            origin_mod32: [4.0, 12.0],
            ..Default::default()
        };
        let mut heights = vec![10.0; RAIN_COVER_CELLS];
        heights[5] = 64.5;
        let mut snow = [0u32; RAIN_COVER_SIDE];
        snow[3] = 0b1010;
        let packed = RainUniforms::pack(&state, Some(&heights), Some(&snow));
        assert_eq!(packed.info[0], 0.75);
        assert_eq!(packed.origin[3], 1.0);
        assert_eq!(packed.cover[1][1], 64.5);
        assert_eq!(packed.snow[0][3], 0b1010);
        assert_eq!(weather_uniform_params(&state), [0.9, 0.5, 0.25, 0.75]);
    }
}
