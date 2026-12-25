//! `Tree::grants` 使用的带版本号端口表（每槽 16 字节，免除每步整表清零）。

use crate::{Port, Power};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
struct PortSlot {
    epoch: u32,
    seq: u32,
    left: Power,
}

/// 用版本号免除每步整表清零的端口额度表。
#[derive(Default)]
pub(super) struct StampedPorts {
    epoch: u32,
    first: Vec<PortSlot>,
    other: BTreeMap<(usize, u32), Power>,
}

impl StampedPorts {
    /// 递增版本号开始新一轮记账；仅在首次扩容或 32 位回绕时清零。
    pub(super) fn reset(&mut self, slots: usize) {
        self.epoch = self.epoch.wrapping_add(1);
        if self.first.len() < slots {
            self.first.resize(slots, PortSlot::default());
        }
        if self.epoch == 0 {
            self.first.fill(PortSlot::default());
            self.epoch = 1;
        }
        self.other.clear();
    }

    /// 返回 `(slot, port)` 本轮剩余可用额度。
    pub(super) fn left(&mut self, slot: usize, port: Port) -> &mut Power {
        if let Some(entry) = self.first.get_mut(slot) {
            if entry.epoch != self.epoch {
                *entry = PortSlot {
                    epoch: self.epoch,
                    seq: port.seq,
                    left: port.capacity(),
                };
                return &mut entry.left;
            }
            if entry.seq == port.seq {
                return &mut entry.left;
            }
        }
        self.other
            .entry((port.node, port.seq))
            .or_insert_with(|| port.capacity())
    }
}
