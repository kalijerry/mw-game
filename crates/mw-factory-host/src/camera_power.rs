//! 监控探头从电网取电：贴着线缆的探头在每次电网求解时按视距申请功率。
//!
//! 探头只是负载，不在电网里登记端子，所以不会参与决定这段电网的电压档。每次推进前按当前线缆
//! 布局找到探头旁边的线缆节点，由一个 [`PowerClient`] 申请功率。分到的功率不足就算断电。
//! 推进完一段后把变化喂给站点，断电时记下的是这一段开始前的时刻。

use crate::FactoryState;
use mw_machine::Factory;
use mw_mod_camera::draw_of;
use mw_power::{Grid, LoadReq, Port, Power, PowerClient, MAX_TIER};
use mw_world::BlockPos;
use std::sync::{Arc, Mutex, MutexGuard};

/// 探头端口的序号从这里往下排，与电网里登记的端子序号不重。
const SEQ: u32 = u32::MAX;

/// 一格的六个邻居。
const AROUND: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

#[derive(Clone, Copy)]
struct Load {
    pos: BlockPos,
    demand: Power,
    /// 旁边线缆的节点；没贴线缆为 `None`。
    node: Option<usize>,
    /// 最近一次求解是否分足；还没求解过为 `None`。
    powered: Option<bool>,
}

type Shared = Arc<Mutex<Vec<Load>>>;

fn lock(loads: &Shared) -> MutexGuard<'_, Vec<Load>> {
    loads.lock().unwrap_or_else(|e| e.into_inner())
}

/// 探头用电的登记表。
#[derive(Default)]
pub(crate) struct CameraLoads {
    loads: Shared,
    installed: bool,
    /// 端口序号从 `SEQ` 往下再错开这么多，几份登记表互不重号。
    skip: u32,
    /// 没贴线缆的用电方还认传动：按机器端子自己的节点申请，轴或水车风车带得到就有电。
    /// 这时最多要这么多，一台轴引擎带得起。
    drive_cap: Option<Power>,
}

struct Client {
    loads: Shared,
    skip: u32,
}

impl PowerClient for Client {
    fn refuel(&mut self, _grid: &mut Grid, _now_ms: u64) {}

    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        lock(&self.loads)
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                Some(LoadReq {
                    id: 0,
                    port: Port {
                        node: l.node?,
                        tier: MAX_TIER,
                        width: 1,
                        seq: SEQ - self.skip - i as u32,
                    },
                    min_tier: 0,
                    demand: l.demand,
                })
            })
            .collect()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        None
    }

    fn step(&mut self, _now_ms: u64, granted: &[Power]) {
        let mut loads = lock(&self.loads);
        for (load, &got) in loads.iter_mut().filter(|l| l.node.is_some()).zip(granted) {
            load.powered = Some(got >= load.demand);
        }
    }
}

impl CameraLoads {
    /// 另开一份登记表，端口序号错开 `skip`。
    pub(crate) fn skipping(skip: u32) -> Self {
        Self {
            skip,
            ..Self::default()
        }
    }

    /// 让这份登记表里的用电方也能吃传动轴和水车风车的动力；它们得是机器。
    pub(crate) fn on_drives(mut self, cap: Power) -> Self {
        self.drive_cap = Some(cap);
        self
    }

    /// 已求解过的各位置是否分足。
    pub(crate) fn results(&self) -> Vec<(BlockPos, bool)> {
        lock(&self.loads)
            .iter()
            .filter_map(|l| Some((l.pos, l.powered?)))
            .collect()
    }

    /// 让申请表与现有探头和线缆布局一致。
    pub(crate) fn sync(&mut self, factory: &mut Factory, want: Vec<(BlockPos, Power)>) {
        self.sync_bodies(factory, want, |_| Vec::new());
    }

    /// 同 [`Self::sync`]，用电的是占好几格的整机：`body` 给出主格以外的格子，线缆贴着哪一格都算接上。
    pub(crate) fn sync_bodies(
        &mut self,
        factory: &mut Factory,
        want: Vec<(BlockPos, Power)>,
        body: impl Fn(BlockPos) -> Vec<BlockPos>,
    ) {
        if !self.installed {
            if want.is_empty() {
                return;
            }
            self.installed = true;
            factory.plant.add_client(Box::new(Client {
                loads: self.loads.clone(),
                skip: self.skip,
            }));
        }
        let loads = want
            .into_iter()
            .map(|(pos, demand)| {
                let beside = |cell: BlockPos| {
                    let mut near = AROUND.iter().map(|d| cell.offset(*d));
                    near.find_map(|p| factory.cable_node(p))
                };
                let mut node = beside(pos).or_else(|| body(pos).into_iter().find_map(beside));
                let mut demand = demand;
                if let (None, Some(cap)) = (node, self.drive_cap) {
                    node = factory.terminal_node(pos);
                    demand = demand.min(cap);
                }
                Load {
                    pos,
                    demand,
                    node,
                    // 没贴线缆不会进入求解，直接算没电。
                    powered: node.is_none().then_some(false),
                }
            })
            .collect();
        *lock(&self.loads) = loads;
    }
}
impl FactoryState {
    /// 放下、拆掉或改视距之后，推进前把用电口对齐。
    pub(crate) fn sync_camera_loads(&mut self) {
        if self.sites.as_ref().is_none_or(crate::SiteHost::is_idle) {
            return;
        }
        let want = self
            .cameras()
            .into_iter()
            .map(|(p, v)| (p, draw_of(v.range)))
            .collect();
        self.camera_loads
            .sync(&mut self.industry.shop.factory, want);
    }

    /// 把本段求解结果喂给站点；`before` 是本段开始前的游戏时间。
    pub(crate) fn apply_camera_power(&mut self, before: u64) -> Result<(), String> {
        if self.sites.as_ref().is_none_or(crate::SiteHost::is_idle) {
            return Ok(());
        }
        let results = self.camera_loads.results();
        for (pos, on) in results {
            let Some(view) = self.camera_at(pos) else {
                continue;
            };
            if view.powered != on {
                let now = self.sites.as_ref().map_or(before, |s| s.now_ms());
                let at = if on { now } else { before.max(view.last_on_ms) };
                self.set_camera_power(pos, on, at)?;
            }
        }
        Ok(())
    }
}
