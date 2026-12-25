//! 工业终局通关系统通知（`factory_victory:<at_ms>:<medals_csv>`）解析与共用结算弹窗挂接。
//!
//! 权威服务端首次激活跃迁门时广播该通知；桌面端据此打开共用 `mw_ui::VictoryOverlay`
//! （`VictoryTrack::FactoryWarpGate`），并按存档目录幂等记录避免重复弹出。

use super::Overlay;
use std::path::Path;

/// 权威服务端工业通关系统通知前缀。
pub const FACTORY_VICTORY_PREFIX: &str = "factory_victory:";

const FACTORY_VICTORY_FILE: &str = "factory_victory.txt";

/// 解析后的工业终局通关通知载荷。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryVictoryNotice {
    /// 权威世界内首次激活时刻（游戏毫秒）。
    pub at_ms: u64,
    /// 通关时刻已点亮的勋章稳定 ID 列表。
    pub medals: Vec<String>,
}

/// 解析 `factory_victory:<at_ms>:<medals_csv>` 系统通知文本。
pub fn parse_factory_victory(text: &str) -> Option<FactoryVictoryNotice> {
    let rest = text.trim().strip_prefix(FACTORY_VICTORY_PREFIX)?;
    let (at_raw, medals_raw) = rest.split_once(':')?;
    let at_ms = at_raw.parse::<u64>().ok()?;
    let medals = medals_raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Some(FactoryVictoryNotice { at_ms, medals })
}

/// 读取存档目录中的「已弹过工业通关结算」标记（缺失或异常视为 `false`）。
pub(super) fn load_factory_victory_shown(files: Option<&Path>) -> bool {
    files
        .and_then(|dir| std::fs::read_to_string(dir.join(FACTORY_VICTORY_FILE)).ok())
        .is_some_and(|text| text.trim() == "1")
}

impl Overlay {
    pub(super) fn persist_factory_victory_shown(&self) {
        if let Some(dir) = self.files.as_deref() {
            let _ = std::fs::write(dir.join(FACTORY_VICTORY_FILE), "1");
        }
    }

    /// 打开工业终局通关结算浮层（`VictoryTrack::FactoryWarpGate`）。
    pub fn open_factory_victory(&mut self, size: (f32, f32), notice: &FactoryVictoryNotice) {
        self.mainline_victory.borrow_mut().open_factory_summary(
            size,
            notice.at_ms,
            notice.medals.len(),
        );
    }

    /// 识别并消费权威服务端发来的 `factory_victory:` 系统通知。
    ///
    /// 返回 `true` 表示该消息属于工业通关协议通知（调用方无需将其原样刷入聊天栏）。
    /// 同一存档只会弹出一次；已经点过「继续游玩」或读档已记录时保持幂等静默。
    pub fn handle_factory_victory_notice(&mut self, text: &str, size: (f32, f32)) -> bool {
        let Some(notice) = parse_factory_victory(text) else {
            return false;
        };
        if self.factory_victory_shown {
            return true;
        }
        self.factory_victory_shown = true;
        self.persist_factory_victory_shown();
        self.open_factory_victory(size, &notice);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key as EguiKey, Modifiers};
    use mw_ui::{VictoryAction, VictoryTrack};

    #[test]
    fn parses_factory_victory_notice_variants() {
        assert_eq!(
            parse_factory_victory("factory_victory:12345:base:medal_resolver,base:medal_warp_gate"),
            Some(FactoryVictoryNotice {
                at_ms: 12_345,
                medals: vec!["base:medal_resolver".into(), "base:medal_warp_gate".into(),],
            })
        );
        assert_eq!(
            parse_factory_victory("factory_victory:0:"),
            Some(FactoryVictoryNotice {
                at_ms: 0,
                medals: vec![],
            })
        );
        assert!(parse_factory_victory("factory_victory:bad:base:medal_warp_gate").is_none());
        assert!(parse_factory_victory("factory_victory:123").is_none());
        assert!(parse_factory_victory("普通系统消息").is_none());
    }

    #[test]
    fn factory_victory_opens_once_and_stays_closed_after_continue_and_reload() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut overlay = Overlay::hosted(dir.path().to_path_buf());
        let notice = "factory_victory:65000:base:medal_warp_gate";

        assert!(!overlay.handle_factory_victory_notice("ordinary line", (800.0, 600.0)));
        assert!(overlay.handle_factory_victory_notice(notice, (800.0, 600.0)));
        assert!(overlay.victory_open());
        assert_eq!(
            overlay.mainline_victory.borrow().active_track(),
            Some(VictoryTrack::FactoryWarpGate)
        );
        assert!(overlay.factory_victory_shown);
        assert!(
            !overlay.victory_shown,
            "factory victory must not pollute base mainline flag"
        );

        let esc = Event::Key {
            key: EguiKey::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        overlay.feed_victory_egui(&[esc], 1.0, (800.0, 600.0));
        assert_eq!(
            overlay.take_victory_action(),
            Some(VictoryAction::ContinuePlay)
        );
        assert!(!overlay.victory_open());
        assert!(
            !overlay.victory_shown,
            "closing it must not mark the base mainline"
        );

        // 再次收到同一通知不应重开弹窗。
        assert!(overlay.handle_factory_victory_notice(notice, (800.0, 600.0)));
        assert!(!overlay.victory_open());

        // 重开存档后仍然幂等。
        let mut reopened = Overlay::hosted(dir.path().to_path_buf());
        assert!(reopened.factory_victory_shown);
        assert!(reopened.handle_factory_victory_notice(notice, (800.0, 600.0)));
        assert!(!reopened.victory_open());
    }
}
