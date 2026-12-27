//! 能整件发运的几样大设备：尺寸、用料和就位后交出什么。物品按键名写，接线方换成编号。

use crate::Piece;

/// 一种超限件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub key: &'static str,
    pub piece: Piece,
    /// 一批的用料。
    pub inputs: &'static [(&'static str, u32)],
    /// 就位后交出的东西。
    pub output: (&'static str, u32),
}

/// 全部超限件，顺序就是设置里的编号。
pub const JOBS: [Job; 5] = [
    // 主变压器组：比一台台装省四分之一。
    Job {
        key: "transformer",
        piece: Piece {
            length: 5,
            width: 3,
            height: 4,
            tonnes: 48,
        },
        inputs: &[
            ("plate_aluminum", 30),
            ("gear_aluminum", 15),
            ("circuit", 12),
            ("cable_t4", 3),
            ("transformer_core", 3),
            ("winding_copper", 6),
        ],
        output: ("transformer_t4", 4),
    },
    // 整段合拢：船台上一段要二十七件涂装分段，整段预制只要二十二件。
    Job {
        key: "section",
        piece: Piece {
            length: 8,
            width: 5,
            height: 5,
            tonnes: 90,
        },
        inputs: &[("hull_painted", 22)],
        output: ("hull_joined", 1),
    },
    // 承力扇区整段预装：用料同装配机的甲档件，运到门上省掉现场单独试。
    Job {
        key: "warp_bearing",
        piece: Piece {
            length: 8,
            width: 5,
            height: 5,
            tonnes: 110,
        },
        inputs: &[
            ("casing_t7", 2),
            ("stellar_bearing", 2),
            ("warp_truss", 1),
            ("warp_footing", 1),
            ("warp_ring_rail", 1),
            ("warp_window", 1),
            ("warp_hull", 1),
        ],
        output: ("warp_sector_bearing_pre", 1),
    },
    // 供能扇区整段预装：用料同装配机的甲档件，运到门上省掉现场单独试。
    Job {
        key: "warp_power",
        piece: Piece {
            length: 8,
            width: 5,
            height: 4,
            tonnes: 96,
        },
        inputs: &[
            ("drive_t7", 2),
            ("stellar_core", 1),
            ("warp_bus", 1),
            ("warp_reserve", 1),
            ("warp_trickle", 1),
            ("warp_fuel_gland", 1),
            ("warp_cold", 1),
        ],
        output: ("warp_sector_power_pre", 1),
    },
    // 控制扇区整段预装：用料同装配机的甲档件，运到门上省掉现场单独试。
    Job {
        key: "warp_control",
        piece: Piece {
            length: 7,
            width: 4,
            height: 4,
            tonnes: 70,
        },
        inputs: &[
            ("orb_reference", 1),
            ("control_board_t7", 2),
            ("stellar_core", 1),
            ("warp_logic", 1),
            ("warp_field_board", 1),
            ("warp_console", 1),
            ("warp_solver", 1),
            ("warp_grating", 1),
        ],
        output: ("warp_sector_control_pre", 1),
    },
];

/// 拆开运时每段要一套支座吊具，就位后退回来。
pub const CRADLE: &str = "haul_cradle";
