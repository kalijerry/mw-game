//! 装配机把取芯副本和致密核刻成印章。重构消耗星痕、印章和运算芯片。
//! 阵列整件预装后作为一批高通量重构的耗材，不修改解析炉出口的三项粉末余量。
use crate::shard_items::energy_for_time;
use serde_json::{json, Value};

/// 每族：名字、取芯、还原出的料。钨和铂只还原到氧化钨、铂粉，仍要过时代入口设备。
const FAMILIES: [(&str, &str, &str); 6] = [
    ("base_metal", "dense_core_iron", "ingot_nickel"),
    ("rare_metal", "dense_core_gold", "powder_platinum"),
    ("crystal", "dense_core_quartz", "ingot_silver"),
    ("mineral", "dense_core_basalt", "ingot_chromium"),
    ("polymer", "dense_core_resin", "ingot_titanium"),
    ("energy", "dense_core_coal", "tungsten_oxide"),
];

type Parts = &'static [(&'static str, u32)];
const ASSEMBLY: &[(&str, u32, Parts)] = &[
    (
        "void_glass_plate",
        4,
        &[("glass", 4), ("powder_quartz", 4), ("plate_steel", 1)],
    ),
    (
        "sample_case",
        4,
        &[("void_glass_plate", 1), ("iron_plate", 2)],
    ),
    (
        "resolver_medium_tank",
        1,
        &[("void_glass_plate", 2), ("resolver_medium_in", 1)],
    ),
    (
        "resolver_hot_tank",
        1,
        &[("resolver_medium_out", 1), ("plate_titanium", 2)],
    ),
    (
        "resolver_ring_frame",
        1,
        &[("plate_steel", 4), ("resolver_shell_t3", 2)],
    ),
    (
        "resolver_output_sorter",
        1,
        &[("resolver_output_port", 1), ("circuit", 4)],
    ),
    (
        "resolver_status_panel",
        1,
        &[("void_glass_plate", 1), ("control_board_t3", 1)],
    ),
    (
        "resolver_sample_archive",
        1,
        &[
            ("sample_case", 2),
            ("resolver_status_panel", 1),
            ("region_sample_t7", 1),
        ],
    ),
    (
        "dense_atlas_terminal",
        1,
        &[
            ("resolver_sample_archive", 1),
            ("star_mark_crystal", 2),
            ("ic_g2", 1),
        ],
    ),
    (
        "endgame_overview_screen",
        1,
        &[("dense_atlas_terminal", 1), ("resolver_status_panel", 1)],
    ),
    (
        "resolver_parallel_unit",
        1,
        &[
            ("endgame_overview_screen", 1),
            ("resolver_output_sorter", 1),
            ("ic_g2", 2),
        ],
    ),
    (
        "particle_array_shell",
        4,
        &[("resolver_ring_frame", 1), ("void_glass_plate", 2)],
    ),
    (
        "particle_array_cell",
        1,
        &[
            ("particle_collector", 1),
            ("stellar_particle", 16),
            ("particle_array_shell", 1),
        ],
    ),
    (
        "particle_array_energy_port",
        1,
        &[("particle_array_shell", 1), ("cable_t3", 4)],
    ),
    (
        "particle_array_output",
        1,
        &[
            ("resolver_hot_tank", 1),
            ("resolver_medium_tank", 1),
            ("particle_array_shell", 1),
        ],
    ),
    (
        "particle_array_controller",
        1,
        &[
            ("particle_array_energy_port", 1),
            ("particle_array_output", 1),
            ("particle_array_cell", 2),
            ("resolver_parallel_unit", 1),
        ],
    ),
    (
        "deco_resolver_walkway",
        8,
        &[("iron_plate", 4), ("void_glass_plate", 1)],
    ),
    (
        "deco_dense_core_pedestal",
        2,
        &[("stone", 4), ("sample_case", 1)],
    ),
    (
        "deco_dense_atlas_wall",
        4,
        &[("void_glass_plate", 2), ("stone", 4)],
    ),
    (
        "deco_resolver_pillar",
        4,
        &[("stone", 4), ("plate_steel", 1)],
    ),
    (
        "deco_vault_core_model",
        1,
        &[("void_glass_plate", 1), ("wire", 4)],
    ),
    (
        "deco_particle_dish",
        1,
        &[("plate_steel", 2), ("stellar_particle", 4)],
    ),
    ("deco_medal_case", 1, &[("sample_case", 1), ("glass", 2)]),
];

pub(crate) fn recipes() -> Vec<Value> {
    let mut rows = Vec::new();
    let mut add = |id: &str, out: &str, count: u32, time: u64, parts: &[(&str, u32)]| {
        let inputs: Vec<_> = parts
            .iter()
            .map(|(k, n)| json!({"item":k,"count":n}))
            .collect();
        rows.push(
            json!({"id": format!("shardm_atlas_{id}"), "station":"assembler",
            "inputs":inputs,"output":{"item":out,"count":count},
            "time_ms":time,"energy":energy_for_time(time)}),
        );
    };
    for &(out, count, parts) in ASSEMBLY {
        add(out, out, count, 8000, parts);
    }
    for (i, (family, core, metal)) in FAMILIES.into_iter().enumerate() {
        let stamp = format!("dense_atlas_stamp_{family}");
        let sample = format!("region_sample_t{}", i + 1);
        add(
            &stamp,
            &stamp,
            8,
            12000,
            &[(core, 1), (&sample, 1), ("sample_case", 1)],
        );
        add(
            &format!("restore_{family}"),
            metal,
            8,
            30000,
            &[(&stamp, 1), ("star_mark_crystal", 1), ("ic_g2", 1)],
        );
        add(
            &format!("array_{family}"),
            metal,
            64,
            90000,
            &[
                (&stamp, 1),
                ("star_mark_crystal", 2),
                ("particle_array_controller", 1),
            ],
        );
    }
    rows
}
