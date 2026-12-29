//! 路标分组按键切换与聊天分享（含隐私确认与接收脱敏）的无头测试。

use super::tests::{frame, hud_for};
use super::wp_ui::{WpAct, WpDraft};
use super::Overlay;
use winit::keyboard::KeyCode as K;

const SCREEN: (f32, f32) = (1280., 800.);

#[test]
fn group_creation_filtering_and_semicolon_cycling_work() {
    let mut o = Overlay::new(None);
    let info = hud_for(glam::DVec3::new(0.0, 64.0, 0.0), None, None);
    let main = o.waypoints.dim().to_owned();

    // 无分组时按 ; 保持全部并给出提示。
    o.waypoints.add("主城", [0, 64, 0]).unwrap();
    o.key(K::Semicolon, None, false, true);
    assert_eq!(o.map.group_filter, None);
    assert!(o.apply_wp_ui(SCREEN, &info).note.is_some());

    // 新建带分组路标并批量设分组。
    o.wp_ui.acts.borrow_mut().push(WpAct::Create(WpDraft {
        name: "铁矿".into(),
        pos: [20, 64, 0],
        dim: main.clone(),
        color: 2,
        enabled: true,
        global: true,
        group: "矿洞".into(),
        error: None,
    }));
    o.wp_ui.acts.borrow_mut().push(WpAct::Create(WpDraft {
        name: "堡垒".into(),
        pos: [50, 64, 50],
        dim: main.clone(),
        color: 1,
        enabled: true,
        global: true,
        group: String::new(),
        error: None,
    }));
    o.wp_ui.acts.borrow_mut().push(WpAct::BatchGroup(
        vec![(main.clone(), "堡垒".into())],
        "探索".into(),
    ));
    o.apply_wp_ui(SCREEN, &info);
    assert_eq!(o.waypoints.groups(), ["探索", "矿洞"]);

    // 正向循环：全部 -> 探索 -> 矿洞 -> 未分组 -> 全部。
    o.key_with_shift(K::Semicolon, None, false, true, false);
    assert_eq!(o.map.group_filter.as_deref(), Some("探索"));
    o.key_with_shift(K::Semicolon, None, false, true, false);
    assert_eq!(o.map.group_filter.as_deref(), Some("矿洞"));
    o.key_with_shift(K::Semicolon, None, false, true, false);
    assert_eq!(o.map.group_filter.as_deref(), Some(""));
    o.key_with_shift(K::Semicolon, None, false, true, false);
    assert_eq!(o.map.group_filter, None);

    // 反向循环：全部 -> 未分组。
    o.key_with_shift(K::Semicolon, None, false, true, true);
    assert_eq!(o.map.group_filter.as_deref(), Some(""));

    // 分组过滤生效。
    o.map.group_filter = Some("矿洞".into());
    let marks = o.waypoints.marks();
    let by_name = |n: &str| marks.iter().find(|m| m.name == n).unwrap();
    assert!(o.group_matches(by_name("铁矿")));
    assert!(!o.group_matches(by_name("堡垒")));
    assert!(!o.group_matches(by_name("主城")));

    // 打开管理列表并无头绘制含分组栏。
    let ctx = egui::Context::default();
    o.open_waypoint_list();
    assert!(frame(&o, &ctx) > 0);
}

#[test]
fn share_respects_privacy_confirmation_and_receiver_masks_chat_only() {
    use mw_mod_waypoints::{parse_share, WaypointsSnapshot};

    let mut o = Overlay::new(None);
    let info = hud_for(glam::DVec3::new(0.0, 64.0, 0.0), None, None);
    let snap = WaypointsSnapshot::default().save();
    o.adopt_points(&snap);
    o.net = Some(super::NetHudState::connecting());
    let main = o.waypoints.dim().to_owned();
    o.waypoints.add("秘密基地", [123, 64, -456]).unwrap();
    o.waypoints.set_group("秘密基地", "基地").unwrap();

    // 隐私模式开启：点击分享先进入确认态，不悄悄发消息或伪造坐标。
    o.privacy = true;
    o.wp_ui.acts.borrow_mut().push(WpAct::RequestShare {
        dim: main.clone(),
        name: "秘密基地".into(),
    });
    o.apply_wp_ui(SCREEN, &info);
    assert!(o.take_share_outbox().is_empty());
    assert_eq!(
        o.wp_ui.view.borrow().share_confirm,
        Some((main.clone(), "秘密基地".into()))
    );

    // 确认后发送真实坐标。
    o.wp_ui.acts.borrow_mut().push(WpAct::ConfirmShare {
        dim: main.clone(),
        name: "秘密基地".into(),
    });
    o.apply_wp_ui(SCREEN, &info);
    assert!(o.wp_ui.view.borrow().share_confirm.is_none());
    let sent = o.take_share_outbox();
    assert_eq!(sent.len(), 1);
    let parsed = parse_share(&sent[0]).expect("valid share line");
    assert_eq!(parsed.pos, [123, 64, -456]);
    assert_eq!(parsed.group, "基地");

    // 接收方开启隐私模式：聊天行遮罩坐标，但收件箱保留真实坐标并可一键添加。
    let line = o.format_shared_chat_line(7, &parsed);
    assert!(!line.contains("123") && !line.contains("-456"));
    assert!(line.contains("•••"));
    o.receive_shared_waypoint(7, parsed);
    assert_eq!(o.wp_ui.shared_inbox.len(), 1);
    o.waypoints.remove("秘密基地");
    o.wp_ui.acts.borrow_mut().push(WpAct::AcceptShared(0));
    o.apply_wp_ui(SCREEN, &info);
    assert!(o.wp_ui.shared_inbox.is_empty());
    let added = o.waypoints.find("秘密基地").expect("accepted waypoint");
    assert_eq!(added.pos, [123, 64, -456]);
    assert_eq!(
        o.waypoints
            .marks()
            .into_iter()
            .find(|m| m.name == "秘密基地")
            .unwrap()
            .group,
        "基地"
    );
}

#[test]
fn chat_calls_players_by_name_and_falls_back_to_the_number() {
    let mut o = Overlay::new(None);
    o.set_net_roster(1, vec![(7, "阿一".into()), (8, String::new())]);
    assert_eq!(o.player_name(7), "阿一");
    assert!(o.player_name(8).ends_with("#8"));
    assert!(o.player_name(9).ends_with("#9"));
}
