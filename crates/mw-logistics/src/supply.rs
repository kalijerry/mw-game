//! 来源的补货计数：取空的管线记下当时的数，数没变就不必再去问。

use crate::logistics_x_later::{Epoch, Permit};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// 读一个来源的补货计数，见 [`crate::store::ItemStore::supply_watch`]。
#[derive(Clone, Debug)]
pub struct SupplyWatch {
    stock: Arc<AtomicU64>,
    // 来源前面有锁时，开关锁也可能让货变得取得到。
    gate: Option<Epoch>,
}

impl SupplyWatch {
    /// 只看库存的来源。`stock` 只增不减。
    pub fn new(stock: Arc<AtomicU64>) -> Self {
        Self { stock, gate: None }
    }

    /// 同一来源经 `permit` 接出。已经隔着一把锁的不再叠加，返回 `None`。
    pub fn behind(self, permit: &Permit) -> Option<Self> {
        self.gate.is_none().then(|| Self {
            gate: Some(permit.epoch().clone()),
            ..self
        })
    }

    /// 当前计数。两个分量都只增不减，和不变就是都没变。
    pub fn count(&self) -> u64 {
        let gate = self.gate.as_ref().map_or(0, Epoch::now);
        self.stock.load(Ordering::Acquire).wrapping_add(gate)
    }
}

/// 箱子自带的补货计数。有人看才分配，副本不带，箱子被丢弃或整只覆盖时也算一次。
#[derive(Default)]
pub(crate) struct Restock(OnceLock<Arc<AtomicU64>>);

impl Restock {
    pub(crate) fn note(&self) {
        if let Some(count) = self.0.get() {
            count.fetch_add(1, Ordering::AcqRel);
        }
    }

    pub(crate) fn watch(&self) -> SupplyWatch {
        SupplyWatch::new(self.0.get_or_init(Arc::default).clone())
    }
}

impl Drop for Restock {
    fn drop(&mut self) {
        self.note();
    }
}

impl Clone for Restock {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Restock {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Restock {}

impl std::fmt::Debug for Restock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Restock")
    }
}
