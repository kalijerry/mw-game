//! 厂房终端、厂内设备和港口调度台的页面，服务端与单机用同一份描述。

use super::FactoryHost;
use mw_packs::SitePage;
use mw_world::BlockPos;

impl FactoryHost {
    /// `at` 处厂房终端、厂内设备或港口调度台的页面；都不是为 `None`。
    pub(super) fn plant_page(&self, at: BlockPos) -> Option<SitePage> {
        let state = &self.state;
        if let Some(view) = state.plant_view(at) {
            let short = state.plant_short(&view);
            return Some(mw_packs::plant_page(&view, short, &state.plant_prints(at)));
        }
        if let Some(view) = state.dock_view(at) {
            return Some(mw_packs::dock_page(at, &view, |id| state.item_key(id)));
        }
        let view = state.plant_piece(at)?;
        Some(mw_packs::piece_page(&view, |res| state.res_key(res)))
    }
}
