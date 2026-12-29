//! 高空协作浮翼坐骑与水下鹦鹉螺坐骑规则。

use mw_coord::Coord;

/// 高空浮翼坐骑最大乘员数。
pub const GLIDER_SEAT_CAP: usize = 4;
/// 挽具可选颜色数量。
pub const HARNESS_COLOR_COUNT: u8 = 16;
/// 浮翼顶面平台水平半宽（毫米，4×4 格）。
pub const GLIDER_DECK_HALF_WIDTH_MM: i64 = 2_000;
/// 浮翼顶面高度（毫米，4 格）。
pub const GLIDER_DECK_TOP_MM: i64 = 4_000;
/// 顶面站立竖直容差（毫米）。
pub const GLIDER_DECK_TOLERANCE_MM: i64 = 250;
/// 浮翼平飞巡航基准速度（毫格/秒）。
pub const GLIDER_CRUISE_SPEED_MILLI: u32 = 4_800;

/// 鹦鹉螺冲刺蓄满时间（毫秒）。
pub const SHELL_DASH_CHARGE_MS: u32 = 600;
/// 鹦鹉螺冲刺冷却时间（毫秒）。
pub const SHELL_DASH_COOLDOWN_MS: u32 = 1_500;
/// 鹦鹉螺水下巡游速度（毫格/秒）。
pub const SHELL_BASE_SPEED_MILLI: u32 = 9_500;
/// 鹦鹉螺冲刺峰值速度（毫格/秒）。
pub const SHELL_DASH_BURST_MILLI: u32 = 19_000;

/// 16 色挽具编号（`0..16`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HarnessColor(u8);

impl HarnessColor {
    /// 构造合法挽具色号。
    pub const fn new(code: u8) -> Option<Self> {
        if code < HARNESS_COLOR_COUNT {
            Some(Self(code))
        } else {
            None
        }
    }
    /// 获取原始色号。
    pub const fn code(self) -> u8 {
        self.0
    }
}

/// 高空浮翼登乘错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GliderError {
    /// 未穿戴挽具。
    NoHarness,
    /// 已满 4 座。
    SeatFull,
    /// 玩家已在坐骑上。
    DuplicateRider,
}

/// 高空协作浮翼坐骑状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkyGliderState {
    /// 装备的挽具颜色。
    pub harness: Option<HarnessColor>,
    /// 骑乘玩家列表（首位为驾驶员，上限 4 名）。
    pub riders: Vec<u64>,
    /// 底面中心世界坐标（64 位 `Coord`，毫米）。
    pub pos_mm: [Coord; 3],
}

impl SkyGliderState {
    /// 创建未装备挽具的高空浮翼坐骑。
    pub const fn new(pos_mm: [Coord; 3]) -> Self {
        Self {
            harness: None,
            riders: Vec::new(),
            pos_mm,
        }
    }
    /// 穿戴或更换挽具。
    pub fn equip_harness(&mut self, color: HarnessColor) -> Option<HarnessColor> {
        self.harness.replace(color)
    }
    /// 卸下挽具并清空乘客。
    pub fn remove_harness(&mut self) -> Option<HarnessColor> {
        self.riders.clear();
        self.harness.take()
    }
    /// 玩家登乘；返回座位索引（`0` 为驾驶员）。
    pub fn board(&mut self, rider_id: u64) -> Result<usize, GliderError> {
        if self.harness.is_none() {
            return Err(GliderError::NoHarness);
        }
        if self.riders.contains(&rider_id) {
            return Err(GliderError::DuplicateRider);
        }
        if self.riders.len() >= GLIDER_SEAT_CAP {
            return Err(GliderError::SeatFull);
        }
        let seat = self.riders.len();
        self.riders.push(rider_id);
        Ok(seat)
    }
    /// 玩家离座；驾驶员离开后由顺位下一名接管。
    pub fn disembark(&mut self, rider_id: u64) -> bool {
        self.riders
            .iter()
            .position(|&id| id == rider_id)
            .map(|i| self.riders.remove(i))
            .is_some()
    }
    /// 当前驾驶员。
    pub fn pilot(&self) -> Option<u64> {
        self.riders.first().copied()
    }
    /// 是否处于无人驾驶悬停施工平台状态。
    pub fn is_hover_platform(&self) -> bool {
        self.riders.is_empty()
    }
    /// 判断脚底毫米坐标能否站立在无人悬停顶面。
    pub fn can_stand_on_deck(&self, feet_mm: [Coord; 3]) -> bool {
        if !self.is_hover_platform() {
            return false;
        }
        let dx = (i128::from(feet_mm[0]) - i128::from(self.pos_mm[0])).unsigned_abs();
        let dz = (i128::from(feet_mm[2]) - i128::from(self.pos_mm[2])).unsigned_abs();
        let deck_y = i128::from(self.pos_mm[1]) + i128::from(GLIDER_DECK_TOP_MM);
        let dy = (i128::from(feet_mm[1]) - deck_y).unsigned_abs();
        dx <= GLIDER_DECK_HALF_WIDTH_MM as u128
            && dz <= GLIDER_DECK_HALF_WIDTH_MM as u128
            && dy <= GLIDER_DECK_TOLERANCE_MM as u128
    }
}

/// 鹦鹉螺变体类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShellVariant {
    /// 活体鹦鹉螺。
    Living,
    /// 亡灵鹦鹉螺变体。
    Undead,
}

/// 鹦鹉螺护甲阶数。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShellArmorTier {
    /// 无护甲。
    None,
    /// 铜阶。
    Copper,
    /// 铁阶。
    Iron,
    /// 金阶。
    Gold,
    /// 晶阶。
    Crystal,
    /// 升阶防火顶阶。
    Fireproof,
}

impl ShellArmorTier {
    /// 防护点数。
    pub const fn defense_points(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Copper => 4,
            Self::Iron => 5,
            Self::Gold => 7,
            Self::Crystal => 11,
            Self::Fireproof => 14,
        }
    }
    /// 是否防火（仅顶阶）。
    pub const fn fire_resistant(self) -> bool {
        matches!(self, Self::Fireproof)
    }
    /// 阶数序号（`0..=5`）。
    pub const fn tier_rank(self) -> u8 {
        self as u8
    }
}

/// 鹦鹉螺冲刺推进结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DashOutcome {
    /// 未骑乘或不在水中。
    Unavailable,
    /// 冷却期（剩余毫秒数）。
    Cooldown {
        /// 剩余冷却毫秒。
        remaining_ms: u32,
    },
    /// 蓄力中（千分比进度）。
    Charging {
        /// 蓄力进度（`0..=1000`）。
        progress_per_mille: u16,
    },
    /// 蓄满就绪。
    Ready,
    /// 已发射冲刺（峰值速度毫格/秒）。
    Launched {
        /// 冲刺峰值速度（毫格/秒）。
        speed_milli: u32,
    },
}

/// 水下鹦鹉螺坐骑状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TideShellState {
    /// 变体类型。
    pub variant: ShellVariant,
    /// 护甲阶数。
    pub armor: ShellArmorTier,
    /// 当前骑手编号。
    pub rider: Option<u64>,
    /// 已蓄力时间（毫秒）。
    pub charge_ms: u32,
    /// 剩余冷却时间（毫秒）。
    pub cooldown_ms: u32,
}

impl TideShellState {
    /// 创建未骑乘、无护甲的鹦鹉螺。
    pub const fn new(variant: ShellVariant) -> Self {
        Self {
            variant,
            armor: ShellArmorTier::None,
            rider: None,
            charge_ms: 0,
            cooldown_ms: 0,
        }
    }
    /// 穿戴或替换护甲。
    pub fn equip_armor(&mut self, tier: ShellArmorTier) -> ShellArmorTier {
        std::mem::replace(&mut self.armor, tier)
    }
    /// 骑乘上座。
    pub fn board(&mut self, rider_id: u64) -> bool {
        if self.rider.is_some() {
            return false;
        }
        self.rider = Some(rider_id);
        true
    }
    /// 下坐骑并清空蓄力。
    pub fn disembark(&mut self) -> Option<u64> {
        self.charge_ms = 0;
        self.rider.take()
    }
    /// 水下骑乘期间保持氧气不溺水。
    pub const fn preserves_breath(&self, submerged: bool) -> bool {
        submerged && self.rider.is_some()
    }
    /// 按游戏时间推进冲刺蓄力与冷却。
    pub fn step_dash(
        &mut self,
        holding: bool,
        release: bool,
        underwater: bool,
        dt_ms: u32,
    ) -> DashOutcome {
        if self.cooldown_ms > 0 {
            self.cooldown_ms = self.cooldown_ms.saturating_sub(dt_ms);
            if self.cooldown_ms > 0 {
                return DashOutcome::Cooldown {
                    remaining_ms: self.cooldown_ms,
                };
            }
        }
        if self.rider.is_none() || !underwater {
            self.charge_ms = 0;
            return DashOutcome::Unavailable;
        }
        if release && self.charge_ms >= SHELL_DASH_CHARGE_MS {
            self.charge_ms = 0;
            self.cooldown_ms = SHELL_DASH_COOLDOWN_MS;
            return DashOutcome::Launched {
                speed_milli: SHELL_DASH_BURST_MILLI,
            };
        }
        if holding {
            self.charge_ms = self
                .charge_ms
                .saturating_add(dt_ms)
                .min(SHELL_DASH_CHARGE_MS);
            if self.charge_ms >= SHELL_DASH_CHARGE_MS {
                return DashOutcome::Ready;
            }
            return DashOutcome::Charging {
                progress_per_mille: (self.charge_ms as u64 * 1000 / SHELL_DASH_CHARGE_MS as u64)
                    as u16,
            };
        }
        self.charge_ms = 0;
        DashOutcome::Unavailable
    }
}
