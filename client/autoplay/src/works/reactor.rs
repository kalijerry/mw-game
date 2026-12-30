//! 最短的一条反应炉线：取水机经管子给三节反应炉进水，投重砂洗出锆英砂。机器和料开作弊发下。

use crate::bot::{Bot, Stuck};

/// 发下去的东西。
const KIT: [(&str, u32); 19] = [
    ("water_pump_t1", 1),
    ("chem_controller_t2", 1),
    ("reaction_coil_t2", 1),
    ("catalyst_bed", 1),
    ("shell_t2", 6),
    ("port_supply", 1),
    ("port_energy_t2", 1),
    ("port_item_in", 1),
    ("port_item_out", 1),
    ("port_fluid_in_t2", 2),
    ("port_fluid_out_t2", 2),
    ("creative_source", 4),
    ("cable", 4),
    ("cable_t2", 4),
    ("fluid_pipe", 16),
    ("catalyst", 4),
    ("heavy_sand", 32),
    ("iron_pick", 1),
    ("dirt", 32),
];

impl Bot {
    /// 发料，洗一次，返回拿到的锆英砂数。
    pub(super) fn run_reactor(&mut self) -> Result<u32, Stuck> {
        self.peaceful()?;
        self.skip_night_wait = true;
        for (item, n) in KIT {
            self.give(item, n)?;
            self.book.mark_stocked(&self.items, item);
        }
        let way = self.book.ways("zircon_sand").iter().find(|w| {
            let water = w.inputs.iter().any(|(k, _)| k == "water");
            water && w.inputs.iter().any(|(k, _)| k == "heavy_sand")
        });
        let way = way.cloned().ok_or("锆英砂没有洗重砂的做法")?;
        let before = self.have("zircon_sand");
        self.run_fluid(&way, 1, 0)?;
        Ok(self.have("zircon_sand").saturating_sub(before))
    }
}
