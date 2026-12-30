//! 工艺卡编码终端的布局计算：保持所有矩形来源唯一，绘制、点击与无头测试共用。

use super::*;

pub(crate) const COLS: usize = 9;
pub(crate) const PICK_ROWS: usize = 4;
pub(crate) const EXTRA_IN_VIS: usize = 6;
pub(crate) const EXTRA_OUT_VIS: usize = 3;
pub(crate) const FLUID_VIS: usize = 4;
pub(crate) const CELL: f32 = SLOT_SIZE;
pub(crate) const PITCH: f32 = CELL + 2.0;
pub(crate) const PANEL_W: f32 = 438.0;
pub(crate) const PANEL_H: f32 = 470.0;

impl PatternScreen {
    pub fn mode_rect(&self) -> Rect {
        Rect::new(self.rect.x + PAD, self.rect.y + 30.0, 82.0, 22.0)
    }

    /// 顶部物品/流体选择器切换按钮。
    pub fn picker_mode_rect(&self) -> Rect {
        Rect::new(self.rect.x + PAD + 86.0, self.rect.y + 30.0, 56.0, 22.0)
    }

    pub fn search_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD + 146.0,
            self.rect.y + 30.0,
            self.rect.w - 2.0 * PAD - 146.0,
            22.0,
        )
    }

    pub fn pick_rect(&self, i: usize) -> Rect {
        let grid_w = COLS as f32 * PITCH - 2.0;
        let x0 = self.rect.x + ((self.rect.w - grid_w) / 2.0).floor();
        Rect::new(
            x0 + (i % COLS) as f32 * PITCH,
            self.rect.y + 58.0 + (i / COLS) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    pub(crate) fn area_y(&self) -> f32 {
        self.rect.y + 58.0 + PICK_ROWS as f32 * PITCH + 10.0
    }

    pub fn input_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 16.0 + (i % 3) as f32 * PITCH,
            self.area_y() + (i / 3) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    pub fn output_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 16.0 + 3.0 * PITCH + 60.0,
            self.area_y() + i as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    pub fn write_rect(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 110.0,
            self.area_y() + PITCH,
            110.0,
            26.0,
        )
    }

    pub fn clear_rect(&self) -> Rect {
        let w = self.write_rect();
        Rect::new(w.x, w.bottom() + 8.0, w.w, w.h)
    }

    pub(crate) fn extra_strip_y(&self) -> f32 {
        self.area_y() + 3.0 * PITCH + 6.0
    }

    pub(crate) fn fluid_strip_y(&self) -> f32 {
        self.extra_strip_y() + PITCH + 4.0
    }

    /// 额外物品输入格（第 10 种及之后的料；最后一个空格用于追加）。
    pub fn extra_in_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 32.0 + i as f32 * PITCH,
            self.extra_strip_y(),
            CELL,
            CELL,
        )
    }

    /// 额外物品产物格（超过 3 种的副产物/容器；最后一个空格用于追加）。
    pub fn extra_out_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 300.0 + i as f32 * PITCH,
            self.extra_strip_y(),
            CELL,
            CELL,
        )
    }

    /// 流体输入格（最后一个空格用于追加）。
    pub fn fluid_in_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 32.0 + i as f32 * PITCH,
            self.fluid_strip_y(),
            CELL,
            CELL,
        )
    }

    /// 流体产物格（最后一个空格用于追加）。
    pub fn fluid_out_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + 250.0 + i as f32 * PITCH,
            self.fluid_strip_y(),
            CELL,
            CELL,
        )
    }
}
