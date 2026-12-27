//! 盘架里一张盘的两项设置：优先级和指定种类。设置记在盘上，取下来带着走。
//!
//! 存入先进优先级高的盘，取出先取优先级低的盘（见 `mw_vault::vault`），所以低优先级的盘
//! 适合当溢出盘。指定了种类的盘不再收别的东西，也就不会被零碎物品占掉种类位。

use crate::VaultNet;
use mw_world::BlockPos;

/// 右键依次换的几档优先级。
pub const PRIORITY_STEPS: [i8; 4] = [0, 1, 2, -1];

impl VaultNet {
    pub(super) fn cycle_priority(&mut self, pos: BlockPos, bay: usize) -> bool {
        self.racks().configure(pos, bay, |disk| {
            let at = PRIORITY_STEPS.iter().position(|&p| p == disk.priority);
            disk.priority = PRIORITY_STEPS[at.map_or(0, |i| (i + 1) % PRIORITY_STEPS.len())];
        })
    }

    pub(super) fn toggle_partition(&mut self, pos: BlockPos, bay: usize) -> bool {
        let racks = self.racks();
        let free = racks
            .disk(pos, bay)
            .is_some_and(|d| d.whitelist.is_none() && d.used() == 0);
        !free
            && racks.configure(pos, bay, |disk| {
                disk.whitelist = match disk.whitelist {
                    Some(_) => None,
                    None => Some(disk.contents().map(|(k, _)| k).collect()),
                };
            })
    }
}
