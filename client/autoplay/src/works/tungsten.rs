//! 钨板流体线：机器、流体管、电源、精矿和硫粉开作弊发下，代玩自己摆线接管，做出钨板。

use crate::bot::{Bot, Stuck};

/// 发下去的东西：线上的机器、管子、电缆电源和两样矿料。
const KIT: [(&str, u32); 14] = [
    ("water_pump_t1", 1),
    ("mixer_t2", 1),
    ("chem_controller_t5", 1),
    ("electrolyzer_t1", 1),
    ("air_separator_t2", 1),
    ("foundry_controller_t5", 2),
    ("fluid_pipe", 4),
    ("cable", 4),
    ("cable_t2", 4),
    ("cable_t5", 4),
    ("creative_source", 4),
    ("tungsten_concentrate", 8),
    ("powder_sulfur", 8),
    ("iron_pick", 1),
];

/// 要几块钨板。
const WANT: u32 = 4;

impl Bot {
    /// 发料，做出钨板，返回件数。
    pub(super) fn run_tungsten(&mut self) -> Result<u32, Stuck> {
        for (item, n) in KIT {
            if self.items.id(item).is_some() {
                self.give(item, n)?;
                // 手里有的就当拿得到，估价才不会把用它的做法划掉。
                self.book.mark_stocked(&self.items, item);
            }
        }
        self.get("plate_tungsten", WANT)?;
        Ok(self.have("plate_tungsten"))
    }
}
