//! 硫化橡胶线：石脑油从聚乙烯膜热解来，做膜那条线上连着几级各进两种流体，电解机的另一种气要烧掉。
//! 机器、电源、管子、火炬和料开作弊发下。

use crate::bot::{Bot, Stuck};

/// 发下去的东西（含多方块反应炉构件与足够的流体管）。
const KIT: [(&str, u32); 25] = [
    ("water_pump_t1", 4),
    ("electrolyzer_t1", 2),
    ("chem_controller_t2", 8),
    ("reaction_coil_t2", 8),
    ("catalyst_bed", 8),
    ("shell_t2", 48),
    ("port_supply", 8),
    ("port_energy_t2", 8),
    ("port_item_in", 8),
    ("port_item_out", 8),
    ("port_fluid_in_t2", 16),
    ("port_fluid_out_t2", 16),
    ("mixer_t2", 1),
    ("caster_t2", 1),
    ("flare_t3", 4),
    ("creative_source", 16),
    ("cable", 16),
    ("cable_t2", 16),
    ("fluid_pipe", 192),
    ("cover_pump_t0", 8),
    ("coke", 64),
    ("catalyst", 32),
    ("powder_sulfur", 4),
    ("iron_pick", 1),
    ("dirt", 32),
];

impl Bot {
    /// 发料，硫化一次，返回拿到的橡胶板数。
    pub(super) fn run_rubber(&mut self) -> Result<u32, Stuck> {
        self.peaceful()?;
        self.skip_night_wait = true;
        for (item, n) in KIT {
            self.give(item, n)?;
            self.book.mark_stocked(&self.items, item);
        }
        let way = self.book.ways("plate_rubber").iter();
        let way = way
            .clone()
            .find(|w| w.inputs.iter().any(|(k, _)| k == "naphtha"));
        let way = way.cloned().ok_or("橡胶板没有石脑油的做法")?;
        let before = self.have("plate_rubber");
        self.run_fluid(&way, 1, 0)?;
        Ok(self.have("plate_rubber").saturating_sub(before))
    }
}
