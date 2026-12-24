//! 水下与熔岩浸没状态及屏幕后处理参数（跨平台公共类型）。
//!
//! macOS 实机 GPU 屏幕空间水下/熔岩后处理通道位于 [`gpu`] 子模块。

use bytemuck::{Pod, Zeroable};

#[cfg(target_os = "macos")]
mod gpu;
#[cfg(target_os = "macos")]
pub(crate) use self::gpu::WaterFxPass;

/// 镜头浸没状态（支持水下与熔岩两种模式）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SubmergedState {
    /// 正上方水面世界高度（仅水下有效）。
    pub surface_y: f32,
    /// 镜头所在处天光比例（`0.0..=1.0`）。
    pub sky: f32,
    /// 镜头所在处方块光比例（`0.0..=1.0`）。
    pub lamp: f32,
    /// 是否处于水下。
    pub underwater: bool,
    /// 是否浸没在熔岩中（优先级高于水下）。
    pub in_lava: bool,
}

impl SubmergedState {
    /// 是否需要执行浸没屏幕后处理通道。
    pub const fn is_active(self) -> bool {
        self.underwater || self.in_lava
    }

    /// 生成 `SceneUniforms.water_params`（`[surface_y, underwater, in_lava, sky]`）。
    pub fn to_scene_params(self) -> [f32; 4] {
        [
            self.surface_y,
            if self.underwater { 1.0 } else { 0.0 },
            if self.in_lava { 1.0 } else { 0.0 },
            self.sky.clamp(0.0, 1.0),
        ]
    }
}

/// GPU 端水下/熔岩后处理统一缓冲结构（与 `water_post.wgsl` 精确对齐）。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct WaterPostUniforms {
    /// `[surface_y, underwater, in_lava, sky_light]`。
    pub params: [f32; 4],
    /// `[time_sec, eye_world_y, near, far]`。
    pub camera: [f32; 4],
    /// `[lamp_light, aspect, daylight, 0.0]`。
    pub extra: [f32; 4],
}

impl WaterPostUniforms {
    /// 构建单帧水下/熔岩后处理统一参数。
    pub fn build(
        state: SubmergedState,
        seconds: f32,
        eye_y: f32,
        near: f32,
        far: f32,
        aspect: f32,
        daylight: f32,
    ) -> Self {
        Self {
            params: state.to_scene_params(),
            camera: [seconds, eye_y, near, far.max(near + 1.0)],
            extra: [
                state.lamp.clamp(0.0, 1.0),
                aspect.max(0.1),
                daylight.clamp(0.05, 1.0),
                0.0,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submerged_state_activation_and_uniform_size() {
        assert_eq!(std::mem::size_of::<WaterPostUniforms>(), 48);
        let dry = SubmergedState::default();
        assert!(!dry.is_active());
        assert_eq!(dry.to_scene_params(), [0.0, 0.0, 0.0, 0.0]);

        let wet = SubmergedState {
            surface_y: 62.5,
            sky: 0.9,
            lamp: 0.2,
            underwater: true,
            in_lava: false,
        };
        assert!(wet.is_active());
        assert_eq!(wet.to_scene_params(), [62.5, 1.0, 0.0, 0.9]);

        let lava = SubmergedState {
            in_lava: true,
            ..Default::default()
        };
        assert!(lava.is_active());
        assert_eq!(lava.to_scene_params()[2], 1.0);
    }
}
