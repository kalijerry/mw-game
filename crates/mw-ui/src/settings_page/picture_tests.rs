//! 画质与镜头子页：经由页面的鼠标键盘输入验证设置值、撤销、还原和禁用。

use super::picture::{lock_key, note_key};
use super::*;
use crate::input::{Button, UiEvent};
use crate::settings::picture::sample::SAMPLE_PACKS;
use crate::settings::picture::{LensItem, QualityItem, QualityLevel};
use crate::settings::ShaderTier;

const SIZE: (f32, f32) = (960.0, 720.0);

/// 滚到控件处，在它内部按一下鼠标左键。`x` 是横向 0..1 的位置。
fn click(page: &mut SettingsPage, s: &mut Settings, cell: Cell, x: f32) -> Outcome {
    let g = page.geo(SIZE, s);
    let entries = page.entries(s);
    let i = entries
        .iter()
        .position(|e| *e == Entry::Cell(cell))
        .unwrap();
    page.ensure_entry_visible(&g, &entries, i);
    let r = page.cell_rect_in(&g, &entries, i).unwrap();
    let at = (r.x + 6.0 + (r.w - 12.0) * x, r.y + 27.0);
    let press = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    let out = page.event(SIZE, at, &press, s);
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

fn open(sub: Sub) -> (SettingsPage, Settings) {
    let (mut page, mut s) = (super::tests::lighting_page(), Settings::default());
    s.select_preset(ShaderTier::High);
    click(&mut page, &mut s, Cell::Pic(Pic::Open(sub)), 0.5);
    (page, s)
}

const SHADOWS: Cell = Cell::Pic(Pic::Item(QualityItem::Shadows));

#[test]
fn lowering_shadows_changes_only_shadows_and_undo_restores() {
    let (mut page, mut s) = open(Sub::Quality);
    let before = s.clone();
    assert_eq!(click(&mut page, &mut s, SHADOWS, 0.3), Outcome::Changed);
    assert_eq!(s.custom_items(), vec![QualityItem::Shadows]);
    assert_eq!(s.quality_level(QualityItem::Shadows), QualityLevel::Low);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Undo), 0.5),
        Outcome::Changed
    );
    assert_eq!(s, before);
}

#[test]
fn group_reset_and_reselecting_the_preset_drop_overrides() {
    let (mut page, mut s) = open(Sub::Quality);
    click(&mut page, &mut s, SHADOWS, 0.1);
    let reset = Cell::Pic(Pic::Reset(Group::Surface));
    click(&mut page, &mut s, reset, 0.5);
    assert!(s.custom_items().is_empty());
    click(&mut page, &mut s, SHADOWS, 0.1);
    // 点当前档位那一段也会重置单项（6 档中「高」位于下标 3，中心约 0.58）。
    click(&mut page, &mut s, Cell::Field(Field::Shaders), 0.58);
    assert_eq!(s.shaders, ShaderTier::High);
    assert!(s.custom_items().is_empty());
}

#[test]
fn finished_light_items_are_not_locked() {
    let (page, _) = open(Sub::Quality);
    for item in [QualityItem::HandLight, QualityItem::ActorShadows] {
        assert_eq!(page.picture.item_lock(item), None);
    }
}

#[test]
fn locked_items_keep_the_stored_choice() {
    let (mut page, mut s) = open(Sub::Quality);
    let before = s.clone();
    let mirror = Cell::Pic(Pic::Item(QualityItem::VoxelReflection));
    // 部分支持的样例包缺体素反射。
    page.set_pack_support(&SAMPLE_PACKS[1]);
    assert_eq!(click(&mut page, &mut s, mirror, 0.9), Outcome::None);
    assert_eq!(
        page.picture.item_lock(QualityItem::VoxelReflection),
        Some(ItemLock::PackLacks)
    );
    assert_eq!(s, before);
}

#[test]
fn exposure_slider_changes_only_exposure_and_comfort_locks_depth() {
    let (mut page, mut s) = open(Sub::Lens);
    let exposure = Cell::Pic(Pic::Knob(Knob::Exposure));
    let mut expected = s.clone();
    click(&mut page, &mut s, exposure, 1.0);
    expected.lens.exposure_compensation = 3.0;
    assert_eq!(s, expected);
    let flare = Cell::Pic(Pic::Knob(Knob::Optics(LensItem::Flare)));
    assert_ne!(click(&mut page, &mut s, flare, 0.8), Outcome::None);
    assert!(s.lens.flare > 0.7);
    s.accessibility.comfort = true;
    let kept = s.lens.flare;
    assert_eq!(click(&mut page, &mut s, flare, 0.2), Outcome::None);
    assert_eq!(s.lens.flare, kept, "防晕模式锁住滑条，存着的值不变");
    let depth = Cell::Pic(Pic::Knob(Knob::Depth));
    assert_eq!(click(&mut page, &mut s, depth, 0.9), Outcome::None);
    assert!(!s.depth_blur);
}

#[test]
fn escape_returns_to_graphics_before_leaving_settings() {
    let (mut page, _) = open(Sub::Lens);
    assert!(page.back());
    assert!(!page.back());
}

#[test]
fn the_light_renderer_locks_what_it_lacks() {
    let (page, mut s) = open(Sub::Quality);
    let detail = Pic::Item(QualityItem::MaterialDetail);
    let shadows = Pic::Item(QualityItem::Shadows);
    s.select_preset(ShaderTier::Medium);
    assert_eq!(
        lock_key(&page.picture, detail, &s),
        Some("picture.lock.lite")
    );
    assert_eq!(lock_key(&page.picture, shadows, &s), None);
    s.set_quality(QualityItem::Shadows, QualityLevel::Top);
    assert_eq!(note_key(shadows, &s), Some("picture.status.lite_cap"));
    s.select_preset(ShaderTier::High);
    assert_eq!(lock_key(&page.picture, detail, &s), None);
}
