//! 底座信号电路：信号线、拉杆、按钮、压力板、信号灯与木门联动的纯规则。
//!
//! 状态全部写在方块名里（`_on` 后缀与门的开关名），没有额外存档域。宿主只做三件事：
//! - 开局用 [`blocks::register_blocks`] 登记方块；
//! - 某格的电路部件变化后（[`relevant`]），把 [`settle`] 返回的改动写回世界；
//! - 右键用 [`activate`]，按钮与压力板的回弹交给 [`Holds`]。
//!
//! 本包只按方块全名读世界，不认识任何宿主，单机与服务端给出的结果一致。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod blocks;
mod holds;
pub mod names;
mod settle;

pub use holds::{Holds, BUTTON_MS};
pub use settle::{settle, Write, SIGNAL_RANGE};

use names::{BUTTON, BUTTON_ON, LAMP, LAMP_ON, LEVER, LEVER_ON};

/// 右键一次的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activation {
    /// 右键后应换成的方块全名。
    pub next: &'static str,
    /// 是否要交给 [`Holds`] 到时弹回。
    pub momentary: bool,
}

/// 右键 `name`：拉杆换挡，按钮按下（按住时再点会立刻弹起）。其他方块返回 `None`。
pub fn activate(name: &str) -> Option<Activation> {
    let (next, momentary) = match name {
        LEVER => (LEVER_ON, false),
        LEVER_ON => (LEVER, false),
        BUTTON => (BUTTON_ON, true),
        BUTTON_ON => (BUTTON, false),
        _ => return None,
    };
    Some(Activation { next, momentary })
}

/// 一格从 `old` 变成 `new` 后是否要重算电路：线与信号源的出现、消失，或新放下一盏灯。
pub fn relevant(old: &str, new: &str) -> bool {
    names::is_conductor(old)
        || names::is_conductor(new)
        || (matches!(new, LAMP | LAMP_ON) && !matches!(old, LAMP | LAMP_ON))
}
