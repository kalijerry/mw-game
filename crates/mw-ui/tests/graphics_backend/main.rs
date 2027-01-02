//! 渲染后端偏好的旧设置兼容、跨平台读取与光影页交互。

use mw_ui::i18n::{default_localizer, tr, tr_args, with_override, Locale};
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::{Field, GraphicsBackend, Settings, StartupDevice};
use mw_ui::{Button, DrawCmd, DrawList, UiAction, UiEvent};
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
fn lighting_page_shows_only_the_running_api_and_meaningful_choices() {
    for locale in ["zh_cn", "en_us"] {
        let mut loc = default_localizer();
        loc.set_locale(Locale::parse(locale).unwrap());
        with_override(loc, || {
            let windows = cfg!(target_os = "windows");
            let mut menu = page((960., 720.), Settings::default());
            let api = tr("settings.field.graphics_backend");
            assert!(!draw(&menu).texts().any(|s| s == api));
            click(&mut menu, &tr("settings.tab.lighting"));
            let initial = draw(&menu);
            let pipeline = cfg!(all(windows, target_arch = "x86_64"));
            for (text, listed) in [
                (api, windows),
                ("DX12".into(), windows),
                (
                    tr("settings.renderer.metal.name"),
                    cfg!(target_os = "macos"),
                ),
                (tr("settings.renderer.pipeline.name"), pipeline),
                (tr("settings.restart.button"), false),
            ] {
                assert_eq!(initial.texts().any(|s| s == text), listed, "{text}");
            }
            if cfg!(any(target_os = "windows", target_os = "linux")) {
                let current = tr_args("settings.backend.active", &[("backend", "Vulkan")]);
                assert!(!initial.texts().any(|s| s == current));
                menu.settings.active_backend = Some("Vulkan".into());
                assert!(draw(&menu).texts().any(|s| s == current));
                menu.settings.backend_override = true;
                let forced = tr_args("settings.backend.override", &[("backend", "Vulkan")]);
                assert!(draw(&menu).texts().any(|s| s == forced));
            }
        });
    }
}

#[test]
fn a_running_native_renderer_folds_away_options_it_ignores() {
    let ignored = [
        "settings.group.upscale",
        "settings.field.frame_gen",
        "shaderpack.open",
        "picture.name.open_quality",
    ];
    let listed = |settings: &Settings| {
        let mut menu = page((960., 2000.), settings.clone());
        let mut texts: Vec<String> = draw(&menu).texts().map(str::to_owned).collect();
        click(&mut menu, &tr("settings.tab.lighting"));
        texts.extend(draw(&menu).texts().map(str::to_owned));
        ignored.map(|key| texts.contains(&tr(key)))
    };
    let mut s = Settings {
        active_backend: Some("Vulkan".into()),
        ..Settings::default()
    };
    assert_eq!(listed(&s), [true; 4]);
    let kept = s.upscale;
    s.active_backend = Some("Vulkan (native)".into());
    assert_eq!(listed(&s), [false; 4]);
    assert_eq!(s.upscale, kept);
}

#[test]
fn device_changes_ask_for_a_restart_and_the_button_sends_it() {
    let startup = StartupDevice {
        backend: GraphicsBackend::Auto,
        lamp_ray_query: false,
    };
    let mut menu = page(
        (960., 2000.),
        Settings {
            active_backend: Some("Vulkan".into()),
            startup: Some(startup),
            lamp_ray_query: true,
            ..Settings::default()
        },
    );
    click(&mut menu, &tr("settings.tab.lighting"));
    let button = tr("settings.restart.button");
    assert_eq!(click(&mut menu, &button), vec![UiAction::Restart]);
    menu.settings.lamp_ray_query = false;
    assert!(!draw(&menu).texts().any(|s| s == button));
}

fn click(menu: &mut Menu, label: &str) -> Vec<UiAction> {
    let (x, y) = draw(menu)
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("没有画出 {label}"));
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

#[cfg(any(all(windows, target_arch = "x86_64"), target_os = "macos"))]
mod cards;

#[cfg(windows)]
#[test]
fn the_api_row_changes_the_saved_choice_but_not_the_running_backend() {
    let mut menu = page(
        (960., 2000.),
        Settings {
            active_backend: Some("Vulkan".into()),
            ..Settings::default()
        },
    );
    click(&mut menu, &tr("settings.tab.lighting"));
    click(&mut menu, "DX12");
    assert_eq!(menu.settings.graphics_backend, GraphicsBackend::Dx12);
    assert_eq!(menu.settings.active_backend.as_deref(), Some("Vulkan"));
    assert!(click(&mut menu, "DX12").is_empty());
}
