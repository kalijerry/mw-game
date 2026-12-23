//! 载具蓝图工坊与车队/停靠管理面板（纯数据视图模型与交互状态）。
//!
//! 双页签结构：
//! - 页签一：载具蓝图与装配工坊（6 类官方预设蓝图、尺寸摘要、部件备料对照、部署/核对）；
//! - 页签二：停靠点与车队总览（巨构停靠点供电与跳转权限、已登记载具状态）。

mod draw;
mod draw_fleet;
mod open;
#[cfg(test)]
mod tests;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;
use crate::widgets::SegmentedState;

/// 双页签标识。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FleetTab {
    #[default]
    Blueprints,
    Fleet,
}

/// 蓝图与载具介质分类（陆/水/空）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlueprintCategory {
    Land,
    Water,
    Air,
}

/// 蓝图单个部件与背包备料对照条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintPartItem {
    pub key: String,
    pub label: String,
    pub need: u32,
    pub have: u32,
}

/// 单张载具蓝图卡片数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintCard {
    pub id: String,
    pub name: String,
    pub category: BlueprintCategory,
    pub size: [i32; 3],
    pub total_blocks: u32,
    pub parts: Vec<BlueprintPartItem>,
}

impl BlueprintCard {
    /// 背包备料是否足以拼装全部部件。
    pub fn ready(&self) -> bool {
        self.parts.iter().all(|p| p.have >= p.need)
    }

    /// 缺少部件种类数。
    pub fn missing_kinds(&self) -> usize {
        self.parts.iter().filter(|p| p.have < p.need).count()
    }
}

/// 停靠点行数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockRow {
    pub number: u32,
    pub name: String,
    pub pos: [i32; 3],
    pub powered: bool,
}

/// 已登记载具行数据。
#[derive(Clone, Debug, PartialEq)]
pub struct FleetRow {
    pub id: u32,
    pub label: String,
    pub category: BlueprintCategory,
    pub pos: [i32; 3],
    pub asleep: bool,
    pub driving: bool,
    pub docked: bool,
    pub low_power: bool,
    pub flood_pct: f32,
}

/// 面板向宿主提交的指令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FleetCmd {
    /// 部署指定编号蓝图（创造模式直接搭起，生存模式由宿主核对权限）。
    Deploy(String),
    /// 生存模式核对并提示缺料清单。
    CheckMaterials(String),
    /// 跳转到指定编号的巨构停靠点（规则与大地图一致：`creative || powered`）。
    VisitDock(u32),
}

/// 蓝图工坊与车队管理界面状态。
#[derive(Debug)]
pub struct FleetScreen {
    size: (f32, f32),
    pub tab: FleetTab,
    pub(super) tabs: SegmentedState,
    pub blueprints: Vec<BlueprintCard>,
    pub selected: usize,
    pub docks: Vec<DockRow>,
    pub fleet: Vec<FleetRow>,
    pub creative: bool,
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl FleetScreen {
    /// 构造蓝图工坊与车队/停靠面板。
    pub fn new(
        size: (f32, f32),
        blueprints: Vec<BlueprintCard>,
        docks: Vec<DockRow>,
        fleet: Vec<FleetRow>,
        creative: bool,
    ) -> Self {
        Self {
            size,
            tab: FleetTab::Blueprints,
            tabs: SegmentedState::new(0),
            blueprints,
            selected: 0,
            docks,
            fleet,
            creative,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 切换页签。
    pub fn set_tab(&mut self, tab: FleetTab) {
        self.tab = tab;
        let idx = usize::from(tab == FleetTab::Fleet);
        let _ = self.tabs.select(idx, 2, true);
    }

    /// 取出待播放音效队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 面板外框矩形。
    pub(super) fn panel_rect(&self) -> Rect {
        let w = 660.0_f32.min((self.size.0 - 32.0).max(320.0));
        let h = 420.0_f32.min((self.size.1 - 32.0).max(260.0));
        Rect::new((self.size.0 - w) * 0.5, (self.size.1 - h) * 0.5, w, h)
    }

    pub(super) fn close_rect(&self, panel: Rect) -> Rect {
        Rect::new(panel.right() - 34.0, panel.y + 10.0, 24.0, 24.0)
    }

    pub(super) fn tab_rect(&self, panel: Rect) -> Rect {
        Rect::new(panel.x + 16.0, panel.y + 44.0, 240.0, 28.0)
    }

    pub(super) fn card_rect(&self, panel: Rect, idx: usize) -> Rect {
        let col = idx % 2;
        let row = idx / 2;
        let area_w = (panel.w * 0.52).max(170.0);
        let gap = 8.0;
        let cw = (area_w - gap) * 0.5;
        let ch = 82.0;
        Rect::new(
            panel.x + 16.0 + col as f32 * (cw + gap),
            panel.y + 84.0 + row as f32 * (ch + gap),
            cw,
            ch,
        )
    }

    pub(super) fn action_rect(&self, panel: Rect) -> Rect {
        let right_x = panel.x + 16.0 + (panel.w * 0.52).max(170.0) + 14.0;
        let right_w = (panel.right() - 16.0 - right_x).max(120.0);
        Rect::new(right_x, panel.bottom() - 46.0, right_w, 30.0)
    }

    pub(super) fn dock_btn_rect(&self, panel: Rect, row: usize) -> Rect {
        Rect::new(
            panel.right() - 96.0,
            panel.y + 108.0 + row as f32 * 34.0,
            76.0,
            24.0,
        )
    }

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

    fn handle_click(&mut self, panel: Rect) -> Vec<UiAction> {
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
