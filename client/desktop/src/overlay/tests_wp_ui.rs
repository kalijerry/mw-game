//! 路标 B 键新建弹窗与 U 键管理列表的无头测试：快捷键、输入防护、批量编辑、跨维度与绘制。

use super::tests::{frame, hud_for};
use super::wp_ui::{WpAct, WpDraft, WpPanel, WpPending};
use super::Overlay;
use winit::keyboard::KeyCode as K;

const SCREEN: (f32, f32) = (1280., 800.);

#[test]
fn b_and_u_open_create_and_list_without_breaking_f3_hitbox() {
    let mut o = Overlay::new(None);
    let info = hud_for(glam::DVec3::new(10.7, 64.2, -3.4), None, None);

    // 步行中按 B -> 在玩家脚下弹出新建框，按 Esc 关闭。
    o.key(K::KeyB, None, false, true);
    assert_eq!(o.wp_ui.pending, Some(WpPending::CreateAtPlayer));
    o.apply_wp_ui(SCREEN, &info);
    assert!(o.wp_ui.is_open() && o.wp_ui_typing() && o.captures());
    assert!(o.focus(false).owned_by("waypoints"));
    match &o.wp_ui.view.borrow().panel {
        WpPanel::Create(d) => assert_eq!(d.pos, [10, 64, -4]),
        other => panic!("expected Create dialog, got {other:?}"),
    }
    // 输入期间按 M/U/空格不关掉弹窗。
    o.key(K::KeyU, Some("u"), false, true);
    o.key(K::KeyM, Some("m"), false, true);
    assert!(o.wp_ui.is_open());
    o.key(K::Escape, None, false, true);
    assert!(!o.wp_ui.is_open() && o.take_swallow());

    // 地图里按 B -> 在地图中心建路标。
    o.map.open_at_player();
    o.map.pan = (20.0, -10.0);
    o.key(K::KeyB, None, false, true);
    assert_eq!(o.wp_ui.pending, Some(WpPending::CreateAtMapCenter));
    o.apply_wp_ui(SCREEN, &info);
    match &o.wp_ui.view.borrow().panel {
        WpPanel::Create(d) => assert_eq!((d.pos[0], d.pos[2]), (30, -14)),
        other => panic!("expected Create dialog, got {other:?}"),
    }
    o.close_wp_ui();

    // 地图里按 U 打开管理列表，再按 U 关闭。
    o.key(K::KeyU, None, false, true);
    assert!(matches!(o.wp_ui.view.borrow().panel, WpPanel::List));
    o.key(K::KeyU, None, false, true);
    assert!(!o.wp_ui.is_open());

    // F3+B 走场景分发调用 debug_combo，切换碰撞盒且不触发新建路标。
    o.map.open = false;
    o.key(K::F3, None, false, true);
    assert!(o.f3_held());
    o.debug_combo(mw_ui::keybinds::DebugCombo::Hitbox);
    o.key_up(K::F3);
    assert!(o.show_hitbox && o.wp_ui.pending.is_none());
}

#[test]
fn create_batch_edit_cross_dim_and_draw_work_end_to_end() {
    let mut o = Overlay::new(None);
    let info = hud_for(glam::DVec3::new(0.0, 64.0, 0.0), None, None);
    let main = o.waypoints.dim().to_owned();
    o.waypoints
        .add_with("base-nether", "堡垒", [5, 70, 5], 1, true)
        .unwrap();

    // 通过新建动作创建带颜色的路标（默认隐藏）。
    o.wp_ui.acts.borrow_mut().push(WpAct::Create(WpDraft {
        name: "基地".into(),
        pos: [12, 64, -8],
        dim: main.clone(),
        color: 3,
        enabled: false,
        global: true,
        group: String::new(),
        error: None,
    }));
    o.apply_wp_ui(SCREEN, &info);
    let all = o.waypoints.all_marks();
    assert_eq!(all.len(), 2);
    let home = all.iter().find(|d| d.mark.name == "基地").unwrap();
    assert_eq!((home.mark.color, home.mark.enabled), (3, false));

    // 批量显示 + 批量换色（跨维度）。
    let both = vec![
        (main.clone(), "基地".into()),
        ("base-nether".into(), "堡垒".into()),
    ];
    o.wp_ui
        .acts
        .borrow_mut()
        .push(WpAct::BatchEnable(both.clone(), true));
    o.wp_ui
        .acts
        .borrow_mut()
        .push(WpAct::BatchColor(both.clone(), 5));
    o.apply_wp_ui(SCREEN, &info);
    for d in o.waypoints.all_marks() {
        assert_eq!((d.mark.enabled, d.mark.color), (true, 5));
    }

    // 跨维度隐藏与改名。
    o.wp_ui.acts.borrow_mut().push(WpAct::ToggleEnable {
        dim: "base-nether".into(),
        name: "堡垒".into(),
        on: false,
    });
    o.wp_ui.acts.borrow_mut().push(WpAct::Rename {
        dim: "base-nether".into(),
        old: "堡垒".into(),
        new: "要塞".into(),
    });
    o.apply_wp_ui(SCREEN, &info);
    let nether = o
        .waypoints
        .all_marks()
        .into_iter()
        .find(|d| d.dim == "base-nether")
        .unwrap();
    assert_eq!(
        (nether.mark.name.as_str(), nether.mark.enabled),
        ("要塞", false)
    );

    // 两种面板都能无头绘制且记录矩形。
    let ctx = egui::Context::default();
    o.open_waypoint_list();
    assert!(frame(&o, &ctx) > 0 && o.wp_ui.rect.get().is_some());
    o.open_waypoint_create_at([1, 2, 3], main.clone(), true);
    assert!(frame(&o, &ctx) > 0 && o.wp_ui.rect.get().is_some());
    assert!(o.wp_ui_back());
    assert!(matches!(o.wp_ui.view.borrow().panel, WpPanel::List));

    // 定位同维度路标会收起列表并打开大地图。
    o.wp_ui.acts.borrow_mut().push(WpAct::Focus {
        dim: main,
        pos: [12, 64, -8],
    });
    o.apply_wp_ui(SCREEN, &info);
    assert!(!o.wp_ui.is_open() && o.map.open);

    // 批量删除。
    o.wp_ui
        .acts
        .borrow_mut()
        .push(WpAct::Delete(vec![("base-nether".into(), "要塞".into())]));
    o.apply_wp_ui(SCREEN, &info);
    assert_eq!(o.waypoints.all_marks().len(), 1);
}

#[test]
fn local_and_global_scope_culling_and_batch_toggle_work() {
    let mut o = Overlay::new(None);
    let info = hud_for(glam::DVec3::new(0.0, 64.0, 0.0), None, None);
    let main = o.waypoints.dim().to_owned();
    // 设置视距为 4 区块（64 格）。
    o.apply_settings(&mw_ui::Settings {
        render_distance: 4,
        ..mw_ui::Settings::default()
    });
    assert_eq!(o.render_distance_chunks, 4);

    // 100 格外的局部路标应被裁剪，全局路标始终可见。
    o.waypoints.add("远局部", [100, 64, 0]).unwrap();
    o.waypoints.add("近局部", [30, 64, 0]).unwrap();
    o.waypoints.add("远全局", [500, 64, 0]).unwrap();
    o.wp_ui.acts.borrow_mut().push(WpAct::BatchGlobal(
        vec![
            (main.clone(), "远局部".into()),
            (main.clone(), "近局部".into()),
        ],
        false,
    ));
    o.apply_wp_ui(SCREEN, &info);

    let marks = o.waypoints.marks();
    let by_name = |n: &str| marks.iter().find(|m| m.name == n).unwrap();
    assert!(!o.in_scope_range(by_name("远局部"), (0.0, 0.0)));
    assert!(o.in_scope_range(by_name("近局部"), (0.0, 0.0)));
    assert!(o.in_scope_range(by_name("远全局"), (0.0, 0.0)));

    // 切回全局后立即重新可见。
    o.wp_ui.acts.borrow_mut().push(WpAct::ToggleGlobal {
        dim: main,
        name: "远局部".into(),
        global: true,
    });
    o.apply_wp_ui(SCREEN, &info);
    let marks = o.waypoints.marks();
    assert!(o.in_scope_range(
        marks.iter().find(|m| m.name == "远局部").unwrap(),
        (0.0, 0.0)
    ));

    // 死亡历史开关请求只消费一次。
    o.wp_ui.death_history_toggle.set(true);
    assert!(o.take_death_history_toggle());
    assert!(!o.take_death_history_toggle());
}

#[test]
fn death_style_and_history_setting_convert_old_deaths_to_normal_marks() {
    use mw_play::{DamageSource, Death};
    let mut o = Overlay::new(None);
    o.apply_settings(&mw_ui::Settings {
        keep_death_history: true,
        ..mw_ui::Settings::default()
    });
    assert!(o.keep_death_history);
    for i in 0..4 {
        o.on_death(&Death {
            at: glam::DVec3::new(f64::from(i * 10), 64.0, 0.0),
            source: DamageSource::Fall,
            relic: None,
        });
    }
    let marks = o.waypoints.marks();
    assert_eq!(marks.len(), 4);
    assert!(marks[..3].iter().all(|m| !m.death));
    assert!(marks[3].death && marks[3].global);

    // 死亡点与普通路标在地图上均能无头绘制（含专用死亡标记）。
    let ctx = egui::Context::default();
    o.map.open_at_player();
    assert!(frame(&o, &ctx) > 0);
}

#[test]
fn remote_mode_syncs_death_history_and_skips_local_death_mutation() {
    use mw_mod_waypoints::WaypointsSnapshot;
    use mw_play::{DamageSource, Death};

    let mut o = Overlay::new(None);
    let snap = WaypointsSnapshot::default().save();
    o.adopt_points(&snap);
    assert!(o.waypoints.is_remote());

    // 首次同步与切换开关都会排队指令，未变化时不重复发送。
    o.waypoints.queue_death_history(false);
    assert_eq!(o.waypoints.take_outbox(), ["/waypoint death_history 0"]);
    o.waypoints.queue_death_history(false);
    assert!(o.waypoints.take_outbox().is_empty());
    o.waypoints.queue_death_history(true);
    assert_eq!(o.waypoints.take_outbox(), ["/waypoint death_history 1"]);

    // 延迟读数反复报告“已连接”，只发一次。
    o.waypoints.set_connected(true);
    o.waypoints.queue_death_history(true);
    assert_eq!(o.waypoints.take_outbox(), ["/waypoint death_history 1"]);
    o.waypoints.set_connected(true);
    o.waypoints.queue_death_history(true);
    assert!(o.waypoints.take_outbox().is_empty());

    // 断线重连后再次同步。
    o.waypoints.set_connected(false);
    o.waypoints.set_connected(true);
    o.waypoints.queue_death_history(true);
    assert_eq!(o.waypoints.take_outbox(), ["/waypoint death_history 1"]);

    // 远端模式下客户端死亡不直接改写本地路标快照，等待服务端下发权威快照。
    o.on_death(&Death {
        at: glam::DVec3::new(10.0, 64.0, 20.0),
        source: DamageSource::Fall,
        relic: None,
    });
    assert!(o.waypoints.marks().is_empty());
    assert!(o.death_cause.is_some());
}
