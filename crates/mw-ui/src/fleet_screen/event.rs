//! 从 `fleet_screen` 拆出：`event`、`handle_click`、`draw`。

use super::*;

impl FleetScreen {
    /// 处理输入事件并返回 [`UiAction`]。
    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let panel = self.panel_rect();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                Vec::new()
            }
            UiEvent::Key(Key::Escape) => vec![UiAction::Closed],
            UiEvent::Key(Key::Tab) => {
                let next = if self.tab == FleetTab::Blueprints {
                    FleetTab::Fleet
                } else {
                    FleetTab::Blueprints
                };
                self.set_tab(next);
                self.sounds.push(UiSound::Tab);
                Vec::new()
            }
            UiEvent::Key(Key::Left)
                if self.tab == FleetTab::Blueprints && !self.blueprints.is_empty() =>
            {
                self.selected = self.selected.saturating_sub(1);
                self.sounds.push(UiSound::Click);
                Vec::new()
            }
            UiEvent::Key(Key::Right)
                if self.tab == FleetTab::Blueprints && !self.blueprints.is_empty() =>
            {
                self.selected = (self.selected + 1).min(self.blueprints.len() - 1);
                self.sounds.push(UiSound::Click);
                Vec::new()
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.handle_click(panel),
            _ => Vec::new(),
        }
    }

    pub(super) fn handle_click(&mut self, panel: Rect) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if self.close_rect(panel).contains(x, y) {
            return vec![UiAction::Closed];
        }
        let tab_r = self.tab_rect(panel);
        if tab_r.contains(x, y) {
            let next = if x < tab_r.x + tab_r.w * 0.5 {
                FleetTab::Blueprints
            } else {
                FleetTab::Fleet
            };
            if next != self.tab {
                self.set_tab(next);
                self.sounds.push(UiSound::Tab);
            }
            return Vec::new();
        }
        match self.tab {
            FleetTab::Blueprints => {
                for i in 0..self.blueprints.len().min(6) {
                    if self.card_rect(panel, i).contains(x, y) {
                        self.selected = i;
                        self.sounds.push(UiSound::Click);
                        return Vec::new();
                    }
                }
                if self.action_rect(panel).contains(x, y) {
                    if let Some(bp) = self.blueprints.get(self.selected) {
                        let cmd = if self.creative {
                            FleetCmd::Deploy(bp.id.clone())
                        } else {
                            FleetCmd::CheckMaterials(bp.id.clone())
                        };
                        self.sounds.push(UiSound::Click);
                        return vec![UiAction::Fleet(cmd)];
                    }
                }
            }
            FleetTab::Fleet => {
                for (i, dock) in self.docks.iter().take(4).enumerate() {
                    if self.dock_btn_rect(panel, i).contains(x, y) {
                        if self.creative || dock.powered {
                            self.sounds.push(UiSound::Click);
                            return vec![UiAction::Fleet(FleetCmd::VisitDock(dock.number))];
                        }
                        self.sounds.push(UiSound::Denied);
                        return Vec::new();
                    }
                }
            }
        }
        Vec::new()
    }

    /// 渲染蓝图工坊与车队管理面板。
    pub fn draw(&self, out: &mut DrawList) {
        draw::draw_fleet_screen(self, out);
    }
}
