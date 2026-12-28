//! 炼钢线：高炉出铁水，空分机从第二个罐出氧气，转炉两样都进，钢水铸成钢锭。
//! 机器、电源、管子和料开作弊发下。热风版不给空分机：热风炉烧焦炉煤气。蒸汽版不给电源和空分机：氧气用一档电解机从水里出。

use crate::bot::{Bot, Stuck};

/// 发下去的东西。
const KIT: [(&str, u32); 15] = [
    ("iron_blast_furnace", 1),
    ("steel_converter", 1),
    ("ingot_mould", 1),
    ("air_separator_t2", 1),
    ("creative_source", 4),
    ("cable", 8),
    ("cable_t1", 8),
    ("cable_t2", 8),
    ("fluid_pipe", 24),
    ("cover_pump_t0", 2),
    ("iron_ore", 12),
    ("coke", 8),
    ("limestone", 4),
    ("iron_pick", 1),
    ("dirt", 32),
];

/// 热风版发下去的东西。
const BLAST_KIT: [(&str, u32); 17] = [
    ("iron_blast_furnace", 1),
    ("steel_converter", 1),
    ("ingot_mould", 1),
    ("coke_oven", 1),
    ("hot_stove", 1),
    ("creative_source", 5),
    ("cable", 10),
    ("cable_t1", 10),
    ("cable_t2", 10),
    ("fluid_pipe", 24),
    ("cover_pump_t0", 3),
    ("coal", 8),
    ("iron_ore", 12),
    ("coke", 8),
    ("limestone", 4),
    ("iron_pick", 1),
    ("dirt", 32),
];

/// 炼钢线的三种接法。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Steel {
    Oxygen,
    HotBlast,
    Steam,
}

/// 蒸汽版发下去的东西。
const STEAM_KIT: [(&str, u32); 15] = [
    ("iron_blast_furnace", 1),
    ("steel_converter", 1),
    ("ingot_mould", 1),
    ("electrolyzer_t1", 1),
    ("boiler_small_t0", 1),
    ("steam_engine_t1", 1),
    ("water_pump_t0", 2),
    ("gearbox", 40),
    ("fluid_pipe", 24),
    ("cover_pump_t0", 2),
    ("coal", 48),
    ("iron_ore", 12),
    ("coke", 8),
    ("limestone", 4),
    ("iron_pick", 1),
];

impl Bot {
    /// 发料，炼一炉钢，返回拿到的钢锭数。
    pub(super) fn run_steel(&mut self, way: Steel) -> Result<u32, Stuck> {
        // 这里验的是配方和接线：怪物和过夜都先不管。
        self.peaceful()?;
        self.skip_night_wait = true;
        if way == Steel::Steam {
            // 超平坦世界里没有水：水装在桶里发下来。
            self.give("bucket_water", 3)?;
            self.give("bucket", 1)?;
            self.give("dirt", 32)?;
        }
        let kit: &[(&str, u32)] = match way {
            Steel::Oxygen => &KIT,
            Steel::HotBlast => &BLAST_KIT,
            Steel::Steam => &STEAM_KIT,
        };
        for &(item, n) in kit {
            self.give(item, n)?;
            self.book.mark_stocked(&self.items, item);
        }
        let ways = self.book.ways("ingot_steel");
        let way = ways.iter().find(|w| w.station() == Some("ingot_mould"));
        let way = way.cloned().ok_or("铸锭模出不了钢锭")?;
        let before = self.have("ingot_steel");
        let done = self.run_fluid(&way, 1, 0);
        let got = self.have("ingot_steel").saturating_sub(before);
        let line = format!("铸锭模出了 {got} 件钢锭");
        self.diary.note(line.clone());
        if self.diary.loud {
            eprintln!("  {line}");
        }
        done.map(|()| got)
    }
}
