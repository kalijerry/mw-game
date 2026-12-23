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
    Building(Receiver<Built>, Instant),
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
    pub targets: Targets,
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
            post: None,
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

    /// 现有的贴图合不合用。
    fn fits(&self, display: [u32; 2]) -> bool {
        let (render, temporal) = self.plan(display);
        let t = &self.targets;
        t.display == display && t.render == render && t.temporal.is_some() == temporal
    }

    /// 每帧在 [`Self::fit`] 之前调用。贴图要换时先放掉旧的并返回真，这时调用方也要放掉
    /// 自己按绘制尺寸建的贴图，等显卡用完，再让 [`Self::fit`] 建新的：新旧两套同时在，
    /// 显存不够的显卡会把新贴图放进内存，之后每帧都慢几十倍。
    pub fn outgrown(
        &mut self,
        device: &Device,
        queue: &Queue,
        display: [u32; 2],
        at_once: bool,
    ) -> bool {
        self.scale.step(self.quality.scale, Instant::now(), at_once);
        if self.fits(display) {
            return false;
        }
        let output = self.base_output(self.mode);
        self.targets = Targets::new(device, [1; 2], 1., output, false, self.linear(), false);
        if let Temporal::Ready(kit) = &mut self.temporal {
            kit.upscaler.release(queue);
        }
        true
    }

    /// 让贴图符合窗口尺寸和当前画质。返回这一帧是否走时域超分。
    pub fn fit(&mut self, device: &Device, queue: &Queue, display: [u32; 2]) -> bool {
        let (render, temporal) = self.plan(display);
        if !self.fits(display) {
            let linear = self.linear();
            let output = if temporal {
                TEMPORAL
            } else {
                self.base_output(self.mode)
            };
            self.targets = Targets::new(
                device,
                display,
                self.scale.used(),
                output,
                temporal,
                linear,
                self.transient_color,
            );
            if let (Temporal::Ready(kit), true) = (&mut self.temporal, temporal) {
                kit.upscaler.resize(queue, render, display);
            }
            self.history.reset();
        }
        temporal
    }

    /// 时域超分用的部件与配套贴图。
    pub fn kit(&mut self) -> Option<(&mut Kit, &Targets)> {
        match &mut self.temporal {
            Temporal::Ready(kit) => Some((kit, &self.targets)),
            _ => None,
        }
    }

    /// 本帧场景颜色的格式和采样数。
    pub fn output(&self) -> Output {
        match self.targets.temporal {
            Some(_) => TEMPORAL,
            None => self.base_output(self.mode),
        }
    }

    /// 本帧场景用的管线。
    pub fn passes(&self) -> &PassSet {
        match &self.temporal {
            Temporal::Ready(kit) if self.targets.temporal.is_some() => &kit.passes,
            _ => &self.base,
        }
    }

    /// 距上一次调用的毫秒数。第一次和离屏渲染都按 60 帧算，截图才可重复。
    pub fn frame_ms(&mut self, offscreen: bool) -> f32 {
        let now = Instant::now();
        let was = self.last.replace(now).filter(|_| !offscreen);
        was.map_or(1000. / 60., |t| (now - t).as_secs_f32() * 1000.)
    }
}

#[cfg(test)]
mod tests;
