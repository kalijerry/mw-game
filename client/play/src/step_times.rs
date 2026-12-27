//! How long each part of the last game step took, for the frame probe.
//!
//! The game logic does not know about the probe: it only keeps the wall time of
//! its own parts of the step, and the window layer reads them once a frame and
//! reports them. A part that scans too much shows up by name instead of
//! hiding inside one "update" number.

use std::time::{Duration, Instant};

/// Wall time of the named parts of the last step, in the order they ran.
#[derive(Default)]
pub struct StepTimes {
    parts: Vec<(&'static str, Duration)>,
    mark: Option<Instant>,
}

impl StepTimes {
    /// Starts a new step.
    pub(crate) fn begin(&mut self) {
        self.parts.clear();
        self.mark = Some(Instant::now());
    }

    /// 记录从上一个分界点到现在的耗时，只取一次时钟，避免各段重叠。
    pub(crate) fn finish_part(&mut self, name: &'static str) {
        let now = Instant::now();
        if let Some(from) = self.mark.replace(now) {
            self.parts.push((name, now.duration_since(from)));
        }
    }

    /// The parts of the last step. Entries prefixed with `industry.` are included in `industry`.
    pub fn parts(&self) -> &[(&'static str, Duration)] {
        &self.parts
    }
}

impl crate::game::VoxelGame {
    /// How long each part of the last step took, for the frame probe.
    pub fn step_times(&self) -> &[(&'static str, Duration)] {
        self.times.parts()
    }
}
