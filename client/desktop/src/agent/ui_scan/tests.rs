//! `ui_scan` 的测试。

use super::*;
use mw_ui::draw::{Align, Color, UiNodeHint, UiRole};

#[test]
fn extracts_button_rect_in_logical_pixels() {
    let mut list = DrawList::default();
    list.fill(Rect::new(100.0, 200.0, 200.0, 34.0), Color::rgb(0x404040));
    list.frame(
        Rect::new(100.0, 200.0, 200.0, 34.0),
        Color::rgb(0x808080),
        1.0,
    );
    list.text(
        200.0,
        210.0,
        "新建世界",
        14.0,
        Color::rgb(0x2b2e35),
        Align::Center,
    );
    list.fill(Rect::new(100.0, 250.0, 200.0, 34.0), Color::rgb(0xc6c6c6));
    list.text(
        200.0,
        260.0,
        "继续游戏",
        14.0,
        Color::rgb(0x44474f),
        Align::Center,
    );
    let elems = scan_mw_ui(&list, 2.0);
    assert_eq!(elems.len(), 2);
    assert_eq!(elems[0].label, "新建世界");
    assert_eq!(elems[0].rect, [200.0, 400.0, 400.0, 68.0]);
    assert!(elems[0].enabled);
    assert_eq!(elems[1].label, "继续游戏");
    assert!(!elems[1].enabled);
}

#[test]
fn prefers_semantic_hints_and_keeps_legacy_json_fields() {
    let mut list = DrawList::default();
    list.set_collect_semantics(true);
    list.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Button, "保存", Rect::new(10.0, 20.0, 80.0, 24.0));
        h.enabled = false;
        h.hovered = true;
        h.tooltip = Some("无未保存改动".to_string());
        h
    });
    let elems = scan_mw_ui(&list, 1.5);
    assert_eq!(elems.len(), 1);
    let j = elems[0].to_json();
    assert_eq!(j["label"], "保存");
    assert_eq!(j["rect"], json!([15.0, 30.0, 120.0, 36.0]));
    assert_eq!(j["enabled"], false);
    assert_eq!(j["role"], "button");
    assert_eq!(j["source"], "mw_ui");
    assert_eq!(j["hovered"], true);
    assert_eq!(j["tooltip"], "无未保存改动");
}
