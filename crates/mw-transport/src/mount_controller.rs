//! 坐骑与载具多乘员状态机控制器：上下座、座位重排、浮翼悬停切换、鹦鹉螺氧气步进与商队跟随链成环防护。

use crate::sky_aqua_mount::{
    GliderError, HarnessColor, ShellVariant, SkyGliderState, TideShellState, GLIDER_SEAT_CAP,
};
use crate::vessel_roster::{CaravanRoster, CARAVAN_MAX_FOLLOWERS};
use mw_coord::Coord;

/// 鹦鹉螺默认满格氧气时长（毫秒）。
pub const DEFAULT_OXYGEN_MAX_MS: u32 = 15_000;
const OXYGEN_REFILL_RATE: u32 = 5;

/// 确定性座位表操作错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatError {
    /// 已达座位上限。
    SeatFull,
    /// 乘员已在座。
    DuplicateRider,
    /// 指定乘员不在座。
    RiderNotFound,
    /// 座位索引越界。
    InvalidSeat,
}

/// 确定性多乘员座位表（索引 `0` 始终为驾驶员）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatRoster {
    /// 座位容量上限。
    pub capacity: usize,
    occupants: Vec<u64>,
}

impl SeatRoster {
    /// 按容量创建空座位表（船/坐骑分别用 `VesselKind::seat_capacity`、`MountSpec::max_riders`）。
    pub const fn new(capacity: usize) -> Self {
        Self {
            capacity,
            occupants: Vec::new(),
        }
    }
    /// 当前驾驶员。
    pub fn pilot(&self) -> Option<u64> {
        self.occupants.first().copied()
    }
    /// 按座位顺位返回全部乘员。
    pub fn occupants(&self) -> &[u64] {
        &self.occupants
    }
    /// 登乘并返回座位索引；拒绝重复乘员与超限乘客。
    pub fn board(&mut self, rider_id: u64) -> Result<usize, SeatError> {
        self.insert_rider(rider_id, self.occupants.len())
    }
    /// 以驾驶员身份登乘至 0 号位，其余乘员顺延。
    pub fn board_as_pilot(&mut self, rider_id: u64) -> Result<(), SeatError> {
        self.insert_rider(rider_id, 0).map(|_| ())
    }
    /// 离座；驾驶员离开后由顺位下一名乘员接管。
    pub fn disembark(&mut self, rider_id: u64) -> bool {
        self.occupants
            .iter()
            .position(|&id| id == rider_id)
            .map(|i| self.occupants.remove(i))
            .is_some()
    }
    /// 交换两个已占用座位。
    pub fn swap_seats(&mut self, a: usize, b: usize) -> Result<(), SeatError> {
        (a < self.occupants.len() && b < self.occupants.len())
            .then(|| self.occupants.swap(a, b))
            .ok_or(SeatError::InvalidSeat)
    }
    /// 将已在座乘员提拔至 0 号驾驶位，原乘员按相对顺序后移。
    pub fn promote_to_pilot(&mut self, rider_id: u64) -> Result<(), SeatError> {
        let idx = self
            .occupants
            .iter()
            .position(|&id| id == rider_id)
            .ok_or(SeatError::RiderNotFound)?;
        let id = self.occupants.remove(idx);
        self.occupants.insert(0, id);
        Ok(())
    }
    fn insert_rider(&mut self, rider_id: u64, seat: usize) -> Result<usize, SeatError> {
        if self.occupants.contains(&rider_id) {
            return Err(SeatError::DuplicateRider);
        }
        if self.occupants.len() >= self.capacity {
            return Err(SeatError::SeatFull);
        }
        self.occupants.insert(seat, rider_id);
        Ok(seat)
    }
}

/// 浮翼坐骑飞行与悬停模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GliderFlightMode {
    /// 由指定驾驶员操控平飞。
    Piloted(u64),
    /// 驾驶位空缺，切换为无人悬停施工平台。
    HoverPlatform,
}

/// 高空浮翼多乘员状态机控制器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GliderController {
    /// 底层浮翼状态。
    pub state: SkyGliderState,
    /// 确定性座位表。
    pub roster: SeatRoster,
}

impl GliderController {
    /// 创建位于指定 64 位毫米坐标的浮翼控制器。
    pub const fn new(pos_mm: [Coord; 3]) -> Self {
        Self {
            state: SkyGliderState::new(pos_mm),
            roster: SeatRoster::new(GLIDER_SEAT_CAP),
        }
    }
    /// 当前飞行/悬停模式。
    pub fn mode(&self) -> GliderFlightMode {
        self.roster
            .pilot()
            .map_or(GliderFlightMode::HoverPlatform, GliderFlightMode::Piloted)
    }
    /// 卸下挽具并清空乘员，转入无人悬停模式。
    pub fn remove_harness(&mut self) -> Option<HarnessColor> {
        self.roster.occupants.clear();
        self.state.remove_harness()
    }
    /// 乘员登乘并同步底层浮翼状态。
    pub fn board(&mut self, rider_id: u64) -> Result<usize, GliderError> {
        let seat = self.state.board(rider_id)?;
        let _ = self.roster.board(rider_id);
        Ok(seat)
    }
    /// 乘员离座；驾驶位空缺且无后续乘员时转入无人悬停施工平台。
    pub fn disembark(&mut self, rider_id: u64) -> GliderFlightMode {
        self.roster.disembark(rider_id);
        self.state.riders.clone_from(&self.roster.occupants);
        self.mode()
    }
    /// 提拔在座乘员为驾驶员。
    pub fn promote_to_pilot(&mut self, rider_id: u64) -> Result<GliderFlightMode, SeatError> {
        self.roster.promote_to_pilot(rider_id)?;
        self.state.riders.clone_from(&self.roster.occupants);
        Ok(self.mode())
    }
}

/// 鹦鹉螺氧气步进结果（括号内为氧气毫秒值）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OxygenStatus {
    /// 水下骑乘期间保满氧气。
    Preserved(u32),
    /// 离开水面回氧中。
    Refilling(u32),
    /// 水下未骑乘耗氧中。
    Draining(u32),
    /// 氧气归零进入溺水。
    Drowning,
}

/// 鹦鹉螺坐骑与氧气步进控制器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellOxygenController {
    /// 底层鹦鹉螺状态。
    pub shell: TideShellState,
    /// 当前氧气值（毫秒）。
    pub oxygen_ms: u32,
    oxygen_max_ms: u32,
}

impl ShellOxygenController {
    /// 创建带指定满氧时长的控制器。
    pub const fn new(variant: ShellVariant, oxygen_max_ms: u32) -> Self {
        Self {
            shell: TideShellState::new(variant),
            oxygen_ms: oxygen_max_ms,
            oxygen_max_ms,
        }
    }
    /// 按游戏时间步进氧气；水下骑乘期间保满。
    pub fn step_oxygen(&mut self, submerged: bool, dt_ms: u32) -> OxygenStatus {
        if self.shell.preserves_breath(submerged) {
            self.oxygen_ms = self.oxygen_max_ms;
            OxygenStatus::Preserved(self.oxygen_ms)
        } else if !submerged {
            let gain = dt_ms.saturating_mul(OXYGEN_REFILL_RATE);
            self.oxygen_ms = self.oxygen_ms.saturating_add(gain).min(self.oxygen_max_ms);
            OxygenStatus::Refilling(self.oxygen_ms)
        } else {
            self.oxygen_ms = self.oxygen_ms.saturating_sub(dt_ms);
            match self.oxygen_ms {
                0 => OxygenStatus::Drowning,
                ms => OxygenStatus::Draining(ms),
            }
        }
    }
}

/// 商队跟随链操作错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainError {
    /// 已达 10 只上限。
    Full,
    /// 不允许跟随自己。
    SelfFollow,
    /// 该跟随者已在链中。
    DuplicateLink,
    /// 该连接会成环。
    CycleDetected,
    /// 目标领队不在链中。
    UnknownLeader,
}

/// 带 10 只上限与成环防护的驮兽商队跟随链。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaravanChain {
    root_leader: u64,
    links: Vec<(u64, u64)>,
}

impl CaravanChain {
    /// 以指定领队创建空跟随链。
    pub const fn new(root_leader: u64) -> Self {
        Self {
            root_leader,
            links: Vec::new(),
        }
    }
    /// 当前跟随者数量。
    pub fn len(&self) -> usize {
        self.links.len()
    }
    /// 是否为空链。
    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }
    /// 查询直接前导领队。
    pub fn leader_of(&self, id: u64) -> Option<u64> {
        self.links.iter().find(|&&(f, _)| f == id).map(|&(_, l)| l)
    }
    /// 判断连接是否会成环。
    pub fn would_create_cycle(&self, follower: u64, target_leader: u64) -> bool {
        let mut cursor = Some(target_leader);
        for _ in 0..=self.links.len() {
            match cursor {
                None => return false,
                Some(curr) if curr == follower => return true,
                Some(curr) => cursor = self.leader_of(curr),
            }
        }
        cursor.is_some()
    }
    /// 将新跟随者连接到指定合法前导。
    pub fn link_follower(&mut self, follower: u64, leader: u64) -> Result<(), ChainError> {
        let err = if follower == leader {
            Some(ChainError::SelfFollow)
        } else if follower == self.root_leader || self.leader_of(follower).is_some() {
            Some(ChainError::DuplicateLink)
        } else if leader != self.root_leader && self.leader_of(leader).is_none() {
            Some(ChainError::UnknownLeader)
        } else if self.would_create_cycle(follower, leader) {
            Some(ChainError::CycleDetected)
        } else {
            (self.links.len() >= CARAVAN_MAX_FOLLOWERS).then_some(ChainError::Full)
        };
        if let Some(e) = err {
            return Err(e);
        }
        self.links.push((follower, leader));
        Ok(())
    }
    /// 顺序挂载到链尾。
    pub fn link_tail(&mut self, follower: u64) -> Result<(), ChainError> {
        let tail = self.links.last().map_or(self.root_leader, |&(f, _)| f);
        self.link_follower(follower, tail)
    }
    /// 移除跟随者并将其直属下级重挂到原前导。
    pub fn detach(&mut self, follower: u64) -> bool {
        let Some(pos) = self.links.iter().position(|&(f, _)| f == follower) else {
            return false;
        };
        let (_, parent) = self.links.remove(pos);
        for (_, l) in self.links.iter_mut().filter(|(_, l)| *l == follower) {
            *l = parent;
        }
        true
    }
    /// 转换为基础 [`CaravanRoster`]。
    pub fn to_roster(&self) -> CaravanRoster {
        let mut r = CaravanRoster::new(self.root_leader);
        self.links.iter().for_each(|&(f, _)| {
            let _ = r.add_follower(f);
        });
        r
    }
}
