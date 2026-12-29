//! 站点：跟踪水位计，按扫描结果登记或撤掉机组端子。

use super::client::{Row, Rows, WATER_PER_UNIT};
use super::scan::Blocks;
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{rated_power, SourceKind};
use mw_river::Reservoir;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 在电网端子里的名字。
const OWNER: &str = "river";
const PRIORITY: u8 = 2;
const TIER: u8 = 2;
/// 每个水格的库容。
const WATER_PER_CELL: u64 = 100;
/// 满水位时每份水发的电。
const POWER_FULL: u64 = 4;

/// 一座站的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiverReadout {
    /// 现有水量。
    pub water: u64,
    /// 库容。
    pub capacity: u64,
    /// 在运机组数。
    pub turbines: u32,
}

/// 水位读数的共享句柄：只读，给拿不到站点本身的使用处理者。
#[derive(Clone, Default)]
pub struct RiverGauges(Rows);

impl RiverGauges {
    /// 水位计位置上的读数。
    pub fn readout(&self, gauge: BlockPos) -> Option<RiverReadout> {
        let book = self.0 .0.read().unwrap_or_else(|e| e.into_inner());
        book.rows.get(&gauge).map(|r| RiverReadout {
            water: r.dam.water,
            capacity: r.dam.capacity,
            turbines: r.turbines.len() as u32,
        })
    }
}

/// 全部河坝水电站。
pub struct RiverSite {
    pub(super) blocks: Blocks,
    tracked: BTreeSet<BlockPos>,
    pub(super) rows: Rows,
}

/// 新库从半满开始。
pub(super) fn empty_dam() -> Reservoir {
    Reservoir {
        capacity: 0,
        water: 0,
        silt: 0,
        silt_rem: 0,
        eco_per_s: 0,
        turbine_per_s: 0,
        power_full: POWER_FULL,
    }
}

impl RiverSite {
    /// 解析方块并把电网客户端装进工厂。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry) -> Self {
        let rows = Rows::default();
        factory.plant.add_client(Box::new(rows.clone()));
        Self {
            blocks: Blocks::new(blocks),
            tracked: BTreeSet::new(),
            rows,
        }
    }

    /// 河坝水电站登记为电网端子的机组方块（接电缆）。
    pub fn terminal_blocks(blocks: &dyn BlockRegistry) -> Vec<BlockId> {
        Blocks::new(blocks).turbine_blocks()
    }

    fn observe(&mut self, world: &World, pos: BlockPos) {
        if self.blocks.gauge.is_some() && world.block(pos) == self.blocks.gauge {
            self.tracked.insert(pos);
        }
    }

    /// 在世界事件之后更新，参数含义同 [`crate::PumpedSite::apply`]。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &World,
        device_events: &[WorldEvent],
        events: &[WorldEvent],
    ) {
        for event in device_events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } => self.observe(world, pos),
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| Some(b) == self.blocks.gauge) =>
                {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                self.observe(world, c.origin().offset([x, y, z]));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        let relevant = events.iter().any(|e| match *e {
            WorldEvent::BlockChanged { old, new, .. } => {
                old != new && (self.blocks.matters(old) || self.blocks.matters(new))
            }
            _ => true,
        });
        if relevant && !self.tracked.is_empty() {
            self.refresh(factory, world);
        }
    }

    fn refresh(&mut self, factory: &mut Factory, world: &World) {
        let gauge = self.blocks.gauge;
        let mut next = BTreeMap::new();
        let mut want = Vec::new();
        let spec = SiteSpec {
            tier: TIER,
            width: 1,
            priority: PRIORITY,
            kind: SiteKind::Source {
                kind: SourceKind::Fuel,
                max_output: rated_power(TIER),
            },
        };
        let mut claimed = BTreeSet::new();
        for &at in &self.tracked {
            if world.block(at) != gauge {
                continue;
            }
            let units: Vec<BlockPos> = self
                .blocks
                .turbines(world, at)
                .into_iter()
                .filter(|&p| claimed.insert(p))
                .collect();
            let Some(cells) = self.blocks.water_cells(world, at) else {
                continue;
            };
            want.extend(units.iter().map(|&p| (p, spec)));
            next.insert(at, (cells, units));
        }
        // 区块卸下时仍记着；换成别的方块才不再跟踪。
        self.tracked
            .retain(|&p| world.block(p).is_none_or(|b| Some(b) == gauge));
        factory.set_site_terminals_for(OWNER, &want);
        let mut book = self.rows.0.write().unwrap_or_else(|e| e.into_inner());
        book.rows.retain(|p, _| self.tracked.contains(p));
        for row in book.rows.values_mut() {
            row.turbines.clear();
        }
        for (at, (cells, units)) in next {
            let capacity = cells * WATER_PER_CELL;
            let row = book.rows.entry(at).or_insert_with(|| Row {
                dam: Reservoir {
                    water: capacity / 2,
                    ..empty_dam()
                },
                mean: 0,
                turbines: Vec::new(),
            });
            row.mean = cells / 4 + 1;
            row.dam.capacity = capacity;
            row.dam.water = row.dam.water.min(capacity);
            row.dam.eco_per_s = cells / 16 + 1;
            row.dam.turbine_per_s = units.len() as u64 * WATER_PER_UNIT;
            row.turbines = units
                .iter()
                .filter_map(|&p| factory.power.site_source(p))
                .map(|i| (i, TIER))
                .collect();
        }
    }

    /// 水位读数句柄。
    pub fn gauges(&self) -> RiverGauges {
        RiverGauges(self.rows.clone())
    }

    /// 水位计位置上的读数。
    pub fn readout(&self, gauge: BlockPos) -> Option<RiverReadout> {
        self.gauges().readout(gauge)
    }
}
