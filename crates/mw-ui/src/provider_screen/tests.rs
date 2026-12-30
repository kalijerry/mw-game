//! 供料终端单测：外观适配、过滤检索保留真实组索引与音效语义。

use super::*;
use crate::draw::{DrawCmd, DrawList};
use crate::skin::Look;

#[test]
fn provider_adapts_to_light_look_and_emits_sounds() {
    let items = ItemRegistry::from_json(r#"{"items":[]}"#).unwrap();
    let mut s = ProviderScreen::new(
        (800.0, 600.0),
        vec![CardGroup {
            name: "g".into(),
            slots: vec![None],
        }],
    );
    let mut out = DrawList {
        look: Look::Light,
        ..Default::default()
    };
    s.draw(&items, &mut out);
    assert!(s.take_sounds().is_empty());
    assert!(out.cmds.iter().all(|c| match c {
        DrawCmd::Fill { color, .. } | DrawCmd::FillRounded { color, .. } => {
            *color != STEEL && *color != WELL
        }
        _ => true,
    }));
    let r = s.slot_rect(0, 0);
    s.event(&UiEvent::Move {
        x: r.x + 2.0,
        y: r.y + 2.0,
    });
    assert_eq!(
        s.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        }),
        [UiAction::PatternPut { group: 0, slot: 0 }]
    );
    assert_eq!(s.take_sounds(), [UiSound::Click]);
    assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
    assert_eq!(s.take_sounds(), [UiSound::Back]);
}

#[test]
fn filter_matches_machine_or_output_and_keeps_original_group_index() {
    let items = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"iron_plate","name":"Iron Plate","category":"material"},
            {"key":"copper_wire","name":"Copper Wire","category":"material"}
        ]}"#,
    )
    .unwrap();
    let mut s = ProviderScreen::new(
        (800.0, 600.0),
        vec![
            CardGroup {
                name: "Assembler A".into(),
                slots: vec![Some(CardRow {
                    inputs: vec![],
                    outputs: vec![(0, 1)],
                    ..CardRow::default()
                })],
            },
            CardGroup {
                name: "Press B".into(),
                slots: vec![Some(CardRow {
                    inputs: vec![],
                    outputs: vec![(1, 2)],
                    ..CardRow::default()
                })],
            },
        ],
    );
    s.set_filter("copper", &items);
    assert_eq!(s.visible_group_indices(), &[1]);
    let r = s.slot_rect(0, 0);
    s.event_with_items(
        &UiEvent::Move {
            x: r.x + 2.0,
            y: r.y + 2.0,
        },
        &items,
    );
    assert_eq!(
        s.event_with_items(
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
            &items,
        ),
        [UiAction::PatternTake { group: 1, slot: 0 }]
    );
    // 刷新分组时应保留按产物名命中的结果（不丢失仅靠产物名匹配的组）。
    s.set_groups(vec![
        CardGroup {
            name: "Assembler A".into(),
            slots: vec![Some(CardRow {
                inputs: vec![],
                outputs: vec![(0, 1)],
                ..CardRow::default()
            })],
        },
        CardGroup {
            name: "Press B".into(),
            slots: vec![Some(CardRow {
                inputs: vec![],
                outputs: vec![(1, 4)],
                ..CardRow::default()
            })],
        },
    ]);
    assert_eq!(s.visible_group_indices(), &[1]);
}

#[test]
fn typing_and_backspace_require_search_focus() {
    let items = ItemRegistry::from_json(r#"{"items":[]}"#).unwrap();
    let mut s = ProviderScreen::new(
        (800.0, 600.0),
        vec![CardGroup {
            name: "Alpha".into(),
            slots: vec![None],
        }],
    );
    assert!(!s.is_search_focused());
    s.event_with_items(&UiEvent::Char('z'), &items);
    assert_eq!(s.search(), "");
    assert_eq!(s.visible_group_indices(), &[0]);

    let sb = s.search_rect();
    s.event_with_items(
        &UiEvent::Move {
            x: sb.x + 4.0,
            y: sb.y + 4.0,
        },
        &items,
    );
    s.event_with_items(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &items,
    );
    assert!(s.is_search_focused());
    s.event_with_items(&UiEvent::Char('x'), &items);
    assert_eq!(s.search(), "x");
    assert!(s.visible_group_indices().is_empty());

    // 失焦后按退格不得修改过滤词。
    s.event_with_items(&UiEvent::Move { x: 2.0, y: 2.0 }, &items);
    s.event_with_items(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &items,
    );
    assert!(!s.is_search_focused());
    s.event_with_items(&UiEvent::Key(Key::Backspace), &items);
    assert_eq!(s.search(), "x");
}

#[test]
fn filter_matches_pinyin_full_and_initials() {
    let items = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"iron_plate","name":"铁板","category":"material"},
            {"key":"copper_wire","name":"铜线","category":"material"}
        ]}"#,
    )
    .unwrap();
    let mut s = ProviderScreen::new(
        (800.0, 600.0),
        vec![
            CardGroup {
                name: "装配机".into(),
                slots: vec![Some(CardRow {
                    inputs: vec![],
                    outputs: vec![(0, 1)],
                    ..CardRow::default()
                })],
            },
            CardGroup {
                name: "压机".into(),
                slots: vec![Some(CardRow {
                    inputs: vec![],
                    outputs: vec![(1, 2)],
                    ..CardRow::default()
                })],
            },
        ],
    );
    s.set_filter("zhuangpei", &items);
    assert_eq!(s.visible_group_indices(), &[0]);
    s.set_filter("tx", &items);
    assert_eq!(s.visible_group_indices(), &[1]);
    s.set_filter("tongxian", &items);
    assert_eq!(s.visible_group_indices(), &[1]);
}
