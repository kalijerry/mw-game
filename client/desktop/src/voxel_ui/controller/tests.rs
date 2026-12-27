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
        queued: false,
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
    assert_eq!(panel.message, Some(tr("ui.controller.queued")));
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
    let want = tr_args("ui.controller.queued_missing", &[("names", "成品箱")]);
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
        assert_eq!(panel.message, panel.name_error());
        assert_eq!(panel.out, ["原有设置"]);
        assert_eq!(panel.devices[0].saved, "甲");
        assert_eq!(panel.devices[1].saved, "乙");
    }
}

#[test]
fn full_label_table_clears_first_and_can_retry() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: PROGRAM_TEXT.into(),
        devices: (0..=128).map(|x| device(x, "旧名")).collect(),
        ..Panel::default()
    };
    panel.devices[0].saved.clear();
    panel.devices[0].label = "新名".into();
    panel.save(&names);
    assert!(panel.out.is_empty());
    panel.devices[128].label.clear();
    panel.save(&names);
    assert_eq!(panel.out[0], "ctl:name:128,2,3:");
    assert_eq!(panel.out[1], "ctl:name:0,2,3:新名");
    assert_eq!(panel.devices[128].saved, "旧名");
    assert!(panel.devices[0].saved.is_empty());
    let sent = std::mem::take(&mut panel.out);
    panel.save(&names);
    assert_eq!(panel.out, sent);
}

fn paste(text: &mut String, program: bool, value: &str) {
    let ctx = egui::Context::default();
    let id = egui::Id::new("controller_paste");
    let events = vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        egui::Event::Paste(value.into()),
    ];
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        ui.memory_mut(|m| m.request_focus(id));
        editor::edit(ui, id, text, program);
    });
    assert_eq!(text, value);
}

#[test]
fn pasted_overflow_never_submits_a_valid_prefix() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        devices: vec![device(1, "")],
        text: PROGRAM_TEXT.into(),
        ..Panel::default()
    };
    paste(&mut panel.devices[0].label, false, &"铜".repeat(25));
    panel.save(&names);
    assert!(panel.out.is_empty());
    paste(&mut panel.devices[0].label, false, "铁料箱");
    panel.save(&names);
    assert_eq!(panel.out.len(), 2);
    panel.out.clear();

    for gap in [4096 - PROGRAM_TEXT.chars().count(), 100_000] {
        let long = format!("{PROGRAM_TEXT}{}{PROGRAM_TEXT}", " ".repeat(gap));
        paste(&mut panel.text, true, &long);
        panel.edited(&names);
        panel.save(&names);
        assert!(panel.out.is_empty());
        assert_eq!(panel.text, long);
        assert!(panel.message.as_ref().unwrap().contains("4096"));
        panel.text.clear();
    }
    paste(&mut panel.text, true, PROGRAM_TEXT);
    panel.edited(&names);
    panel.save(&names);
    assert_eq!(panel.out.len(), 2);
}

#[test]
fn old_program_too_long_to_parse_stays_editable_in_source_mode() {
    let items = items();
    let names = ItemNames::new(&items);
    let line = format!("  move(\"铜{}\", \"{}\")\n", "a".repeat(23), "b".repeat(24));
    let source = format!("every(1, function()\n{}end)\n", line.repeat(64));
    assert_eq!(source.len(), 4185);
    let mut panel = Panel::default();
    let config = [format!("ctl:program:{source}")];
    panel.load(&names, &config, |_| unreachable!());
    assert!(panel.luau);
    assert!(panel.message.is_some());
    panel.save(&names);
    assert_eq!(panel.text, source);
    assert!(panel.out.is_empty());
    panel.text = format!("every(1, function()\n{line}end)\n");
    panel.edited(&names);
    panel.save(&names);
    assert_eq!(panel.out, [format!("ctl:program:{}", panel.text)]);
}
