//! 游戏内编辑：管理员改任务和章节。界面先在手里这本书上改出来给人看，同时把同一条改动
//! 交给宿主发给服务端；手里的版本号归零，下一次同步取回服务端认定的整本书。

mod draw;
mod input;
mod panel;
mod picker;

use mw_quest::{edit_book, Chapter, Command, Edit, Quest, Task, Text};

use super::QuestScreen;
use crate::action::UiAction;
use crate::ui_audio::UiSound;
pub(crate) use picker::Picker;

/// 正在打字的是哪一栏。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Title,
    Desc,
    ChapterTitle,
}

/// 编辑面板上能点的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cmd {
    Focus(Field),
    /// 第几条条件，加减多少。
    Count(usize, i32),
    RemoveTask(usize),
    AddTask(picker::TaskKind),
    AddCheck,
    RewardCount(usize, i32),
    RemoveReward(usize),
    AddItemReward,
    AddXp,
    Unrequire(usize),
    Link,
    Optional,
    DeleteQuest,
    QuestIcon,
    ChapterIcon,
    NewQuest,
    NewChapter,
    DeleteChapter,
    DropDefaults,
    RestoreDefaults,
}

/// 编辑模式的界面状态。
#[derive(Debug, Default)]
pub(crate) struct Editor {
    pub(crate) on: bool,
    /// 打字中的栏和里面的字。
    pub(crate) field: Option<(Field, String)>,
    pub(crate) picker: Option<Box<Picker>>,
    /// 下一次点节点是连或拆前置。
    pub(crate) linking: bool,
    /// 要再点一次才执行的危险操作。
    pub(crate) confirm: Option<Cmd>,
    /// 正被拖着的节点和它现在的格子。
    pub(crate) moving: Option<(usize, [i16; 2])>,
}

/// 随机起的新标识；删掉的标识不会再用到，进度不会串。
fn new_id(kind: char) -> String {
    use std::hash::{BuildHasher, Hasher};
    let random = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("custom:{kind}{random:016x}")
}

impl QuestScreen {
    /// 是否在编辑模式。
    pub fn editing(&self) -> bool {
        self.editor.on
    }

    pub(crate) fn toggle_editing(&mut self) {
        let on = !self.editor.on;
        self.editor = Editor {
            on,
            ..Editor::default()
        };
        self.view.detail_scroll = 0.0;
        self.refresh_marks();
        // 编辑时按格子摆，坐标换了一套，重新对准。
        self.fit();
    }

    /// 做一条改动。写进去会出毛病（比如前置成环）时不发，响一声拒绝。
    pub(crate) fn submit(&mut self, edit: Edit) -> Vec<UiAction> {
        match &edit {
            // 哪些是默认内容只有服务端知道，等它发回来。
            Edit::DropDefaults | Edit::RestoreDefaults => {}
            _ => match edit_book(&[], &self.layer, &edit) {
                Ok((layer, book)) => self.replace_book(layer, &book),
                Err(_) => {
                    self.sounds.push(UiSound::Denied);
                    return Vec::new();
                }
            },
        }
        self.revision = 0;
        self.sounds.push(UiSound::Click);
        vec![UiAction::Quest(Command::Edit { edit })]
    }

    pub(crate) fn selected_quest(&self) -> Option<&Quest> {
        self.view.selected.map(|i| &self.model.quests[i])
    }

    pub(crate) fn shown_chapter(&self) -> Option<&Chapter> {
        self.model.chapters.get(self.view.chapter)
    }

    /// 改选中的任务；没改出区别就什么都不发。
    pub(crate) fn change_quest(&mut self, change: impl FnOnce(&mut Quest)) -> Vec<UiAction> {
        let Some(old) = self.selected_quest() else {
            return Vec::new();
        };
        let mut quest = old.clone();
        change(&mut quest);
        if quest == *old {
            return Vec::new();
        }
        self.submit(Edit::SetQuest {
            quest: Box::new(quest),
        })
    }

    pub(crate) fn change_chapter(&mut self, change: impl FnOnce(&mut Chapter)) -> Vec<UiAction> {
        let Some(old) = self.shown_chapter() else {
            return Vec::new();
        };
        let mut chapter = old.clone();
        change(&mut chapter);
        if chapter == *old {
            return Vec::new();
        }
        self.submit(Edit::SetChapter { chapter })
    }

    /// 在视野中间附近找个空格子放新任务。
    fn free_spot(&self) -> [i16; 2] {
        let cell = |v: f32| (v / super::geom::STEP).round().clamp(-30000.0, 30000.0) as i16;
        let (mut x, y) = (cell(self.view.pan.0), cell(self.view.pan.1));
        let taken = |x| {
            let view = self.model.views.get(self.view.chapter);
            view.is_some_and(|v| v.quests.iter().any(|&i| self.model.quests[i].pos == [x, y]))
        };
        while taken(x) {
            x = x.saturating_add(1);
        }
        [x, y]
    }

    pub(crate) fn new_quest(&mut self) -> Vec<UiAction> {
        let Some(chapter) = self.shown_chapter().map(|c| c.id.clone()) else {
            return Vec::new();
        };
        let id = new_id('q');
        let quest = Quest {
            id: id.clone(),
            chapter,
            title: Text::One(crate::i18n::tr("ui.quest.edit.new_quest_name")),
            desc: Text::default(),
            icon: String::new(),
            pos: self.free_spot(),
            requires: Vec::new(),
            need: None,
            optional: false,
            hidden: false,
            repeat_ms: None,
            tasks: vec![Task::Check {}],
            rewards: Vec::new(),
        };
        let out = self.submit(Edit::SetQuest {
            quest: Box::new(quest),
        });
        if let Some(i) = self.model.index(&id) {
            self.select(i);
        }
        out
    }

    pub(crate) fn new_chapter(&mut self) -> Vec<UiAction> {
        let order = self.model.chapters.iter().map(|c| c.order).max();
        let id = new_id('c');
        // 和正在看的章节归一组，章节栏里就挨在一起。
        let group = self.shown_chapter().map(|c| c.group.clone());
        let out = self.submit(Edit::SetChapter {
            chapter: Chapter {
                id: id.clone(),
                title: Text::One(crate::i18n::tr("ui.quest.edit.new_chapter_name")),
                group: group.unwrap_or_default(),
                icon: String::new(),
                order: order.unwrap_or(0).saturating_add(10),
                manual_layout: false,
            },
        });
        if let Some(c) = self.model.chapters.iter().position(|c| c.id == id) {
            self.show_chapter(c);
        }
        out
    }

    /// 把打着的字写回去。
    pub(crate) fn commit_field(&mut self) -> Vec<UiAction> {
        let Some((field, text)) = self.editor.field.take() else {
            return Vec::new();
        };
        let lang = self.lang.clone();
        // 没改字时保留原来按语言分开写的几份。
        let set = |slot: &mut Text| {
            if slot.get(&lang) != text {
                *slot = Text::One(text.clone());
            }
        };
        match field {
            Field::Title if text.trim().is_empty() => Vec::new(),
            Field::Title => self.change_quest(|q| set(&mut q.title)),
            Field::Desc => self.change_quest(|q| set(&mut q.desc)),
            Field::ChapterTitle if text.trim().is_empty() => Vec::new(),
            Field::ChapterTitle => self.change_chapter(|c| set(&mut c.title)),
        }
    }
}
