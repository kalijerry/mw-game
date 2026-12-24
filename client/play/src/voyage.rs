//! 远行在单机宿主里的接线。规则在 `mw-voyage`。

mod port;
pub(crate) mod travel;

use mw_runtime::StateStore;
use mw_voyage::station::{Station, DOMAIN};

/// 写本维度的站点记录，什么都没有就删掉这个域。
pub(crate) fn save(station: &Station, store: &mut dyn StateStore) -> Result<(), String> {
    if station.is_empty() {
        store.remove_state(DOMAIN)
    } else {
        store.write_state(DOMAIN, &station.encode())
    }
    .map_err(|e| e.to_string())
}
