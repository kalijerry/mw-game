//! 一个锚点的只读状态。

use crate::climb::one_way;
use crate::site::{AnchorView, Stall, State};

impl State {
    pub(crate) fn view(&self) -> AnchorView {
        let anchor = self.cable.anchor();
        let top = one_way(anchor.segments());
        let stall = if !self.cable.anchored() {
            if !self.powered {
                Some(Stall::Power)
            } else if self.running.is_none() {
                Some(Stall::NoSegment)
            } else {
                None
            }
        } else if !self.climber {
            Some(Stall::NoClimber)
        } else if self.haul.is_none() {
            Some(Stall::NoPod)
        } else {
            (!self.powered && self.hauling_up()).then_some(Stall::Power)
        };
        let haul = self.haul.map(|h| {
            let gone = if h.ms < top { h.ms } else { top * 2 - h.ms };
            (h.pod, (gone * 1_000 / top) as u32)
        });
        AnchorView {
            anchor,
            lowered: self.cable.lowered(),
            segments: anchor.segments(),
            progress_ms: self.running.unwrap_or(0),
            capacity_kg: self.cable.capacity_kg(),
            stall,
            climber: self.climber,
            haul,
            ride_ms: self.haul.map_or(0, |h| h.ms),
            one_way_ms: top,
        }
    }
}
