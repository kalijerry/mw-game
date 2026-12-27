//! 任务书窗口的开与关。

use super::GameUi;
use mw_ui::{Rect, Screen, UiAction};

impl GameUi {
    /// 外壳在屏幕上另外占着的地方（点），常驻的追踪条避开它。
    pub(crate) fn avoid_hud(&mut self, taken: Option<egui::Rect>) {
        let k = 1.0 / self.scale;
        let rects =
            taken.map(|r| Rect::new(r.min.x * k, r.min.y * k, r.width() * k, r.height() * k));
        self.ui.set_hud_avoid(rects.into_iter().collect());
    }

    /// 任务书还没从服务端取到时什么也不发生。
    pub(crate) fn open_quests(&mut self) {
        if self.ui.open_quests() {
            self.actions.push(UiAction::Opened);
        }
    }

    pub(crate) fn quests_open(&self) -> bool {
        matches!(self.ui.screen, Screen::Quests)
    }

    pub(crate) fn close_quests(&mut self) {
        self.ui.close();
        self.actions.push(UiAction::Closed);
    }
}
