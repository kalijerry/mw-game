//! 一个锚点的只读状态。

use crate::climb::one_way;
use crate::site::{AnchorView, Ride, Stall, State};

impl State {
    pub(crate) fn view(&self) -> AnchorView {
        let anchor = self.cable.anchor();
        let stall = if !self.cable.anchored() {
            if !self.powered {
                Some(Stall::Power)
            } else if self.running.is_none() {
                Some(Stall::NoSegment)
            } else {
                None
            }
        } else if self.climbers == 0 {
            Some(Stall::NoClimber)
        } else if self.cars.iter().all(Option::is_none) {
            Some(Stall::NoPod)
        } else {
            (!self.powered && self.demand() > 0).then_some(Stall::Power)
        };
        AnchorView {
            anchor,
            lowered: self.cable.lowered(),
            segments: anchor.segments(),
            progress_ms: self.running.unwrap_or(0),
            capacity_kg: self.cable.capacity_kg(),
            stall,
            climbers: self.climbers,
            stations: self.stations,
            core: self.core,
            dock: self.dock,
            cars: self.cars.map(|c| {
                c.map(|h| Ride {
                    pod: h.pod,
                    ms: h.ms,
                    back: h.back,
                })
            }),
            one_way_ms: one_way(anchor.segments()),
        }
    }
}
