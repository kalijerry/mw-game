//! 从 `furnace` 拆出：`advance_to`、`loads`、`power_client_furnace`。

use super::*;

impl PowerClient for Furnace {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let mut at = self.clone();
        at.advance_to(now);
        at.loads()
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        let mut at = self.clone();
        at.advance_to(now);
        at.event_dt().map(|d| now + d)
    }

    fn step(&mut self, now: u64, granted: &[Power]) {
        self.advance_to(now);
        let loads = self.loads();
        let mut it = loads.iter().zip(granted);
        let ok = |l: Option<(&LoadReq, &Power)>| l.is_some_and(|(r, g)| *g >= r.demand);
        let mut held = Held::default();
        if self.active() {
            let on = ok(it.next());
            if self.temp_md < self.target_md {
                held.heat = on;
            } else {
                held.hold = on;
            }
        }
        held.runs = it.map(|(r, g)| *g >= r.demand).collect();
        held.runs.resize(self.runs.len(), false);
        self.held = held;
    }
}

impl Furnace {
    pub(super) fn advance_to(&mut self, now: u64) {
        while self.anchor < now {
            let dt = self
                .event_dt()
                .map_or(now - self.anchor, |e| e.min(now - self.anchor));
            let hot = self.temp_md >= self.rec_md();
            if self.held.heat {
                self.temp_md = (self.temp_md + RISE * dt).min(self.target_md);
                self.energy += self.spec.heat_power * dt;
            } else if self.held.hold {
                self.energy += self.spec.heat_power / 4 * dt;
            } else {
                self.temp_md -= (FALL * dt).min(self.temp_md);
            }
            if hot {
                for (r, &on) in self.runs.iter_mut().zip(&self.held.runs) {
                    if on {
                        r.progress_ms += dt;
                        self.energy += self.recipe.power * dt;
                    }
                }
            }
            self.anchor += dt;
            self.settle();
        }
        self.settle();
    }

    pub(super) fn loads(&self) -> Vec<LoadReq> {
        let mut out = Vec::new();
        let mut push = |demand: Power| {
            out.push(LoadReq {
                id: 0,
                port: self.spec.port,
                min_tier: 0,
                demand,
            })
        };
        if self.active() {
            if self.temp_md < self.target_md {
                push(self.spec.heat_power);
            } else {
                push(self.spec.heat_power / 4);
            }
        }
        if self.temp_md >= self.rec_md() {
            for _ in &self.runs {
                push(self.recipe.power);
            }
        }
        out
    }
}
