//! 调度节点页：支持模块管理、全物品表模糊搜索选择器与手持请求器绑定/下单。
//!
//! 界面不认识物流包。它拿到节点现有的设置行（`route:kits:` 与 `route:add:`），
//! 玩家在这里改模块和扩位件数，点“应用”时返回完整的新设置行（第一条是 `route:clear`）。

mod draw;
mod hand;
mod layout;
mod order;

use crate::action::UiAction;
use crate::console_picker::PickerFilter;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;
use mw_items::{ItemId, ItemRegistry};

pub(super) const COLS: usize = 9;
pub(super) const ROW_H: f32 = 18.0;
pub(super) const ADDS: [&str; 7] = [
    "receive", "supply", "maintain", "desk", "extract", "sweep", "terminus",
];
pub(super) const STEPS: [i64; 4] = [-10, -1, 1, 10];

/// “应用”提交从清空开始的完整设置，手持物品按钮只提交一条命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteChoice {
    pub lines: Vec<String>,
}

pub struct RouteScreen {
    pub(super) title: String,
    hand: Option<hand::Hand>,
    order: Option<order::Order>,
    pub(super) mods: Vec<String>,
    pub(super) kits: u8,
    pub(super) slots: usize,
    pub(super) candidates: Vec<(ItemId, String)>,
    /// 当前选中的物品（可能来自置顶候选或全物品表模糊搜索）。
    pub(super) pick: Option<(ItemId, String)>,
    pub(super) amount: u32,
    pub(super) rect: Rect,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub(super) picker: PickerFilter,
    pub(super) sounds: Vec<UiSound>,
}

impl RouteScreen {
    /// `config` 是节点现有的设置行；`slots` 是不含扩位件的模块位数；`candidates` 是置顶（物品，登记键）。
    pub fn new(
        size: (f32, f32),
        title: String,
        config: &[String],
        slots: usize,
        candidates: Vec<(ItemId, String)>,
    ) -> Self {
        let mut kits = 0;
        let mut mods = Vec::new();
        for line in config {
            if let Some(k) = line.strip_prefix("route:kits:") {
                kits = k.parse().unwrap_or(0);
            } else if let Some(m) = line.strip_prefix("route:add:") {
                mods.push(m.to_owned());
            }
        }
        let mut screen = Self {
            title,
            hand: None,
            order: None,
            mods,
            kits,
            slots,
            candidates,
            pick: None,
            amount: 0,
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

    pub(super) fn capacity(&self) -> usize {
        self.slots + usize::from(self.kits)
    }

    pub(super) fn key(&self) -> Option<&str> {
        self.pick.as_ref().map(|(_, k)| k.as_str())
    }

    /// 按当前搜索词过滤后的物品条目 `(ItemId, key)`（搜索非空或全表开启时检索全注册表）。
    pub(super) fn matched_items(&self, reg: Option<&ItemRegistry>) -> Vec<(ItemId, String)> {
        let ids: Vec<ItemId> = self.candidates.iter().map(|(id, _)| *id).collect();
        let keys: Vec<String> = self.candidates.iter().map(|(_, k)| k.clone()).collect();
        if let Some(order) = &self.order {
            let query = if self.pick.is_some() {
                String::new()
            } else {
                order.typed.clone()
            };
            let filter = PickerFilter {
                query,
                focused: false,
                show_all: self.picker.show_all,
                scroll_row: 0,
            };
            return filter.match_items(&ids, Some(&keys), reg);
        }
        self.picker.match_items(&ids, Some(&keys), reg)
    }

    /// 要加的模块文本；缺物品的返回 `None`。
    fn new_module(&self, kind: &str) -> Option<String> {
        let n = self.amount;
        let any = self.key().unwrap_or("*");
        Some(match kind {
            "receive" => format!("receive:{any}:{n}"),
            "supply" => format!("supply:{any}:{n}"),
            "maintain" => format!("maintain:{}:{n}", self.key()?),
            "extract" => format!("extract:{}:{any}", n.min(2)),
            "terminus" => format!("terminus:{n}"),
            other => other.to_owned(),
        })
    }

    fn apply(&mut self) -> Vec<UiAction> {
        self.sounds.push(UiSound::Click);
        let mut lines = vec![
            "route:clear".to_owned(),
            format!("route:kits:{}", self.kits),
        ];
        lines.extend(self.mods.iter().map(|m| format!("route:add:{m}")));
        vec![
            UiAction::ApplyRoute(RouteChoice { lines }),
            UiAction::Closed,
        ]
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        self.event_inner(ev, None)
    }

    /// 带物品注册表的事件处理（支持按中英文展示名与键名双向模糊搜索全表）。
    pub fn event_with(&mut self, ev: &UiEvent, reg: &ItemRegistry) -> Vec<UiAction> {
        self.event_inner(ev, Some(reg))
    }

    fn event_inner(&mut self, ev: &UiEvent, reg: Option<&ItemRegistry>) -> Vec<UiAction> {
        if self.order.is_some() {
            return self.order_event(ev, reg);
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
                let total = self.matched_items(reg).len();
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
        if let Some(cmd) = self.hand_click(x, y) {
            return cmd;
        }
        if let Some(i) = (0..self.mods.len()).find(|&i| self.del_btn(i).contains(x, y)) {
            self.mods.remove(i);
            self.sounds.push(UiSound::Click);
        } else if let Some(i) = self.step_btns().iter().position(|r| r.contains(x, y)) {
            let next = (i64::from(self.amount) + STEPS[i]).clamp(0, 9999) as u32;
            self.sounds.push(if next == self.amount {
                UiSound::Denied
            } else {
                UiSound::Click
            });
            self.amount = next;
        } else {
            let matched = self.matched_items(reg);
            let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
            if let Some(pos) = self
                .cand_cells_for(vis.len())
                .iter()
                .position(|r| r.contains(x, y))
            {
                let item = vis[pos].clone();
                self.pick = (self.pick.as_ref() != Some(&item)).then_some(item);
                self.sounds.push(UiSound::Toggle(self.pick.is_some()));
                return vec![];
            }
            if let Some(i) = self.add_btns().iter().position(|r| r.contains(x, y)) {
                if self.mods.len() < self.capacity() {
                    if let Some(m) = self.new_module(ADDS[i]) {
                        self.mods.push(m);
                        self.sounds.push(UiSound::Click);
                    } else {
                        self.sounds.push(UiSound::Denied);
                    }
                } else {
                    self.sounds.push(UiSound::Denied);
                }
            } else if self.kit_btns().0.contains(x, y) {
                let next = self.kits.saturating_sub(1);
                self.sounds.push(if next == self.kits {
                    UiSound::Denied
                } else {
                    UiSound::Click
                });
                self.kits = next;
                self.mods.truncate(self.capacity());
            } else if self.kit_btns().1.contains(x, y) {
                let next = (self.kits + 1).min(2);
                self.sounds.push(if next == self.kits {
                    UiSound::Denied
                } else {
                    UiSound::Click
                });
                self.kits = next;
            } else if self.bottom_btns().0.contains(x, y) {
                return self.apply();
            } else if self.bottom_btns().1.contains(x, y) {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
        }
        vec![]
    }
}

#[cfg(test)]
mod tests;
