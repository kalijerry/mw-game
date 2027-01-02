//! 用哪套渲染器画世界：可选的几套、各自支持哪些设置项，以及要不要重启才能换过去。

use super::{Field, GraphicsBackend, Settings};

/// 一套完整的渲染器。图形接口只是内置光影里的一个选项，不在这里。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    /// 随游戏附带的光影，默认使用。
    Builtin,
    /// 可选的原生渲染器，只有 Windows x64 有。
    Pipeline,
    /// macOS 上的原生 Metal。
    Metal,
}

/// 创建窗口那一刻的设备选择，用来判断之后的改动要不要重启。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartupDevice {
    /// 当时选的渲染后端，已按平台筛过。
    pub backend: GraphicsBackend,
    /// 当时是否请求硬件灯光遮挡。
    pub lamp_ray_query: bool,
}

/// 一套渲染器此刻的状况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RendererState {
    /// 正在用。
    InUse,
    /// 选了，重启后换过去。
    NextStart,
    /// 这次启动想用它，没能启用。
    Failed,
    /// 选了，但启动参数指定了别的。
    Overridden,
    /// 没选，或者还不知道。
    Idle,
}

impl Renderer {
    /// 本机能选的渲染器。
    pub(crate) const CHOICES: &'static [Self] =
        if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            &[Self::Builtin, Self::Pipeline]
        } else if cfg!(target_os = "macos") {
            &[Self::Builtin, Self::Metal]
        } else {
            &[Self::Builtin]
        };

    pub(crate) const fn of(backend: GraphicsBackend) -> Self {
        match backend {
            GraphicsBackend::NativePipeline => Self::Pipeline,
            GraphicsBackend::NativeMetal => Self::Metal,
            GraphicsBackend::Auto | GraphicsBackend::Vulkan | GraphicsBackend::Dx12 => {
                Self::Builtin
            }
        }
    }

    /// 语言键的中间一段。
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Pipeline => "pipeline",
            Self::Metal => "metal",
        }
    }

    /// 显示名。
    pub(crate) fn name(self) -> String {
        crate::i18n::tr(&format!("settings.renderer.{}.name", self.key()))
    }

    /// 这项设置对它起不起作用。不起作用的不列出来，存着的取值不动。
    pub(crate) const fn supports(self, field: Field) -> bool {
        match field {
            // 细调效果、光影包和选图形接口只有内置光影有。
            Field::Glow
            | Field::GlobalLight
            | Field::DepthBlur
            | Field::ImprovedFog
            | Field::LampRayQuery
            | Field::GraphicsBackend
            | Field::UpscaleMethod
            | Field::Sharpness
            | Field::Occlusion
            | Field::BasicHorizon => matches!(self, Self::Builtin),
            Field::Shaders
            | Field::Particles
            | Field::RenderScale
            | Field::Upscale
            | Field::FrameGen => !matches!(self, Self::Pipeline),
            _ => true,
        }
    }
}

impl Settings {
    /// 玩家选的渲染器；本机没有的按内置算。
    pub(crate) fn chosen_renderer(&self) -> Renderer {
        Renderer::of(self.graphics_backend.for_platform())
    }

    /// 正在出图的渲染器；客户端还没填时为 `None`。
    pub(crate) fn running_renderer(&self) -> Option<Renderer> {
        Some(match self.active_backend.as_deref()?.trim() {
            "" => return None,
            "Vulkan (native)" => Renderer::Pipeline,
            "Metal (native)" => Renderer::Metal,
            _ => Renderer::Builtin,
        })
    }

    /// 设置项按哪套渲染器列：等着重启时按选中的，否则按实际在用的。
    pub(crate) fn shown_renderer(&self) -> Renderer {
        match self.running_renderer() {
            Some(running) if !self.renderer_pending() => running,
            _ => self.chosen_renderer(),
        }
    }

    /// 换了渲染器，还没重启。启动参数指定时重启也换不过去，不算。
    pub(crate) fn renderer_pending(&self) -> bool {
        !self.backend_override
            && self
                .startup
                .is_some_and(|at| Renderer::of(at.backend) != self.chosen_renderer())
    }

    /// 渲染器没换，但改了图形接口或硬件灯光遮挡，还没重启。
    pub(crate) fn device_pending(&self) -> bool {
        !self.renderer_pending()
            && self.startup.is_some_and(|at| {
                at.lamp_ray_query != self.lamp_ray_query
                    || (!self.backend_override
                        && at.backend != self.graphics_backend.for_platform())
            })
    }

    pub(crate) fn renderer_state(&self, r: Renderer) -> RendererState {
        let running = self.running_renderer();
        if running == Some(r) {
            RendererState::InUse
        } else if running.is_none() || self.chosen_renderer() != r {
            RendererState::Idle
        } else if self.backend_override {
            RendererState::Overridden
        } else if self.renderer_pending() {
            RendererState::NextStart
        } else {
            RendererState::Failed
        }
    }

    /// 选一套渲染器，返回有没有变。换回内置光影时图形接口回到自动。
    pub(crate) fn select_renderer(&mut self, r: Renderer) -> bool {
        if self.chosen_renderer() == r {
            return false;
        }
        self.graphics_backend = match r {
            Renderer::Builtin => GraphicsBackend::Auto,
            Renderer::Pipeline => GraphicsBackend::NativePipeline,
            Renderer::Metal => GraphicsBackend::NativeMetal,
        };
        true
    }
}
