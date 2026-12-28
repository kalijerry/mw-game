//! 按键页的点击、滚动、搜索输入、焦点移动与改键。

use super::board::{cap_rect, caps};
use super::layout::BUTTONS;
use super::{KeymapRequest, KeysPage, Row, Tab, TABS};
use crate::action::UiAction;
use crate::input::Button;
use crate::keybinds::gamepad::NavDir;
use crate::keybinds::key_label;
use crate::settings::Settings;

/// 搜索框最多收多少个字。
const SEARCH_MAX: usize = 24;

impl KeysPage {
    /// 点击。返回 `true` 表示点了“返回”。
    pub fn click(&mut self, size: (f32, f32), at: (f32, f32), s: &mut Settings) -> bool {
        let g = Self::geometry(size);
        let hit = |r: crate::draw::Rect| r.contains(at.0, at.1);
        self.focus = None;
        self.note.clear();
        self.listening = None;
        self.search_focus = hit(g.search);
        // 搜索找的是整个列表：之前在键盘图上点中的键不能继续挡着。
        if self.search_focus && self.key_filter.take().is_some() {
            self.scroll = 0;
        }
        if hit(g.conflicts) {
            self.only_conflicts = !self.only_conflicts;
            self.scroll = 0;
        }
        for (i, tab) in TABS.into_iter().enumerate() {
            if hit(Self::tab_rect(&g, i)) {
                self.set_tab(tab);
            }
        }
        if let Some((area, unit)) = g.board {
            if let Some(c) = caps().find(|c| hit(cap_rect(area, unit, *c))) {
                self.key_filter = (self.key_filter != Some(c.3)).then_some(c.3);
                self.search.clear();
                self.scroll = 0;
            }
        }
        let rows = self.rows(s);
        let start = self.scroll.min(rows.len().saturating_sub(g.visible));
        let line = (0..g.visible).find(|&l| hit(Self::row_rects(&g, l)[0]));
        match line.and_then(|l| Some((l, *rows.get(start + l)?))) {
            Some((l, Row::Action(a))) => {
                let id = a.id.clone();
                let [_, _, reset, unbind] = Self::row_rects(&g, l);
                if hit(reset) {
                    s.keys.keymap_mut().reset(&id);
                } else if hit(unbind) {
                    self.unbind(&id, s);
                } else {
                    self.listening = Some(id);
                }
            }
            Some((_, Row::Fixed(_))) => self.note = crate::i18n::tr("key.page.fixed.note"),
            None => {}
        }
        match (0..BUTTONS).find(|&i| hit(g.buttons[i])) {
            Some(i) => self.press_button(i, s),
            None => false,
        }
    }

    fn press_button(&mut self, i: usize, s: &mut Settings) -> bool {
        match i {
            0 => self.reset_scene(s),
            1 => {
                s.keys.reset();
                self.note = crate::i18n::tr("key.page.reset_done");
            }
            2 => self.request = Some(KeymapRequest::Export),
            3 => self.request = Some(KeymapRequest::Import),
            _ => return true,
        }
        false
    }

    /// 只把本页场景自己的动作改回默认；继承来的和别的场景不动。
    fn reset_scene(&mut self, s: &mut Settings) {
        if self.tab == Tab::All {
            return;
        }
        let own: Vec<String> = self
            .shown(s)
            .filter(|a| self.tab.holds(&a.scene))
            .map(|a| a.id.clone())
            .collect();
        for id in own {
            s.keys.keymap_mut().reset(&id);
        }
        let scene = crate::i18n::tr(self.tab.label_key());
        self.note = crate::i18n::tr_args("key.page.reset_scene_done", &[("scene", &scene)]);
    }

    fn unbind(&mut self, id: &str, s: &mut Settings) {
        let map = s.keys.keymap_mut();
        map.unbind(id);
        if let Some(a) = map.action(id) {
            let name = crate::i18n::tr(&a.name);
            self.note = crate::i18n::tr_args("key.page.unbound", &[("name", &name)]);
        }
    }

    /// 滚轮。
    pub fn scroll_by(&mut self, size: (f32, f32), delta: i32, s: &Settings) {
        let max = self
            .rows(s)
            .len()
            .saturating_sub(Self::geometry(size).visible);
        let at = self.scroll.min(max) as i32 + delta.signum() * 3;
        self.scroll = at.clamp(0, max as i32) as usize;
    }

    /// 搜索框收到一个字。
    pub fn type_char(&mut self, c: char) {
        if self.search_focus && !c.is_control() && self.search.chars().count() < SEARCH_MAX {
            self.search.push(c);
            self.scroll = 0;
        }
    }

    /// 搜索框退格。
    pub fn backspace(&mut self) {
        if self.search_focus {
            self.search.pop();
            self.scroll = 0;
        }
    }

    /// 切换到前一个（`step` 为负）或后一个场景页签。
    pub fn step_tab(&mut self, step: i32) {
        let cur = TABS.iter().position(|t| *t == self.tab).unwrap_or(0) as i32;
        let next = (cur + step).rem_euclid(TABS.len() as i32) as usize;
        self.set_tab(TABS[next]);
        self.focus = Some(0);
    }

    /// 用方向键或手柄移动焦点。
    pub fn nav(&mut self, size: (f32, f32), dir: NavDir, s: &Settings) {
        let rows = self.rows(s).len();
        let total = rows + BUTTONS;
        let next = match (self.focus, dir) {
            (None, _) => 0,
            (Some(i), NavDir::Up) => (i + total - 1) % total,
            (Some(i), NavDir::Down) => (i + 1) % total,
            (Some(i), _) => i.min(total - 1),
        };
        self.focus = Some(next);
        let visible = Self::geometry(size).visible;
        if next < rows {
            self.scroll = self.scroll.clamp(next.saturating_sub(visible - 1), next);
        }
    }

    /// 确认焦点所在的行或按钮。返回 `true` 表示点了“返回”。
    pub fn confirm(&mut self, s: &mut Settings) -> bool {
        let Some(i) = self.focus else {
            return false;
        };
        let rows = self.rows(s);
        match rows.get(i) {
            Some(Row::Action(a)) => {
                self.listening = Some(a.id.clone());
                false
            }
            Some(Row::Fixed(_)) => {
                self.note = crate::i18n::tr("key.page.fixed.note");
                false
            }
            None => self.press_button(i - rows.len(), s),
        }
    }

    /// 等新键时点了鼠标键：把这个鼠标键绑上去。
    pub fn mouse(&mut self, button: Button, s: &mut Settings) -> Vec<UiAction> {
        let name = match button {
            Button::Left => "MouseLeft",
            Button::Right => "MouseRight",
            Button::Middle => "MouseMiddle",
        };
        self.bind(name, s)
    }

    /// 等新键时收到一个键或组合键。Esc 取消，其余（含 Delete、退格）都绑上去。
    pub fn bind(&mut self, chord: &str, s: &mut Settings) -> Vec<UiAction> {
        let Some(id) = self.listening.take() else {
            return vec![];
        };
        if chord == "Escape" {
            return vec![];
        }
        let map = s.keys.keymap_mut();
        let name = map
            .action(&id)
            .map_or_else(String::new, |a| crate::i18n::tr(&a.name));
        map.bind(&id, chord);
        let key = key_label(chord);
        self.note = match map.conflicts(&id).first() {
            Some(o) => {
                let other = crate::i18n::tr(&o.name);
                let args = [("key", key.as_str()), ("other", other.as_str())];
                crate::i18n::tr_args("key.page.bound_clash", &args)
            }
            None => {
                let args = [("name", name.as_str()), ("key", key.as_str())];
                crate::i18n::tr_args("key.page.bound", &args)
            }
        };
        vec![UiAction::SettingsChanged(Box::new(s.clone()))]
    }
}
