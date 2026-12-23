//! 中键选取的纯规则：只看背包和模式，不开世界。
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Pick, Survival};

#[test]
fn creative_pick_selects_an_existing_slot_or_fills_the_current_or_next_empty_one() {
    let (items, _) = default_items().unwrap();
    let (dirt, stone) = (items.id("dirt").unwrap(), items.id("stone").unwrap());
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(2, Some(ItemStack::new(dirt, 5)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    // 快捷栏里已有：只切换，数量不变。
    assert_eq!(s.pick(dirt), Pick::Selected(2));
    assert_eq!(s.inv.selected, 2);
    assert_eq!(s.inv.inv.get(2).unwrap().count, 5);
    // 当前格非空：放进第一个空格，并选中它。
    assert_eq!(s.pick(stone), Pick::Created(0));
    assert_eq!(s.inv.selected, 0);
    assert_eq!(s.inv.inv.get(0).unwrap().count, items.max_stack(stone));
    // 当前格是空的就放当前格。
    s.inv.select(5);
    let glass = items.id("iron_ingot").unwrap();
    assert_eq!(s.pick(glass), Pick::Created(5));
}

#[test]
fn creative_pick_replaces_the_current_slot_when_the_hotbar_is_full() {
    let (items, _) = default_items().unwrap();
    let (dirt, stone) = (items.id("dirt").unwrap(), items.id("stone").unwrap());
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    for i in 0..9 {
        inv.inv.set(i, Some(ItemStack::new(dirt, 1)));
    }
    inv.select(4);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    assert_eq!(s.pick(stone), Pick::Created(4));
    assert_eq!(s.inv.inv.get(4).unwrap().item, stone);
    assert_eq!(s.inv.inv.get(3).unwrap().item, dirt);
}

#[test]
fn survival_pick_only_moves_what_the_backpack_has() {
    let (items, _) = default_items().unwrap();
    let (dirt, stone) = (items.id("dirt").unwrap(), items.id("stone").unwrap());
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(dirt, 3)));
    inv.inv.set(12, Some(ItemStack::new(stone, 7)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    // 背包里有：和当前格互换。
    assert_eq!(s.pick(stone), Pick::Swapped);
    assert_eq!(s.inv.inv.get(0).unwrap().item, stone);
    assert_eq!(s.inv.inv.get(12).unwrap().item, dirt);
    // 快捷栏里已有：只切换。
    assert_eq!(s.pick(stone), Pick::Selected(0));
    // 没有：什么也不变。
    let glass = items.id("iron_ingot").unwrap();
    assert_eq!(s.pick(glass), Pick::Missing);
    assert_eq!(s.inv.inv.get(0).unwrap().item, stone);
}
