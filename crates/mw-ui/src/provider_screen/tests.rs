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
                })],
            },
            CardGroup {
                name: "Press B".into(),
                slots: vec![Some(CardRow {
                    inputs: vec![],
                    outputs: vec![(1, 2)],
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
}
