//! 从物品列表里挑目标、奖励和图标。

use mw_items::ItemRegistry;
use mw_quest::{Keys, Reward, Task};

use super::QuestScreen;
use crate::action::UiAction;
use crate::draw::{Color, DrawList, Rect};
use crate::input::Key;
use crate::measure::FallbackMeasure;
use crate::tokens::Breakpoint;
use crate::ui_audio::UiSound;
use crate::widgets::item_picker::item_at;
use crate::widgets::{draw_item_picker, ItemPickerState, PickerItem};

/// 加哪种带物品的完成条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskKind {
    Have,
    Submit,
    Craft,
    Place,
    Break,
}

/// 挑中的物品拿来做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Use {
    Task(TaskKind),
    Reward,
    QuestIcon,
    ChapterIcon,
}

#[derive(Debug)]
pub(crate) struct Picker {
    what: Use,
    items: Vec<PickerItem>,
    state: ItemPickerState,
}

impl Picker {
    pub(super) fn new(items: &ItemRegistry, what: Use) -> Self {
        let items = items
            .ids()
            .map(|id| {
                let def = items.get(id);
                PickerItem {
                    id,
                    key: def.key.clone(),
                    name: crate::i18n::item_def_name(def),
                    category: String::new(),
                    count: 1,
                    color: Color::rgb(def.color),
                }
            })
            .collect();
        Self {
            what,
            items,
            state: ItemPickerState {
                search_focused: true,
                ..ItemPickerState::default()
            },
        }
    }
}

impl QuestScreen {
    pub(crate) fn picker_rect(&self) -> Rect {
        let (w, h) = self.size;
        let pw = (w - 40.0).min(420.0);
        let ph = (h - 40.0).min(360.0);
        Rect::new((w - pw) / 2.0, (h - ph) / 2.0, pw, ph)
    }

    pub(crate) fn draw_picker(&self, out: &mut DrawList) {
        let Some(p) = &self.editor.picker else {
            return;
        };
        let (w, h) = self.size;
        out.fill(Rect::new(0.0, 0.0, w, h), crate::theme::SCRIM);
        draw_item_picker(
            out,
            self.picker_rect(),
            &p.items,
            &p.state,
            &FallbackMeasure,
            Breakpoint::Standard,
        );
    }

    /// 选物品时的点击：点格子就用它，点框外面就关掉。
    pub(crate) fn press_picker(&mut self) -> Vec<UiAction> {
        let rect = self.picker_rect();
        let (x, y) = self.pointer;
        let Some(p) = &self.editor.picker else {
            return Vec::new();
        };
        if !rect.contains(x, y) {
            self.editor.picker = None;
            self.sounds.push(UiSound::Back);
            return Vec::new();
        }
        match item_at(rect, &p.items, &p.state, Breakpoint::Standard, (x, y)) {
            Some(n) => self.pick(n),
            None => Vec::new(),
        }
    }

    fn pick(&mut self, n: usize) -> Vec<UiAction> {
        let Some(p) = self.editor.picker.take() else {
            return Vec::new();
        };
        let key = p.items[n].key.clone();
        match p.what {
            Use::Task(kind) => self.change_quest(|q| {
                let item = Keys::One(key);
                let task = match kind {
                    TaskKind::Have => Task::Have { item, count: 1 },
                    TaskKind::Submit => Task::Submit { item, count: 1 },
                    TaskKind::Craft => Task::Craft { item, count: 1 },
                    TaskKind::Place => Task::Place {
                        block: item,
                        count: 1,
                    },
                    TaskKind::Break => Task::Break {
                        block: item,
                        count: 1,
                    },
                };
                // 同样的条件加两次会共用一份进度，不加。
                if q.tasks.iter().all(|t| t.key() != task.key()) {
                    // 新任务自带的手动确认让位给第一条正经条件。
                    if q.tasks == [Task::Check {}] {
                        q.tasks.clear();
                    }
                    q.tasks.push(task);
                }
            }),
            Use::Reward => self.change_quest(|q| {
                q.rewards.push(Reward::Item {
                    item: key,
                    count: 1,
                });
            }),
            Use::QuestIcon => self.change_quest(|q| q.icon = key),
            Use::ChapterIcon => self.change_chapter(|c| c.icon = key),
        }
    }

    /// 选物品框开着时吃掉键盘和滚轮。
    pub(crate) fn picker_key(&mut self, key: Key) -> Vec<UiAction> {
        let Some(p) = &mut self.editor.picker else {
            return Vec::new();
        };
        match key {
            Key::Escape => {
                self.editor.picker = None;
                self.sounds.push(UiSound::Back);
            }
            Key::Backspace => {
                p.state.query.pop();
                p.state.scroll = 0.0;
                p.state.focus.index = 0;
            }
            Key::Enter => {
                let hit = p.state.filtered_indices(&p.items);
                if let Some(&n) = hit.get(p.state.focus.index) {
                    return self.pick(n);
                }
            }
            _ => {}
        }
        Vec::new()
    }

    pub(crate) fn picker_char(&mut self, c: char) {
        if let Some(p) = &mut self.editor.picker {
            if !c.is_control() {
                p.state.query.push(c);
                p.state.scroll = 0.0;
                p.state.focus.index = 0;
            }
        }
    }

    pub(crate) fn picker_scroll(&mut self, d: i32) {
        let rect = self.picker_rect();
        if let Some(p) = &mut self.editor.picker {
            let max = crate::widgets::item_picker::max_scroll(
                rect,
                &p.items,
                &p.state,
                Breakpoint::Standard,
            );
            p.state.scroll = (p.state.scroll + d as f32 * 40.0).clamp(0.0, max);
        }
    }
}
