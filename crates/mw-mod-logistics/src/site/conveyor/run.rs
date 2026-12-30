//! 传送带与机械臂的运行集：接到工厂时钟上，按周期走一步。

use mw_logistics::client::Shared;
use mw_logistics::conveyor::{turned, Cell, Cells, Ports, StepPlan, PERIOD_MS};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::Dropped;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 按（本格，对面格）找存储句柄。
pub(super) type Stores = BTreeMap<(BlockPos, BlockPos), Shared<dyn ItemStore>>;

/// 刷石机正面收不下时依次试的其余方向：下、北、东、南、西、上。顺序固定，结果可复现。
pub(super) const SIDES: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
    [0, 1, 0],
];

#[derive(Default)]
pub(super) struct RunSet {
    pub(super) cells: Cells,
    pub(super) stores: Stores,
    pub(super) moving: BTreeSet<BlockPos>,
    /// `moving` 是按哪份直接带动格子算的；格子、刷石机或矿井设备一变就清掉。
    pub(super) turned_from: Option<BTreeSet<BlockPos>>,
    /// 缓存的周期执行计划，仅在拓扑或 `moving` 变更时重建。
    pub(super) plan: Option<StepPlan>,
    /// 刷石机所在的格子：不靠传动，一直在转。
    pub(super) makers: BTreeSet<BlockPos>,
    /// 矿井设备的位置和种类；不存档，跟着方块走。
    pub(super) gear: BTreeMap<BlockPos, usize>,
    /// 其中传动直接碰到、在转的那些。
    pub(super) driven: BTreeSet<BlockPos>,
    /// 每台采石机下次下挖的时刻；不存档，读档后重新数一个间隔。
    pub(super) due: BTreeMap<BlockPos, u64>,
    /// 上次走到哪个时刻，同一时刻不走两次。
    last_ms: u64,
}

impl RunSet {
    pub(super) fn power(&mut self, direct: &BTreeSet<BlockPos>) {
        // 宿主每拍都报一次；没变就不沿着全部传送带重算。
        if self.turned_from.as_ref() == Some(direct) {
            return;
        }
        self.turned_from = Some(direct.clone());
        self.moving = turned(&self.cells, direct);
        // 在传动算完之后加进来，免得刷石机白白带着旁边的传送带转。
        self.moving.extend(&self.makers);
        self.plan = None;
        let gear = self.gear.keys().filter(|p| direct.contains(p));
        self.driven = gear.copied().collect();
    }

    /// 刷石机手里的圆石交给挨着的容器：先出料口那面，再按 [`SIDES`]。
    /// 出料口前面是传送带时这里交不出去，留给传送带那一步。
    fn unload_makers(&mut self) {
        for &pos in self.makers.intersection(&self.moving) {
            let Some(cell) = self.cells.get_mut(&pos) else {
                continue;
            };
            let Some(item) = cell.slots[0] else {
                continue;
            };
            let ends = std::iter::once(cell.front(pos)).chain(SIDES.map(|s| pos.offset(s)));
            let mut doors = Doors(&self.stores);
            if ends.into_iter().any(|to| doors.give(to, pos, item)) {
                cell.slots[0] = None;
            }
        }
    }

    /// 有货可走，或有在转的机械臂要看看身后。
    fn busy(&self) -> bool {
        self.moving.iter().any(|p| {
            self.cells
                .get(p)
                .is_some_and(|c| c.arm || c.slots.iter().any(Option::is_some))
        })
    }
}

/// 一格拆掉时带上或爪里的货。
pub(super) fn dropped(pos: BlockPos, cell: &Cell) -> Option<Dropped> {
    let items: Vec<(u32, u32)> = cell.slots.iter().flatten().map(|&i| (i, 1)).collect();
    (!items.is_empty()).then(|| Dropped {
        pos,
        items,
        fluids: Vec::new(),
    })
}

struct Doors<'a>(&'a Stores);

impl Ports for Doors<'_> {
    fn give(&mut self, to: BlockPos, from: BlockPos, item: u32) -> bool {
        self.0.get(&(from, to)).is_some_and(|store| {
            let mut store = store.write().unwrap_or_else(|e| e.into_inner());
            store.give(Stack { item, count: 1 }) == 1
        })
    }

    fn take(&mut self, from: BlockPos, to: BlockPos) -> Option<u32> {
        let mut store = self
            .0
            .get(&(to, from))?
            .write()
            .unwrap_or_else(|e| e.into_inner());
        store.take(1, &|_| true).map(|s| s.item)
    }
}

/// 下一个周期边界。
fn next(now_ms: u64) -> u64 {
    (now_ms / PERIOD_MS + 1) * PERIOD_MS
}

pub(super) struct SharedRuns(pub(super) Shared<RunSet>);

impl PowerClient for SharedRuns {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.busy().then(|| next(now_ms))
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        // 只在周期边界走，别的客户端把时间切得多细都一样。
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        let set = &mut *set;
        if now_ms % PERIOD_MS != 0 || now_ms == set.last_ms {
            return;
        }
        set.last_ms = now_ms;
        set.unload_makers();
        let plan = set
            .plan
            .get_or_insert_with(|| StepPlan::new(&set.cells, &set.moving));
        plan.step(&mut set.cells, &mut Doors(&set.stores));
    }
}
