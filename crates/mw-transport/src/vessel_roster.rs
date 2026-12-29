//! 多乘员船、27 格运输箱船与拴绳牵引规则；陆地与熔岩坐骑由子模块 [`land_mount`] 导出。

use mw_coord::Coord;

mod land_mount;
pub use land_mount::{
    CaravanError, CaravanRoster, DrapeColor, MountSpec, MountSpecies, PackBeastState, SteedTraits,
    CARAVAN_DRAPE_COLORS, CARAVAN_MAX_FOLLOWERS, PACK_BAG_SLOTS,
};

/// 运输箱船（及箱筏）的固定格数。
pub const CHEST_VESSEL_SLOTS: usize = 27;
/// 双人船/竹筏的最多乘员数。
pub const VESSEL_SEAT_CAP: usize = 2;
/// 运输箱船的最多乘员数（货箱占用后座）。
pub const CHEST_VESSEL_SEAT_CAP: usize = 1;
/// 拴绳牵引开始产生拉力的松弛距离（毫米，3.5 格）。
pub const VESSEL_TOW_SLACK_MM: u64 = 3_500;
/// 拴绳牵引的最大不断裂距离（毫米，10 格）。
pub const VESSEL_TOW_MAX_RANGE_MM: u64 = 10_000;

/// 水面轻便载具类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VesselKind {
    /// 普通木船（双人或载客）。
    HullBoat,
    /// 竹筏（双人或载客）。
    BambooRaft,
    /// 运输箱船（1 座 + 27 格货箱）。
    ChestBoat,
    /// 运输箱筏（1 座 + 27 格货箱）。
    ChestRaft,
}

impl VesselKind {
    /// 乘员座位数。
    pub const fn seat_capacity(self) -> usize {
        match self {
            Self::HullBoat | Self::BambooRaft => VESSEL_SEAT_CAP,
            Self::ChestBoat | Self::ChestRaft => CHEST_VESSEL_SEAT_CAP,
        }
    }

    /// 储物格数。
    pub const fn cargo_slots(self) -> usize {
        match self {
            Self::HullBoat | Self::BambooRaft => 0,
            Self::ChestBoat | Self::ChestRaft => CHEST_VESSEL_SLOTS,
        }
    }

    /// 是否为竹筏系。
    pub const fn is_raft(self) -> bool {
        matches!(self, Self::BambooRaft | Self::ChestRaft)
    }

    /// 是否允许搭载指定角色。
    pub const fn can_carry_role(self, role: OccupantRole) -> bool {
        matches!(role, OccupantRole::Pilot) || self.seat_capacity() >= VESSEL_SEAT_CAP
    }
}

/// 船上乘员的角色分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OccupantRole {
    /// 掌舵驾驶员。
    Pilot,
    /// 同乘玩家。
    PlayerPassenger,
    /// 定居者/村民。
    Settler,
    /// 动物。
    Fauna,
    /// 敌对生物。
    Hostile,
}

/// 乘员登记与拴绳操作错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RosterError {
    /// 座位已满。
    SeatFull,
    /// 实体已在船上。
    DuplicateEntity,
    /// 当前载具不允许该角色。
    RoleNotAllowed,
    /// 已被其他锚点牵引。
    AlreadyTowed,
}

/// 拴绳牵引的单步判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TowStep {
    /// 未绑定拴绳。
    Unattached,
    /// 松弛距离内，不产生拉力。
    Slack,
    /// 正在牵引，返回归一化方向与超出松弛长度的张力。
    Pull {
        /// 从船指向牵引锚点的单位方向（×1000）。
        dir_milli: [i32; 3],
        /// 超出松弛距离后的有效张力长度（毫米）。
        tension_mm: u64,
    },
    /// 超过最大牵引距离，拴绳断开。
    Snap,
}

/// 单艘船的乘员与拴绳状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VesselRoster {
    /// 船只类型。
    pub kind: VesselKind,
    /// 主驾驶员实体编号。
    pub pilot: Option<u64>,
    /// 后座乘客实体编号与角色。
    pub passenger: Option<(u64, OccupantRole)>,
    /// 当前牵引锚点实体编号。
    pub tow_anchor: Option<u64>,
}

impl VesselRoster {
    /// 创建空乘员表。
    pub const fn new(kind: VesselKind) -> Self {
        Self {
            kind,
            pilot: None,
            passenger: None,
            tow_anchor: None,
        }
    }

    /// 当前船上总人数。
    pub const fn occupant_count(&self) -> usize {
        self.pilot.is_some() as usize + self.passenger.is_some() as usize
    }

    /// 登船。驾驶员优先占前座；其他角色占后座（箱船拒绝后座）。
    pub fn board(&mut self, id: u64, role: OccupantRole) -> Result<(), RosterError> {
        if !self.kind.can_carry_role(role) {
            return Err(RosterError::RoleNotAllowed);
        }
        if self.pilot == Some(id) || self.passenger.is_some_and(|(p, _)| p == id) {
            return Err(RosterError::DuplicateEntity);
        }
        match (role, self.pilot, self.passenger, self.kind.seat_capacity()) {
            (OccupantRole::Pilot, None, _, _) => self.pilot = Some(id),
            (OccupantRole::Pilot, Some(_), None, 2..) => {
                self.passenger = Some((id, OccupantRole::PlayerPassenger));
            }
            (OccupantRole::Pilot, ..) => return Err(RosterError::SeatFull),
            (other, _, None, _) => self.passenger = Some((id, other)),
            _ => return Err(RosterError::SeatFull),
        }
        Ok(())
    }

    /// 离船；若原先在船上返回 `true`。
    pub fn disembark(&mut self, id: u64) -> bool {
        if self.pilot == Some(id) {
            self.pilot = None;
            true
        } else if self.passenger.is_some_and(|(p, _)| p == id) {
            self.passenger = None;
            true
        } else {
            false
        }
    }

    /// 绑定牵引锚点。
    pub fn attach_tow(&mut self, anchor_id: u64) -> Result<(), RosterError> {
        if self.tow_anchor.is_some() {
            return Err(RosterError::AlreadyTowed);
        }
        self.tow_anchor = Some(anchor_id);
        Ok(())
    }

    /// 解除拴绳并返回旧锚点。
    pub fn detach_tow(&mut self) -> Option<u64> {
        self.tow_anchor.take()
    }

    /// 按 64 位毫米世界坐标计算拴绳拉力；超距自动解绑。
    pub fn tow_pull_mm(&mut self, vessel_mm: [Coord; 3], anchor_mm: [Coord; 3]) -> TowStep {
        if self.tow_anchor.is_none() {
            return TowStep::Unattached;
        }
        let d = [0, 1, 2].map(|i| i128::from(anchor_mm[i]) - i128::from(vessel_mm[i]));
        let dist_sq = d.iter().fold(0i128, |acc, &v| acc + v.saturating_mul(v));
        if dist_sq > i128::from(VESSEL_TOW_MAX_RANGE_MM).pow(2) {
            self.tow_anchor = None;
            return TowStep::Snap;
        }
        let dist = isqrt_u128(dist_sq.unsigned_abs()) as u64;
        if dist <= VESSEL_TOW_SLACK_MM {
            return TowStep::Slack;
        }
        let dn = i128::from(dist);
        TowStep::Pull {
            dir_milli: d.map(|v| (v * 1000 / dn) as i32),
            tension_mm: dist - VESSEL_TOW_SLACK_MM,
        }
    }
}

const fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let (mut x, mut y) = (n, (n + 1) >> 1);
    while y < x {
        x = y;
        y = (x + n / x) >> 1;
    }
    x
}
