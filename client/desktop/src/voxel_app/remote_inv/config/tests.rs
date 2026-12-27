//! 在真实机器转发路径替换发送端，控制预测号和回执顺序。

use super::super::machine::send_all;
use super::*;
use mw_net::SessionCmd;
use mw_play::Tell;
use std::num::NonZeroU64;

fn key(n: u64) -> PredictionId {
    PredictionId(NonZeroU64::new(n).unwrap())
}

fn config(item: &str) -> MachineCmd {
    MachineCmd {
        pos: [-17, 8, 23],
        kind: 6,
        item: item.into(),
        count: 1,
    }
}

fn submit(inv: &mut RemoteInv, cmds: Vec<MachineCmd>) {
    let mut n = 0;
    let mut notes = Vec::new();
    send_all(
        |_| {
            n += 1;
            Some(key(n))
        },
        inv,
        &mut notes,
        cmds,
        Tell::Quiet,
    );
    assert!(notes.is_empty());
}

#[test]
fn no_queue_entry_leaves_no_prediction_and_no_source_in_notice() {
    let mut inv = RemoteInv::default();
    let mut notes = Vec::new();
    let cmd = config("rule:in:lua:private\ntext");
    send_all(
        |sent| {
            assert!(matches!(sent, SessionCmd::Factory { item, .. } if item == cmd.item));
            None
        },
        &mut inv,
        &mut notes,
        vec![cmd.clone()],
        Tell::Quiet,
    );
    assert!(inv.settled() && inv.tell.is_empty());
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("-17, 8, 23"));
    assert!(!notes[0].contains("private"));
    let draft = &inv.copies.drafts[0];
    assert!(draft.available);
    assert_eq!(draft.text, "private\ntext");
}

#[test]
fn same_machine_replies_match_prediction_even_after_grid_clear_and_later_success() {
    let mut inv = RemoteInv::default();
    let mut insert = config("ore");
    insert.kind = 0;
    submit(
        &mut inv,
        vec![
            insert,
            config("ctl:program:first"),
            config("ctl:program:second"),
            config("ctl:program:third"),
        ],
    );
    assert_eq!(inv.pending.len(), 5);
    assert_eq!(inv.take_tell(key(2)), Tell::Quiet);
    assert!(inv.finish_config(key(5), None, None).is_none());
    let unknown = inv
        .finish_config(key(4), Some(CommandFailure::Unknown), None)
        .unwrap();
    let rejected = inv
        .finish_config(
            key(3),
            Some(CommandFailure::NotExecuted),
            Some("拒绝".into()),
        )
        .unwrap();
    assert!(unknown.contains("#2") && !unknown.contains("second"));
    assert!(rejected.contains("#1") && rejected.contains("拒绝"));
    assert_eq!(inv.copies.drafts.len(), 2);
    assert_eq!(inv.copies.drafts[0].text, "first");
    assert_eq!(inv.copies.drafts[1].text, "second");
    assert!(inv.copies.drafts.iter().all(|d| d.available));
    assert!(inv.tell.is_empty());
}

#[test]
fn reconnect_drops_text_but_allows_reconciliation_and_disconnect_releases_waiters() {
    let mut inv = RemoteInv::default();
    submit(
        &mut inv,
        vec![config("one"), config("two"), config("three")],
    );
    assert!(inv.suspend_configs(false).is_empty());
    assert!(inv.copies.drafts.is_empty());
    assert!(inv.finish_config(key(1), None, None).is_none());
    assert!(inv.settle(key(1)));
    let note = inv
        .finish_config(key(2), Some(CommandFailure::NotSent), None)
        .unwrap();
    assert!(note.contains("#2"));
    assert!(inv.settle(key(2)));
    let notes = inv.suspend_configs(true);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("#3"));
    assert!(inv.settled() && inv.tell.is_empty());
}

#[test]
fn recovery_is_bounded_without_changing_submitted_text() {
    let mut inv = RemoteInv::default();
    let long = "界".repeat(COPY_BYTES);
    let mut cmds = vec![config("short"); COPIES + 1];
    cmds.push(config(&long));
    submit(&mut inv, cmds);
    assert_eq!(inv.pending.len(), COPIES + 2);
    assert_eq!(inv.copies.drafts.len(), COPIES);
    assert_eq!(inv.copies.drafts[0].target.serial, 2);
    inv.copies.expire(Instant::now() + LIFETIME);
    assert!(inv.copies.drafts.is_empty());
}

#[test]
fn copying_needs_explicit_input_and_matches_the_displayed_draft() {
    let mut inv = RemoteInv::default();
    submit(
        &mut inv,
        vec![config("ctl:program:a"), config("ctl:program:b")],
    );
    for n in 1..=2 {
        inv.finish_config(key(n), Some(CommandFailure::Unknown), None);
    }
    let ctx = egui::Context::default();
    let frame = |input| ctx.run_ui(input, |_| inv.draw_config_copies(&ctx));
    let first = frame(egui::RawInput::default());
    assert!(!first
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::CopyText(_))));
    let modifiers = egui::Modifiers::CTRL;
    let input = egui::RawInput {
        modifiers,
        events: vec![egui::Event::Key {
            key: egui::Key::Num2,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };
    assert!(frame(input)
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::CopyText(t) if t == "a")));
}
