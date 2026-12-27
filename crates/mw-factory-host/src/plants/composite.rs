//! 复合材料厂：预浸、按受力方向铺层装袋、进热压罐固化、脱模、超声检测，最后胶接成件。数值都是暂定。
//!
//! 智能时代的厂（六档）。铺层要洁净，检测的合格数按开工时的洁净度定。
//! 热压罐整炉同一种件最省电；梁板混装不用攒料换炉，但炉膛空着一半。
//! 做梁的工位要排成一条直线，长件掉不了头。

use mw_mod_plant::Module;

use super::{Plant, Step};

/// 铺层要求的最低洁净度。
const CLEAN: u8 = 90;

/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 铺层机带真空袋台。
const BAGGED: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Stage("comp_vacuum_table"),
];
/// 热压罐带气源站。
const PRESSED: &[Module] = &[
    Module::Control,
    Module::Power,
    Module::Stage("comp_pressure_station"),
];
/// 搬大件的工位要上下料台。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];

const STEP: Step = Step {
    tier: 6,
    modules: WIRED,
    ..Step::EMPTY
};

/// 一炉的工时和每秒用电，三种热压罐相同。
const CURE: Step = Step {
    ms: 32_000,
    power: 400,
    modules: PRESSED,
    ..STEP
};

pub(super) const PLANT: Plant = Plant {
    name: "composite",
    terminal: "plant_terminal_composite",
    clean: CLEAN,
    needs: &[],
    steps: &[
        Step {
            block: "comp_prepreg_t6",
            inputs: &[("carbon_tow", 8), ("epoxy_resin", 2)],
            outputs: &[("prepreg", 8)],
            ms: 8_000,
            power: 100,
            ..STEP
        },
        Step {
            block: "comp_layup_uni_t6",
            inputs: &[("prepreg", 8), ("polyimide_film", 1)],
            outputs: &[("bagged_beam", 2)],
            ms: 12_000,
            power: 80,
            modules: BAGGED,
            long: true,
            ..STEP
        },
        Step {
            block: "comp_layup_quasi_t6",
            inputs: &[("prepreg", 12), ("polyimide_film", 1)],
            outputs: &[("bagged_panel", 2)],
            ms: 24_000,
            power: 80,
            modules: BAGGED,
            ..STEP
        },
        Step {
            block: "comp_autoclave_beam_t6",
            inputs: &[("bagged_beam", 8)],
            fluids_in: &[("nitrogen", 1_000)],
            outputs: &[("cured_beam", 8)],
            long: true,
            ..CURE
        },
        Step {
            block: "comp_autoclave_panel_t6",
            inputs: &[("bagged_panel", 8)],
            fluids_in: &[("nitrogen", 1_000)],
            outputs: &[("cured_panel", 8)],
            ..CURE
        },
        Step {
            block: "comp_autoclave_mixed_t6",
            inputs: &[("bagged_beam", 2), ("bagged_panel", 2)],
            fluids_in: &[("nitrogen", 1_000)],
            outputs: &[("cured_beam", 2), ("cured_panel", 2)],
            long: true,
            ..CURE
        },
        Step {
            block: "comp_trim_beam_t6",
            inputs: &[("cured_beam", 4)],
            outputs: &[("trimmed_beam", 4), ("composite_offcut", 1)],
            ms: 8_000,
            power: 60,
            modules: FED,
            long: true,
            ..STEP
        },
        Step {
            block: "comp_trim_panel_t6",
            inputs: &[("cured_panel", 4)],
            outputs: &[("trimmed_panel", 4), ("composite_offcut", 2)],
            ms: 8_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        Step {
            block: "comp_ndt_beam_t6",
            inputs: &[("trimmed_beam", 8)],
            outputs: &[("composite_beam", 8)],
            ms: 8_000,
            power: 40,
            graded: true,
            scrap: "flawed_laminate",
            long: true,
            ..STEP
        },
        Step {
            block: "comp_ndt_panel_t6",
            inputs: &[("trimmed_panel", 8)],
            outputs: &[("composite_panel", 8)],
            ms: 8_000,
            power: 40,
            graded: true,
            scrap: "flawed_laminate",
            ..STEP
        },
        // 补过的件不敢再当梁用，一律降成板。
        Step {
            block: "comp_repair_t6",
            inputs: &[("flawed_laminate", 4), ("prepreg", 2)],
            outputs: &[("composite_panel", 3)],
            ms: 16_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "comp_chopper_t6",
            inputs: &[("composite_offcut", 8)],
            outputs: &[("chopped_fiber", 8)],
            ms: 8_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "comp_wing_bond_t6",
            inputs: &[("composite_beam", 1), ("composite_panel", 2)],
            outputs: &[("vehicle_wing", 24)],
            ms: 16_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        Step {
            block: "comp_blade_bond_t6",
            inputs: &[("composite_beam", 2)],
            outputs: &[("vehicle_propeller", 1)],
            ms: 12_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "comp_tank_bond_t6",
            inputs: &[
                ("composite_panel", 8),
                ("composite_beam", 2),
                ("plate_aluminum", 4),
            ],
            outputs: &[("rocket_tank", 1)],
            ms: 24_000,
            power: 120,
            modules: FED,
            ..STEP
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::PLANT;

    /// 每件固化件花的电：整炉同形比混装省。
    #[test]
    fn mixed_loads_cost_more_per_piece() {
        let per_piece = |block: &str| {
            let step = PLANT.steps.iter().find(|s| s.block == block).unwrap();
            let made: u32 = step.outputs.iter().map(|&(_, n)| n).sum();
            u64::from(step.power) * step.ms / u64::from(made)
        };
        let mixed = per_piece("comp_autoclave_mixed_t6");
        assert!(mixed > per_piece("comp_autoclave_beam_t6"));
        assert!(mixed > per_piece("comp_autoclave_panel_t6"));
    }
}
