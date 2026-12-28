use super::*;
use mw_items::ItemStack;

fn items() -> ItemRegistry {
    let row = r#"{"items":[{"key":"base:coal","name":"coal","category":"material"}]}"#;
    ItemRegistry::from_json(row).unwrap()
}

fn window() -> Rect {
    Rect::new(200.0, 20.0, 300.0, 200.0)
}

fn centre(bag: &BagPanel, index: usize) -> (f32, f32) {
    let r = bag.slot_rect(index).unwrap();
    (r.x + 2.0, r.y + 2.0)
}

fn at(
    bag: &mut BagPanel,
    reg: &ItemRegistry,
    player: &mut PlayerInv,
    point: (f32, f32),
    ev: UiEvent,
) -> Option<Vec<UiAction>> {
    let window = window();
    let (x, y) = point;
    bag.event(&UiEvent::Move { x, y }, reg, player, &[], window);
    let item = reg.id("base:coal").unwrap();
    bag.event(&ev, reg, player, &[(item, 3)], window)
}

fn press(shift: bool) -> UiEvent {
    let button = Button::Left;
    UiEvent::Press { button, shift }
}

/// Shift 点和点到设备窗口上都只按页面的放料按钮，手上的东西先回原格。
#[test]
fn shift_click_and_drop_on_the_device_press_the_put_button() {
    let reg = items();
    let coal = reg.id("base:coal").unwrap();
    let mut player = PlayerInv::new();
    player.inv.set(12, Some(ItemStack::new(coal, 5)));
    let mut bag = BagPanel::new((700.0, 600.0), player.inv.len());
    bag.place(window());
    let slot = centre(&bag, 12);
    let put = Some(vec![UiAction::SitePress(3)]);
    assert_eq!(at(&mut bag, &reg, &mut player, slot, press(true)), put);
    assert_eq!(
        player.inv.get(12).map(|s| s.count),
        Some(5),
        "扣料由页面按钮做"
    );

    at(&mut bag, &reg, &mut player, slot, press(false));
    let button = Button::Left;
    at(
        &mut bag,
        &reg,
        &mut player,
        slot,
        UiEvent::Release { button },
    );
    assert_eq!(player.cursor.0.map(|s| s.count), Some(5));
    let window = (250.0, 100.0);
    assert_eq!(at(&mut bag, &reg, &mut player, window, press(false)), put);
    assert!(player.cursor.0.is_none());
    assert_eq!(player.inv.get(12).map(|s| s.count), Some(5));
    assert!(!bag.take_ops().is_empty(), "拿起和放回都要让宿主知道");
}

/// 主背包在上、快捷栏在下，面板整个落在屏幕里。
#[test]
fn the_panel_stays_on_screen() {
    let mut bag = BagPanel::new((700.0, 480.0), 36);
    bag.place(Rect::new(200.0, 200.0, 300.0, 200.0));
    assert!(bag.rect.bottom() <= 480.0);
    assert!(centre(&bag, 9).1 < centre(&bag, 0).1);
}

/// 最小界面尺寸下，窗口下方放不下时背包挪到右侧，扩过容的背包也不重叠、不出屏。
#[test]
fn a_tall_window_gets_the_bag_on_its_right() {
    let screen = crate::content_min();
    let mut bag = BagPanel::new(screen, 63);
    let (w, h) = bag.fit(360.0);
    assert_eq!(h, screen.1);
    let page = Rect::new(((w - 376.0) / 2.0).floor(), 57.0, 376.0, 360.0);
    assert!(page.x >= 0.0);
    bag.place(page);
    assert!(bag.rect.x >= page.right());
    assert!(bag.rect.right() <= screen.0 && bag.rect.bottom() <= screen.1);
    assert_eq!(bag.fit(100.0).0, screen.0);
}
