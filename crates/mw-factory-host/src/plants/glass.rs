//! 玻璃厂：纯碱窑、熔窑、锡槽、退火窑、切割、钢化和研磨，出平板玻璃（建筑和汽车车窗用）与基板玻璃。数值都是暂定。
//!
//! 分两种规模。车间级（三档）是一座小熔窑：6 份细沙出 8 块玻璃。厂房级（四档）是浮法线，多一道配料和
//! 压成原片的长工序：12 份细沙出 20 块玻璃。每一段是一台单独的设备，同一段多放几台产能就跟着加。
//! 纯碱是厂里用石灰岩和煤慢慢烧的；中间品全留在厂里。

use mw_plant_hall::{Capability, Need, Per};

use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。
const CELLS_PER_FAN: u64 = 4000;

/// 车间级小设备。
const SHOP: Step = Step {
    tier: 3,
    ..Step::EMPTY
};

/// 浮法线的各段。
const LINE: Step = Step {
    tier: 4,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "glass",
    terminal: "plant_terminal_glass",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    steps: &[
        Step {
            block: "glass_soda_kiln_t3",
            inputs: &[("limestone", 2), ("coal", 1)],
            outputs: &[("soda_ash", 4)],
            ms: 8_000,
            power: 20,
            ..SHOP
        },
        Step {
            block: "glass_pot_kiln_t3",
            inputs: &[("sand", 6), ("soda_ash", 1), ("coal", 1)],
            outputs: &[("glass", 8)],
            ms: 12_000,
            power: 30,
            ..SHOP
        },
        Step {
            block: "glass_batcher_t4",
            inputs: &[("sand", 12), ("soda_ash", 2), ("limestone", 2)],
            outputs: &[("glass_batch", 20)],
            ms: 4_000,
            power: 60,
            ..LINE
        },
        Step {
            block: "glass_melter_t4",
            inputs: &[("glass_batch", 20), ("coal", 2)],
            outputs: &[("glass_gob", 20)],
            ms: 8_000,
            power: 200,
            ..LINE
        },
        Step {
            block: "glass_float_bath_t4",
            inputs: &[("glass_gob", 10)],
            outputs: &[("glass_ribbon", 10)],
            ms: 4_000,
            power: 150,
            ..LINE
        },
        Step {
            block: "glass_lehr_t4",
            inputs: &[("glass_ribbon", 10)],
            outputs: &[("glass_sheet", 10)],
            ms: 4_000,
            power: 80,
            ..LINE
        },
        Step {
            block: "glass_cutter_t4",
            inputs: &[("glass_sheet", 5)],
            outputs: &[("glass_blank", 5)],
            ms: 2_000,
            power: 40,
            ..LINE
        },
        Step {
            block: "glass_temperer_t4",
            inputs: &[("glass_blank", 5)],
            outputs: &[("glass", 5)],
            ms: 2_000,
            power: 80,
            ..LINE
        },
        Step {
            block: "glass_polisher_t4",
            inputs: &[("glass_sheet", 2)],
            outputs: &[("substrate_glass", 2)],
            ms: 4_000,
            power: 100,
            ..LINE
        },
    ],
};
