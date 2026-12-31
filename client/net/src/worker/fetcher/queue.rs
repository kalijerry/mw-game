//! 待取的区块：挑哪个、什么时候不取。不含任何网络操作。
use super::super::chunks::CooldownKind;
use super::Ask;
use mw_network::sync::View;
use mw_world::ChunkPos;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

mod finish;
mod report;

/// 一批带几个区块。区块压缩后平均只有一百来字节，往返长的线路上一批越多越快铺满。
pub(super) const BATCH: usize = mw_network::sync::MAX_BATCH;
/// 身边还缺区块时一批只带这么多，不等远处的载入，脚下和眼前先到。
pub(super) const NEAR_BATCH: usize = 32;
/// 多近算身边，按区块距离的平方。
const NEAR: i64 = 9;
/// 身边读不出的区块过多久再要：脚下没地形人就动不了，等不起半分钟。
pub(super) const NEAR_UNREADABLE: Duration = Duration::from_secs(3);
/// 新区块同时在途几批。复查另占一批，不被载入地形拖住。
pub(super) const BATCHES: usize = 4;
/// 刚交出去的区块在这段时间里不重取，免得主线程安装前又要一遍。
pub(super) const RECENT: Duration = Duration::from_secs(1);

enum Flight {
    /// `unplaced`：发出时服务端还没确认过玩家在哪。
    New {
        keep: bool,
        urgent: bool,
        unplaced: bool,
    },
    Refresh {
        keep: bool,
    },
}

impl Flight {
    fn keep(&self) -> bool {
        match *self {
            Self::New { keep, .. } | Self::Refresh { keep } => keep,
        }
    }
    fn discard(&mut self) {
        match self {
            Self::New { keep, .. } | Self::Refresh { keep } => *keep = false,
        }
    }
}

pub(super) struct Cooling {
    until: Instant,
    kind: CooldownKind,
    retry: bool,
    urgent: bool,
}

#[derive(Default)]
pub(super) struct Queue {
    pub(super) online: bool,
    pub(super) wanted: HashSet<ChunkPos>,
    refresh: VecDeque<(ChunkPos, Box<View>)>,
    flying: HashMap<ChunkPos, Flight>,
    refreshing: bool,
    pub(super) urgent: Vec<ChunkPos>,
    pub(super) cooling: HashMap<ChunkPos, Cooling>,
    pub(super) recent: HashMap<ChunkPos, Instant>,
    pub(super) center: Option<ChunkPos>,
    pub(super) server_center: Option<ChunkPos>,
    /// 服务端开放的水平、上下半径。
    pub(super) view: [u8; 2],
    /// 冷却到期但已超出双端范围而被丢弃的区块，供诊断表清理。
    pub(super) dropped: Vec<ChunkPos>,
}

impl Queue {
    pub(super) fn want(&mut self, pos: ChunkPos, now: Instant) {
        if !self.flying.contains_key(&pos)
            && self.cooling.get(&pos).is_none_or(|c| c.until <= now)
            && self.recent.get(&pos).is_none_or(|&t| t <= now)
        {
            self.wanted.insert(pos);
        }
    }

    fn in_reach_of(&self, origin: Option<ChunkPos>, p: ChunkPos) -> bool {
        origin.is_none_or(|c| {
            let [h, v] = self.view.map(u32::from);
            p.x.abs_diff(c.x) <= h as _
                && p.z.abs_diff(c.z) <= h as _
                && p.y.abs_diff(c.y) <= v as _
        })
    }

    fn in_server_reach(&self, p: ChunkPos) -> bool {
        self.in_reach_of(self.server_center.or(self.center), p)
    }
    fn in_client_reach(&self, p: ChunkPos) -> bool {
        self.in_reach_of(self.center.or(self.server_center), p)
    }
    pub(super) fn in_any_reach(&self, p: ChunkPos) -> bool {
        self.in_client_reach(p) || self.in_server_reach(p)
    }
    pub(super) fn take_dropped(&mut self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.dropped)
    }
    #[cfg(test)]
    pub(super) fn mark_refresh_flying(&mut self, pos: ChunkPos) {
        self.flying.insert(pos, Flight::Refresh { keep: true });
    }

    /// 离玩家最近的一批待取区块，由近到远。保留客户端前缘但尚未被服务端确认的候选，
    /// 只派发服务端窗口内的区块，超出双方范围的直接丢弃。
    pub(super) fn next_new(&mut self) -> Vec<ChunkPos> {
        let Some(c) = self.center.or(self.server_center).filter(|_| self.online) else {
            return Vec::new();
        };
        let mut wanted = std::mem::take(&mut self.wanted);
        let mut gone = Vec::new();
        wanted.retain(|&p| {
            let keep = self.in_any_reach(p);
            if !keep {
                gone.push(p);
            }
            keep
        });
        // 走远了不再要的也交给诊断表撤掉，免得录制里一直显示“已请求”。
        self.dropped.append(&mut gone);
        let far = |p: &ChunkPos| {
            let d = [p.x - c.x, p.y - c.y, p.z - c.z].map(i64::from);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2], d)
        };
        let mut best: Vec<_> = wanted
            .iter()
            .copied()
            .filter(|&p| self.in_server_reach(p))
            .collect();
        let size = if best.iter().any(|p| far(p).0 <= NEAR) {
            NEAR_BATCH
        } else {
            BATCH
        };
        if best.len() > size {
            best.select_nth_unstable_by_key(size, far);
            best.truncate(size);
        }
        best.sort_unstable_by_key(far);
        for p in &best {
            wanted.remove(p);
            self.take_off(*p, false);
        }
        self.wanted = wanted;
        best
    }

    /// 刚改过、等着重取的区块。还有一份在途的等它回来再取。
    pub(super) fn next_urgent(&mut self) -> Vec<ChunkPos> {
        if !self.online {
            return Vec::new();
        }
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.urgent)
            .into_iter()
            .enumerate()
            .partition(|(i, p)| *i < BATCH && !self.flying.contains_key(p));
        self.urgent = waiting.into_iter().map(|(_, p)| p).collect();
        let ready: Vec<_> = ready.into_iter().map(|(_, p)| p).collect();
        for p in &ready {
            self.wanted.remove(p);
            self.take_off(*p, true);
        }
        ready
    }

    fn take_off(&mut self, pos: ChunkPos, urgent: bool) {
        let flight = Flight::New {
            keep: true,
            urgent,
            unplaced: self.server_center.is_none(),
        };
        self.flying.insert(pos, flight);
    }

    /// 下一批复查；上一批回来之前为空。
    pub(super) fn next_refresh(&mut self) -> Vec<(ChunkPos, Box<View>)> {
        let mut batch = Vec::new();
        if !self.online || self.refreshing {
            return batch;
        }
        while batch.len() < BATCH {
            let Some((pos, view)) = self.refresh.pop_front() else {
                break;
            };
            if !self.flying.contains_key(&pos) && self.in_server_reach(pos) {
                self.flying.insert(pos, Flight::Refresh { keep: true });
                batch.push((pos, view));
            }
        }
        self.refreshing = !batch.is_empty();
        batch
    }

    pub(super) fn refresh_done(&mut self) {
        self.refreshing = false;
    }
}
