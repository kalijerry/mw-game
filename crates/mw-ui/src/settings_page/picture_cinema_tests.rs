//! 第六档「影视」与四轴独立设置：经由设置页的鼠标与键盘输入验证。

use super::*;
use crate::input::{Button, Key, UiEvent};
use crate::settings::picture::{LensStyle, PictureAxis, QualityItem, QualityLevel};
use crate::settings::ShaderTier;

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
fn cinema_subpage_switches_tier_applies_undoes_and_keeps_axes_separate() {
    let (mut page, mut s) = (super::tests::lighting_page(), Settings::default());
    s.select_preset(ShaderTier::High);
    s.set_lens_style(LensStyle::Cinematic);
    let before = s.clone();

    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Open(Sub::Cinema)), 0.5),
        Outcome::None
    );
    // 第六档「影视」位于 6 段选择器最右侧。
    assert_eq!(
        click(&mut page, &mut s, Cell::Field(Field::Shaders), 0.95),
        Outcome::Changed
    );
    assert_eq!(s.shaders, ShaderTier::Cinema);
    assert_eq!(s.lens_style(), LensStyle::Cinematic, "换档不改镜头轴");
    assert_eq!(s.quality_level(QualityItem::Shadows), QualityLevel::Cinema);
    assert_eq!(s.quality_level(QualityItem::HandLight), QualityLevel::Top);
    assert_eq!(
        s.quality_level(QualityItem::ActorShadows),
        QualityLevel::Top
    );

    // 撤销恢复到进入子页前的「高」档。
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Undo), 0.5),
        Outcome::Changed
    );
    assert_eq!(s, before);

    // 再切到「影视」并应用，应用后撤销不可用。
    click(&mut page, &mut s, Cell::Field(Field::Shaders), 0.95);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Apply), 0.5),
        Outcome::None
    );
    assert_eq!(s.shaders, ShaderTier::Cinema);
    assert_eq!(
        click(&mut page, &mut s, Cell::Pic(Pic::Undo), 0.5),
        Outcome::None
    );
    assert!(page.back());
    assert!(!page.back());
}

#[test]
fn keyboard_reaches_cinema_entry_and_toggles_sixth_tier() {
    let narrow = (480.0, 720.0);
    let (mut page, mut s) = (super::tests::lighting_page(), Settings::default());
    s.select_preset(ShaderTier::Top);
    let entries = page.entries(&s);
    let target = entries
        .iter()
        .position(|e| *e == Entry::Cell(Cell::Pic(Pic::Open(Sub::Cinema))))
        .expect("cinema entry on graphics tab");
    for _ in 0..target {
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Down), &mut s);
    }
    assert_eq!(page.focus.map(|f| f.index), Some(target));
    page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Enter), &mut s);
    assert_eq!(page.picture.sub, Some(Sub::Cinema));
    // 单列宽度下，在子页首项（光影档位）按右箭头：Top -> Cinema。
    assert_eq!(
        page.event(narrow, (0.0, 0.0), &UiEvent::Key(Key::Right), &mut s),
        Outcome::Changed
    );
    assert_eq!(s.shaders, ShaderTier::Cinema);
    assert_eq!(PictureAxis::ALL.len(), 4);
}
