//! 机器窗口里机器区和背包各放哪：默认上下排，屏幕放不下就左右排。

use mw_items::player::HOTBAR;

use crate::draw::Rect;
use crate::inventory_layout::{machine_height, main_rows};
use crate::theme::*;
use crate::widgets::grid_width;

/// 左右排时机器区和背包之间的空隙。
const COLUMN_GAP: f32 = 14.0;

pub(super) struct Placement {
    pub rect: Rect,
    /// 机器区左上角。
    pub origin: (f32, f32),
    /// 背包第一行左上角。
    pub bag: (f32, f32),
}

/// `top` 是状态条占的高，`area` 是其下机器区的高。
pub(super) fn place(screen: (f32, f32), top: f32, area: f32, capacity: usize) -> Placement {
    let step = SLOT_SIZE + SLOT_GAP;
    let column = grid_width(9);
    let mut w = column + 2.0 * PAD;
    let mut h = machine_height(top + area, capacity);
    let wide = 2.0 * column + COLUMN_GAP + 2.0 * PAD;
    let beside = h > screen.1 && wide <= screen.0;
    if beside {
        let rows = main_rows(capacity) + usize::from(capacity >= HOTBAR);
        let bag_height = rows as f32 * step + 8.0;
        w = wide;
        h = 28.0 + top + area.max(bag_height) + PAD + 4.0;
    }
    let rect = Rect::new(
        ((screen.0 - w) / 2.0).floor(),
        ((screen.1 - h) / 2.0).floor(),
        w,
        h,
    );
    let origin = (rect.x + PAD, rect.y + 28.0 + top);
    let bag = if beside {
        (origin.0 + column + COLUMN_GAP, origin.1)
    } else {
        (origin.0, origin.1 + area + 14.0)
    };
    Placement { rect, origin, bag }
}
