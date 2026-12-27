//! 宝库建材、游戏板和电路零件。通关奖励台只由解谜产生。
//! 三种窗口板在生存中不可拆除，解开后返还部分装配用铁。
use super::Batch;

pub(super) const BATCHES: &[(&str, Batch<'static>)] = &[
    ("vault_wall", (16, &[("stone", 8), ("iron_plate", 2)])),
    ("vault_floor", (16, &[("stone", 8), ("copper_plate", 2)])),
    ("vault_ceiling", (16, &[("stone", 8), ("glass", 2)])),
    (
        "vault_board_border",
        (4, &[("vault_wall", 2), ("glass", 2)]),
    ),
    (
        "vault_board_sequence",
        (
            1,
            &[
                ("vault_board_border", 1),
                ("iron_ingot", 5),
                ("vault_lamp", 4),
            ],
        ),
    ),
    (
        "vault_board_sweep",
        (
            1,
            &[("vault_board_border", 1), ("iron_ingot", 5), ("wire", 4)],
        ),
    ),
    (
        "vault_board_sudoku",
        (
            1,
            &[("vault_board_border", 1), ("iron_ingot", 9), ("glass", 4)],
        ),
    ),
    (
        "vault_board_circuit",
        (1, &[("vault_board_border", 1), ("circuit", 1)]),
    ),
    ("vault_source", (1, &[("circuit", 1), ("wire", 2)])),
    (
        "vault_wire_straight",
        (8, &[("wire", 4), ("vault_floor", 1)]),
    ),
    ("vault_wire_corner", (4, &[("vault_wire_straight", 4)])),
    (
        "vault_wire_tee",
        (2, &[("vault_wire_corner", 2), ("wire", 1)]),
    ),
    (
        "vault_wire_cross",
        (2, &[("vault_wire_tee", 2), ("wire", 1)]),
    ),
    (
        "trophy_plinth",
        (1, &[("vault_pedestal", 1), ("vault_floor", 2)]),
    ),
    (
        "trophy_plaque",
        (1, &[("vault_pedestal", 1), ("copper_plate", 1)]),
    ),
];
