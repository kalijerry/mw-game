//! 场景画到哪里、怎么放大：画质选择、后台编译和退回。
//!
//! 时域超分要另一套输出格式的管线。它们在工作线程里编译，编好之前继续用普通放大，
//! 所以切换设置不会停住画面。首选失败时按算法回退，最后用普通放大并留下原因。
use crate::blit::Blit;
use crate::motion::Motion;
use crate::pipeline::{Encoding, Output, PassLayouts, PassSet};
use crate::post::Post;
use crate::targets::{Targets, WIDE};
use crate::upscale::{shared::SMALLEST, Method, Upscaler};
use crate::view::History;
use crate::voxel::pack::ShaderPack;
use crate::voxel::pipeline_set::{Layouts, PipelineSet};
use std::sync::mpsc::Receiver;
use std::time::Instant;
use wgpu::*;

mod build;
mod external;
mod quality;
mod settle;
use build::TEMPORAL;
pub use external::{General, UpscalerFactory};
pub use quality::{Mode, Quality};
mod fits;

/// 时域超分运行时要的一整套东西。
pub struct Kit {
    pub passes: PassSet,
    pub motion: Motion,
    pub upscaler: Box<dyn Upscaler>,
    /// `upscaler` 实际是哪种算法。
    pub method: Method,
    /// `upscaler` 是不是宿主装上的。
    pub external: bool,
}

type Built = Result<(Kit, Option<PipelineSet>), String>;

/// 时域超分的准备情况。
enum Temporal {
    Off,
    Building {
        job: Receiver<Built>,
        started: Instant,
        method: Method,
    },
    Ready(Box<Kit>),
    Failed(String),
}

/// 编译一套管线需要的材料。
pub struct Recipe {
    pub passes: PassLayouts,
    pub voxels: Option<(Layouts, ShaderPack)>,
}

pub struct Stage {
    quality: Quality,
    scale: settle::Settle,
    /// 不走时域超分时的管线，始终可用。
    pub base: PassSet,
    pub blit: Blit,
    /// 场景写线性亮度时才有，代替 `blit` 把画面写到窗口。
    pub post: Option<Post>,
    /// 不走后处理时用的暗角，第一次要画时建。
    pub vignette: Option<crate::post::Shade>,
    pub targets: Targets,
    /// 画面之外有人要读场景颜色（轻量画法的水面），不放大、不走后处理时也先画进中间画面。
    pub keep_scene: bool,
    pub history: History,
    mode: Mode,
    /// 窗口的格式和采样数。
    window: Output,
    /// 是否将多重采样颜色附件标为 `TRANSIENT`（须设备支持且未开两遍剔除）。
    transient_color: bool,
    temporal: Temporal,
    /// 首选算法未能启用的原因。
    refused: Option<String>,
    external: external::External,
    last: Option<Instant>,
}

impl Stage {
    pub fn new(
        device: &Device,
        size: [u32; 2],
        output: Output,
        passes: &PassLayouts,
        transient_color: bool,
    ) -> Self {
        Self {
            quality: Quality::default(),
            scale: Default::default(),
            base: passes.build(device, output),
            blit: Blit::new(device, output.format),
            targets: Targets::new(device, size, 1., output, false, false, transient_color),
            keep_scene: false,
            post: None,
            vignette: None,
            history: History::default(),
            mode: Mode::default(),
            window: output,
            transient_color,
            temporal: Temporal::Off,
            refused: None,
            external: Default::default(),
            last: None,
        }
    }

    /// 切换多重采样颜色附件的 `TRANSIENT` 标记。正在用多重采样时先在受保护作用域里重建贴图。
    pub fn set_transient_color(&mut self, device: &Device, enabled: bool) -> Result<(), String> {
        if self.transient_color == enabled {
            return Ok(());
        }
        if self.targets.color.is_some() {
            let output = self.base_output(self.mode);
            let (display, scale, linear) = (self.targets.display, self.scale.used(), self.linear());
            let targets = crate::guarded(device, || {
                Targets::new(device, display, scale, output, false, linear, enabled)
            })?;
            self.targets = targets;
        }
        self.transient_color = enabled;
        Ok(())
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    pub fn set_quality(&mut self, quality: Quality) {
        let quality = quality.clamped();
        let switched = quality.method != self.quality.method;
        self.quality = quality;
        if !self.quality.temporal || switched {
            self.refused = None;
            // 连同历史贴图一起放掉；再打开时重新编译，期间画面照常。
            self.temporal = Temporal::Off;
        }
    }

    /// 不走时域超分时，场景颜色的格式和采样数。区块渲染器按它编译管线。
    pub fn base_output(&self, mode: Mode) -> Output {
        Output {
            format: if mode.linear {
                WIDE
            } else {
                self.window.format
            },
            samples: if mode.single { 1 } else { self.window.samples },
        }
    }

    /// 场景现在的写法。
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// 场景是否写线性亮度。
    /// 窗口贴图的格式。
    pub fn window_format(&self) -> wgpu::TextureFormat {
        self.window.format
    }

    pub fn linear(&self) -> bool {
        self.mode.linear
    }

    /// 着色器这一帧该怎么写颜色。
    pub fn encoding(&self) -> Encoding {
        if self.linear() {
            Encoding::Linear
        } else if self.output().format.is_srgb() {
            Encoding::Srgb
        } else {
            Encoding::Display
        }
    }

    /// 区块渲染器换新后，旧的一套管线配不上了。
    pub fn restart(&mut self) {
        self.temporal = Temporal::Off;
        self.history.reset();
    }

    pub(crate) fn reset_diagnostic_history(&mut self) {
        self.history.reset();
    }

    /// 超分没有生效的原因；没开或正常时为 `None`。
    pub fn problem(&self) -> Option<&str> {
        match &self.temporal {
            Temporal::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// 首选算法失败后改用其他算法的原因。
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    /// 本帧用的算法；没走时域超分时为 `None`。
    pub fn method(&self) -> Option<Method> {
        match &self.temporal {
            Temporal::Ready(kit) if self.targets.temporal.is_some() => Some(kit.method),
            _ => None,
        }
    }

    /// 窗口为 `display` 时的绘制尺寸，和这一帧走不走时域超分。
    fn plan(&self, display: [u32; 2]) -> ([u32; 2], bool) {
        let render = crate::targets::scaled(display, self.scale.used());
        // 窗口缩得极小时画面没什么可放大的，直接拉伸。
        let temporal =
            matches!(self.temporal, Temporal::Ready(_)) && render.iter().all(|v| *v >= SMALLEST);
        (render, temporal)
    }
}

#[cfg(test)]
mod tests;
