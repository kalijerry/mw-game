//! 方块清单和数值（暂定，待平衡）。

use mw_cold::{Bore, Grade, Pipe, Wrap};

/// 两套管路。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// 冷却水管路。
    Water,
    /// 冷水和冷冻盐水管路。
    Cold,
    /// 液氮和液氦的低温管路。
    Cryo,
}

impl Line {
    /// 这一档冷量走哪套管子。
    pub fn of(grade: Grade) -> Self {
        match grade {
            Grade::CoolingWater => Line::Water,
            Grade::Chilled | Grade::Brine => Line::Cold,
            Grade::Nitrogen | Grade::Helium => Line::Cryo,
        }
    }
}

/// 一种方块做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColdKind {
    /// 一格管子。
    Pipe(Line, Pipe),
    /// 干活时给冷却水管路出冷。
    Tower(u64),
    /// 从冷却水管路取冷，干活时给冷管出冷。
    Chiller {
        /// 出哪一档。
        grade: Grade,
        /// 每秒出多少。
        capacity: u64,
        /// 要多少冷却水冷量。
        water: u64,
    },
    /// 用冷的机器。
    User {
        /// 要哪一档。
        grade: Grade,
        /// 每秒要多少。
        demand: u64,
        /// 小的先分。
        priority: u8,
    },
}

const fn pipe(line: Line, bore: Bore, wrap: Wrap) -> ColdKind {
    ColdKind::Pipe(line, Pipe { bore, wrap })
}

const fn user(grade: Grade, demand: u64, priority: u8) -> ColdKind {
    ColdKind::User {
        grade,
        demand,
        priority,
    }
}

/// 全部方块（不带 `base:`）和用途。
pub const CATALOG: [(&str, ColdKind); 19] = [
    (
        "cooling_water_pipe",
        pipe(Line::Water, Bore::Small, Wrap::Bare),
    ),
    (
        "cooling_water_main",
        pipe(Line::Water, Bore::Large, Wrap::Bare),
    ),
    ("cold_pipe", pipe(Line::Cold, Bore::Small, Wrap::Bare)),
    (
        "cold_pipe_lagged",
        pipe(Line::Cold, Bore::Small, Wrap::Insulated),
    ),
    ("cold_main", pipe(Line::Cold, Bore::Large, Wrap::Bare)),
    (
        "cold_main_lagged",
        pipe(Line::Cold, Bore::Large, Wrap::Insulated),
    ),
    // 冷却塔耗水省电，空冷器省水耗电，江河直流最省但要靠水建。
    ("cooling_tower_wet_t4", ColdKind::Tower(2_000)),
    ("air_cooler_bank_t4", ColdKind::Tower(1_200)),
    ("river_intake_t4", ColdKind::Tower(3_000)),
    (
        "chiller_water_t4",
        ColdKind::Chiller {
            grade: Grade::Chilled,
            capacity: 1_200,
            water: 1_000,
        },
    ),
    (
        "chiller_brine_t4",
        ColdKind::Chiller {
            grade: Grade::Brine,
            capacity: 800,
            water: 1_200,
        },
    ),
    ("jacket_reactor_t4", user(Grade::Chilled, 300, 0)),
    ("cold_exchanger_t4", user(Grade::Chilled, 400, 1)),
    ("quench_tank_t4", user(Grade::CoolingWater, 250, 1)),
    ("brine_freezer_t4", user(Grade::Brine, 300, 1)),
    ("cryo_pipe", pipe(Line::Cryo, Bore::Small, Wrap::Insulated)),
    (
        "cryo_pipe_vacuum",
        pipe(Line::Cryo, Bore::Small, Wrap::Vacuum),
    ),
    (
        "helium_refrigerator_t6",
        ColdKind::Chiller {
            grade: Grade::Helium,
            capacity: 600,
            water: 1_500,
        },
    ),
    ("sc_magnet", user(Grade::Helium, 100, 0)),
];
