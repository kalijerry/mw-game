//! 窗口内绘制的可选异步入口。

use super::RenderHost;

impl dyn RenderHost + '_ {
    /// 检查在途帧。工作线程完成时会申请下一次重绘。
    pub(crate) fn poll_frame(&mut self) -> Result<bool, String> {
        match self.window_renderer() {
            Some(renderer) => renderer.poll_frame(),
            None => Ok(true),
        }
    }
}
