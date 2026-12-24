//! 成形设备的站点：跟踪控制器、按结构识别结果建立或撤掉设备，并把发电口登记成电网的发电源。

use crate::client::{Outlet, Plant, Plants};
use crate::device::Ids;
use crate::kind::{port_rating, Kind};
use crate::patches::Patches;
use crate::port_blocks::PortBlocks;
use crate::ports::{Ports, Role};
use crate::screens::Screens;
use crate::well::{Magnets, Well};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, MAX_TIER};
use mw_structure::Formed;
use mw_world::glow::Glow;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
mod refresh;

/// 发电口在电网里的优先序号，与燃料发电机一致。
const PRIORITY: u8 = 3;

/// 存档里读回、等结构成形后接手的设备。
pub(crate) struct Saved {
    pub kind: Kind,
    pub bytes: Vec<u8>,
    pub last_ms: u64,
    pub buffered: Vec<u64>,
}

/// 大型发电设备站点。
pub struct PowerPlantSite {
    pub(crate) console: Option<BlockId>,
    pub(crate) screens: Screens,
    pub(crate) plume: Option<BlockId>,
    /// 冷却塔汽口。
    pub(crate) mouths: Patches,
    pub(crate) controllers: BTreeMap<BlockId, (Kind, u8)>,
    pub(crate) port_blocks: PortBlocks,
    pub(crate) tracked: BTreeSet<BlockPos>,
    well: Well,
    magnets: Magnets,
    changed: BTreeSet<BlockPos>,
    /// 部件方块（本名、待机、运转三个编号）到它的三种外观。
    pub(crate) glows: BTreeMap<BlockId, Glow>,
    /// 当前不是本名外观的部件位置：设备不成形了要换回本名。
    pub(crate) dressed: BTreeSet<BlockPos>,
    pub(crate) plants: Plants,
    pub(crate) pending: BTreeMap<BlockPos, Saved>,
}

impl PowerPlantSite {
    /// 把设备客户端装进同一座工厂。`ids` 把稳定键换成宿主里的编号，见 [`Ids::resolve`]。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: Ids) -> Self {
        let plants = Plants {
            ids: std::sync::Arc::new(ids),
            ..Plants::default()
        };
        factory.plant.add_client(Box::new(plants.clone()));
        Self {
            console: blocks.lookup(crate::station::CONSOLE_BLOCK),
            screens: Screens::new(blocks),
            plume: blocks.lookup(crate::spectacle::PLUME_BLOCK),
            mouths: Patches::default(),
            controllers: Kind::lookup(blocks),
            port_blocks: PortBlocks::new(blocks),
            tracked: BTreeSet::new(),
            well: Well::new(blocks),
            magnets: Magnets::new(blocks),
            changed: BTreeSet::new(),
            glows: Kind::glow_parts()
                .iter()
                .filter_map(|n| mw_world::glow::glow_of(blocks, n))
                .flat_map(|g| [(g.base, g), (g.ready, g), (g.lit, g)])
                .collect(),
            dressed: BTreeSet::new(),
            plants,
            pending: BTreeMap::new(),
        }
    }

    /// 这个世界里认得的设备的蓝图 JSON，方块表缺少任一方块的设备不给，旧宿主照常运行。
    pub fn blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
        mw_structure::power_plants::power_plant_blueprints()
            .into_iter()
            .filter(|p| p.blocks.iter().all(|n| blocks.lookup(n).is_some()))
            .map(|p| p.json)
            .collect()
    }

    /// 在结构复检完成后更新设备。`formed` 回答某个控制器位置当前成形的结构。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        if events.is_empty() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    self.changed.insert(pos);
                    if old != new && self.controllers.contains_key(&old) {
                        self.tracked.remove(&pos);
                    }
                    self.observe(pos, new);
                }
                WorldEvent::ChunkLoaded(c) if self.concerns(world, c) => {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if let Some(b) = world.block(p) {
                                    self.observe(p, b);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.screens.regroup();
        self.mouths.regroup();
        self.refresh(factory, world, formed);
        self.changed.clear();
    }
}
