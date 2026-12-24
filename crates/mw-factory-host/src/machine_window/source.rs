//! 窗口状态的两个小判定：只发电的设备，以及没有任何配方的件。

use super::WindowState;
use mw_machine::{GeneratorView, SourceStall};

/// 只发电、不加工的设备：在出力就算运行，否则说明为什么。
pub(super) fn source_state(g: &GeneratorView) -> (WindowState, u8) {
    let reason = match g.stall {
        _ if g.output > 0 => return (WindowState::Running, 0),
        Some(SourceStall::Covered) => 8,
        Some(SourceStall::Lull) => 9,
        Some(SourceStall::NoFlow) => 10,
        Some(SourceStall::NoFuel) => 11,
        None => 12,
    };
    (WindowState::Idle, reason)
}
