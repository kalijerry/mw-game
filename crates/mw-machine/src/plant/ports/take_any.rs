//! 从 `ports` 拆出：`take_any`、`held`、`takeable` 等。

use super::*;

impl PortHandle {
    pub(crate) fn take_any(
        &self,
        side: Option<usize>,
        max: u32,
        catalog_end: ItemId,
        outputs: &[ItemId],
        notice: &Notice,
    ) -> Option<Stack> {
        if catalog_end == 0 {
            return self.take(side, max, catalog_end, outputs, &|_| true, notice);
        }
        if self.has_dirty() {
            return None;
        }
        let mut s = write_lock(&self.0.state);
        if !s.alive || !s.output_open(side) {
            return None;
        }
        let (item, count) = s.output.take_first(catalog_end, max)?;
        s.taken.push(item, count);
        self.mark_pending();
        drop(s);
        notice.changed();
        Some(Stack { item, count })
    }

    pub(crate) fn held(&self, item: ItemId) -> Option<u32> {
        if self.has_dirty() {
            return None;
        }
        let s = read_lock(&self.0.state);
        s.alive.then(|| s.input.count(item))
    }

    pub(crate) fn takeable(&self, side: Option<usize>, item: ItemId) -> Option<u32> {
        if self.has_dirty() {
            return None;
        }
        let s = read_lock(&self.0.state);
        s.alive.then(|| {
            if s.output_open(side) {
                s.output.count(item)
            } else {
                0
            }
        })
    }

    pub(crate) fn peek(
        &self,
        side: Option<usize>,
        catalog_end: ItemId,
        outputs: &[ItemId],
        filter: &dyn Fn(ItemId) -> bool,
    ) -> Option<Stack> {
        if self.has_dirty() {
            return None;
        }
        let s = read_lock(&self.0.state);
        if !s.alive || !s.output_open(side) {
            return None;
        }
        (0..catalog_end)
            .chain(outputs.iter().copied())
            .filter(|&i| filter(i))
            .map(|item| Stack {
                item,
                count: s.output.count(item),
            })
            .find(|st| st.count > 0)
    }
}
