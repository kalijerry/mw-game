//! 光学镜头预设子页：经由设置页无头鼠标与键盘操作验证预设、自定义镜组、锁态、防晕与序列化。

use super::*;
use crate::input::{Button, Key, UiEvent};
use crate::settings::picture::{FisheyeCrop, FisheyeKind, OpticalDesign, WarpRecon};
use crate::settings_page::picture_optics::OpticsKnob;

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
fn mouse_operates_optics_presets_custom_locks_comfort_and_roundtrip() {
    let (mut page, mut s) = (super::tests::lighting_page(), Settings::default());
    let before = s.clone();
    click(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Cinema)), 0.5);
    click(&mut page, &mut s, Cell::Pic(Pic::Tabs), 0.375);
    click(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Optics)), 0.5);
    assert_eq!(page.picture.sub, Some(Sub::Optics));

    let preset_cell = Cell::Pic(Pic::Knob(Knob::OpticsLens(OpticsKnob::Preset)));
    let design_cell = Cell::Pic(Pic::Knob(Knob::OpticsLens(OpticsKnob::Design)));
    let fisheye_cell = Cell::Pic(Pic::Knob(Knob::OpticsLens(OpticsKnob::Fisheye)));
    let crop_cell = Cell::Pic(Pic::Knob(Knob::OpticsLens(OpticsKnob::FisheyeCrop)));
    let recon_cell = Cell::Pic(Pic::Knob(Knob::OpticsLens(OpticsKnob::Recon)));

    // 关闭时子项锁定。
    assert_eq!(click(&mut page, &mut s, preset_cell, 0.5), Outcome::None);

    // 开启光学镜头并切换至 18 号远摄预设。
    assert_eq!(
        click(
            &mut page,
            &mut s,
            Cell::Pic(Pic::Knob(Knob::OpticsLens(OpticsKnob::Enabled))),
            0.8
        ),
        Outcome::Changed
    );
    assert!(s.optics.enabled);
    assert_eq!(click(&mut page, &mut s, preset_cell, 1.0), Outcome::Changed);
    assert_eq!(s.optics.preset_id, 18);

    // 非 0 号预设时自定义镜组拓扑锁定。
    assert_eq!(click(&mut page, &mut s, design_cell, 0.5), Outcome::None);

    // 切至 0 号自定义并调整镜组、鱼眼、裁切与重建。
    assert_eq!(click(&mut page, &mut s, preset_cell, 0.0), Outcome::Changed);
    assert_eq!(s.optics.preset_id, 0);
    assert_eq!(click(&mut page, &mut s, design_cell, 0.5), Outcome::Changed);
    assert_ne!(s.optics.design, OpticalDesign::AsphericPrime);
    assert_eq!(click(&mut page, &mut s, crop_cell, 0.8), Outcome::None);
    assert_eq!(
        click(&mut page, &mut s, fisheye_cell, 0.85),
        Outcome::Changed
    );
    assert_eq!(s.optics.fisheye, FisheyeKind::Orthographic);
    assert_eq!(click(&mut page, &mut s, crop_cell, 0.8), Outcome::Changed);
    assert_eq!(s.optics.fisheye_crop, FisheyeCrop::MatchWidth);
    assert_eq!(click(&mut page, &mut s, recon_cell, 0.9), Outcome::Changed);
    assert_eq!(s.optics.recon, WarpRecon::TaaJitter);

    // 防晕模式临时关闭光学畸变与鱼眼而不覆盖存盘值。
    s.accessibility.comfort = true;
    let shown = s.shown_optics();
    assert!(!shown.enabled && shown.fisheye == FisheyeKind::None);
    assert!(s.optics.enabled && s.optics.fisheye == FisheyeKind::Orthographic);
    s.accessibility.comfort = false;

    // 序列化往返与旧配置中性。
    let reloaded = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(reloaded.optics, s.optics);
    let legacy = Settings::from_json(r#"{"shaders":"top"}"#).unwrap();
    assert!(legacy.optics.is_neutral());

    click(&mut page, &mut s, Cell::Pic(Pic::Apply), 0.5);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Reset(Group::Optics)), 0.5),
        Outcome::Changed
    );
    assert_eq!(s.optics, before.optics);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Undo), 0.5),
        Outcome::Changed
    );
    assert_eq!(s.optics, reloaded.optics);
}

#[test]
fn keyboard_navigates_to_optics_and_enables_lens() {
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
    enter(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Optics)));
    assert_eq!(page.picture.sub, Some(Sub::Optics));
    let enabled_cell = Cell::Pic(Pic::Knob(Knob::OpticsLens(OpticsKnob::Enabled)));
    let entries = page.entries(&s);
    let target = entries
        .iter()
        .position(|e| *e == Entry::Cell(enabled_cell))
        .expect("enabled cell");
    for _ in 0..target {
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Down), &mut s);
    }
    assert_eq!(
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Right), &mut s),
        Outcome::Changed
    );
    assert!(s.optics.enabled);
}
