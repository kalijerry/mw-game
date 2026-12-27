//! 箱罐复用信号件的三档设置。余量先算空位再取整，少量存货也能触发有货信号。
use super::{SignalReading, SignalSource};

pub(super) fn strength(source: SignalSource, (value, max): (u32, u32)) -> u8 {
    match source {
        SignalSource::Stock => SignalReading::Scaled { value, max },
        SignalSource::Progress => SignalReading::Scaled {
            value: max.saturating_sub(value),
            max,
        },
        SignalSource::Working => SignalReading::Flag(value > 0),
    }
    .strength()
}
