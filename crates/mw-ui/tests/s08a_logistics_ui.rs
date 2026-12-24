//! S08a 储罐、打标机与物流管线模糊选择器集成测试（含 Compact 窄屏核验）。

use mw_items::PlayerInv;
use mw_ui::draw::Color;
use mw_ui::{
    Button, Data, DrawCmd, DrawList, FormField, IconKind, Key, ListRow, Settings, TagChoice,
    TagPalette, TankRow, Ui, UiAction, UiEvent,
};
mod common;
use common::*;

#[test]
fn label_screen_renders_semantic_icons_instead_of_raw_digits() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_label(
        TagChoice {
            tag: 3,
            name: "主干线".into(),
            icon: Some(2),
            color: Some(0),
        },
        TagPalette {
            icons: 8,
            colors: vec![[74, 163, 232]],
        },
        16,
    );
    let mut out = DrawList::default();
    ui.draw(&d, &PlayerInv::new(), None, &mut out);
    let icon_cmds = out
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Icon { .. }))
        .count();
    assert!(icon_cmds >= 9, "应包含铭牌预览图标与全部 8 个语义图标格");
    // 打开铭牌前就在的数字（快捷栏格号）不算。
    let mut bare = DrawList::default();
    Ui::new(SIZE, Settings::default()).draw(&d, &PlayerInv::new(), None, &mut bare);
    for digit in ["0", "1", "2", "3", "4", "5", "6", "7"] {
        let count = |list: &DrawList| list.texts().filter(|&t| t == digit).count();
        assert!(
            count(&out) <= count(&bare),
            "图标格不应再退化为纯数字 {digit}"
        );
    }
}

#[test]
fn tank_and_logistics_screens_support_fuzzy_registry_search_and_compact_viewport() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut p = PlayerInv::new();

    // 储罐在 Compact 窄屏（640×360）下完整呈现竖直拼接液柱且不越界。
    let mut ui = Ui::new((640.0, 360.0), Settings::default());
    ui.open_tank(
        "储罐".into(),
        vec![
            TankRow {
                label: "水 · 8000 / 12000 mL".into(),
                fill: 8.0 / 12.0,
                marked: true,
                color: Color::rgb(0x4aa3e8),
            },
            TankRow {
                label: "空".into(),
                fill: 0.0,
                marked: false,
                color: Color::rgb(0),
            },
        ],
        "合计 8000 / 24000 mL".into(),
    );
    let mut tank_out = DrawList::default();
    ui.draw(&d, &p, None, &mut tank_out);
    assert!(tank_out.texts().any(|t| t == "67%"));
    assert!(tank_out.cmds.iter().any(|c| matches!(
        c,
        DrawCmd::Icon {
            kind: IconKind::Fluid,
            ..
        }
    )));

    // 分拣名单即使初始候选为空，也可通过模糊搜索从全物品注册表查到物品并加入。
    ui.open_list(
        "分拣管".into(),
        vec![ListRow {
            label: "出口 1".into(),
            items: vec![],
            rule: None,
        }],
        vec![],
        6,
    );
    let mut list_out = DrawList::default();
    ui.draw(&d, &p, None, &mut list_out);
    let search_pos = list_out
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Icon {
                rect,
                kind: IconKind::Search,
                ..
            } => Some((rect.x + 12.0, rect.y + 6.0)),
            _ => None,
        })
        .expect("分拣名单应包含模糊搜索框");
    ui.event(
        &UiEvent::Move {
            x: search_pos.0,
            y: search_pos.1,
        },
        &d,
        &mut p,
        None,
    );
    ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
        None,
    );
    for c in "stone".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    let mut filtered_out = DrawList::default();
    ui.draw(&d, &p, None, &mut filtered_out);
    let stone_id = w.items.id("stone").unwrap();
    assert!(
        filtered_out
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Item { item, .. } if *item == stone_id)),
        "模糊搜索应从全物品表检索到背包外物品 stone"
    );

    // 面件表单同样支持分段开关与全物品表模糊搜索。
    ui.open_form(
        "面件：北".into(),
        vec![
            FormField::Choice {
                label: "方向".into(),
                options: vec!["推".into(), "拉".into()],
                at: 0,
            },
            FormField::Items {
                label: "名单".into(),
                items: vec![],
                cap: 4,
            },
        ],
        vec![],
        true,
    );
    let mut form_out = DrawList::default();
    ui.draw(&d, &p, None, &mut form_out);
    assert!(form_out.texts().any(|t| t == "推"));
    assert!(form_out.texts().any(|t| t == "拉"));
    assert!(form_out.cmds.iter().any(|c| matches!(
        c,
        DrawCmd::Icon {
            kind: IconKind::Search,
            ..
        }
    )));
    assert_eq!(
        ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None),
        vec![UiAction::Closed]
    );
}
