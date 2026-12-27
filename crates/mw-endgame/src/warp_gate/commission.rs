//! 合环以后到点亮的几步：低功率试点火、五级充能。数值暂定。
//!
//! 断电先累积断供时间，恢复后按同样快慢退回去。累积满了就退步：试点火从头来，充能退回
//! 上一级。扇区和燃料都不会丢。门下放场缓冲器能多撑十倍时间。扇区的吊装和单独试见
//! [`super::ring`]。

/// 充能分几级。
pub const CHARGE_STAGES: u8 = 5;
/// 没有场缓冲器时，断供累积多久退一步。
pub const LAPSE_MS: u64 = 3_000;
/// 有场缓冲器时，断供累积多久退一步。
pub const LAPSE_BUFFERED_MS: u64 = 30_000;

/// 正在走的一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpStep {
    /// 把扇区件吊到某个环位。
    Hoist(u8),
    /// 单独试某个环位的扇区。
    Check(u8),
    /// 试点火。
    Trial,
    /// 充能，值为第几级，`0..CHARGE_STAGES`。
    Charge(u8),
}

impl WarpStep {
    /// 合环后这一步的功率；`surge` 是有没有蓄能组（充能快一倍、功率翻倍）。
    pub fn power_with(self, surge: bool) -> u64 {
        match self {
            WarpStep::Charge(stage) => {
                (800 + 300 * u64::from(stage)) * if surge { 2 } else { 1 }
            }
            _ => 1_000,
        }
    }

    /// 合环后这一步要多久，毫秒。
    pub fn duration_with(self, surge: bool) -> u64 {
        match self {
            WarpStep::Charge(_) if surge => 6_000,
            WarpStep::Charge(_) => 12_000,
            _ => 15_000,
        }
    }
}

/// 合环后的进度，字段就是存档内容。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Commission {
    /// 试点火成了没有。
    pub trial: bool,
    /// 充满的级数。
    pub stage: u8,
    /// 这一步已走的毫秒数。
    pub at_ms: u64,
    /// 累积的断供毫秒数。
    pub lapse_ms: u64,
}

impl Commission {
    pub(super) fn step(&self) -> WarpStep {
        if self.trial {
            WarpStep::Charge(self.stage)
        } else {
            WarpStep::Trial
        }
    }

    /// 断供累积多久退一步。
    pub fn lapse_limit(buffered: bool) -> u64 {
        if buffered {
            LAPSE_BUFFERED_MS
        } else {
            LAPSE_MS
        }
    }

    pub(super) fn next_change_ms(&self, duration: u64, held: bool, buffered: bool) -> Option<u64> {
        if held {
            Some(duration.saturating_sub(self.at_ms).max(1))
        } else if self.at_ms == 0 && self.stage == 0 {
            // 还没开始，没有可退的。
            None
        } else {
            let limit = Self::lapse_limit(buffered);
            Some(limit.saturating_sub(self.lapse_ms).max(1))
        }
    }

    /// 走过 `ms` 毫秒，`done` 表示正好走到该变的那一刻。
    pub(super) fn pass(&mut self, ms: u64, held: bool, done: bool) {
        if !held {
            self.lapse_ms += ms;
            if done {
                self.lapse_ms = 0;
                // 这一步还没起步才退到上一级。
                if self.at_ms == 0 {
                    self.stage = self.stage.saturating_sub(1);
                }
                self.at_ms = 0;
            }
            return;
        }
        self.lapse_ms = self.lapse_ms.saturating_sub(ms);
        self.at_ms += ms;
        if done {
            self.at_ms = 0;
            if self.trial {
                self.stage += 1;
            } else {
                self.trial = true;
            }
        }
    }

    /// 核对读档内容是否合法；`closed` 是环合上没有。
    pub(super) fn check(&self, closed: bool) -> Result<(), String> {
        let order = (closed || (!self.trial && self.at_ms == 0))
            && (self.trial || self.stage == 0)
            && self.stage <= CHARGE_STAGES
            && self.at_ms < WarpStep::Trial.duration_with(false)
            && self.lapse_ms < LAPSE_BUFFERED_MS;
        order
            .then_some(())
            .ok_or_else(|| "跃迁门点火进度越界".into())
    }
}
