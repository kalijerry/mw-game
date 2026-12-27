//! 任务书窗口的开与关。

use super::GameUi;
use mw_play::quests::{default_layers, Book, Snapshot};
use mw_ui::{Rect, Screen, UiAction};

/// 服务端还没发来任务书时先给默认任务线看，进度是空的。
fn preview() -> Result<Snapshot, String> {
    let layers = default_layers(|_| true)?;
    Ok(Snapshot {
        revision: 0,
        player: 0,
        book: Some(Book::build(&layers).0.to_layer()),
        progress: Default::default(),
        can_edit: false,
    })
}

impl GameUi {
    /// 外壳在屏幕上另外占着的地方（点），常驻的追踪条避开它。
    pub(crate) fn avoid_hud(&mut self, taken: Option<egui::Rect>) {
        let k = 1.0 / self.scale;
        let rects =
            taken.map(|r| Rect::new(r.min.x * k, r.min.y * k, r.width() * k, r.height() * k));
        self.ui.set_hud_avoid(rects.into_iter().collect());
    }

    pub(crate) fn open_quests(&mut self) {
        if self.ui.quests().is_none() {
            match preview() {
                Ok(snapshot) => {
                    self.ui.set_quests(&snapshot);
                }
                Err(e) => eprintln!("任务书：{e}"),
            }
        }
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
