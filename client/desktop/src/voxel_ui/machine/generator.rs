//! 发电机窗口的版式：一个燃料格加油箱量表。联机机器窗口的适配层用它。

use mw_ui::i18n::tr;
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineSpec, SlotRole, SlotSpec};
use mw_ui::Rect;

pub(super) fn layout(title: &str) -> MachineSpec {
    MachineSpec {
        title: title.to_string(),
        height: 98.0,
        slots: vec![SlotSpec {
            x: 63.0,
            y: 31.0,
            role: SlotRole::Fuel,
        }],
        gauges: vec![GaugeSpec {
            rect: Rect::new(16.0, 8.0, 12.0, 78.0),
            kind: GaugeKind::Energy,
            label: tr("desk.vui.furnace_fuel"),
        }],
    }
}
