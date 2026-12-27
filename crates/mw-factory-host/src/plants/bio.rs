//! 生物制造厂：营养液灭菌、扩培菌种、发酵、离心和层析出酶制剂；凝胶支架接种后灌流培养成组织，
//! 检测合格的和电极阵列接合成神经组织。数值都是暂定。
//!
//! 培养按条件算死：灭菌蒸汽、压缩空气、营养液缺哪一路，设备就停在原地等着，在制的料不会坏。
//! 成熟检测按厂房洁净度定合格数，不合格的回成失活细胞。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;
/// 无菌区的最低洁净度，比贴片厂和封装厂高。
const CLEAN: u8 = 90;

/// 各行共有的部分：六档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 6,
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "bio",
    terminal: "plant_terminal_bio",
    clean: CLEAN,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "bio_sterilizer",
            fluids_in: &[("nutrient", 1_000), ("steam", 500)],
            fluids_out: &[("sterile_medium", 1_000)],
            ms: 4_000,
            power: 40,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        // 工业菌株从通用培养基里扩出来，不用蜂和农牧。
        Step {
            block: "bio_seed_tank",
            fluids_in: &[("sterile_medium", 500), ("compressed_air", 500)],
            outputs: &[("industrial_strain", 4)],
            ms: 20_000,
            power: 30,
            ..STEP
        },
        // 连续发酵只出酶液，产量是化工控制器里分批发酵的好几倍；要换产物就用分批的。
        Step {
            block: "bio_fermenter",
            inputs: &[("industrial_strain", 1)],
            fluids_in: &[("sterile_medium", 1_000), ("compressed_air", 1_000)],
            fluids_out: &[("enzyme_broth", 1_000)],
            ms: 8_000,
            power: 80,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        Step {
            block: "bio_centrifuge",
            fluids_in: &[("enzyme_broth", 1_000)],
            fluids_out: &[("spent_broth", 800)],
            outputs: &[("crude_enzyme", 2), ("dead_cells", 1)],
            ms: 6_000,
            power: 120,
            ..STEP
        },
        Step {
            block: "bio_chromatograph",
            inputs: &[("crude_enzyme", 2)],
            fluids_in: &[("distilled_water", 500)],
            fluids_out: &[("chrom_waste", 500)],
            outputs: &[("enzyme_prep", 1)],
            ms: 8_000,
            power: 60,
            modules: &[Module::Control, Module::Power, Module::Loader],
            ..STEP
        },
        Step {
            block: "bio_seeder",
            inputs: &[("gel_scaffold", 8), ("industrial_strain", 1)],
            fluids_in: &[("sterile_medium", 500)],
            outputs: &[("seeded_scaffold", 8)],
            ms: 8_000,
            power: 30,
            modules: &[Module::Control, Module::Loader],
            ..STEP
        },
        Step {
            block: "bio_perfusion",
            inputs: &[("seeded_scaffold", 8)],
            fluids_in: &[("nutrient", 2_000)],
            fluids_out: &[("spent_broth", 2_000)],
            outputs: &[("raw_tissue", 8)],
            ms: 120_000,
            power: 40,
            modules: &[Module::Control, Module::Power, Module::Pump],
            ..STEP
        },
        Step {
            block: "bio_inspector",
            inputs: &[("raw_tissue", 8)],
            outputs: &[("mature_tissue", 8)],
            ms: 8_000,
            power: 40,
            graded: true,
            scrap: "dead_cells",
            modules: &[Module::Control, Module::Loader],
            ..STEP
        },
        Step {
            block: "bio_bonder",
            inputs: &[("mature_tissue", 2), ("electrode_array", 1)],
            fluids_in: &[("nutrient", 500)],
            fluids_out: &[("spent_broth", 500)],
            outputs: &[("neural_tissue", 1)],
            ms: 16_000,
            power: 60,
            ..STEP
        },
    ],
};
