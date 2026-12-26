//! 键盘的即时状态：按着的修饰键、按下时翻译成了什么、改键时正在等的组合。

use winit::keyboard::KeyCode;

const MODIFIERS: [KeyCode; 6] = [
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
];

/// 修饰键与按住的键。
#[derive(Default)]
pub struct InputState {
    down: [bool; 6],
    /// 改键时按下、还没确定是单独绑它还是拿它组合的修饰键。
    pending: Option<KeyCode>,
    /// 按下时翻成的键，松开时照此撤销：中途放开修饰键或开关窗口不会卡键。
    held: Vec<(KeyCode, KeyCode)>,
}

impl InputState {
    /// 记录一次按下或松开。
    pub fn track(&mut self, key: KeyCode, down: bool) {
        if let Some(i) = MODIFIERS.iter().position(|m| *m == key) {
            self.down[i] = down;
        }
    }

    /// 左右任一 Ctrl 是否按着。
    pub fn ctrl(&self) -> bool {
        self.down[0] || self.down[1]
    }

    /// 左右任一 Shift 是否按着。
    pub fn shift(&self) -> bool {
        self.down[4] || self.down[5]
    }

    /// 这个键连同按着的修饰键叫什么。
    pub fn chord(&self, key: KeyCode) -> String {
        let alt = self.down[2] || self.down[3];
        mw_keymap::chord(self.ctrl(), alt, self.shift(), &format!("{key:?}"))
    }

    /// 改键监听中的一次按下或松开；凑出完整的键时返回它的名字。
    /// 修饰键要等松开才算单独绑定，按住它再按别的键就是组合。
    pub fn capture(&mut self, key: KeyCode, down: bool) -> Option<String> {
        if MODIFIERS.contains(&key) {
            if down {
                self.pending = Some(key);
                return None;
            }
            return (self.pending.take() == Some(key)).then(|| format!("{key:?}"));
        }
        if !down {
            return None;
        }
        self.pending = None;
        Some(self.chord(key))
    }

    /// 记下按下时翻成的键。
    pub fn press(&mut self, raw: KeyCode, mapped: KeyCode) {
        self.held.retain(|h| h.0 != raw);
        self.held.push((raw, mapped));
    }

    /// 自动重复沿用首次按下的映射，松开时取走它。首次按下仍由当前场景决定。
    pub fn held_event(&mut self, raw: KeyCode, down: bool, repeat: bool) -> Option<KeyCode> {
        if down && !repeat {
            return None;
        }
        let i = self.held.iter().position(|h| h.0 == raw)?;
        Some(if down {
            self.held[i].1
        } else {
            self.held.swap_remove(i).1
        })
    }

    /// 失去焦点时松开的键收不到，全部忘掉。
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_modifier_binds_on_release_and_a_combo_binds_on_the_key() {
        let mut s = InputState::default();
        s.track(KeyCode::ControlLeft, true);
        assert_eq!(s.capture(KeyCode::ControlLeft, true), None);
        assert_eq!(s.capture(KeyCode::KeyG, true).as_deref(), Some("Ctrl+KeyG"));
        s.track(KeyCode::ControlLeft, false);
        assert_eq!(s.capture(KeyCode::ControlLeft, false), None);
        assert_eq!(s.capture(KeyCode::ShiftLeft, true), None);
        assert_eq!(
            s.capture(KeyCode::ShiftLeft, false).as_deref(),
            Some("ShiftLeft")
        );
    }

    #[test]
    fn repeats_and_release_keep_the_original_action_until_the_next_press() {
        let mut s = InputState::default();
        let raw = KeyCode::KeyW;
        s.press(raw, KeyCode::KeyW);
        // 上车后 W 改成了刹车。按住期间仍须松开原来的前进键。
        for _ in 0..2 {
            assert_eq!(s.held_event(raw, true, true), Some(KeyCode::KeyW));
        }
        assert_eq!(s.held_event(raw, false, false), Some(KeyCode::KeyW));
        assert_eq!(s.held_event(raw, false, false), None);
        assert_eq!(s.held_event(raw, true, false), None);
        s.press(raw, KeyCode::Space);
        assert_eq!(s.held_event(raw, true, true), Some(KeyCode::Space));
        s.clear();
        assert_eq!(s.held_event(raw, false, false), None);
    }

    #[test]
    fn shift_tracks_left_right_and_clear() {
        let mut s = InputState::default();
        assert!(!s.shift());
        s.track(KeyCode::ShiftLeft, true);
        assert!(s.shift());
        s.track(KeyCode::ShiftLeft, false);
        assert!(!s.shift());
        s.track(KeyCode::ShiftRight, true);
        assert!(s.shift());
        s.clear();
        assert!(!s.shift());
    }
}
