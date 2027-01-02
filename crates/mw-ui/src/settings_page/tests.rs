//! 设置页单元测试：锁定项拦截、滑块刻度音效、图形四分组与减弱动态效果开关。

use super::*;
use crate::draw::{DrawCmd, DrawList};
use crate::input::UiEvent;
use crate::keybinds::gamepad::GridFocus;
use crate::settings::Field;
use crate::ui_audio::UiSound;

/// 停在“光影”页签上的设置页。
pub(super) fn lighting_page() -> SettingsPage {
    SettingsPage {
        tab: lighting::TAB,
        ..SettingsPage::default()
    }
}

#[test]
fn migrated_options_are_editable_by_mouse_and_keyboard() {
    let mut page = SettingsPage::default();
    let mut s = Settings::from_json(r#"{"upscale":{"method":"ai","temporal":null}}"#).unwrap();
    let g = page.geo((960., 720.), &s);
    let entries = page.entries(&s);
    for field in [Field::RenderScale, Field::Sharpness, Field::FrameGen] {
        let index = entries
            .iter()
            .position(|e| *e == Entry::Cell(Cell::Field(field)))
            .unwrap();
        page.ensure_entry_visible(&g, &entries, index);
        let cell = page.cell_rect_in(&g, &entries, index).unwrap();
        assert_eq!(
            page.press(&g, (cell.x + 6., cell.y + 24.), &mut s),
            Outcome::Changed
        );
        page.dragging = None;
        if field == Field::FrameGen {
            assert!(s.upscale.generating());
            let mut focus = GridFocus::new(g.cols, entries.len(), true);
            focus.index = index;
            page.focus = Some(focus);
            assert_eq!(page.confirm_focus(&mut s), Outcome::Changed);
            assert!(!s.upscale.generating());
        }
    }
    assert_eq!(s.upscale.scale(), 35);
    assert_eq!(s.upscale.sharpness(), 0.);
    assert!(!page.take_sounds().contains(&UiSound::Denied));
}

#[test]
fn graphics_tab_offers_the_algorithm_selector_only_on_windows() {
    let page = SettingsPage::default();
    let cells = page.cells();
    let index = |f| cells.iter().position(|c| *c == Cell::Field(f)).unwrap();
    assert_eq!(
        &cells[index(Field::RenderScale)..index(Field::Vsync)],
        &[
            Cell::Field(Field::RenderScale),
            Cell::Field(Field::Upscale),
            #[cfg(target_os = "windows")]
            Cell::Field(Field::UpscaleMethod),
            Cell::Field(Field::Sharpness),
            Cell::Field(Field::FrameGen),
        ]
    );
}

#[test]
fn locked_brightness_still_ignores_mouse_and_keyboard() {
    let mut page = SettingsPage::default();
    page.show_interface();
    let mut s = Settings::default();
    s.appearance.style = crate::settings::UiStyle::Classic;
    let g = page.geo((960., 720.), &s);
    let entries = page.entries(&s);
    let index = entries
        .iter()
        .position(|e| *e == Entry::Cell(Cell::Field(Field::UiBrightness)))
        .unwrap();
    let cell = page.cell_rect_in(&g, &entries, index).unwrap();
    assert_eq!(
        page.press(&g, (cell.x + 1., cell.y + 1.), &mut s),
        Outcome::None
    );
    let mut focus = GridFocus::new(g.cols, entries.len(), true);
    focus.index = index;
    page.focus = Some(focus);
    assert_eq!(page.confirm_focus(&mut s), Outcome::None);
    assert_eq!(page.take_sounds(), vec![UiSound::Denied; 2]);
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
            "settings.group.materials",
            "settings.group.upscale",
            "settings.group.fps"
        ]
    );
    page.tab = 3;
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

#[test]
fn pack_sliders_respond_to_mouse_and_single_column_arrow_keys() {
    use crate::settings::BlockPack;
    let mut page = SettingsPage::default();
    let mut s = Settings::default();
    let size = (400., 720.);
    let g = page.geo(size, &s);
    assert_eq!(g.cols, 1);
    let entries = page.entries(&s);
    let index = |field| {
        entries
            .iter()
            .position(|e| *e == Entry::Cell(Cell::Field(field)))
            .unwrap()
    };
    let click = |page: &mut SettingsPage, s: &mut Settings, field, t: f32| {
        let idx = index(field);
        page.ensure_entry_visible(&g, &entries, idx);
        let bar = SettingsPage::slider(page.cell_rect_in(&g, &entries, idx).unwrap());
        let pos = (bar.x + t * bar.w, bar.y + bar.h / 2.);
        assert_eq!(page.press(&g, pos, s), Outcome::Changed);
        page.dragging = None;
    };
    let mut focus = GridFocus::new(g.cols, entries.len(), true);
    for (at, pack) in [(1., BlockPack::Modern), (0., BlockPack::Classic)] {
        click(&mut page, &mut s, Field::BlockPack, at);
        assert_eq!(s.block_pack, pack);
        for (i, expected) in [16, 32, 64, 128, 256].into_iter().enumerate() {
            click(&mut page, &mut s, Field::TextureSize, i as f32 / 4.);
            assert_eq!(s.pack_size(), expected);
        }
        focus.index = index(Field::TextureSize);
        page.focus = Some(focus);
        for expected in [128, 64, 32, 16] {
            page.event(size, (0., 0.), &UiEvent::Key(Key::Left), &mut s);
            assert_eq!(s.pack_size(), expected);
        }
        page.event(size, (0., 0.), &UiEvent::Key(Key::Right), &mut s);
        assert_eq!(s.pack_size(), 32);
    }
    focus.index = index(Field::BlockPack);
    page.focus = Some(focus);
    for (key, pack) in [
        (Key::Right, BlockPack::Modern),
        (Key::Left, BlockPack::Classic),
    ] {
        page.event(size, (0., 0.), &UiEvent::Key(key), &mut s);
        assert_eq!(s.block_pack, pack);
        assert_eq!(s.pack_size(), 32);
    }
}
