//! Adapter for machine faces. A machine only offers per-item insert and
//! extract; this wraps it as an [`ItemStore`] so lines can feed and drain it.
//!
//! The method shape matches the machine crate's item hand-off trait, so the
//! glue is one `impl ItemPort for Machine` in a crate allowed to see both.

use crate::store::ItemStore;
use crate::{ItemId, Stack};

/// Per-item hand-off. Both calls return how many items actually moved.
pub trait ItemPort {
    /// Attempts to insert up to `n` units of `item`, returning how many were accepted.
    fn insert(&mut self, item: ItemId, n: u32) -> u32;
    /// Attempts to extract up to `n` units of `item`, returning how many were taken.
    fn extract(&mut self, item: ItemId, n: u32) -> u32;
}

/// A face of a machine seen as a store. `outputs` lists, in priority order,
/// the items worth pulling from this face; `give` goes to the input side.
pub struct Face<'a, P: ItemPort> {
    /// Wrapped machine port receiving inserts and extracts.
    pub port: &'a mut P,
    /// Item kinds offered for extraction from this face, in priority order.
    pub outputs: &'a [ItemId],
}

impl<P: ItemPort + Send + Sync> ItemStore for Face<'_, P> {
    fn give(&mut self, stack: Stack) -> u32 {
        self.port.insert(stack.item, stack.count)
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        for &item in self.outputs.iter().filter(|&&i| filter(i)) {
            let count = self.port.extract(item, max);
            if count > 0 {
                return Some(Stack { item, count });
            }
        }
        None
    }
}
