//! 从 `crew` 拆出：`step_trucks`、`next_haul`、`finish` 等。

use super::*;

/// 在一格上方悬停的位置，相对工程仓 `home`。
pub(super) fn perch(home: [Coord; 3], cell: [Coord; 3]) -> Vec3 {
    Vec3::from_array(delta3(cell, home).map(|v| v as f32)) + Vec3::new(0.5, 2.2, 0.5)
}

/// 相对工程仓的位置换成世界位置。
pub(super) fn world(home: [Coord; 3], pos: Vec3) -> DVec3 {
    DVec3::from_array(home.map(|v| v as f64)) + pos.as_dvec3()
}

impl Crew {
    pub(super) fn step_trucks(&mut self, site: &mut dyn Site) {
        for i in 0..self.trucks.len() {
            if self.trucks[i].cell().is_none() {
                let taken: Vec<_> = self.trucks.iter().filter_map(Truck::cell).collect();
                self.trucks[i].park(site, self.home, &taken);
            }
            if i < self.size.1 && self.trucks[i].task.is_none() && self.rest_ms == 0 {
                if let Some(&task) = self.queue.front() {
                    if self.refused != Some(task.pos) {
                        if self.trucks[i].accept(site, task) {
                            self.queue.pop_front();
                        } else {
                            self.refused = Some(task.pos);
                        }
                    }
                }
            }
            if let Some(task) = self.trucks[i].step(STEP_MS) {
                self.finish(task, site.work(task));
            }
        }
    }

    pub(super) fn next_haul(&mut self, site: &mut dyn Site) -> Option<Haul> {
        if !self.standby || self.haul_wait_ms > 0 {
            return None;
        }
        let carried: Vec<u64> = self
            .drones
            .iter()
            .filter_map(|d| d.haul)
            .map(|h| h.id)
            .collect();
        match site.haul(&carried) {
            Ok(Some(haul)) => {
                self.stall = None;
                self.reported = None;
                Some(haul)
            }
            Ok(None) => {
                self.haul_wait_ms = HAUL_IDLE_MS;
                None
            }
            Err(why) => {
                self.stall = Some(why);
                self.haul_wait_ms = RETRY_MS;
                None
            }
        }
    }

    pub(super) fn finish(&mut self, task: Task, outcome: Outcome) {
        match outcome {
            Outcome::Done | Outcome::Skip => {
                self.stall = None;
                self.reported = None;
            }
            Outcome::Unloaded => self.queue.push_back(task),
            Outcome::Stall(why) => {
                self.queue.push_front(task);
                self.stall = Some(why);
                self.rest_ms = RETRY_MS;
            }
        }
    }
}
