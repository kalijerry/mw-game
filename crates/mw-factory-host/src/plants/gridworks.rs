//! 电网器材厂：瓷泥、制坯、干燥、上釉、烧成、耐压试验；变压器油精制、油箱焊接、器身装配、真空干燥、注油和试验。胶装户外串和装套管在装配机里做（厂内用掉的料不出厂，所以不放在这里）。数值暂定。
//!
//! 一炉 16 件总有 1 件过不了耐压，按固定数出，不掷骰子；碎了的磨回瓷泥，料不丢。

use mw_mod_plant::Module;

use super::{Plant, Step};

/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];

const STEP: Step = Step {
    tier: 4,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "gridworks",
    terminal: "plant_terminal_gridworks",
    clean: 0,
    needs: &[],
    steps: &[
        Step {
            block: "porcelain_mill_t4",
            inputs: &[("clay", 12), ("sand", 4)],
            outputs: &[("porcelain_body", 16)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "porcelain_crusher_t4",
            inputs: &[("porcelain_scrap", 4), ("clay", 1)],
            outputs: &[("porcelain_body", 4)],
            ms: 8_000,
            power: 30,
            ..STEP
        },
        Step {
            block: "porcelain_press_t4",
            inputs: &[("porcelain_body", 16)],
            outputs: &[("porcelain_green", 16)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "porcelain_dryer_t4",
            inputs: &[("porcelain_green", 16)],
            outputs: &[("porcelain_dry", 16)],
            ms: 64_000,
            power: 10,
            ..STEP
        },
        Step {
            block: "porcelain_glazer_t4",
            inputs: &[("porcelain_dry", 16), ("ash_glaze", 2)],
            outputs: &[("porcelain_glazed", 16)],
            ms: 8_000,
            power: 20,
            ..STEP
        },
        Step {
            block: "porcelain_kiln_t4",
            inputs: &[("porcelain_glazed", 16), ("coal", 4)],
            outputs: &[("porcelain_fired", 16)],
            ms: 120_000,
            power: 30,
            ..STEP
        },
        Step {
            block: "hipot_bench_t4",
            inputs: &[("porcelain_fired", 16)],
            outputs: &[("insulator", 15), ("porcelain_scrap", 1)],
            ms: 16_000,
            power: 100,
            ..STEP
        },
        // 变压器：油、油箱、器身三路，合装注油，试验。
        Step {
            block: "xfmr_oil_purifier_t4",
            inputs: &[("clay", 1)],
            fluids_in: &[("lube_base", 4000)],
            outputs: &[],
            fluids_out: &[("transformer_oil", 4000)],
            ms: 16_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "xfmr_oil_filter_t4",
            inputs: &[("clay", 1)],
            fluids_in: &[("transformer_oil_used", 2000)],
            outputs: &[],
            fluids_out: &[("transformer_oil", 1600)],
            ms: 16_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "xfmr_tank_welder_t4",
            inputs: &[("plate_steel", 12), ("pipe", 4)],
            outputs: &[("transformer_tank", 2)],
            ms: 24_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "xfmr_stacker_t4",
            inputs: &[("transformer_core", 2), ("winding_copper", 4)],
            outputs: &[("transformer_active_wet", 2)],
            ms: 32_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "xfmr_dryer_t4",
            inputs: &[("transformer_active_wet", 2)],
            outputs: &[("transformer_active", 2)],
            ms: 120_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "xfmr_filler_t4",
            inputs: &[
                ("transformer_active", 2),
                ("transformer_tank", 2),
                ("bushing_hv", 4),
            ],
            fluids_in: &[("transformer_oil", 4000)],
            outputs: &[("transformer_filled", 2)],
            fluids_out: &[("transformer_oil_used", 500)],
            ms: 24_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "xfmr_test_bench_t4",
            inputs: &[("transformer_filled", 2)],
            outputs: &[("transformer_unit", 2)],
            ms: 16_000,
            power: 100,
            ..STEP
        },
    ],
};
