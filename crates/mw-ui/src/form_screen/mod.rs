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
mod click;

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
}
