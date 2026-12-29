//! 单独静音子页的点击、搜索输入、滚动与键盘焦点处理。

use super::layout::BUTTONS;
use super::{MuteOutcome, SoundMutePage, SoundMuteState};
use crate::draw::Rect;
use crate::keybinds::gamepad::NavDir;
use crate::settings::Settings;
use crate::ui_audio::UiSound;

/// 搜索框最大字符数。
const SEARCH_MAX: usize = 32;

impl SoundMutePage {
    /// 处理鼠标左键点击。
    pub(crate) fn click(
        &mut self,
        size: (f32, f32),
        at: (f32, f32),
        state: &mut SoundMuteState,
        s: &mut Settings,
    ) -> MuteOutcome {
        let g = Self::geometry(size);
        let hit = |r: Rect| r.contains(at.0, at.1);
        self.focus = None;
        self.note.clear();

        if hit(g.search) {
            let had_text = !self.search.is_empty();
            let clear_side = (g.search.h - 6.0).clamp(12.0, 18.0).min(g.search.w * 0.3);
            let clear_r = Rect::new(
                g.search.right() - clear_side - 5.0,
                g.search.y + (g.search.h - clear_side) * 0.5,
                clear_side,
                clear_side,
            );
            if had_text && hit(clear_r) {
                self.search.clear();
                self.scroll = 0;
            }
            self.search_focus = true;
            return MuteOutcome::None;
        }
        self.search_focus = false;

        let rows = self.rows(state, s);
        let start = self.scroll.min(rows.len().saturating_sub(g.visible));
        if hit(g.list) {
            if let Some(line) = (0..g.visible).find(|&l| hit(Self::row_rects(&g, l).0)) {
                if let Some(row) = rows.get(start + line) {
                    let (_, preview, _, _) = Self::row_rects(&g, line);
                    if hit(preview) {
                        state.notice = None;
                        return MuteOutcome::Preview {
                            id: row.id.clone(),
                            channel: row.channel,
                        };
                    }
                    let next = !row.muted;
                    s.audio.set_sound_muted(&row.id, next);
                    state.notice = None;
                    self.sounds.push(UiSound::Toggle(next));
                    return MuteOutcome::Changed;
                }
            }
        }

        if hit(g.buttons[0]) {
            return self.reset_all(state, s);
        }
        if hit(g.buttons[1]) {
            self.sounds.push(UiSound::Back);
            return MuteOutcome::Back;
        }
        MuteOutcome::None
    }

    fn reset_all(&mut self, state: &mut SoundMuteState, s: &mut Settings) -> MuteOutcome {
        if s.audio.muted_sounds.is_empty() {
            return MuteOutcome::None;
        }
        s.audio.clear_muted_sounds();
        state.notice = None;
        self.note = crate::i18n::tr("settings.mute.reset_done");
        self.sounds.push(UiSound::Click);
        MuteOutcome::Changed
    }

    /// 滚轮滚动列表。
    pub(crate) fn scroll_by(
        &mut self,
        size: (f32, f32),
        delta: i32,
        state: &SoundMuteState,
        s: &Settings,
    ) {
        let max = self
            .rows(state, s)
            .len()
            .saturating_sub(Self::geometry(size).visible);
        let at = self.scroll.min(max) as i32 + delta.signum() * 3;
        self.scroll = at.clamp(0, max as i32) as usize;
    }

    /// 搜索框输入字符。
    pub(crate) fn type_char(&mut self, c: char) {
        if self.search_focus && !c.is_control() && self.search.chars().count() < SEARCH_MAX {
            self.search.push(c);
            self.scroll = 0;
        }
    }

    /// 搜索框退格。
    pub(crate) fn backspace(&mut self) {
        if self.search_focus {
            self.search.pop();
            self.scroll = 0;
        }
    }

    /// 方向键移动焦点。
    pub(crate) fn nav(
        &mut self,
        size: (f32, f32),
        dir: NavDir,
        state: &SoundMuteState,
        s: &Settings,
    ) {
        let rows = self.rows(state, s).len();
        let total = rows + BUTTONS;
        if total == 0 {
            return;
        }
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

    /// 回车确认当前焦点项（行则切换静音，按钮则执行“全部恢复”或“返回”）。
    pub(crate) fn confirm(&mut self, state: &mut SoundMuteState, s: &mut Settings) -> MuteOutcome {
        let Some(i) = self.focus else {
            return MuteOutcome::None;
        };
        let rows = self.rows(state, s);
        if let Some(row) = rows.get(i) {
            let next = !row.muted;
            s.audio.set_sound_muted(&row.id, next);
            state.notice = None;
            self.sounds.push(UiSound::Toggle(next));
            return MuteOutcome::Changed;
        }
        match i.saturating_sub(rows.len()) {
            0 => self.reset_all(state, s),
            _ => {
                self.sounds.push(UiSound::Back);
                MuteOutcome::Back
            }
        }
    }
}
