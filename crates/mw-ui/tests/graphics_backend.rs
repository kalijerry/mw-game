//! 渲染后端偏好的旧设置兼容、跨平台读取与画面页交互。

use mw_ui::i18n::{default_localizer, tr, tr_args, with_override, Locale};
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::{Field, GraphicsBackend, Settings};
use mw_ui::DrawList;
use serde_json::{json, Value};

fn page(size: (f32, f32), settings: Settings) -> Menu {
    let mut menu = Menu::new(size, settings);
    menu.page = Page::Settings;
    menu
}

fn draw(menu: &Menu) -> DrawList {
    let mut list = DrawList::default();
    menu.draw(&mut list);
    list
}

#[test]
fn lamp_ray_query_is_opt_in_and_survives_a_restart() {
    let mut s = Settings::from_json(r#"{"render_distance":19}"#).unwrap();
    assert!(!s.lamp_ray_query);
    assert!(Settings::is_toggle(Field::LampRayQuery));
    s.toggle(Field::LampRayQuery);
    assert_eq!(s.fraction(Field::LampRayQuery), 1.);
    let loaded = Settings::from_json(&s.to_json()).unwrap();
    assert!(loaded.lamp_ray_query);
    assert_eq!(loaded.render_distance, 19);

    let old = Settings::from_json(r#"{"lamp_ray_query":"bad","render_distance":19}"#).unwrap();
    assert!(!old.lamp_ray_query);
    assert_eq!(old.render_distance, 19);
}

#[test]
fn missing_or_invalid_backend_keeps_other_preferences() {
    assert_eq!(
        Settings::from_json("{}").unwrap().graphics_backend,
        GraphicsBackend::Auto
    );
    for bad in [json!("future"), json!(null), json!(2), json!({"bad":true})] {
        let data = json!({
            "graphics_backend": bad, "active_backend": "DX12", "backend_override": true,
            "render_distance": 19, "upscale": {"scale": 75, "temporal": false}
        });
        let s = Settings::from_json(&data.to_string()).unwrap();
        assert_eq!(s.graphics_backend, GraphicsBackend::Auto);
        assert_eq!(s.active_backend, None);
        assert!(!s.backend_override);
        assert_eq!(
            (s.render_distance, s.upscale.scale(), s.upscale.temporal()),
            (19, 75, false)
        );
    }
}

#[test]
fn the_platform_filters_the_preference_without_erasing_it_or_saving_runtime_state() {
    use GraphicsBackend::{Auto, Dx12, NativeMetal, NativePipeline, Vulkan};
    for (name, backend, supported) in [
        ("auto", Auto, true),
        ("vulkan", Vulkan, cfg!(target_os = "windows")),
        ("dx12", Dx12, cfg!(target_os = "windows")),
        (
            "native_pipeline",
            NativePipeline,
            cfg!(all(windows, target_arch = "x86_64")),
        ),
        ("native_metal", NativeMetal, cfg!(target_os = "macos")),
    ] {
        let mut s = Settings {
            graphics_backend: backend,
            active_backend: Some("Vulkan".into()),
            backend_override: true,
            ..Settings::default()
        }
        .clamped();
        s.keys.reset();
        s.pad_binds.reset();
        assert_eq!(s.active_backend.as_deref(), Some("Vulkan"));
        assert!(s.backend_override);
        assert_eq!(
            s.graphics_backend.for_platform(),
            if supported { backend } else { Auto }
        );
        if !supported {
            assert_eq!(
                s.value_text(Field::GraphicsBackend),
                tr("settings.val.auto")
            );
        }
        let text = s.to_json();
        let json: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["graphics_backend"], name);
        assert!(json.get("active_backend").is_none() && json.get("backend_override").is_none());
        assert_eq!(
            Settings::from_json(&text).unwrap().graphics_backend,
            backend
        );
    }
}

#[test]
fn graphics_page_shows_only_the_running_api_and_meaningful_choices() {
    for locale in ["zh_cn", "en_us"] {
        let mut loc = default_localizer();
        loc.set_locale(Locale::parse(locale).unwrap());
        with_override(loc, || {
            let mut menu = page((960., 720.), Settings::default());
            let label = tr("settings.field.graphics_backend");
            let initial = draw(&menu);
            assert_eq!(
                initial.texts().any(|s| s == label),
                cfg!(any(target_os = "windows", target_os = "macos"))
            );
            assert_eq!(
                initial.texts().any(|s| s == "DX12"),
                cfg!(target_os = "windows")
            );
            let native = tr("settings.val.backend_native_metal");
            assert_eq!(
                initial.texts().any(|s| s == native),
                cfg!(target_os = "macos")
            );
            let pipeline = tr("settings.val.backend_native_pipeline");
            assert_eq!(
                initial.texts().any(|s| s == pipeline),
                cfg!(all(windows, target_arch = "x86_64"))
            );
            if cfg!(all(windows, target_arch = "x86_64")) {
                assert!(initial.cmds.iter().any(|cmd| matches!(
                    cmd,
                    mw_ui::DrawCmd::Text { text, size, max_width: Some(limit), .. }
                        if *text == pipeline && mw_ui::widgets::text_width_at(text, *size) <= *limit
                )));
            }
            let current = tr_args("settings.backend.active", &[("backend", "Vulkan")]);
            assert!(!initial.texts().any(|s| s == current));
            menu.settings.active_backend = Some("Vulkan".into());
            assert!(draw(&menu).texts().any(|s| s == current));
            menu.settings.backend_override = true;
            menu.settings.active_backend = Some("Metal (native)".into());
            let forced = tr_args("settings.backend.override", &[("backend", &native)]);
            assert!(draw(&menu).texts().any(|s| s == forced));
        });
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod selector {
    use super::*;
    use mw_ui::keybinds::{gamepad::PadButton, pad_adapter::PadFrame};
    use mw_ui::pad_nav::{pad_ui_events, StickNav};
    use mw_ui::{Button, DrawCmd, Key, UiAction, UiEvent};

    fn click(menu: &mut Menu, label: &str) -> Vec<UiAction> {
        let (x, y) = draw(menu)
            .cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.)),
                _ => None,
            })
            .expect("没有画出后端选项");
        menu.event(&UiEvent::Move { x, y });
        let actions = menu.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        });
        menu.event(&UiEvent::Release {
            button: Button::Left,
        });
        actions
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn native_and_return_via_mouse_survive_restart() {
        let mut menu = page((960., 720.), Settings::default());
        let label = tr("settings.val.backend_native_pipeline");
        let changed = click(&mut menu, &label);
        assert!(matches!(changed.as_slice(), [UiAction::SettingsChanged(_)]));
        let detail = tr("settings.desc.native_pipeline");
        assert!(draw(&menu).texts().any(|s| s == detail));
        let mut settings = Settings::from_json(&menu.settings.to_json()).unwrap();
        assert_eq!(
            settings.graphics_backend.for_platform(),
            GraphicsBackend::NativePipeline
        );
        settings.active_backend = Some("Vulkan (native)".into());
        let mut menu = page((960., 720.), settings);
        let active = tr("settings.backend.native_pipeline");
        let current = tr_args("settings.backend.active", &[("backend", &active)]);
        assert!(draw(&menu).texts().any(|s| s == current));
        click(&mut menu, &tr("settings.val.backend_vulkan"));
        assert!(draw(&menu).texts().any(|s| s == current));
        click(&mut menu, &tr("settings.val.shaders_basic"));
        let hint = tr("settings.desc.native_preserved");
        assert!(draw(&menu).texts().any(|s| s == hint));
        let next = Settings::from_json(&menu.settings.to_json()).unwrap();
        assert_eq!(next.graphics_backend, GraphicsBackend::Vulkan);
        assert_eq!(next.active_backend, None);
        let mut returned = page((960., 720.), next);
        click(&mut returned, &tr("settings.val.shaders_basic"));
        assert!(!draw(&returned).texts().any(|s| s == hint));
    }

    #[test]
    fn click_changes_the_saved_choice_but_not_the_running_backend() {
        let (key, choice, detail) = if cfg!(target_os = "windows") {
            (
                "settings.val.backend_dx12",
                GraphicsBackend::Dx12,
                "settings.desc.graphics_backend",
            )
        } else {
            (
                "settings.val.backend_native_metal",
                GraphicsBackend::NativeMetal,
                "settings.desc.native_metal",
            )
        };
        let mut menu = page(
            (960., 720.),
            Settings {
                active_backend: Some("Vulkan".into()),
                backend_override: true,
                ..Settings::default()
            },
        );
        let before = menu.settings.clone();
        let actions = click(&mut menu, &tr(key));
        let expected = Settings {
            graphics_backend: choice,
            ..before
        };
        assert!(matches!(actions.as_slice(), [UiAction::SettingsChanged(s)] if **s == expected));
        assert!(click(&mut menu, &tr(key)).is_empty());
        let list = draw(&menu);
        assert!(list.texts().any(|s| s == tr(detail)));
        assert!(list.texts().any(|s| s == tr("settings.badge.next_start")));
        assert_eq!(menu.settings, expected);
        assert_eq!(
            Settings::from_json(&menu.settings.to_json())
                .unwrap()
                .graphics_backend,
            choice
        );
    }

    #[test]
    fn compact_keyboard_and_gamepad_can_reach_and_cycle_the_selector() {
        let mut menu = page((400., 360.), Settings::default());
        let badge = tr("settings.badge.next_start");
        for _ in 0..24 {
            menu.event(&UiEvent::Key(Key::Down));
            if draw(&menu).texts().any(|s| s == badge) {
                break;
            }
        }
        let first = if cfg!(target_os = "windows") {
            GraphicsBackend::Vulkan
        } else {
            GraphicsBackend::NativeMetal
        };
        menu.event(&UiEvent::Key(Key::Right));
        assert_eq!(menu.settings.graphics_backend, first);
        menu.event(&UiEvent::Key(Key::Left));
        assert_eq!(menu.settings.graphics_backend, GraphicsBackend::Auto);
        let frame = PadFrame {
            pressed: vec![PadButton::South],
            ..PadFrame::default()
        };
        for ev in pad_ui_events(&frame, &mut StickNav::default(), 0.016) {
            menu.event(&ev);
        }
        assert_eq!(menu.settings.graphics_backend, first);
    }
}
