//! 盾牌格挡值、扇面判定、自动收盾与延迟回复规则。

/// 默认盾牌格挡值上限。
pub const SHIELD_MAX: u32 = 100;
/// 每格挡 1 点伤害消耗的格挡值。
pub const BLOCK_COST: u32 = 5;
/// 放下盾牌后开始回复格挡值的延迟（游戏毫秒）。
pub const REGEN_DELAY_MS: u64 = 1_000;
/// 延迟结束后每秒回复的格挡值。
pub const REGEN_PER_S: u32 = 25;

/// 盾牌运行状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shield {
    pub(crate) max: u32,
    pub(crate) value: u32,
    pub(crate) raised: bool,
    pub(crate) lowered_at_ms: u64,
    pub(crate) needs_release: bool,
}
/// 单次格挡结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockOutcome {
    /// 成功格挡的伤害。
    pub blocked: u32,
    /// 穿透至护甲或生命的伤害。
    pub passed: u32,
    /// 是否因格挡值不足而自动放下盾牌。
    pub auto_lowered: bool,
}
/// 举盾失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaiseError {
    /// 自动破盾后需先松键放盾再重新举盾。
    NeedsRelease,
    /// 当前格挡值不足以抵挡 1 点伤害。
    Empty,
}

fn in_front(facing: (i32, i32), from: (i32, i32)) -> bool {
    let (x, z) = (i64::from(facing.0), i64::from(facing.1));
    let (a, b) = (i64::from(from.0), i64::from(from.1));
    // Two MIN*MIN products can sum to 2^63. Saturation still includes
    // every representable cross product on this positive boundary.
    let dot = (x * a).saturating_add(z * b);
    let cross = x * b - z * a;
    dot > 0 && cross.unsigned_abs() <= dot as u64
}

impl Shield {
    /// 新建一面满格挡值且处于放下状态的盾牌。
    pub fn new(max: u32) -> Self {
        Self {
            max,
            value: max,
            raised: false,
            lowered_at_ms: 0,
            needs_release: false,
        }
    }
    /// 返回格挡值上限。
    pub fn max(&self) -> u32 {
        self.max
    }
    /// 返回未结算延迟回复前的原始格挡值。
    pub fn raw_value(&self) -> u32 {
        self.value
    }
    /// 是否正在举盾。
    pub fn is_raised(&self) -> bool {
        self.raised
    }
    /// 返回最近一次放下盾牌的游戏时刻（毫秒）。
    pub fn lowered_at_ms(&self) -> u64 {
        self.lowered_at_ms
    }
    /// 自动破盾后是否仍需松键解除锁定。
    pub fn needs_release(&self) -> bool {
        self.needs_release
    }
    /// 尝试举盾；锁定未解除或格挡值不足时返回错误。
    pub fn raise(&mut self, now_ms: u64) -> Result<(), RaiseError> {
        if self.needs_release {
            return Err(RaiseError::NeedsRelease);
        }
        let value = self.value_at(now_ms);
        if value < BLOCK_COST {
            return Err(RaiseError::Empty);
        }
        self.value = value;
        self.raised = true;
        Ok(())
    }
    /// 放下盾牌并解除自动破盾锁定。
    pub fn lower(&mut self, now_ms: u64) {
        if self.raised {
            self.lowered_at_ms = now_ms;
        }
        self.raised = false;
        self.needs_release = false;
    }
    /// 计算在 `now_ms` 时刻含延迟回复后的可用格挡值。
    pub fn value_at(&self, now_ms: u64) -> u32 {
        if self.raised {
            return self.value;
        }
        let ticks = now_ms
            .saturating_sub(self.lowered_at_ms)
            .saturating_sub(REGEN_DELAY_MS)
            / 1000;
        (u64::from(self.value) + ticks * u64::from(REGEN_PER_S)).min(u64::from(self.max)) as u32
    }
    /// 返回当前移速百分比（举盾为 50%，放下为 100%）。
    pub fn move_speed_percent(&self) -> u32 {
        if self.raised {
            50
        } else {
            100
        }
    }
    /// 结算一次来自 `from` 方向攻击的格挡效果。
    pub fn block(
        &mut self,
        dmg: u32,
        facing: (i32, i32),
        from: (i32, i32),
        now_ms: u64,
    ) -> BlockOutcome {
        let blocked = if self.raised && in_front(facing, from) {
            dmg.min(self.value / BLOCK_COST)
        } else {
            0
        };
        self.value -= blocked * BLOCK_COST;
        let auto_lowered = self.raised && self.value < BLOCK_COST;
        if auto_lowered {
            self.lower(now_ms);
            self.needs_release = true;
        }
        BlockOutcome {
            blocked,
            passed: dmg - blocked,
            auto_lowered,
        }
    }
}
