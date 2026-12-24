//! 从 `audio_settings` 拆出：`settings_page_audio_tab_exposes_six_channels_and_mute_unfocused`。

#[test]
fn settings_page_audio_tab_exposes_six_channels_and_mute_unfocused() {
    use mw_items::PlayerInv;
    use mw_ui::settings::Field;
    use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, Ui, UiAction, UiEvent};

    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let data = mw_ui::Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let size = (800.0, 600.0);
    let mut ui = Ui::new(size, Settings::default());

    ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);
    assert!(ui.pauses_game());

    let find = |dl: &DrawList, label: &str| -> (f32, f32) {
        dl.cmds
            .iter()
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

    let (sx, sy) = find(&list, "设置");
    click(&mut ui, &mut player, sx, sy + 8.0);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);

    let (tx, ty) = find(&list, "声音");
    click(&mut ui, &mut player, tx, ty + 8.0);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);

    for expected in [
        "总音量",
        "失焦静音",
        "音乐",
        "环境音",
        "方块",
        "移动",
        "生物",
        "界面",
    ] {
        let (cx, cy) = list
            .cmds
            .iter()
            .rev()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == expected => Some((*x, *y)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("缺少文本：{expected}"));
        assert!(
            cx > tx || cy > ty,
            "{expected} 应位于页签侧栏右侧或顶部页签下方内容区"
        );
    }

    assert!(Settings::is_toggle(Field::MuteUnfocused));
    let (mx, my) = find(&list, "失焦静音");
    let actions = click(&mut ui, &mut player, mx + 10.0, my + 8.0);
    assert!(matches!(
        actions.as_slice(),
        [UiAction::SettingsChanged(s)] if s.audio.mute_unfocused
    ));
    assert!(ui.settings.audio.mute_unfocused);

    // 拖动音乐滑条到最左侧（0%）
    let (music_x, music_y) = find(&list, "音乐");
    let actions = click(&mut ui, &mut player, music_x + 2.0, music_y + 18.0);
    assert!(matches!(actions.as_slice(), [UiAction::SettingsChanged(_)]));
    assert!(ui.settings.audio.music <= 0.1);
}
