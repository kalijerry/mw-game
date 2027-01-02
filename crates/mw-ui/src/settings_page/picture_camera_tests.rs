//! 物理相机子页：经由设置页无头鼠标与键盘操作验证控件、锁定、撤销与序列化。

use super::*;
use crate::input::{Button, Key, UiEvent};
use crate::settings::picture::{ExposureMode, MeterMode};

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
fn mouse_operates_camera_controls_locks_undo_and_roundtrips() {
    let (mut page, mut s) = (super::tests::lighting_page(), Settings::default());
    let before = s.clone();
    click(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Cinema)), 0.5);
    click(&mut page, &mut s, Cell::Pic(Pic::Tabs), 0.375);
    click(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Camera)), 0.5);
    assert_eq!(page.picture.sub, Some(Sub::Camera));

    // 未开启 C-PL 时角度滑条处于锁定状态。
    let cpl_angle = Cell::Pic(Pic::Knob(Knob::Camera(CameraKnob::CplAngle)));
    assert_eq!(click(&mut page, &mut s, cpl_angle, 0.2), Outcome::None);
    assert_eq!(s.camera.cpl_angle_deg, 90.0);

    // 切换曝光模式为 P（第 3 段，下标 2/5）。
    assert_eq!(
        click(
            &mut page,
            &mut s,
            Cell::Pic(Pic::Knob(Knob::Camera(CameraKnob::ExposureMode))),
            0.5
        ),
        Outcome::Changed
    );
    assert_eq!(s.camera.exposure_mode, ExposureMode::Program);

    // 切换测光模式为点测光（第 5 段，下标 4/6）。
    assert_eq!(
        click(
            &mut page,
            &mut s,
            Cell::Pic(Pic::Knob(Knob::Camera(CameraKnob::MeterMode))),
            0.75
        ),
        Outcome::Changed
    );
    assert_eq!(s.camera.meter_mode, MeterMode::Spot);

    // 开启直方图测光、ND 与 C-PL 后调整偏振角度。
    assert_eq!(
        click(
            &mut page,
            &mut s,
            Cell::Pic(Pic::Knob(Knob::Camera(CameraKnob::HistogramMetering))),
            0.8
        ),
        Outcome::Changed
    );
    assert_eq!(
        click(
            &mut page,
            &mut s,
            Cell::Pic(Pic::Knob(Knob::Camera(CameraKnob::NdStops))),
            0.5
        ),
        Outcome::Changed
    );
    assert_eq!(
        click(
            &mut page,
            &mut s,
            Cell::Pic(Pic::Knob(Knob::Camera(CameraKnob::CplEnabled))),
            0.8
        ),
        Outcome::Changed
    );
    assert_eq!(click(&mut page, &mut s, cpl_angle, 0.25), Outcome::Changed);
    assert!(s.camera.histogram_metering);
    assert_eq!(s.camera.nd_stops, 10);
    assert!(s.camera.cpl_enabled);
    assert!(s.camera.cpl_angle_deg < 60.0);

    // JSON 往返与旧配置兼容性。
    let reloaded = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(reloaded.camera, s.camera);
    let legacy = Settings::from_json(r#"{"shaders":"high"}"#).unwrap();
    assert!(legacy.camera.is_neutral());

    // 应用并验证重置。
    click(&mut page, &mut s, Cell::Pic(Pic::Apply), 0.5);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Undo), 0.5),
        Outcome::None
    );
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Reset(Group::Camera)), 0.5),
        Outcome::Changed
    );
    assert_eq!(s.camera, before.camera);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Undo), 0.5),
        Outcome::Changed
    );
    assert_eq!(s.camera, reloaded.camera);
}

#[test]
fn keyboard_navigates_to_camera_and_steps_exposure_mode() {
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
    enter(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Camera)));
    assert_eq!(page.picture.sub, Some(Sub::Camera));

    let mode_cell = Cell::Pic(Pic::Knob(Knob::Camera(CameraKnob::ExposureMode)));
    let entries = page.entries(&s);
    let target = entries
        .iter()
        .position(|e| *e == Entry::Cell(mode_cell))
        .expect("mode cell");
    for _ in 0..target {
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Down), &mut s);
    }
    assert_eq!(
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Right), &mut s),
        Outcome::Changed
    );
    assert_eq!(s.camera.exposure_mode, ExposureMode::Manual);
}
