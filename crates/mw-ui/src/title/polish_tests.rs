//! 标题/世界管理/联机/设置/暂停菜单的视觉升级、窄屏适配、焦点闭环与语义音效单元测试。

use super::manage_types::{WorldEntry, WorldHealthBadge};
use super::{Title, TitleAction};
use crate::draw::{DrawCmd, DrawList};
use crate::input::{Button, Key, UiEvent};
use crate::menu::Menu;
use crate::notice::NoticeLevel;
use crate::settings::Settings;
use crate::skin::Look;
use crate::ui_audio::UiSound;

fn sample_worlds(n: usize) -> Vec<WorldEntry> {
    (0..n)
        .map(|i| WorldEntry {
            slug: format!("world-{i}"),
            display_name: format!("世界 {i}"),
            seed: Some(i as i64),
            light: false,
            health: WorldHealthBadge::Healthy,
            backup_count: 1,
            backups: vec!["b1".into()],
        })
        .collect()
}

#[test]
fn title_click_confirm_and_disabled_emit_expected_sounds_once() {
    let mut t = Title::new((1280.0, 800.0), Settings::default(), false);
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(t.take_sounds().is_empty(), "绘制不得发声");

    let cont = t.row(1);
    t.event(&UiEvent::Move {
        x: cont.x + 4.0,
        y: cont.y + 4.0,
    });
    assert!(t.take_sounds().is_empty(), "悬停不得发声");

    let actions = t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert!(actions.is_empty());
    assert_eq!(t.take_sounds(), vec![UiSound::Denied]);

    t.event(&UiEvent::Release {
        button: Button::Left,
    });
    assert!(t.take_sounds().is_empty(), "释放不得发声");

    t.set_worlds(sample_worlds(1));
    let actions = t.event(&UiEvent::Key(Key::Enter));
    assert_eq!(actions, vec![TitleAction::Continue]);
    assert_eq!(t.take_sounds(), vec![UiSound::Click]);
}

#[test]
fn manage_draw_fits_narrow_viewports_wraps_actions_and_draws_scrollbar() {
    for size in [
        (320.0, 480.0),
        (480.0, 360.0),
        (640.0, 360.0),
        (800.0, 480.0),
    ] {
        let mut t = Title::new(size, Settings::default(), true).with_worlds(sample_worlds(8));
        t.in_manage = true;
        let p = t.manage.panel_rect();
        assert!(
            p.x >= 0.0 && p.right() <= size.0,
            "越界 x: {p:?} / {size:?}"
        );
        assert!(
            p.y >= 0.0 && p.bottom() <= size.1,
            "越界 y: {p:?} / {size:?}"
        );
        // 窄屏下 7 个操作按钮自动折为两行（4+3）且每个宽度足够显示文案。
        let actions = t.manage.action_rects();
        if size.0 < 720.0 {
            assert!(
                actions[4].y > actions[0].y,
                "Compact 下应折为双行: {actions:?}"
            );
        }
        assert!(actions.iter().all(|r| r.w >= 56.0 && r.h >= 28.0));

        let mut list = DrawList {
            look: Look::Light,
            ..Default::default()
        };
        t.draw(&mut list);
        assert!(
            list.cmds.iter().any(|c| match c {
                DrawCmd::Fill { rect, .. } => rect.w == 6.0 && rect.h > 40.0,
                _ => false,
            }),
            "超过可见世界数应绘制滚动条"
        );
    }
}

#[test]
fn manage_delete_modal_defaults_focus_to_cancel_and_supports_full_keyboard_loop() {
    let mut t =
        Title::new((1280.0, 800.0), Settings::default(), true).with_worlds(sample_worlds(2));
    t.in_manage = true;
    // 用 Tab 走完整焦点链到 Delete 按钮（List -> Prev -> Next -> 0..6）。
    for _ in 0..9 {
        t.event(&UiEvent::Key(Key::Tab));
    }
    let actions = t.event(&UiEvent::Key(Key::Enter));
    assert!(actions.is_empty(), "点删除应先弹出危险模态确认框");
    // 危险模态框默认焦点在“取消”，直接回车不会误删且保持弹窗可见。
    let actions = t.event(&UiEvent::Key(Key::Enter));
    assert!(actions.is_empty(), "默认焦点在取消，回车不得误删");
    // 右键切到确认再回车才产出 DeleteWorld。
    t.event(&UiEvent::Key(Key::Right));
    let actions = t.event(&UiEvent::Key(Key::Enter));
    assert!(matches!(
        actions.as_slice(),
        [TitleAction::DeleteWorld { .. }]
    ));
}

#[test]
fn title_renders_semantic_toasts_and_fits_four_target_viewports() {
    for size in [
        (1280.0, 800.0),
        (960.0, 540.0),
        (844.0, 390.0),
        (640.0, 360.0),
    ] {
        let mut t = Title::new(size, Settings::default(), true).with_worlds(sample_worlds(2));
        t.set_build_info("v0.1 · wgpu");
        t.push_toast("测试错误提示", NoticeLevel::Error);
        t.event(&UiEvent::Tick { dt: 0.1 });
        let mut list = DrawList::default();
        t.draw(&mut list);
        assert!(list
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "测试错误提示")));
        for i in 0..super::ITEMS.len() {
            let r = t.row(i);
            assert!(
                r.x >= 0.0 && r.right() <= size.0,
                "主菜单按钮越界 x: {r:?} / {size:?}"
            );
            assert!(
                r.y >= 0.0 && r.bottom() <= size.1,
                "主菜单按钮越界 y: {r:?} / {size:?}"
            );
        }
    }
}

#[test]
fn menu_hides_keycap_hint_on_narrow_viewport_and_shows_on_wide() {
    let mut narrow = Menu::new((420.0, 640.0), Settings::default());
    let mut out_narrow = DrawList::default();
    narrow.draw(&mut out_narrow);
    assert!(
        !out_narrow
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "Esc")),
        "窄屏应隐藏底部功能键帽提示"
    );

    let wide = Menu::new((960.0, 640.0), Settings::default());
    let mut out_wide = DrawList::default();
    wide.draw(&mut out_wide);
    assert!(
        out_wide
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "Esc")),
        "宽屏应显示底部图形键帽提示"
    );

    let actions = narrow.event(&UiEvent::Key(Key::Escape));
    assert_eq!(actions, vec![crate::UiAction::Closed]);
    assert_eq!(narrow.take_sounds(), vec![UiSound::Back]);
}

#[test]
fn scanning_worlds_never_looks_empty_or_opens_a_stale_save() {
    let mut title =
        Title::new((1280., 800.), Settings::default(), true).with_worlds(sample_worlds(2));
    title.set_selected_world("world-1");
    assert_eq!(title.begin_world_scan().as_deref(), Some("world-1"));
    assert!(title.recent_world().is_none());
    assert!(title.event(&UiEvent::Key(Key::Enter)).is_empty());
    assert!(!title.in_create);
    assert!(title.activate(Some(1)).is_empty());
    for manage in [true, false] {
        title.in_manage = manage;
        let mut list = DrawList::default();
        title.draw(&mut list);
        let has = |key| {
            let label = crate::i18n::tr(key);
            list.cmds
                .iter()
                .any(|cmd| matches!(cmd, DrawCmd::Text { text, .. } if text.contains(&label)))
        };
        assert!(has("ui.title.reading_worlds"));
        assert!(!has("ui.manage.empty") && !has("ui.title.no_world_hint"));
    }
    title.world_scan_failed();
    assert!(!title.enabled(1));
    title.set_worlds(sample_worlds(1));
    assert_eq!(title.activate(Some(1)), vec![TitleAction::Continue]);
    title.set_worlds(Vec::new());
    assert!(!title.enabled(1));
    assert!(title.manage.list_ready());
}
