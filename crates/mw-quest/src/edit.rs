//! 游戏内编辑：一次改动就是对世界自定义层的一步操作，服务端和测试走同一套。

use crate::{Book, Chapter, Layer, Problem, Quest};
use serde::{Deserialize, Serialize};

/// 管理员对任务书的一次改动。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    /// 新增或整条替换一个任务（挪节点、连前置也是它）。
    SetQuest {
        /// 改完的任务。
        quest: Box<Quest>,
    },
    /// 新增或整条替换一个章节。
    SetChapter {
        /// 改完的章节。
        chapter: Chapter,
    },
    /// 删掉一个章节（连同任务）或任务。
    Delete {
        /// 章节或任务标识。
        id: String,
    },
    /// 整套丢掉默认内容，只留这个世界自己加的。
    DropDefaults,
    /// 找回默认内容；自己加的和改过的保留，删过的默认项重新出现。
    RestoreDefaults,
}

impl Edit {
    /// 这次改动新写进去的标识；删除类操作没有。
    fn written(&self) -> Option<&str> {
        match self {
            Edit::SetQuest { quest } => Some(&quest.id),
            Edit::SetChapter { chapter } => Some(&chapter.id),
            _ => None,
        }
    }
}

impl Layer {
    /// 把一次改动记进这一层。
    pub fn apply(&mut self, edit: &Edit) {
        match edit {
            Edit::SetQuest { quest } => self.set_quest((**quest).clone()),
            Edit::SetChapter { chapter } => self.set_chapter(chapter.clone()),
            Edit::Delete { id } => self.delete(id),
            Edit::DropDefaults => self.drop_defaults = true,
            Edit::RestoreDefaults => {
                self.drop_defaults = false;
                self.remove.clear();
            }
        }
    }
}

/// 在 `defaults` 上的自定义层 `custom` 里做一次改动，返回新层和新书。
///
/// 写进去的章节或任务本身有毛病（没有条件、前置成环、章节不存在等）时整个拒绝，
/// 返回那条说明；别处原有的问题不拦。
pub fn edit_book(
    defaults: &[Layer],
    custom: &Layer,
    edit: &Edit,
) -> Result<(Layer, Book), Problem> {
    let mut next = custom.clone();
    next.apply(edit);
    let (book, problems) = Book::build(defaults.iter().chain([&next]));
    if let Some(id) = edit.written() {
        let (_, before) = Book::build(defaults.iter().chain([custom]));
        if let Some(problem) = problems
            .into_iter()
            .find(|p| p.id == id && !before.contains(p))
        {
            return Err(problem);
        }
    }
    Ok((next, book))
}
