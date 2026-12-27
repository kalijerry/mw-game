//! 机床和公差：机床精度从哪来、够不够做一件零件、换产和搬运要多久。
//!
//! 公差等级 [`Grade`] 从 1 到 4，数字越大越精。一台机床的精度取它床身和丝杠里较差的
//! 一个（[`Grade::of_machine`]）；用它精加工能做出高一级的床身和丝杠，精度就这样一级级
//! 提上去。粗加工快一倍，精度掉一级。零件要求和实际精度的差距换成
//! [`mw_yield`] 的设备精度读数（[`reading`]），废品率按同一张表算。
//!
//! 车间布局：下一道工序的机床紧挨着是流水线，搬运不花时间；同种机床紧挨着是机群，
//! 换产快一半。[`overhead_ms`] 给出一批开工前要多花的时间。
//!
//! 本包不依赖世界、物品和机器。相同输入永远得到相同结果。
#![warn(missing_docs)]

use mw_yield::{Reading, PRECISION};

/// 公差等级，1 到 4，越大越精。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Grade(u8);

impl Grade {
    /// 最粗的一级：手工划线做出的机床。
    pub const COARSE: Grade = Grade(1);
    /// 最精的一级。
    pub const FINEST: Grade = Grade(4);

    /// 超出范围的数收进 1 到 4。
    pub fn new(value: u8) -> Self {
        Grade(value.clamp(Self::COARSE.0, Self::FINEST.0))
    }

    /// 等级数字。
    pub fn value(self) -> u8 {
        self.0
    }

    /// 机床精度取床身和丝杠里较差的一个。
    pub fn of_machine(bed: Grade, screw: Grade) -> Grade {
        bed.min(screw)
    }

    /// 这台机床精加工能做出的最好基准件（床身、丝杠、量块）：高一级。
    pub fn best_reference(self) -> Grade {
        Grade::new(self.0 + 1)
    }
}

/// 走刀方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// 粗加工：工时减半，精度掉一级。
    Rough,
    /// 精加工：按机床本身的精度。
    Finish,
}

impl Pass {
    /// 这种走刀的工时。
    pub fn duration_ms(self, finish_ms: u64) -> u64 {
        match self {
            Pass::Rough => finish_ms.div_ceil(2),
            Pass::Finish => finish_ms,
        }
    }

    /// 这台机床用这种走刀实际达到的等级。
    pub fn achieved(self, machine: Grade) -> Grade {
        match self {
            Pass::Rough => Grade::new(machine.0.saturating_sub(1)),
            Pass::Finish => machine,
        }
    }
}

/// 要做 `required` 级零件时给 [`mw_yield::grade`] 的读数：高出一级以上满产，正好够出
/// 八分之七，差一级出四分之三；差两级以上为 `None`，不该开工。
pub fn reading(machine: Grade, pass: Pass, required: Grade) -> Option<Reading> {
    let value = (pass.achieved(machine).0 + 1).checked_sub(required.0)?;
    Some(Reading {
        scale: &PRECISION,
        value: u32::from(value),
    })
}

/// 一台机床周围的摆法。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// 紧挨着下一道工序的机床。
    pub feeds_next: bool,
    /// 紧挨着同一种机床。
    pub grouped: bool,
}

/// 把一批送到下一道工序的时间。
pub const CARRY_MS: u64 = 2_000;
/// 换做另一种零件时装夹对刀的时间。
pub const SETUP_MS: u64 = 8_000;

/// 一批开工前多花的时间。`changeover` 表示这台机床上一批做的是别的零件。
pub fn overhead_ms(layout: Layout, changeover: bool) -> u64 {
    let carry = if layout.feeds_next { 0 } else { CARRY_MS };
    let setup = match (changeover, layout.grouped) {
        (false, _) => 0,
        (true, false) => SETUP_MS,
        (true, true) => SETUP_MS / 2,
    };
    carry + setup
}
