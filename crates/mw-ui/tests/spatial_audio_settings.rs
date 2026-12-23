//! 空间音频模式设置项的旧档兼容、循环切换与声音页签交互测试。

use mw_items::PlayerInv;
use mw_ui::settings::audio::SpatialAudioMode;
use mw_ui::settings::{Field, Settings};
use mw_ui::{Button, DrawCmd, DrawList, Key, Ui, UiAction, UiEvent};
use std::collections::HashSet;

#[test]
fn legacy_json_defaults_spatial_mode_to_auto() {
    let missing_audio =
        Settings::from_json(r#"{"master_volume": 0.5}"#).expect("缺失 audio 应可读");
    assert_eq!(missing_audio.audio.spatial_mode, SpatialAudioMode::Auto);

    let missing_field = Settings::from_json(r#"{"audio": {"music": 0.3, "mute_unfocused": true}}"#)
        .expect("缺失 spatial_mode 应可读");
    assert_eq!(missing_field.audio.spatial_mode, SpatialAudioMode::Auto);
    assert_eq!(missing_field.audio.music, 0.3);
    assert!(missing_field.audio.mute_unfocused);
}

#[test]
fn all_spatial_modes_round_trip_and_unknown_falls_back_to_auto() {
    let expected_keys = [
        (SpatialAudioMode::Auto, "auto"),
        (SpatialAudioMode::Binaural, "binaural"),
        (SpatialAudioMode::Surround, "surround"),
        (SpatialAudioMode::Stereo, "stereo"),
    ];
    assert_eq!(SpatialAudioMode::ALL.len(), expected_keys.len());

    for (mode, key) in expected_keys {
        assert_eq!(mode.key(), key);
        assert_eq!(SpatialAudioMode::from_key(key), Some(mode));

        let mut s = Settings::default();
        s.audio.spatial_mode = mode;
        let json = s.to_json();
        let value: serde_json::Value = serde_json::from_str(&json).expect("输出应为合法 JSON");
        assert_eq!(value["audio"]["spatial_mode"], key);

        let restored = Settings::from_json(&json).expect("序列化结果应可回读");
        assert_eq!(restored.audio.spatial_mode, mode);
    }

    assert_eq!(SpatialAudioMode::from_key("unknown"), None);
    let fallback =
        Settings::from_json(r#"{"audio": {"spatial_mode": "unsupported_layout", "ui": 0.6}}"#)
            .expect("未知模式字符串应回退为 Auto");
    assert_eq!(fallback.audio.spatial_mode, SpatialAudioMode::Auto);
    assert_eq!(fallback.audio.ui, 0.6);
}

#[test]
fn toggle_cycles_modes_and_exposes_localized_labels() {
    assert!(Settings::is_toggle(Field::SpatialAudio));
    let mut s = Settings::default();
    assert_eq!(s.audio.spatial_mode, SpatialAudioMode::Auto);

    let mut seen_texts = HashSet::new();
    let expected_order = [
        SpatialAudioMode::Binaural,
        SpatialAudioMode::Surround,
        SpatialAudioMode::Stereo,
        SpatialAudioMode::Auto,
    ];
    for expected in expected_order {
        let before = s.fraction(Field::SpatialAudio);
        assert!((0.0..=1.0).contains(&before));

        let text = s.value_text(Field::SpatialAudio);
        assert!(!text.is_empty(), "显示文本不应为空");
        assert!(!text.contains("settings."), "不应暴露原始键名：{text}");
        seen_texts.insert(text);

        s.toggle(Field::SpatialAudio);
        assert_eq!(s.audio.spatial_mode, expected);
    }
    assert_eq!(seen_texts.len(), 4, "四个模式应有不同显示文本");

    // 确认 set_fraction 对开关项无副作用。
    s.set_fraction(Field::SpatialAudio, 1.0);
    assert_eq!(s.audio.spatial_mode, SpatialAudioMode::Auto);
}

#[test]
fn settings_page_audio_tab_displays_and_cycles_spatial_audio() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let data = mw_ui::Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut ui = Ui::new((800.0, 600.0), Settings::default());

    ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);

    let find = |dl: &DrawList, label: &str| -> (f32, f32) {
        dl.cmds
            .iter()
            .rev()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("缺少文本：{label}"))
    };
    let click = |ui: &mut Ui, p: &mut PlayerInv, x: f32, y: f32| -> Vec<UiAction> {
        ui.event(&UiEvent::Move { x, y }, &data, p, None);
        let a = ui.event(
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
            &data,
            p,
            None,
        );
        ui.event(
            &UiEvent::Release {
                button: Button::Left,
            },
            &data,
            p,
            None,
        );
        a
    };

    // 底部按键提示里也有“设置”二字，要点的是菜单按钮，取先画的那一个。
    let (sx, sy) = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == "设置" => Some((*x, *y)),
            _ => None,
        })
        .expect("暂停菜单里的设置按钮");
    click(&mut ui, &mut player, sx, sy + 8.0);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);

    let (tx, ty) = find(&list, "声音");
    click(&mut ui, &mut player, tx, ty + 8.0);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);

    let (fx, fy) = find(&list, "空间音效");
    assert!(
        fx > tx || fy > ty,
        "空间音效控件应位于页签侧栏右侧或顶部页签下方内容区"
    );

    for expected in [
        SpatialAudioMode::Binaural,
        SpatialAudioMode::Surround,
        SpatialAudioMode::Stereo,
        SpatialAudioMode::Auto,
    ] {
        let actions = click(&mut ui, &mut player, fx + 10.0, fy + 8.0);
        assert!(matches!(
            actions.as_slice(),
            [UiAction::SettingsChanged(s)] if s.audio.spatial_mode == expected
        ));
        assert_eq!(ui.settings.audio.spatial_mode, expected);
    }
}
