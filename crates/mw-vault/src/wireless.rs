//! 无线接入点：覆盖按三维直线距离的平方比较，不开方。

use std::collections::BTreeSet;

use crate::federation::NetId;
use crate::Cell;

/// 基础覆盖半径，格。
pub const BASE_RADIUS: i64 = 16;
/// 每个增程件加的半径。
pub const BOOST_RADIUS: i64 = 8;
/// 最多 4 个增程件，最大半径 48 格。
pub const MAX_BOOSTERS: u8 = 4;
/// 万分比基准（10,000 = 100%）。
pub const BPS_SCALE: u32 = 10_000;

/// 区域编号。接入点与玩家分属不同区域时即使只隔一格也不覆盖。
pub type Area = u32;

/// 同维度无线接入点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessPoint {
    /// 所属库网编号。
    pub net: NetId,
    /// 所在区域编号。
    pub area: Area,
    /// 接入点所在格坐标。
    pub at: Cell,
    /// 已安装的增程件数量（上限 `MAX_BOOSTERS`）。
    pub boosters: u8,
    /// 占通道设备，通道不足或离线时不提供覆盖。
    pub online: bool,
}

impl AccessPoint {
    /// 当前覆盖半径（格）。
    pub fn radius(&self) -> i64 {
        BASE_RADIUS + BOOST_RADIUS * i64::from(self.boosters.min(MAX_BOOSTERS))
    }

    /// 判断目标区域与坐标是否处于该在线接入点的覆盖范围内。
    pub fn covers(&self, area: Area, pos: Cell) -> bool {
        if !self.online || self.area != area {
            return false;
        }
        mw_coord::dist_sq(pos, self.at) <= self.radius() * self.radius()
    }
}

/// 跨维度无线中继单向描述；需与对端反向中继双向匹配且双方授权才生效。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossDimRelay {
    /// 所属库网编号。
    pub net: NetId,
    /// 信号来源区域（应存在在线接入点覆盖 `from_at`）。
    pub from_area: Area,
    /// 信号投射目标区域（玩家所在区域）。
    pub to_area: Area,
    /// 信号来源锚点坐标。
    pub from_at: Cell,
    /// 信号投射锚点坐标。
    pub to_at: Cell,
    /// 目标端增程件数，沿用 0..=4 上限（最大 48 格）。
    pub boosters: u8,
    /// 跨维能量损耗万分比（0..=10,000；达到 10,000 视为全损不可中继）。
    pub loss_bps: u32,
    /// 允许通过该中继访问的操作者编号集合。
    pub authorized: BTreeSet<u64>,
    /// 中继是否在线。
    pub online: bool,
}

impl CrossDimRelay {
    /// 目标端覆盖半径，与普通接入点一致，最大 48 格。
    pub fn radius(&self) -> i64 {
        BASE_RADIUS + BOOST_RADIUS * i64::from(self.boosters.min(MAX_BOOSTERS))
    }

    /// 校验与反向中继是否构成有效的跨维度双向配对。
    pub fn matches_pair(&self, reverse: &CrossDimRelay) -> bool {
        self.online
            && reverse.online
            && self.net == reverse.net
            && self.from_area != self.to_area
            && self.from_area == reverse.to_area
            && self.to_area == reverse.from_area
            && self.from_at == reverse.to_at
            && self.to_at == reverse.from_at
            && self.loss_bps == reverse.loss_bps
            && self.loss_bps < BPS_SCALE
    }

    /// 校验操作者是否在该中继的授权集合中。
    pub fn is_authorized(&self, actor: u64) -> bool {
        self.authorized.contains(&actor)
    }

    /// 按整数万分比计算跨维损耗后的有效可用功率。
    pub fn effective_power(&self, input: u64) -> u64 {
        let keep = u128::from(BPS_SCALE.saturating_sub(self.loss_bps));
        ((u128::from(input) * keep) / u128::from(BPS_SCALE)) as u64
    }

    /// 按整数万分比计算跨维中继后的消耗倍率成本（向上取整）。
    pub fn relay_cost(&self, base_cost: u64) -> u64 {
        let mult = u128::from(BPS_SCALE) + u128::from(self.loss_bps.min(BPS_SCALE));
        (u128::from(base_cost) * mult).div_ceil(u128::from(BPS_SCALE)) as u64
    }
}

/// 无线覆盖判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayCoverage {
    /// 是否经由跨维度中继覆盖；`false` 表示同维直连覆盖。
    pub via_relay: bool,
    /// 跨维度能量损耗万分比（同维直连为 0）。
    pub loss_bps: u32,
}

/// 玩家是否在某张网络任一在线接入点的覆盖内（严格同维，最大 48 格）。
pub fn covered(points: &[AccessPoint], net: NetId, area: Area, pos: Cell) -> bool {
    points
        .iter()
        .filter(|p| p.net == net)
        .any(|p| p.covers(area, pos))
}

/// 先按同维规则判定直连覆盖；未命中时再校验显式跨维度双向中继与授权。
/// 多条中继均有效时确定性返回损耗最小的一条。
pub fn covered_with_relay(
    points: &[AccessPoint],
    relays: &[CrossDimRelay],
    net: NetId,
    area: Area,
    pos: Cell,
    actor: u64,
) -> Option<RelayCoverage> {
    if covered(points, net, area, pos) {
        return Some(RelayCoverage {
            via_relay: false,
            loss_bps: 0,
        });
    }
    relays
        .iter()
        .filter(|fwd| fwd.net == net && fwd.to_area == area && fwd.is_authorized(actor))
        .filter(|fwd| {
            let r = fwd.radius();
            mw_coord::dist_sq(pos, fwd.to_at) <= r * r
        })
        .filter(|fwd| covered(points, net, fwd.from_area, fwd.from_at))
        .filter(|fwd| {
            relays
                .iter()
                .any(|rev| fwd.matches_pair(rev) && rev.is_authorized(actor))
        })
        .min_by_key(|fwd| (fwd.loss_bps, fwd.from_area, fwd.from_at, fwd.to_at))
        .map(|fwd| RelayCoverage {
            via_relay: true,
            loss_bps: fwd.loss_bps,
        })
}
