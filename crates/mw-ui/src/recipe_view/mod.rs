//! 配方查询页：搜索物品，查看“怎么做”、“能用来做什么”与生产流程图。

mod draw;

use mw_items::lookup::search;
use mw_items::{ItemId, ItemRegistry};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{grid_rects, grid_width};
use crate::Data;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    HowToMake,
    UsedFor,
    /// 生产流程图：点了就叠加打开，本页只留一句提示。
    Tree,
}

pub(super) const COLS: usize = 6;
const ROWS: usize = 7;

pub struct RecipeScreen {
    pub query: String,
    pub selected: Option<ItemId>,
    pub mode: Mode,
    pub page: usize,
    /// 机器等级资料。
    pub(crate) book: std::rc::Rc<mw_items::StationBook>,
    results: Vec<ItemId>,
    /// 等 `Ui` 取走去打开流程图的物品。
    flow: Option<ItemId>,
    scroll: usize,
    pub(super) rect: Rect,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl RecipeScreen {
    pub fn new(size: (f32, f32), reg: &ItemRegistry) -> Self {
        let (w, h) = (
            grid_width(COLS) + 330.0 + 3.0 * PAD,
            28.0 + 30.0 + ROWS as f32 * (SLOT_SIZE + SLOT_GAP) + PAD + 4.0,
        );
        Self {
            query: String::new(),
            selected: None,
            mode: Mode::HowToMake,
            page: 0,
            book: Default::default(),
            results: search(reg, ""),
            flow: None,
            scroll: 0,
            rect: Rect::new(
                ((size.0 - w) / 2.0).floor().max(0.0),
                ((size.1 - h) / 2.0).floor().max(0.0),
                w,
                h,
            ),
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 取出并清空配方查询页产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 直接跳到某个物品，例如在背包里对物品按查询键。
    pub fn show(&mut self, item: ItemId, mode: Mode) {
        self.selected = Some(item);
        self.mode = mode;
        self.page = 0;
    }

    pub(crate) fn take_flow(&mut self) -> Option<ItemId> {
        self.flow.take()
    }

    pub(super) fn cells(&self) -> Vec<(Rect, ItemId)> {
        let rects = grid_rects(self.rect.x + PAD, self.rect.y + 58.0, COLS, ROWS);
        let first = self.scroll * COLS;
        rects
            .into_iter()
            .zip(self.results.iter().skip(first).copied())
            .collect()
    }

    pub(super) fn tab(&self, i: usize) -> Rect {
        let x = self.rect.x + grid_width(COLS) + 2.0 * PAD;
        Rect::new(x + i as f32 * 108.0, self.rect.y + 28.0, 102.0, 24.0)
    }

    pub fn event(&mut self, ev: &UiEvent, data: &Data) -> Vec<UiAction> {
        let rows = self.results.len().div_ceil(COLS).saturating_sub(ROWS);
        match *ev {
            UiEvent::Key(Key::Escape | Key::Recipes) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Char(c) if !c.is_control() => self.requery(data.items, |q| q.push(c)),
            UiEvent::Key(Key::Backspace) => self.requery(data.items, |q| {
                q.pop();
            }),
            UiEvent::Key(Key::Tab) => {
                self.flip();
                self.sounds.push(UiSound::Tab);
            }
            UiEvent::Key(Key::Left) => {
                let before = self.page;
                self.page = self.page.saturating_sub(1);
                if self.page != before {
                    self.sounds.push(UiSound::Tick);
                }
            }
            UiEvent::Key(Key::Right) => {
                self.page += 1;
                self.sounds.push(UiSound::Tick);
            }
            UiEvent::Scroll(d) => {
                let before = self.scroll;
                self.scroll = (self.scroll as i32 + d).clamp(0, rows as i32) as usize;
                if self.scroll != before {
                    self.sounds.push(UiSound::Tick);
                }
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if let Some(&(_, id)) = self.cells().iter().find(|(r, _)| r.contains(x, y)) {
                    self.show(id, self.mode);
                    if self.mode == Mode::Tree {
                        self.flow = Some(id);
                    }
                    self.sounds.push(UiSound::Click);
                } else if let Some(mode) = [Mode::HowToMake, Mode::UsedFor, Mode::Tree]
                    .into_iter()
                    .enumerate()
                    .find_map(|(i, m)| self.tab(i).contains(x, y).then_some(m))
                {
                    let changed = self.mode != mode;
                    (self.mode, self.page) = (mode, 0);
                    if mode == Mode::Tree {
                        self.flow = self.selected;
                    }
                    if changed {
                        self.sounds.push(UiSound::Tab);
                    } else if mode == Mode::Tree && self.selected.is_some() {
                        self.sounds.push(UiSound::Click);
                    }
                }
            }
            _ => {}
        }
        vec![]
    }

    fn flip(&mut self) {
        self.mode = match self.mode {
            Mode::HowToMake => Mode::UsedFor,
            Mode::UsedFor => Mode::Tree,
            Mode::Tree => Mode::HowToMake,
        };
        self.page = 0;
    }

    fn requery(&mut self, reg: &ItemRegistry, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.results = search(reg, &self.query);
        self.scroll = 0;
    }
}
