//! 中键选取：把准星对着的方块、机器或掉落物换到手上，规则见 `mw_play::Pick`。

use super::Play;
use mw_play::FrameOutput;
use std::time::Duration;

impl Play {
    /// 本帧按过中键就选取（按住 `Ctrl` 则请求创造模式带数据复制）；生存模式缺物品或权限不足时提示。
    pub(super) fn do_pick(&mut self, out: &FrameOutput) {
        if !std::mem::take(&mut self.pick) {
            return;
        }
        let with_data = std::mem::take(&mut self.pick_data);
        let eye = out.camera.eye.to_array();
        let dir = self.game.player().look.direction().to_array();
        let game = &mut self.game;
        let note = self
            .vui
            .ui
            .with_survival(|s| game.pick_look_with_data(s, out.target, eye, dir, with_data));
        if let Some(text) = note {
            self.push_notice_for(text, Duration::from_secs(2));
        }
    }
}
