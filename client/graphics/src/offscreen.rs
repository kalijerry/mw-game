//! 离屏测速用的控制：保留一张画布反复画，每帧等显卡做完再取时间戳。
use crate::{capture, Renderer};
use wgpu::{PollType, Texture};

impl Renderer {
    /// 离屏渲染器不带截图路径时的画布，第一次用到时建立。
    pub(crate) fn scratch(&mut self) -> Texture {
        let s = &self.screen;
        self.scratch
            .get_or_insert_with(|| capture::texture(&s.device, s.size, s.format))
            .clone()
    }

    /// 等已提交的工作全部做完并取回时间戳，之后 `gpu_ms` 对应刚画完的那一帧。
    pub fn wait_gpu(&mut self) -> Result<(), String> {
        self.screen
            .device
            .poll(PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        if let Some(t) = &mut self.screen.timer {
            t.collect(&self.screen.device, false);
        }
        Ok(())
    }
}
