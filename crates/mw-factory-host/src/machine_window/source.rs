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
        Some(SourceStall::NoHeat) => super::NO_HEAT_IDLE,
        Some(SourceStall::NoAnimal) => 35,
        Some(SourceStall::NoTide) => super::NO_TIDE_IDLE,
        Some(SourceStall::NoWaste) => super::NO_WASTE_IDLE,
        None => 12,
    };
    (WindowState::Idle, reason)
}

#[cfg(test)]
mod tests {
    use super::{source_state, WindowState};
    use mw_machine::{GeneratorView, SourceStall};
    use mw_world::BlockPos;

    fn gen(output: u64, stall: Option<SourceStall>) -> GeneratorView {
        GeneratorView {
            pos: BlockPos::new(0, 0, 0),
            max_output: 20,
            output,
            available: output,
            stall,
            free: false,
            fuel: 0,
            fuel_cap: 0,
            fuel_items: Vec::new(),
            runs_for_ms: None,
        }
    }

    #[test]
    fn a_source_that_delivers_is_running() {
        assert_eq!(source_state(&gen(20, None)), (WindowState::Running, 0));
    }

    #[test]
    fn a_stalled_source_says_why() {
        assert_eq!(
            source_state(&gen(0, Some(SourceStall::NoFuel))),
            (WindowState::Idle, 11)
        );
        assert_eq!(source_state(&gen(0, None)), (WindowState::Idle, 12));
    }
}
