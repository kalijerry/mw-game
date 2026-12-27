//! 束流大厅的四种终端。束线本身不是工序：管道、腔和磁铁怎么摆、哪些终端收得到束，归
//! `mw-mod-beam`；收不到束的终端由 `crate::beam` 停着。数值都是暂定。
//!
//! 四样终端各给一条现有用途更好的一路，原来的做法都还在。

use mw_mod_plant::Module;

use super::{Plant, Step};

/// 各行共有的部分：六档设备，都要控制柜和配电柜，束流打在靶上的热由纯水带走。
const STEP: Step = Step {
    tier: 6,
    fluids_in: &[("distilled_water", 1_000)],
    fluids_out: &[("warm_water", 1_000)],
    modules: &[Module::Control, Module::Power],
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "beam",
    terminal: "plant_terminal_beam",
    clean: 0,
    needs: &[],
    steps: &[
        // 离子注入：一批顶四台注入机。
        Step {
            block: "beam_implanter",
            inputs: &[("wafer_clean", 8)],
            outputs: &[("wafer_doped", 8)],
            ms: 8_000,
            power: 200,
            ..STEP
        },
        // 同步光曝光：六档就能做第四代图形。
        Step {
            block: "beam_lithography",
            inputs: &[("wafer_filmed", 4), ("photomask", 1)],
            outputs: &[("wafer_g4", 4)],
            ms: 32_000,
            power: 400,
            ..STEP
        },
        // 打靶给失效芯块重新活化。
        Step {
            block: "beam_isotope",
            inputs: &[("decay_pellet_spent", 1)],
            outputs: &[("decay_pellet", 1)],
            ms: 20_000,
            power: 300,
            ..STEP
        },
        // 中子照相挑出有缺陷的叶片坯，涂层这一步不再看铸造厂档位出废品。
        Step {
            block: "beam_radiography",
            inputs: &[("cast_blade", 8), ("alumina", 16)],
            outputs: &[("turbine_blade", 8)],
            ms: 24_000,
            power: 400,
            ..STEP
        },
    ],
};
