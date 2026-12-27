//! 炼钢线：高炉出铁水，空分机从第二个罐出氧气，转炉两样都进，钢水铸成钢锭。
//! 机器、电源、管子和料开作弊发下。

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

impl Bot {
    /// 发料，炼一炉钢，返回拿到的钢锭数。
    pub(super) fn run_steel(&mut self) -> Result<u32, Stuck> {
        // 这里验的是配方和接线：怪物和过夜都先不管。
        self.peaceful()?;
        self.skip_night_wait = true;
        for (item, n) in KIT {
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
