//! 蒸汽传动线：机器、管子、锅炉、蒸汽机和矿料开作弊发下，代玩自己摆线，依次炼红焦、湿熄焦、
//! 高炉出铁水、铸成铁锭。验证整件机器经传动轴带得动。

use crate::bot::{Bot, Stuck};

/// 发下去的东西。
const KIT: [(&str, u32); 17] = [
    ("coke_oven", 1),
    ("quench_tower", 1),
    ("iron_blast_furnace", 1),
    ("ingot_mould", 1),
    ("boiler_small_t0", 1),
    ("steam_engine_t1", 1),
    ("water_pump_t0", 2),
    ("gearbox", 8),
    ("fluid_pipe", 6),
    ("bucket", 2),
    ("coal", 48),
    ("washed_coal", 8),
    ("iron_ore", 12),
    ("coke", 4),
    ("limestone", 2),
    ("iron_pick", 1),
    ("dirt", 16),
];

/// 依次要做的几步：用哪台机器、出什么、做几次。
const STEPS: [(&str, &str, u32); 3] = [
    ("coke_oven", "hot_coke", 1),
    ("quench_tower", "coke", 1),
    ("ingot_mould", "iron_ingot", 1),
];

impl Bot {
    /// 发料，逐步做完，返回最后一步拿到的件数。
    pub(super) fn run_steam(&mut self) -> Result<u32, Stuck> {
        // 这里验的是机器：怪物和过夜都先不管。
        self.peaceful()?;
        self.skip_night_wait = true;
        // 超平坦世界里没有水：水直接装在桶里发下来。
        self.give("bucket_water", 2)?;
        for (item, n) in KIT {
            self.give(item, n)?;
            self.book.mark_stocked(&self.items, item);
        }
        let mut got = 0;
        for (station, product, lots) in STEPS {
            let ways = self.book.ways(product);
            let way = ways.iter().find(|w| w.station() == Some(station));
            let way = way.cloned();
            let way = way.ok_or_else(|| format!("{station} 出不了 {product}"))?;
            let before = self.have(product);
            self.supply(&self.solid_inputs(&way), lots, 0)?;
            for (k, c) in self.solid_inputs(&way) {
                self.release(&k, c * lots);
            }
            self.run_fluid(&way, lots, 0)?;
            got = self.have(product).saturating_sub(before);
            self.diary
                .note(format!("{station} 出了 {got} 件 {product}"));
            if self.diary.loud {
                eprintln!("  {station} 出了 {got} 件 {product}");
            }
        }
        Ok(got)
    }
}
