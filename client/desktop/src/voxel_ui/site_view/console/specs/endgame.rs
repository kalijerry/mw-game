//! 终局设备页面的版面登记：储能塔、催化熔炉、缆绳锚点、交换机柜、磁阱。

use super::{gauge, Spec};

/// 进度条类页面：没有要选的，只有状态、右侧一行和几条量条。
const fn bars(state: bool, right: &'static str, gauges: &'static [super::Gauge]) -> Spec {
    Spec {
        state,
        stored: &[],
        right,
        progress: false,
        choices: &[],
        steppers: &[],
        gauges,
    }
}

pub(super) const TOWER: Spec = bars(
    true,
    "endgame_layers",
    &[gauge("endgame_stored", "ui.site.console.stored", true)],
);

pub(super) const CATALYST: Spec = bars(
    true,
    "catalyst_focus",
    &[
        gauge("catalyst_made", "ui.site.console.made", true),
        gauge("catalyst_fed", "ui.site.console.fed", true),
        gauge("catalyst_full", "ui.site.console.full", true),
    ],
);

pub(super) const TETHER: Spec = bars(
    true,
    "tether_site",
    &[gauge("tether_lowered", "ui.site.console.cable", true)],
);

/// 第一行就是读数，不是整页状态。
pub(super) const COMPUTE: Spec = bars(
    false,
    "compute_units",
    &[
        gauge("compute_racks", "ui.site.console.racks", false),
        gauge("compute_optical", "ui.site.console.optical", false),
    ],
);

pub(super) const TRAP: Spec = bars(
    false,
    "antimatter_reserve",
    &[gauge("antimatter_stock", "ui.site.console.trap", true)],
);
