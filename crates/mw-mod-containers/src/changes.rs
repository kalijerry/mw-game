//! 哪些坐标在上次读取之后变过，让宿主不必逐个核对全部容器。
//!
//! 每次改动给坐标发一个更大的序号，旧序号作废，所以占用只随出现过的坐标数增长，
//! 与改动次数无关，也不怕没人读。序号不进存档，不影响模拟结果。

use mw_runtime::Coord;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 一个读取方读到哪了。
#[derive(Debug, Default)]
pub struct Seen {
    of: Option<Arc<()>>,
    upto: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Changes {
    /// 这份集合的身份。克隆得到新身份，读取方据此知道记的不是同一份。
    me: Arc<()>,
    last: u64,
    at: BTreeMap<[Coord; 3], u64>,
    order: BTreeMap<u64, [Coord; 3]>,
}

impl Changes {
    pub(crate) fn mark(&mut self, pos: [Coord; 3]) {
        let _ = self.mark_seq(pos);
    }

    pub(crate) fn mark_seq(&mut self, pos: [Coord; 3]) -> u64 {
        self.last += 1;
        if let Some(old) = self.at.insert(pos, self.last) {
            self.order.remove(&old);
        }
        self.order.insert(self.last, pos);
        self.last
    }

    pub(crate) fn since(&self, seen: &mut Seen) -> Option<Vec<[Coord; 3]>> {
        self.since_stamped(seen)
            .map(|list| list.into_iter().map(|(p, _)| p).collect())
    }

    pub(crate) fn since_stamped(&self, seen: &mut Seen) -> Option<Vec<([Coord; 3], u64)>> {
        let upto = std::mem::replace(&mut seen.upto, self.last);
        if !seen.of.as_ref().is_some_and(|of| Arc::ptr_eq(of, &self.me)) {
            seen.of = Some(self.me.clone());
            return None;
        }
        Some(
            self.order
                .range(upto + 1..)
                .map(|(&seq, &p)| (p, seq))
                .collect(),
        )
    }
}

impl Clone for Changes {
    fn clone(&self) -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Chest, Containers, Seen};
    use mw_items::ItemRegistry;
    use std::sync::Arc;

    #[test]
    fn each_reader_hears_of_every_changed_place_once() {
        let items = Arc::new(
            ItemRegistry::from_json(
                r#"{"items":[{"key":"stone","name":"石","category":"material","max_stack":64}]}"#,
            )
            .unwrap(),
        );
        let mut all = Containers::new(items.clone());
        let (mut a, mut b) = (Seen::default(), Seen::default());
        all.insert([1, 0, 0], Chest::new(1, items.clone()));
        assert_eq!(all.changed_since(&mut a), None, "第一次读要全部核对");
        assert_eq!(all.changed_since(&mut a), Some(vec![]));
        all.set_slots([2, 0, 0], vec![None]);
        all.set_slots([1, 0, 0], vec![None]);
        all.set_slots([2, 0, 0], vec![None]);
        assert_eq!(all.changed_since(&mut a), Some(vec![[1, 0, 0], [2, 0, 0]]));
        assert_eq!(all.changed_since(&mut a), Some(vec![]));
        assert_eq!(all.changed_since(&mut b), None, "读取方互不影响");
        let mut copy = all.clone();
        copy.set_slots([3, 0, 0], vec![None]);
        assert_eq!(copy.changed_since(&mut a), None, "换了一份要全部核对");
        assert_eq!(copy.changed_since(&mut a), Some(vec![]));
        assert_eq!(all.changed_since(&mut a), None);
    }

    #[test]
    fn stamped_changes_and_modify_slots_track_sequence_and_preserve_metadata() {
        let items = Arc::new(
            ItemRegistry::from_json(
                r#"{"items":[{"key":"stone","name":"石","category":"material","max_stack":64}]}"#,
            )
            .unwrap(),
        );
        let stone = items.id("stone").unwrap();
        let mut all = Containers::new(items.clone());
        let mut seen = Seen::default();
        all.insert(
            [1, 0, 0],
            Chest::new(2, items.clone()).with_slot_cap(Some(200)),
        );
        assert_eq!(all.changed_stamped(&mut seen), None);
        let seq = all.modify_slots([1, 0, 0], 2, |chest, _, _| {
            chest.slots_mut()[0] = Some(mw_items::ItemStack::new(stone, 150));
        });
        assert_eq!(all.changed_stamped(&mut seen), Some(vec![([1, 0, 0], seq)]));
        assert_eq!(all.get([1, 0, 0]).unwrap().slot_cap(), Some(200));
        assert_eq!(all.get([1, 0, 0]).unwrap().count_of(stone.0), 150);
        assert_eq!(all.revision([1, 0, 0]), 1);
    }
}
