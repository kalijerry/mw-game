//! 从 `stage` 拆出：`fits`、`outgrown`、`fit` 等。

use super::*;

impl Stage {
    /// 现有的贴图合不合用。
    pub(super) fn fits(&self, display: [u32; 2]) -> bool {
        let (render, temporal) = self.plan(display);
        let t = &self.targets;
        let scene = temporal || self.linear() || self.keep_scene || render != display;
        t.display == display
            && t.render == render
            && t.temporal.is_some() == temporal
            && t.scene.is_some() == scene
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
        let before = self.scale.used();
        let scale = self.scale.step(self.quality.scale, Instant::now(), at_once);
        // 外置算法可能只拒绝某个输入尺寸。等拖动结束再重试，避免沿用旧比例再次失败。
        if (scale != before || self.targets.display != display)
            && matches!(self.quality.method, Method::XessSr | Method::Nss)
            && self.refused.is_some()
        {
            self.refused = None;
            self.restart();
        }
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
            // 只决定建不建中间画面。
            let linear = self.linear() || self.keep_scene;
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
