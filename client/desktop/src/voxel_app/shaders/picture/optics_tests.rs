//! 光学镜头预设经无头菜单（键盘/鼠标）同步至渲染器，并核对五档默认关闭且零额外通道。

use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_ui::input::{Button, Key, UiEvent};
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::ShaderTier;
use mw_ui::UiAction;

const SIZE: (f32, f32) = (480., 720.);

fn open_settings(from: &Settings) -> Menu {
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

fn enable_optics_by_keyboard(from: &Settings) -> Settings {
    for cinema_row in 0..40 {
        for optics_row in 0..16 {
            for probe_row in 0..10 {
                let mut menu = open_settings(from);
                for _ in 0..cinema_row {
                    menu.event(&UiEvent::Key(Key::Down));
                }
                menu.event(&UiEvent::Key(Key::Enter));
                for _ in 0..optics_row {
                    menu.event(&UiEvent::Key(Key::Down));
                }
                menu.event(&UiEvent::Key(Key::Enter));
                for _ in 0..probe_row {
                    menu.event(&UiEvent::Key(Key::Down));
                }
                for act in menu.event(&UiEvent::Key(Key::Right)) {
                    if let UiAction::SettingsChanged(next) = act {
                        if next.optics.enabled {
                            // 再喂一次无头鼠标事件确认菜单受理不报错。
                            menu.event(&UiEvent::Press {
                                button: Button::Left,
                                shift: false,
                            });
                            menu.event(&UiEvent::Release {
                                button: Button::Left,
                            });
                            return *next;
                        }
                    }
                }
            }
        }
    }
    panic!("无头键盘未能开启光学镜头预设");
}

#[test]
fn five_baseline_tiers_keep_optical_warp_disabled() {
    for tier in [
        ShaderTier::Basic,
        ShaderTier::Low,
        ShaderTier::Medium,
        ShaderTier::High,
        ShaderTier::Top,
    ] {
        let mut s = Settings::default();
        s.select_preset(tier);
        let mapped = lens_settings(
            &s.shown_lens(),
            &s.camera,
            &s.shown_optics(),
            &s.look,
            tier != ShaderTier::Basic,
        );
        assert!(!mapped.optical.enabled);
        assert!(!mapped.optical.warp_active());
    }
}

#[test]
fn headless_menu_syncs_optical_lens_to_renderer() {
    let start = Settings::default();
    let mut chosen = enable_optics_by_keyboard(&start);
    chosen.optics.preset_id = 13;
    chosen.optics.fisheye_crop = FisheyeCrop::MatchWidth;
    chosen.optics.recon = WarpRecon::TaaJitter;
    assert!(chosen.optics.enabled);

    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("基础档");
    assert_eq!(sync(&mut gpu, &chosen, false), Ok(false));
    let applied = gpu.lens_settings().optical;
    assert!(applied.enabled);
    assert!(applied.warp_active());
    assert_eq!(applied.preset_id, 13);
    assert_eq!(
        applied.fisheye_crop,
        optics::lenses::FisheyeCrop::MatchWidth
    );
    assert_eq!(applied.recon, optics::lenses::WarpRecon::TaaJitter);

    chosen.optics.enabled = false;
    sync(&mut gpu, &chosen, false).unwrap();
    assert!(!gpu.lens_settings().optical.warp_active());
}
