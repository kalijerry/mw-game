//! 跃迁门（工业终局终点，见设计决议）：十二个扇区上环、吊装和单独试，合环后试点火、
//! 分级充能，点亮后接远航合同。
//!
//! 本模块为纯规则：只使用整数毫秒游戏时间，不读取墙钟或线程；与巨构分档提量
//! （`endgame_scale`）解耦，使单人生存与自动代玩均可可达地完成跃迁门激活并触发通关。
//!
//! 扇区件见 [`sector`]，吊装和单独试见 [`ring`]，点火见 [`commission`]，远航见 [`voyage`]。

pub mod commission;
mod fittings;
pub mod ring;
pub mod sector;
mod side;
pub mod voyage;
use commission::Commission;
pub use commission::WarpStep;
use ring::Ring;
pub use ring::{Berth, Refusal};
use sector::SectorKind;
pub use side::Side;
use voyage::{Voyage, VOYAGE_MS, VOYAGE_POWER};

/// 门周围摆着的工装。掩码的位同 [`Side::bit`]，表示那个方位上有没有。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aids {
    /// 摆了吊机的方位。
    pub cranes: u8,
    /// 摆了冷源车的方位。
    pub chillers: u8,
    /// 门顶有没有蓄能组（快充）。
    pub surge: bool,
}

/// 激活一次跃迁门所需的星核燃料份数（单人生存与代玩可达）。
pub const WARP_FUEL_REQUIRED: u64 = 10;
/// 激活跃迁门所需的最低电网档位（五档为常规生存最高可发电档位，兼容六七档）。
pub const WARP_POWER_TIER: u8 = 5;
/// 跃迁门当前未能推进充能或激活的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpGateBlocked {
    /// 环还没合上，值为已经试过的扇区数。
    OpenRing(u8),
    /// 星核燃料不足，值为缺口份数。
    Fuel {
        /// 还缺多少份星核燃料。
        missing: u64,
    },
    /// 接入电网档位不足。
    PowerTier {
        /// 所需最低档位。
        need: u8,
        /// 当前接入档位。
        have: u8,
    },
    /// 这个方位的工位没有吊机。
    NoCrane(Side),
    /// 这个方位的工位没有冷源车。
    NoChiller(Side),
    /// 当前未拿到满额供电。
    Unpowered,
    /// 已经激活完成（幂等终态）。
    AlreadyActivated,
}

/// 可存档的跃迁门快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarpGateSaved {
    /// 环上各位置和四个工位。
    pub ring: Ring,
    /// 走样退下来、还没搬出去的件数，按段型。
    pub rework: [u8; 3],
    /// 远航合同进度。
    pub voyage: Voyage,
    /// 已装入的星核燃料份数。
    pub fuel: u64,
    /// 验收、试点火与充能走到哪一步。
    pub commission: Commission,
    /// 首次激活完成的游戏毫秒时刻。
    pub activated_at_ms: Option<u64>,
}

/// 单座跃迁门核心的纯规则状态机。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarpGateState {
    ring: Ring,
    rework: [u8; 3],
    voyage: Voyage,
    aids: Aids,
    starved: u8,
    fuel: u64,
    commission: Commission,
    activated_at_ms: Option<u64>,
}

impl WarpGateState {
    /// 创建一座环上还没有扇区的跃迁门状态。
    pub fn new() -> Self {
        Self::default()
    }

    /// 环上的状态。
    pub fn ring(&self) -> &Ring {
        &self.ring
    }

    /// 把一件扇区件放进工位，返回环位。点亮后不收。
    pub fn place(&mut self, sector: sector::Sector) -> Result<u8, Refusal> {
        if self.activated_at_ms.is_some() {
            return Err(Refusal::Full);
        }
        self.ring.place(sector, self.aids.cranes)
    }

    /// 向核心装入星核燃料（饱和加法防溢出）。
    pub fn add_fuel(&mut self, count: u64) {
        self.fuel = self.fuel.saturating_add(count);
    }

    /// 当前核心内已装填的星核燃料份数。
    pub fn fuel(&self) -> u64 {
        self.fuel
    }

    /// 合环后的点火进度。
    pub fn commission(&self) -> &Commission {
        &self.commission
    }

    /// 是否已完成激活。
    pub fn is_activated(&self) -> bool {
        self.activated_at_ms.is_some()
    }

    /// 首次激活完成的游戏毫秒时刻。
    pub fn activated_at_ms(&self) -> Option<u64> {
        self.activated_at_ms
    }

    /// 眼下该走的一步：环没合上时取第一个开着的工位；合环且燃料够了才点火。
    pub fn step(&self) -> Option<WarpStep> {
        if self.activated_at_ms.is_some() {
            return None;
        }
        if !self.ring.closed() {
            let first = self.ring.berths.iter().flatten().next();
            return first.map(|b| {
                if b.testing {
                    WarpStep::Check(b.pos)
                } else {
                    WarpStep::Hoist(b.pos)
                }
            });
        }
        (self.fuel >= WARP_FUEL_REQUIRED).then(|| self.commission.step())
    }

    /// 眼下走不动的原因；返回 `None` 表示正在推进。
    pub fn blocked(&self, grid_tier: u8, powered: bool) -> Option<WarpGateBlocked> {
        if self.activated_at_ms.is_some() {
            return Some(WarpGateBlocked::AlreadyActivated);
        }
        if self.step().is_none() {
            return Some(if self.ring.closed() {
                WarpGateBlocked::Fuel {
                    missing: WARP_FUEL_REQUIRED.saturating_sub(self.fuel),
                }
            } else {
                WarpGateBlocked::OpenRing(self.ring.passed.count_ones() as u8)
            });
        }
        let aids = self.aids;
        if let Some((side, testing)) = self.ring.missing_aid(aids.cranes, aids.chillers) {
            return Some(if testing {
                WarpGateBlocked::NoChiller(side)
            } else {
                WarpGateBlocked::NoCrane(side)
            });
        }
        if grid_tier < WARP_POWER_TIER {
            return Some(WarpGateBlocked::PowerTier {
                need: WARP_POWER_TIER,
                have: grid_tier,
            });
        }
        let short = !powered || !self.ring.closed() && self.starved != 0;
        short.then_some(WarpGateBlocked::Unpowered)
    }

    /// 在给定电网档位下当前需要申请的功率（每秒单位数）。
    pub fn power_demand(&self, grid_tier: u8) -> u64 {
        if grid_tier < WARP_POWER_TIER {
            return 0;
        }
        if self.voyage.running {
            return VOYAGE_POWER;
        }
        if !self.ring.closed() {
            let aids = self.aids;
            let each = Side::ALL.into_iter();
            return each
                .map(|s| self.ring.side_demand(s, aids.cranes, aids.chillers))
                .sum();
        }
        self.step().map_or(0, |s| s.power_with(self.aids.surge))
    }

    /// 照现在的条件，多少毫秒后要换步、退步、回港或激活。
    pub fn next_change_ms(&self, held: bool, buffered: bool) -> Option<u64> {
        if self.voyage.running {
            return held.then(|| (VOYAGE_MS - self.voyage.at_ms).max(1));
        }
        let step = self.step()?;
        if !self.ring.closed() {
            let (cranes, chillers) = self.fed();
            return self.ring.next_change_ms(held, buffered, cranes, chillers);
        }
        let duration = step.duration_with(self.aids.surge);
        self.commission.next_change_ms(duration, held, buffered)
    }

    /// 工装摆着且分到电的方位。没分到电的工位和缺工装一样记断供。
    fn fed(&self) -> (u8, u8) {
        let fed = !self.starved;
        (self.aids.cranes & fed, self.aids.chillers & fed)
    }

    /// 从 `from_ms` 起推进至多 `dt_ms` 毫秒，走到换步或退步就停下，返回没走完的毫秒数。
    ///
    /// `held` 是这段时间有没有拿足 [`Self::power_demand`] 的电。燃料到激活那一刻才扣。
    pub fn advance(&mut self, from_ms: u64, dt_ms: u64, held: bool, buffered: bool) -> u64 {
        let Some(change) = self.next_change_ms(held, buffered) else {
            return 0;
        };
        let used = dt_ms.min(change);
        if self.voyage.running {
            self.voyage.pass(used);
        } else if !self.ring.closed() {
            let (cranes, chillers) = self.fed();
            let spoiled = self.ring.pass(used, held, buffered, cranes, chillers);
            for (n, more) in self.rework.iter_mut().zip(spoiled) {
                *n = n.saturating_add(more);
            }
        } else {
            self.commission.pass(used, held, used == change);
            if self.commission.stage == commission::CHARGE_STAGES {
                self.fuel -= WARP_FUEL_REQUIRED;
                self.activated_at_ms = Some(from_ms + used);
            }
        }
        dt_ms - used
    }

    /// 导出可存档快照。
    pub fn save(&self) -> WarpGateSaved {
        WarpGateSaved {
            ring: self.ring,
            rework: self.rework,
            voyage: self.voyage,
            fuel: self.fuel,
            commission: self.commission,
            activated_at_ms: self.activated_at_ms,
        }
    }

    /// 从存档快照恢复；非法掩码或越界进度会被拒绝并返回 `Err`。
    pub fn load(&mut self, saved: WarpGateSaved) -> Result<(), String> {
        saved.ring.check()?;
        saved.commission.check(saved.ring.closed())?;
        saved.voyage.check()?;
        self.rework = saved.rework;
        self.voyage = saved.voyage;
        self.ring = saved.ring;
        self.fuel = saved.fuel;
        self.commission = saved.commission;
        self.activated_at_ms = saved.activated_at_ms;
        Ok(())
    }
}
