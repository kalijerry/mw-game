//! 跃迁门（工业终局终点，见设计决议）：4 个模块化分段、星核燃料与高档电网激活判定。
//!
//! 本模块为纯规则：只使用整数毫秒游戏时间，不读取墙钟或线程；与巨构分档提量
//! （`endgame_scale`）解耦，使单人生存与自动代玩均可可达地完成跃迁门激活并触发通关。

/// 激活一次跃迁门所需的星核燃料份数（单人生存与代玩可达）。
pub const WARP_FUEL_REQUIRED: u64 = 10;
/// 激活跃迁门所需的最低电网档位（五档为常规生存最高可发电档位，兼容六七档）。
pub const WARP_POWER_TIER: u8 = 5;
/// 激活充能阶段的电网功率需求，单位每秒。
pub const WARP_POWER_PER_S: u64 = 1_000;
/// 满额供电下从就绪到完成跃迁激活的充能时长，毫秒。
pub const WARP_CHARGE_MS: u64 = 10_000;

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

/// 跃迁门当前所处的生命周期阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpGatePhase {
    /// 正在装配分段或装填燃料。
    Assembling,
    /// 分段与燃料齐全，等待高档供电启动充能。
    Ready,
    /// 正在充能，值为已充能毫秒数（`0 < progress_ms < WARP_CHARGE_MS`）。
    Charging {
        /// 当前已累计的充能毫秒数。
        progress_ms: u64,
    },
    /// 已激活通关，记录首次激活时刻（游戏毫秒）。
    Activated {
        /// 首次完成激活的游戏毫秒时刻。
        at_ms: u64,
    },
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
    /// 已累计的充能毫秒数。
    pub charge_ms: u64,
    /// 首次激活完成的游戏毫秒时刻。
    pub activated_at_ms: Option<u64>,
}

/// 单座跃迁门核心的纯规则状态机。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WarpGateState {
    segments_mask: u8,
    fuel: u64,
    charge_ms: u64,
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

    /// 当前已累计的充能毫秒数。
    pub fn charge_ms(&self) -> u64 {
        self.charge_ms
    }

    /// 是否已完成激活。
    pub fn is_activated(&self) -> bool {
        self.activated_at_ms.is_some()
    }

    /// 首次激活完成的游戏毫秒时刻。
    pub fn activated_at_ms(&self) -> Option<u64> {
        self.activated_at_ms
    }

    /// 当前阶段。
    pub fn phase(&self) -> WarpGatePhase {
        if let Some(at_ms) = self.activated_at_ms {
            WarpGatePhase::Activated { at_ms }
        } else if self.charge_ms > 0 {
            WarpGatePhase::Charging {
                progress_ms: self.charge_ms,
            }
        } else if self.all_segments_installed() && self.fuel >= WARP_FUEL_REQUIRED {
            WarpGatePhase::Ready
        } else {
            WarpGatePhase::Assembling
        }
    }

    /// 检查当前无法充能的原因；返回 `None` 表示条件齐全且可充能。
    pub fn blocked(&self, grid_tier: u8, powered: bool) -> Option<WarpGateBlocked> {
        if self.activated_at_ms.is_some() {
            return Some(WarpGateBlocked::AlreadyActivated);
        }
        let missing_mask = ALL_SEGMENTS_MASK & !self.segments_mask;
        if missing_mask != 0 {
            return Some(WarpGateBlocked::MissingSegments(missing_mask));
        }
        if self.fuel < WARP_FUEL_REQUIRED {
            return Some(WarpGateBlocked::Fuel {
                missing: WARP_FUEL_REQUIRED - self.fuel,
            });
        }
        if grid_tier < WARP_POWER_TIER {
            return Some(WarpGateBlocked::PowerTier {
                need: WARP_POWER_TIER,
                have: grid_tier,
            });
        }
        if !powered {
            return Some(WarpGateBlocked::Unpowered);
        }
        None
    }

    /// 在给定电网档位下当前需要申请的功率（每秒单位数）。
    pub fn power_demand(&self, grid_tier: u8) -> u64 {
        let ready = self.activated_at_ms.is_none()
            && self.all_segments_installed()
            && self.fuel >= WARP_FUEL_REQUIRED
            && grid_tier >= WARP_POWER_TIER;
        if ready {
            WARP_POWER_PER_S
        } else {
            0
        }
    }

    /// 按游戏时间推进充能状态。仅在本次调用恰好跨过激活阈值时返回 `true`（幂等）。
    ///
    /// 断电或档位不足时进度保留不退回；激活瞬间消耗 [`WARP_FUEL_REQUIRED`] 份燃料并锁定 `now_ms`。
    pub fn advance(&mut self, now_ms: u64, dt_ms: u64, grid_tier: u8, powered: bool) -> bool {
        if dt_ms == 0 || self.blocked(grid_tier, powered).is_some() {
            return false;
        }
        let next = self.charge_ms.saturating_add(dt_ms).min(WARP_CHARGE_MS);
        self.charge_ms = next;
        if next >= WARP_CHARGE_MS {
            self.fuel = self.fuel.saturating_sub(WARP_FUEL_REQUIRED);
            self.activated_at_ms = Some(now_ms);
            return true;
        }
        false
    }

    /// 导出可存档快照。
    pub fn save(&self) -> WarpGateSaved {
        WarpGateSaved {
            segments_mask: self.segments_mask(),
            fuel: self.fuel,
            charge_ms: self.charge_ms,
            activated_at_ms: self.activated_at_ms,
        }
    }

    /// 从存档快照恢复；非法掩码或超限充能值会被拒绝并返回 `Err`。
    pub fn load(&mut self, saved: WarpGateSaved) -> Result<(), String> {
        if saved.segments_mask & !ALL_SEGMENTS_MASK != 0 {
            return Err("跃迁门分段掩码含未知位".into());
        }
        if saved.charge_ms > WARP_CHARGE_MS {
            return Err("跃迁门充能进度超过上限".into());
        }
        self.segments_mask = saved.segments_mask;
        self.fuel = saved.fuel;
        self.charge_ms = saved.charge_ms;
        self.activated_at_ms = saved.activated_at_ms;
        Ok(())
    }
}
