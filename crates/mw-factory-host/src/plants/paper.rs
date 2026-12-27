//! 造纸厂：削片，机械磨浆或蒸煮化学浆，洗浆、漂白、打浆，纸机抄纸烘干，印刷。数值都是暂定。
//!
//! 信息时代的厂（五档）。化学浆出黑液：蒸发、进回收炉、熔渣苛化，碱大半回到蒸煮锅，
//! 白泥进回转窑烧回生石灰。不回收就一直买碱、处理废液。
//! 纸机的网部、压榨部和烘缸要排成一条直线，纸页是连着走的。

use mw_mod_plant::Module;

use super::{Plant, Step};

/// 只要电和控制。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 走浆走液的还要泵。
const PUMPED: &[Module] = &[Module::Control, Module::Power, Module::Pump];

const STEP: Step = Step {
    tier: 5,
    modules: PUMPED,
    ..Step::EMPTY
};

/// 纸机各段：同一条直线上，带泵。
const WEB: Step = Step {
    long: true,
    ms: 8_000,
    ..STEP
};

pub(super) const PLANT: Plant = Plant {
    name: "paper",
    terminal: "plant_terminal_paper",
    clean: 0,
    needs: &[],
    steps: &[
        Step {
            block: "paper_chipper_t5",
            inputs: &[("log", 4)],
            outputs: &[("wood_chip", 16)],
            ms: 4_000,
            power: 80,
            modules: WIRED,
            ..STEP
        },
        // 机械浆：得率高、耗电大，只够做纸板。
        Step {
            block: "paper_grinder_t5",
            inputs: &[("wood_chip", 8)],
            fluids_in: &[("water", 1_000)],
            outputs: &[("mech_pulp", 10)],
            fluids_out: &[("white_water", 500)],
            ms: 8_000,
            power: 300,
            ..STEP
        },
        // 化学浆：得率低、强度高，出黑液。
        Step {
            block: "paper_digester_t5",
            inputs: &[("wood_chip", 16)],
            fluids_in: &[("white_liquor", 2_000), ("steam", 1_000)],
            outputs: &[("brown_stock", 8)],
            fluids_out: &[("black_liquor", 2_000)],
            ms: 16_000,
            power: 80,
            ..STEP
        },
        Step {
            block: "paper_washer_t5",
            inputs: &[("brown_stock", 8)],
            fluids_in: &[("water", 1_000)],
            outputs: &[("kraft_pulp", 8)],
            fluids_out: &[("white_water", 1_000)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        // 氯漂快、不掉料，废水多。
        Step {
            block: "paper_bleach_chlorine_t5",
            inputs: &[("kraft_pulp", 8)],
            fluids_in: &[("chlorine", 500), ("water", 1_000)],
            outputs: &[("bleached_pulp", 8)],
            fluids_out: &[("bleach_effluent", 1_500)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        // 氧漂慢、掉一成料，废水少。
        Step {
            block: "paper_bleach_oxygen_t5",
            inputs: &[("kraft_pulp", 8)],
            fluids_in: &[("oxygen", 1_000), ("steam", 500)],
            outputs: &[("bleached_pulp", 7)],
            fluids_out: &[("waste_water", 500)],
            ms: 16_000,
            power: 60,
            ..STEP
        },
        // 打浆度低、浆料游离：抄出来疏松透水，就是滤纸。
        Step {
            block: "paper_beater_free_t5",
            inputs: &[("bleached_pulp", 4)],
            fluids_in: &[("water", 500)],
            outputs: &[("filter_paper", 4)],
            ms: 8_000,
            power: 60,
            ..STEP
        },
        Step {
            block: "paper_beater_fine_t5",
            inputs: &[("kraft_pulp", 4)],
            fluids_in: &[("water", 500)],
            outputs: &[("insulation_stock", 4)],
            ms: 16_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "paper_blender_t5",
            inputs: &[("mech_pulp", 6), ("kraft_pulp", 2)],
            fluids_in: &[("water", 500)],
            outputs: &[("board_stock", 8)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "paper_evaporator_t5",
            fluids_in: &[("black_liquor", 2_000), ("steam", 500)],
            fluids_out: &[("heavy_liquor", 500), ("waste_water", 1_500)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "paper_recovery_boiler_t5",
            fluids_in: &[("heavy_liquor", 500), ("water", 1_500)],
            outputs: &[("green_smelt", 2)],
            fluids_out: &[("steam", 1_500)],
            ms: 8_000,
            power: 20,
            ..STEP
        },
        // 回来的白液比蒸煮用掉的少一点，差额拿碱补。
        Step {
            block: "paper_causticizer_t5",
            inputs: &[("green_smelt", 2), ("quicklime", 1)],
            fluids_in: &[("water", 1_900)],
            outputs: &[("lime_mud", 1)],
            fluids_out: &[("white_liquor", 1_900)],
            ms: 8_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "paper_lime_kiln_t5",
            inputs: &[("lime_mud", 4)],
            outputs: &[("quicklime", 4)],
            ms: 16_000,
            power: 160,
            modules: WIRED,
            ..STEP
        },
        Step {
            block: "paper_former_t5",
            inputs: &[("bleached_pulp", 4)],
            fluids_in: &[("water", 2_000)],
            outputs: &[("wet_web", 4)],
            fluids_out: &[("white_water", 1_500)],
            power: 80,
            ..WEB
        },
        Step {
            block: "paper_press_t5",
            inputs: &[("wet_web", 4)],
            outputs: &[("pressed_web", 4)],
            fluids_out: &[("white_water", 500)],
            power: 100,
            ..WEB
        },
        Step {
            block: "paper_dryer_fast_t5",
            inputs: &[("pressed_web", 4)],
            fluids_in: &[("steam", 500)],
            outputs: &[("paper", 16)],
            power: 80,
            ..WEB
        },
        Step {
            block: "paper_dryer_slow_t5",
            inputs: &[("pressed_web", 4)],
            fluids_in: &[("steam", 500)],
            outputs: &[("drawing_paper", 6)],
            ms: 16_000,
            power: 40,
            ..WEB
        },
        Step {
            block: "paper_sheet_mould_t5",
            inputs: &[("insulation_stock", 4)],
            fluids_in: &[("steam", 500)],
            outputs: &[("insulation_paper", 6)],
            fluids_out: &[("white_water", 500)],
            ms: 12_000,
            power: 80,
            ..WEB
        },
        Step {
            block: "paper_board_machine_t5",
            inputs: &[("board_stock", 8)],
            fluids_in: &[("steam", 500)],
            outputs: &[("kraft_board", 8)],
            fluids_out: &[("white_water", 500)],
            power: 100,
            ..WEB
        },
        // 白水逆流回前段：收回九成水和跑掉的短纤。
        Step {
            block: "paper_saveall_t5",
            fluids_in: &[("white_water", 4_000)],
            outputs: &[("mech_pulp", 1)],
            fluids_out: &[("water", 3_600)],
            ms: 4_000,
            power: 20,
            ..STEP
        },
        Step {
            block: "paper_printer_t5",
            inputs: &[("paper", 8), ("dye_blue", 1)],
            outputs: &[("printed_label", 16)],
            ms: 8_000,
            power: 40,
            modules: WIRED,
            ..STEP
        },
    ],
};
