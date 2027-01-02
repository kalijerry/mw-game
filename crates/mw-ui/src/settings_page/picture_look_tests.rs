//! 画面风格（Look）子页：经由设置页无头鼠标与键盘操作验证预设独立性、自定义锁态与序列化。

use super::*;
use crate::input::{Button, Key, UiEvent};
use crate::settings::picture::{HdrMode, LookPresetId};
use crate::settings_page::picture_look::LookKnob;

const SIZE: (f32, f32) = (960.0, 720.0);

fn click(page: &mut SettingsPage, s: &mut Settings, cell: Cell, x: f32) -> Outcome {
    let g = page.geo(SIZE, s);
    let entries = page.entries(s);
    let i = entries
        .iter()
        .position(|e| *e == Entry::Cell(cell))
        .expect("entry exists");
    page.ensure_entry_visible(&g, &entries, i);
    let r = page.cell_rect_in(&g, &entries, i).expect("entry visible");
    let at = (r.x + 6.0 + (r.w - 12.0) * x, r.y + 27.0);
    let out = page.event(
        SIZE,
        at,
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        s,
    );
    page.event(
        SIZE,
        at,
        &UiEvent::Release {
            button: Button::Left,
        },
        s,
    );
    out
}

#[test]
fn mouse_operates_look_presets_custom_locks_and_roundtrip() {
    let (mut page, mut s) = (super::tests::lighting_page(), Settings::default());
    let before = s.clone();
    let tier_before = s.shaders;
    click(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Cinema)), 0.5);
    click(&mut page, &mut s, Cell::Pic(Pic::Tabs), 0.625);
    click(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Look)), 0.5);
    assert_eq!(page.picture.sub, Some(Sub::Look));

    let preset_cell = Cell::Pic(Pic::Knob(Knob::Look(LookKnob::Preset)));
    let contrast_cell = Cell::Pic(Pic::Knob(Knob::Look(LookKnob::Contrast)));
    let hdr_cell = Cell::Pic(Pic::Knob(Knob::Look(LookKnob::HdrMode)));
    let purkinje_cell = Cell::Pic(Pic::Knob(Knob::Look(LookKnob::Purkinje)));

    // 非自定义预设下 9 项自定义参数锁定。
    assert_eq!(click(&mut page, &mut s, contrast_cell, 0.8), Outcome::None);

    // 切至第 5 档电影青橙，不改变画质档位。
    assert_eq!(
        click(&mut page, &mut s, preset_cell, 0.55),
        Outcome::Changed
    );
    assert_eq!(s.look.preset, LookPresetId::CinemaTeal);
    assert_eq!(s.shaders, tier_before);

    // 切至 9 号自定义解锁对比度并调整 HDR、浦肯野夜视。
    assert_eq!(click(&mut page, &mut s, preset_cell, 1.0), Outcome::Changed);
    assert_eq!(s.look.preset, LookPresetId::Custom);
    assert_eq!(
        click(&mut page, &mut s, contrast_cell, 0.8),
        Outcome::Changed
    );
    assert!(s.look.custom.contrast > 1.2);
    assert_eq!(click(&mut page, &mut s, hdr_cell, 0.9), Outcome::Changed);
    assert_eq!(s.look.hdr_mode, HdrMode::Hdr1000);
    assert_eq!(
        click(&mut page, &mut s, purkinje_cell, 0.7),
        Outcome::Changed
    );
    assert!(s.look.purkinje > 0.5);
    assert_eq!(s.shaders, tier_before);

    // JSON 往返与旧配置中性。
    let reloaded = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(reloaded.look, s.look);
    let legacy = Settings::from_json(r#"{"shaders":"top"}"#).unwrap();
    assert!(legacy.look.is_neutral());

    click(&mut page, &mut s, Cell::Pic(Pic::Apply), 0.5);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Reset(Group::Look)), 0.5),
        Outcome::Changed
    );
    assert_eq!(s.look, before.look);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Undo), 0.5),
        Outcome::Changed
    );
    assert_eq!(s.look, reloaded.look);
}

#[test]
fn keyboard_navigates_to_look_and_steps_preset() {
    let narrow = (480.0, 720.0);
    let (mut page, mut s) = (super::tests::lighting_page(), Settings::default());
    let enter = |page: &mut SettingsPage, s: &mut Settings, cell: Cell| {
        let entries = page.entries(s);
        let target = entries
            .iter()
            .position(|e| *e == Entry::Cell(cell))
            .expect("target cell");
        let cur = page.focus.map_or(0, |f| f.index);
        for _ in cur..target {
            page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Down), s);
        }
        assert_eq!(page.focus.map(|f| f.index), Some(target));
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Enter), s);
    };
    enter(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Cinema)));
    enter(&mut page, &mut s, Cell::Pic(Pic::Tabs));
    page.event(narrow, (0., 0.), &UiEvent::Key(Key::Right), &mut s);
    enter(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Look)));
    assert_eq!(page.picture.sub, Some(Sub::Look));
    let preset_cell = Cell::Pic(Pic::Knob(Knob::Look(LookKnob::Preset)));
    let entries = page.entries(&s);
    let target = entries
        .iter()
        .position(|e| *e == Entry::Cell(preset_cell))
        .expect("preset cell");
    for _ in 0..target {
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Down), &mut s);
    }
    assert_eq!(
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Right), &mut s),
        Outcome::Changed
    );
    assert_eq!(s.look.preset, LookPresetId::CrispBright);
}
