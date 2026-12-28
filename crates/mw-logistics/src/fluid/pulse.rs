//! 画面用：管线最近在不在送东西。
//!
//! 有些供料一批一批地来（锅炉一分钟出一次汽），中间管子是空的。记住上一次停了
//! 多久，下一批按时到就一直算在流，晚了四分之一个间隔才算停。

use super::FluidLine;
use crate::FluidId;

/// 停这么久以内都算同一股。
const STILL_MS: u64 = 1_000;
/// 间隔超过这么久就不当成节奏，只按停一秒算。
const LONGEST_GAP_MS: u64 = 70_000;
/// 连着流了这么久就是细水长流，忘掉以前的间隔。
const STEADY_MS: u64 = 5_000;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pulse {
    fluid: Option<FluidId>,
    start_ms: u64,
    last_ms: u64,
    gap_ms: u64,
}

impl Pulse {
    /// 记下这一拍有液体进出。
    pub(super) fn note(&mut self, fluid: FluidId, now_ms: u64) {
        let pause = now_ms - self.last_ms;
        if self.fluid != Some(fluid) {
            (self.gap_ms, self.start_ms) = (0, now_ms);
        } else if pause > STILL_MS {
            self.gap_ms = if pause <= LONGEST_GAP_MS { pause } else { 0 };
            self.start_ms = now_ms;
        } else if now_ms - self.start_ms > STEADY_MS {
            self.gap_ms = 0;
        }
        (self.fluid, self.last_ms) = (Some(fluid), now_ms);
    }

    fn shown(&self, now_ms: u64) -> Option<FluidId> {
        let window = (self.gap_ms + self.gap_ms / 4).max(STILL_MS);
        self.fluid.filter(|_| now_ms - self.last_ms <= window)
    }
}

impl FluidLine {
    /// The fluid this line is carrying right now, for pictures. Steady flow ends
    /// one second after the last movement; supply that arrives in batches stays
    /// on until the next one is a quarter of the usual pause late.
    pub fn flowing(&self) -> Option<FluidId> {
        self.pulse.shown(self.now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batches_keep_flowing_and_a_late_one_stops_it() {
        let mut p = Pulse::default();
        p.note(3, 1_000);
        assert_eq!(p.shown(1_900), Some(3));
        assert_eq!(p.shown(5_000), None);
        p.note(3, 61_000);
        assert_eq!(p.shown(120_000), Some(3));
        assert_eq!(p.shown(137_000), None);
    }

    #[test]
    fn steady_flow_stops_a_second_after_it_ends() {
        let mut p = Pulse::default();
        p.note(3, 1_000);
        for t in (31_000..=40_000).step_by(50) {
            p.note(3, t);
        }
        assert_eq!(p.shown(40_900), Some(3));
        assert_eq!(p.shown(41_100), None);
    }
}
