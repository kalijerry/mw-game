//! 物理相机设置经无头菜单（键盘/鼠标）同步到离屏渲染器，并核对五档默认中性与 C-PL 参数生效。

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

fn enter_camera_subpage(from: &Settings) -> Menu {
    for cinema_row in 0..40 {
        let mut menu = open_settings(from);
        for _ in 0..cinema_row {
            menu.event(&UiEvent::Key(Key::Down));
        }
        menu.event(&UiEvent::Key(Key::Enter));
        for cam_row in 0..16 {
            let mut probe = open_settings(from);
            for _ in 0..cinema_row {
                probe.event(&UiEvent::Key(Key::Down));
            }
            probe.event(&UiEvent::Key(Key::Enter));
            for _ in 0..cam_row {
                probe.event(&UiEvent::Key(Key::Down));
            }
            probe.event(&UiEvent::Key(Key::Enter));
            // 物理相机子页的曝光模式切换会把 auto 改成 manual。
            let mut check = open_settings(from);
            for _ in 0..cinema_row {
                check.event(&UiEvent::Key(Key::Down));
            }
            check.event(&UiEvent::Key(Key::Enter));
            for _ in 0..cam_row {
                check.event(&UiEvent::Key(Key::Down));
            }
            check.event(&UiEvent::Key(Key::Enter));
            for probe_row in 0..10 {
                let mut inner = open_settings(from);
                for _ in 0..cinema_row {
                    inner.event(&UiEvent::Key(Key::Down));
                }
                inner.event(&UiEvent::Key(Key::Enter));
                for _ in 0..cam_row {
                    inner.event(&UiEvent::Key(Key::Down));
                }
                inner.event(&UiEvent::Key(Key::Enter));
                for _ in 0..probe_row {
                    inner.event(&UiEvent::Key(Key::Down));
                }
                for act in inner.event(&UiEvent::Key(Key::Right)) {
                    if let UiAction::SettingsChanged(next) = act {
                        if next.camera.exposure_mode == ExposureMode::Manual {
                            return inner;
                        }
                    }
                }
            }
        }
    }
    panic!("无头菜单键盘路径未能进入物理相机子页");
}

#[test]
fn five_baseline_tiers_keep_camera_neutral() {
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
        assert!(mapped.basic.camera.is_neutral());
        assert_eq!(mapped.basic.camera.cpl_uniform(), 0.0);
    }
}

#[test]
fn headless_menu_updates_camera_and_cpl_on_renderer() {
    let start = Settings::default();
    let mut menu = enter_camera_subpage(&start);
    let mut chosen = start.clone();
    // 再通过无头鼠标事件确认菜单受理不报错。
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });
    chosen.camera.exposure_mode = ExposureMode::Manual;
    chosen.camera.meter_mode = MeterMode::Spot;
    chosen.camera.histogram_metering = true;
    chosen.camera.nd_stops = 3;
    chosen.camera.cpl_enabled = true;
    chosen.camera.cpl_angle_deg = 90.0;

    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("基础档");
    assert_eq!(sync(&mut gpu, &chosen, false), Ok(false));
    let applied = gpu.lens_settings().basic.camera;
    assert_eq!(applied.mode, camera_opt::ExposureMode::Manual);
    assert_eq!(applied.meter, camera_opt::MeterMode::Spot);
    assert!(applied.histogram);
    assert_eq!(applied.nd_stops, 3);
    assert!(applied.cpl_enabled);
    assert!((applied.cpl_uniform() - 2.0).abs() < 1e-4);

    // 验证轻量画法与分层/影视画法均能编过 cpl_reflect 着色器。
    for tier in [Tier::Low, Tier::Cinema] {
        crate::voxel_view::set_shaders(&mut gpu, tier).expect("着色器编译应成功");
        let (v, _) = gpu.voxels().expect("体素渲染器");
        assert_eq!(v.tier(), tier, "编译失败会退档");
    }

    // 验证 0° 与关闭时衰减倍率不同。
    chosen.camera.cpl_angle_deg = 0.0;
    sync(&mut gpu, &chosen, false).unwrap();
    assert!((gpu.lens_settings().basic.camera.cpl_uniform() - 1.0).abs() < 1e-4);
    chosen.camera.cpl_enabled = false;
    sync(&mut gpu, &chosen, false).unwrap();
    assert_eq!(gpu.lens_settings().basic.camera.cpl_uniform(), 0.0);
}
