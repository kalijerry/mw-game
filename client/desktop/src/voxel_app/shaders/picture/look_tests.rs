//! 画面风格（Look）经无头菜单（键盘/鼠标）同步至渲染器，并核对五档默认中性与 `.cube` 校验。

use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_ui::input::{Button, Key, UiEvent};
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::picture::LookPresetId;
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

fn step_look_preset_by_keyboard(from: &Settings) -> Settings {
    for cinema_row in 0..40 {
        for look_row in 0..16 {
            for probe_row in 0..10 {
                let mut menu = open_settings(from);
                for _ in 0..cinema_row {
                    menu.event(&UiEvent::Key(Key::Down));
                }
                menu.event(&UiEvent::Key(Key::Enter));
                for _ in 0..look_row {
                    menu.event(&UiEvent::Key(Key::Down));
                }
                menu.event(&UiEvent::Key(Key::Enter));
                for _ in 0..probe_row {
                    menu.event(&UiEvent::Key(Key::Down));
                }
                for act in menu.event(&UiEvent::Key(Key::Right)) {
                    if let UiAction::SettingsChanged(next) = act {
                        if next.look.preset == LookPresetId::CrispBright {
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
    panic!("无头键盘未能切换画面风格预设");
}

#[test]
fn five_baseline_tiers_keep_look_neutral() {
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
        assert!(mapped.look.is_neutral());
    }
}

#[test]
fn headless_menu_syncs_look_and_validates_cube_lut() {
    let start = Settings::default();
    let mut chosen = step_look_preset_by_keyboard(&start);
    assert_eq!(chosen.shaders, start.shaders);
    chosen.look.purkinje = 0.6;
    chosen.look.bloomy_fog = 0.3;
    chosen.look.hdr_mode = HdrMode::Hdr400;
    chosen.look.cas_sharpness = 0.25;
    chosen.look.film_grain = 0.15;

    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("基础档");
    assert_eq!(sync(&mut gpu, &chosen, false), Ok(false));
    let applied = gpu.lens_settings().look;
    assert!(!applied.is_neutral());
    assert_eq!(applied.preset, lens::LookPresetId::CrispBright);
    assert_eq!(applied.hdr_mode, lens::HdrMode::Hdr400);
    assert!(gpu.load_cube_lut_from_str("LUT_3D_SIZE 2\nbad").is_err());
    let valid = "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
    assert!(gpu.load_cube_lut_from_str(valid).is_ok());
}

#[test]
fn grade_channels_mapped_one_to_one_without_changing_look_or_quality() {
    let mut settings = Settings::default();
    let mut grade = settings.look.grade;
    grade.basic[3] = 60;
    grade.zones[1] = [70, 25];
    grade.hsl[7] = [-45, 30, 70];
    grade.levels[1][3] = 190;
    grade.curve[2] = 18;
    grade.split[0] = [280, 50];
    grade.cdl[2][1] = 40;
    grade.saturation = 50;
    settings.look.grade = grade;
    let mapped = look_settings(&settings.look);
    assert_eq!(mapped.grade.enabled, grade.enabled);
    assert_eq!(mapped.grade.basic, grade.basic);
    assert_eq!(mapped.grade.zones, grade.zones);
    assert_eq!(mapped.grade.hsl, grade.hsl);
    assert_eq!(mapped.grade.levels, grade.levels);
    assert_eq!(mapped.grade.curve, grade.curve);
    assert_eq!(mapped.grade.split, grade.split);
    assert_eq!(mapped.grade.cdl, grade.cdl);
    assert_eq!(mapped.grade.saturation, grade.saturation);
    assert!(!mapped.is_neutral());
    assert_eq!(mapped.preset, lens::LookPresetId::Natural);
}
