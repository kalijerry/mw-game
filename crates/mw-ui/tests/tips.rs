use mw_items::builtin;
use mw_ui::settings::{Field, Settings};
use mw_ui::tips;

#[test]
fn advanced_tips_add_id_category_and_stack_limit_only_when_on() {
    let (items, _) = builtin().unwrap();
    let id = items.id("dirt").unwrap();
    tips::set_advanced(false);
    assert_eq!(tips::item_lines(&items, id).len(), 1);
    tips::set_advanced(true);
    let lines = tips::item_lines(&items, id);
    assert_eq!(lines[1], "base:dirt");
    assert!(lines[2].starts_with("类别："));
    assert!(lines[3].starts_with("堆叠上限："));
    tips::set_advanced(false);
}

#[test]
fn the_look_panel_and_advanced_tips_are_toggles_in_the_settings() {
    let mut s = Settings::default();
    assert!(s.look_panel && !s.advanced_tips);
    assert!(Settings::is_toggle(Field::LookPanel) && Settings::is_toggle(Field::AdvancedTips));
    s.toggle(Field::LookPanel);
    s.toggle(Field::AdvancedTips);
    assert!(!s.look_panel && s.advanced_tips);
    let again = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(again, s);
    // 旧的设置文件没有这两项，读出来用默认值。
    let old = Settings::from_json(r#"{"fov": 80.0}"#).unwrap();
    assert!(old.look_panel && !old.advanced_tips);
}
