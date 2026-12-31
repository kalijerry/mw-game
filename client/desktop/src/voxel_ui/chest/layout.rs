//! 箱子、发射器与自动合成器的槽位布局定义。

use mw_play::CRAFTER_SLOTS;
use mw_ui::machine::{MachineSpec, SlotRole, SlotSpec};

const CHEST_COLS: usize = 9;

/// 只有合成器是这个格数：左边 3×3 合成格，中间是配方按钮，右边一格出成品。
fn crafter_layout(title: &str) -> MachineSpec {
    let mut slots: Vec<SlotSpec> = (0..CRAFTER_SLOTS - 1)
        .map(|i| SlotSpec {
            x: (i % 3) as f32 * 39.0,
            y: (i / 3) as f32 * 39.0,
            role: SlotRole::Input,
        })
        .collect();
    slots.push(SlotSpec {
        x: 6.0 * 39.0,
        y: 39.0,
        role: SlotRole::Output,
    });
    MachineSpec {
        title: title.to_string(),
        height: 3.0 * 39.0,
        slots,
        gauges: Vec::new(),
    }
}

/// 发射器与投掷器固定 3×3 九格窗口。
fn emitter_layout(title: &str) -> MachineSpec {
    let slots = (0..9)
        .map(|i| SlotSpec {
            x: (i % 3) as f32 * 39.0 + 3.0 * 39.0,
            y: (i / 3) as f32 * 39.0,
            role: SlotRole::Input,
        })
        .collect();
    MachineSpec {
        title: title.to_string(),
        height: 3.0 * 39.0,
        slots,
        gauges: Vec::new(),
    }
}

pub(super) fn layout(title: &str, slots: usize, emitter: bool) -> MachineSpec {
    if slots == CRAFTER_SLOTS {
        return crafter_layout(title);
    }
    if emitter && slots == 9 {
        return emitter_layout(title);
    }
    let rows = slots.div_ceil(CHEST_COLS);
    MachineSpec {
        title: title.to_string(),
        height: rows as f32 * 39.0,
        slots: (0..slots)
            .map(|i| SlotSpec {
                x: (i % CHEST_COLS) as f32 * 39.0,
                y: (i / CHEST_COLS) as f32 * 39.0,
                role: SlotRole::Input,
            })
            .collect(),
        gauges: Vec::new(),
    }
}
