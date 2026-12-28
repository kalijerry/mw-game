//! 储罐页：只读，以拟真竖直液柱视窗与逐层明细卡展示连柱液体存量。
//!
//! 界面不认识物流包，也不认识液体表。它拿到外壳排好的行（已本地化的文字、满度、是否是
//! 玩家看着的那一格）和一行合计，只负责画出来；Esc、回车或点“关闭”都只关页，不产生设置。

mod draw;

use crate::action::UiAction;
use crate::bag_panel::BagPanel;
use crate::draw::{Color, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::ui_audio::UiSound;

/// 连柱里的一格：文字、满度（0 到 1）与是否是玩家看着的那一格。
#[derive(Clone, Debug, PartialEq)]
pub struct TankRow {
    pub label: String,
    pub fill: f32,
    pub marked: bool,
    /// 液体颜色。
    pub color: Color,
}

const ROW_H: f32 = 38.0;
const BAR_H: f32 = 10.0;
const COL_W: f32 = 58.0;

pub struct TankScreen {
    title: String,
    rows: Vec<TankRow>,
    total: String,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
    bag: Option<Box<BagPanel>>,
}

/// 在给定区域里居中摆窗口。
fn frame(size: (f32, f32), rows: usize) -> Rect {
    let w = (size.0 - 16.0).clamp(280.0, 412.0);
    let list_h = (rows.max(1) as f32 * ROW_H).max(96.0);
    let h = (32.0 + list_h + 24.0 + BAR_H + 34.0 + 2.0 * PAD).min((size.1 - 12.0).max(200.0));
    Rect::new(
        ((size.0 - w) / 2.0).floor().max(0.0),
        ((size.1 - h) / 2.0).floor().max(0.0),
        w,
        h,
    )
}

impl TankScreen {
    /// `rows` 自上而下排列（外壳把连柱反过来给，最上面的罐在最上）；`total` 是合计一行。
    pub fn new(size: (f32, f32), title: String, rows: Vec<TankRow>, total: String) -> Self {
        let rect = frame(size, rows.len());
        Self {
            title,
            rows,
            total,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
            bag: None,
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 画出来的各行，自上而下。
    pub fn rows(&self) -> &[TankRow] {
        &self.rows
    }

    pub(super) fn close_button(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.bottom() - PAD - 26.0,
            self.rect.w - 2.0 * PAD,
            26.0,
        )
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape | Key::Enter) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } if self.close_button().contains(self.pointer.0, self.pointer.1) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            _ => {}
        }
        vec![]
    }
}

mod bag;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{DrawCmd, DrawList};
    use crate::skin::Look;

    fn sample() -> TankScreen {
        TankScreen::new(
            (800.0, 600.0),
            "储罐".into(),
            vec![TankRow {
                label: "水 500mL".into(),
                fill: 0.5,
                marked: true,
                color: Color::rgb(0x3a82c4),
            }],
            "合计 500mL".into(),
        )
    }

    #[test]
    fn light_look_uses_slot_trough_instead_of_dark_edge() {
        let s = sample();
        let p = Look::Light.palette().unwrap();
        let mut out = DrawList {
            look: Look::Light,
            ..Default::default()
        };
        s.draw(&mut out);
        assert!(out
            .cmds
            .iter()
            .all(|c| !matches!(c, DrawCmd::Fill { color, .. } if *color == p.edge)));
        assert!(out
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Fill { color, .. } if *color == p.well)));
    }

    #[test]
    fn close_emits_back_sound_once_and_draw_stays_silent() {
        let mut s = sample();
        let mut out = DrawList::default();
        s.draw(&mut out);
        s.event(&UiEvent::Move { x: 10.0, y: 10.0 });
        assert!(s.take_sounds().is_empty());
        assert_eq!(s.event(&UiEvent::Key(Key::Escape)), vec![UiAction::Closed]);
        assert_eq!(s.take_sounds(), vec![UiSound::Back]);
        assert!(s.take_sounds().is_empty());
    }
}
