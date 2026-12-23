//! 面板厂：基板玻璃镀膜、曝光、刻蚀成阵列，再成盒、贴芯片、点亮检测，出显示屏。数值都是暂定。
//!
//! 五档做液晶屏：两张玻璃夹一层液晶，后面要背光。六档从阵列之后分出去，换成自发光屏：
//! 蒸镀发光层、薄膜封装，少一张玻璃，也不要液晶和背光。两条线共用前三道工序。
//! 每行是一个工位的数，都要挨着控制柜和配电柜。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 一粒灰就是一个坏点，但线宽比晶圆粗得多。
const CLEAN: u8 = 70;
/// 每台排风扇管这么多格内部空间：刻蚀有药液气味。
const CELLS_PER_FAN: u64 = 4000;

/// 控制柜加配电柜：玻璃自己走辊道进出的长线。
const WIRED: &[Module] = &[Module::Control, Module::Power];
/// 另加上下料台：要人添料的台子。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];

const STEP: Step = Step {
    tier: 5,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "display",
    terminal: "plant_terminal_display",
    clean: CLEAN,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "dp_coater_t5",
            inputs: &[("substrate_glass", 4), ("copper_plate", 1)],
            outputs: &[("panel_filmed", 4)],
            ms: 12_000,
            power: 240,
            ..STEP
        },
        Step {
            block: "dp_stepper_t5",
            inputs: &[("panel_filmed", 4)],
            fluids_in: &[("distilled_water", 200)],
            outputs: &[("panel_exposed", 4)],
            ms: 12_000,
            power: 300,
            ..STEP
        },
        // 药液洗过就废了：没装出液口就直接排掉，接到大型焚烧炉还能当燃料。
        Step {
            block: "dp_etcher_t5",
            inputs: &[("panel_exposed", 4)],
            fluids_in: &[("solvent", 200)],
            fluids_out: &[("waste_solvent", 200)],
            outputs: &[("panel_array", 4)],
            ms: 12_000,
            power: 120,
            ..STEP
        },
        // 阵列玻璃再盖一张彩膜玻璃，中间灌液晶，压好后一对切成六块。
        Step {
            block: "dp_cell_line_t5",
            inputs: &[("panel_array", 2), ("substrate_glass", 2)],
            fluids_in: &[("naphtha", 100)],
            outputs: &[("panel_cell", 12)],
            ms: 12_000,
            power: 160,
            modules: FED,
            ..STEP
        },
        // 贴驱动芯片，再垫上背光板。
        Step {
            block: "dp_bonder_t5",
            inputs: &[("panel_cell", 4), ("ic_g2", 1), ("plate_plastic", 1)],
            outputs: &[("panel_module", 4)],
            ms: 4_000,
            power: 80,
            modules: FED,
            ..STEP
        },
        Step {
            block: "dp_tester_t5",
            inputs: &[("panel_module", 4)],
            outputs: &[("display_panel", 4)],
            ms: 4_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        // 六档：阵列玻璃不灌液晶，改蒸一层自己发光的料，再用薄膜封住；省一张玻璃，也不要背光板。
        Step {
            block: "dp_evaporator_t6",
            tier: 6,
            inputs: &[
                ("panel_array", 2),
                ("powder_carbon", 2),
                ("powder_aluminum", 1),
            ],
            outputs: &[("panel_lit", 2)],
            ms: 12_000,
            power: 400,
            ..STEP
        },
        Step {
            block: "dp_sealer_t6",
            tier: 6,
            inputs: &[("panel_lit", 2), ("plate_plastic", 1)],
            fluids_in: &[("nitrogen", 200)],
            outputs: &[("panel_thin", 12)],
            ms: 12_000,
            power: 200,
            modules: FED,
            ..STEP
        },
        // 每块屏自己带校正数据，贴完当场点亮，不再单独过检测台。
        Step {
            block: "dp_bonder_t6",
            tier: 6,
            inputs: &[("panel_thin", 4), ("ic_g3", 1)],
            outputs: &[("display_panel_fine", 4)],
            ms: 4_000,
            power: 160,
            modules: FED,
            ..STEP
        },
    ],
};
