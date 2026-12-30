//! 按容器和货物跟踪在途预留量的配额表。

use crate::maintain_request;
use std::collections::BTreeMap;

/// One outstanding count per (container, item). All updates take &mut self
/// so the check and reservation cannot be interleaved by another dispatch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Quota {
    pending: BTreeMap<(u32, u32), u32>,
}
impl Quota {
    /// 返回指定容器与货物的当前已预留数量。
    pub fn committed(&self, container: u32, item: u32) -> u32 {
        self.pending.get(&(container, item)).copied().unwrap_or(0)
    }
    /// 判断在 `limit` 上限与 `stock` 现货下是否还能预留 `packet` 数量。
    pub fn fits(&self, container: u32, item: u32, limit: u32, stock: u32, packet: u32) -> bool {
        packet > 0 && maintain_request(limit, stock, self.committed(container, item)) >= packet
    }
    /// 在满足上限且 `packet > 0` 时增加预留量，成功返回 `true`。
    pub fn reserve(
        &mut self,
        container: u32,
        item: u32,
        limit: u32,
        stock: u32,
        packet: u32,
    ) -> bool {
        if !self.fits(container, item, limit, stock, packet) {
            return false;
        }
        *self.pending.entry((container, item)).or_default() += packet;
        true
    }
    /// 释放指定容器与货物的 `packet` 预留量，不足或为 `0` 时返回 `false`。
    pub fn release(&mut self, container: u32, item: u32, packet: u32) -> bool {
        let key = (container, item);
        let Some(value) = self.pending.get_mut(&key) else {
            return false;
        };
        if packet == 0 || *value < packet {
            return false;
        }
        *value -= packet;
        if *value == 0 {
            self.pending.remove(&key);
        }
        true
    }
}
