//! 机器窗口的槽位/量表布局与库存格填充/统计辅助函数。

use std::collections::BTreeMap;

use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack};
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineSpec, SlotRole, SlotSpec};
use mw_ui::Rect;

/// 输入格和输出格的数量，各排成两行两列。
pub const IN_SLOTS: usize = 4;
/// 输出格的数量。
pub const OUT_SLOTS: usize = 4;

/// 机器窗口的槽位与量表布局：左四格输入、右四格输出，中间进度条，左侧供电条。
pub fn layout(title: &str) -> MachineSpec {
    let slot = |col: usize, row: usize, base: f32, role| SlotSpec {
        x: base + col as f32 * 39.0,
        y: 6.0 + row as f32 * 39.0,
        role,
    };
    let mut slots = Vec::new();
    for i in 0..IN_SLOTS {
        slots.push(slot(i % 2, i / 2, 40.0, SlotRole::Input));
    }
    for i in 0..OUT_SLOTS {
        slots.push(slot(i % 2, i / 2, 232.0, SlotRole::Output));
    }
    MachineSpec {
        title: title.to_string(),
        height: 90.0,
        slots,
        gauges: vec![
            GaugeSpec {
                rect: Rect::new(136.0, 30.0, 80.0, 10.0),
                kind: GaugeKind::Progress,
                label: mw_ui::i18n::tr("ui.machine.gauge_progress"),
            },
            GaugeSpec {
                rect: Rect::new(10.0, 6.0, 12.0, 78.0),
                kind: GaugeKind::Energy,
                label: mw_ui::i18n::tr("ui.machine.gauge_power"),
            },
        ],
    }
}

/// 把物品摆进 `range` 内的格子，每格不超过堆叠上限；返回实际摆入的数量。放不下的部分丢弃。
pub fn fill(
    reg: &ItemRegistry,
    slots: &mut Inventory,
    range: std::ops::Range<usize>,
    items: Vec<(u32, u32)>,
) -> BTreeMap<u32, u32> {
    let mut shown = BTreeMap::new();
    let mut cell = range.clone();
    for (id, mut left) in items {
        let item = ItemId(id);
        if id as usize >= reg.len() {
            continue;
        }
        while left > 0 {
            let Some(i) = cell.next() else { return shown };
            let n = left.min(reg.max_stack(item));
            slots.set(i, Some(ItemStack::new(item, n)));
            *shown.entry(id).or_insert(0) += n;
            left -= n;
        }
    }
    shown
}

/// 统计 `range` 内各物品的总件数。
pub fn totals(slots: &Inventory, range: std::ops::Range<usize>) -> BTreeMap<u32, u32> {
    let mut t = BTreeMap::new();
    for s in range.filter_map(|i| slots.get(i)) {
        *t.entry(s.item.0).or_insert(0) += s.count;
    }
    t
}
