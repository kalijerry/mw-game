//! 七座老厂的换代工位，一座厂三个方向。一批是旧工位若干批的量，投料按方向省下来。
use super::*;

/// 厂名与工序。
pub(in crate::plants) const STATIONS: &[(&str, Step)] = &[
    (
        "steel",
        Step {
            block: "retrofit_converter_fast",
            fluids_in: &[("molten_iron", 600), ("oxygen", 300)],
            fluids_out: &[("molten_steel", 600)],
            ms: 4_800,
            power: 90,
            ..FAST
        },
    ),
    (
        "steel",
        Step {
            block: "retrofit_converter_saver",
            fluids_in: &[("molten_iron", 600), ("oxygen", 300)],
            fluids_out: &[("molten_steel", 600)],
            ms: 7_200,
            power: 39,
            ..SAVER
        },
    ),
    (
        "steel",
        Step {
            block: "retrofit_converter_lean",
            fluids_in: &[("molten_iron", 600), ("oxygen", 240)],
            fluids_out: &[("molten_steel", 600)],
            ms: 7_200,
            power: 57,
            ..LEAN
        },
    ),
    (
        "copper",
        Step {
            block: "retrofit_cell_fast",
            inputs: &[("copper_anode", 31)],
            fluids_in: &[("sulfuric_acid", 800)],
            outputs: &[("copper_cathode", 28), ("anode_slime", 8)],
            ms: 153_600,
            power: 90,
            ..FAST
        },
    ),
    (
        "copper",
        Step {
            block: "retrofit_cell_saver",
            inputs: &[("copper_anode", 31)],
            fluids_in: &[("sulfuric_acid", 800)],
            outputs: &[("copper_cathode", 28), ("anode_slime", 8)],
            ms: 230_400,
            power: 39,
            ..SAVER
        },
    ),
    (
        "copper",
        Step {
            block: "retrofit_cell_lean",
            inputs: &[("copper_anode", 29)],
            fluids_in: &[("sulfuric_acid", 600)],
            outputs: &[("copper_cathode", 28), ("anode_slime", 4)],
            ms: 230_400,
            power: 57,
            ..LEAN
        },
    ),
    (
        "alum",
        Step {
            block: "retrofit_reduction_fast",
            inputs: &[("alumina", 32), ("coke", 8)],
            fluids_out: &[("molten_aluminum", 3_200)],
            ms: 76_800,
            power: 450,
            ..FAST
        },
    ),
    (
        "alum",
        Step {
            block: "retrofit_reduction_saver",
            inputs: &[("alumina", 32), ("coke", 8)],
            fluids_out: &[("molten_aluminum", 3_200)],
            ms: 115_200,
            power: 195,
            ..SAVER
        },
    ),
    (
        "alum",
        Step {
            block: "retrofit_reduction_lean",
            inputs: &[("alumina", 32), ("coke", 6)],
            fluids_out: &[("molten_aluminum", 3_200)],
            ms: 115_200,
            power: 285,
            ..LEAN
        },
    ),
    (
        "cement",
        Step {
            block: "retrofit_kiln_fast",
            inputs: &[("hot_meal", 31), ("coal", 8)],
            outputs: &[("clinker_hot", 24)],
            ms: 38_400,
            power: 90,
            ..FAST
        },
    ),
    (
        "cement",
        Step {
            block: "retrofit_kiln_saver",
            inputs: &[("hot_meal", 31), ("coal", 8)],
            outputs: &[("clinker_hot", 24)],
            ms: 57_600,
            power: 39,
            ..SAVER
        },
    ),
    (
        "cement",
        Step {
            block: "retrofit_kiln_lean",
            inputs: &[("hot_meal", 28), ("coal", 6)],
            outputs: &[("clinker_hot", 24)],
            ms: 57_600,
            power: 57,
            ..LEAN
        },
    ),
    (
        "glass",
        Step {
            block: "retrofit_melter_fast",
            inputs: &[("glass_batch", 40), ("coal", 4)],
            outputs: &[("glass_gob", 40)],
            ms: 9_600,
            power: 300,
            ..FAST
        },
    ),
    (
        "glass",
        Step {
            block: "retrofit_melter_saver",
            inputs: &[("glass_batch", 40), ("coal", 4)],
            outputs: &[("glass_gob", 40)],
            ms: 14_400,
            power: 130,
            ..SAVER
        },
    ),
    (
        "glass",
        Step {
            block: "retrofit_melter_lean",
            inputs: &[("glass_batch", 40), ("coal", 2)],
            outputs: &[("glass_gob", 40)],
            ms: 14_400,
            power: 190,
            ..LEAN
        },
    ),
    (
        "refinery",
        Step {
            block: "retrofit_cracker_fast",
            fluids_in: &[("heavy_oil", 500), ("hydrogen", 100)],
            fluids_out: &[("light_oil", 600)],
            ms: 7_200,
            power: 90,
            ..FAST
        },
    ),
    (
        "refinery",
        Step {
            block: "retrofit_cracker_saver",
            fluids_in: &[("heavy_oil", 500), ("hydrogen", 100)],
            fluids_out: &[("light_oil", 600)],
            ms: 10_800,
            power: 39,
            ..SAVER
        },
    ),
    (
        "refinery",
        Step {
            block: "retrofit_cracker_lean",
            fluids_in: &[("heavy_oil", 500), ("hydrogen", 70)],
            fluids_out: &[("light_oil", 600)],
            ms: 10_800,
            power: 57,
            ..LEAN
        },
    ),
    (
        "pcb",
        Step {
            block: "retrofit_etcher_fast",
            inputs: &[("pcb_drilled", 32)],
            fluids_in: &[("sulfuric_acid", 760)],
            outputs: &[("pcb_etched", 32)],
            ms: 38_400,
            power: 45,
            ..FAST
        },
    ),
    (
        "pcb",
        Step {
            block: "retrofit_etcher_saver",
            inputs: &[("pcb_drilled", 32)],
            fluids_in: &[("sulfuric_acid", 760)],
            outputs: &[("pcb_etched", 32)],
            ms: 57_600,
            power: 20,
            ..SAVER
        },
    ),
    (
        "pcb",
        Step {
            block: "retrofit_etcher_lean",
            inputs: &[("pcb_drilled", 32)],
            fluids_in: &[("sulfuric_acid", 500)],
            outputs: &[("pcb_etched", 32)],
            ms: 57_600,
            power: 28,
            ..LEAN
        },
    ),
];
