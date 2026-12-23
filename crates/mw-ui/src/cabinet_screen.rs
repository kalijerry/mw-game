//! 通用机柜窗口：结构化算力/订单位/功耗总览条、单槽算力/功耗占比条与服务器三配件清晰角标。
//!
//! 界面不认识机柜规则。外壳给出 [`CabinetData`]，点一行交出 [`UiAction::CabinetClick`]，
//! 装入还是拆下由外壳按手持物品决定，处理后用 [`CabinetScreen::set`] 换上新内容。

mod draw;

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::ui_audio::UiSound;

/// 一件部件：物品编号和显示名。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CabinetPart {
    pub item: u32,
    pub name: String,
}

/// 窗口要显示的整柜。每个插槽：空（没有项）、定制机（一项）、服务器（机箱、处理器、内存、软件）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CabinetData {
    /// 自下而上。
    pub slots: Vec<Vec<Option<CabinetPart>>>,
    pub units: u32,
    pub order_slots: u32,
    pub power: u32,
}

const WIDTH: f32 = 276.0;
const ROW: f32 = 34.0;
const CELL: f32 = 24.0;
const HEAD: f32 = 64.0;

pub struct CabinetScreen {
    data: CabinetData,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl CabinetScreen {
    pub fn new(size: (f32, f32), data: CabinetData) -> Self {
        let mut s = Self {
            data: CabinetData::default(),
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        };
        s.set(data);
        s
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 换上新内容；层数变了窗口跟着变高。
    pub fn set(&mut self, data: CabinetData) {
        let h = HEAD + data.slots.len() as f32 * ROW + PAD;
        self.rect = Rect::new(
            ((self.size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            WIDTH,
            h,
        );
        self.data = data;
    }

    pub fn data(&self) -> &CabinetData {
        &self.data
    }

    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    /// 第 `slot` 个插槽（自下而上）的行。
    pub fn row_rect(&self, slot: usize) -> Rect {
        let from_top = self.data.slots.len().saturating_sub(slot + 1);
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + HEAD + from_top as f32 * ROW,
            WIDTH - 2.0 * PAD,
            ROW - 4.0,
        )
    }

    fn cell_rect(&self, slot: usize, i: usize) -> Rect {
        let row = self.row_rect(slot);
        let x = if i == 0 {
            row.x + 3.0
        } else {
            row.right() - (4 - i) as f32 * (CELL + 4.0)
        };
        Rect::new(x, row.y + 3.0, CELL, CELL)
    }

    fn hovered(&self) -> Option<usize> {
        let (x, y) = self.pointer;
        (0..self.data.slots.len()).find(|&i| self.row_rect(i).contains(x, y))
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::Closed]
            }
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                vec![]
            }
            UiEvent::Press { button, .. } if button != Button::Middle => {
                if let Some(slot) = self.hovered() {
                    self.sounds.push(UiSound::Click);
                    vec![UiAction::CabinetClick { slot }]
                } else {
                    Vec::new()
                }
            }
            _ => vec![],
        }
    }
}
