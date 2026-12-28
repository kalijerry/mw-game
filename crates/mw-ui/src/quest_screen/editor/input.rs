//! 编辑模式下的点击、打字和拖节点。

use mw_items::ItemRegistry;
use mw_quest::{Edit, Reward, Task};

use super::super::geom::STEP;
use super::{Cmd, Field, Picker, QuestScreen};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;

/// 一次点加减号改多少。
fn bump(count: &mut u32, delta: i32) {
    *count = count.saturating_add_signed(delta).max(1);
}

fn count_of(task: &mut Task) -> Option<&mut u32> {
    match task {
        Task::Have { count, .. }
        | Task::Submit { count, .. }
        | Task::Craft { count, .. }
        | Task::Place { count, .. }
        | Task::Break { count, .. }
        | Task::Kill { count, .. }
        | Task::Signal { count, .. } => Some(count),
        Task::Visit { .. } | Task::Check {} => None,
    }
}

impl QuestScreen {
    /// 选物品框和打字栏先拿键盘、滚轮和点击。
    pub(crate) fn editor_event(&mut self, ev: &UiEvent) -> Option<Vec<UiAction>> {
        if self.editor.picker.is_some() {
            match *ev {
                UiEvent::Key(key) => return Some(self.picker_key(key)),
                UiEvent::Char(c) => self.picker_char(c),
                UiEvent::Scroll(d) => self.picker_scroll(d),
                UiEvent::Press {
                    button: Button::Left,
                    ..
                } => return Some(self.press_picker()),
                UiEvent::Move { x, y } => self.pointer = (x, y),
                _ => {}
            }
            return Some(Vec::new());
        }
        match *ev {
            UiEvent::Key(key) => self.editor_key(key),
            UiEvent::Char(c) if self.editor.field.is_some() => {
                self.editor_char(c);
                Some(Vec::new())
            }
            _ => None,
        }
    }

    /// 打字中的按键；返回 `None` 表示不归编辑器管。
    pub(crate) fn editor_key(&mut self, key: Key) -> Option<Vec<UiAction>> {
        if let Some((_, text)) = &mut self.editor.field {
            return Some(match key {
                Key::Backspace => {
                    text.pop();
                    Vec::new()
                }
                Key::Enter => self.commit_field(),
                Key::Escape => {
                    self.editor.field = None;
                    Vec::new()
                }
                _ => Vec::new(),
            });
        }
        if key == Key::Escape && self.editor.linking {
            self.editor.linking = false;
            return Some(Vec::new());
        }
        None
    }

    pub(crate) fn editor_char(&mut self, c: char) {
        if let Some((field, text)) = &mut self.editor.field {
            let limit = if *field == Field::Desc { 600 } else { 60 };
            if !c.is_control() && text.chars().count() < limit {
                text.push(c);
            }
        }
    }

    /// 点在编辑面板上。
    pub(crate) fn press_panel(&mut self, items: &ItemRegistry) -> Vec<UiAction> {
        let layout = self.layout();
        let (x, y) = self.pointer;
        let body = Self::detail_body(&layout);
        let hit = body.contains(x, y).then(|| {
            let lines = self.editor_lines(items, &layout).0;
            lines
                .into_iter()
                .flat_map(|l| l.buttons)
                .find(|b| b.rect.contains(x, y) && b.on)
                .map(|b| b.cmd)
        });
        // 点到别处先收下打着的字。
        let typing = self.editor.field.as_ref().map(|f| f.0);
        let mut out = Vec::new();
        if let Some(field) = typing {
            if hit.flatten() == Some(Cmd::Focus(field)) {
                return out;
            }
            out = self.commit_field();
        }
        if let Some(cmd) = hit.flatten() {
            out.extend(self.run_cmd(cmd, items));
        }
        out
    }

    fn run_cmd(&mut self, cmd: Cmd, items: &ItemRegistry) -> Vec<UiAction> {
        let risky = matches!(
            cmd,
            Cmd::DeleteQuest | Cmd::DeleteChapter | Cmd::DropDefaults
        );
        if risky && self.editor.confirm != Some(cmd) {
            self.editor.confirm = Some(cmd);
            self.sounds.push(UiSound::Click);
            return Vec::new();
        }
        self.editor.confirm = None;
        match cmd {
            Cmd::Focus(field) => {
                let text = match field {
                    Field::Title => self.selected_quest().map(|q| &q.title),
                    Field::Desc => self.selected_quest().map(|q| &q.desc),
                    Field::ChapterTitle => self.shown_chapter().map(|c| &c.title),
                };
                let text = text.map(|t| t.get(&self.lang).to_owned());
                self.editor.field = text.map(|t| (field, t));
                self.sounds.push(UiSound::Click);
                Vec::new()
            }
            Cmd::Count(n, d) => self.change_quest(|q| {
                if let Some(count) = q.tasks.get_mut(n).and_then(count_of) {
                    bump(count, d);
                }
            }),
            Cmd::RemoveTask(n) => self.change_quest(|q| {
                if q.tasks.len() > 1 && n < q.tasks.len() {
                    q.tasks.remove(n);
                }
            }),
            Cmd::AddCheck => self.change_quest(|q| {
                if !q.tasks.contains(&Task::Check {}) {
                    q.tasks.push(Task::Check {});
                }
            }),
            Cmd::RewardCount(n, d) => self.change_quest(|q| match q.rewards.get_mut(n) {
                Some(Reward::Item { count, .. }) => bump(count, d),
                Some(Reward::Xp { amount } | Reward::Coins { amount }) => bump(amount, d * 5),
                _ => {}
            }),
            Cmd::RemoveReward(n) => self.change_quest(|q| {
                if n < q.rewards.len() {
                    q.rewards.remove(n);
                }
            }),
            Cmd::AddXp => self.change_quest(|q| q.rewards.push(Reward::Xp { amount: 5 })),
            Cmd::Unrequire(n) => self.change_quest(|q| {
                if n < q.requires.len() {
                    q.requires.remove(n);
                    q.need = None;
                }
            }),
            Cmd::Optional => self.change_quest(|q| q.optional = !q.optional),
            Cmd::Link => {
                self.editor.linking = !self.editor.linking;
                self.sounds.push(UiSound::Click);
                Vec::new()
            }
            Cmd::AddTask(kind) => self.open_picker(items, super::picker::Use::Task(kind)),
            Cmd::AddItemReward => self.open_picker(items, super::picker::Use::Reward),
            Cmd::QuestIcon => self.open_picker(items, super::picker::Use::QuestIcon),
            Cmd::ChapterIcon => self.open_picker(items, super::picker::Use::ChapterIcon),
            Cmd::NewQuest => self.new_quest(),
            Cmd::NewChapter => self.new_chapter(),
            Cmd::DeleteQuest => {
                let id = self.selected_quest().map(|q| q.id.clone());
                id.map_or_else(Vec::new, |id| self.submit(Edit::Delete { id }))
            }
            Cmd::DeleteChapter => {
                let id = self.shown_chapter().map(|c| c.id.clone());
                id.map_or_else(Vec::new, |id| self.submit(Edit::Delete { id }))
            }
            Cmd::DropDefaults => self.submit(Edit::DropDefaults),
            Cmd::RestoreDefaults => self.submit(Edit::RestoreDefaults),
        }
    }

    fn open_picker(&mut self, items: &ItemRegistry, what: super::picker::Use) -> Vec<UiAction> {
        self.editor.picker = Some(Box::new(Picker::new(items, what)));
        self.sounds.push(UiSound::Click);
        Vec::new()
    }

    /// 连前置时点了节点 `from`：已经是前置就拆掉。
    pub(crate) fn link_from(&mut self, from: usize) -> Vec<UiAction> {
        if self.view.selected == Some(from) {
            return Vec::new();
        }
        let id = self.model.quests[from].id.clone();
        self.change_quest(|q| {
            match q.requires.iter().position(|r| *r == id) {
                Some(at) => {
                    q.requires.remove(at);
                }
                None => q.requires.push(id),
            }
            q.need = None;
        })
    }

    /// 拖着节点走：按指针挪到最近的格子。
    pub(crate) fn drag_node(&mut self, quest: usize, from: (f32, f32)) {
        let step = STEP * self.view.zoom;
        let start = self.model.quests[quest].pos;
        let moved = |at: i16, delta: f32| {
            let cells = (delta / step).round().clamp(-30000.0, 30000.0) as i16;
            at.saturating_add(cells)
        };
        let pos = [
            moved(start[0], self.pointer.0 - from.0),
            moved(start[1], self.pointer.1 - from.1),
        ];
        self.editor.moving = Some((quest, pos));
    }

    pub(crate) fn drop_node(&mut self) -> Vec<UiAction> {
        let Some((i, pos)) = self.editor.moving.take() else {
            return Vec::new();
        };
        let Some(mut quest) = self.model.quests.get(i).cloned() else {
            return Vec::new();
        };
        if quest.pos == pos {
            return Vec::new();
        }
        quest.pos = pos;
        let mut out = self.submit(Edit::SetQuest {
            quest: Box::new(quest),
        });
        // 动手摆过的章节以后照摆的来。
        out.extend(self.change_chapter(|c| c.manual_layout = true));
        out
    }
}
