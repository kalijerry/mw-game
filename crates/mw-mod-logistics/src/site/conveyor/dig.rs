//! 采石机下挖：只挖天然地表和矿石，别人搭的东西原样留着。
//!
//! 身后传送带送来的两样东西改变挖法，采石机一次只拿一个：
//! - 充填料：能往下挖进充填段，那里只取金属矿，每取一块用一份充填料把空位填成石头；
//! - 爆破药包：明采段快一倍，每取一块用一包，每四格有一格的矿石被炸碎收不回来。

use super::Conveyor;
use mw_logistics::quarry::{is_deep, offset, DIG_MS};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, AIR};
use std::collections::BTreeMap;

/// （方块名，挖出的物品键）。石头挖出圆石，与手挖一致。
const GROUND: [(&str, &str); 14] = [
    ("base:stone", "cobble"),
    ("base:deep_stone", "deep_stone"),
    ("base:limestone", "limestone"),
    ("base:dirt", "dirt"),
    ("base:grass", "dirt"),
    ("base:sand", "sand"),
    ("base:gravel", "gravel"),
    ("base:ore_coal", "coal"),
    ("base:ore_copper", "copper_ore"),
    ("base:ore_iron", "iron_ore"),
    ("base:ore_tin", "tin_ore"),
    ("base:ore_zinc", "zinc_ore"),
    ("base:ore_nickel", "nickel_ore"),
    ("base:ore_quartz", "quartz"),
];
/// 只在充填段才挖的矿，和上表里的矿石一起构成充填段能取的全部。
const DEEP_ONLY: [(&str, &str); 3] = [
    ("base:ore_lead", "ore_lead"),
    ("base:ore_silver", "ore_silver"),
    ("base:ore_gold", "ore_gold"),
];
/// 充填料与爆破药包的物品键。
const BACKFILL: &str = "backfill";
const CHARGE: &str = "mining_charge";
/// 一次最多跳过几格空气或挖不动的，免得空洞里一口气扫完整列。
const SKIPS: u32 = 25;

/// 采石机认得的方块：明采段挖什么、充填段挖什么、回填用什么方块。
#[derive(Default)]
pub(super) struct Ground {
    open: BTreeMap<BlockId, &'static str>,
    deep: BTreeMap<BlockId, &'static str>,
    fill: Option<BlockId>,
}

impl Ground {
    pub(super) fn bind(registry: &dyn BlockRegistry) -> Self {
        let find = |&(block, item): &(&str, &'static str)| Some((registry.lookup(block)?, item));
        let ores = GROUND.iter().filter(|g| g.0.starts_with("base:ore_"));
        Self {
            open: GROUND.iter().filter_map(find).collect(),
            deep: ores.chain(&DEEP_ONLY).filter_map(find).collect(),
            fill: registry.lookup("base:stone"),
        }
    }
}

impl Conveyor {
    /// 手里没有料的采石机从身后那格传送带上拿一份。
    fn supply_quarries(&mut self, wanted: [Option<u32>; 2]) {
        let mut set = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let hungry: Vec<(BlockPos, BlockPos, bool)> = set
            .cells
            .iter()
            .filter(|(p, c)| c.digs && c.slots[1].is_none() && set.moving.contains(p))
            .map(|(&p, c)| (p, c.back(p), is_deep(c.dug)))
            .collect();
        for (pos, back, deep) in hungry {
            // 充填段用不上药包，不拿。
            let [backfill, charge] = wanted;
            let wanted = [backfill, charge.filter(|_| !deep)];
            let Some(belt) = set.cells.get_mut(&back).filter(|c| !c.arm) else {
                continue;
            };
            let slot = (0..2)
                .rev()
                .find(|&i| belt.slots[i].is_some() && wanted.contains(&belt.slots[i]));
            let Some(item) = slot.and_then(|i| belt.slots[i].take()) else {
                continue;
            };
            if let Some(quarry) = set.cells.get_mut(&pos) {
                quarry.slots[1] = Some(item);
            }
        }
    }

    /// 到点的采石机各挖一格：货进它手里，返回要改写的格子。手里还有货就等着；
    /// 要挖的区块没载入就停在那一格。
    pub fn dig(
        &mut self,
        world: &World,
        now_ms: u64,
        item: impl Fn(&str) -> Option<u32>,
    ) -> Vec<(BlockPos, BlockId)> {
        let (backfill, charge) = (item(BACKFILL), item(CHARGE));
        self.supply_quarries([backfill, charge]);
        let mut edits = Vec::new();
        let mut set = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let set = &mut *set;
        for (&pos, cell) in set.cells.iter_mut().filter(|(_, c)| c.digs) {
            if !set.moving.contains(&pos) || cell.slots[0].is_some() {
                set.due.remove(&pos);
                continue;
            }
            let due = set.due.entry(pos).or_insert(now_ms + DIG_MS);
            if now_ms < *due {
                continue;
            }
            let mut blasted = false;
            for _ in 0..SKIPS {
                let index = cell.dug;
                let filled = backfill.is_some() && cell.slots[1] == backfill;
                let blasting = charge.is_some() && cell.slots[1] == charge;
                if is_deep(index) && !filled {
                    // 充填段不能爆破：拿着药包就丢掉，好接着拿充填料。
                    if blasting {
                        cell.slots[1] = None;
                    }
                    break;
                }
                let Some(target) = offset(index).map(|o| pos.offset(o)) else {
                    break;
                };
                let Some(block) = world.block(target) else {
                    break;
                };
                cell.dug += 1;
                let table = if is_deep(index) {
                    &self.ground.deep
                } else {
                    &self.ground.open
                };
                let Some(found) = table.get(&block).and_then(|&key| item(key)) else {
                    continue;
                };
                let mut left = AIR;
                if is_deep(index) {
                    let Some(fill) = self.ground.fill else {
                        break;
                    };
                    left = fill;
                    cell.slots[1] = None;
                } else if blasting {
                    cell.slots[1] = None;
                    blasted = true;
                }
                // 爆破每四格炸碎一格。
                if !(blasting && index % 4 == 3) {
                    cell.slots[0] = Some(found);
                }
                edits.push((target, left));
                break;
            }
            *due = now_ms + if blasted { DIG_MS / 2 } else { DIG_MS };
        }
        edits
    }
}
