//! 管线标签选择页：实时铭牌预览、真实语义图标网格与色板选择器。
//!
//! 界面不认识物流包。它只返回 [`TagChoice`]，外壳再把它翻译成自己的标签数据。
//! 图标和颜色是调色板的序号：序号表由材质包给，界面不决定有多少个。

mod draw;

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{grid_rects, grid_width};

/// 玩家的选择。`None` 表示用材质包给这个标签编号的默认外观。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagChoice {
    pub tag: u16,
    pub name: String,
    pub icon: Option<u16>,
    pub color: Option<u8>,
}

/// 可选的图标个数与颜色。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagPalette {
    pub icons: u16,
    pub colors: Vec<[u8; 3]>,
}

const COLS: usize = 8;
const PREVIEW_H: f32 = 28.0;

pub struct LabelScreen {
    pub choice: TagChoice,
    palette: TagPalette,
    name_max: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl LabelScreen {
    pub fn new(size: (f32, f32), choice: TagChoice, palette: TagPalette, name_max: usize) -> Self {
        let icon_rows = (palette.icons as usize).div_ceil(COLS).max(1);
        let color_rows = palette.colors.len().div_ceil(COLS).max(1);
        let step = SLOT_SIZE + SLOT_GAP;
        let w = grid_width(COLS) + 2.0 * PAD;
        let h = 28.0
            + PREVIEW_H
            + 6.0
            + 30.0
            + 18.0
            + icon_rows as f32 * step
            + 18.0
            + color_rows as f32 * step
            + 8.0
            + 30.0
            + PAD;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let mut s = Self {
            choice,
            palette,
            name_max,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        };
        s.choice.name = s.choice.name.chars().take(name_max).collect();
        s
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn preview_box(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 30.0,
            self.rect.w - 2.0 * PAD,
            PREVIEW_H,
        )
    }

    pub(super) fn name_box(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.preview_box().bottom() + 6.0,
            self.rect.w - 2.0 * PAD,
            24.0,
        )
    }

    pub(super) fn icon_cells(&self) -> Vec<Rect> {
        let y = self.name_box().bottom() + 18.0;
        let mut r = grid_rects(
            self.rect.x + PAD,
            y,
            COLS,
            (self.palette.icons as usize).div_ceil(COLS),
        );
        r.truncate(self.palette.icons as usize);
        r
    }

    pub(super) fn color_cells(&self) -> Vec<Rect> {
        let step = SLOT_SIZE + SLOT_GAP;
        let rows = (self.palette.icons as usize).div_ceil(COLS).max(1);
        let y = self.name_box().bottom() + 18.0 + rows as f32 * step + 18.0;
        let mut r = grid_rects(
            self.rect.x + PAD,
            y,
            COLS,
            self.palette.colors.len().div_ceil(COLS),
        );
        r.truncate(self.palette.colors.len());
        r
    }

    pub(super) fn buttons(&self) -> (Rect, Rect) {
        let y = self.rect.bottom() - PAD - 26.0;
        let half = (self.rect.w - 3.0 * PAD) / 2.0;
        (
            Rect::new(self.rect.x + PAD, y, half, 26.0),
            Rect::new(self.rect.x + 2.0 * PAD + half, y, half, 26.0),
        )
    }

    fn apply(&mut self) -> Vec<UiAction> {
        self.sounds.push(UiSound::Click);
        vec![UiAction::ApplyTag(self.choice.clone()), UiAction::Closed]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::Enter) => return self.apply(),
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Char(c)
                if !c.is_control() && self.choice.name.chars().count() < self.name_max =>
            {
                self.choice.name.push(c)
            }
            UiEvent::Key(Key::Backspace) => {
                self.choice.name.pop();
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                let hit = |cells: Vec<Rect>| cells.iter().position(|r| r.contains(x, y));
                if let Some(i) = hit(self.icon_cells()) {
                    let pick = Some(i as u16);
                    self.choice.icon = if self.choice.icon == pick { None } else { pick };
                    self.sounds
                        .push(UiSound::Toggle(self.choice.icon.is_some()));
                } else if let Some(i) = hit(self.color_cells()) {
                    let pick = Some(i as u8);
                    self.choice.color = if self.choice.color == pick {
                        None
                    } else {
                        pick
                    };
                    self.sounds
                        .push(UiSound::Toggle(self.choice.color.is_some()));
                } else if self.buttons().0.contains(x, y) {
                    return self.apply();
                } else if self.buttons().1.contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return vec![UiAction::Closed];
                }
            }
            _ => {}
        }
        vec![]
    }
}

#[cfg(test)]
mod tests;
