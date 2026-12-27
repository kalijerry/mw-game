use super::*;
use mw_world::coord;

fn items() -> ItemRegistry {
    mw_play::default_items().unwrap().0
}

fn device(x: i32, label: &str) -> Device {
    Device {
        at: BlockPos::new(coord(x), 2, 3),
        block: "储物箱".into(),
        saved: label.into(),
        label: label.into(),
    }
}

const PROGRAM_TEXT: &str = "每 1 秒\n  从 铁料箱 到 成品箱 只要 名称含 \"矿\"\n结束\n";

#[test]
fn saving_sends_new_names_and_the_program_as_luau() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: PROGRAM_TEXT.into(),
        devices: vec![device(1, "铁料箱"), device(2, "")],
        ..Panel::default()
    };
    panel.devices[1].label = " 成品箱 ".into();
    panel.save(&names);
    assert_eq!(panel.out.len(), 2);
    assert_eq!(panel.out[0], "ctl:name:2,2,3:成品箱");
    assert!(panel.out[1].starts_with("ctl:program:every(1, function()"));
    assert_eq!(panel.message, Some(tr("ui.controller.saved")));
}

#[test]
fn a_name_no_block_carries_is_reported() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: PROGRAM_TEXT.into(),
        devices: vec![device(1, "铁料箱")],
        ..Panel::default()
    };
    panel.save(&names);
    let want = tr_args("ui.controller.missing", &[("names", "成品箱")]);
    assert_eq!(panel.message, Some(want));
}

#[test]
fn switching_keeps_text_that_cannot_be_read() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: "每 0 秒".into(),
        ..Panel::default()
    };
    panel.switch(true, &names);
    assert!(!panel.luau);
    assert_eq!(panel.text, "每 0 秒");
    assert!(panel.message.is_some());

    panel.text = PROGRAM_TEXT.into();
    panel.switch(true, &names);
    assert!(panel.luau && panel.text.starts_with("every(1"));
    panel.switch(false, &names);
    assert!(panel.text.starts_with("每 1 秒"));
}

#[test]
fn unmatched_labels_highlight_missing_devices_before_save() {
    let items = items();
    let names = ItemNames::new(&items);
    let panel = Panel {
        text: PROGRAM_TEXT.into(),
        devices: vec![device(1, "铁料箱"), device(2, "")],
        ..Panel::default()
    };
    let prog = panel.parse(&names).unwrap();
    assert_eq!(panel.unmatched_labels(&prog), vec!["成品箱".to_owned()]);
}

#[test]
fn oversized_program_keeps_draft_and_pending_name_changes() {
    let items = items();
    let names = ItemNames::new(&items);
    let line = format!("  move(\"{}\", \"{}\")\n", "a".repeat(24), "b".repeat(24));
    let text = format!("every(1, function()\n{}end)\n", line.repeat(64));
    let mut panel = Panel {
        text: text.clone(),
        luau: true,
        devices: vec![device(1, "旧名")],
        ..Panel::default()
    };
    panel.devices[0].label = "新名".into();
    assert_eq!(to_luau(&panel.parse(&names).unwrap()), text);
    panel.edited(&names);
    assert!(panel.setting_error.as_ref().unwrap().contains("4056"));
    panel.save(&names);
    assert!(panel.setting_error.as_ref().unwrap().contains("4056"));
    assert!(panel.out.is_empty());
    assert_eq!(panel.text, text);
    assert_eq!(panel.devices[0].saved, "旧名");
    assert_eq!(panel.devices[0].label, "新名");

    panel.text = format!("every(1, function()\n{line}end)\n");
    panel.edited(&names);
    assert!(panel.setting_error.is_none());
    panel.save(&names);
    assert_eq!(panel.out.len(), 2);
}

#[test]
fn oversized_second_label_does_not_queue_the_first_rename() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: PROGRAM_TEXT.into(),
        devices: vec![device(1, "甲"), device(2, "乙")],
        out: vec!["原有设置".into()],
        ..Panel::default()
    };
    panel.devices[0].label = "铁料箱".into();
    for len in [mw_program::MAX_LABEL + 1, 4096] {
        panel.devices[1].label = "铜".repeat(len);
        panel.save(&names);
        assert!(panel.message.as_ref().unwrap().contains("设备名"));
        assert_eq!(panel.out, ["原有设置"]);
        assert_eq!(panel.devices[0].saved, "甲");
        assert_eq!(panel.devices[1].saved, "乙");
    }
}
