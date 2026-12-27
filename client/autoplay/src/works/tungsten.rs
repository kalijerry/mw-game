//! 流体线和升压供电的验收：机器、流体管、电源件和料开作弊发下，代玩自己摆线接管接电。

use crate::bot::{Bot, Stuck};
use crate::know::Way;

/// 发下去的东西：线上的机器、管子、电缆电源和两样矿料。
const KIT: [(&str, u32); 17] = [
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
    ("annealing_furnace", 1),
    ("w_forged", 4),
    ("cable_t3", 4),
    ("powder_sulfur", 8),
    ("iron_pick", 1),
];

/// 要几块钨板。
const WANT: u32 = 4;

impl Bot {
    /// 发料，做出钨板，返回件数。
    pub(super) fn run_tungsten(&mut self) -> Result<u32, Stuck> {
        self.stock(&KIT)?;
        self.get("plate_tungsten", WANT)?;
        Ok(self.have("plate_tungsten"))
    }
}

/// 两路流体：熔钛从西边来，氮气从北边来。
const TWO: [(&str, u32); 12] = [
    ("foundry_controller_t3", 2),
    ("air_separator_t2", 1),
    ("fluid_pipe", 3),
    ("cable_t3", 3),
    ("cable_t2", 3),
    ("creative_source", 3),
    ("titanium_sponge", 10),
    ("casing_t4", 1),
    ("welded_case_t5", 1),
    ("cover_pump_t0", 1),
    ("iron_pick", 1),
    ("cable", 3),
];

/// 烧煤供电时多发的东西。
const BURNING: [(&str, u32); 4] = [
    ("generator_t2", 7),
    ("transformer_t3", 3),
    ("fluid_pipe", 3),
    ("coal", 640),
];

/// 四档升压要的东西：一台四档粉碎机，两级变压器，发电机和矿料。
const STEP_UP: [(&str, u32); 8] = [
    ("crusher_t4", 1),
    ("cable_t4", 1),
    ("cable_t3", 1),
    ("cable_t2", 1),
    ("transformer_t4", 1),
    ("transformer_t3", 1),
    ("generator_t2", 1),
    ("coal", 64),
];

/// 五档升压要的东西：三级变压器，五档那台的控制柜和断路器间，一台元件线。
const STEP_UP_FIVE: [(&str, u32); 12] = [
    ("component_line_controller_t5", 1),
    ("cable_t5", 1),
    ("cable_t4", 1),
    ("cable_t3", 1),
    ("cable_t2", 1),
    ("transformer_t5", 1),
    ("transformer_t4", 1),
    ("transformer_t3", 1),
    ("plant_control", 1),
    ("breaker_bay", 1),
    ("generator_t2", 1),
    ("coal", 64),
];

impl Bot {
    /// 发料，经三级变压器给五档元件线供电，做一件元件。
    pub(super) fn run_step_up_five(&mut self) -> Result<u32, Stuck> {
        self.stock(&STEP_UP_FIVE)?;
        let ways = self.book.ways("actuator_t5").to_vec();
        let station = "component_line_controller_t5";
        let way = ways
            .iter()
            .find(|w| w.station() == Some(station))
            .ok_or("五档执行器没有元件线的做法")?;
        for (item, n) in &way.inputs {
            self.give(item, *n)?;
        }
        self.process(station, way, 1, 0)?;
        Ok(self.have("actuator_t5"))
    }

    /// 发料，经两级变压器给四档粉碎机供电，磨出铁粉。
    pub(super) fn run_step_up(&mut self) -> Result<u32, Stuck> {
        self.stock(&STEP_UP)?;
        let ways = self.book.ways("iron_dust").to_vec();
        let way = ways
            .iter()
            .find(|w| w.station().is_some_and(|s| s.starts_with("crusher")))
            .ok_or("铁粉没有粉碎机的做法")?;
        for (item, n) in &way.inputs {
            self.give(item, n * 4)?;
        }
        self.process("crusher_t4", way, 2, 0)?;
        Ok(self.have("iron_dust"))
    }

    /// 发料，照两种流体进料的那条做法做一个五档机壳。
    /// `burning`：不发创造电源，改发二级发电机、煤和变压器，走生存里的接法。
    pub(super) fn run_two_fluids(&mut self, burning: bool) -> Result<u32, Stuck> {
        match burning {
            false => self.stock(&TWO)?,
            true => {
                self.stock(&BURNING)?;
                let shared = TWO.iter().filter(|p| p.0 != "creative_source");
                self.stock(&shared.copied().collect::<Vec<_>>())?;
            }
        }
        let ways = self.book.ways("casing_t5").to_vec();
        let needs = |k: &str, w: &Way| w.inputs.iter().any(|(i, _)| i == k);
        let way = ways
            .iter()
            .find(|w| needs("molten_titanium", w) && needs("nitrogen", w))
            .ok_or("五档机壳没有两路流体的做法")?;
        let parts = ["casing_t4", "welded_case_t5"];
        parts.iter().for_each(|p| self.keep(p, 1));
        let done = self.run_fluid(way, 1, 0);
        parts.iter().for_each(|p| self.release(p, 1));
        done?;
        Ok(self.have("casing_t5"))
    }

    pub(super) fn stock(&mut self, kit: &[(&str, u32)]) -> Result<(), Stuck> {
        for &(item, n) in kit {
            if self.items.id(item).is_some() {
                self.give(item, n)?;
                // 手里有的就当拿得到，估价才不会把用它的做法划掉。
                self.book.mark_stocked(&self.items, item);
            }
        }
        Ok(())
    }
}
