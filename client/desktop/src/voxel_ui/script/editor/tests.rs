//! 用真实文本控件检查输入拦截、选区和撤销栈。

use super::*;
use egui::text::{CCursor, CCursorRange};

fn frame(ctx: &egui::Context, panel: &mut Panel, events: Vec<Event>) -> TextEditState {
    let id = Id::new("filter_script_source");
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        ui.memory_mut(|m| m.request_focus(id));
        panel.editor(ui);
    });
    TextEditState::load(ctx, id).unwrap()
}

fn select(ctx: &egui::Context, panel: &mut Panel) -> CCursorRange {
    let range = CCursorRange::two(CCursor::new(1), CCursor::new(2));
    let mut state = frame(ctx, panel, vec![]);
    state.cursor.set_char_range(Some(range));
    state.store(ctx, Id::new("filter_script_source"));
    range
}

#[test]
fn oversized_events_leave_the_selection_and_text_intact() {
    let ctx = egui::Context::default();
    let mut p = Panel {
        text: "a锭b".into(),
        ..Default::default()
    };
    let range = select(&ctx, &mut p);
    let huge = "x".repeat(1 << 20);
    for event in [
        Event::Paste(huge.clone()),
        Event::Text(huge.clone()),
        Event::Ime(ImeEvent::Preedit(huge.clone())),
        Event::Ime(ImeEvent::Commit(huge)),
    ] {
        let state = frame(&ctx, &mut p, vec![event]);
        assert_eq!(p.text, "a锭b");
        assert_eq!(state.cursor.char_range(), Some(range));
        assert!(p.message.is_some());
    }
    frame(&ctx, &mut p, vec![Event::Paste("🌱".into())]);
    assert_eq!(p.text, "a🌱b");
    assert!(p.message.is_none());
}

#[test]
fn replacement_can_fill_the_draft_but_not_exceed_it() {
    let ctx = egui::Context::default();
    let mut p = Panel {
        text: "a锭b".into(),
        ..Default::default()
    };
    select(&ctx, &mut p);
    let fill = "x".repeat(DRAFT_BYTES - 2);
    frame(&ctx, &mut p, vec![Event::Paste(fill.clone())]);
    assert_eq!(p.text, format!("a{fill}b"));
    frame(&ctx, &mut p, vec![Event::Text("x".into())]);
    assert_eq!(p.text, format!("a{fill}b"));
    assert!(p.message.is_some());
}

#[test]
fn opening_another_target_discards_previous_undo_history() {
    let ctx = egui::Context::default();
    let mut first = Panel {
        text: "first".into(),
        ..Default::default()
    };
    let mut state = frame(&ctx, &mut first, vec![]);
    let mut history = state.undoer();
    history.add_undo(&(CCursorRange::default(), "old draft".into()));
    state.set_undoer(history);
    state.store(&ctx, Id::new("filter_script_source"));

    let mut next = Panel {
        text: "next".into(),
        ..Default::default()
    };
    let undo = Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    frame(&ctx, &mut next, vec![undo]);
    assert_eq!(next.text, "next");
}
