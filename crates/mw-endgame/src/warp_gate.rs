//! 跃迁门（工业终局终点，见设计决议）：4 个分段逐段吊装和验收、试点火、扇区校准和分级充能，
//! 点亮后接远航合同。
//!
//! 本模块为纯规则：只使用整数毫秒游戏时间，不读取墙钟或线程；与巨构分档提量
//! （`endgame_scale`）解耦，使单人生存与自动代玩均可可达地完成跃迁门激活并触发通关。
//!
//! 每一步要多少电、要什么工装、断电怎么退见 [`commission`]；远航见 [`voyage`]。

pub mod commission;
mod fittings;
mod segment;
pub mod voyage;
use commission::Commission;
pub use commission::WarpStep;
pub use segment::WarpSegment;
use voyage::{Voyage, VOYAGE_MS, VOYAGE_POWER};

/// 门周围摆着的工装。掩码的位同 [`WarpSegment::bit`]，表示那个方位上有没有。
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
    /// 仍缺少分段，位掩码与 [`WarpSegment::bit`] 一致。
    MissingSegments(u8),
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
    /// 这个分段的方位上没有吊机。
    NoCrane(WarpSegment),
    /// 这个分段的方位上没有冷源车。
    NoChiller(WarpSegment),
    /// 当前未拿到满额供电。
    Unpowered,
    /// 已经激活完成（幂等终态）。
    AlreadyActivated,
}

/// 可存档的跃迁门快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarpGateSaved {
    /// 已安装分段的 4 位掩码（高 4 位须为 0）。
    pub segments_mask: u8,
    /// 结构段是不是复合陶瓷轻段。
    pub light: bool,
    /// 走样退下来、还没搬出去的分段掩码。
    pub rework: u8,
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
    segments_mask: u8,
    light: bool,
    rework: u8,
    voyage: Voyage,
    aids: Aids,
    fuel: u64,
    commission: Commission,
    activated_at_ms: Option<u64>,
}

const ALL_SEGMENTS_MASK: u8 = 0b1111;

impl WarpGateState {
    /// 创建一座尚未装配任何分段的跃迁门状态。
    pub fn new() -> Self {
        Self::default()
    }

    /// 尝试安装一个分段；若此前未安装则返回 `true`，重复安装幂等返回 `false`。
    pub fn install_segment(&mut self, seg: WarpSegment) -> bool {
        let bit = seg.bit();
        if self.segments_mask & bit != 0 {
            return false;
        }
        self.segments_mask |= bit;
        true
    }

    /// 是否已安装指定分段。
    pub fn has_segment(&self, seg: WarpSegment) -> bool {
        self.segments_mask & seg.bit() != 0
    }

    /// 已安装的分段数量（`0..=4`）。
    pub fn segments_installed(&self) -> usize {
        (self.segments_mask & ALL_SEGMENTS_MASK).count_ones() as usize
    }

    /// 已安装分段的位掩码（低 4 位）。
    pub fn segments_mask(&self) -> u8 {
        self.segments_mask & ALL_SEGMENTS_MASK
    }

    /// 按固定顺序列出尚缺的分段。
    pub fn missing_segments(&self) -> Vec<WarpSegment> {
        WarpSegment::ALL
            .into_iter()
            .filter(|&s| !self.has_segment(s))
            .collect()
    }

    /// 是否已装齐全部 4 个分段。
    pub fn all_segments_installed(&self) -> bool {
        (self.segments_mask & ALL_SEGMENTS_MASK) == ALL_SEGMENTS_MASK
    }

    /// 向核心装入星核燃料（饱和加法防溢出）。
    pub fn add_fuel(&mut self, count: u64) {
        self.fuel = self.fuel.saturating_add(count);
    }

    /// 当前核心内已装填的星核燃料份数。
    pub fn fuel(&self) -> u64 {
        self.fuel
    }

    /// 验收、试点火与充能的进度。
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

    /// 眼下该走的一步。装上一段就能先吊装验收这一段；试点火以后要等四段验收完、燃料装够。
    pub fn step(&self) -> Option<WarpStep> {
        if self.activated_at_ms.is_some() {
            return None;
        }
        let step = self.commission.step(self.segments_mask());
        step.filter(|s| {
            matches!(s, WarpStep::Hoist(_) | WarpStep::Check(_))
                || self.all_segments_installed() && self.fuel >= WARP_FUEL_REQUIRED
        })
    }

    /// 这一步实际要多少功率。
    pub fn power_of(&self, step: WarpStep) -> u64 {
        step.power_with(self.light, self.aids.surge)
    }

    /// 这一步实际要多久，毫秒。
    pub fn duration_of(&self, step: WarpStep) -> u64 {
        step.duration_with(self.light, self.aids.surge)
    }

    /// 眼下走不动的原因；返回 `None` 表示正在推进。
    pub fn blocked(&self, grid_tier: u8, powered: bool) -> Option<WarpGateBlocked> {
        if self.activated_at_ms.is_some() {
            return Some(WarpGateBlocked::AlreadyActivated);
        }
        let Some(step) = self.step() else {
            let missing = ALL_SEGMENTS_MASK & !self.segments_mask;
            return Some(if missing != 0 {
                WarpGateBlocked::MissingSegments(missing)
            } else {
                WarpGateBlocked::Fuel {
                    missing: WARP_FUEL_REQUIRED.saturating_sub(self.fuel),
                }
            });
        };
        if let Some(side) = step.missing_aid(self.aids) {
            return Some(match step {
                WarpStep::Hoist(_) => WarpGateBlocked::NoCrane(side),
                _ => WarpGateBlocked::NoChiller(side),
            });
        }
        if grid_tier < WARP_POWER_TIER {
            return Some(WarpGateBlocked::PowerTier {
                need: WARP_POWER_TIER,
                have: grid_tier,
            });
        }
        (!powered).then_some(WarpGateBlocked::Unpowered)
    }

    /// 在给定电网档位下当前需要申请的功率（每秒单位数）。
    pub fn power_demand(&self, grid_tier: u8) -> u64 {
        if grid_tier < WARP_POWER_TIER {
            return 0;
        }
        if self.voyage.running {
            return VOYAGE_POWER;
        }
        let ready = |s: &WarpStep| s.missing_aid(self.aids).is_none();
        self.step().filter(ready).map_or(0, |s| self.power_of(s))
    }

    /// 照现在的条件，多少毫秒后要换步、退步、回港或激活。
    pub fn next_change_ms(&self, held: bool, buffered: bool) -> Option<u64> {
        if self.voyage.running {
            return held.then(|| (VOYAGE_MS - self.voyage.at_ms).max(1));
        }
        let step = self.step()?;
        let held = held && step.missing_aid(self.aids).is_none();
        let duration = self.duration_of(step);
        self.commission
            .next_change_ms(step, duration, held, buffered)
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
            return dt_ms - used;
        }
        let Some(step) = self.step() else { return 0 };
        let held = held && step.missing_aid(self.aids).is_none();
        if let Some(seg) = self.commission.pass(step, used, held, used == change) {
            // 吊到一半掉下来，尺寸走样：从门架上退下来返工。
            self.segments_mask &= !seg.bit();
            self.rework |= seg.bit();
            if seg == WarpSegment::Structure {
                self.light = false;
            }
        }
        if self.commission.stage == commission::CHARGE_STAGES {
            self.fuel -= WARP_FUEL_REQUIRED;
            self.activated_at_ms = Some(from_ms + used);
        }
        dt_ms - used
    }

    /// 导出可存档快照。
    pub fn save(&self) -> WarpGateSaved {
        WarpGateSaved {
            segments_mask: self.segments_mask(),
            light: self.light,
            rework: self.rework,
            voyage: self.voyage,
            fuel: self.fuel,
            commission: self.commission,
            activated_at_ms: self.activated_at_ms,
        }
    }

    /// 从存档快照恢复；非法掩码或越界进度会被拒绝并返回 `Err`。
    pub fn load(&mut self, saved: WarpGateSaved) -> Result<(), String> {
        if saved.segments_mask & !ALL_SEGMENTS_MASK != 0 {
            return Err("跃迁门分段掩码含未知位".into());
        }
        if saved.rework & !ALL_SEGMENTS_MASK != 0 {
            return Err("跃迁门返工掩码含未知位".into());
        }
        saved.commission.check(saved.segments_mask)?;
        saved.voyage.check()?;
        self.light = saved.light;
        self.rework = saved.rework;
        self.voyage = saved.voyage;
        self.segments_mask = saved.segments_mask;
        self.fuel = saved.fuel;
        self.commission = saved.commission;
        self.activated_at_ms = saved.activated_at_ms;
        Ok(())
    }
}
