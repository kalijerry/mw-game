//! 各类页面的版面登记。

use super::control_room;

/// 一组多选一：标题键、当前值在哪一行、各项的（按钮键、行值、文字键）。
pub(super) struct Choice {
    pub(super) caption: &'static str,
    pub(super) row: &'static str,
    pub(super) options: &'static [(&'static str, &'static str, &'static str)],
}

/// “现有 / 需要”形式的行画成量条；`limit` 为真时第二个数是上限。
pub(super) struct Gauge {
    pub(super) row: &'static str,
    pub(super) label: &'static str,
    pub(super) limit: bool,
}

/// 一类页面的版面登记。
pub(in super::super) struct Spec {
    /// 状态行右侧写哪一行；`progress` 为真时它是“第几 / 共几”，同时画进度条。
    pub(super) right: &'static str,
    pub(super) progress: bool,
    pub(super) choices: &'static [Choice],
    pub(super) steppers: &'static [Stepper],
    pub(super) gauges: &'static [Gauge],
}

/// 一个能加减的数：按钮键是“前缀 + 目标值”，当前值在 `row` 行。
pub(super) struct Stepper {
    pub(super) caption: &'static str,
    pub(super) row: &'static str,
    pub(super) prefix: &'static str,
}

const fn stepper(caption: &'static str, row: &'static str, prefix: &'static str) -> Stepper {
    Stepper {
        caption,
        row,
        prefix,
    }
}

const fn gauge(row: &'static str, label: &'static str, limit: bool) -> Gauge {
    Gauge { row, label, limit }
}

const QUANTUM: Spec = Spec {
    right: "q_left",
    progress: false,
    steppers: &[],
    choices: &[
        Choice {
            caption: "ui.site.console.next_task",
            row: "q_next",
            options: &[
                ("quantum_task:0", "q_ratio", "ui.site.value.q_ratio"),
                ("quantum_task:1", "q_route", "ui.site.value.q_route"),
                ("quantum_task:2", "q_schedule", "ui.site.value.q_schedule"),
                ("quantum_task:3", "q_topic", "ui.site.value.q_topic"),
            ],
        },
        Choice {
            caption: "ui.site.console.distance",
            row: "q_distance",
            options: &[
                ("quantum_distance:0", "3", "ui.site.console.d3"),
                ("quantum_distance:1", "5", "ui.site.console.d5"),
                ("quantum_distance:2", "7", "ui.site.console.d7"),
            ],
        },
    ],
    gauges: &[
        gauge("q_logical", "ui.site.console.logical", false),
        gauge("q_stage_count", "ui.site.console.stages", false),
        gauge("q_helium_count", "ui.site.console.helium", false),
        gauge("q_heat", "ui.site.console.heat", true),
    ],
};

const GRAVITY: Spec = Spec {
    right: "gravity_stage",
    progress: true,
    steppers: &[],
    choices: &[Choice {
        caption: "ui.site.console.grade",
        row: "gravity_grade",
        options: &[
            ("gravity_grade:1", "1", "ui.site.console.grade1"),
            ("gravity_grade:2", "2", "ui.site.console.grade2"),
            ("gravity_grade:3", "3", "ui.site.console.grade3"),
        ],
    }],
    gauges: &[
        gauge("gravity_strength", "ui.site.console.strength", false),
        gauge("gravity_margin", "ui.site.console.margin", false),
        gauge("gravity_ring_life", "ui.site.console.ring", false),
    ],
};

const WARP: Spec = Spec {
    right: "warp_step",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[
        gauge("warp_sectors", "ui.site.console.sectors", false),
        gauge("warp_fuel", "ui.site.console.fuel", false),
        gauge("warp_charge", "ui.site.console.charge", false),
    ],
};

const LAUNCH: Spec = Spec {
    right: "launch_clock",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[gauge("launch_filled", "ui.site.console.propellant", false)],
};

const DOCK: Spec = Spec {
    right: "dock_cranes",
    progress: false,
    choices: &[],
    steppers: &[stepper("ui.site.console.route", "dock_route", "lane:")],
    gauges: &[],
};

const RAIL: Spec = Spec {
    right: "rail_train",
    progress: false,
    choices: &[Choice {
        caption: "ui.site.console.interval",
        row: "rail_slot",
        options: &[
            ("rslot:0", "rail_when_full", "ui.site.value.rail_when_full"),
            ("rslot:30", "30", "ui.site.console.s30"),
            ("rslot:60", "60", "ui.site.console.s60"),
            ("rslot:120", "120", "ui.site.console.s120"),
            ("rslot:300", "300", "ui.site.console.s300"),
        ],
    }],
    steppers: &[stepper("ui.site.console.line", "rail_line", "rline:")],
    gauges: &[],
};

const HAUL: Spec = Spec {
    right: "haul_progress",
    progress: false,
    choices: &[Choice {
        caption: "ui.site.console.shipment",
        row: "haul_job",
        options: &[
            (
                "hjob:0",
                "haul_job_transformer",
                "ui.site.value.haul_job_transformer",
            ),
            (
                "hjob:1",
                "haul_job_section",
                "ui.site.value.haul_job_section",
            ),
        ],
    }],
    steppers: &[stepper("ui.site.console.parts", "haul_parts", "hparts:")],
    gauges: &[],
};

/// 这类页面的登记；没登记的照旧版面。
pub(in super::super) fn spec(kind: &str) -> Option<&'static Spec> {
    match kind {
        "quantum_cabinet" | "quantum_annealer" => Some(&QUANTUM),
        "gravity_press" => Some(&GRAVITY),
        "warp_gate" => Some(&WARP),
        "control_room" => Some(&control_room::SPEC),
        "launch" => Some(&LAUNCH),
        "dock" => Some(&DOCK),
        "rail" => Some(&RAIL),
        "haul" => Some(&HAUL),
        _ => None,
    }
}
