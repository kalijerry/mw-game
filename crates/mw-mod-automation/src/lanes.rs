//! 全部调度台共看的一张有向运输图，以及按物品和包量缓存的路线。
//!
//! 线路的增减才重建图。余量变化先换算成“这条线装不装得下一包”，结果没变就沿用上次的路线。
//! 缓存只由传入的线路与余量推出，不进存档，丢掉后重算得到同样的结果。
use crate::{live::Binding, Route};
use mw_pathfind::{search, Cell, Graph, Tree};
use std::collections::BTreeMap;

/// 一条有向运输线的固定部分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lane {
    /// 起点箱。
    pub from: Cell,
    /// 终点箱。
    pub to: Cell,
    /// 所有管段的服务时长，毫秒。
    pub ms: u32,
}

// 每个箱子和每条运输线独立编号，允许平行线和单向环路。箱子是 [编号, 0, 0]，线路是 [下标, 1, 0]。
// 图的节点费用必须为正。把线路的 1ms 移给其目标箱，起点的 1ms 在读数中扣回。
#[derive(Default)]
struct Links {
    lanes: Vec<Lane>,
    ids: BTreeMap<Cell, usize>,
    cells: Vec<Cell>,
    /// 每个箱子的出线，按线路顺序。同样快的路线取靠前的线路。
    out: Vec<Vec<Cell>>,
    /// 每条线路的终点箱。
    ends: Vec<Cell>,
}

impl Links {
    fn build(lanes: Vec<Lane>) -> Self {
        let mut links = Self::default();
        for (i, lane) in lanes.iter().enumerate() {
            let (from, to) = (links.terminal(lane.from), links.terminal(lane.to));
            links.ends.push([to as i32, 0, 0]);
            // 不足 2ms 的线路分不出正的费用，不参与寻路。
            if lane.ms >= 2 {
                links.out[from].push([i as i32, 1, 0]);
            }
        }
        links.lanes = lanes;
        links
    }
    fn terminal(&mut self, at: Cell) -> usize {
        let next = self.cells.len();
        let id = *self.ids.entry(at).or_insert(next);
        if id == next {
            self.cells.push(at);
            self.out.push(Vec::new());
        }
        id
    }
}

/// `fits` 为空表示不看余量，只看连没连上。
struct View<'a> {
    links: &'a Links,
    fits: Option<&'a [bool]>,
}
impl Graph for View<'_> {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        let i = c[0] as usize;
        if c[1] == 0 {
            out.extend_from_slice(&self.links.out[i]);
        } else {
            out.push(self.links.ends[i]);
        }
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        Some(if c[1] == 0 {
            1
        } else {
            self.links.lanes[c[0] as usize].ms - 1
        })
    }
    fn packet(&self, c: Cell) -> u32 {
        let fits = c[1] == 0 || self.fits.is_none_or(|f| f[c[0] as usize]);
        if fits {
            u32::MAX
        } else {
            0
        }
    }
}

type Ends = (Cell, Cell);

/// 一种物品、一个包量下各线路装不装得下，以及由此得出的路线。
struct Cargo {
    round: u64,
    fits: Vec<bool>,
    routes: BTreeMap<Ends, Route>,
}

/// 共用的运输图。每次物流状态变化后先 [`Lanes::refresh`]，再让各调度台查询。
#[derive(Default)]
pub struct Lanes {
    revision: Option<u64>,
    round: u64,
    links: Links,
    linked: BTreeMap<Ends, bool>,
    cargo: BTreeMap<(u32, u32), Cargo>,
}

impl Lanes {
    /// 换成物流在 `revision` 时的线路。修订号没变时不读 `lanes`；线路没变时保留图。
    pub fn refresh(&mut self, revision: u64, lanes: impl IntoIterator<Item = Lane>) {
        if self.revision.replace(revision) == Some(revision) {
            return;
        }
        // 上一轮没人查过的物品不再留着。
        let last = self.round;
        self.cargo.retain(|_, c| c.round == last);
        self.round += 1;
        let mut same = 0;
        let mut lanes = lanes.into_iter().peekable();
        while lanes.peek().is_some() && lanes.peek() == self.links.lanes.get(same) {
            lanes.next();
            same += 1;
        }
        if lanes.peek().is_none() && same == self.links.lanes.len() {
            return;
        }
        let mut all = self.links.lanes[..same].to_vec();
        all.extend(lanes);
        self.links = Links::build(all);
        self.linked.clear();
        self.cargo.clear();
    }

    /// `binding` 的当前路线。`room` 按线路下标给出该物品此刻能放进的数量。
    pub(crate) fn route(&mut self, binding: &Binding, room: impl Fn(usize) -> u32) -> &Route {
        let (links, packet) = (&self.links, binding.packet);
        let cargo = self
            .cargo
            .entry((binding.item, packet))
            .or_insert_with(|| Cargo {
                round: 0,
                fits: Vec::new(),
                routes: BTreeMap::new(),
            });
        if cargo.round != self.round {
            cargo.round = self.round;
            let mut changed = cargo.fits.len() != links.lanes.len();
            cargo.fits.resize(links.lanes.len(), false);
            for (i, fit) in cargo.fits.iter_mut().enumerate() {
                let now = room(i) >= packet;
                changed |= std::mem::replace(fit, now) != now;
            }
            if changed {
                cargo.routes.clear();
            }
        }
        let (ends, linked) = ((binding.from, binding.to), &mut self.linked);
        let fits = &cargo.fits;
        cargo.routes.entry(ends).or_insert_with(|| {
            let (Some(&from), Some(&to)) = (links.ids.get(&ends.0), links.ids.get(&ends.1)) else {
                return Route::Unreachable;
            };
            let (from, to) = ([from as i32, 0, 0], [to as i32, 0, 0]);
            let find = |fits| -> Tree { search(&View { links, fits }, from, packet) };
            let tree = find(Some(fits));
            if let (Some(ms), Some(path)) = (tree.time(to), tree.path(to)) {
                let chests = path.into_iter().filter(|c| c[1] == 0);
                return Route::Ready {
                    path: chests.map(|c| links.cells[c[0] as usize]).collect(),
                    travel_ms: ms - 1,
                };
            }
            if *linked
                .entry(ends)
                .or_insert_with(|| find(None).time(to).is_some())
            {
                Route::Blocked
            } else {
                Route::Unreachable
            }
        })
    }
}
