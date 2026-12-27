//! 催化熔炉链条的生存配方（暂定，待平衡）：催化液调配器、两级催化前体与小型熔炉的部件（线圈的配方在熔星炉那张表里）。
//!
//! 调配器把前体加水调成催化液，那条流体配方在 `data/shell_machines.json`。
//! 前体在装配机做；和熔星炉部件一样只按指定做，不参与自动选料。

/// `(产出, 份数, 配料)`。
pub(crate) const CATALYST_RECIPES: &[(&str, u64, crate::endgame_forge_recipes::Inputs)] = &[
    (
        "catalyst_brewer",
        1,
        &[("casing_t5", 4), ("control_board_t5", 2), ("drive_t5", 2)],
    ),
    (
        "catalyst_forge_controller",
        1,
        &[("casing_t6", 4), ("control_board_t6", 4), ("drive_t6", 2)],
    ),
    (
        "catalyst_forge_shell",
        4,
        &[("casing_t6", 2), ("iron_plate", 4)],
    ),
    (
        "catalyst_forge_item_in",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1)],
    ),
    (
        "catalyst_forge_item_out",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1)],
    ),
    (
        "catalyst_forge_catalyst_in",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1)],
    ),
    (
        "catalyst_forge_residue_out",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1)],
    ),
    (
        "catalyst_forge_energy_port_t6",
        1,
        &[("casing_t6", 2), ("drive_t6", 1)],
    ),
    (
        "catalyst_regenerator",
        1,
        &[
            ("casing_t6", 4),
            ("catalyst_alloy_ingot", 4),
            ("drive_t6", 2),
        ],
    ),
    (
        "catalyst_converge_array",
        1,
        &[
            ("casing_t6", 4),
            ("catalyst_alloy_ingot", 8),
            ("control_board_t6", 2),
        ],
    ),
    (
        "catalyst_forge_coil_t7",
        1,
        &[
            ("catalyst_forge_coil_t6", 1),
            ("catalyst_alloy_ingot", 8),
            ("control_board_t6", 2),
            ("polyimide_film", 4),
        ],
    ),
    (
        "catalyst_precursor_t6",
        1,
        &[("red_crystal", 2), ("powder_sulfur", 2), ("tube_resin", 1)],
    ),
    (
        "catalyst_precursor_t7",
        1,
        &[("catalyst_precursor_t6", 1), ("stellar_particle", 1)],
    ),
    // 合金的装饰件：让催化合金各种形态和原初合金都有去处。
    (
        "deco_catalyst_alloy_block",
        16,
        &[("stone", 8), ("catalyst_alloy_ingot", 1)],
    ),
    (
        "deco_catalyst_alloy_grate",
        16,
        &[("catalyst_alloy_rod", 4)],
    ),
    (
        "deco_catalyst_pipe_frame",
        16,
        &[("catalyst_alloy_tube", 1), ("catalyst_alloy_gear", 1)],
    ),
    (
        "deco_catalyst_glow_conduit",
        16,
        &[("catalyst_alloy_wire", 2), ("glass", 4)],
    ),
    (
        "deco_catalyst_display_tank",
        8,
        &[("glass", 8), ("catalyst_alloy_tiny_dust", 4)],
    ),
    (
        "deco_primal_alloy_grate",
        16,
        &[("primal_alloy_ingot", 1), ("iron_plate", 4)],
    ),
    (
        "deco_primal_alloy_pillar",
        16,
        &[("primal_alloy_ingot", 1), ("stone", 8)],
    ),
];
