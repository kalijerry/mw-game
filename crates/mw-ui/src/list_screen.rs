//! 物品名单页：分拣管与筛管名单，集成模糊搜索物品选择器与规则卡片编辑器。
//!
//! 界面不认识物流包。它拿到若干行名单和置顶候选物品表，键入搜索词或切换全表时可
//! 从完整物品表挑选任意物品加入选中行，点名单里的物品取消，点“应用”时返回 [`ListChoice`]。

mod draw;
mod layout;
mod rules;

use crate::action::UiAction;
use crate::console_picker::PickerFilter;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;
use mw_items::{ItemId, ItemRegistry, ItemStack};

/// 一行名单：左边的名字和已选物品。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow {
    pub label: String,
    pub items: Vec<ItemId>,
    /// 规则卡片文本（`mw-filter` 编码）；有它时忽略 `items`。
    pub rule: Option<String>,
}

/// 玩家点了“应用”之后的各行名单，顺序与打开时的行一致。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListChoice {
    pub rows: Vec<Vec<ItemId>>,
    /// 与 `rows` 等长；某行是 `Some` 时按这条规则设，忽略那一行的物品。
    pub rules: Vec<Option<String>>,
    /// 应用之后接着为这一行打开代码编辑。
    pub code: Option<usize>,
}

const COLS: usize = 9;
const LABEL_W: f32 = 80.0;
const RULE_W: f32 = 44.0;
const ROW_H: f32 = SLOT_SIZE + SLOT_GAP + 4.0;

pub struct ListScreen {
    rows: Vec<ListRow>,
    candidates: Vec<ItemId>,
    /// 与 `candidates` 对应的登记键，规则卡片指定物品时用。
    keys: Vec<String>,
    cap: usize,
    selected: usize,
    title: String,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    picker: PickerFilter,
    editor: Option<rules::Editor>,
    /// 这一页的规则能不能改用代码写；只有管线页能。
    code: bool,
    sounds: Vec<UiSound>,
}

impl ListScreen {
    /// `cap` 是一行至多放几项；`candidates` 是置顶候选物品种类，带各自的登记键。
    pub fn new(
        size: (f32, f32),
        title: String,
        rows: Vec<ListRow>,
        candidates: Vec<(ItemId, String)>,
        cap: usize,
    ) -> Self {
        let (candidates, keys): (Vec<ItemId>, Vec<String>) = candidates.into_iter().unzip();
        let mut screen = Self {
            rows,
            candidates,
            keys,
            cap,
            selected: 0,
            title,
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            size,
            pointer: (0.0, 0.0),
            picker: PickerFilter::default(),
            editor: None,
            code: false,
            sounds: Vec::new(),
        };
        for r in &mut screen.rows {
            r.items.truncate(cap);
        }
        screen.compute_rect();
        screen
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 是否正处于搜索框或规则文本输入状态（供桌面层开启 IME）。
    pub fn typing(&self) -> bool {
        self.picker.focused || self.editor.is_some()
    }

    fn apply(&mut self) -> Vec<UiAction> {
        self.sounds.push(UiSound::Click);
        let rows = self.rows.iter().map(|r| r.items.clone()).collect();
        let rules = self.rows.iter().map(|r| r.rule.clone()).collect();
        let choice = ListChoice {
            rows,
            rules,
            code: None,
        };
        vec![UiAction::ApplyLists(choice), UiAction::Closed]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        self.event_inner(ev, None)
    }

    /// 带物品注册表的事件处理（支持按中文/英文展示名与键名双向模糊搜索全表）。
    pub fn event_with(&mut self, ev: &UiEvent, reg: &ItemRegistry) -> Vec<UiAction> {
        self.event_inner(ev, Some(reg))
    }

    fn event_inner(&mut self, ev: &UiEvent, reg: Option<&ItemRegistry>) -> Vec<UiAction> {
        if self.editor.is_some() {
            return match self.editor_event(ev) {
                Some(row) => self.apply_and_code(row),
                None => vec![],
            };
        }
        match *ev {
            UiEvent::Key(Key::Escape) => {
                if self.picker.focused && !self.picker.query.is_empty() {
                    self.picker.query.clear();
                    self.picker.reset_scroll();
                    self.sounds.push(UiSound::Click);
                    return vec![];
                }
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::Enter) => return self.apply(),
            UiEvent::Char(c) if self.picker.focused && !c.is_control() => {
                self.picker.query.push(c);
                self.picker.reset_scroll();
            }
            UiEvent::Key(Key::Backspace) if self.picker.focused => {
                if self.picker.query.pop().is_some() {
                    self.picker.reset_scroll();
                }
            }
            UiEvent::Scroll(d) => {
                let total = self
                    .picker
                    .match_items(&self.candidates, Some(&self.keys), reg)
                    .len();
                self.picker.scroll(d, total, COLS, self.vis_cand_rows());
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.click(reg),
            _ => {}
        }
        vec![]
    }

    fn click(&mut self, reg: Option<&ItemRegistry>) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        let bar = self.search_bar();
        if self.picker.all_rect(bar).contains(x, y) {
            self.picker.show_all = !self.picker.show_all;
            self.picker.reset_scroll();
            self.sounds.push(UiSound::Toggle(self.picker.show_all));
            return vec![];
        }
        if let Some(clear) = self.picker.clear_rect(bar) {
            if clear.contains(x, y) {
                self.picker.query.clear();
                self.picker.reset_scroll();
                self.picker.focused = true;
                self.sounds.push(UiSound::Click);
                return vec![];
            }
        }
        if self.picker.field_rect(bar).contains(x, y) {
            self.picker.focused = true;
            return vec![];
        }
        self.picker.focused = false;
        for row in 0..self.rows.len() {
            let ruled = self.rows[row].rule.is_some();
            if self.rule_button(row).contains(x, y) || (ruled && self.summary(row).contains(x, y)) {
                self.selected = row;
                self.sounds.push(UiSound::Click);
                let rule = self.rows[row].rule.as_deref();
                if rule.is_some_and(|r| r.starts_with(mw_filter::SCRIPT_PREFIX)) {
                    return self.apply_and_code(row);
                }
                self.open_editor(row);
                return vec![];
            } else if self.row_label(row).contains(x, y) {
                self.selected = row;
                self.sounds.push(UiSound::Click);
            } else if ruled {
                continue;
            } else if let Some(i) = self.chips(row).iter().position(|r| r.contains(x, y)) {
                self.rows[row].items.remove(i);
                self.selected = row;
                self.sounds.push(UiSound::Click);
            }
        }
        let matched = self
            .picker
            .match_items(&self.candidates, Some(&self.keys), reg);
        let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
        if let Some(pos) = self
            .candidate_cells(vis.len())
            .iter()
            .position(|r| r.contains(x, y))
        {
            let item = vis[pos].0;
            let target = &mut self.rows[self.selected];
            let ruled = target.rule.is_some();
            let row = &mut target.items;
            if !ruled && !row.contains(&item) && row.len() < self.cap {
                row.push(item);
                self.sounds.push(UiSound::Click);
            } else {
                self.sounds.push(UiSound::Denied);
            }
        } else if self.buttons().0.contains(x, y) {
            return self.apply();
        } else if self.buttons().1.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return vec![UiAction::Closed];
        }
        vec![]
    }
}
