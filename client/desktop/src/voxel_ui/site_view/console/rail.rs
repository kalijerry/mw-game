//! 货运车站：发车间隔、发车条件、优先、收货种类和缺货量五组多选一，线路号加减。

use super::specs::{stepper, Choice, Spec};

pub(super) const RAIL: Spec = Spec {
    state: true,
    stored: &[],
    right: "rail_train",
    progress: false,
    choices: &[
        Choice {
            caption: "ui.site.console.interval",
            row: "rail_slot",
            options: &[
                ("rslot:0", "rail_when_full", "ui.site.value.rail_when_full"),
                ("rslot:30", "30", "ui.site.console.s30"),
                ("rslot:60", "60", "ui.site.console.s60"),
                ("rslot:120", "120", "ui.site.console.s120"),
                ("rslot:300", "300", "ui.site.console.s300"),
            ],
        },
        Choice {
            caption: "ui.site.console.rail_depart",
            row: "rail_wait",
            options: &[
                ("rwait:0", "rail_go_any", "ui.site.console.rail_go_any"),
                ("rwait:1", "rail_wait_full", "ui.site.value.rail_wait_full"),
            ],
        },
        Choice {
            caption: "ui.site.console.rail_rank",
            row: "rail_rank",
            options: &[
                ("rpri:0", "rail_normal", "ui.site.console.rail_normal"),
                ("rpri:1", "rail_priority", "ui.site.value.rail_priority"),
            ],
        },
        Choice {
            caption: "ui.site.console.rail_take",
            row: "rail_take",
            options: &[
                ("rtake:0", "rail_kind_0", "ui.site.console.kind0"),
                ("rtake:1", "rail_kind_1", "ui.site.console.kind1"),
                ("rtake:2", "rail_kind_2", "ui.site.console.kind2"),
                ("rtake:3", "rail_kind_3", "ui.site.console.kind3"),
                ("rtake:4", "rail_kind_4", "ui.site.console.kind4"),
                ("rtake:5", "rail_kind_5", "ui.site.console.kind5"),
            ],
        },
        Choice {
            caption: "ui.site.console.rail_need",
            row: "rail_need",
            options: &[
                ("rneed:0", "0", "ui.site.console.need0"),
                ("rneed:64", "64", "ui.site.console.need64"),
                ("rneed:256", "256", "ui.site.console.need256"),
                ("rneed:1024", "1024", "ui.site.console.need1024"),
            ],
        },
    ],
    steppers: &[stepper("ui.site.console.line", "rail_line", "rline:")],
    gauges: &[],
};
