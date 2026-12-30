//! 配方窗口各部分的位置。绘制和点击用同一份，不会错位。

use super::{Card, Cell, Page};
use crate::draw::Rect;

pub(crate) const SLOT: f32 = 30.0;
const WIDTH: f32 = 272.0;
pub(super) const TAB: f32 = 30.0;
/// 页签行、标题行、页码行加内边距。
const HEAD: f32 = 58.0;
const CARD: f32 = 110.0;
const GAP: f32 = 6.0;
const HEIGHT: f32 = HEAD + 2.0 * CARD + 2.0 * GAP + 4.0;

pub(crate) struct CardPlace {
    pub rect: Rect,
    pub cells: Vec<(Rect, Cell)>,
    pub arrow: Rect,
    /// “连锁合成”按钮位置，紧贴加号左侧。
    pub chain: Rect,
    /// “摆进合成格”的位置，在卡片右下角。
    pub plus: Rect,
}

pub(crate) struct Layout {
    pub body: Rect,
    /// 页签序号与位置；放不下时只排当前页签所在的那一组，其余用标题箭头翻到。
    pub tabs: Vec<(usize, Rect)>,
    /// 返回上一步与前进一步按钮。
    pub back: Rect,
    pub forward: Rect,
    pub close: Rect,
    /// 标题行和页码行的左右箭头。
    pub title: (Rect, Rect),
    /// 可点击的工位标题区（点击查看该工位全部配方）。
    pub title_strip: Rect,
    pub pager: (Rect, Rect),
    pub cards: Vec<CardPlace>,
    /// 打开生产流程图的按钮，挂在窗口下沿；查全部流体时没有。
    pub flow: Rect,
    pub recovery: Rect,
}

impl Layout {
    /// 窗口连同页签与底部流程图按钮占的范围。
    pub(crate) fn bounds(&self) -> Rect {
        let b = self.body;
        let bottom = self.flow.bottom().max(b.bottom());
        Rect::new(b.x, b.y - TAB, b.w, bottom - (b.y - TAB))
    }
}

/// 返回配方窗口在 `area` 内的完整外框，供三栏布局零重叠测试校验。
pub fn bounds_in(area: Rect, page: &Page) -> Rect {
    layout(area, page).bounds()
}

/// `area` 是三栏中间空当，窗口水平居中并严格夹紧在 `area` 内，避免覆盖左收藏栏与右查询栏。
pub(crate) fn layout(area: Rect, page: &Page) -> Layout {
    let w = WIDTH.min(area.w.max(0.0));
    let x = (area.x + (area.w - w) / 2.0)
        .floor()
        .clamp(area.x, (area.right() - w).max(area.x));
    let total_h = HEIGHT + TAB + 24.0;
    let top = (area.y + ((area.h - total_h) / 2.0).max(0.0)).floor();
    let y = top + TAB;
    let body = Rect::new(x, y, w, HEIGHT);
    let tab_w = TAB - 2.0;
    let ctrl_w = 22.0;
    let ctrl_gap = 2.0;
    let ctrl_total = 3.0 * ctrl_w + 2.0 * ctrl_gap + 6.0;
    let fit = (((w - 8.0 - ctrl_total) / tab_w) as usize).max(1);
    let first = page.category / fit * fit;
    let tabs = (first..page.categories.len().min(first + fit))
        .map(|i| {
            let left = x + 4.0 + (i - first) as f32 * tab_w;
            (i, Rect::new(left, y - TAB + 2.0, tab_w - 2.0, TAB))
        })
        .collect();
    let small = |x: f32, y: f32| Rect::new(x, y, 20.0, 18.0);
    let row = |y: f32| (small(x + 8.0, y), small(x + w - 28.0, y));
    let title = row(y + 8.0);
    let title_strip = Rect::new(
        title.0.right() + 4.0,
        title.0.y,
        (title.1.x - title.0.right() - 8.0).max(0.0),
        title.0.h,
    );
    let cards = page
        .cards
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let top = y + HEAD + i as f32 * (CARD + GAP);
            place_card(Rect::new(x + 10.0, top, w - 20.0, CARD), c)
        })
        .collect();
    let close_x = x + w - ctrl_w - 2.0;
    let forward_x = close_x - ctrl_w - ctrl_gap;
    let back_x = forward_x - ctrl_w - ctrl_gap;
    let btn_y = y - TAB + 6.0;
    let footer = |center: f32, width: f32| {
        Rect::new(
            (center - width / 2.0).floor(),
            body.bottom() + 2.0,
            width,
            22.0,
        )
    };
    let center = x + w / 2.0;
    let split = page.recovery.is_some_and(|route| !route.active) && !page.categories.is_empty();
    let width = if split {
        130.0_f32.min((w - 12.0).max(0.0) / 2.0)
    } else {
        130.0_f32.min((w - 8.0).max(0.0))
    };
    let offset = if split { (width + 4.0) / 2.0 } else { 0.0 };
    let recovery_width = if page.recovery.is_some_and(|route| route.active) {
        224.0_f32.min((w - 8.0).max(0.0))
    } else {
        width
    };
    Layout {
        body,
        tabs,
        back: Rect::new(back_x, btn_y, ctrl_w, 22.0),
        forward: Rect::new(forward_x, btn_y, ctrl_w, 22.0),
        close: Rect::new(close_x, btn_y, ctrl_w, 22.0),
        title,
        title_strip,
        pager: row(y + 30.0),
        cards,
        flow: footer(center - offset, width),
        recovery: footer(center + offset, recovery_width),
    }
}

fn place_card(rect: Rect, c: &Card) -> CardPlace {
    let (x, y) = (rect.x + 8.0, rect.y + 7.0);
    let grid = c.process.is_none() && c.note.is_none();
    let at = |col: usize, row: usize, x: f32, y: f32| {
        Rect::new(x + col as f32 * SLOT, y + row as f32 * SLOT, SLOT, SLOT)
    };
    let mut cells = Vec::new();
    // 投入：合成固定 3×3；加工最多三列，居中偏上。
    // 灶台菜的食材加炊具能到八九样，这种来历卡排五列。
    let wide = c.note.is_some() && c.inputs.len() > 6;
    let cols = if wide { 5 } else { 3 };
    let rows = if grid {
        3
    } else {
        c.inputs.len().div_ceil(cols).clamp(1, 2)
    };
    let top = if grid { y } else { y + 4.0 };
    for (i, cell) in c.inputs.iter().enumerate().take(cols * rows) {
        cells.push((at(i % cols, i / cols, x, top), cell.clone()));
    }
    let mid = if grid {
        y + SLOT
    } else {
        top + (rows - 1) as f32 * SLOT / 2.0
    };
    let (gap, len) = if wide { (6.0, 24.0) } else { (8.0, 34.0) };
    let arrow = Rect::new(x + cols as f32 * SLOT + gap, mid + 4.0, len, SLOT - 8.0);
    let out_x = arrow.right() + if wide { 6.0 } else { 10.0 };
    for (i, cell) in c.outputs.iter().enumerate().take(4) {
        let slot = if c.outputs.len() == 1 {
            Rect::new(out_x, mid - 4.0, SLOT + 8.0, SLOT + 8.0)
        } else {
            at(i % 2, i / 2, out_x, mid)
        };
        cells.push((slot, cell.clone()));
    }
    let plus = Rect::new(rect.right() - 24.0, rect.bottom() - 24.0, 18.0, 18.0);
    CardPlace {
        rect,
        cells,
        arrow,
        chain: Rect::new(plus.x - 21.0, plus.y, 18.0, 18.0),
        plus,
    }
}
