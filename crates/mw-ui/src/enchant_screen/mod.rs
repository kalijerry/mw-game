//! 铭刻附魔专属三页签界面（铭刻台 / 重铸融合台 / 祛魔解刻台）。
//!
//! 严守纯视图边界：全部规则演算与原子提交均留在宿主 `mw-actions` / `mw-enchant`，
//! 本模块仅渲染 [`EnchantView`] 并派发 [`EnchantCmd`]。

mod draw;
mod draw_cleanse;
mod draw_inscribe;
mod draw_offer;
mod draw_reforge;
mod draw_reforge_pool;
mod draw_reforge_pool_panel;
mod events;
pub mod pool_view;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_pool;
pub mod view;

pub use pool_view::{ReforgePoolEntryView, ReforgePoolPreviewView};
pub use view::{
    AffixView, CatalystView, CleanseEntryView, EnchantCmd, EnchantTab, EnchantView, LineageShare,
    OfferCardView, ReforgeMode, ReforgePreviewView, ResonanceView,
};

use crate::draw::Rect;
use crate::theme::{PAD, SLOT_GAP, SLOT_SIZE};
use crate::ui_audio::UiSound;

/// 铭刻附魔界面的布局几何快照（响应 `Standard`/`Wide` 与 `Compact` 视口）。
#[derive(Clone, Debug)]
pub(super) struct EnchantLayout {
    pub panel: Rect,
    pub tabs: [Rect; 3],
    pub work: Rect,
    pub inv_area: Rect,
    /// 下半区玩家主背包与快捷栏格子：`(矩形, 主背包索引)`。
    pub inv_slots: Vec<(Rect, usize)>,
    /// 紧凑视口下是否折叠主背包仅留快捷栏（防止 640×360 裁切）。
    pub compact: bool,
}

/// 铭刻附魔三页签交互界面状态。
pub struct EnchantScreen {
    /// 当前只读视图模型。
    pub view: EnchantView,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    /// 手柄/键盘当前聚焦的背包格下标（对应 `inv_slots`）。
    pub(super) focus: Option<usize>,
    pub(super) sounds: Vec<UiSound>,
}

impl EnchantScreen {
    /// 以指定逻辑尺寸和初始视图创建铭刻附魔界面。
    pub fn new(size: (f32, f32), view: EnchantView) -> Self {
        Self {
            view,
            size,
            pointer: (0.0, 0.0),
            focus: None,
            sounds: Vec::new(),
        }
    }

    /// 用宿主最新预览或提交结果刷新界面视图。
    pub fn set_view(&mut self, view: EnchantView) {
        self.view = view;
    }

    /// 读取当前界面视图。
    pub fn view(&self) -> &EnchantView {
        &self.view
    }

    /// 取出并清空界面音效队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 返回当前窗口外框（供布局避让或测试检查）。
    pub fn panel_rect(&self) -> Rect {
        self.layout().panel
    }

    /// 返回第 `i` 个顶部页签矩形（供测试与点击命中）。
    pub fn tab_rect(&self, i: usize) -> Option<Rect> {
        self.layout().tabs.get(i).copied()
    }

    /// 返回下半区玩家背包格子矩形及对应主背包下标。
    pub fn inv_slots(&self) -> Vec<(Rect, usize)> {
        self.layout().inv_slots
    }

    pub(super) fn layout(&self) -> EnchantLayout {
        let compact = self.size.0 < 660.0 || self.size.1 < 440.0;
        let w = (self.size.0 - 16.0).clamp(320.0, if compact { 624.0 } else { 720.0 });
        let max_h = (self.size.1 - 12.0).max(260.0);
        let h = if compact {
            max_h.min(352.0)
        } else {
            max_h.min(508.0)
        };
        let panel = Rect::new(
            ((self.size.0 - w) * 0.5).floor().max(4.0),
            ((self.size.1 - h) * 0.5).floor().max(4.0),
            w,
            h,
        );
        let tab_w = ((panel.w - 2.0 * PAD - 150.0) / 3.0).clamp(64.0, 126.0);
        let tabs = [0, 1, 2].map(|i| {
            Rect::new(
                panel.x + PAD + i as f32 * (tab_w + 4.0),
                panel.y + 6.0,
                tab_w,
                24.0,
            )
        });
        let step = if compact { 32.0 } else { SLOT_SIZE + SLOT_GAP };
        let cell_side = if compact { 30.0 } else { SLOT_SIZE };
        let inv_rows = if compact { 1 } else { 4 };
        let inv_h = inv_rows as f32 * step + if compact { 4.0 } else { 10.0 };
        let inv_y = (panel.bottom() - PAD - inv_h).max(panel.y + 180.0);
        let work_top = panel.y + 36.0;
        let work = Rect::new(
            panel.x + PAD,
            work_top,
            (panel.w - 2.0 * PAD).max(120.0),
            (inv_y - work_top - 6.0).max(120.0),
        );
        let inv_area = Rect::new(
            panel.x + PAD,
            inv_y,
            (panel.w - 2.0 * PAD).max(120.0),
            inv_h,
        );
        let grid_w = 9.0 * step - (step - cell_side);
        let gx = (inv_area.x + (inv_area.w - grid_w) * 0.5)
            .floor()
            .max(inv_area.x);
        let mut inv_slots = Vec::new();
        if compact {
            for col in 0..9 {
                inv_slots.push((
                    Rect::new(
                        gx + col as f32 * step,
                        inv_area.y + 2.0,
                        cell_side,
                        cell_side,
                    ),
                    col,
                ));
            }
        } else {
            for row in 0..3 {
                for col in 0..9 {
                    inv_slots.push((
                        Rect::new(
                            gx + col as f32 * step,
                            inv_area.y + row as f32 * step,
                            cell_side,
                            cell_side,
                        ),
                        9 + row * 9 + col,
                    ));
                }
            }
            let hot_y = inv_area.y + 3.0 * step + 6.0;
            for col in 0..9 {
                inv_slots.push((
                    Rect::new(gx + col as f32 * step, hot_y, cell_side, cell_side),
                    col,
                ));
            }
        }
        EnchantLayout {
            panel,
            tabs,
            work,
            inv_area,
            inv_slots,
            compact,
        }
    }
}
