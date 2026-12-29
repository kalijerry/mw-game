//! 方向光阴影贴图配置、正交光空间矩阵计算与跨平台质量档位。
//!
//! macOS 实机 GPU 深度通道位于 [`gpu`] 子模块；非 macOS 平台仍可调用纯数学接口与单测。

use glam::{Mat4, Vec3};

#[cfg(target_os = "macos")]
mod dynamic;
#[cfg(target_os = "macos")]
mod gpu;
#[cfg(target_os = "macos")]
pub(crate) use self::dynamic::DynamicShadowBatch;
#[cfg(target_os = "macos")]
pub(crate) use self::gpu::ShadowPass;

/// 方向光阴影贴图质量档位（支持安全关闭）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadowQuality {
    /// 关闭阴影贴图与阴影通道绘制（安全退回纯半球光/天光）。
    Off,
    /// 低档：`512×512`，覆盖半径 `36` 格。
    Low,
    /// 中档：`1024×1024`，覆盖半径 `56` 格。
    #[default]
    Medium,
    /// 高档：`2048×2048`，覆盖半径 `80` 格。
    High,
}

impl ShadowQuality {
    /// 阴影贴图边长（像素）；关闭时为 `0`。
    pub const fn map_size(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Low => 512,
            Self::Medium => 1024,
            Self::High => 2048,
        }
    }

    /// 光空间正交视锥覆盖半径（方块）；关闭时为 `0.0`。
    pub const fn radius(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Low => 36.0,
            Self::Medium => 56.0,
            Self::High => 80.0,
        }
    }

    /// 是否实际启用阴影贴图。
    pub const fn is_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// 方向光阴影参数配置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowConfig {
    /// 阴影贴图质量档位。
    pub quality: ShadowQuality,
    /// 深度偏移（避免自阴影条纹）。
    pub bias: f32,
    /// 最大阴影压暗强度（`0.0..=1.0`）。
    pub strength: f32,
}

impl Default for ShadowConfig {
    fn default() -> Self {
        Self {
            quality: ShadowQuality::Medium,
            bias: 0.0022,
            strength: 0.52,
        }
    }
}

/// 阴影通道运行时的轻量摘要。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShadowStats {
    /// 当前生效的贴图分辨率（关闭时为 `0`）。
    pub map_size: u32,
    /// 累计重绘阴影贴图次数。
    pub redraws: u64,
}

/// 根据太阳方向和相机局部位置构建纹素对齐的正交光空间矩阵（Metal 深度 `[0, 1]`）。
///
/// 将视锥中心对齐到光空间纹素整数倍，避免相机平移时阴影边缘抖动。
pub fn build_light_vp(eye_local: Vec3, sun_dir: Vec3, radius: f32, map_size: u32) -> Mat4 {
    let dir = sun_dir.normalize_or_zero();
    if dir.length_squared() < 1e-4 || radius <= 0.0 || map_size == 0 {
        return Mat4::IDENTITY;
    }
    let up = if dir.y.abs() > 0.96 { Vec3::Z } else { Vec3::Y };
    let light_view_origin = Mat4::look_to_rh(Vec3::ZERO, -dir, up);
    let eye_ls = light_view_origin.transform_point3(eye_local);
    let texel = (radius * 2.0) / map_size as f32;
    let snapped_x = (eye_ls.x / texel).round() * texel;
    let snapped_y = (eye_ls.y / texel).round() * texel;
    let inv_view = light_view_origin.inverse();
    let target = inv_view.transform_point3(Vec3::new(snapped_x, snapped_y, eye_ls.z));

    let back = radius * 2.5;
    let light_pos = target + dir * back;
    let view = Mat4::look_at_rh(light_pos, target, up);
    let proj = Mat4::orthographic_rh(-radius, radius, -radius, radius, 1.0, radius * 5.0);
    proj * view
}

/// 计算当前帧阴影统一参数 `[enabled, bias, texel_size, effective_strength]`。
pub fn shadow_uniform_params(config: ShadowConfig, sun_y: f32, overcast: f32) -> [f32; 4] {
    if !config.quality.is_enabled() || sun_y <= -0.02 {
        return [0.0, config.bias.max(0.0), 0.0, 0.0];
    }
    let horizon_fade = ((sun_y + 0.02) / 0.18).clamp(0.0, 1.0);
    let weather_fade = (1.0 - overcast.clamp(0.0, 1.0) * 0.78).max(0.0);
    let strength = config.strength.clamp(0.0, 1.0) * horizon_fade * weather_fade;
    let inv = 1.0 / config.quality.map_size() as f32;
    [1.0, config.bias.clamp(0.0, 0.05), inv, strength]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_sizes_and_disable_path() {
        assert!(!ShadowQuality::Off.is_enabled());
        assert_eq!(ShadowQuality::Off.map_size(), 0);
        assert_eq!(ShadowQuality::Low.map_size(), 512);
        assert_eq!(ShadowQuality::Medium.map_size(), 1024);
        assert_eq!(ShadowQuality::High.map_size(), 2048);

        let off = ShadowConfig {
            quality: ShadowQuality::Off,
            ..Default::default()
        };
        assert_eq!(shadow_uniform_params(off, 0.8, 0.0)[0], 0.0);
        assert_eq!(
            shadow_uniform_params(ShadowConfig::default(), -0.2, 0.0)[0],
            0.0
        );
        let wet = shadow_uniform_params(ShadowConfig::default(), 0.8, 1.0);
        let dry = shadow_uniform_params(ShadowConfig::default(), 0.8, 0.0);
        assert!(wet[3] < dry[3]);
    }

    #[test]
    fn light_vp_maps_eye_inside_metal_clip_volume() {
        let eye = Vec3::new(12.3, 4.5, -7.8);
        let sun = Vec3::new(0.4, 0.85, 0.3).normalize();
        let vp = build_light_vp(eye, sun, 56.0, 1024);
        let clip = vp * eye.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 0.05 && ndc.y.abs() < 0.05);
        assert!((0.0..=1.0).contains(&ndc.z));
    }
}
