//! 采石机下挖：只挖天然地表和矿石，别人搭的东西原样留着。
//!
//! 明采段下面是深部（分层和限产规则见 [`mw_mine`]），只取金属矿，井口旁在转的扇风机、
//! 水泵、提升机和井下破碎机决定挖多快。深部默认按房柱法采，留矿柱；身后传送带送来的两样东西改变挖法，
//! 采石机一次只拿一个：
//! - 充填料：连矿柱一起采，每取一块用一份充填料把空位填成石头；
//! - 爆破药包：快一倍，每取一块用一包。明采段每四格丢一格；深部是分段采法，连矿柱一起炸，
//!   每三格丢一格。本版本不分层时深部不能爆破。

use super::run::RunSet;
use super::Conveyor;
use mw_logistics::quarry::{is_deep, offset, DIG_MS};
use mw_mine::{interval_ms, is_pillar, lacking, sublevel_loses, Services};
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
/// 采石机挖不了、但会当矿脉主矿的金属矿；探矿钻认矿根周围是什么时要用。
const ROOT_ONLY: [(&str, &str); 6] = [
    ("base:ore_bauxite", "ore_bauxite"),
    ("base:ore_chromium", "ore_chromium"),
    ("base:ore_uranium", "ore_uranium"),
    ("base:ore_titanium", "ore_titanium"),
    ("base:ore_tungsten", "ore_tungsten"),
    ("base:ore_iridium", "ore_iridium"),
];
/// 矿根方块 `ore_root_0` 起的个数。
const ROOTS: u8 = 12;
/// 刷石机出的物品键。
const COBBLE: &str = "cobble";
/// 充填料与爆破药包的物品键。
const BACKFILL: &str = "backfill";
const CHARGE: &str = "mining_charge";
/// 一次最多跳过几格空气或挖不动的，免得空洞里一口气扫完整列。
const SKIPS: u32 = 25;
/// 设备离井口最远几格。
const REACH: mw_world::Coord = 2;

/// 采石机认得的方块：明采段挖什么、充填段挖什么、回填用什么方块。
#[derive(Default)]
pub(super) struct Ground {
    open: BTreeMap<BlockId, &'static str>,
    pub(super) deep: BTreeMap<BlockId, &'static str>,
    fill: Option<BlockId>,
    /// 各种矿根，只给探矿钻认。
    pub(super) roots: std::collections::BTreeSet<BlockId>,
    /// 批量钻机能钻出金的矿根（远外域铜矿根），只给探矿钻认。
    pub(super) gold_root: Option<BlockId>,
    /// 可能是矿脉主矿的矿石，只给探矿钻认。
    pub(super) veins: BTreeMap<BlockId, &'static str>,
}

impl Ground {
    pub(super) fn bind(registry: &dyn BlockRegistry) -> Self {
        let find = |&(block, item): &(&str, &'static str)| Some((registry.lookup(block)?, item));
        let ores = GROUND.iter().filter(|g| g.0.starts_with("base:ore_"));
        let veins = ores.clone().chain(&DEEP_ONLY).chain(&ROOT_ONLY);
        Self {
            gold_root: registry.lookup("base:ore_root_7"),
            veins: veins.filter_map(find).collect(),
            open: GROUND.iter().filter_map(find).collect(),
            deep: ores.chain(&DEEP_ONLY).filter_map(find).collect(),
            fill: registry.lookup("base:stone"),
            roots: (0..ROOTS)
                .filter_map(|i| registry.lookup(&format!("base:ore_root_{i}")))
                .collect(),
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
            .filter(|(p, _)| !set.makers.contains(p))
            .map(|(&p, c)| (p, c.back(p), is_deep(c.dug)))
            .collect();
        for (pos, back, deep) in hungry {
            // 不分层的版本里充填段用不上药包，不拿。
            let [backfill, charge] = wanted;
            let wanted = [backfill, charge.filter(|_| !(deep && self.simple_mining))];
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
        let services: BTreeMap<BlockPos, Services> = set
            .cells
            .iter()
            .filter(|(_, c)| c.digs)
            .map(|(&p, _)| (p, self.services(set, p)))
            .collect();
        for (&pos, cell) in set.cells.iter_mut().filter(|(_, c)| c.digs) {
            let services = services[&pos];
            if !set.moving.contains(&pos) || cell.slots[0].is_some() {
                set.due.remove(&pos);
                continue;
            }
            let first = now_ms + interval_ms(DIG_MS, cell.dug, services);
            let due = set.due.entry(pos).or_insert(first);
            if now_ms < *due {
                continue;
            }
            if set.makers.contains(&pos) {
                cell.slots[0] = item(COBBLE);
                *due = now_ms + DIG_MS;
                continue;
            }
            let mut blasted = false;
            for _ in 0..SKIPS {
                let index = cell.dug;
                let filled = backfill.is_some() && cell.slots[1] == backfill;
                // 不分层时深部不能爆破：拿着药包就丢掉，好接着拿充填料。
                if self.simple_mining
                    && is_deep(index)
                    && charge.is_some()
                    && cell.slots[1] == charge
                {
                    cell.slots[1] = None;
                }
                let blasting = charge.is_some() && cell.slots[1] == charge;
                if self.simple_mining && is_deep(index) && !filled {
                    break;
                }
                let Some(target) = offset(index).map(|o| pos.offset(o)) else {
                    break;
                };
                let Some(block) = world.block(target) else {
                    break;
                };
                cell.dug += 1;
                if is_deep(index) && !filled && !blasting && is_pillar(index) {
                    continue;
                }
                let table = if is_deep(index) {
                    &self.ground.deep
                } else {
                    &self.ground.open
                };
                let Some(found) = table.get(&block).and_then(|&key| item(key)) else {
                    continue;
                };
                let mut left = AIR;
                if is_deep(index) && filled {
                    let Some(fill) = self.ground.fill else {
                        break;
                    };
                    left = fill;
                    cell.slots[1] = None;
                } else if blasting {
                    cell.slots[1] = None;
                    blasted = true;
                }
                let lost = if is_deep(index) {
                    sublevel_loses(index)
                } else {
                    index % 4 == 3
                };
                if !(blasting && lost) {
                    cell.slots[0] = Some(found);
                }
                edits.push((target, left));
                break;
            }
            let base = if blasted { DIG_MS / 2 } else { DIG_MS };
            *due = now_ms + interval_ms(base, cell.dug, services);
        }
        edits
    }
}

impl Conveyor {
    /// `at` 处采石机现在缺的东西（扇风机、水泵）；不缺、不是采石机或本版本不分层时为 `None`。
    pub fn mine_lack(&self, at: BlockPos) -> Option<(bool, bool)> {
        let set = self.read();
        let cell = set.cells.get(&at).filter(|c| c.digs)?;
        let lack = lacking(cell.dug, self.services(&set, at));
        (lack.0 || lack.1).then_some(lack)
    }

    /// 本版本不分层时当作设备齐全。
    fn services(&self, set: &RunSet, at: BlockPos) -> Services {
        if self.simple_mining {
            return Services {
                fan: true,
                pump: true,
                hoist: true,
                crusher: false,
            };
        }
        driven_near(set, at)
    }
}

/// 井口 `at` 周围两格内、同层或高一层的设备里在转的那些。
fn driven_near(set: &RunSet, at: BlockPos) -> Services {
    let mut found = Services::default();
    for p in &set.driven {
        let [dx, dy, dz] = [p.x - at.x, p.y - at.y, p.z - at.z];
        if dx.abs() > REACH || dz.abs() > REACH || !(0..=1).contains(&dy) {
            continue;
        }
        match set.gear.get(p) {
            Some(0) => found.fan = true,
            Some(1) => found.pump = true,
            Some(2) => found.hoist = true,
            Some(3) => found.crusher = true,
            _ => {}
        }
    }
    found
}
