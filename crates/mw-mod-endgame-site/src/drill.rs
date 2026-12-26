//! 批量钻机站点：钻机方块放在矿根正上方即按矿根成分整批出矿，不挖方块。
//!
//! 产出规则在 `mw_oredist::bulk_drill`。每台钻机同时是一台无配方机器（输出缓冲按矿石种类存放）
//! 和一个零容量储能锚点端子，满额拿到电才走时间；矿根下没有登记成分时不申请电。

use crate::drill_unit::{DrillClient, Row};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_oredist::bulk_drill::BulkDrill;
use mw_power::{ChargeMode, Port, Power};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 三档批量钻机的方块名，下标加一即等级。
pub const DRILL_BLOCKS: [&str; 3] = [
    "base:bulk_drill_t1",
    "base:bulk_drill_t2",
    "base:bulk_drill_t3",
];
/// 各档每秒用电（单位），暂定。
pub const DRILL_POWER: [Power; 3] = [200, 1_000, 5_000];
/// 一种矿根的成分：`(矿石物品编号, 权重)`。
pub type Vein = Vec<(u32, u32)>;

const OWNER: &str = "endgame_drill";
const TIER: u8 = 5;

/// 按矿根方块及其世界上下文覆盖矿脉成分；返回 `None` 时回退到静态 `veins` 表。
type VeinPicker = Box<dyn Fn(&World, BlockPos, BlockId) -> Option<Vein> + Send + Sync>;

/// 批量钻机站点。
pub struct DrillSite {
    /// 每档的方块，四个朝向都算。
    blocks: BTreeMap<BlockId, u8>,
    veins: BTreeMap<BlockId, Vein>,
    picker: Option<VeinPicker>,
    /// 钻机位置与等级。
    tracked: BTreeMap<BlockPos, u8>,
    pub(crate) units: DrillClient,
    /// 读档后还没有方块来认领的字节。
    pub(crate) pending: BTreeMap<BlockPos, Vec<u8>>,
}

impl DrillSite {
    /// 把钻机客户端装进工厂。`veins` 按矿根方块给出成分，由宿主从地形表整理。
    pub fn install(
        factory: &mut Factory,
        registry: &dyn BlockRegistry,
        veins: BTreeMap<BlockId, Vein>,
    ) -> Self {
        let units = DrillClient::default();
        let mut blocks = BTreeMap::new();
        for (tier, name) in (1..).zip(DRILL_BLOCKS) {
            let Some(id) = registry.lookup(name) else {
                continue;
            };
            let turns = registry.state(id).map_or(1, |s| s.kind.variants());
            blocks.extend((0..u32::from(turns)).map(|t| (BlockId(id.0 + t), tier)));
        }
        factory.plant.add_client(Box::new(units.clone()));
        Self {
            blocks,
            veins,
            picker: None,
            tracked: BTreeMap::new(),
            units,
            pending: BTreeMap::new(),
        }
    }

    /// 安装按世界上下文选择矿脉的回调，用于区分共用同一 `BlockId` 的矿根（如 `ore_root_8`）。
    pub fn with_vein_picker(
        mut self,
        picker: impl Fn(&World, BlockPos, BlockId) -> Option<Vein> + Send + Sync + 'static,
    ) -> Self {
        self.picker = Some(Box::new(picker));
        self
    }

    /// 某格钻机还没搬走的产出，`(物品编号, 件数)`。位置上没有运转的钻机返回 `None`。
    pub fn held(&self, pos: BlockPos) -> Option<Vec<(u32, u64)>> {
        let rows = self.units.rows();
        rows.get(&pos).map(|r| {
            r.items
                .iter()
                .copied()
                .zip(r.held.iter().copied())
                .collect()
        })
    }

    fn tier_of(&self, block: BlockId) -> Option<u8> {
        self.blocks.get(&block).copied()
    }

    /// 某格钻机此刻有没有在出矿。
    pub fn drilling(&self, pos: BlockPos) -> bool {
        self.units.rows().get(&pos).is_some_and(|r| r.is_drilling())
    }

    /// 喂世界事件：钻机放下且正下方是矿根就开工，拆掉就撤掉。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        if events.is_empty() || self.blocks.is_empty() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => match self.tier_of(new) {
                    Some(t) => {
                        self.tracked.insert(pos, t);
                    }
                    None => {
                        self.tracked.remove(&pos);
                    }
                },
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.tier_of(b).is_some()) =>
                {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if let Some(t) = world.block(p).and_then(|b| self.tier_of(b)) {
                                    self.tracked.insert(p, t);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.refresh(factory, world);
    }

    fn refresh(&mut self, factory: &mut Factory, world: &World) {
        let mut rows = self.units.rows();
        rows.retain(|pos, _| self.tracked.contains_key(pos));
        for (&pos, &tier) in &self.tracked {
            // 下方区块没加载时保持现状；加载到了而不是矿根就停。
            let root = pos.offset([0, -1, 0]);
            let Some(below) = world.block(root) else {
                continue;
            };
            let picked = self.picker.as_ref().and_then(|f| f(world, root, below));
            let Some(vein) = picked.as_ref().or_else(|| self.veins.get(&below)) else {
                rows.remove(&pos);
                continue;
            };
            if rows.contains_key(&pos) {
                continue;
            }
            let weights: Vec<u32> = vein.iter().map(|v| v.1).collect();
            let Some(mut drill) = BulkDrill::new(tier, &weights) else {
                continue;
            };
            let mut held = vec![0; vein.len()];
            if let Some(bytes) = self.pending.remove(&pos) {
                match crate::drill_save::decode(tier, &weights, &bytes) {
                    Some((d, h)) => (drill, held) = (d, h),
                    None => eprintln!("存档里 {pos:?} 的批量钻机读不出，按新建处理"),
                }
            }
            rows.insert(
                pos,
                Row::new(
                    tier,
                    vein.iter().map(|v| v.0).collect(),
                    weights,
                    drill,
                    held,
                    // 端口在每次求解前由客户端换成真的，这里的只是占位。
                    Port {
                        node: 0,
                        tier: TIER,
                        width: 1,
                        seq: 0,
                    },
                ),
            );
        }
        let spec = SiteSpec {
            tier: TIER,
            width: 1,
            priority: 0,
            kind: SiteKind::Store {
                capacity: 0,
                leak: 0,
                charge: ChargeMode::FreeOnly,
            },
        };
        let want: Vec<(BlockPos, SiteSpec)> = rows.keys().map(|&p| (p, spec)).collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (pos, row) in rows.iter_mut() {
            row.index = factory.power.site_store(*pos);
        }
    }

    /// 按 `unserved` 停下缺配套的钻机，配齐的接着钻；进度和攒下的矿都留着。
    pub fn hold(&mut self, unserved: impl Fn(BlockPos) -> bool) {
        for (&pos, row) in self.units.rows().iter_mut() {
            row.unserved = unserved(pos);
        }
    }

    /// 把各格攒下的矿石交给宿主：`put(位置, 物品, 件数)` 返回放进输出缓冲的件数。
    pub fn drain(&mut self, mut put: impl FnMut(BlockPos, u32, u64) -> u64) {
        let mut rows = self.units.rows();
        for (&pos, row) in rows.iter_mut() {
            for (item, held) in row.items.iter().zip(row.held.iter_mut()) {
                if *held > 0 {
                    *held -= put(pos, *item, *held).min(*held);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Registry};

    #[test]
    fn vein_picker_distinguishes_uranium_from_tungsten_on_shared_root() {
        let mut reg = Registry::new();
        let drill_id = reg.register(BlockDef::solid(DRILL_BLOCKS[0], 1)).unwrap();
        let root8 = reg.register(BlockDef::solid("base:ore_root_8", 1)).unwrap();
        let uranium = reg
            .register(BlockDef::solid("base:ore_uranium", 1))
            .unwrap();
        let tungsten = reg
            .register(BlockDef::solid("base:ore_tungsten", 1))
            .unwrap();

        let (item_w, item_u) = (10u32, 20u32);
        let veins = BTreeMap::from([(root8, vec![(item_w, 7), (11, 2), (12, 1)])]);
        let mut factory = Factory::new(mw_machine::Plant::new(
            mw_power::Grid::new(mw_power::GridSpec::default()),
            Box::new(mw_power::FlowAllocator),
        ));
        let mut site =
            DrillSite::install(&mut factory, &reg, veins).with_vein_picker(move |w, root, b| {
                let adj = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]];
                let u = adj
                    .iter()
                    .filter(|&&d| w.block(root.offset(d)) == Some(uranium))
                    .count();
                let t = adj
                    .iter()
                    .filter(|&&d| w.block(root.offset(d)) == Some(tungsten))
                    .count();
                (b == root8 && u > t).then(|| vec![(item_u, 7), (21, 2), (22, 1)])
            });

        let p_u = BlockPos::new(10, 5, 10);
        let p_w = BlockPos::new(20, 5, 10);
        let mut world = World::new();
        world.insert_chunk(p_u.chunk(), mw_world::Chunk::default());
        world.insert_chunk(p_w.chunk(), mw_world::Chunk::default());
        world.set_block(p_u.offset([0, -1, 0]), root8);
        world.set_block(p_u.offset([1, -1, 0]), uranium);
        world.set_block(p_u, drill_id);
        world.set_block(p_w.offset([0, -1, 0]), root8);
        world.set_block(p_w.offset([1, -1, 0]), tungsten);
        world.set_block(p_w, drill_id);

        let events = [
            WorldEvent::BlockChanged {
                pos: p_u,
                old: BlockId(0),
                new: drill_id,
            },
            WorldEvent::BlockChanged {
                pos: p_w,
                old: BlockId(0),
                new: drill_id,
            },
        ];
        site.apply(&mut factory, &world, &events);

        assert_eq!(site.held(p_u), Some(vec![(item_u, 0), (21, 0), (22, 0)]));
        assert_eq!(site.held(p_w), Some(vec![(item_w, 0), (11, 0), (12, 0)]));
    }
}
