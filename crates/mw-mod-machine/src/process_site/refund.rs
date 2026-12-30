//! 拆除控制器时的耗材退还。

use super::Unit;
use mw_machine::Dropped;
use mw_structure::PortKind;
use mw_world::BlockPos;
use std::sync::Weak;

/// 拆除控制器时把缓存耗材退回存活的耗材口，放不下的部分转为掉落物。
pub(super) fn refund_supply(pos: BlockPos, unit: Unit, dropped: &mut Vec<Dropped>) {
    let Some(item) = unit.supply_item else {
        return;
    };
    let mut rem = unit.supply_buf;
    if rem == 0 {
        return;
    }
    for port in unit.ports.iter().filter(|p| p.kind == PortKind::Supply) {
        if rem == 0 {
            break;
        }
        if let Some(m) = port.machine.as_ref().and_then(Weak::upgrade) {
            let mut m = m.write().unwrap_or_else(|e| e.into_inner());
            let put = m.input.insert(item, rem);
            rem -= put;
        }
    }
    if rem > 0 {
        dropped.push(Dropped {
            pos,
            items: vec![(item, rem)],
            fluids: Vec::new(),
        });
    }
}
