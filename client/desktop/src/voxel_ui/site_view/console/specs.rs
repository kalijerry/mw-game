//! 哪些页面换成控制台版面，以及各自的状态行、多选一、量条和格子件数从哪读。

use super::control_room;

/// 一组多选一：标题键、当前值在哪一行、各项的（按钮键、行值、文字键）。
pub(in super::super) struct Choice {
    pub(super) caption: &'static str,
    pub(super) row: &'static str,
    pub(super) options: &'static [(&'static str, &'static str, &'static str)],
}

/// “现有 / 需要”形式的行画成量条；`limit` 为真时第二个数是上限。
pub(in super::super) struct Gauge {
    pub(super) row: &'static str,
    pub(super) label: &'static str,
    pub(super) limit: bool,
}

/// 格子上的现有件数写在页面行里时，从哪读。
pub(in super::super) enum Stored {
    /// 这一行就是某样东西的件数。
    Row(&'static str, &'static str),
    /// 一行写是什么，另一行写几件。
    Pair(&'static str, &'static str),
}

/// 一类页面的版面登记。
pub(in super::super) struct Spec {
    /// 第一行是不是整页状态；不是就不画状态行。
    pub(super) state: bool,
    pub(super) stored: &'static [Stored],
    /// 状态行右侧写哪一行；`progress` 为真时它是“第几 / 共几”，同时画进度条。
    pub(super) right: &'static str,
    pub(super) progress: bool,
    pub(super) choices: &'static [Choice],
    pub(super) gauges: &'static [Gauge],
}

const fn gauge(row: &'static str, label: &'static str, limit: bool) -> Gauge {
    Gauge { row, label, limit }
}

const QUANTUM: Spec = Spec {
    state: true,
    stored: &[],
    right: "q_left",
    progress: false,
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
    state: true,
    stored: &[],
    right: "gravity_stage",
    progress: true,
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

const GENERATOR: Spec = Spec {
    state: true,
    stored: &[Stored::Pair("input_item", "input_count")],
    right: "gen_output",
    progress: false,
    choices: &[],
    gauges: &[],
};

const SEWING: Spec = Spec {
    state: false,
    stored: &[
        Stored::Row("cloth", "cloth"),
        Stored::Row("bronze", "plate_bronze"),
        Stored::Row("steel", "plate_steel"),
    ],
    right: "",
    progress: false,
    // 每样衣物一行三档，按钮上只写用料。
    choices: &[
        Choice {
            caption: "ui.site.console.sew_jacket",
            row: "",
            options: &[
                ("sew_jacket", "", "ui.site.console.sew_jacket_t1"),
                ("sew_jacket_t2", "", "ui.site.console.sew_jacket_t2"),
                ("sew_jacket_t3", "", "ui.site.console.sew_jacket_t3"),
            ],
        },
        Choice {
            caption: "ui.site.console.sew_hood",
            row: "",
            options: &[
                ("sew_hood", "", "ui.site.console.sew_small_t1"),
                ("sew_hood_t2", "", "ui.site.console.sew_small_t2"),
                ("sew_hood_t3", "", "ui.site.console.sew_small_t3"),
            ],
        },
        Choice {
            caption: "ui.site.console.sew_gloves",
            row: "",
            options: &[
                ("sew_gloves", "", "ui.site.console.sew_small_t1"),
                ("sew_gloves_t2", "", "ui.site.console.sew_small_t2"),
                ("sew_gloves_t3", "", "ui.site.console.sew_small_t3"),
            ],
        },
    ],
    gauges: &[],
};

const ENRICH: Spec = Spec {
    state: false,
    stored: &[Stored::Pair("ore", "ore_count")],
    right: "rigid",
    progress: false,
    choices: &[],
    gauges: &[],
};

/// 这类页面的登记；没登记的照旧版面。
pub(in super::super) fn spec(kind: &str) -> Option<&'static Spec> {
    match kind {
        "quantum_cabinet" | "quantum_annealer" => Some(&QUANTUM),
        "gravity_press" => Some(&GRAVITY),
        "control_room" => Some(&control_room::SPEC),
        "generator" => Some(&GENERATOR),
        "sewing" => Some(&SEWING),
        "enrich" => Some(&ENRICH),
        _ => None,
    }
}
