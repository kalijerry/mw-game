//! 铝线验收：铝土矿经混料、煅烧做成氧化铝，二档装配机压阳极块，三档电解机出铝液，
//! 铸造机铸铝板。机器、电、管子和原料开作弊发下。

use crate::bot::{Bot, Stuck};

/// 发下去的东西。一档装配机带不动阳极块，发的是二档。
const KIT: [(&str, u32); 23] = [
    ("water_pump_t1", 1),
    ("mixer_t2", 1),
    ("furnace_t2", 1),
    ("assembler_t2", 1),
    ("electrolyzer_t3", 1),
    ("caster_t2", 1),
    ("fluid_pipe", 12),
    ("cover_pump_t0", 2),
    ("cable", 8),
    ("cable_t2", 12),
    ("cable_t3", 4),
    ("transformer_t3", 2),
    ("creative_source", 4),
    ("generator_t2", 4),
    ("coal", 256),
    ("ore_bauxite", 32),
    ("lye", 4),
    ("coke", 9),
    ("powder_coal", 3),
    ("iron_pick", 1),
    ("dirt", 32),
    ("stone", 16),
    ("chest", 1),
];

/// 要几块铝板。
const WANT: u32 = 4;

impl Bot {
    /// 发料，做出铝板，返回件数。
    pub(super) fn run_aluminum(&mut self) -> Result<u32, Stuck> {
        // 这里验的是配方和接线：怪物和过夜都先不管。
        self.peaceful()?;
        self.skip_night_wait = true;
        self.stock(&KIT)?;
        // 铝液直接铸板，不走“铸锭、再化、再铸”那条。
        let ways = self.book.ways("plate_aluminum");
        let way = ways.iter().find(|w| w.station() == Some("caster_t2"));
        let way = way.cloned().ok_or("铸造机出不了铝板")?;
        let before = self.have("plate_aluminum");
        self.run_fluid(&way, WANT, 0)?;
        Ok(self.have("plate_aluminum").saturating_sub(before))
    }
}
