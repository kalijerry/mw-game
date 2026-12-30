//! 分格罐在现有机器窗口中的状态和拒收提示。

use mw_factory_host::{
    MachineWindow, COMPARTMENT_AUTO_FULL, COMPARTMENT_CELL_FULL, COMPARTMENT_CELL_MIXED,
    COMPARTMENT_TANK_BROKEN, COMPARTMENT_TANK_READY,
};

pub(super) fn text(window: &MachineWindow) -> Option<String> {
    let key = match window.reason {
        COMPARTMENT_TANK_READY => "play.compartment_tank.ready",
        COMPARTMENT_TANK_BROKEN => "play.compartment_tank.broken",
        COMPARTMENT_AUTO_FULL => "play.compartment_tank.auto_full",
        COMPARTMENT_CELL_FULL => "play.compartment_tank.cell_full",
        COMPARTMENT_CELL_MIXED => "play.compartment_tank.cell_mixed",
        _ => return None,
    };
    Some(match window.reason {
        COMPARTMENT_CELL_FULL | COMPARTMENT_CELL_MIXED => {
            crate::i18n::tr_args(key, &[("cell", &window.reason_item)])
        }
        _ => crate::i18n::tr(key),
    })
}
