//! 堆垛机的一趟：在起点取货或空车出发，到货架格放下或拿起，再开回来。

use crate::bay::{add, total, Bay, Bays, Spot, CELL, DOCK, PALLET};
use crate::{Pos, TICK_MS};

/// 沿巷道走一格要多久（毫秒，暂定）。
pub const STEP_MS: u64 = 200;
/// 升降一层要多久（毫秒，暂定）。
pub const LEVEL_MS: u64 = 400;
/// 一趟里叉取放下合计多久（毫秒，暂定）。
pub const HANDLE_MS: u64 = 800;

/// 走到一个货位的单程时间：行走和升降同时进行，再加一半叉取时间。
pub fn travel_ms(spot: Spot) -> u64 {
    let along = u64::from(spot.along) * STEP_MS;
    let up = u64::from(spot.up) * LEVEL_MS;
    along.max(up) + HANDLE_MS / 2
}

/// 堆垛机在做什么。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Job {
    #[default]
    Idle,
    /// 去 `cell` 放货（`back` 时已经在回程）。
    Store { cell: Pos, back: bool },
    /// 去 `cell` 取货。
    Fetch { cell: Pos, back: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Crane {
    pub job: Job,
    /// 叉上的货。
    pub load: Option<(u32, u64)>,
    /// 这一程的目的地、总时长和剩余时长。
    pub spot: Spot,
    pub total: u64,
    pub left: u64,
}

/// 堆垛机此刻在哪，画面用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraneAt {
    /// 这一程通向的货位。
    pub spot: Spot,
    /// 回程还是去程。
    pub back: bool,
    /// 这一程的总时长。
    pub total_ms: u64,
    /// 还剩多久；不在走时为 0。
    pub left_ms: u64,
    /// 正在走（有电、有活）。
    pub moving: bool,
    /// 叉上的货。
    pub load: Option<(u32, u64)>,
}

impl Bay {
    fn tick(&mut self) {
        if !self.manned || !self.powered {
            return;
        }
        if self.crane.job == Job::Idle && !self.start_fetch() {
            self.start_store();
        }
        if self.crane.job == Job::Idle {
            return;
        }
        self.crane.left = self.crane.left.saturating_sub(TICK_MS);
        if self.crane.left == 0 {
            self.arrive();
        }
    }

    /// 出库台装得下一托盘、货架上又有要发的货时，去最近的那格取。
    fn start_fetch(&mut self) -> bool {
        let Some(item) = self.order else {
            return false;
        };
        if self.crane.load.is_some() || total(&self.outbound) + PALLET > DOCK {
            return false;
        }
        let near = self
            .cells
            .iter()
            .filter(|(_, c)| c.goods.is_some_and(|g| g.0 == item))
            .min_by_key(|(at, c)| (travel_ms(c.spot), **at));
        let Some((&cell, c)) = near else {
            return false;
        };
        self.leave(Job::Fetch { cell, back: false }, c.spot);
        true
    }

    /// 叉上没货就从入库台装一托盘，送到同种没满的格，没有就找最近的空格。
    fn start_store(&mut self) {
        let item = match self.crane.load {
            Some((item, _)) => item,
            None => match self
                .inbound
                .keys()
                .copied()
                .find(|&i| self.slot_for(i).is_some())
            {
                Some(item) => item,
                None => return,
            },
        };
        let Some((cell, spot, free)) = self.slot_for(item) else {
            return;
        };
        if self.crane.load.is_none() {
            let have = self.inbound.get(&item).copied().unwrap_or(0);
            let n = have.min(PALLET).min(free);
            if have == n {
                self.inbound.remove(&item);
            } else {
                self.inbound.insert(item, have - n);
            }
            self.crane.load = Some((item, n));
        }
        self.leave(Job::Store { cell, back: false }, spot);
    }

    /// 能放 `item` 的格：位置、货位和还能放几件。同种没满的优先，再近的优先。
    fn slot_for(&self, item: u32) -> Option<(Pos, Spot, u64)> {
        self.cells
            .iter()
            .filter_map(|(at, c)| match c.goods {
                None => Some((1, travel_ms(c.spot), *at, c.spot, CELL)),
                Some((i, n)) if i == item && n < CELL => {
                    Some((0, travel_ms(c.spot), *at, c.spot, CELL - n))
                }
                Some(_) => None,
            })
            .min_by_key(|s| (s.0, s.1, s.2))
            .map(|s| (s.2, s.3, s.4))
    }

    fn leave(&mut self, job: Job, spot: Spot) {
        self.crane.job = job;
        self.crane.spot = spot;
        self.crane.total = travel_ms(spot).next_multiple_of(TICK_MS);
        self.crane.left = self.crane.total;
    }

    fn arrive(&mut self) {
        match self.crane.job {
            Job::Idle => {}
            Job::Store { cell, back: false } => {
                self.put_down(cell);
                self.turn_back(Job::Store { cell, back: true });
            }
            Job::Fetch { cell, back: false } => {
                self.pick_up(cell);
                self.turn_back(Job::Fetch { cell, back: true });
            }
            Job::Store { back: true, .. } => {
                // 目的格半路没了或满了，带回来的货放回入库台。
                if let Some((item, n)) = self.crane.load.take() {
                    add(&mut self.inbound, item, n);
                }
                self.crane.job = Job::Idle;
            }
            Job::Fetch { back: true, .. } => {
                if let Some((item, n)) = self.crane.load.take() {
                    add(&mut self.outbound, item, n);
                }
                self.crane.job = Job::Idle;
            }
        }
    }

    fn turn_back(&mut self, job: Job) {
        self.crane.job = job;
        self.crane.left = self.crane.total;
    }

    fn put_down(&mut self, cell: Pos) {
        let Some((item, n)) = self.crane.load else {
            return;
        };
        let Some(c) = self.cells.get_mut(&cell) else {
            return;
        };
        let have = match c.goods {
            None => 0,
            Some((i, have)) if i == item => have,
            Some(_) => return,
        };
        let put = n.min(CELL - have);
        if put > 0 {
            c.goods = Some((item, have + put));
        }
        self.crane.load = Some((item, n - put)).filter(|l| l.1 > 0);
    }

    fn pick_up(&mut self, cell: Pos) {
        let Some(c) = self.cells.get_mut(&cell) else {
            return;
        };
        let Some((item, have)) = c.goods.filter(|g| Some(g.0) == self.order) else {
            return;
        };
        let n = have.min(PALLET);
        c.goods = Some((item, have - n)).filter(|g| g.1 > 0);
        self.crane.load = Some((item, n));
    }
}

impl Bays {
    /// 按游戏时间推进。
    pub fn advance(&mut self, ms: u64) {
        let all = self.rest.saturating_add(ms);
        self.rest = all % TICK_MS;
        for _ in 0..all / TICK_MS {
            for bay in self.bays.values_mut() {
                bay.tick();
            }
        }
    }

    /// `desk` 这座仓库的堆垛机；没有堆垛机为 `None`。
    pub fn crane(&self, desk: Pos) -> Option<CraneAt> {
        let bay = self.bays.get(&desk).filter(|b| b.manned)?;
        let c = &bay.crane;
        let (idle, back) = match c.job {
            Job::Idle => (true, false),
            Job::Store { back, .. } | Job::Fetch { back, .. } => (false, back),
        };
        Some(CraneAt {
            spot: if idle { Spot::default() } else { c.spot },
            back,
            total_ms: if idle { 0 } else { c.total },
            left_ms: if idle { 0 } else { c.left },
            moving: !idle && bay.powered,
            load: c.load,
        })
    }
}
