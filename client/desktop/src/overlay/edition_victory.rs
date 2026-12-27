//! 版本终局任务的通关通知（`edition_victory:<at_ms>`）与共用结算弹窗的挂接。
//!
//! 服务端按队伍每人只发一次；聊天历史在重进时会重放，所以本机按完成时刻再挡一次。

use super::Overlay;

const PREFIX: &str = "edition_victory:";
const FILE: &str = "edition_victory.txt";

impl Overlay {
    /// 消费版本通关通知，返回 `true` 表示不用再刷进聊天栏。
    pub fn handle_edition_victory_notice(&mut self, text: &str, size: (f32, f32)) -> bool {
        let Some(at) = text.strip_prefix(PREFIX) else {
            return false;
        };
        let Ok(at_ms) = at.parse::<u64>() else {
            return false;
        };
        let mark = self.files.as_deref().map(|dir| dir.join(FILE));
        let seen = mark
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .is_some_and(|old| old.trim() == at);
        if !seen {
            if let Some(file) = mark {
                let _ = std::fs::write(file, at);
            }
            self.mainline_victory
                .borrow_mut()
                .open_edition_summary(size, at_ms);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::VictoryTrack;

    #[test]
    fn opens_the_shared_victory_panel_once_per_completion() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut overlay = Overlay::hosted(dir.path().to_path_buf());
        assert!(!overlay.handle_edition_victory_notice("普通消息", (800.0, 600.0)));
        assert!(overlay.handle_edition_victory_notice("edition_victory:65000", (800.0, 600.0)));
        assert_eq!(
            overlay.mainline_victory.borrow().active_track(),
            Some(VictoryTrack::Pack("light"))
        );
        let mut again = Overlay::hosted(dir.path().to_path_buf());
        assert!(again.handle_edition_victory_notice("edition_victory:65000", (800.0, 600.0)));
        assert!(!again.victory_open());
    }
}
