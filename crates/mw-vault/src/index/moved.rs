//! 从 `index` 拆出：`moved`、`next_deposit`、`next_withdraw` 等。

use super::*;

/// 没存完时的整体原因：优先报总量或种类，其次只读，最后是白名单不收。
/// `seen` 按编号升序给出可见位置，以及它是否允许写入。
pub fn refusal<'a>(
    seen: impl Iterator<Item = (bool, &'a Store)>,
    medium: Medium,
    key: Key,
) -> Refusal {
    let mut found = Refusal::NotAllowed;
    for (writable, store) in seen.filter(|(_, s)| s.medium == medium) {
        if !writable {
            found = Refusal::ReadOnly;
        } else if let Some(r) = store.room_for(key, 1).reason {
            if r != Refusal::NotAllowed {
                return r;
            }
        }
    }
    found
}

impl Index {
    /// 可存取的位置里 `key` 的数量变了。`before` 是改动前的状态，`store` 是改动后的内容。
    /// 平常只改一项，磁盘在满与不满之间切换时才逐种更新，每张盘至多几十种。
    pub fn moved(&mut self, id: StoreId, store: &Store, key: Key, before: Mark) {
        let after = Mark::of(store, key);
        if after.count == before.count {
            return;
        }
        let grew = after.count > before.count;
        let n = after.count.abs_diff(before.count);
        self.count(store.medium, key, n, true, grew);
        let has = after.count > 0;
        if has != (before.count > 0) {
            let at = spot(id, store, key, i16::from(store.priority));
            set(&mut self.holding, at, has);
        }
        if after.space != before.space {
            self.set_room(id, store, after.space);
        }
        if allows(store, key) {
            let at = spot(id, store, key, -i16::from(store.priority));
            set(&mut self.room, at, has && after.space);
        }
        if after.fresh != before.fresh {
            self.set_fresh(id, store, after.fresh);
        }
    }

    /// 下一个该存入的位置，至少还能放下 1 份。没有位置可放时为 `None`。
    pub fn next_deposit(&self, medium: Medium, key: Key) -> Option<StoreId> {
        let held = first(&self.room, medium, key);
        let open = self
            .fresh
            .range((medium, i16::MIN, 0)..)
            .next()
            .filter(|s| s.0 == medium)
            .map(|&(_, rank, id)| (rank, id));
        let new = open
            .into_iter()
            .chain(first(&self.picky, medium, key))
            .min();
        match (held, new) {
            (Some(h), Some(n)) if h.0 > n.0 => Some(n.1),
            (Some(h), _) => Some(h.1),
            (None, n) => n.map(|n| n.1),
        }
    }

    /// 下一个该取出的位置，至少有 1 份。没有时为 `None`。
    pub fn next_withdraw(&self, medium: Medium, key: Key) -> Option<StoreId> {
        first(&self.holding, medium, key).map(|s| s.1)
    }

    /// 可见总量，含只读来源。超出 64 位时取上限。
    pub fn total(&self, medium: Medium, key: Key) -> u64 {
        self.tally.get(&(medium, key)).map_or(0, |t| clamp(t.seen))
    }

    /// 某种介质的可见种类及数量。
    pub fn listing(&self, medium: Medium) -> BTreeMap<Key, u64> {
        self.tally
            .range((medium, Key::MIN)..=(medium, Key::MAX))
            .map(|(&(_, k), t)| (k, clamp(t.seen)))
            .collect()
    }

    /// 实际可取出的库存。
    pub fn available(&self) -> BTreeMap<(Medium, Key), u64> {
        self.tally
            .iter()
            .filter(|(_, t)| t.usable > 0)
            .map(|(&res, t)| (res, clamp(t.usable)))
            .collect()
    }
}
