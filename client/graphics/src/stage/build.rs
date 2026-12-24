//! 时域超分的启用与退路：在工作线程里编译时域超分要的一整套管线。
use super::{Built, Kit, Mode, Recipe, Stage, Temporal, UpscalerFactory};
use crate::motion::Motion;
use crate::pipeline::{Output, PassLayouts};
use crate::post::Post;
use crate::targets::{Targets, WIDE};
use crate::upscale::{self, Guides, Method, Source, Upscaler};
use crate::voxel::pipeline_set::PipelineSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use wgpu::*;
mod spawn_ops;
use spawn_ops::spawn;

/// 时域超分时场景颜色的格式。
pub(super) const TEMPORAL: Output = Output {
    format: WIDE,
    samples: 1,
};

impl Stage {
    /// 换场景的写法。先在受保护作用域里建好后处理、管线与目标再切换，失败时保留原状态。
    pub fn set_mode(
        &mut self,
        device: &Device,
        queue: &Queue,
        mode: Mode,
        passes: &PassLayouts,
    ) -> Result<(), String> {
        if mode == self.mode {
            return Ok(());
        }
        let output = self.base_output(mode);
        let (display, scale) = (self.targets.display, self.scale.used());
        let (post, base, targets) = crate::guarded(device, || {
            let post = mode
                .linear
                .then(|| Post::new(device, queue, self.window.format));
            let base = passes.build(device, output);
            let targets = Targets::new(
                device,
                display,
                scale,
                output,
                false,
                mode.linear,
                self.transient_color,
            );
            (post, base, targets)
        })?;
        self.mode = mode;
        self.post = post;
        self.base = base;
        self.targets = targets;
        self.restart();
        Ok(())
    }

    /// 改场景的多重采样数。先在受保护作用域里重建管线与目标，失败时保留原状态。
    pub fn set_samples(
        &mut self,
        device: &Device,
        samples: u32,
        passes: &PassLayouts,
    ) -> Result<(), String> {
        let mode = self.mode;
        let output = Output {
            format: self.base_output(mode).format,
            samples: if mode.single { 1 } else { samples },
        };
        let (display, scale) = (self.targets.display, self.scale.used());
        let (base, targets) = crate::guarded(device, || {
            let base = passes.build(device, output);
            let targets = Targets::new(
                device,
                display,
                scale,
                output,
                false,
                mode.linear,
                self.transient_color,
            );
            (base, targets)
        })?;
        self.window.samples = samples;
        self.base = base;
        self.targets = targets;
        self.restart();
        Ok(())
    }

    /// 超分这一帧算好的运动与上一帧深度；没走时域超分、算法不提供或丢了历史时为 `None`。
    pub fn guides(&self) -> Option<Guides<'_>> {
        match &self.temporal {
            Temporal::Ready(kit) if self.targets.temporal.is_some() => kit.upscaler.guides(),
            _ => None,
        }
    }

    /// 当前算法不能再用：厂商算法退到通用，实验或通用算法退到自研，替代算法失败才用普通放大。
    pub fn fail(&mut self, why: String) {
        // 宿主装上的算法排在最前面：它在就先撤它。
        if self.drop_external(&why) {
            return;
        }
        // 编译到一半失败时还没有成品，按玩家选的算。
        let used = match &self.temporal {
            Temporal::Ready(kit) => kit.method,
            _ => self.quality.method,
        };
        if used == Method::XessSr && self.refused.is_none() {
            eprintln!("改用通用超分：{why}");
            self.refused = Some(why);
            self.restart();
            return;
        }
        if matches!(used, Method::General | Method::Ai) && self.refused.is_none() {
            eprintln!("改用自研超分：{why}");
            self.refused = Some(why);
            self.restart();
            return;
        }
        eprintln!("超分不可用，改用普通放大：{why}");
        self.temporal = Temporal::Failed(why);
    }

    /// 每帧开头推进后台编译。刚编好时返回区块渲染器要换上的管线。
    /// `wait` 供离屏渲染使用：等到编好再画，结果才可重复。
    pub fn advance(
        &mut self,
        device: &Device,
        queue: &Queue,
        source: &Source,
        recipe: impl FnOnce() -> Recipe,
        wait: bool,
    ) -> Option<PipelineSet> {
        if !self.quality.temporal {
            return None;
        }
        if matches!(self.temporal, Temporal::Off) {
            let method = match (&self.refused, self.quality.method) {
                (Some(_), Method::XessSr) => Method::General,
                (Some(_), Method::General | Method::Ai) => Method::Own,
                _ => self.quality.method,
            };
            let external = self.external.factory.clone();
            let missing = match external {
                Some(_) => None,
                None => upscale::missing(device, source, method),
            };
            if let Some(why) = missing {
                eprintln!("超分不可用，改用普通放大：{why}");
                self.temporal = Temporal::Failed(why.into());
                return None;
            }
            self.temporal = Temporal::Building(
                spawn(
                    device,
                    queue,
                    (source, method, self.linear()),
                    external,
                    recipe(),
                ),
                Instant::now(),
            );
        }
        let Temporal::Building(job, started) = &self.temporal else {
            return None;
        };
        let gone = || Err("编译线程意外退出".into());
        // 实验算法的管线准备不能一直阻塞离屏出图，也不能让窗口永久停在准备中。
        let experimental = self.quality.method == Method::Ai && self.refused.is_none();
        let timeout = Duration::from_secs(45).saturating_sub(started.elapsed());
        let expired = || Err("实验超分准备超时".into());
        let built = if experimental && wait {
            match job.recv_timeout(timeout) {
                Ok(built) => built,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => expired(),
                Err(_) => gone(),
            }
        } else if wait {
            job.recv().unwrap_or_else(|_| gone())
        } else {
            match job.try_recv() {
                Ok(built) => built,
                Err(TryRecvError::Empty) if experimental && timeout.is_zero() => expired(),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => gone(),
            }
        };
        match built {
            Ok((kit, voxels)) => {
                self.temporal = Temporal::Ready(Box::new(kit));
                // 新算法还没有自己的贴图：让 [`Stage::fit`] 重建一遍，尺寸没变也不例外。
                self.targets.temporal = None;
                voxels
            }
            Err(why) => {
                self.fail(why);
                None
            }
        }
    }
}
