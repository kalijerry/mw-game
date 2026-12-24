//! 场景手柄集成测试：切场景抑制按住与扳机、手柄改键页按场景分页与单场景重置。

use mw_ui::keybinds::accessibility::Accessibility;
use mw_ui::keybinds::gamepad::{PadBinds, PadButton, PadConsoleAction, PadScene};
use mw_ui::keybinds::pad_adapter::{PadAdapter, PadState};
use mw_ui::pad_binds_page::PadBindsPage;
use mw_ui::{Action, DrawCmd, DrawList, Settings};

fn held_state(button: PadButton) -> PadState {
    let mut s = PadState {
        connected: true,
        ..PadState::default()
    };
    s.set_button(button, true);
    s
}

#[test]
fn scene_switch_suppresses_held_buttons_and_triggers_until_released() {
    let mut adapter = PadAdapter::new().with_hysteresis(0.08);
    let cfg = Accessibility::default();
    let binds = PadBinds::default_binds();

    // 步行时按住 South 与右扳机。
    let mut raw = held_state(PadButton::South);
    raw.right_trigger = 0.8;
    let f1 = adapter.update(&raw, &cfg, 0.016);
    assert!(f1.action_pressed_in(&binds, PadScene::Walk, Action::Jump));
    assert!(f1.action_held_in(&binds, PadScene::Walk, Action::Attack));

    // 切到指挥台时仍按住：必须全部抑制，不得误触发标记或产生假松开。
    assert!(adapter.set_scene(PadScene::Console));
    assert!(!adapter.set_scene(PadScene::Console));
    let f2 = adapter.update(&raw, &cfg, 0.016);
    assert!(f2.pressed.is_empty());
    assert!(f2.held.is_empty());
    assert!(f2.released.is_empty());
    assert!(!f2.console_pressed(&binds, PadConsoleAction::Select));

    // 只松开 South：右扳机仍被抑制，South 解除抑制但无假松开事件。
    raw.set_button(PadButton::South, false);
    let f3 = adapter.update(&raw, &cfg, 0.016);
    assert!(f3.released.is_empty());
    assert!(f3.held.is_empty());

    // 再次按下 South：在指挥台正常触发标记。
    raw.set_button(PadButton::South, true);
    let f4 = adapter.update(&raw, &cfg, 0.016);
    assert!(f4.console_pressed(&binds, PadConsoleAction::Select));
    assert!(f4.console_held(&binds, PadConsoleAction::Select));
    assert!(!f4.held.contains(&PadButton::RightTrigger));

    // 松开右扳机后再压下：恢复正常。
    raw.right_trigger = 0.0;
    adapter.update(&raw, &cfg, 0.016);
    raw.right_trigger = 0.8;
    let f5 = adapter.update(&raw, &cfg, 0.016);
    assert!(f5.pressed.contains(&PadButton::RightTrigger));
}

#[test]
fn pad_binds_page_switches_scene_tabs_rebinds_and_resets_only_current_scene() {
    let mut page = PadBindsPage::default();
    let mut s = Settings::default();
    assert_eq!(page.scene(), PadScene::Walk);

    // 切到指挥台页签（第 4 页），把 Dig 改到北面键。
    page.prev_group();
    assert_eq!(page.scene(), PadScene::Console);
    page.listening = Some(3); // Dig
    page.bind(PadButton::North, &mut s);
    assert_eq!(
        s.pad_binds.console_button(PadConsoleAction::Dig),
        Some(PadButton::North)
    );
    assert_eq!(
        s.pad_binds.console_button(PadConsoleAction::Fill),
        Some(PadButton::West)
    );
    assert_eq!(
        s.pad_binds.button_of_in(PadScene::Walk, Action::Inventory),
        Some(PadButton::North)
    );

    // 绘制指挥台页应显示指挥台标题且无跨场景冲突红框。
    let mut list = DrawList::default();
    page.draw((1280.0, 800.0), (0.0, 0.0), &s, &mut list);
    assert!(list.cmds.iter().any(|c| matches!(
        c,
        DrawCmd::Text { text, .. } if text == "手柄按键 · 指挥台"
    )));
    let danger = mw_ui::skin::Look::Dark.tokens().func_danger.fg;
    assert!(
        !list.cmds.iter().any(|c| matches!(
            c,
            DrawCmd::FrameRounded { color, .. } if *color == danger
        )),
        "跨场景同键不应标红"
    );

    // 切到载具页签，修改下车键并仅重置载具页：指挥台改动应保留。
    page.prev_group();
    assert_eq!(page.scene(), PadScene::Vehicle);
    page.listening = Some(2); // Leave
    page.bind(PadButton::North, &mut s);
    page.focus = Some(3 + 1); // 恢复默认按钮
    page.confirm(&mut s);
    assert_eq!(
        s.pad_binds.button_of_in(PadScene::Vehicle, Action::Sneak),
        Some(PadButton::East)
    );
    assert_eq!(
        s.pad_binds.console_button(PadConsoleAction::Dig),
        Some(PadButton::North)
    );
}
