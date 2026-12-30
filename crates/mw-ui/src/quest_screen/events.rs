//! 任务书窗口的输入。

use mw_items::ItemRegistry;
use mw_quest::Command;

use super::buttons::Act;
use super::detail::RowHit;
use super::geom::Layout;
use super::{Drag, QuestScreen, MAX_TRACKED};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;

/// 按住后指针挪出这么远才算拖动，否则算点击。
const SLOP: f32 = 4.0;

impl QuestScreen {
    pub(crate) fn event(&mut self, ev: &UiEvent, items: &ItemRegistry) -> Vec<UiAction> {
        if let Some(out) = self.editor_event(ev) {
            return out;
        }
        match *ev {
            UiEvent::Move { x, y } => self.moved(x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.press(items),
            UiEvent::Release {
                button: Button::Left,
            } => return self.release(items),
            UiEvent::Scroll(d) => self.scroll(items, d),
            UiEvent::Key(Key::Escape) => return self.back(),
            UiEvent::Key(Key::Inventory) if !self.search.focused => return self.close(),
            UiEvent::Key(Key::Backspace) if self.search.focused => {
                if self.search.query.pop().is_some() {
                    self.search.run(&self.model, items);
                }
            }
            UiEvent::Key(Key::Enter) if self.search.active() => {
                if let Some(&first) = self.search.hits().first() {
                    self.jump(first);
                }
                self.search.focused = false;
            }
            UiEvent::Char(c) if self.search.focused && !c.is_control() => {
                self.search.query.push(c);
                self.search.run(&self.model, items);
            }
            _ => {}
        }
        Vec::new()
    }

    fn moved(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        let zoom = self.view.zoom;
        let Some(drag) = &mut self.drag else {
            return;
        };
        let (dx, dy) = (x - drag.from.0, y - drag.from.1);
        drag.moved |= dx.abs() > SLOP || dy.abs() > SLOP;
        if !drag.moved {
            return;
        }
        match drag.node {
            Some(node) => {
                let from = drag.from;
                self.drag_node(node, from);
            }
            None => self.view.pan = (drag.pan.0 - dx / zoom, drag.pan.1 - dy / zoom),
        }
    }

    /// Esc 一层层退：清搜索、收详情、关窗。
    fn back(&mut self) -> Vec<UiAction> {
        self.sounds.push(UiSound::Back);
        if self.search.focused || self.search.active() {
            self.search.query.clear();
            self.search.focused = false;
        } else if self.view.selected.is_some() {
            self.view.selected = None;
        } else {
            return vec![UiAction::Closed];
        }
        Vec::new()
    }

    fn close(&mut self) -> Vec<UiAction> {
        self.search.focused = false;
        self.drag = None;
        self.sounds.push(UiSound::Back);
        vec![UiAction::Closed]
    }

    fn scroll(&mut self, items: &ItemRegistry, d: i32) {
        let layout = self.layout();
        let (x, y) = self.pointer;
        if layout.detail.contains(x, y) {
            let max = if self.editor.on {
                self.editor_lines(items, &layout).1
            } else {
                self.detail_rows(items, &layout).1
            };
            let scroll = self.view.detail_scroll.min(max);
            self.view.detail_scroll = (scroll + d as f32 * 24.0).clamp(0.0, max);
        } else if layout.canvas.contains(x, y) {
            self.zoom_at((x, y), -d.clamp(-4, 4));
        } else if layout.side.contains(x, y) {
            if self.search.active() {
                let max = self.search.hits().len().saturating_sub(1);
                let next = self.search.scroll as i64 + i64::from(d);
                self.search.scroll = next.clamp(0, max as i64) as usize;
            } else {
                let max = self.side_overflow();
                self.view.chapter_scroll =
                    (self.view.chapter_scroll + d as f32 * 26.0).clamp(0.0, max);
            }
        }
    }

    fn press(&mut self, items: &ItemRegistry) -> Vec<UiAction> {
        let layout = self.layout();
        let (x, y) = self.pointer;
        self.search.focused = layout.search.contains(x, y);
        // 点到面板外面也先收下打着的字。
        let mut typed = Vec::new();
        if !layout.detail.contains(x, y) {
            typed = self.commit_field();
            self.editor.confirm = None;
        }
        typed.extend(self.press_at(items, &layout));
        typed
    }

    fn press_at(&mut self, items: &ItemRegistry, layout: &Layout) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if self.search.focused {
            return Vec::new();
        }
        if layout.close.contains(x, y) {
            return self.close();
        }
        if layout.claim_all.contains(x, y) {
            if self.marks.chapters.iter().all(|t| t.claimable == 0) {
                self.sounds.push(UiSound::Denied);
                return Vec::new();
            }
            self.sounds.push(UiSound::Click);
            return vec![UiAction::Quest(Command::ClaimAll)];
        }
        if self.editable && layout.edit.contains(x, y) {
            self.sounds.push(UiSound::Click);
            self.toggle_editing();
            return Vec::new();
        }
        if layout.detail.contains(x, y) {
            return if self.editor.on {
                self.press_panel(items)
            } else {
                self.press_detail(items)
            };
        }
        if layout.side.contains(x, y) {
            return self.press_side();
        } else if layout.canvas.contains(x, y) {
            let node = self.node_at(layout, self.pointer);
            self.drag = Some(Drag {
                node: node.filter(|_| self.editor.on && !self.editor.linking),
                from: (x, y),
                pan: self.view.pan,
                moved: false,
            });
        }
        Vec::new()
    }

    fn press_side(&mut self) -> Vec<UiAction> {
        let layout = self.layout();
        let (x, y) = self.pointer;
        if !self.search.active() {
            return self.press_chapters(&layout);
        }
        let hit = self.hit_rows(&layout).into_iter();
        if let Some((q, _)) = hit.into_iter().find(|(_, r)| r.contains(x, y)) {
            self.sounds.push(UiSound::Click);
            self.jump(q);
        }
        Vec::new()
    }

    /// 在画布上松手：没拖动过就当点了一下，拖的是节点就把它放下。
    fn release(&mut self, items: &ItemRegistry) -> Vec<UiAction> {
        let Some(drag) = self.drag.take() else {
            return Vec::new();
        };
        if drag.moved {
            return self.drop_node();
        }
        self.editor.moving = None;
        let layout = self.layout();
        match self.node_at(&layout, self.pointer) {
            Some(i) if self.editor.linking => return self.link_from(i),
            Some(i) => {
                self.sounds.push(UiSound::Click);
                // 已经选中的再点一下，直接查图标上这件物品的配方。
                match self.lookup_on_click(items, i) {
                    Some(item) => self.lookup = Some(item),
                    None => self.select(i),
                }
            }
            None => {
                self.view.selected = None;
                self.editor.linking = false;
                self.view.detail_scroll = 0.0;
            }
        }
        Vec::new()
    }

    fn press_detail(&mut self, items: &ItemRegistry) -> Vec<UiAction> {
        let layout = self.layout();
        let (x, y) = self.pointer;
        let Some(i) = self.view.selected else {
            return Vec::new();
        };
        let id = self.model.quests[i].id.clone();
        for (act, rect, _, on) in self.detail_buttons(&layout) {
            if !rect.contains(x, y) {
                continue;
            }
            if !on {
                self.sounds.push(UiSound::Denied);
                return Vec::new();
            }
            self.sounds.push(UiSound::Click);
            return match act {
                Act::Track => self.toggle_track(id),
                Act::Claim => vec![UiAction::Quest(Command::Claim {
                    quest: id,
                    picks: self.view.picks.clone(),
                })],
                Act::Submit => vec![UiAction::Quest(Command::Submit { quest: id })],
                Act::Check => vec![UiAction::Quest(Command::Check { quest: id })],
            };
        }
        if !Self::detail_body(&layout).contains(x, y) {
            return Vec::new();
        }
        let rows = self.detail_rows(items, &layout).0;
        let hit = rows
            .iter()
            .find(|r| r.rect.contains(x, y))
            .map(|r| r.hit);
        match hit {
            Some(RowHit::Recipe(item)) => self.lookup = Some(item),
            Some(RowHit::Jump(q)) => self.jump(q),
            Some(RowHit::Pick(choice, n)) => {
                let picks = &mut self.view.picks;
                picks.resize(picks.len().max(choice + 1), usize::MAX);
                picks[choice] = n;
            }
            _ => return Vec::new(),
        }
        self.sounds.push(UiSound::Click);
        Vec::new()
    }

    /// 追踪满了再加一条时，顶掉最早的。
    fn toggle_track(&mut self, id: String) -> Vec<UiAction> {
        match self.tracked.iter().position(|t| *t == id) {
            Some(at) => {
                self.tracked.remove(at);
            }
            None => {
                if self.tracked.len() >= MAX_TRACKED {
                    self.tracked.remove(0);
                }
                self.tracked.push(id);
            }
        }
        vec![UiAction::QuestTracked]
    }
}
