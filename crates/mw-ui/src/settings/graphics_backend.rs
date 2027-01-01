//! 下次启动使用的渲染后端偏好与本次启动实际使用的图形接口。

use super::Settings;
use crate::i18n::{tr, tr_args};
use serde::{Deserialize, Serialize};

/// 渲染后端偏好。跨平台共用存档时保留原值，只在读取时筛选本机支持的选项。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "serde_json::Value")]
pub enum GraphicsBackend {
    /// 由客户端自动选择。
    #[default]
    Auto,
    /// Vulkan。
    Vulkan,
    /// Direct3D 12。
    Dx12,
    /// 实验性的原生 Metal 渲染宿主。
    NativeMetal,
    /// 桌面可选的本机栅格管线。
    NativePipeline,
}

impl From<serde_json::Value> for GraphicsBackend {
    fn from(value: serde_json::Value) -> Self {
        // 版本不识别或类型不对时只重置这一个选项。
        match value.as_str() {
            Some("vulkan") => Self::Vulkan,
            Some("dx12") => Self::Dx12,
            Some("native_pipeline") => Self::NativePipeline,
            Some("native_metal") => Self::NativeMetal,
            _ => Self::Auto,
        }
    }
}

impl GraphicsBackend {
    pub(crate) const CHOICES: &'static [Self] =
        if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            &[Self::Auto, Self::Vulkan, Self::Dx12, Self::NativePipeline]
        } else if cfg!(target_os = "windows") {
            &[Self::Auto, Self::Vulkan, Self::Dx12]
        } else if cfg!(target_os = "macos") {
            &[Self::Auto, Self::NativeMetal]
        } else {
            &[Self::Auto]
        };

    /// 本机能使用的启动偏好。其他平台的选择在本机按自动处理。
    pub fn for_platform(self) -> Self {
        Self::CHOICES[self.index()]
    }

    pub(crate) fn index(self) -> usize {
        Self::CHOICES.iter().position(|&v| v == self).unwrap_or(0)
    }

    pub(crate) fn label_key(self) -> &'static str {
        match self {
            Self::Auto => "settings.val.auto",
            Self::Vulkan => "settings.val.backend_vulkan",
            Self::Dx12 => "settings.val.backend_dx12",
            Self::NativePipeline => "settings.val.backend_native_pipeline",
            Self::NativeMetal => "settings.val.backend_native_metal",
        }
    }

    pub(super) fn fraction(self) -> f32 {
        self.index() as f32 / (Self::CHOICES.len() - 1).max(1) as f32
    }

    pub(super) fn at(fraction: f32) -> Self {
        let last = Self::CHOICES.len() - 1;
        Self::CHOICES[((fraction * last as f32).round() as usize).min(last)]
    }
}

impl Settings {
    pub(crate) fn native_pipeline_active(&self) -> bool {
        self.active_backend.as_deref().map(str::trim) == Some("Vulkan (native)")
    }

    /// 分组标题只显示已初始化的图形接口，不能由下一次启动的偏好推断。
    pub(crate) fn active_backend_label(&self) -> Option<String> {
        let backend = match self.active_backend.as_deref()?.trim() {
            "" => return None,
            "Vulkan (native)" => tr("settings.backend.native_pipeline"),
            "Metal (native)" => tr("settings.val.backend_native_metal"),
            "Metal (wgpu)" => tr("settings.backend.wgpu_metal"),
            name => name.to_owned(),
        };
        let key = if self.backend_override {
            "settings.backend.override"
        } else {
            "settings.backend.active"
        };
        Some(tr_args(key, &[("backend", &backend)]))
    }
}
