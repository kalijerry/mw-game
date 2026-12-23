//! 端口待同步的物品增量缓冲：单物品内联存放，避免每次搬运都做堆分配与释放。
use crate::recipe::ItemId;

/// 单个端口上累积的移入或移出记录。
#[derive(Default)]
pub(in crate::plant) enum DeltaBuf {
    #[default]
    Empty,
    One(ItemId, u32),
    Many(Vec<(ItemId, u32)>),
}

impl DeltaBuf {
    /// 是否没有任何待同步增量。
    pub(super) fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// 累加一条物品数量变动。
    pub(super) fn push(&mut self, item: ItemId, count: u32) {
        match self {
            Self::Empty => *self = Self::One(item, count),
            Self::One(id, cur) if *id == item => *cur = cur.saturating_add(count),
            Self::One(id, cur) => {
                *self = Self::Many(vec![(*id, *cur), (item, count)]);
            }
            Self::Many(list) => {
                if let Some(entry) = list.iter_mut().find(|(id, _)| *id == item) {
                    entry.1 = entry.1.saturating_add(count);
                } else {
                    list.push((item, count));
                }
            }
        }
    }

    /// 撤销尚未应用的移出记录，返回实际撤销的数量。
    pub(super) fn undo(&mut self, item: ItemId, max: u32) -> u32 {
        match self {
            Self::Empty => 0,
            Self::One(id, cur) if *id == item => {
                let n = (*cur).min(max);
                *cur -= n;
                if *cur == 0 {
                    *self = Self::Empty;
                }
                n
            }
            Self::One(..) => 0,
            Self::Many(list) => {
                let Some(at) = list.iter().position(|t| t.0 == item) else {
                    return 0;
                };
                let n = list[at].1.min(max);
                list[at].1 -= n;
                if list[at].1 == 0 {
                    list.remove(at);
                }
                if list.is_empty() {
                    *self = Self::Empty;
                }
                n
            }
        }
    }

    /// 取出全部增量并清空当前缓冲。
    pub(super) fn take(&mut self) -> Self {
        std::mem::take(self)
    }

    /// 逐条应用记录，避免为单物品情形构造迭代器或分配。
    pub(super) fn for_each(self, mut f: impl FnMut(ItemId, u32)) {
        match self {
            Self::Empty => {}
            Self::One(item, count) => f(item, count),
            Self::Many(list) => {
                for (item, count) in list {
                    f(item, count);
                }
            }
        }
    }
}
