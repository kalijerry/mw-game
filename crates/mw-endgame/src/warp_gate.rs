//! 跃迁门（工业终局终点，见设计决议）：4 个分段、逐段验收、试点火和分级充能。
//!
//! 本模块为纯规则：只使用整数毫秒游戏时间，不读取墙钟或线程；与巨构分档提量
//! （`endgame_scale`）解耦，使单人生存与自动代玩均可可达地完成跃迁门激活并触发通关。
//!
//! 每一步要多少电、断电怎么退见 [`commission`]。

pub mod commission;
use commission::Commission;
pub use commission::WarpStep;

/// 激活一次跃迁门所需的星核燃料份数（单人生存与代玩可达）。
pub const WARP_FUEL_REQUIRED: u64 = 10;
/// 激活跃迁门所需的最低电网档位（五档为常规生存最高可发电档位，兼容六七档）。
pub const WARP_POWER_TIER: u8 = 5;
/// 跃迁门的 4 个模块化分段，分别对应不同工厂群的终局产出。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpSegment {
    /// 结构段（水泥基座、钢铁骨架、铝环壳、光学窗与耐压舱）。
    Structure,
    /// 能源段（铜母线、核电主电源、光伏备电、储能环与密封燃料）。
    Power,
    /// 控制段（控制芯片、处理模组、控制板、指挥屏与解算核心）。
    Control,
    /// 施工段（装配机器人、运输车队、高空吊装与轨道段发射）。
    Assembly,
}

impl WarpSegment {
    /// 全部 4 个分段的固定顺序。
    pub const ALL: [WarpSegment; 4] = [
        WarpSegment::Structure,
        WarpSegment::Power,
        WarpSegment::Control,
        WarpSegment::Assembly,
    ];

    /// 物品稳定键名（不含 `base:` 前缀）。
    pub fn item_key(self) -> &'static str {
        match self {
            WarpSegment::Structure => "warp_seg_structure",
            WarpSegment::Power => "warp_seg_power",
            WarpSegment::Control => "warp_seg_control",
            WarpSegment::Assembly => "warp_seg_assembly",
        }
    }

    /// 完整物品标识（含 `base:` 前缀）。
    pub fn item_id(self) -> &'static str {
        match self {
            WarpSegment::Structure => "base:warp_seg_structure",
            WarpSegment::Power => "base:warp_seg_power",
            WarpSegment::Control => "base:warp_seg_control",
            WarpSegment::Assembly => "base:warp_seg_assembly",
        }
    }

    /// 按稳定键名（允许带或不带 `base:` 前缀）反查分段。
    pub fn from_item_key(key: &str) -> Option<Self> {
        let bare = key.strip_prefix("base:").unwrap_or(key);
        Self::ALL.into_iter().find(|s| s.item_key() == bare)
    }

    /// 分段在位掩码中的比特位。
    pub fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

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

    /// 眼下该走的一步。装上一段就能先验收这一段；试点火和充能要等四段验收完、燃料装够。
    pub fn step(&self) -> Option<WarpStep> {
        if self.activated_at_ms.is_some() {
            return None;
        }
        let step = self.commission.step(self.segments_mask());
        step.filter(|s| {
            matches!(s, WarpStep::Check(_))
                || self.all_segments_installed() && self.fuel >= WARP_FUEL_REQUIRED
        })
    }

    /// 眼下走不动的原因；返回 `None` 表示正在推进。
    pub fn blocked(&self, grid_tier: u8, powered: bool) -> Option<WarpGateBlocked> {
        if self.activated_at_ms.is_some() {
            return Some(WarpGateBlocked::AlreadyActivated);
        }
        if self.step().is_none() {
            let missing = ALL_SEGMENTS_MASK & !self.segments_mask;
            return Some(if missing != 0 {
                WarpGateBlocked::MissingSegments(missing)
            } else {
                WarpGateBlocked::Fuel {
                    missing: WARP_FUEL_REQUIRED.saturating_sub(self.fuel),
                }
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
        let step = self.step().filter(|_| grid_tier >= WARP_POWER_TIER);
        step.map_or(0, WarpStep::power)
    }

    /// 照现在的条件，多少毫秒后要换步、退步或激活。
    pub fn next_change_ms(&self, held: bool, buffered: bool) -> Option<u64> {
        self.commission.next_change_ms(self.step()?, held, buffered)
    }

    /// 从 `from_ms` 起推进至多 `dt_ms` 毫秒，走到换步或退步就停下，返回没走完的毫秒数。
    ///
    /// `held` 是这段时间有没有拿足 [`Self::power_demand`] 的电。燃料到激活那一刻才扣。
    pub fn advance(&mut self, from_ms: u64, dt_ms: u64, held: bool, buffered: bool) -> u64 {
        let Some(step) = self.step() else { return 0 };
        let Some(change) = self.next_change_ms(held, buffered) else {
            return 0;
        };
        let used = dt_ms.min(change);
        if self.commission.pass(step, used, held, used == change) {
            self.fuel -= WARP_FUEL_REQUIRED;
            self.activated_at_ms = Some(from_ms + used);
        }
        dt_ms - used
    }

    /// 导出可存档快照。
    pub fn save(&self) -> WarpGateSaved {
        WarpGateSaved {
            segments_mask: self.segments_mask(),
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
        saved.commission.check(saved.segments_mask)?;
        self.segments_mask = saved.segments_mask;
        self.fuel = saved.fuel;
        self.commission = saved.commission;
        self.activated_at_ms = saved.activated_at_ms;
        Ok(())
    }
}
