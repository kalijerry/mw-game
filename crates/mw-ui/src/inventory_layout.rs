//! 背包界面的布局：整合左侧装备侧翼（护甲+饰品+饮食切换）、收纳包与动态人物框。

use mw_items::armor::ARMOR_SLOTS;
use mw_items::expand::UPGRADE_SLOTS;
use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::player_trinkets::TRINKET_SLOTS;

mod bag;
pub(crate) use bag::Bag;

use crate::draw::Rect;
use crate::slots::{Region, Target};
use crate::theme::*;

/// 一次布局：面板框、整合装备侧翼、可选饮食平衡面板、所有格子和说明文字。
pub(crate) struct Layout {
    /// 窗口连同侧翼的外框，查询栏据此避开。
    pub rect: Rect,
    /// 主窗口。
    pub window: Rect,
    /// 整合护甲（4 槽）与饰品（6 槽）的紧凑左侧装备侧翼栏，只在随身界面有。
    pub equip_box: Option<Rect>,
    /// 护甲与饰品两列之间的发丝分隔线 X 坐标。
    pub equip_divider_x: Option<f32>,
    /// 装备侧翼顶部护甲汇总读数区。
    pub equip_summary: Option<Rect>,
    /// 生存随身背包的「饮食营养」折叠切换按钮。
    pub diet_toggle: Option<Rect>,
    /// 展开态的饮食营养平衡面板矩形。
    pub diet_box: Option<Rect>,
    /// 窄屏下饮食面板以覆层形式盖在装备侧翼之上。
    pub compact_diet: bool,
    /// 背包升级小窗，背着背包时挂在最左侧。
    pub up_box: Option<Rect>,
    /// 收纳包小窗。
    pub pack_box: Option<Rect>,
    /// 随身界面里的动态装备人物框。
    pub figure: Option<Rect>,
    pub slots: Vec<(Rect, Target)>,
    pub arrow: (f32, f32),
    pub labels: Vec<(f32, f32, &'static str)>,
}

pub(crate) const PACK_COLS: usize = 4;
/// 背包窗口里相邻格子紧贴，格距就是格宽。
const STEP: f32 = SLOT_SIZE;
/// 合成与装备区的高度：正好是四个装备格。
const TOP: f32 = 4.0 * STEP;
const HEAD: f32 = 28.0;
/// 装备侧翼内护甲汇总条高度。
const EQUIP_SUMMARY_H: f32 = 20.0;
/// 装备侧翼底部饮食标签按钮高度。
const DIET_BTN_H: f32 = 24.0;
/// 饮食营养面板宽度。
const DIET_W: f32 = 166.0;
/// 主窗口与侧翼小窗的间距。
const BOX_GAP: f32 = 6.0;

fn tight_grid(x: f32, y: f32, cols: usize, count: usize) -> impl Iterator<Item = Rect> {
    (0..count).map(move |i| {
        Rect::new(
            x + (i % cols) as f32 * STEP,
            y + (i / cols) as f32 * STEP,
            SLOT_SIZE,
            SLOT_SIZE,
        )
    })
}

fn slot(x: f32, y: f32) -> Rect {
    Rect::new(x, y, SLOT_SIZE, SLOT_SIZE)
}

/// 标准布局入口（默认收起饮食面板），供 `tallest_panel` / `widest_panel` 与工作台复用。
pub(crate) fn layout(size: (f32, f32), dim: usize, capacity: usize, pack: usize) -> Layout {
    layout_with_diet(size, dim, capacity, pack, dim == 2, false, Bag::default())
}

/// 完整布局计算，支持生存随身背包的饮食营养平衡面板展开与窄屏安全折算。
pub(crate) fn layout_with_diet(
    size: (f32, f32),
    dim: usize,
    capacity: usize,
    pack: usize,
    show_diet_tab: bool,
    diet_open: bool,
    bag: Bag,
) -> Layout {
    let main_rows = main_rows(capacity);
    let width = 9.0 * STEP + 2.0 * PAD;
    let height = HEAD + TOP + 10.0 + main_rows as f32 * STEP + 8.0 + STEP + PAD + 4.0;
    let pack_w = PACK_COLS as f32 * STEP + 2.0 * PAD;
    let pack_h = HEAD + pack.div_ceil(PACK_COLS) as f32 * STEP + PAD;
    let personal = dim == 2;
    let diet_tab = personal && show_diet_tab;
    let equip_w = 2.0 * STEP + 2.0 * PAD + 4.0;
    let equip_h = HEAD
        + EQUIP_SUMMARY_H
        + TRINKET_SLOTS as f32 * STEP
        + if diet_tab { DIET_BTN_H + 8.0 } else { 0.0 }
        + PAD;
    let equip_side = if personal { equip_w + BOX_GAP } else { 0.0 };
    let pack_side = if pack > 0 { pack_w + BOX_GAP } else { 0.0 };
    let up_side = if bag.slots > 0 {
        bag.size().0 + BOX_GAP
    } else {
        0.0
    };
    let want_diet = diet_tab && diet_open;
    let inline_diet =
        want_diet && size.0 >= width + equip_side + pack_side + up_side + DIET_W + BOX_GAP + 16.0;
    let diet_side = if inline_diet { DIET_W + BOX_GAP } else { 0.0 };
    let side = up_side + pack_side + diet_side + equip_side;
    let outer_h = height
        .max(if pack > 0 { pack_h } else { 0.0 })
        .max(if bag.slots > 0 { bag.size().1 } else { 0.0 })
        .max(if personal { equip_h } else { 0.0 });
    let rect = Rect::new(
        ((size.0 - width - side) / 2.0).floor().max(0.0),
        ((size.1 - outer_h) / 2.0).floor().max(0.0),
        width + side,
        outer_h,
    );
    let window = Rect::new(rect.x + side, rect.y, width, height);
    let up_box = (bag.slots > 0).then(|| Rect::new(rect.x, rect.y, bag.size().0, bag.size().1));
    let left = rect.x + up_side;
    let pack_box = (pack > 0).then(|| Rect::new(left, rect.y, pack_w, pack_h));
    let equip_box =
        personal.then(|| Rect::new(left + pack_side + diet_side, rect.y, equip_w, equip_h));
    let compact_diet = want_diet && !inline_diet;
    let diet_box = if inline_diet {
        Some(Rect::new(
            left + pack_side,
            rect.y,
            DIET_W,
            height.min(344.0),
        ))
    } else if compact_diet {
        let eb = equip_box.unwrap_or(window);
        let dw = DIET_W.min((size.0 - 12.0).max(120.0));
        let dx = (eb.right() - dw).max(4.0);
        let dh = (height - DIET_BTN_H - 12.0).clamp(220.0, 316.0);
        Some(Rect::new(dx, eb.y, dw, dh))
    } else {
        None
    };

    let (x, top) = (window.x + PAD, window.y + HEAD);
    let target = |region, index| Target { region, index };
    let mut slots = Vec::new();

    let main_y = top + TOP + 10.0;
    for (i, r) in tight_grid(x, main_y, 9, main_rows * 9).enumerate() {
        if HOTBAR + i < capacity {
            slots.push((r, target(Region::Player, HOTBAR + i)));
        }
    }
    let hot_y = main_y + main_rows as f32 * STEP + 8.0;
    for (i, r) in tight_grid(x, hot_y, 9, 9).enumerate() {
        slots.push((r, target(Region::Player, i)));
    }

    let (grid_x, grid_y) = if personal {
        (x + 166.0, top + 24.0)
    } else {
        (x + 66.0, top + 18.0)
    };
    for (i, r) in tight_grid(grid_x, grid_y, dim, dim * dim).enumerate() {
        slots.push((r, target(Region::Grid, (i / dim) * 3 + i % dim)));
    }
    let grid_side = dim as f32 * STEP;
    let result_x = grid_x + grid_side + if personal { 46.0 } else { 58.0 };
    let result_y = grid_y + (grid_side - SLOT_SIZE) / 2.0;
    slots.push((slot(result_x, result_y), target(Region::Result, 0)));
    let arrow = (
        (grid_x + grid_side + result_x) / 2.0,
        result_y + SLOT_SIZE / 2.0 - 9.0,
    );

    let mut labels = Vec::new();
    let figure;
    if personal {
        for i in 0..UPGRADE_SLOTS - 1 {
            slots.push((slot(x, top + i as f32 * STEP), target(Region::Upgrade, i)));
        }
        let right = x + 116.0;
        slots.push((slot(right, top), target(Region::Upgrade, UPGRADE_SLOTS - 1)));
        slots.push((slot(right, top + STEP), target(Region::Back, 0)));
        slots.push((slot(right, top + 3.0 * STEP), target(Region::Off, 0)));
        figure = Some(Rect::new(x + STEP + 2.0, top, 76.0, TOP));
        labels.push((grid_x, top + 4.0, "ui.lookup.crafting"));
    } else {
        figure = None;
    }

    let mut equip_divider_x = None;
    let mut equip_summary = None;
    let mut diet_toggle = None;
    if let Some(b) = equip_box {
        let sum_r = Rect::new(
            b.x + PAD,
            b.y + HEAD,
            b.w - 2.0 * PAD,
            EQUIP_SUMMARY_H - 2.0,
        );
        equip_summary = Some(sum_r);
        let slots_y = b.y + HEAD + EQUIP_SUMMARY_H;
        let armor_x = b.x + PAD;
        let div_x = armor_x + STEP + 2.0;
        let trinket_x = div_x + 2.0;
        equip_divider_x = Some(div_x);
        if !compact_diet {
            for (i, r) in tight_grid(armor_x, slots_y, 1, ARMOR_SLOTS).enumerate() {
                slots.push((r, target(Region::Armor, i)));
            }
            for (i, r) in tight_grid(trinket_x, slots_y, 1, TRINKET_SLOTS).enumerate() {
                slots.push((r, target(Region::Trinket, i)));
            }
        }
        if diet_tab {
            let ty = if compact_diet {
                diet_box.map_or(b.bottom() - PAD - DIET_BTN_H, |d| d.bottom() + 4.0)
            } else {
                slots_y + TRINKET_SLOTS as f32 * STEP + 6.0
            };
            let tx = if compact_diet {
                diet_box.map_or(b.x + PAD, |d| d.x + PAD)
            } else {
                b.x + PAD
            };
            let tw = if compact_diet {
                diet_box.map_or(b.w - 2.0 * PAD, |d| d.w - 2.0 * PAD)
            } else {
                b.w - 2.0 * PAD
            };
            diet_toggle = Some(Rect::new(tx, ty, tw, DIET_BTN_H));
        }
    }
    if let Some(b) = pack_box {
        if !compact_diet {
            for (i, r) in tight_grid(b.x + PAD, b.y + HEAD, PACK_COLS, pack).enumerate() {
                slots.push((r, target(Region::Pack, i)));
            }
        }
    }
    if let Some(b) = up_box.filter(|_| !compact_diet) {
        bag.place(b, &mut slots);
    }
    Layout {
        up_box,
        rect,
        window,
        equip_box,
        equip_divider_x,
        equip_summary,
        diet_toggle,
        diet_box,
        compact_diet,
        pack_box,
        figure,
        slots,
        arrow,
        labels,
    }
}

/// 背包扩到最大时，最高的那个界面（背包或机器窗口）的高度。
/// 外壳窗口比它矮时应缩小界面，免得面板超出屏幕。
pub fn tallest_panel() -> f32 {
    let inventory = layout((0.0, 0.0), 3, PLAYER_SLOTS + 3 * 9, 36)
        .rect
        .h
        .max(Bag::LARGEST.size().1);
    inventory.max(machine_height(140.0, PLAYER_SLOTS + 3 * 9))
}

/// 背包扩到最大时，最宽的那个界面的宽度。
pub fn widest_panel() -> f32 {
    let side = Bag::LARGEST.size().0 + BOX_GAP;
    let widest = layout((0.0, 0.0), 3, PLAYER_SLOTS + 3 * 9, 36)
        .rect
        .w
        .max(layout((0.0, 0.0), 2, PLAYER_SLOTS + 3 * 9, 36).rect.w);
    widest + side
}

/// 机器窗口里主背包的行数，至少三行。
pub(crate) fn main_rows(capacity: usize) -> usize {
    capacity.saturating_sub(HOTBAR).div_ceil(9).max(3)
}

/// 机器窗口的总高度：机器区加主背包加快捷栏。
pub(crate) fn machine_height(machine_area: f32, capacity: usize) -> f32 {
    let step = SLOT_SIZE + SLOT_GAP;
    28.0 + machine_area + 14.0 + main_rows(capacity) as f32 * step + 8.0 + SLOT_SIZE + PAD + 4.0
}
