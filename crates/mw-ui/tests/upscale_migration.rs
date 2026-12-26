//! 从旧版设置迁移到通用超分，验证读写与设置页使用的公开接口。

use mw_ui::settings::{Field, Settings, UpscaleMethod};

#[test]
fn legacy_methods_migrate_and_keep_the_players_preferences() {
    for method in ["own", "ai", "neural", "xess_sr", "later"] {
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
