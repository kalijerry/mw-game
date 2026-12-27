//! 机床车间的布局：一批开工前要多花多少时间。
//!
//! 下一道工序的机床紧挨着是流水线，搬运不花时间；同种机床紧挨着是机群，换做别的零件时
//! 装夹快一半；磨床挨着锻压设备会受振，每批要重新对刀。[`overhead_ms`] 给出多花的时间。精度等级就是机床档位，良率走 `mw_yield`。
//!
//! 本包不依赖世界、物品和机器。相同输入永远得到相同结果。
#![warn(missing_docs)]

/// 一台机床周围的摆法。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// 紧挨着下一道工序的机床。
    pub feeds_next: bool,
    /// 紧挨着同一种机床。
    pub grouped: bool,
    /// 精加工机床紧挨着锻压设备。
    pub shaken: bool,
}

/// 把一批送到下一道工序的时间。
pub const CARRY_MS: u64 = 2_000;
/// 换做另一种零件时装夹对刀的时间。
pub const SETUP_MS: u64 = 8_000;

/// 受锻压振动时重新对刀的时间。
pub const SHAKE_MS: u64 = 4_000;

/// 一批开工前多花的时间。`changeover` 表示这台机床上一批做的是别的零件。
pub fn overhead_ms(layout: Layout, changeover: bool) -> u64 {
    let carry = if layout.feeds_next { 0 } else { CARRY_MS };
    let setup = match (changeover, layout.grouped) {
        (false, _) => 0,
        (true, false) => SETUP_MS,
        (true, true) => SETUP_MS / 2,
    };
    let shake = if layout.shaken { SHAKE_MS } else { 0 };
    carry + setup + shake
}
