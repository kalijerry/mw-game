//! 准星信息面板：每帧算出要显示的行，F7 开关。

use super::Play;
use mw_play::FrameOutput;
use std::time::{Duration, Instant};

impl Play {
    /// 本帧准星信息的行。面板关着返回空；掉落物比目标方块近时显示掉落物。
    /// 按住 Shift（`expand`）展开详细行。顺便把“物品高级提示”开关同步给界面。
    pub(super) fn look_lines(&mut self, out: &FrameOutput, expand: bool) -> Vec<String> {
        let settings = &self.vui.ui.ui.settings;
        mw_ui::tips::set_advanced(settings.advanced_tips);
        if !settings.look_panel {
            return Vec::new();
        }
        let eye = out.camera.eye.to_array();
        let dir = self.game.player().look.direction().to_array();
        let reach = out.target.map_or(6.0, |h| h.distance);
        self.game
            .look_drop(eye, dir, reach, expand)
            .or_else(|| self.game.look_info(out.target, expand))
            .map(|l| l.lines)
            .unwrap_or_default()
    }

    /// F7：开关准星信息面板，并记进设置。
    pub(super) fn toggle_look_panel(&mut self) {
        let s = &mut self.vui.ui.ui.settings;
        s.look_panel = !s.look_panel;
        let text = if s.look_panel {
            "准星信息面板：开"
        } else {
            "准星信息面板：关"
        };
        self.notice = (text.to_string(), Instant::now() + Duration::from_secs(2));
    }
}
