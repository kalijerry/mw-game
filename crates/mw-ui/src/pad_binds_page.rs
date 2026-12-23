//! 设置里的“手柄按键”页：分组动作列表 + 右侧标准化矢量手柄示意图 + 完整焦点闭环。
#![forbid(unsafe_code)]

mod diagram;
mod draw;
mod layout;

use crate::action::UiAction;
use crate::keybinds::gamepad::{NavDir, PadButton};
use crate::keybinds::{Action, ACTIONS};
use crate::settings::Settings;
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;
use layout::{PadGeo, ROW_GAP, ROW_H};

/// 手柄改键页分组名称。
pub const PAD_GROUPS: [&str; 2] = ["ui.pad.group.common", "ui.pad.group.ui"];

/// 支持在手柄改键页中重新绑定的动作列表：`(动作, 分组下标)`。
pub const PAD_ACTIONS: [(Action, usize); 17] = [
    (Action::Jump, 0),
    (Action::Sneak, 0),
    (Action::Sprint, 0),
    (Action::Attack, 0),
    (Action::Use, 0),
    (Action::PickBlock, 0),
    (Action::SwapHands, 0),
    (Action::Drop, 0),
    (Action::ToggleMode, 0),
    (Action::Inventory, 1),
    (Action::Recipes, 1),
    (Action::Chat, 1),
    (Action::Command, 1),
    (Action::Map, 1),
    (Action::HideHud, 1),
    (Action::DebugInfo, 1),
    (Action::Screenshot, 1),
];

pub(super) fn action_name(action: Action) -> String {
    ACTIONS
        .iter()
        .find(|entry| entry.0 == action)
        .map_or_else(String::new, |entry| crate::i18n::tr(entry.1))
}

/// 手柄按键设置页状态。
#[derive(Debug, Default)]
pub struct PadBindsPage {
    /// 当前显示的分组下标（对应 [`PAD_GROUPS`]）。
    pub group: usize,
    /// 正在等待手柄按键的动作下标（对应 [`PAD_ACTIONS`]）。
    pub listening: Option<usize>,
    /// 最近一次改键结果的中文提示。
    pub note: String,
    /// 当前焦点行下标（`0..members.len()` 为动作，`n` 为分组切换，`n+1` 为恢复默认，`n+2` 为返回）。
    pub focus: Option<usize>,
    /// 动作列表垂直滚动像素偏移。
    pub(super) scroll_px: f32,
    sounds: Vec<UiSound>,
}

impl PadBindsPage {
    /// 取出并清空待播放的手柄按键页音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn members(&self) -> Vec<usize> {
        (0..PAD_ACTIONS.len())
            .filter(|&i| PAD_ACTIONS[i].1 == self.group)
            .collect()
    }

    /// 取消当前等待绑定的状态。
    pub fn cancel(&mut self) {
        self.listening = None;
    }

    /// 滚动动作列表。
    pub fn scroll_by(&mut self, size: (f32, f32), delta: i32) {
        let g = PadGeo::compute(size);
        let content_h = self.members().len() as f32 * (ROW_H + ROW_GAP);
        let max_scroll = (content_h - g.list.h).max(0.0);
        self.scroll_px = (self.scroll_px + delta as f32 * (ROW_H + ROW_GAP)).clamp(0.0, max_scroll);
    }

    /// 处理一次左键点击；返回 `Some(true)` 表示点了“返回”，点在交互区外返回 `None`。
    pub fn click(&mut self, size: (f32, f32), at: (f32, f32), s: &mut Settings) -> Option<bool> {
        let g = PadGeo::compute(size);
        self.focus = None;
        if g.back_btn.contains(at.0, at.1) {
            self.listening = None;
            self.sounds.push(UiSound::Back);
            return Some(true);
        }
        if g.reset_btn.contains(at.0, at.1) {
            s.pad_binds.reset();
            self.listening = None;
            self.note = crate::i18n::tr("ui.pad.reset_done");
            self.sounds.push(UiSound::Click);
            return Some(false);
        }
        if g.segmented.contains(at.0, at.1) {
            let rects = segment_rects(g.segmented, PAD_GROUPS.len());
            let idx = rects
                .iter()
                .position(|r| at.0 >= r.x && at.0 < r.right())
                .unwrap_or((self.group + 1) % PAD_GROUPS.len());
            if idx != self.group {
                self.group = idx;
                self.scroll_px = 0.0;
                self.listening = None;
                self.sounds.push(UiSound::Tab);
            }
            return Some(false);
        }
        if g.list.contains(at.0, at.1) {
            let members = self.members();
            let content_h = members.len() as f32 * (ROW_H + ROW_GAP);
            let scroll = self.scroll_px.clamp(0.0, (content_h - g.list.h).max(0.0));
            if let Some(row) =
                (0..members.len()).find(|&r| g.row_rect(r, scroll).contains(at.0, at.1))
            {
                self.note.clear();
                self.listening = Some(members[row]);
                self.sounds.push(UiSound::Click);
                return Some(false);
            }
        }
        None
    }

    fn activate(&mut self, hit: usize, s: &mut Settings) -> Option<bool> {
        self.note.clear();
        let members = self.members();
        let n = members.len();
        match hit {
            i if i < n => {
                self.listening = Some(members[i]);
                self.sounds.push(UiSound::Click);
            }
            i if i == n => self.next_group(),
            i if i == n + 1 => {
                s.pad_binds.reset();
                self.listening = None;
                self.note = crate::i18n::tr("ui.pad.reset_done");
                self.sounds.push(UiSound::Click);
            }
            i if i == n + 2 => {
                self.listening = None;
                self.sounds.push(UiSound::Back);
                return Some(true);
            }
            _ => return None,
        }
        Some(false)
    }

    /// 切换到上一分组。
    pub fn prev_group(&mut self) {
        self.group = (self.group + PAD_GROUPS.len() - 1) % PAD_GROUPS.len();
        self.listening = None;
        self.scroll_px = 0.0;
        self.focus = Some(0);
        self.sounds.push(UiSound::Tab);
    }

    /// 切换到下一分组。
    pub fn next_group(&mut self) {
        self.group = (self.group + 1) % PAD_GROUPS.len();
        self.listening = None;
        self.scroll_px = 0.0;
        self.focus = Some(0);
        self.sounds.push(UiSound::Tab);
    }

    /// 用方向键或手柄移动行焦点。
    pub fn nav(&mut self, dir: NavDir) {
        let total = self.members().len() + 3;
        if total == 0 {
            self.focus = None;
            return;
        }
        let cur = self.focus.map_or(0, |i| i.min(total - 1));
        self.focus = Some(match dir {
            NavDir::Up | NavDir::Left if self.focus.is_some() => (cur + total - 1) % total,
            NavDir::Down | NavDir::Right if self.focus.is_some() => (cur + 1) % total,
            _ => cur,
        });
    }

    /// 确认当前焦点行；返回 `(是否返回上一页, 产生的动作)`。
    pub fn confirm(&mut self, s: &mut Settings) -> (bool, Vec<UiAction>) {
        let Some(i) = self.focus else {
            return (false, vec![]);
        };
        let n = self.members().len();
        match self.activate(i, s) {
            Some(true) => (true, vec![]),
            Some(false) if i == n + 1 => {
                (false, vec![UiAction::SettingsChanged(Box::new(s.clone()))])
            }
            _ => (false, vec![]),
        }
    }

    /// 等待新按键时绑定手柄按键；冲突动作自动互换。
    pub fn bind(&mut self, button: PadButton, s: &mut Settings) -> Vec<UiAction> {
        let Some(i) = self.listening.take() else {
            return vec![];
        };
        let action = PAD_ACTIONS[i].0;
        let name = action_name(action);
        self.note = match s.pad_binds.rebind(action, button) {
            Some(other) => crate::i18n::tr_args(
                "ui.pad.swapped",
                &[("button", &button.label()), ("action", &action_name(other))],
            ),
            None => crate::i18n::tr_args(
                "ui.pad.rebound",
                &[("action", &name), ("button", &button.label())],
            ),
        };
        vec![UiAction::SettingsChanged(Box::new(s.clone()))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{DrawCmd, DrawList};

    #[test]
    fn wide_viewport_draws_gamepad_diagram_and_compact_collapses_it() {
        let page = PadBindsPage {
            focus: Some(0),
            ..Default::default()
        };
        let s = Settings::default();
        let mut wide = DrawList::default();
        page.draw((1280.0, 800.0), (0.0, 0.0), &s, &mut wide);
        assert!(wide.cmds.iter().any(|c| matches!(
            c,
            DrawCmd::Text { text, .. } if text == &crate::i18n::tr("ui.pad.diagram_title")
        )));

        let mut narrow = DrawList::default();
        page.draw((640.0, 360.0), (0.0, 0.0), &s, &mut narrow);
        assert!(!narrow.cmds.iter().any(|c| matches!(
            c,
            DrawCmd::Text { text, .. } if text == &crate::i18n::tr("ui.pad.diagram_title")
        )));
    }
}
