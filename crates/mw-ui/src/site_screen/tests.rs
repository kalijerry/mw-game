//! 站点页的排版、滚动与按钮（通用基座 + 专题布局）。

use super::*;
use crate::action::UiAction;
use crate::draw::{DrawCmd, DrawList};
use crate::input::{Button, Key, UiEvent};

pub(super) fn click(s: &mut SiteScreen, r: Rect) -> Vec<UiAction> {
    s.event(&UiEvent::Move {
        x: r.x + 1.0,
        y: r.y + 1.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn long_pages_fit_the_screen_and_scroll() {
    let rows: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let new = || SiteScreen::new((800.0, 600.0), "t".into(), rows.clone(), Vec::new());
    let mut s = new();
    assert!(s.rect.h <= 600.0 && s.shown < 40);
    s.event(&UiEvent::Scroll(100));
    assert_eq!(s.first, 40 - s.shown);
    let mut again = new();
    again.keep_pointer(&s);
    assert_eq!(again.first, s.first);
    s.event(&UiEvent::Key(Key::Up));
    assert_eq!(s.first, 39 - s.shown);
}

#[test]
fn a_big_diagram_never_pushes_the_buttons_off_screen() {
    let layer = |n: u32| Layer {
        label: n.to_string(),
        width: 41,
        depth: 21,
        cells: Vec::new(),
    };
    for (rows, layers) in [(20, 1), (20, 12), (2, 12), (0, 1)] {
        let rows = vec!["r".to_string(); rows];
        let mut s = SiteScreen::new((1280.0, 720.0), "t".into(), rows, vec!["a".into()]);
        s.set_layers((0..layers).map(layer).collect());
        let close = s.button_rect(1);
        assert!(close.bottom() <= s.rect.bottom() && s.rect.bottom() <= 720.0);
        assert!(s.button_rect(0).y >= s.rows_bottom());
    }
}

#[test]
fn buttons_report_their_index_and_the_last_one_closes() {
    let mut s = SiteScreen::new(
        (800.0, 600.0),
        "t".into(),
        vec!["r".into()],
        vec!["a".into(), "b".into()],
    );
    let (second, close) = (s.button_rect(1), s.button_rect(2));
    assert_eq!(click(&mut s, second), [UiAction::SitePress(1)]);
    assert_eq!(click(&mut s, close), [UiAction::Closed]);
}

#[test]
fn many_buttons_take_two_columns_and_stay_on_screen() {
    let buttons: Vec<String> = (0..25).map(|i| i.to_string()).collect();
    let mut s = SiteScreen::new((1280.0, 720.0), "t".into(), vec!["r".into(); 7], buttons);
    let close = s.button_rect(25);
    assert!(close.y + close.h <= 720.0);
    let (left, right) = (s.button_rect(0), s.button_rect(1));
    assert!(left.y == right.y && right.x > left.x + left.w);
    assert!(close.w > left.w);
    let last = s.button_rect(24);
    assert_eq!(click(&mut s, last), [UiAction::SitePress(24)]);
    assert_eq!(click(&mut s, close), [UiAction::Closed]);
}

#[test]
fn scrollbar_geometry_focus_ring_and_sounds_work() {
    let rows: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let mut s = SiteScreen::new(
        (800.0, 600.0),
        "t".into(),
        rows,
        vec!["a".into(), "b".into()],
    );
    let track = s.scrollbar_track();
    assert!(track.w > 0.0 && track.h > 0.0 && track.right() <= s.rect.right());
    s.event(&UiEvent::Move {
        x: track.x + 1.0,
        y: track.bottom() - 1.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(s.first, 40 - s.shown);
    s.event(&UiEvent::Release {
        button: Button::Left,
    });
    s.event(&UiEvent::Key(Key::Tab));
    assert_eq!(s.focus, Some(0));
    let mut out = DrawList::default();
    s.draw(&mut out);
    assert!(s.take_sounds().is_empty());
    let btn0 = s.button_rect(0);
    assert!(out.cmds.iter().any(
        |c| matches!(c, DrawCmd::Frame { rect, color, .. } if *rect == btn0 && *color == crate::theme::ACCENT)
    ));
    assert_eq!(s.event(&UiEvent::Key(Key::Enter)), [UiAction::SitePress(0)]);
    assert_eq!(s.take_sounds(), [UiSound::Click]);
    assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
    assert_eq!(s.take_sounds(), [UiSound::Back]);
}

/// 蓝图页的说明行（厂房卡在哪、缺什么）要画出来，有说明时不能再说“无缺料项”。
#[test]
fn a_blueprint_page_draws_its_notes() {
    let (buttons, mut view) = super::tests_fixtures::sample_blueprint();
    view.layers.clear();
    view.items.clear();
    view.notes = vec![("shell-open".into(), crate::machine::Tone::Blocked)];
    let mut s = SiteScreen::new((800.0, 600.0), "t".into(), vec![], buttons);
    s.set_view(SiteView::Blueprint(view));
    let mut out = DrawList::default();
    s.draw(&mut out);
    let texts: Vec<&str> = out
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"shell-open"), "{texts:?}");
    assert!(!texts.contains(&super::model::tr_key("ui.site.bp.no_missing").as_str()));
}

/// 调参台固化那一步有十个按钮，挤在一行里字会截没，要换行。
#[test]
fn many_blueprint_buttons_wrap_instead_of_shrinking() {
    let (_, view) = super::tests_fixtures::sample_blueprint();
    let buttons: Vec<String> = (0..10).map(|i| format!("b{i}")).collect();
    let mut s = SiteScreen::new((800.0, 600.0), "t".into(), vec![], buttons);
    s.set_view(SiteView::Blueprint(view));
    let rects: Vec<_> = (0..=10).map(|i| s.button_rect(i)).collect();
    assert!(rects.iter().all(|r| r.w >= 96.0), "{rects:?}");
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let apart =
                a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
            assert!(apart, "{a:?} {b:?}");
        }
    }
}
