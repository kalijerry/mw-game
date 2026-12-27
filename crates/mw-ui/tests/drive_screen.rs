use mw_items::ItemRegistry;
use mw_ui::{Button, DrawList, DriveDisk, DriveScreen, Key, Rect, UiAction, UiEvent};

fn disk(used: u64) -> DriveDisk {
    DriveDisk {
        item: 0,
        name: "16k存储磁盘".into(),
        used,
        cap: 16_000,
        fluid: false,
        priority: 0,
        partition: None,
    }
}

fn screen() -> DriveScreen {
    DriveScreen::new(
        (800.0, 600.0),
        vec![Some(disk(1_005)), None, Some(disk(3_000))],
    )
}

fn click_at(s: &mut DriveScreen, r: Rect) -> Vec<UiAction> {
    s.event(&UiEvent::Move {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn filled_slots_eject_and_empty_slots_ask_to_insert() {
    let mut s = screen();
    assert_eq!(s.disks().len(), 8, "short lists are padded to eight bays");
    assert_eq!(
        {
            let r = s.slot_rect(0);
            click_at(&mut s, r)
        },
        vec![UiAction::DriveEject { slot: 0 }]
    );
    assert_eq!(
        {
            let r = s.slot_rect(1);
            click_at(&mut s, r)
        },
        vec![UiAction::DriveInsert { slot: 1 }]
    );
    assert_eq!(
        {
            let r = s.slot_rect(7);
            click_at(&mut s, r)
        },
        vec![UiAction::DriveInsert { slot: 7 }]
    );
    assert!(click_at(&mut s, Rect::new(0.0, 0.0, 4.0, 4.0)).is_empty());
    assert_eq!(s.event(&UiEvent::Key(Key::Escape)), vec![UiAction::Closed]);
}

#[test]
fn right_click_changes_priority_and_middle_click_partitions() {
    let mut s = screen();
    let mut press = |slot: usize, button| {
        let r = s.slot_rect(slot);
        s.event(&UiEvent::Move {
            x: r.x + 4.0,
            y: r.y + 4.0,
        });
        s.event(&UiEvent::Press {
            button,
            shift: false,
        })
    };
    assert_eq!(
        press(0, Button::Right),
        vec![UiAction::DrivePriority { slot: 0 }]
    );
    assert_eq!(
        press(0, Button::Middle),
        vec![UiAction::DrivePartition { slot: 0 }]
    );
    assert!(press(1, Button::Middle).is_empty(), "空位没有设置可改");
}

#[test]
fn totals_and_hover_tip_show_stored_amounts() {
    let mut s = screen();
    assert_eq!(s.totals(), (4_005, 32_000));
    let items = ItemRegistry::default();
    let mut out = DrawList::default();
    s.draw(&items, &mut out);
    assert!(out.texts().any(|t| t == "4K / 32K"));
    let r = s.slot_rect(0);
    s.event(&UiEvent::Move {
        x: r.x + 4.0,
        y: r.y + 4.0,
    });
    let mut hover = DrawList::default();
    s.draw(&items, &mut hover);
    assert!(hover
        .texts()
        .any(|t| t.contains("1,005") && t.contains("16,000")));
}

#[test]
fn drive_distinguishes_item_and_fluid_bars_and_warns_above_90_percent() {
    use mw_ui::skin::Look;
    use mw_ui::DrawCmd;
    let s = DriveScreen::new(
        (800.0, 600.0),
        vec![
            Some(DriveDisk {
                item: 0,
                name: "Item Disk".into(),
                used: 9_500,
                cap: 10_000,
                fluid: false,
                priority: 0,
                partition: None,
            }),
            Some(DriveDisk {
                item: 0,
                name: "Fluid Disk".into(),
                used: 2_000,
                cap: 10_000,
                fluid: true,
                priority: -1,
                partition: Some(1),
            }),
        ],
    );
    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    s.draw(&ItemRegistry::default(), &mut out);
    let tokens = Look::Dark.tokens();
    assert!(out.cmds.iter().any(|c| matches!(
        c,
        DrawCmd::Fill { color, .. } if *color == tokens.func_fluid.fg
    )));
    assert!(out.cmds.iter().any(|c| matches!(
        c,
        DrawCmd::Fill { color, .. } if *color == tokens.func_danger.fg
    )));
}
