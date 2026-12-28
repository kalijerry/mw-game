use super::TextSelect;
use crate::draw::{DrawList, Rect};
use crate::input::{Key, UiEvent};
use crate::widgets::controls::text_field;

/// 按一个单行框的规则处理事件：退格删一个，打字追加。
fn feed(sel: &mut TextSelect, text: &mut String, ev: UiEvent) {
    let mut out = DrawList::default();
    sel.begin(&mut out);
    text_field(
        &mut out,
        Rect::new(0., 0., 100., 20.),
        text,
        "",
        true,
        false,
    );
    sel.end(&out);
    let Some(erase) = sel.filter(&ev) else { return };
    for _ in 0..erase {
        text.pop();
    }
    match ev {
        UiEvent::Char(c) => text.push(c),
        UiEvent::Key(Key::Backspace) => {
            text.pop();
        }
        _ => {}
    }
}

#[test]
fn typing_after_select_all_replaces_the_text() {
    let (mut sel, mut text) = (TextSelect::default(), String::from("iron"));
    feed(&mut sel, &mut text, UiEvent::Key(Key::SelectAll));
    feed(&mut sel, &mut text, UiEvent::Tick { dt: 0.1 });
    feed(&mut sel, &mut text, UiEvent::Char('c'));
    feed(&mut sel, &mut text, UiEvent::Char('u'));
    assert_eq!(text, "cu");
}

#[test]
fn backspace_after_select_all_empties_the_field_and_a_click_cancels() {
    let (mut sel, mut text) = (TextSelect::default(), String::from("iron"));
    feed(&mut sel, &mut text, UiEvent::Key(Key::SelectAll));
    feed(&mut sel, &mut text, UiEvent::Key(Key::Backspace));
    assert_eq!(text, "");
    text.push_str("ab");
    feed(&mut sel, &mut text, UiEvent::Key(Key::SelectAll));
    let click = UiEvent::press(crate::input::Button::Left, crate::input::Modifiers::NONE);
    feed(&mut sel, &mut text, click);
    feed(&mut sel, &mut text, UiEvent::Char('c'));
    assert_eq!(text, "abc");
}

#[test]
fn the_selection_is_painted_behind_the_text() {
    let sel = TextSelect {
        on: true,
        ..TextSelect::default()
    };
    let paint = |sel: &TextSelect| {
        let mut out = DrawList::default();
        sel.begin(&mut out);
        text_field(
            &mut out,
            Rect::new(0., 0., 100., 20.),
            "ab",
            "",
            true,
            false,
        );
        out.cmds.len()
    };
    assert_eq!(paint(&sel), paint(&TextSelect::default()) + 1);
}
