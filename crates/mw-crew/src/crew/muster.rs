//! 点名：工程仓里放着几台机器人，就多带几台单位出去。

use super::{perch, Crew, Drone, DRONES, STEP_MS};
use crate::ground::{Truck, TRUCKS};
use crate::site::{Robots, Site};

/// 隔多久数一次工程仓里的机器人。
const MUSTER_MS: u32 = 1000;

impl Crew {
    /// 按工程仓里的机器人增减单位。多出来的不再接活，手上的干完就收。
    pub(super) fn muster(&mut self, site: &mut dyn Site) {
        self.muster_ms = self.muster_ms.saturating_sub(STEP_MS);
        if self.muster_ms > 0 {
            return;
        }
        self.muster_ms = MUSTER_MS;
        let (have, most) = (site.robots(), Robots::MOST);
        let air = DRONES + have.air.min(most.air) as usize;
        let ground = TRUCKS + have.ground.min(most.ground) as usize;
        self.size = (air, ground);
        let idle = |d: &Drone| d.task.is_none() && d.haul.is_none();
        while self.drones.len() > air && self.drones.last().is_some_and(idle) {
            self.drones.pop();
        }
        while self.trucks.len() > ground && self.trucks.last().is_some_and(|t| t.task.is_none()) {
            self.trucks.pop();
        }
        if self.trucks.len() < ground {
            // 新来的可能接得了先前没人接的那格。
            self.refused = None;
            self.trucks.resize_with(ground, Truck::default);
        }
        let pos = perch(self.home, self.home);
        let fresh = || Drone {
            pos,
            ..Drone::default()
        };
        self.drones.resize_with(air.max(self.drones.len()), fresh);
    }
}
