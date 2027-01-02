//! 下次启动使用的渲染后端偏好与本次启动实际使用的图形接口。
//! 存盘只有这一个值；界面按 [`Renderer`] 分成“用哪套渲染器”和“用哪个图形接口”两步选。

use super::{Renderer, Settings};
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
    /// 内置光影能选的图形接口。
    pub(crate) const APIS: &'static [Self] = if cfg!(target_os = "windows") {
        &[Self::Auto, Self::Vulkan, Self::Dx12]
    } else {
        &[Self::Auto]
    };

    /// 本机能使用的启动偏好。其他平台的选择在本机按自动处理。
    pub fn for_platform(self) -> Self {
        let renderer = Renderer::of(self);
        let usable = match renderer {
            Renderer::Builtin => Self::APIS.contains(&self),
            _ => Renderer::CHOICES.contains(&renderer),
        };
        if usable {
            self
        } else {
            Self::Auto
        }
    }

    pub(crate) fn index(self) -> usize {
        Self::APIS.iter().position(|&v| v == self).unwrap_or(0)
    }

    pub(crate) fn label(self) -> String {
        tr(match self {
            Self::Auto => "settings.val.auto",
            Self::Vulkan => "settings.val.backend_vulkan",
            Self::Dx12 => "settings.val.backend_dx12",
            Self::NativePipeline | Self::NativeMetal => return Renderer::of(self).name(),
        })
    }

    pub(super) fn fraction(self) -> f32 {
        self.index() as f32 / (Self::APIS.len() - 1).max(1) as f32
    }

    pub(super) fn at(fraction: f32) -> Self {
        let last = Self::APIS.len() - 1;
        Self::APIS[((fraction * last as f32).round() as usize).min(last)]
    }
}

impl Settings {
    /// 只显示已初始化的图形接口，不能由下一次启动的偏好推断。
    pub(crate) fn active_backend_label(&self) -> Option<String> {
        let backend = match self.active_backend.as_deref()?.trim() {
            "" => return None,
            "Vulkan (native)" => Renderer::Pipeline.name(),
            "Metal (native)" => Renderer::Metal.name(),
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
