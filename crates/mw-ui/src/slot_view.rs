//! 格子面板的绘制：格子、拖动高亮、指针上的物品与富文本分层悬停提示卡。

use mw_items::armor::ARMOR_SLOTS;
use mw_items::expand::STRAP_SLOTS;
use mw_items::{Cursor, ItemRegistry, ItemStack};

use crate::draw::{Color, DrawList, Rect, UiRole};
use crate::slots::{Region, SlotPanel, Target};
use crate::widgets;

const ARMOR_KEYS: [&str; ARMOR_SLOTS] = [
    "ui.inv.armor.head",
    "ui.inv.armor.chest",
    "ui.inv.armor.legs",
    "ui.inv.armor.boots",
];

const TRINKET_KEYS: [&str; 6] = [
    "ui.inv.trinket.head",
    "ui.inv.trinket.necklace",
    "ui.inv.trinket.ring",
    "ui.inv.trinket.ring",
    "ui.inv.trinket.belt",
    "ui.inv.trinket.charm",
];

fn slot_region_name(t: Target) -> String {
    match t.region {
        Region::Armor => ARMOR_KEYS
            .get(t.index)
            .map(|k| crate::i18n::tr(k))
            .unwrap_or_else(|| crate::i18n::tr("ui.inv.armor")),
        Region::Trinket => TRINKET_KEYS
            .get(t.index)
            .map(|k| crate::i18n::tr(k))
            .unwrap_or_else(|| crate::i18n::tr("ui.inv.trinkets")),
        Region::Back => crate::i18n::tr("ui.inv.back"),
        Region::Off => crate::i18n::tr("ui.inv.offhand"),
        Region::Upgrade if t.index < STRAP_SLOTS => crate::i18n::tr("ui.inv.strap_slot"),
        Region::Upgrade => crate::i18n::tr("ui.inv.core_slot"),
        Region::Result => crate::i18n::tr("ui.inv.slot.result"),
        Region::Grid => {
            crate::i18n::tr_args("ui.inv.slot.grid", &[("n", &(t.index + 1).to_string())])
        }
        Region::Player if t.index < 9 => {
            crate::i18n::tr_args("ui.inv.slot.hotbar", &[("n", &(t.index + 1).to_string())])
        }
        Region::Player => {
            crate::i18n::tr_args("ui.inv.slot.bag", &[("n", &(t.index - 8).to_string())])
        }
        Region::Pack => {
            crate::i18n::tr_args("ui.inv.slot.pack", &[("n", &(t.index + 1).to_string())])
        }
        Region::PackUpgrade => crate::i18n::tr("ui.inv.pack_upgrade_slot"),
        Region::PackFilter => crate::i18n::tr("ui.inv.pack_filter_slot"),
        Region::Machine => {
            crate::i18n::tr_args("ui.inv.slot.machine", &[("n", &(t.index + 1).to_string())])
        }
    }
}

fn slot_hint_label(reg: &ItemRegistry, t: Target, stack: Option<ItemStack>) -> String {
    let slot = slot_region_name(t);
    match stack {
        Some(s) => {
            let item = crate::i18n::item_def_name(reg.get(s.item));
            crate::i18n::tr_args("ui.inv.slot.filled", &[("slot", &slot), ("item", &item)])
        }
        None => crate::i18n::tr_args("ui.inv.slot.empty", &[("slot", &slot)]),
    }
}

/// `stack_at` 返回某格当前内容；`marked` 为需要高亮的格（例如手持格）。
pub fn draw_slots(
    out: &mut DrawList,
    reg: &ItemRegistry,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
    marked: &dyn Fn(Target) -> bool,
) {
    let hover = panel.hit();
    for &(rect, t) in &panel.slots {
        let mark = marked(t) || panel.dragging().contains(&t);
        let stack = stack_at(t);
        widgets::slot(out, reg, rect, stack, hover == Some(t), mark);
        crate::draw::label_last_hint(out, UiRole::Slot, || slot_hint_label(reg, t, stack));
    }
}

/// 在被锁定的背包格右上角画一个小方块作标记。
pub fn draw_locks(out: &mut DrawList, panel: &SlotPanel, locked: &[usize]) {
    for &(rect, t) in &panel.slots {
        if t.region == Region::Player && locked.contains(&t.index) {
            out.fill(
                Rect::new(rect.right() - 8.0, rect.y + 2.0, 6.0, 6.0),
                Color::rgb(0xe6be3c),
            );
        }
    }
}

/// 指针上的物品和富文本悬停提示卡，应在最后绘制。
pub fn draw_pointer(
    out: &mut DrawList,
    reg: &ItemRegistry,
    panel: &SlotPanel,
    cursor: Cursor,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
    screen: (f32, f32),
) {
    let (x, y) = panel.pointer;
    if let Some(c) = cursor.0 {
        let r = Rect::new(x - 14.0, y - 14.0, 28.0, 28.0);
        out.item(r, c.item, Color::rgb(reg.get(c.item).color));
        widgets::durability_bar(out, reg, r.inset(-4.0), c);
        widgets::count_label(out, r.inset(-6.0), c.count);
    } else if let Some((target, stack)) = panel.hit().and_then(|t| stack_at(t).map(|s| (t, s))) {
        if target.region == Region::Armor {
            let worn: [_; ARMOR_SLOTS] = std::array::from_fn(|index| {
                stack_at(Target {
                    region: Region::Armor,
                    index,
                })
            });
            let tip =
                crate::tips_enchant::build_with_armor(reg, stack, Some((target.index, &worn)));
            crate::tips_build::draw_item_tooltip_with_enchant(out, reg, stack, x, y, screen, tip);
        } else {
            crate::tips::draw_item_tooltip(out, reg, stack, x, y, screen);
        }
    }
}
