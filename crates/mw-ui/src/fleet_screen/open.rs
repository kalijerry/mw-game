//! `Ui::open_fleet` 入口（自 `ui_open.rs` 拆出以保持合并后行数 ≤ 300）。
use super::{BlueprintCard, DockRow, FleetRow, FleetScreen};
use crate::ui::{Screen, Ui};

impl Ui {
    /// 打开载具蓝图工坊与车队/停靠管理面板。
    pub fn open_fleet(
        &mut self,
        blueprints: Vec<BlueprintCard>,
        docks: Vec<DockRow>,
        fleet: Vec<FleetRow>,
        creative: bool,
    ) {
        self.dock.window.close();
        self.screen = Screen::Fleet(Box::new(FleetScreen::new(
            self.size, blueprints, docks, fleet, creative,
        )));
    }
}
