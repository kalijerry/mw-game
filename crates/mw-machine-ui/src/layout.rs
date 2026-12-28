//! 机器窗口的槽位/量表布局与库存格填充/统计辅助函数。

use std::collections::BTreeMap;

use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack};
use mw_ui::draw::Color;
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineSpec, SlotRole, SlotSpec};
use mw_ui::Rect;

/// 不知道机器用几格时的输入格数。
pub const IN_SLOTS: usize = 4;
/// 不知道机器用几格时的输出格数。
pub const OUT_SLOTS: usize = 4;

/// 窗口上的一个液槽。
pub struct TankCell {
    /// 是否为输出罐。
    pub output: bool,
    /// 液体颜色；空罐给纯黑。
    pub color: Color,
    /// 槽下写的液体名。
    pub name: String,
}

/// 物品格间距。
const PITCH: f32 = 39.0;
/// 液槽的宽与高（下面另有两行字）。
const TANK: (f32, f32) = (24.0, 56.0);
/// 一排液槽连字占的高。
const TANK_ROW: f32 = 84.0;
/// 机器区的最小高度。
const MIN_HEIGHT: f32 = 90.0;
/// 单排物品格的顶，格子中线对着进度条。
const ONE_ROW_TOP: f32 = 17.0;
/// 整宽摆开时一行几格。
const WIDE: usize = 9;
/// 进度条左右两端。
const BAR: (f32, f32) = (136.0, 216.0);
/// 供电条的左缘与宽。
const POWER: (f32, f32) = (4.0, 12.0);
/// 供电条让出这一条后，进料格子最左只能到这里。
const INPUT_LEFT: f32 = POWER.0 + POWER.1 + 6.0;

/// 一侧几列几行物品格。
fn grid(n: usize) -> (usize, usize) {
    let cols = match n {
        0 => return (0, 0),
        1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    (cols, n.div_ceil(cols))
}

/// 一排放几个液槽：产物超过四个时三个一排，窗口才不会高出屏幕。
fn tanks_across(output: bool, tanks: usize) -> usize {
    if output && tanks > 4 {
        3
    } else {
        2
    }
}

/// 一侧内容的高：物品格在上，液槽在下。
fn side_height(items: usize, output: bool, tanks: usize) -> f32 {
    let rows = tanks.div_ceil(tanks_across(output, tanks));
    grid(items).1 as f32 * PITCH + rows as f32 * TANK_ROW
}

/// 机器窗口的槽位与量表布局：四格输入、四格输出。不知道机器用几格时用它。
pub fn layout(title: &str) -> MachineSpec {
    sized_layout(title, IN_SLOTS, OUT_SLOTS, &[])
}

/// 按这台机器用到的格数和液槽摆版面：左边进料、中间进度条、右边产物，最左是供电条。
///
/// `spec.slots` 先是 `inputs` 个输入格，再是 `outputs` 个输出格；
/// `spec.gauges` 先是进度和供电，之后按 `tanks` 的顺序每槽一个。
pub fn sized_layout(title: &str, inputs: usize, outputs: usize, tanks: &[TankCell]) -> MachineSpec {
    if tanks.is_empty() && (inputs == 0 && outputs > WIDE || outputs == 0 && inputs > WIDE) {
        return storage_layout(title, inputs, outputs);
    }
    let of = |output: bool| tanks.iter().filter(|t| t.output == output).count();
    let need = [
        side_height(inputs, false, of(false)),
        side_height(outputs, true, of(true)),
    ];
    let height = (need[0].max(need[1]) + 12.0).max(MIN_HEIGHT);
    // 进料三列时格子会顶到供电条上：缩短进度条，把进料整体右移。
    let widest = grid(inputs).0 as f32 * PITCH - 3.0;
    let bar = BAR.0.max(INPUT_LEFT + widest + 16.0);
    let mut slots = Vec::new();
    let mut gauges = vec![
        GaugeSpec {
            rect: Rect::new(bar, 30.0, BAR.1 - bar, 10.0),
            kind: GaugeKind::Progress,
            label: mw_ui::i18n::tr("ui.machine.gauge_progress"),
        },
        GaugeSpec {
            rect: Rect::new(POWER.0, 6.0, POWER.1, height - 12.0),
            kind: GaugeKind::Energy,
            label: mw_ui::i18n::tr("ui.machine.gauge_power"),
        },
    ];
    let mut cells = Vec::new();
    for (output, count, have) in [(false, inputs, need[0]), (true, outputs, need[1])] {
        let (cols, rows) = grid(count);
        // 进料靠着进度条的左端，产物靠着右端。
        let width = cols as f32 * PITCH - 3.0;
        let left = if output {
            BAR.1 + 16.0
        } else {
            bar - 16.0 - width
        };
        // 只有一排格子时和进度条对齐，否则上下居中。
        let top = if rows == 1 && of(output) == 0 {
            ONE_ROW_TOP
        } else {
            6.0_f32.max(((height - have) / 2.0).floor())
        };
        let role = if output {
            SlotRole::Output
        } else {
            SlotRole::Input
        };
        for i in 0..count {
            slots.push(SlotSpec {
                x: left + (i % cols) as f32 * PITCH,
                y: top + (i / cols) as f32 * PITCH,
                role,
            });
        }
        let y = top + rows as f32 * PITCH;
        let side: Vec<_> = tanks.iter().filter(|t| t.output == output).collect();
        let per = tanks_across(output, side.len());
        let pitch = match (output, per) {
            (true, 2) => 52.0,
            (true, _) => 40.0,
            _ => 46.0,
        };
        let across = side.len().min(per) as f32;
        let start = if output {
            BAR.1 + 16.0
        } else {
            bar - 16.0 - across * pitch
        };
        for (i, tank) in side.into_iter().enumerate() {
            let x = start + (i % per) as f32 * pitch + (pitch - TANK.0) / 2.0;
            cells.push(GaugeSpec {
                rect: Rect::new(x, y + (i / per) as f32 * TANK_ROW, TANK.0, TANK.1),
                kind: GaugeKind::Fluid(tank.color),
                label: tank.name.clone(),
            });
        }
    }
    gauges.append(&mut cells);
    MachineSpec {
        title: title.to_string(),
        height,
        slots,
        gauges,
    }
}

/// 不用电的机器不画供电条。量表的次序不变，只把它收成零尺寸。
pub fn hide_power(spec: &mut MachineSpec) {
    for g in spec
        .gauges
        .iter_mut()
        .filter(|g| g.kind == GaugeKind::Energy)
    {
        g.rect = Rect::new(0.0, 0.0, 0.0, 0.0);
        g.label = String::new();
    }
}

/// 只有一侧有货且超过九格：九格一行整宽摆开，进度和供电量表不画。
fn storage_layout(title: &str, inputs: usize, outputs: usize) -> MachineSpec {
    let (count, role) = if inputs == 0 {
        (outputs, SlotRole::Output)
    } else {
        (inputs, SlotRole::Input)
    };
    let slots = (0..count)
        .map(|i| SlotSpec {
            x: 2.0 + (i % WIDE) as f32 * PITCH,
            y: 6.0 + (i / WIDE) as f32 * PITCH,
            role,
        })
        .collect();
    let hidden = |kind: GaugeKind| GaugeSpec {
        rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        kind,
        label: String::new(),
    };
    MachineSpec {
        title: title.to_string(),
        height: 12.0 + count.div_ceil(WIDE) as f32 * PITCH,
        slots,
        gauges: vec![hidden(GaugeKind::Progress), hidden(GaugeKind::Energy)],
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
