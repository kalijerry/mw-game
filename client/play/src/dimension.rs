//! 维度实例表：宿主按维度各持有一份地形流、玩法状态、物理（流体、下落与支撑）与生物。
//!
//! 对应 `docs/design/foundation/dimensions.md` 第 9 节第 5 步。坐标仍是三维，不带维度；
//! 同一坐标在不同维度互不影响，靠“每个维度一个独立实例”隔离。玩家、背包、存档目录、
//! 注册表、时钟与环境不属于实例，仍由宿主持有。
//!
//! 活动实例直接放在宿主的字段里，借用拆分与单维度时代一致；其余实例停放在表中，
//! [`DimensionTable::switch_to`] 只交换两者，不重建任何东西。

use crate::actors::ActorsState;
use crate::host::Host;
use crate::physics_host::Physics;
use mw_stream::ChunkStreamer;
use mw_world::ChunkPos;
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use std::collections::{BTreeMap, BTreeSet};

/// 一个维度的全部按坐标索引的运行时状态。
pub struct DimensionInstance {
    pub(crate) dim_id: String,
    pub(crate) streamer: ChunkStreamer,
    /// 按列查地区降水种类。
    pub(crate) precipitation: crate::precipitation::Lookup,
    /// 按列查气候带；远程局不建本地模拟，给默认档。
    #[cfg_attr(not(feature = "factory"), allow(dead_code))]
    pub(crate) bands: crate::precipitation::Bands,
    /// 单机为本地模拟；远程局只保留界面可读的目录，不建本地模拟循环。
    pub(crate) simulation: Host,
    pub(crate) physics: Physics,
    pub(crate) actors: ActorsState,
    /// 箱子域的页账本。
    pub(crate) chest_pages: mw_save::paged::PageLedger,
    /// 区域建造器的撤销记录与剩余电量，远程局为空。
    pub(crate) area: mw_packs::area::AreaTool,
    /// 砂床与手艺簿，远程局为空。
    pub(crate) casting: mw_casting::Beds,
    /// 单机抛出去还没收回的鱼竿，随本维度存档。
    pub(crate) cast: Option<crate::bucket_use::fishing::Cast>,
    pub(crate) village: mw_village::VillageState,
    /// 远行舱在本维度这一端的位置，远程局为空。
    pub(crate) voyage: mw_voyage::station::Station,
    /// 信号电路，远程局为空。
    pub(crate) circuit: crate::circuit::Circuits,
    /// 附着空间（大环等），远程局为空。
    pub(crate) spaces: crate::spaces::SpaceHost,
    /// 没做完的工程，远程局为空。
    pub(crate) works: crate::works::Works,
    /// 有立体造型的机器，画面用。
    pub(crate) rigs: crate::rig_stands::RigStands,
    /// 载具和大环上的，位置记成口袋坐标。
    pub(crate) deck_rigs: crate::rig_stands::RigStands,
    pub(crate) tickets: crate::load_tickets::PlayTickets,
    /// 指挥视角的切面。
    pub(crate) cut: crate::cutaway::Cut,
    /// 外部强制加载区块集合（由加载票区块与 `set_forced_sim_chunks` 外部叠加项求并）。
    pub(crate) forced_sim_chunks: BTreeSet<ChunkPos>,
    /// 经 `set_forced_sim_chunks` 手动叠加的区块集合（不随加载票同步被覆盖）。
    pub(crate) manual_forced_sim_chunks: BTreeSet<ChunkPos>,
}

/// 维度实例表：一个活动标识加若干停放实例。活动实例本体在宿主字段里。
pub struct DimensionTable {
    active: DimensionId,
    parked: BTreeMap<DimensionId, DimensionInstance>,
    /// 额外维度的定义，按创建顺序，即写进存档维度表的顺序。
    defs: Vec<DimensionDef>,
    /// 造额外维度的材料；测试里直接登记实例的表没有它。
    /// 换维的登记表、各维度的上次位置、落点搜索与待移除网格。
    pub(crate) travel: crate::dimension_travel::Travel,
}

impl DimensionTable {
    /// 只含主维度的表。
    pub(crate) fn new() -> Self {
        Self {
            active: DimensionId::main(),
            parked: BTreeMap::new(),
            defs: Vec::new(),
            travel: Default::default(),
        }
    }

    /// 额外维度的定义，按创建顺序。
    pub fn defs(&self) -> &[DimensionDef] {
        &self.defs
    }

    /// 是否有停放实例。
    pub(crate) fn has_parked(&self) -> bool {
        !self.parked.is_empty()
    }

    /// 全部停放实例，按标识排序。
    pub(crate) fn parked_mut(
        &mut self,
    ) -> impl Iterator<Item = (&DimensionId, &mut DimensionInstance)> {
        self.parked.iter_mut()
    }

    /// 当前活动维度。
    pub fn active(&self) -> &DimensionId {
        &self.active
    }

    /// 活动维度的存档命名空间：主维度是 `None`，额外维度是 `FileSlug`。
    pub(crate) fn scope_slug(&self) -> Option<String> {
        (!self.active.is_main()).then(|| self.active.file_slug())
    }

    /// 全部维度（活动加停放），按标识排序。
    pub fn ids(&self) -> Vec<DimensionId> {
        let mut ids: Vec<_> = self.parked.keys().cloned().collect();
        ids.push(self.active.clone());
        ids.sort();
        ids
    }

    /// 联机时权威端决定玩家所在的维度，本端只有一个实例可换：只改活动标识，让随活动维度
    /// 切换的叠加层数据（小地图缓存、路标）跟着换。
    pub(crate) fn relabel_active(&mut self, id: DimensionId) {
        self.active = id;
    }

    /// 表里是否有该维度。
    pub fn contains(&self, id: &DimensionId) -> bool {
        *id == self.active || self.parked.contains_key(id)
    }

    /// 把 `live`（当前活动实例）换成 `id` 的停放实例，原活动实例停放。
    pub(crate) fn switch_to(
        &mut self,
        id: &DimensionId,
        live: &mut DimensionInstance,
    ) -> Result<(), String> {
        if *id == self.active {
            return Ok(());
        }
        let Some(mut next) = self.parked.remove(id) else {
            return Err(format!("没有这个维度：{}", id.as_str()));
        };
        std::mem::swap(live, &mut next);
        let prev = std::mem::replace(&mut self.active, id.clone());
        self.parked.insert(prev, next);
        Ok(())
    }
}
