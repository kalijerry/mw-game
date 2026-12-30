//! 鼠标左键按住状态：让按钮在按住时画出按下样式。
//!
//! 界面根过事件时用 [`Press::track`] 记录，开画时随 [`DrawList`] 带给控件，
//! 控件只问 [`DrawList::held`]，不用各个窗口自己记鼠标。

use crate::draw::{DrawList, Rect};
use crate::input::{Button, UiEvent};

/// 指针位置与左键按下时的落点。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Press {
    pointer: (f32, f32),
    from: Option<(f32, f32)>,
}

impl Press {
    pub(crate) fn track(&mut self, ev: &UiEvent) {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            }
            | UiEvent::PressMod {
                button: Button::Left,
                ..
            } => self.from = Some(self.pointer),
            UiEvent::Release {
                button: Button::Left,
            } => self.from = None,
            _ => {}
        }
    }

    /// 换到整体横移 `dx` 之前的坐标系：窗口先按原位画、再平移时用。
    pub(crate) fn unshifted(mut self, dx: f32) -> Self {
        self.pointer.0 -= dx;
        self.from = self.from.map(|(x, y)| (x - dx, y));
        self
    }

    /// 在 `rect` 里按下、指针还没移出去。
    fn holds(&self, rect: Rect) -> bool {
        self.from.is_some_and(|(x, y)| rect.contains(x, y))
            && rect.contains(self.pointer.0, self.pointer.1)
    }
}

impl DrawList {
    /// 左键是否正按住 `rect`。
    pub(crate) fn held(&self, rect: Rect) -> bool {
        self.edit.press.holds(rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_only_while_left_button_stays_on_the_pressed_rect() {
        let rect = Rect::new(10.0, 10.0, 20.0, 10.0);
        let mut press = Press::default();
        press.track(&UiEvent::Move { x: 15.0, y: 15.0 });
        assert!(!press.holds(rect));
        press.track(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        });
        assert!(press.holds(rect));
        press.track(&UiEvent::Move { x: 50.0, y: 15.0 });
        assert!(!press.holds(rect));
        press.track(&UiEvent::Move { x: 15.0, y: 15.0 });
        press.track(&UiEvent::Release {
            button: Button::Left,
        });
        assert!(!press.holds(rect));
    }
}
