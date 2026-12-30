//! 配方查询的算料面板：鼠标打开、改数量、返回。
use mw_items::PlayerInv;
use mw_ui::{Button, Data, DrawCmd, DrawList, Settings, Ui, UiEvent};
mod common;
mod dock_helpers;
use common::*;
use dock_helpers::*;

const WIDE: (f32, f32) = (1100.0, 540.0);

fn click_text(ui: &mut Ui, d: &Data, p: &mut PlayerInv, label: &str) {
    let mut list = DrawList::default();
    ui.draw_screen(d, p, None, &mut list);
    let (x, y) = list
        .cmds
        .iter()
        .rev()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("画面上没有 {label}：{:?}", texts(ui, d, p)));
    ui.event(&UiEvent::Move { x, y: y + 2.0 }, d, p, None);
    tap(ui, d, p, Button::Left);
}

#[test]
fn plan_panel_opens_counts_and_closes_by_mouse() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);
    let rect = ui.dock_rect().unwrap();
    ui.event(
        &UiEvent::Move {
            x: rect.x + 40.0,
            y: rect.bottom() - 12.0,
        },
        &d,
        &mut p,
        None,
    );
    tap(&mut ui, &d, &mut p, Button::Left);
    for c in "齿轮".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    let gear = w.items.id("gear").unwrap();
    let (x, y) = icon_at(&ui, &d, &p, gear, rect.x);
    ui.event(&UiEvent::Move { x, y }, &d, &mut p, None);
    tap(&mut ui, &d, &mut p, Button::Left);

    click_text(&mut ui, &d, &mut p, "算料");
    let shown = texts(&ui, &d, &p);
    assert!(shown.iter().any(|t| t == "×1"), "{shown:?}");
    assert!(
        shown.iter().any(|t| t == "按首选或默认配方 · 仅扣原料库存"),
        "{shown:?}"
    );
    click_text(&mut ui, &d, &mut p, "+");
    assert!(texts(&ui, &d, &p).iter().any(|t| t == "×2"));
    click_text(&mut ui, &d, &mut p, "−");
    assert!(texts(&ui, &d, &p).iter().any(|t| t == "×1"));
    click_text(&mut ui, &d, &mut p, &mw_ui::i18n::tr("ui.flow.back"));
    assert!(!texts(&ui, &d, &p).iter().any(|t| t == "×1"));
}
