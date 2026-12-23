//! 多方块一键搭建：创造模式按清单分帧铺上，生存模式由飞行机成批运料（见 `haul`）。
//!
//! 队列在 `mw-construct`，这里只接本地世界。清单里能右键使用和不可破坏的方块不覆盖，水面直接填掉；
//! 没载入的格子留着，走近后继续。没放完的队列随维度存档，见 `works`。

use crate::game::VoxelGame;
use mw_construct::{BuildPlan, JobId, Queue, Site, Supply};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, Registry, AIR, UNBREAKABLE};

mod haul;

/// 一帧最多处理的格数。
const PER_FRAME: usize = 400;

/// 进行中的一键搭建。
pub(crate) struct Mega {
    pub(crate) queue: Queue,
    pub(crate) job: JobId,
    /// 生存模式供料的工程仓；`None` 是创造模式直接铺。
    pub(crate) depot: Option<[Coord; 3]>,
    /// 上次领货时缺的方块，不存盘。
    missing: Vec<BlockId>,
}

impl Mega {
    pub(crate) fn encode(&self, registry: &dyn BlockRegistry) -> Vec<u8> {
        let mut out = vec![u8::from(self.depot.is_some())];
        let [x, y, z] = self.depot.unwrap_or_default();
        mw_world::put_pos(&mut out, BlockPos::new(x, y, z));
        out.extend(mw_construct::encode(&self.queue, registry));
        out
    }

    pub(crate) fn decode(data: &[u8], registry: &dyn BlockRegistry) -> Option<Self> {
        let (&set, mut data) = data.split_first()?;
        let at = mw_world::take_pos(&mut data).ok()?;
        let depot = (set != 0).then_some([at.x, at.y, at.z]);
        let queue = mw_construct::decode(data, registry).ok()?;
        let job = queue.jobs().next()?;
        let missing = Vec::new();
        Some(Self {
            queue,
            job,
            depot,
            missing,
        })
    }
}

/// 一键搭建要提示玩家的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MegaNotice {
    /// 全部放完。
    Finished,
}

struct Local<'a>(&'a mut VoxelGame);

impl Site for Local<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.block(pos)
    }

    fn replaceable(&self, id: BlockId) -> bool {
        id == AIR
            || self
                .0
                .registry
                .def(id)
                .is_some_and(|d| !d.usable && (d.liquid || d.break_ms != UNBREAKABLE))
    }

    fn place(&mut self, cells: &[(BlockPos, BlockId)]) {
        for &(pos, id) in cells {
            if self.0.set_block(pos, id).is_some() {
                self.0.dim.streamer.mark_interactive(pos);
            }
        }
    }
}

struct Unlimited;

impl Supply for Unlimited {
    fn take(&mut self, _: BlockId, want: u32) -> u32 {
        want
    }
}

impl VoxelGame {
    /// 创造模式：把 `controller` 处缺的格子排进队列直接铺，返回格数。
    /// 同时只搭一座，新的顶掉旧的。
    pub fn megabuild_start(&mut self, controller: BlockPos) -> usize {
        self.megabuild_structure(controller, None, false)
    }

    /// 生存模式：派 `depot` 处的飞行机搭建，材料从工程仓和附近箱子扣。返回格数。
    pub fn megabuild_haul(&mut self, controller: BlockPos, depot: [Coord; 3]) -> usize {
        self.megabuild_structure(controller, Some(depot), false)
    }

    /// 连外面的配套厂房一起搭；设备已经搭好时只搭厂房。`depot` 为空是创造模式直接铺。返回格数。
    pub fn megabuild_hall(&mut self, controller: BlockPos, depot: Option<[Coord; 3]>) -> usize {
        self.megabuild_structure(controller, depot, true)
    }

    fn megabuild_structure(
        &mut self,
        controller: BlockPos,
        depot: Option<[Coord; 3]>,
        hall: bool,
    ) -> usize {
        let cells = self.structure_plan(controller);
        if cells.is_none() && !hall {
            return 0;
        }
        let gaps = cells.iter().flatten().filter(|c| !c.ok);
        let mut plan = BuildPlan::new(gaps.filter_map(|c| Some((c.pos, *c.expected.first()?))));
        if hall {
            let factory = self.dim.simulation.state().factory.as_ref();
            let around = factory.and_then(|f| f.structures.hall_cells(controller, &*self.registry));
            let mut natural = Registry::new();
            if mw_worldgen::Palette::register(&mut natural).is_err() {
                return 0;
            }
            plan = plan.with_hall(
                around.unwrap_or_default(),
                |pos| self.block(pos),
                &*self.registry,
                |name| natural.lookup(name).is_some(),
            );
        }
        self.megabuild_queue(plan, depot)
    }

    /// 把一份清单排进队列，返回格数；顶掉没搭完的上一座。
    pub(crate) fn megabuild_queue(&mut self, plan: BuildPlan, depot: Option<[Coord; 3]>) -> usize {
        let count = plan.cells().len();
        self.megabuild_abort();
        let mut queue = Queue::default();
        self.dim.works.mega = queue.push(plan).map(|job| Mega {
            queue,
            job,
            depot,
            missing: Vec::new(),
        });
        count
    }

    /// 还没放的格数。
    pub fn megabuild_remaining(&self) -> usize {
        self.dim.works.mega.as_ref().map_or(0, |m| {
            m.queue
                .status(m.job)
                .map_or(0, |s| s.total.saturating_sub(s.done))
        })
    }

    /// 每帧铺一批。
    pub fn megabuild_tick(&mut self) -> Option<MegaNotice> {
        let mut mega = self.dim.works.mega.take()?;
        if mega.depot.is_none() {
            mega.queue
                .advance(mega.job, &mut Local(self), &mut Unlimited, PER_FRAME);
        }
        if mega.queue.status(mega.job).is_none() {
            if mega.depot.is_some() {
                self.dim.works.crew.set_standby(false);
            }
            return Some(MegaNotice::Finished);
        }
        self.dim.works.mega = Some(mega);
        None
    }
}
