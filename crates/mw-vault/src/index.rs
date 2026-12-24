//! 资源到存储位置的倒排索引。存取顺序只在这里定义，逐件存取不再扫描全部磁盘。
//!
//! 索引不持有内容，只记录每个存储位置当前的状态。持有方改动内容后必须立即告知索引：
//! 整体增减用 [`Index::add`] 与 [`Index::remove`]，单种资源变化用 [`Index::moved`]。
//!
//! 存入顺序是优先级从高到低、同优先级先选已有该种资源的位置、再按编号升序。
//! 取出顺序是优先级从低到高、再按编号升序。

use std::collections::{BTreeMap, BTreeSet};

use crate::media::{Medium, Refusal, Store};
use crate::vault::StoreId;
use crate::Key;
mod moved;
pub use moved::refusal;

/// 一个存储位置对网络开放到什么程度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// 没有接口接入，网络看不到。
    Hidden,
    /// 只能看，不能存取。
    ViewOnly,
    /// 可以存取。存储位置自己仍可能标记为只读。
    Full,
}

/// 改动前的状态，供 [`Index::moved`] 比较。
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    count: u64,
    space: bool,
    fresh: bool,
}

impl Mark {
    /// 记下 `key` 的数量和剩余空间。
    pub fn of(store: &Store, key: Key) -> Self {
        let space = store.has_space();
        Self {
            count: store.count(key),
            space,
            fresh: space && store.kinds() < store.limits.kinds,
        }
    }
}

/// `rank` 越小越先选。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Spot {
    medium: Medium,
    key: Key,
    rank: i16,
    id: StoreId,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    seen: u128,
    usable: u128,
}

/// 一张网络的索引。同样的存储位置总得到相同的索引，与改动的先后无关。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Index {
    tally: BTreeMap<(Medium, Key), Tally>,
    /// 能取出这种资源的位置，按取出顺序。
    holding: BTreeSet<Spot>,
    /// 已有这种资源且还有空间的位置，按存入顺序。
    room: BTreeSet<Spot>,
    /// 能接收任意新种类的位置，按存入顺序。
    fresh: BTreeSet<(Medium, i16, StoreId)>,
    /// 设了白名单、能接收新种类的位置，逐个白名单种类登记。
    picky: BTreeSet<Spot>,
}

fn set<T: Ord>(all: &mut BTreeSet<T>, item: T, on: bool) {
    if on {
        all.insert(item);
    } else {
        all.remove(&item);
    }
}

fn first(all: &BTreeSet<Spot>, medium: Medium, key: Key) -> Option<(i16, StoreId)> {
    let from = Spot {
        medium,
        key,
        rank: i16::MIN,
        id: 0,
    };
    let s = all.range(from..).next()?;
    (s.medium == medium && s.key == key).then_some((s.rank, s.id))
}

fn allows(store: &Store, key: Key) -> bool {
    store.whitelist.as_ref().is_none_or(|w| w.contains(&key))
}

fn spot(id: StoreId, store: &Store, key: Key, rank: i16) -> Spot {
    Spot {
        medium: store.medium,
        key,
        rank,
        id,
    }
}

fn clamp(n: u128) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl Index {
    /// 一次登记许多位置，比逐个 [`Index::add`] 快。编号不得重复。
    pub fn build<'a>(stores: impl IntoIterator<Item = (StoreId, &'a Store, Access)>) -> Self {
        let mut out = Self::default();
        let (mut holding, mut room) = (Vec::new(), Vec::new());
        for (id, store, access) in stores {
            let usable = access == Access::Full && !store.read_only;
            let priority = i16::from(store.priority);
            let space = store.has_space();
            for (key, n) in store.contents().filter(|_| access != Access::Hidden) {
                let t = out.tally.entry((store.medium, key)).or_default();
                t.seen += u128::from(n);
                if usable {
                    t.usable += u128::from(n);
                    holding.push(spot(id, store, key, priority));
                    if space && allows(store, key) {
                        room.push(spot(id, store, key, -priority));
                    }
                }
            }
            if usable && space && store.kinds() < store.limits.kinds {
                out.set_fresh(id, store, true);
            }
        }
        out.holding = holding.into_iter().collect();
        out.room = room.into_iter().collect();
        out
    }

    /// 登记一个存储位置的全部内容。
    pub fn add(&mut self, id: StoreId, store: &Store, access: Access) {
        self.whole(id, store, access, true);
    }

    /// 撤掉一个存储位置。`store` 与 `access` 必须和登记时的状态一致。
    pub fn remove(&mut self, id: StoreId, store: &Store, access: Access) {
        self.whole(id, store, access, false);
    }

    fn whole(&mut self, id: StoreId, store: &Store, access: Access, on: bool) {
        if access == Access::Hidden {
            return;
        }
        let usable = access == Access::Full && !store.read_only;
        for (key, n) in store.contents() {
            self.count(store.medium, key, n, usable, on);
            if usable {
                let at = spot(id, store, key, i16::from(store.priority));
                set(&mut self.holding, at, on);
            }
        }
        if usable && store.has_space() {
            self.set_room(id, store, on);
            if store.kinds() < store.limits.kinds {
                self.set_fresh(id, store, on);
            }
        }
    }

    fn count(&mut self, medium: Medium, key: Key, n: u64, usable: bool, on: bool) {
        let t = self.tally.entry((medium, key)).or_default();
        let shift = |v: &mut u128| {
            if on {
                *v += u128::from(n);
            } else {
                *v -= u128::from(n);
            }
        };
        shift(&mut t.seen);
        if usable {
            shift(&mut t.usable);
        }
        if t.seen == 0 {
            self.tally.remove(&(medium, key));
        }
    }

    fn set_room(&mut self, id: StoreId, store: &Store, on: bool) {
        for (key, _) in store.contents().filter(|&(k, _)| allows(store, k)) {
            let at = spot(id, store, key, -i16::from(store.priority));
            set(&mut self.room, at, on);
        }
    }

    fn set_fresh(&mut self, id: StoreId, store: &Store, on: bool) {
        let rank = -i16::from(store.priority);
        match &store.whitelist {
            None => set(&mut self.fresh, (store.medium, rank, id), on),
            Some(keys) => {
                for &key in keys {
                    set(&mut self.picky, spot(id, store, key, rank), on);
                }
            }
        }
    }
}
