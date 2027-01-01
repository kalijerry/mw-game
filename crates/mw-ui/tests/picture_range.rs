//! 无窗口菜单中，用键盘切换范围、鼠标点选并核对存档。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::{
    picture::{QualityItem, QualityLevel},
    ShaderTier,
};
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

#[test]
fn range_follows_presets_and_accepts_keyboard_and_pointer_overrides() {
    let mut settings = Settings::default();
    let item = QualityItem::VoxelRange;
    for tier in [
        ShaderTier::Basic,
        ShaderTier::Low,
        ShaderTier::Medium,
        ShaderTier::Top,
        ShaderTier::High,
    ] {
        settings.select_preset(tier);
        assert_eq!(settings.quality_level(item), QualityLevel::Off);
    }
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    let mut press = |key, n| {
        for _ in 0..n {
            menu.event(&UiEvent::Key(key));
        }
    };
    press(Key::Down, 8);
    press(Key::Enter, 1);
    press(Key::Down, 12);
    press(Key::Right, 1);
    assert_eq!(menu.settings.quality_level(item), QualityLevel::Low);

    let mut list = DrawList::default();
    menu.draw(&mut list);
    let name = tr("picture.name.voxel_range");
    let y = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { y, text, .. } if text.starts_with(&name) => Some(*y),
            _ => None,
        })
        .expect("可见的范围控件");
    menu.event(&UiEvent::Move {
        x: 405.,
        y: y + 24.,
    });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });
    let mut saved = Settings::from_json(&menu.settings.to_json()).unwrap();
    assert_eq!(saved.shaders, ShaderTier::High);
    assert_eq!(saved.custom_items(), [item]);
    assert_eq!(saved.quality_level(item), QualityLevel::Cinema);
    saved.select_preset(ShaderTier::Cinema);
    assert_eq!(saved.quality_level(item), QualityLevel::Cinema);
    assert!(saved.custom_items().is_empty());
}
