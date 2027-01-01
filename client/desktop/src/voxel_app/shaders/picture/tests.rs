use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_ui::input::{Key, UiEvent};
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::ShaderTier;
use mw_ui::UiAction;

const SIZE: (f32, f32) = (480., 720.);

/// 用键盘从暂停菜单进设置页，再逐行试按右键和回车，直到 `want` 成立；
/// 返回界面发出的那份设置。全程只喂输入事件。
fn by_keys(from: &Settings, want: impl Fn(&Settings) -> bool) -> Settings {
    let open = || {
        (0..20).find(|downs| {
            let mut menu = Menu::new(SIZE, from.clone());
            for _ in 0..=*downs {
                menu.event(&UiEvent::Key(Key::Down));
            }
            menu.event(&UiEvent::Key(Key::Enter));
            menu.page == Page::Settings
        })
    };
    let entry = open().expect("主菜单里有设置");
    for (tab, row, key) in (0..8).flat_map(|tab| {
        (0..40).flat_map(move |row| [(tab, row, Key::Right), (tab, row, Key::Enter)])
    }) {
        let mut menu = Menu::new(SIZE, from.clone());
        for _ in 0..=entry {
            menu.event(&UiEvent::Key(Key::Down));
        }
        menu.event(&UiEvent::Key(Key::Enter));
        for _ in 0..tab {
            menu.event(&UiEvent::Key(Key::Tab));
        }
        for _ in 0..row {
            menu.event(&UiEvent::Key(Key::Down));
        }
        for action in menu.event(&UiEvent::Key(key)) {
            if let UiAction::SettingsChanged(s) = action {
                if want(&s) {
                    return *s;
                }
            }
        }
    }
    panic!("键盘走不到要改的那一项");
}

fn high() -> Option<Renderer> {
    let mut gpu = Renderer::offscreen([64, 64], false).ok()?;
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("着色器包");
    crate::voxel_view::set_shaders(&mut gpu, Tier::High).expect("高档");
    Some(gpu)
}

/// 场景里装着的四项级别。
fn scene(gpu: &mut Renderer) -> [Option<caps::Level>; 4] {
    let (v, _) = gpu.voxels().expect("体素");
    assert_eq!(v.tier(), Tier::High, "着色器出错会退档");
    mw_graphics::voxel::scene_quality::ITEMS.map(|i| v.scene().level(i))
}

fn base() -> Settings {
    Settings {
        shaders: ShaderTier::High,
        ..Default::default()
    }
}

#[test]
fn defaults_leave_the_picture_as_it_was() {
    let s = base();
    assert!(request(&s, Tier::High, false).is_none());
    let plain = lens_settings(
        &s.shown_lens(),
        &s.camera,
        &s.shown_optics(),
        &s.look,
        false,
    );
    assert_eq!(plain, lens::LensSettings::default());
    let mut blurred = base();
    blurred.depth_blur = true;
    let shown = blurred.shown_lens();
    assert_eq!(
        lens_settings(
            &shown,
            &blurred.camera,
            &blurred.shown_optics(),
            &blurred.look,
            false
        ),
        lens::LensSettings::default()
    );
    let film = lens_settings(
        &shown,
        &blurred.camera,
        &blurred.shown_optics(),
        &blurred.look,
        true,
    )
    .basic
    .depth_of_field;
    assert_eq!(film, DepthBlur::Background);
}

#[test]
fn command_line_tiers_and_comfort_mode_come_first() {
    let mut s = base();
    s.set_quality(QualityItem::Shadows, QualityLevel::Off);
    assert!(request(&s, Tier::Top, true).is_none());
    s.depth_blur = true;
    s.lens.flare = 1.;
    s.accessibility.comfort = true;
    let made = lens_settings(&s.shown_lens(), &s.camera, &s.shown_optics(), &s.look, true);
    assert_eq!(made.basic.depth_of_field, DepthBlur::Off);
    assert!(!made.optics.any());
}

#[test]
fn single_items_apply_undo_restart_and_reset() {
    let Some(mut gpu) = high() else {
        return;
    };
    let mut s = base();
    let preset = scene(&mut gpu);
    assert_eq!(sync(&mut gpu, &s, false), Ok(false));
    let saved = s.picture_snapshot();

    // 单项控件在设置页那张单里，这里直接改存盘值；手持光源不属于场景画质，不在下面的列表里。
    s.set_quality(QualityItem::Shadows, QualityLevel::Low);
    s.set_quality(QualityItem::HandLight, QualityLevel::Top);
    s.lens.exposure_compensation = 1.;
    assert_eq!(sync(&mut gpu, &s, false), Ok(true));
    let changed = scene(&mut gpu);
    assert_eq!(changed[0], Some(caps::Level::Low));
    assert_eq!(changed[1..], preset[1..]);
    assert_eq!(gpu.lens_settings().basic.exposure, 1.);
    let hand = *gpu.quality_report().get(caps::Item::HandLight);
    assert_eq!(hand.effective, caps::Level::Top);

    // 只动镜头不重建场景。
    s.lens.vignette = 0.5;
    assert_eq!(sync(&mut gpu, &s, false), Ok(false));

    // 重启：存盘再读回，装到新的渲染器上。
    let read = Settings::from_json(&s.to_json()).unwrap();
    let mut fresh = high().expect("显卡");
    assert_eq!(sync(&mut fresh, &read, false), Ok(true));
    assert_eq!(scene(&mut fresh), changed);
    assert_eq!(fresh.lens_settings(), gpu.lens_settings());

    s.restore_picture(&saved);
    assert_eq!(sync(&mut gpu, &s, false), Ok(true));
    assert_eq!(scene(&mut gpu), preset);
    assert_eq!(gpu.lens_settings(), lens::LensSettings::default());

    let mut again = read;
    again.select_preset(ShaderTier::High);
    assert_eq!(sync(&mut fresh, &again, false), Ok(true));
    assert_eq!(scene(&mut fresh), preset);
}

#[test]
fn keyboard_changes_in_the_menu_reach_the_renderer() {
    let Some(mut gpu) = high() else {
        return;
    };
    let mut start = base();
    start.set_quality(QualityItem::Shadows, QualityLevel::Low);
    sync(&mut gpu, &start, false).unwrap();

    let blurred = by_keys(&start, |s| s.depth_blur != start.depth_blur);
    sync(&mut gpu, &blurred, false).unwrap();
    assert_eq!(
        gpu.lens_settings().basic.depth_of_field,
        DepthBlur::Background
    );
    assert_eq!(scene(&mut gpu)[0], Some(caps::Level::Low));

    // 换档：单项覆盖丢掉，新档一次编好。
    let top = by_keys(&blurred, |s| s.shaders != blurred.shaders);
    let tier = super::super::tier(top.shaders);
    stage(&mut gpu, &top, tier, false);
    crate::voxel_view::set_shaders(&mut gpu, tier).unwrap();
    assert_eq!(sync(&mut gpu, &top, false), Ok(false));
}
