//! 整机缺了一角就整台倒下：从镜像事件里记下方块改动，世界刻末算出要清的格子和要退的整机。
use super::FactoryHost;
use mw_world::{
    body::{Body, Torn},
    BlockId, BlockPos, WorldEvent,
};

/// `(位置, 原方块, 新方块)`。
pub(super) type Change = (BlockPos, BlockId, BlockId);

impl FactoryHost {
    /// 镜像里有没有这一格，没有就是所在区块还没载入。
    pub(in crate::authority) fn knows(&self, at: BlockPos) -> bool {
        mw_world::BlockAccess::block(&self.mirror, at).is_some()
    }

    pub(super) fn note_changes(&mut self, events: &[WorldEvent]) {
        self.changes.extend(events.iter().filter_map(|e| match *e {
            WorldEvent::BlockChanged { pos, old, new } => Some((pos, old, new)),
            _ => None,
        }));
    }

    /// 改动和据此要做的整理。取走后由调用方落地。
    pub(in crate::authority) fn take_torn(
        &mut self,
        body: impl Fn(BlockId) -> Option<Body>,
    ) -> (Vec<Change>, Torn) {
        let changes = std::mem::take(&mut self.changes);
        let torn = mw_world::body::torn(&self.mirror, body, &changes);
        (changes, torn)
    }

    /// 倒掉的整机按 `name` 给出的方块名退一份物品。
    pub(in crate::authority) fn refund_fallen(
        &mut self,
        fallen: &[(BlockPos, BlockId)],
        name: impl Fn(BlockId) -> Option<String>,
    ) {
        for &(pos, block) in fallen {
            let Some(name) = name(block) else { continue };
            let key = name.strip_prefix("base:").unwrap_or(&name);
            if let Some(item) = self.state.industry.items().id(key) {
                self.queue_return(pos, item.0, 1);
            }
        }
    }

    /// 清格子没写成：改动记回来，下一刻重算。
    pub(in crate::authority) fn put_back_changes(&mut self, changes: Vec<Change>) {
        self.changes.extend(changes);
    }
}
