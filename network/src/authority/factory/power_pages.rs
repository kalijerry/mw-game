//! 发电设备的页面：部件右键看自己的状态，控制台和信息屏看总览。

use super::FactoryHost;
use mw_coord::Coord;
use mw_world::BlockPos;

impl FactoryHost {
    pub(super) fn power_page(
        &self,
        at: BlockPos,
        allowed: impl Fn([Coord; 3]) -> bool,
    ) -> Option<Vec<u8>> {
        if let Some(view) = self.state.part_view(&self.mirror, at) {
            return Some(mw_packs::part_page(&view).encode());
        }
        let view = self.state.station_view(&self.mirror, at, &allowed)?;
        let mut page = mw_packs::station_page(&view);
        // 控制台还列加工机器；信息屏只看它那一台发电设备。
        if let Some(machines) = self.state.machine_overview(&self.mirror, at, allowed) {
            mw_packs::add_machine_rows(&mut page, &machines);
        }
        Some(page.encode())
    }
}
