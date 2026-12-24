//! 场景、体素与天气着色器共用的每帧统一缓冲布局。
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mw_scene::voxel::sky::{DayCycle, SkyState};

use crate::targets::CameraStep;
use crate::types::FogConfig;

/// 环境特效写入 `SceneUniforms` 的附加字段包。
#[derive(Clone, Copy)]
pub(crate) struct SceneEnv {
    pub(crate) light_vp: Mat4,
    pub(crate) shadow_params: [f32; 4],
    pub(crate) weather_params: [f32; 4],
    pub(crate) water_params: [f32; 4],
    pub(crate) cloud_params: [f32; 4],
}

/// 场景与体素着色器共用的每帧统一缓冲布局（544 字节，16 字节对齐）。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct SceneUniforms {
    pub(crate) view_proj: [f32; 16],
    pub(crate) unjittered_vp: [f32; 16],
    pub(crate) prev_unjittered_vp: [f32; 16],
    pub(crate) inv_vp: [f32; 16],
    pub(crate) prev_sky_vp: [f32; 16],
    pub(crate) light_vp: [f32; 16],
    pub(crate) eye_time: [f32; 4],
    pub(crate) sun_dir: [f32; 4],
    pub(crate) sky_zenith: [f32; 4],
    pub(crate) sky_horizon: [f32; 4],
    pub(crate) fog_color: [f32; 4],
    pub(crate) fog_params: [f32; 4],
    pub(crate) shadow_params: [f32; 4],
    pub(crate) weather_params: [f32; 4],
    pub(crate) water_params: [f32; 4],
    pub(crate) cloud_params: [f32; 4],
}

impl SceneUniforms {
    /// 计算当前帧有效天空状态（优先使用天气覆盖）。
    pub(crate) fn resolve_sky(time_of_day: f32, sky_override: Option<SkyState>) -> SkyState {
        sky_override.unwrap_or_else(|| DayCycle::new(time_of_day).state())
    }

    /// 按相机步进、天空、雾效和环境特效参数生成统一缓冲数据。
    pub(crate) fn build(
        step: &CameraStep,
        seconds: f32,
        sky: SkyState,
        fog: FogConfig,
        env: &SceneEnv,
    ) -> Self {
        let sun = Vec3::from(sky.sun_dir).normalize_or_zero();
        let [fog_start, fog_end, fog_on] = fog.resolve(step.far);
        Self {
            view_proj: step.eye_proj_jittered.to_cols_array(),
            unjittered_vp: step.unjittered_vp.to_cols_array(),
            prev_unjittered_vp: step.prev_unjittered_vp.to_cols_array(),
            inv_vp: step.inv_eye_proj.to_cols_array(),
            prev_sky_vp: step.prev_sky_vp.to_cols_array(),
            light_vp: env.light_vp.to_cols_array(),
            eye_time: [step.eye.x, step.eye.y, step.eye.z, seconds],
            sun_dir: [sun.x, sun.y, sun.z, sky.daylight],
            sky_zenith: [sky.zenith[0], sky.zenith[1], sky.zenith[2], 1.0],
            sky_horizon: [sky.horizon[0], sky.horizon[1], sky.horizon[2], 1.0],
            fog_color: [sky.fog[0], sky.fog[1], sky.fog[2], sky.dusk],
            fog_params: [fog_start, fog_end, fog_on, 0.0],
            shadow_params: env.shadow_params,
            weather_params: env.weather_params,
            water_params: env.water_params,
            cloud_params: env.cloud_params,
        }
    }
}
