//! 设置表单页：面件与直插方块用。支持朝向徽标、分段开关、数值步进与模糊搜索物品选择器。
//!
//! 界面不认识物流包：外壳摆好字段，玩家点“应用”时收回各字段的值自己翻译。

mod draw;
mod layout;

use crate::action::UiAction;
use crate::console_picker::PickerFilter;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::{SLOT_GAP, SLOT_SIZE};
use crate::ui_audio::UiSound;
use mw_items::{ItemId, ItemRegistry};

/// 一个字段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormField {
    /// 从几个选项里选一个。
    Choice {
        label: String,
        options: Vec<String>,
        at: usize,
    },
    /// `min..=max` 里的数。
    Number {
        label: String,
        value: u32,
        min: u32,
        max: u32,
    },
    /// 至多 `cap` 种物品。
    Items {
        label: String,
        items: Vec<ItemId>,
        cap: usize,
    },
}

/// 一个字段的值。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormValue {
    Choice(usize),
    Number(u32),
    Items(Vec<ItemId>),
}

/// 玩家点了“应用”或“取下”。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormChoice {
    /// 点的是“取下”。
    pub remove: bool,
    /// 按字段顺序的值。
    pub values: Vec<FormValue>,
}

pub(super) const COLS: usize = 9;
pub(super) const LABEL_W: f32 = 88.0;
pub(super) const ROW_H: f32 = SLOT_SIZE + SLOT_GAP + 4.0;
pub(super) const STEPS: [(i64, &str); 4] = [(-10, "-10"), (-1, "-1"), (1, "+1"), (10, "+10")];
pub(super) const STEP_W: f32 = 34.0;
pub(super) const VALUE_W: f32 = 48.0;

pub struct FormScreen {
    pub(super) title: String,
    pub(super) fields: Vec<FormField>,
    pub(super) candidates: Vec<ItemId>,
    /// 点候选时加进哪个名单字段。
    pub(super) selected: usize,
    pub(super) removable: bool,
    pub(super) rect: Rect,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub(super) picker: PickerFilter,
    sounds: Vec<UiSound>,
}

impl FormScreen {
    /// `removable` 为真时多一个“取下”按钮；`candidates` 是名单字段的可选物品。
    pub fn new(
        size: (f32, f32),
        title: String,
        fields: Vec<FormField>,
        candidates: Vec<ItemId>,
        removable: bool,
    ) -> Self {
        let selected = fields
            .iter()
            .position(|f| matches!(f, FormField::Items { .. }))
            .unwrap_or(0);
        let mut screen = Self {
            title,
            fields,
            candidates,
            selected,
            removable,
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            size,
            pointer: (0.0, 0.0),
            picker: PickerFilter::default(),
            sounds: Vec::new(),
        };
        screen.compute_rect();
        screen
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 是否正处于搜索框输入态（供桌面层开启 IME）。
    pub fn typing(&self) -> bool {
        self.has_items() && self.picker.focused
    }

    /// 表单当前的各字段。
    pub fn fields(&self) -> &[FormField] {
        &self.fields
    }

    fn submit(&mut self, remove: bool) -> Vec<UiAction> {
        self.sounds.push(UiSound::Click);
        let values = self
            .fields
            .iter()
            .map(|f| match f {
                FormField::Choice { at, .. } => FormValue::Choice(*at),
                FormField::Number { value, .. } => FormValue::Number(*value),
                FormField::Items { items, .. } => FormValue::Items(items.clone()),
            })
            .collect();
        let choice = FormChoice { remove, values };
        vec![UiAction::ApplyForm(choice), UiAction::Closed]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        self.event_inner(ev, None)
    }

    /// 带物品注册表的事件处理（支持模糊搜索候选物品）。
    pub fn event_with(&mut self, ev: &UiEvent, reg: &ItemRegistry) -> Vec<UiAction> {
        self.event_inner(ev, Some(reg))
    }

    fn event_inner(&mut self, ev: &UiEvent, reg: Option<&ItemRegistry>) -> Vec<UiAction> {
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
            UiEvent::Key(Key::Enter) => return self.submit(false),
            UiEvent::Char(c) if self.typing() && !c.is_control() => {
                self.picker.query.push(c);
                self.picker.reset_scroll();
            }
            UiEvent::Key(Key::Backspace) if self.typing() => {
                if self.picker.query.pop().is_some() {
                    self.picker.reset_scroll();
                }
            }
            UiEvent::Scroll(d) if self.has_items() => {
                let total = self.picker.match_items(&self.candidates, None, reg).len();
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
        if self.has_items() {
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
        }
        self.picker.focused = false;
        for row in 0..self.fields.len() {
            let on_label = self.label_rect(row).contains(x, y);
            let choice_r = self.choice_rect(row);
            let choice = choice_r.contains(x, y);
            let steps = self.step_rects(row);
            let chips = match &self.fields[row] {
                FormField::Items { items, .. } => self.chips(row, items.len()),
                _ => Vec::new(),
            };
            match &mut self.fields[row] {
                FormField::Choice { options, at, .. } if choice && !options.is_empty() => {
                    if (2..=3).contains(&options.len()) {
                        let seg_w = choice_r.w / options.len() as f32;
                        let hit =
                            (((x - choice_r.x) / seg_w).floor() as usize).min(options.len() - 1);
                        *at = if hit == *at {
                            (*at + 1) % options.len()
                        } else {
                            hit
                        };
                    } else {
                        *at = (*at + 1) % options.len();
                    }
                    self.sounds.push(UiSound::Click);
                }
                FormField::Number {
                    value, min, max, ..
                } => {
                    if let Some(i) = steps.iter().position(|r| r.contains(x, y)) {
                        let next = (i64::from(*value) + STEPS[i].0)
                            .clamp(i64::from(*min), i64::from(*max))
                            as u32;
                        self.sounds.push(if next == *value {
                            UiSound::Denied
                        } else {
                            UiSound::Click
                        });
                        *value = next;
                    }
                }
                FormField::Items { items, .. } => {
                    if let Some(i) = chips.iter().position(|r| r.contains(x, y)) {
                        items.remove(i);
                        self.selected = row;
                        self.sounds.push(UiSound::Click);
                    } else if on_label {
                        self.selected = row;
                        self.sounds.push(UiSound::Click);
                    }
                }
                FormField::Choice { .. } => {}
            }
        }
        if self.has_items() {
            let matched = self.picker.match_items(&self.candidates, None, reg);
            let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
            if let Some(pos) = self
                .candidate_cells(vis.len())
                .iter()
                .position(|r| r.contains(x, y))
            {
                let item = vis[pos].0;
                if let Some(FormField::Items { items, cap, .. }) =
                    self.fields.get_mut(self.selected)
                {
                    if !items.contains(&item) && items.len() < *cap {
                        items.push(item);
                        self.sounds.push(UiSound::Click);
                    } else {
                        self.sounds.push(UiSound::Denied);
                    }
                }
            }
        }
        let (apply, remove, cancel) = self.buttons();
        if apply.contains(x, y) {
            return self.submit(false);
        }
        if remove.is_some_and(|r| r.contains(x, y)) {
            return self.submit(true);
        }
        if cancel.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return vec![UiAction::Closed];
        }
        vec![]
    }
}
