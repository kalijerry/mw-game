//! 跃迁门从装好到点亮的几步：四段各自验收、低功率试点火、五级充能。数值暂定。
//!
//! 断电先累积断供时间，恢复供电后按同样快慢退回去。累积满了就退步：验收和试点火从头来，
//! 充能退回上一级。分段和燃料都不会丢。门下放场缓冲器能多撑十倍时间。

use super::{WarpSegment, ALL_SEGMENTS_MASK};

/// 充能分几级。
pub const CHARGE_STAGES: u8 = 5;
/// 没有场缓冲器时，断供累积多久退一步。
pub const LAPSE_MS: u64 = 3_000;
/// 有场缓冲器时，断供累积多久退一步。
pub const LAPSE_BUFFERED_MS: u64 = 30_000;

/// 正在走的一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpStep {
    /// 验收一个分段。
    Check(WarpSegment),
    /// 试点火。
    Trial,
    /// 充能，值为第几级，`0..CHARGE_STAGES`。
    Charge(u8),
}

impl WarpStep {
    /// 要的功率，每秒单位。充能从 800 每级加 300，末级 2,000；一路五档电源供得起。
    pub fn power(self) -> u64 {
        match self {
            WarpStep::Check(WarpSegment::Structure) => 400,
            WarpStep::Check(WarpSegment::Control) => 600,
            WarpStep::Check(WarpSegment::Assembly) => 800,
            // 能源段验收就是带载测试，先验一遍电网撑不撑得住充能的中段。
            WarpStep::Check(WarpSegment::Power) => 1_500,
            WarpStep::Trial => 1_000,
            WarpStep::Charge(stage) => 800 + 300 * u64::from(stage),
        }
    }

    /// 要多久，毫秒。
    pub fn duration_ms(self) -> u64 {
        match self {
            WarpStep::Check(_) => 20_000,
            WarpStep::Trial => 15_000,
            WarpStep::Charge(_) => 12_000,
        }
    }
}

/// 几步的进度，字段就是存档内容。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Commission {
    /// 验收过的分段掩码。
    pub checked: u8,
    /// 正在验收的分段；中途装上别的分段也不换。
    pub testing: Option<WarpSegment>,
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
    /// 装了 `installed` 这些分段时该走哪一步；没有可做的是空。
    pub(super) fn step(&self, installed: u8) -> Option<WarpStep> {
        let open = |s: &WarpSegment| installed & !self.checked & s.bit() != 0;
        let next = self.testing.or(WarpSegment::ALL.into_iter().find(open));
        match next {
            Some(seg) => Some(WarpStep::Check(seg)),
            None if self.checked != ALL_SEGMENTS_MASK => None,
            None if !self.trial => Some(WarpStep::Trial),
            None => Some(WarpStep::Charge(self.stage)),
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

    pub(super) fn next_change_ms(&self, step: WarpStep, held: bool, buffered: bool) -> Option<u64> {
        if held {
            Some(step.duration_ms().saturating_sub(self.at_ms).max(1))
        } else if self.at_ms == 0 && self.stage == 0 {
            // 还没开始，没有可退的。
            None
        } else {
            let limit = Self::lapse_limit(buffered);
            Some(limit.saturating_sub(self.lapse_ms).max(1))
        }
    }

    /// 走过 `ms` 毫秒，`done` 表示正好走到该变的那一刻。全部充满时返回真。
    pub(super) fn pass(&mut self, step: WarpStep, ms: u64, held: bool, done: bool) -> bool {
        if !held {
            self.lapse_ms += ms;
            if done {
                self.lapse_ms = 0;
                // 这一级还没起步才退到上一级。
                if self.at_ms == 0 {
                    self.stage = self.stage.saturating_sub(1);
                }
                self.at_ms = 0;
            }
            return false;
        }
        self.lapse_ms = self.lapse_ms.saturating_sub(ms);
        self.at_ms += ms;
        if let WarpStep::Check(seg) = step {
            self.testing = Some(seg);
        }
        if !done {
            return false;
        }
        self.at_ms = 0;
        match step {
            WarpStep::Check(seg) => {
                self.checked |= seg.bit();
                self.testing = None;
            }
            WarpStep::Trial => self.trial = true,
            WarpStep::Charge(_) => self.stage += 1,
        }
        self.stage == CHARGE_STAGES
    }

    /// 核对读档内容是否合法。
    pub(super) fn check(&self, installed: u8) -> Result<(), String> {
        let tested = self.testing.map_or(0, WarpSegment::bit);
        let all = self.checked == ALL_SEGMENTS_MASK;
        let order = (self.checked | tested) & !installed == 0
            && self.checked & tested == 0
            && (all || !self.trial)
            && (self.trial || self.stage == 0);
        let longest = WarpStep::Check(WarpSegment::Structure).duration_ms();
        if order
            && self.stage <= CHARGE_STAGES
            && self.at_ms < longest
            && self.lapse_ms < LAPSE_BUFFERED_MS
        {
            Ok(())
        } else {
            Err("跃迁门验收或充能进度越界".into())
        }
    }
}
