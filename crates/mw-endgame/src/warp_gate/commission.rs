//! 跃迁门从装好到点亮的几步：逐段吊装和验收、低功率试点火、十二扇区场形校准、五级充能。数值暂定。
//!
//! 断电或工装撤走先累积断供时间，恢复后按同样快慢退回去。累积满了就退步：吊装中的分段走样
//! 返工，验收和试点火从头来，校准退一个扇区，充能退回上一级。分段和燃料都不会丢。
//! 门下放场缓冲器能多撑十倍时间。

use super::{Aids, WarpSegment, ALL_SEGMENTS_MASK};

/// 场形校准分几个扇区。
pub const SECTORS: u8 = 12;
/// 充能分几级。
pub const CHARGE_STAGES: u8 = 5;
/// 没有场缓冲器时，断供累积多久退一步。
pub const LAPSE_MS: u64 = 3_000;
/// 有场缓冲器时，断供累积多久退一步。
pub const LAPSE_BUFFERED_MS: u64 = 30_000;
/// 复合陶瓷轻结构段让每一级充能多要的功率。
const LIGHT_EXTRA_POWER: u64 = 400;

/// 正在走的一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpStep {
    /// 把一个分段吊上门架。
    Hoist(WarpSegment),
    /// 验收一个分段。
    Check(WarpSegment),
    /// 试点火。
    Trial,
    /// 场形校准，值为第几个扇区，`0..SECTORS`。
    Calibrate(u8),
    /// 充能，值为第几级，`0..CHARGE_STAGES`。
    Charge(u8),
}

impl WarpStep {
    /// 基础功率，每秒单位。轻结构段和蓄能组的影响见 [`Self::power_with`]。
    pub fn power(self) -> u64 {
        match self {
            WarpStep::Hoist(_) => 500,
            WarpStep::Check(WarpSegment::Structure) => 400,
            WarpStep::Check(WarpSegment::Control) => 600,
            WarpStep::Check(WarpSegment::Assembly) => 800,
            // 能源段验收就是带载测试，先验一遍电网撑不撑得住充能的中段。
            WarpStep::Check(WarpSegment::Power) => 1_500,
            WarpStep::Trial => 1_000,
            WarpStep::Calibrate(_) => 900,
            WarpStep::Charge(stage) => 800 + 300 * u64::from(stage),
        }
    }

    /// 计入轻结构段和蓄能组之后的功率：轻段点火更费电，蓄能组快充功率翻倍。
    pub fn power_with(self, light: bool, surge: bool) -> u64 {
        let base = self.power();
        match self {
            WarpStep::Charge(_) => {
                let need = base + u64::from(light) * LIGHT_EXTRA_POWER;
                need * if surge { 2 } else { 1 }
            }
            _ => base,
        }
    }

    /// 要多久，毫秒：轻结构段吊得快一倍，蓄能组让每级充能快一倍。
    pub fn duration_with(self, light: bool, surge: bool) -> u64 {
        match self {
            WarpStep::Hoist(WarpSegment::Structure) if light => 15_000,
            WarpStep::Hoist(_) => 30_000,
            WarpStep::Check(_) => 20_000,
            WarpStep::Trial => 15_000,
            WarpStep::Calibrate(_) => 5_000,
            WarpStep::Charge(_) if surge => 6_000,
            WarpStep::Charge(_) => 12_000,
        }
    }

    /// 这一步缺工装时，缺的吊机或冷源应该摆在哪个分段的方位上。
    pub fn missing_aid(self, aids: Aids) -> Option<WarpSegment> {
        let (have, side) = match self {
            WarpStep::Hoist(seg) => (aids.cranes, seg),
            WarpStep::Calibrate(sector) => {
                let side = usize::from(sector / (SECTORS / 4)) % 4;
                (aids.chillers, WarpSegment::ALL[side])
            }
            _ => return None,
        };
        (have & side.bit() == 0).then_some(side)
    }
}

/// 几步的进度，字段就是存档内容。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Commission {
    /// 吊上门架的分段掩码。
    pub hoisted: u8,
    /// 验收过的分段掩码。
    pub checked: u8,
    /// 正在吊装或验收的分段；中途装上别的分段也不换。
    pub testing: Option<WarpSegment>,
    /// 试点火成了没有。
    pub trial: bool,
    /// 校准过的扇区数。
    pub sector: u8,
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
            Some(seg) if self.hoisted & seg.bit() == 0 => Some(WarpStep::Hoist(seg)),
            Some(seg) => Some(WarpStep::Check(seg)),
            None if self.checked != ALL_SEGMENTS_MASK => None,
            None if !self.trial => Some(WarpStep::Trial),
            None if self.sector < SECTORS => Some(WarpStep::Calibrate(self.sector)),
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

    /// 这一步还没起步时，有没有上一个扇区或上一级可退。
    fn has_previous(&self, step: WarpStep) -> bool {
        match step {
            WarpStep::Calibrate(_) => self.sector > 0,
            WarpStep::Charge(_) => self.stage > 0,
            _ => false,
        }
    }

    pub(super) fn next_change_ms(
        &self,
        step: WarpStep,
        duration: u64,
        held: bool,
        buffered: bool,
    ) -> Option<u64> {
        if held {
            Some(duration.saturating_sub(self.at_ms).max(1))
        } else if self.at_ms == 0 && !self.has_previous(step) {
            // 还没开始，没有可退的。
            None
        } else {
            let limit = Self::lapse_limit(buffered);
            Some(limit.saturating_sub(self.lapse_ms).max(1))
        }
    }

    /// 走过 `ms` 毫秒，`done` 表示正好走到该变的那一刻。吊装中走样时返回那个分段。
    pub(super) fn pass(
        &mut self,
        step: WarpStep,
        ms: u64,
        held: bool,
        done: bool,
    ) -> Option<WarpSegment> {
        if !held {
            self.lapse_ms += ms;
            if !done {
                return None;
            }
            self.lapse_ms = 0;
            // 这一步还没起步才退到上一个扇区、上一级。
            if self.at_ms == 0 {
                match step {
                    WarpStep::Calibrate(_) => self.sector = self.sector.saturating_sub(1),
                    WarpStep::Charge(_) => self.stage = self.stage.saturating_sub(1),
                    _ => {}
                }
            }
            self.at_ms = 0;
            if let WarpStep::Hoist(seg) = step {
                self.testing = None;
                return Some(seg);
            }
            return None;
        }
        self.lapse_ms = self.lapse_ms.saturating_sub(ms);
        self.at_ms += ms;
        if let WarpStep::Hoist(seg) | WarpStep::Check(seg) = step {
            self.testing = Some(seg);
        }
        if !done {
            return None;
        }
        self.at_ms = 0;
        match step {
            WarpStep::Hoist(seg) => self.hoisted |= seg.bit(),
            WarpStep::Check(seg) => {
                self.checked |= seg.bit();
                self.testing = None;
            }
            WarpStep::Trial => self.trial = true,
            WarpStep::Calibrate(_) => self.sector += 1,
            WarpStep::Charge(_) => self.stage += 1,
        }
        None
    }

    /// 核对读档内容是否合法。
    pub(super) fn check(&self, installed: u8) -> Result<(), String> {
        let tested = self.testing.map_or(0, WarpSegment::bit);
        let all = self.checked == ALL_SEGMENTS_MASK;
        let order = (self.hoisted | self.checked | tested) & !installed == 0
            && self.checked & !self.hoisted == 0
            && self.checked & tested == 0
            && (all || !self.trial)
            && (self.trial || self.sector == 0)
            && (self.sector == SECTORS || self.stage == 0);
        let longest = WarpStep::Hoist(WarpSegment::Power).duration_with(false, false);
        if order
            && self.sector <= SECTORS
            && self.stage <= CHARGE_STAGES
            && self.at_ms < longest
            && self.lapse_ms < LAPSE_BUFFERED_MS
        {
            Ok(())
        } else {
            Err("跃迁门吊装、校准或充能进度越界".into())
        }
    }
}
