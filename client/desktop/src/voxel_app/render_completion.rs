//! 收取在途窗口帧的统计，并在空闲时应用设置。

use super::Play;
use mw_ui::UiAction;
use winit::event_loop::ActiveEventLoop;

#[derive(Default)]
pub(super) struct RenderCompletion {
    pub(super) resize_pending: bool,
    pub(super) pending: Option<[usize; 2]>,
    pub(super) settings: Option<UiAction>,
}

impl Play {
    /// 图形队列空闲后收取上一帧统计，并应用在途期间累积的设置。
    pub(super) fn poll_render(&mut self, events: &ActiveEventLoop) -> Result<bool, String> {
        if !self.gpu.poll_frame()? {
            return Ok(false);
        }
        if let Some(stats) = self.render_completion.pending.take() {
            crate::trace::window::timed("window.render.probe", || self.report_render(stats));
            if let Some(action) = self.render_completion.settings.take() {
                crate::probe::timed("ui.action", || self.ui_action(events, action));
            }
            self.watch_quality();
        }
        Ok(true)
    }

    /// 同步帧立即记账，异步帧把场景数据留给完成回报。
    pub(super) fn record_render(&mut self, stats: [usize; 2]) -> Result<(), String> {
        if self.gpu.poll_frame()? {
            self.report_render(stats);
        } else {
            self.render_completion.pending = Some(stats);
        }
        Ok(())
    }

    fn report_render(&self, [loaded, live_meshes]: [usize; 2]) {
        crate::probe::gauges(loaded, live_meshes, self.gpu.as_ref(), self.net.as_ref());
        crate::probe::draw_times(self.gpu.draw_times());
        crate::probe::frame();
    }
}
