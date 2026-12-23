//! 设置页单元测试：锁定项拦截、滑块刻度音效、图形四分组与减弱动态效果开关。

use super::*;
use crate::draw::{DrawCmd, DrawList};
use crate::input::UiEvent;
use crate::keybinds::gamepad::GridFocus;
use crate::settings::Field;
use crate::ui_audio::UiSound;

#[test]
fn locked_ai_options_ignore_mouse_and_keyboard() {
    let mut page = SettingsPage::default();
    let mut s = Settings::from_json(r#"{"upscale":{"method":"ai"}}"#).unwrap();
    let before = s.upscale;
    let size = (960., 720.);
    let g = page.geo(size, &s);
    let entries = page.entries(&s);
    for field in [Field::FrameGen, Field::Sharpness, Field::RenderScale] {
        let index = page
            .cells()
            .iter()
            .position(|c| *c == Cell::Field(field))
            .unwrap();
        page.ensure_entry_visible(&g, &entries, index);
        let cell = page.cell_rect_in(&g, &entries, index).unwrap();
        assert_eq!(
            page.press(&g, (cell.x + 1., cell.y + 1.), &mut s),
            Outcome::None
        );
        assert_eq!(page.dragging, None);
        let mut focus = GridFocus::new(g.cols, page.cells().len(), true);
        focus.index = index;
        page.focus = Some(focus);
        assert_eq!(page.confirm_focus(&mut s), Outcome::None);
    }
    assert_eq!(s.upscale, before);
    assert_eq!(page.take_sounds(), vec![UiSound::Denied; 6]);
}

#[test]
fn slider_ticks_only_across_percent_buckets_and_release_is_silent() {
    let mut page = SettingsPage::default();
    let mut s = Settings::default();
    let size = (960.0, 720.0);
    let g = page.geo(size, &s);
    let entries = page.entries(&s);
    let idx = page
        .cells()
        .iter()
        .position(|c| *c == Cell::Field(Field::Fov))
        .unwrap();
    let r = page.cell_rect_in(&g, &entries, idx).unwrap();
    let bar = SettingsPage::slider(r);
    let y = bar.y + bar.h / 2.0;

    page.event(
        size,
        (bar.x, y),
        &UiEvent::Press {
            button: crate::input::Button::Left,
            shift: false,
        },
        &mut s,
    );
    assert_eq!(page.take_sounds(), vec![UiSound::Tick]);
    page.event(
        size,
        (bar.x + 0.2, y),
        &UiEvent::Move { x: bar.x + 0.2, y },
        &mut s,
    );
    assert!(page.take_sounds().is_empty());
    page.event(
        size,
        (bar.right(), y),
        &UiEvent::Move { x: bar.right(), y },
        &mut s,
    );
    assert_eq!(page.take_sounds(), vec![UiSound::Tick]);
    page.event(
        size,
        (bar.right(), y),
        &UiEvent::Release {
            button: crate::input::Button::Left,
        },
        &mut s,
    );
    page.event(size, (bar.x, y), &UiEvent::Move { x: bar.x, y }, &mut s);
    assert!(page.take_sounds().is_empty());
}

#[test]
fn graphics_tab_has_four_sections_and_accessibility_toggles_reduced_motion() {
    let mut page = SettingsPage::default();
    let mut s = Settings::default();
    let mut out = DrawList::default();
    page.draw((1280.0, 800.0), (0.0, 0.0), &s, &mut out);
    let entries = page.entries(&s);
    let (rows, _, _) = layout::build_rows(0, &entries, 2);
    let headers: Vec<&str> = rows
        .iter()
        .filter_map(|r| match r {
            layout::FormRow::Header(k) => Some(*k),
            _ => None,
        })
        .collect();
    assert_eq!(
        headers,
        vec![
            "settings.group.view",
            "settings.group.shading",
            "settings.group.upscale",
            "settings.group.fps"
        ]
    );
    page.tab = 2;
    let idx = page
        .cells()
        .iter()
        .position(|c| *c == Cell::Field(Field::ReducedMotion))
        .expect("ReducedMotion must exist in accessibility tab");
    let mut focus = GridFocus::new(2, page.cells().len(), true);
    focus.index = idx;
    page.focus = Some(focus);
    assert!(!s.accessibility.reduced_motion);
    assert_eq!(page.confirm_focus(&mut s), Outcome::Changed);
    assert!(s.accessibility.reduced_motion);
    let mut narrow = DrawList::default();
    page.draw((640.0, 360.0), (0.0, 0.0), &s, &mut narrow);
    assert!(narrow
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::PushClip { .. })));
}
