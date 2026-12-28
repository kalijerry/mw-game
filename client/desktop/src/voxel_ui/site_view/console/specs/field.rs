//! 立体仓库、解析堆和废城工程点的版面登记。

use super::{gauge, Spec};

pub(super) const BAY: Spec = Spec {
    state: true,
    stored: &[],
    right: "bay_order",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[gauge("bay_cells", "ui.site.console.bay_cells", true)],
};

pub(super) const RESOLVER: Spec = Spec {
    state: true,
    stored: &[],
    right: "endgame_short",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};

pub(super) const EXP_DEPOT: Spec = Spec {
    state: false,
    stored: &[],
    right: "exp_lamps",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};

pub(super) const EXP_PUMP: Spec = Spec {
    state: false,
    stored: &[],
    right: "exp_pump",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};

pub(super) const EXP_LOCKER: Spec = Spec {
    state: true,
    stored: &[],
    right: "",
    progress: false,
    choices: &[],
    steppers: &[],
    gauges: &[],
};
