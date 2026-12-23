//! 来源的补货计数：取空的管线记下当时的数，数没变就不必再去问。
//!
//! 另有一个全进程的总数 [`epoch`]，任何计数变了它都变。成千上万条管线都在等货时，
//! 先看它一眼就知道不必逐条去看。别处的变化只会让人多看一遍，不影响结果。

use crate::logistics_x_later::{Epoch, Permit};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

static EPOCH: AtomicU64 = AtomicU64::new(0);

/// 全部来源的变化总数。没变就说明没有任何来源补过货、开关过锁。
pub(crate) fn epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}

/// 把 `count` 加一，并记进总数。
pub(crate) fn bump(count: &AtomicU64) {
    count.fetch_add(1, Ordering::AcqRel);
    EPOCH.fetch_add(1, Ordering::AcqRel);
}

/// 一个来源的补货计数，由来源自己持有。
#[derive(Clone, Debug, Default)]
pub struct Stock(Arc<AtomicU64>);

impl Stock {
    /// 取空的来源可能又给得出东西了。先改库存再调用。
    pub fn note(&self) {
        bump(&self.0);
    }

    /// 交给管线看的读数。
    pub fn watch(&self) -> SupplyWatch {
        SupplyWatch {
            stock: self.0.clone(),
            gate: None,
        }
    }
}

/// 读一个来源的补货计数，见 [`crate::store::ItemStore::supply_watch`]。
#[derive(Clone, Debug)]
pub struct SupplyWatch {
    stock: Arc<AtomicU64>,
    // 来源前面有锁时，开关锁也可能让货变得取得到。
    gate: Option<Epoch>,
}

impl SupplyWatch {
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

    pub(crate) fn is_gated(&self) -> bool {
        self.gate.is_some()
    }
}

/// 箱子自带的补货计数。有人看才分配，副本不带，箱子被丢弃或整只覆盖时也算一次。
#[derive(Default)]
pub(crate) struct Restock(OnceLock<Stock>);

impl Restock {
    pub(crate) fn note(&self) {
        if let Some(stock) = self.0.get() {
            stock.note();
        }
    }

    pub(crate) fn watch(&self) -> SupplyWatch {
        self.0.get_or_init(Stock::default).watch()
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
