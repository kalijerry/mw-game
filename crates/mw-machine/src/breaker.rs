//! Zone breakers: line switches that open by themselves when their grid stays
//! short. The counting rule is `mw_power::restart`; checked on whole seconds.

use crate::factory::Factory;
use mw_power::restart::trip_count;

impl Factory {
    pub(crate) fn check_breakers(&mut self) {
        let mut tripped = Vec::new();
        for pos in self.cables.closed_breakers() {
            let Some(node) = self.cable_node(pos) else {
                continue;
            };
            let short = self.health_of(node).short > 0;
            match trip_count(short, self.cables.short_seconds(pos)) {
                Some(n) => self.cables.set_short_seconds(pos, n),
                None => tripped.push(pos),
            }
        }
        // All at once, so breakers of one grid are judged on the same network.
        for pos in tripped {
            self.toggle_switch(pos);
        }
    }
}
