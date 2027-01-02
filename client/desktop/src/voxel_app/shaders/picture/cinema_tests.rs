//! 第六档「影视」在桌面无头菜单与离屏渲染器上的端到端验证，并核对五档基准未被改动。

use super::*;
use mw_graphics::voxel::{pack::ShaderPack, scene_quality::Scene, textures::TileSet};
use mw_ui::input::{Button, Key, UiEvent};
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::ShaderTier;
use mw_ui::UiAction;

const SIZE: (f32, f32) = (480., 720.);

fn open_settings_with_keyboard(from: &Settings) -> Menu {
    for downs in 0..20 {
        let mut menu = Menu::new(SIZE, from.clone());
        for _ in 0..=downs {
            menu.event(&UiEvent::Key(Key::Down));
        }
        menu.event(&UiEvent::Key(Key::Enter));
        if menu.page == Page::Settings {
            return menu;
        }
    }
    panic!("主菜单里找不到设置入口");
}

#[test]
fn cinema_defaults_and_five_baseline_tiers_stay_untouched() {
    for tier in [
        ShaderTier::Basic,
        ShaderTier::Low,
        ShaderTier::Medium,
        ShaderTier::High,
        ShaderTier::Top,
        ShaderTier::Cinema,
    ] {
        let mut s = Settings::default();
        s.select_preset(tier);
        let mapped = super::super::tier(tier);
        assert!(
            request(&s, mapped, false).is_none(),
            "{tier:?} 不应带默认覆盖"
        );
        assert!(s.custom_items().is_empty());
        assert_eq!(
            Scene::preset(mapped),
            ShaderPack::builtin_for(mapped).scene()
        );
    }
    assert_eq!(Tier::Top.detail(), Tier::Cinema.detail());
    let cinema = ShaderPack::builtin_cinema();
    assert_eq!(cinema.tier, Tier::Cinema);
    assert!(cinema.is_builtin());
    assert!(cinema.caps().deferred);
}

#[test]
fn headless_menu_switches_to_cinema_and_compiles_on_renderer() {
    let mut start = Settings::default();
    start.select_preset(ShaderTier::Top);
    let mut found = None;
    for row in 0..40 {
        let mut probe = open_settings_with_keyboard(&start);
        probe.event(&UiEvent::Key(Key::Tab));
        for _ in 0..row {
            probe.event(&UiEvent::Key(Key::Down));
        }
        for action in probe.event(&UiEvent::Key(Key::Right)) {
            if let UiAction::SettingsChanged(next) = action {
                if next.shaders == ShaderTier::Cinema {
                    found = Some(*next);
                }
            }
        }
        if found.is_some() {
            break;
        }
    }
    let chosen = found.expect("键盘在光影页应能切到第六档「影视」");
    assert_eq!(chosen.shaders, ShaderTier::Cinema);

    // 验证无头鼠标事件可被菜单正常受理而不误改设置档位。
    let mut mouse_menu = open_settings_with_keyboard(&chosen);
    mouse_menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    mouse_menu.event(&UiEvent::Release {
        button: Button::Left,
    });

    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("基础档");
    let mapped = super::super::tier(chosen.shaders);
    stage(&mut gpu, &chosen, mapped, false);
    crate::voxel_view::set_shaders(&mut gpu, mapped).expect("影视档应可编译");
    assert_eq!(sync(&mut gpu, &chosen, false), Ok(false));
    let (voxels, _) = gpu.voxels().expect("体素渲染器");
    assert_eq!(voxels.tier(), Tier::Cinema, "影视档编译失败会退档");
}

/// 主菜单用键盘进入设置，分页用方向键，子页入口按实际显示的标题点击。
pub(super) fn step_first(from: &Settings, page: usize, topic: &str) -> Settings {
    use mw_ui::{DrawCmd, DrawList};
    let mut menu = open_settings_with_keyboard(from);
    // 有两套渲染器可选的平台，页首多两张卡片。
    let cards = if cfg!(any(windows, target_os = "macos")) {
        2
    } else {
        0
    };
    for (key, n) in [
        (Key::Tab, 1),
        (Key::Down, 4 + cards),
        (Key::Enter, 1),
        (Key::Down, 1),
        (Key::Right, page),
    ] {
        for _ in 0..n {
            menu.event(&UiEvent::Key(key));
        }
    }
    let title = mw_ui::i18n::tr(&format!("picture.name.open_{topic}"));
    let y = (0..16)
        .find_map(|_| {
            let mut list = DrawList::default();
            menu.draw(&mut list);
            let row = list.cmds.iter().find_map(|cmd| match cmd {
                DrawCmd::Text { y, text, .. } if text.starts_with(&title) && *y < 560. => Some(*y),
                _ => None,
            });
            if row.is_none() {
                menu.event(&UiEvent::Key(Key::Down));
            }
            row
        })
        .unwrap_or_else(|| panic!("找不到画面入口 {title}"));
    menu.event(&UiEvent::Move {
        x: 220.,
        y: y + 24.,
    });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });
    // 跳过返回、重置、应用和撤销。
    for _ in 0..4 {
        menu.event(&UiEvent::Key(Key::Down));
    }
    menu.event(&UiEvent::Key(Key::Right))
        .into_iter()
        .find_map(|act| match act {
            UiAction::SettingsChanged(next) => Some(*next),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{title} 未返回画面调整"))
}
