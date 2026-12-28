//! 电气时代的养种与充谐页面登记：充谐台、两档温室、工业蜂场。

use super::{gauge, Choice, Gauge, Spec, Stored};

/// 不认“当前项”的一排按钮。
const fn buttons(
    caption: &'static str,
    options: &'static [(&'static str, &'static str, &'static str)],
) -> Choice {
    Choice {
        caption,
        row: "",
        options,
    }
}

pub(super) const CHARGER: Spec = Spec {
    state: false,
    stored: &[],
    right: "",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[
        gauge("charge_rigid", "ui.site.console.charge_rigid", true),
        gauge("charge_flow", "ui.site.console.charge_flow", true),
        gauge("charge_heat", "ui.site.console.charge_heat", true),
        gauge("charge_decay", "ui.site.console.charge_decay", true),
    ],
};

const CROP: Choice = buttons(
    "ui.site.console.crop",
    &[
        ("prev_crop", "", "ui.site.console.prev"),
        ("next_crop", "", "ui.site.console.next"),
    ],
);
const SOW: Choice = buttons(
    "ui.site.console.field",
    &[
        ("plant", "", "ui.site.console.plant"),
        ("fertilize", "", "ui.site.act.fertilize"),
        ("irrigate", "", "ui.site.act.irrigate"),
    ],
);
const SEEDS: Choice = buttons(
    "ui.site.console.seeds",
    &[
        ("extract", "", "ui.site.console.extract"),
        ("breed", "", "ui.site.console.breed"),
        ("synth", "", "ui.site.console.synth"),
    ],
);
const CLIMATE: Choice = buttons(
    "ui.site.console.climate",
    &[
        ("cooler", "", "ui.site.console.cooler"),
        ("warmer", "", "ui.site.console.warmer"),
        ("drier", "", "ui.site.console.drier"),
        ("wetter", "", "ui.site.console.wetter"),
    ],
);

const SLOTS: &[Gauge] = &[gauge("farm_slots", "ui.site.console.slots", true)];

const fn greenhouse(choices: &'static [Choice]) -> Spec {
    Spec {
        state: false,
        stored: &[Stored::Row(
            "farm_growth_modules",
            "greenhouse_module_growth_t3",
        )],
        right: "farm_choice",
        progress: false,
        choices,
        steppers: &[],
        gauges: SLOTS,
    }
}

pub(super) const GREENHOUSE_T3: Spec = greenhouse(&[
    CROP,
    SOW,
    SEEDS,
    CLIMATE,
    buttons(
        "ui.site.console.modules",
        &[("remove_growth", "", "ui.site.act.remove_growth")],
    ),
]);

pub(super) const GREENHOUSE_T4: Spec = greenhouse(&[
    CROP,
    SOW,
    SEEDS,
    CLIMATE,
    buttons(
        "ui.site.console.modules",
        &[
            ("remove_growth", "", "ui.site.act.remove_growth"),
            ("remove_harvest", "", "ui.site.act.remove_harvest"),
        ],
    ),
]);

pub(super) const APIARY_INDUSTRIAL: Spec = Spec {
    state: false,
    stored: &[],
    right: "hive_life",
    progress: false,
    choices: &[
        buttons(
            "ui.site.console.queen",
            &[
                ("specimen_queen", "", "ui.site.act.specimen_queen"),
                ("specimen_drone", "", "ui.site.act.specimen_drone"),
                ("hive_breed", "", "ui.site.act.hive_breed"),
            ],
        ),
        buttons(
            "ui.site.console.offspring",
            &[
                ("specimen_take_queen", "", "ui.site.console.take_queen"),
                ("specimen_take_drone", "", "ui.site.console.take_drone"),
            ],
        ),
    ],
    steppers: &[],
    gauges: &[gauge("hive_power", "ui.site.console.power", false)],
};
