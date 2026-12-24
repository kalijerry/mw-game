//! 停稳的载具和站台、载具和载具之间的对接口：每帧看哪些对上了。货交给底座按搬运周期送，充电口把
//! 两边的电网接通，流体对接口按拍送液。电动机的用电也在这里交给工厂。
//!
//! 哪两个对得上由 `mw-fleet` 定，送多少由 `mw_mod_containers::dock` 定，用电由 `mw_factory_host::Current`
//! 定，与服务端相同。
use mw_factory_host::{charge_port, fluid_port};
use mw_fleet::{Mouth, Trade};
use mw_mod_containers::dock::dock;
use mw_world::{BlockId, BlockRegistry};

/// 这种方块是不是对接口。
pub(super) fn mouth(registry: &dyn BlockRegistry, block: BlockId) -> Option<Mouth> {
    let name = &registry.def(block)?.name;
    if let Some(toward) = charge_port(name) {
        let trade = Trade::Power;
        return Some(Mouth { toward, trade });
    }
    if let Some(port) = fluid_port(name) {
        let trade = if port.sends {
            Trade::Pours
        } else {
            Trade::Drinks
        };
        let toward = port.toward;
        return Some(Mouth { toward, trade });
    }
    let d = dock(name)?;
    let trade = if d.sends { Trade::Sends } else { Trade::Takes };
    let toward = d.toward;
    Some(Mouth { toward, trade })
}
