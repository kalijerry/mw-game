//! 储能塔信号口：装在塔核心同一层、四周两格以内，把塔的存量占比换成 0 到 15 的信号。

use crate::vault::{TowerStatus, VaultSite};
use mw_machine::Factory;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeSet;

/// 储能塔信号口方块。
pub const VAULT_SIGNAL_PORT: &str = "base:vault_signal_port";
/// 信号口离塔核心最多几格，只在核心那一层找。
const REACH: i32 = 2;
/// 满塔时的信号强度。
const FULL: u64 = 15;

/// 全部储能塔信号口的位置。位置由区块载入和方块变化认出，不用存档。
pub struct VaultSignals {
    block: Option<BlockId>,
    at: BTreeSet<BlockPos>,
}

impl VaultSignals {
    /// 按方块名解析；方块表里没有信号口时不起作用。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            block: blocks.lookup(VAULT_SIGNAL_PORT),
            at: BTreeSet::new(),
        }
    }

    /// 喂世界事件。
    pub fn apply(&mut self, world: &dyn BlockAccess, events: &[WorldEvent]) {
        let Some(port) = self.block else { return };
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    if new == port {
                        self.at.insert(pos);
                    } else {
                        self.at.remove(&pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) if mw_world::chunk_may_have(world, c, |b| b == port) => {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if world.block(p) == Some(port) {
                                    self.at.insert(p);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// 每个信号口此刻的强度。旁边没有运转中的塔时是 0。
    pub fn levels<'a>(
        &'a self,
        towers: &'a VaultSite,
        factory: &'a Factory,
    ) -> impl Iterator<Item = (BlockPos, u8)> + 'a {
        self.at
            .iter()
            .map(move |&pos| (pos, level(pos, towers, factory)))
    }
}

fn level(pos: BlockPos, towers: &VaultSite, factory: &Factory) -> u8 {
    let near = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| [x, 0, z]));
    let found = near
        .filter_map(|by| towers.reading(factory, pos.offset(by)))
        .find(|t| t.status == TowerStatus::Active);
    found.map_or(0, |t| scaled(t.stored, t.capacity))
}

/// 存量占容量的 0 到 15；满了才到 15。
fn scaled(stored: u64, capacity: u64) -> u8 {
    let part = u128::from(stored.min(capacity)) * u128::from(FULL) / u128::from(capacity.max(1));
    u8::try_from(part).unwrap_or(FULL as u8)
}

#[cfg(test)]
mod tests {
    use super::scaled;

    #[test]
    fn only_a_full_tower_reads_fifteen() {
        let read = [0, 6, 7, 50, 99, 100, 120].map(|n| scaled(n, 100));
        assert_eq!(read, [0, 0, 1, 7, 14, 15, 15]);
        assert_eq!(scaled(5, 0), 0);
    }
}
