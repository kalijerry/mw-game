//! 星际微粒收集器单独跑一遍：收集器和五档电源发下来摆好，等出一份。
//!
//! 从空手做收集器要二档裸片，眼下做不出来，所以单独走这一条。

use crate::bot::{Bot, Stuck};
use crate::endgame::{PARTICLE_COLLECTOR, STELLAR_PARTICLE};

impl Bot {
    /// 摆收集器、接电、取回一份星际微粒，返回手上的件数。
    pub(super) fn run_collector(&mut self) -> Result<u32, Stuck> {
        let at = self.cell().offset([2, 0, 3]);
        let parts = [PARTICLE_COLLECTOR, "cable_t5", "creative_source"];
        for (x, item) in (0..).zip(parts) {
            self.give(item, 1)?;
            self.place_firmly(item, at.offset([x, 0, 0]))?;
        }
        self.set_source_tier(at.offset([2, 0, 0]), 5)?;
        self.await_particles(at, 1)?;
        Ok(self.have(STELLAR_PARTICLE))
    }
}
