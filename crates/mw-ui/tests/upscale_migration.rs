//! 从旧版设置迁移到通用超分，验证读写与设置页使用的公开接口。

use mw_ui::settings::{Field, Settings, UpscaleMethod};

#[test]
fn legacy_methods_migrate_and_keep_the_players_preferences() {
    for method in [
        "own", "ai", "neural", "xess", "xess_sr", "nss", "nss_high", "later",
    ] {
        let json = serde_json::json!({"upscale": {
            "method": method, "scale": 80, "sharpness": 0.65, "generate": true,
            "temporal": true, "neural_model": "v1"
        }});
        let s = Settings::from_json(&json.to_string()).unwrap();
        assert_eq!(s.upscale.method, UpscaleMethod::General);
        assert_eq!(s.upscale.scale(), 80);
        assert_eq!(s.value_text(Field::RenderScale), "80%");
        assert_eq!(s.upscale.sharpness(), 0.65);
        assert!(s.upscale.generating());
        let saved = s.to_json();
        let value: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["upscale"]["method"], "general");
        assert!(value["upscale"].get("neural_model").is_none());
        assert_eq!(Settings::from_json(&saved).unwrap().upscale, s.upscale);
    }
}

#[test]
fn only_legacy_models_implied_an_enabled_temporal_switch_at_native_scale() {
    for method in ["own", "ai", "neural", "xess_sr", "later"] {
        let json = serde_json::json!({"upscale": {"method": method}});
        let u = Settings::from_json(&json.to_string()).unwrap().upscale;
        let was_model = matches!(method, "ai" | "neural");
        assert_eq!(u.temporal, was_model.then_some(true));
        assert_eq!(u.temporal(), was_model);
        assert_eq!(u.scale(), 100);
        assert_eq!(u.method, UpscaleMethod::General);
    }
}

#[test]
fn legacy_off_and_auto_scale_survive_without_model_locks() {
    for method in ["own", "ai", "neural", "xess_sr"] {
        let json = serde_json::json!({"upscale": {
            "method": method, "temporal": false, "scale": null, "generate": true
        }});
        let mut s = Settings::from_json(&json.to_string()).unwrap();
        assert_eq!(s.upscale.method, UpscaleMethod::General);
        s.upscale.needs_smoothing = true;
        s.upscale.auto_scale = 70;
        assert_eq!(s.upscale.temporal, Some(false));
        assert_eq!(s.upscale.scale(), 70);
        assert!(!s.upscale.temporal() && !s.upscale.generating());
        assert!(s.upscale.generate);
        s.set_fraction(Field::RenderScale, 0.);
        s.set_fraction(Field::Sharpness, 1.);
        s.toggle(Field::Upscale);
        assert_eq!(s.upscale.scale(), 35);
        assert_eq!(s.upscale.sharpness(), 1.);
        assert!(s.upscale.generating());
    }
}

#[test]
fn external_preferences_are_opt_in_and_keep_runtime_state_out_of_saves() {
    use UpscaleMethod::{General, NssMid, XessSr};
    assert_eq!(Settings::from_json("{}").unwrap().upscale.method, General);
    for bad in ["null", "42", "{}"] {
        let data = format!(r#"{{"upscale":{{"method":{bad},"scale":70}}}}"#);
        let u = Settings::from_json(&data).unwrap().upscale;
        assert_eq!((u.method, u.scale()), (General, 70));
    }
    for (method, token) in [
        (General, "general"),
        (XessSr, "xess_sr_v2"),
        (NssMid, "nss_mid"),
    ] {
        let mut s = Settings::default();
        s.upscale.method = method;
        s.upscale.temporal = Some(false);
        s.upscale.scale = Some(65);
        s.upscale.startup_method = Some(XessSr);
        s.upscale.active_method = Some(General);
        let json = s.to_json();
        let saved: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(saved["upscale"]["method"], token);
        assert!(saved["upscale"].get("startup_method").is_none());
        assert!(saved["upscale"].get("active_method").is_none());
        let u = Settings::from_json(&json).unwrap().upscale;
        assert_eq!(u.method, method);
        assert_eq!((u.startup_method, u.active_method), (None, None));
        assert_eq!((u.temporal(), u.scale()), (false, 65));
        assert_eq!(
            method.for_platform(),
            if cfg!(target_os = "windows") {
                method
            } else {
                General
            }
        );
    }
}

#[test]
fn graphics_page_exposes_only_the_supported_methods_and_keeps_the_active_one() {
    use mw_ui::i18n::{default_localizer, tr, tr_args, with_override, Locale};
    use mw_ui::menu::{Menu, Page};
    use mw_ui::{Button, DrawCmd, DrawList, UiAction, UiEvent};
    use UpscaleMethod::{General, NssMid, XessSr};
    let draw = |menu: &Menu| {
        let mut list = DrawList::default();
        menu.draw(&mut list);
        list
    };
    for locale in ["zh_cn", "en_us"] {
        let mut loc = default_localizer();
        loc.set_locale(Locale::parse(locale).unwrap());
        with_override(loc, || {
            let mut menu = Menu::new((960., 720.), Settings::default());
            menu.page = Page::Settings;
            menu.settings.upscale.startup_method = Some(General);
            menu.settings.upscale.active_method = Some(General);
            menu.settings.upscale.temporal = Some(true);
            menu.event(&UiEvent::Scroll(20));
            let present = |key: &str| draw(&menu).texts().any(|t| t == tr(key));
            assert_eq!(
                present("settings.field.upscale_method"),
                cfg!(target_os = "windows")
            );
            if !cfg!(target_os = "windows") {
                assert!(
                    !present("settings.val.upscale_xess")
                        && !present("settings.val.upscale_nss_mid")
                );
                return;
            }
            for (method, key) in [
                (XessSr, "settings.val.upscale_xess"),
                (NssMid, "settings.val.upscale_nss_mid"),
                (General, "settings.val.upscale_general"),
            ] {
                let label = tr(key);
                let (x, y) = draw(&menu)
                    .cmds
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCmd::Text { x, y, text, .. } if text == &label => Some((*x, *y + 6.)),
                        _ => None,
                    })
                    .expect("未显示算法选项");
                menu.event(&UiEvent::Move { x, y });
                let actions = menu.event(&UiEvent::Press {
                    button: Button::Left,
                    shift: false,
                });
                menu.event(&UiEvent::Release {
                    button: Button::Left,
                });
                assert!(
                    matches!(actions.as_slice(),[UiAction::SettingsChanged(s)] if s.upscale.method == method)
                );
                assert_eq!(menu.settings.upscale.active_method, Some(General));
                assert_eq!(menu.settings.value_text(Field::UpscaleMethod), label);
                assert_eq!(
                    Settings::from_json(&menu.settings.to_json())
                        .unwrap()
                        .upscale
                        .method,
                    method
                );
                let key = if method == General {
                    "settings.upscale.active"
                } else {
                    "settings.upscale.pending"
                };
                let status = tr_args(key, &[("method", &tr("settings.val.upscale_general"))]);
                assert!(draw(&menu).texts().any(|s| s == status));
            }
            menu.settings.upscale.method = NssMid;
            menu.settings.upscale.startup_method = Some(NssMid);
            let fallback = tr_args(
                "settings.upscale.fallback",
                &[("method", &tr("settings.val.upscale_general"))],
            );
            assert!(draw(&menu).texts().any(|s| s == fallback));
        });
    }
}
