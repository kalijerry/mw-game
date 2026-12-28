//! 小型站点页的版面登记：发生器、缝纫台、富集台、染色缸、苗床、灶台。

use super::{Choice, Spec, Stored};

pub(super) const GENERATOR: Spec = Spec {
    state: true,
    stored: &[Stored::Pair("input_item", "input_count")],
    right: "gen_output",
    progress: false,
    steppers: &[],
    choices: &[],
    gauges: &[],
};

pub(super) const SEWING: Spec = Spec {
    state: false,
    stored: &[
        Stored::Row("cloth", "cloth"),
        Stored::Row("bronze", "plate_bronze"),
        Stored::Row("steel", "plate_steel"),
    ],
    right: "",
    progress: false,
    steppers: &[],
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

pub(super) const ENRICH: Spec = Spec {
    state: false,
    stored: &[Stored::Pair("ore", "ore_count")],
    right: "rigid",
    progress: false,
    steppers: &[],
    choices: &[],
    gauges: &[],
};

pub(super) const DYE: Spec = Spec {
    state: false,
    stored: &[
        Stored::Pair("dye", "pile_count"),
        Stored::Pair("carpet", "pile_count"),
    ],
    right: "water",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};

pub(super) const GARDEN: Spec = Spec {
    state: false,
    stored: &[],
    right: "",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};

pub(super) const KITCHEN: Spec = Spec {
    state: true,
    stored: &[Stored::Prefix("pantry:")],
    right: "kitchen_page",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};
