//! 从 `tests` 拆出：`the_look_card_is_painted_by_the_window_path`、`death_closes_the_open_window_but_leaves_the_pause_menu`、`typing_delegates_to_vault_pattern_and_order_focus_state`。

use super::*;

/// 窗口循环走的是 `GameUi::run`（只画打开的界面，快捷栏另画），准星信息卡必须在这条路上出现。
#[test]
fn the_look_card_is_painted_by_the_window_path() {
    let mut ui = game_ui();
    let card = mw_ui::LookCard {
        icon: None,
        lines: vec!["压印机".into(), "base:press · 来源 base".into()],
    };
    ui.ui.set_look(Some(card));
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 800.),
        )),
        ..Default::default()
    };
    let out = egui::Context::default().run_ui(input, |root| ui.run(root.ctx()));
    let texts: Vec<String> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t == "压印机"), "面板标题：{texts:?}");
    assert!(
        texts.iter().any(|t| t.contains("base:press")),
        "id 行：{texts:?}"
    );
    // 打开界面时不画。
    ui.ui.set_look(None);
}

#[test]
fn death_closes_the_open_window_but_leaves_the_pause_menu() {
    let mut ui = GameUi::new(mw_ui::Settings::default()).unwrap();
    ui.ui.resize((960., 540.));
    ui.ui.open_inventory(false);
    ui.close_windows();
    assert!(matches!(ui.ui.screen, mw_ui::Screen::Hud));
    assert!(ui.take_actions().contains(&mw_ui::UiAction::Closed));
    // Esc 在游戏里开的是暂停菜单，死亡不收它。
    frame(&mut ui, vec![key(Key::Escape)]);
    assert!(matches!(ui.ui.screen, mw_ui::Screen::Menu(_)));
    ui.close_windows();
    assert!(matches!(ui.ui.screen, mw_ui::Screen::Menu(_)));
}

#[test]
fn typing_delegates_to_vault_pattern_and_order_focus_state() {
    use mw_ui::{OrderPage, OrderScreen, PatternScreen, PatternStatus, Screen, VaultScreen};

    let click_screen = |ui: &mut GameUi, r: mw_ui::Rect| {
        let pos = egui::pos2(
            (r.x + r.w * 0.5) * ui.scale(),
            (r.y + r.h * 0.5) * ui.scale(),
        );
        frame(
            ui,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    };

    // VaultScreen：未点搜索框时 typing() == false，点击后 true，按 Esc 失焦但不关窗。
    let mut ui = GameUi::new(Settings {
        gui_scale: 1.0,
        ..Settings::default()
    })
    .unwrap();
    frame(&mut ui, vec![]);
    let size = (1280. / ui.scale(), 800. / ui.scale());
    let vault = VaultScreen::new(size, Vec::new(), ui.player().inv.len());
    let vault_search = vault.search_rect();
    ui.ui.screen = Screen::Vault(Box::new(vault));
    assert!(!ui.typing());
    click_screen(&mut ui, vault_search);
    assert!(ui.typing());
    frame(&mut ui, vec![key(Key::Escape)]);
    assert!(!ui.typing());
    assert!(matches!(ui.ui.screen, Screen::Vault(_)));

    // 没点搜索框时 E 直接关窗；点了之后 E 是打字，窗口留着。
    // 换个点按，连着点同一处会算双击。
    let again = mw_ui::Rect::new(vault_search.x, vault_search.y, 30.0, vault_search.h);
    click_screen(&mut ui, again);
    assert!(ui.typing());
    frame(&mut ui, vec![key(Key::E)]);
    assert!(matches!(ui.ui.screen, Screen::Vault(_)));
    frame(&mut ui, vec![key(Key::Escape)]);
    frame(&mut ui, vec![key(Key::E)]);
    assert!(matches!(ui.ui.screen, Screen::Hud));

    // PatternScreen：未点搜索框时 typing() == false，点击后 true，按 Esc 恢复 false。
    let pattern = PatternScreen::new(size, &ui.items, PatternStatus::default());
    let pat_search = pattern.search_rect();
    ui.ui.screen = Screen::Pattern(Box::new(pattern));
    assert!(!ui.typing());
    click_screen(&mut ui, pat_search);
    assert!(ui.typing());
    frame(&mut ui, vec![key(Key::Escape)]);
    assert!(!ui.typing());
    assert!(matches!(ui.ui.screen, Screen::Pattern(_)));

    // OrderScreen：仅 OrderPage::Amount 返回 true，Plan 与 Jobs 返回 false。
    let order = OrderScreen::new(size, 0);
    assert_eq!(*order.page(), OrderPage::Amount);
    ui.ui.screen = Screen::Order(Box::new(order));
    assert!(ui.typing());
    let Screen::Order(o) = &mut ui.ui.screen else {
        unreachable!()
    };
    o.show_plan(Vec::new(), true);
    assert!(!ui.typing());
    let Screen::Order(o) = &mut ui.ui.screen else {
        unreachable!()
    };
    o.show_jobs(Vec::new());
    assert!(!ui.typing());
}
