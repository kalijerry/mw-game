//! 惰性快照视图槽位管理：变更只重置槽位，首次读取或批次前置依赖时才物化。

use crate::context::{Value, ViewSlot, Views};
use crate::schedule::Batch;
use crate::system::Node;
use crate::world::World;
use std::any::TypeId;
use std::sync::OnceLock;

pub(super) fn init_views(batches: &[Batch]) -> Views {
    let mut views = Views::new();
    for batch in batches {
        for node in &batch.nodes {
            views.insert(
                node.name,
                ViewSlot {
                    revision: node.revision,
                    kind: node.system.snapshot_type(),
                    cached: OnceLock::from(node.system.snapshot()),
                },
            );
        }
    }
    views
}

/// 将指定系统视图标记为失效并更新修订号，O(1) 且不发生堆分配。
pub(crate) fn invalidate_view(views: &mut Views, name: &str, rev: u64) {
    if let Some(slot) = views.get_mut(name) {
        slot.revision = rev;
        slot.cached = OnceLock::new();
    }
}

impl World {
    pub(crate) fn find_node(&self, name: &str) -> Option<&Node> {
        self.batches
            .iter()
            .flat_map(|b| &b.nodes)
            .find(|n| n.name == name)
    }

    pub(crate) fn ensure_view(&self, name: &str) -> Option<(u64, &Value)> {
        let slot = self.views.get(name)?;
        let value = slot.cached.get_or_init(|| {
            self.find_node(name)
                .expect("视图槽位对应的系统存在")
                .system
                .snapshot()
        });
        Some((slot.revision, value.as_ref()))
    }

    pub(super) fn ensure_batch_reads(&self, batch_idx: usize, now_ms: u64) {
        for node in &self.batches[batch_idx].nodes {
            if node.due != Some(now_ms) {
                continue;
            }
            for &dep in &node.reads {
                let _ = self.ensure_view(dep);
            }
        }
    }

    pub(super) fn snapshot_first<S: Send + Sync + 'static>(&self) -> Option<(u64, &S)> {
        let target = TypeId::of::<S>();
        for (&name, slot) in &self.views {
            if slot.kind != target {
                continue;
            }
            let value = slot.cached.get_or_init(|| {
                self.find_node(name)
                    .expect("视图槽位对应的系统存在")
                    .system
                    .snapshot()
            });
            if let Some(typed) = value.downcast_ref::<S>() {
                return Some((slot.revision, typed));
            }
        }
        None
    }

    pub(super) fn snapshot_named<S: Send + Sync + 'static>(
        &self,
        system: &str,
    ) -> Option<(u64, &S)> {
        let slot = self.views.get(system)?;
        if slot.kind != TypeId::of::<S>() {
            return None;
        }
        let value = slot.cached.get_or_init(|| {
            self.find_node(system)
                .expect("视图槽位对应的系统存在")
                .system
                .snapshot()
        });
        Some((slot.revision, value.downcast_ref::<S>()?))
    }
}
