//! 窗口内绘制的可选异步入口。

use super::RenderHost;
use mw_scene::scene::Frame;
use std::path::Path;

impl dyn RenderHost + '_ {
    /// 检查在途帧。工作线程完成时会申请下一次重绘。
    pub(crate) fn poll_frame(&mut self) -> Result<bool, String> {
        match self.window_renderer() {
            Some(renderer) => renderer.poll_frame(),
            None => Ok(true),
        }
    }

    /// 游戏内呈现。后端可独立提交时交给窗口渲染器。
    pub(crate) fn draw_window(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        full: egui::FullOutput,
        screenshot: Option<&Path>,
    ) -> Result<(), String> {
        match self.window_renderer() {
            Some(renderer) => {
                crate::far_view::prepare(frame, renderer.render_size().0, false);
                renderer.draw_window(frame, ctx, full, screenshot)
            }
            None => self.draw(frame, ctx, full, screenshot),
        }
    }
}
