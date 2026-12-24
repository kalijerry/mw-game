//! `lab` 的测试。

use super::*;
use crate::settings::Settings;

fn menu() -> Menu {
    let mut menu = Menu::new((800., 600.), Settings::default());
    menu.lab = vec![LabRow {
        title: "实验甲".into(),
        summary: String::new(),
        on: false,
        problem: None,
    }];
    menu
}

#[test]
fn entry_appears_only_with_experiments_and_toggles() {
    let plain = Menu::new((800., 600.), Settings::default());
    assert!(!plain.main_items().contains(&"ui.menu.lab"));
    let mut menu = menu();
    let at = menu
        .main_items()
        .iter()
        .position(|k| *k == "ui.menu.lab")
        .unwrap();
    assert!(menu.main_action(Some(at)).is_empty());
    assert_eq!(menu.page, Page::Lab);
    menu.event(&UiEvent::Key(Key::Down));
    let actions = menu.event(&UiEvent::Key(Key::Enter));
    assert_eq!(actions, vec![UiAction::ToggleLab(0, true)]);
    assert!(menu.lab[0].on);
    menu.event(&UiEvent::Key(Key::Down));
    let actions = menu.event(&UiEvent::Key(Key::Enter));
    assert_eq!(actions, vec![UiAction::LabBench]);
    menu.event(&UiEvent::Key(Key::Escape));
    assert_eq!(menu.page, Page::Main);
}
