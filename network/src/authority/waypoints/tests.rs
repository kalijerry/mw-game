use super::*;
use mw_runtime::MemoryStore;
use mw_session::PlayerId;

fn server() -> WaypointsServer {
    open(&mut MemoryStore::default()).unwrap().unwrap()
}

const MAIN: &str = "base:overworld";

#[test]
fn add_uses_the_authoritative_position_and_dimension() {
    let mut w = server();
    let (msg, changed) = w
        .run((7, "base:nether", Some([10.7, 64.0, -0.5])), "add 我的 家")
        .unwrap();
    // 向下取整：10.7 到 10，-0.5 到 -1。
    assert_eq!((msg.as_str(), changed), ("waypoint #1 at 10 64 -1", true));
    assert_eq!(w.state.entries(7, "base:nether")[0].wp.name, "我的 家");
    assert!(w.state.entries(7, MAIN).is_empty());
    assert!(w.run((7, MAIN, None), "add 无位置").is_err());
}

#[test]
fn list_and_remove_only_touch_the_callers_own_waypoints_in_this_dimension() {
    let mut w = server();
    w.run((1, MAIN, Some([0.0, 5.0, 0.0])), "add 甲").unwrap();
    w.run((2, MAIN, Some([9.0, 5.0, 9.0])), "add 乙").unwrap();
    w.run((1, MAIN, None), "beam 1 0").unwrap();
    let (list, changed) = w.run((1, MAIN, None), "list").unwrap();
    assert_eq!((list.as_str(), changed), ("#1 甲 0 5 0", false));
    assert!(w.run((1, MAIN, None), "remove 乙").is_err(), "别人的不能删");
    assert!(
        w.run((1, "base:nether", None), "remove 甲").is_err(),
        "别的维度没有"
    );
    w.run((1, MAIN, None), "remove 甲").unwrap();
    assert!(w.state.entries(1, MAIN).is_empty());
    assert_eq!(w.state.entries(2, MAIN).len(), 1);
}

#[test]
fn shared_lists_teammates_team_visible_waypoints_only() {
    let mut w = server();
    w.run((1, MAIN, Some([1.0, 2.0, 3.0])), "add 公共").unwrap();
    w.run((1, MAIN, Some([4.0, 5.0, 6.0])), "add 私人").unwrap();
    w.run((1, MAIN, None), "team 1 1").unwrap();
    let (list, _) = w.run((1, MAIN, None), "shared").unwrap();
    assert_eq!(list, "player 1 #1 公共 1 2 3 beam team");
    // 没装队伍域时别的玩家不是队友。
    assert_eq!(w.run((2, MAIN, None), "shared").unwrap().0, "");
}

#[test]
fn deaths_are_recorded_by_the_server_and_the_state_survives_a_reopen() {
    let mut w = server();
    for i in 0..4 {
        w.record_death(3, MAIN, [i as f32, 70.5, 0.0]);
    }
    let names: Vec<_> = w
        .state
        .entries(3, MAIN)
        .iter()
        .map(|e| e.wp.name.clone())
        .collect();
    assert_eq!(names, ["死亡点 2", "死亡点 3", "死亡点 4"]);
    assert_eq!(w.rev, 4);
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let back = open(&mut store).unwrap().unwrap();
    assert_eq!(back.state.entries(3, MAIN)[2].wp.pos, (3, 70, 0));
}

#[test]
fn unreadable_state_refuses_to_open_and_long_lists_fit_a_receipt() {
    let mut store = MemoryStore::default();
    store.write_state(STATE_DOMAIN, &[1, 2]).unwrap();
    assert!(open(&mut store).is_err());
    let lines: Vec<String> = (0..60)
        .map(|i| format!("#{i} 路标名称很长很长 100 64 100"))
        .collect();
    let text = fit(lines);
    assert!(text.len() <= MESSAGE_MAX + 12 && text.contains("\n... +"));
}

#[test]
fn the_command_line_is_checked_before_it_reaches_the_domain() {
    use crate::authority::grants::{AuthorityGrants, CommandPerm};
    use crate::authority::srv_cmd::ServerCommand;
    let cmd = ServerCommand::parse("/waypoint add 我的 家").unwrap();
    assert_eq!(cmd, ServerCommand::Waypoint("add 我的 家".into()));
    assert_eq!(cmd.required_perm(), CommandPerm::Waypoint);
    assert!(ServerCommand::parse("/waypoint").is_err());
    assert!(
        ServerCommand::parse("/waypoint death 1 2 3").is_err(),
        "死亡点只由服务端记"
    );
    assert!(ServerCommand::parse("/waypoint home 1 2 3").is_err());
    assert!(ServerCommand::parse(&format!("/waypoint add {}", "x".repeat(200))).is_err());
    assert!(AuthorityGrants::new().has_command(PlayerId(9), CommandPerm::Waypoint));
}

#[test]
fn web_marks_are_each_players_enabled_main_world_waypoints() {
    let mut w = server();
    w.run((1, MAIN, Some([1.0, 2.0, 3.0])), "add 甲").unwrap();
    w.run((1, "base:nether", Some([4.0, 5.0, 6.0])), "add 下界")
        .unwrap();
    w.run((2, MAIN, Some([7.0, 8.0, 9.0])), "add 乙").unwrap();
    let marks = w.web_marks();
    assert_eq!(marks[&1], [("甲".to_owned(), 1, 3)]);
    assert_eq!(marks[&2], [("乙".to_owned(), 7, 9)]);
}

#[test]
fn cross_dimension_commands_accept_slug_and_reject_add_spoofing() {
    use crate::authority::srv_cmd::ServerCommand;
    let mut w = server();
    w.run((1, "base:nether", Some([4.0, 60.0, 8.0])), "add 堡垒")
        .unwrap();
    let cmd = ServerCommand::parse("/waypoint @base-nether enable_name 0 堡垒").unwrap();
    assert_eq!(
        cmd,
        ServerCommand::Waypoint("@base-nether enable_name 0 堡垒".into())
    );
    w.run((1, MAIN, None), "@base-nether enable_name 0 堡垒")
        .unwrap();
    assert!(!w.state.entries(1, "base:nether")[0].meta.enabled);
    w.run((1, MAIN, None), "@base-nether color_name 3 堡垒")
        .unwrap();
    assert_eq!(w.state.entries(1, "base:nether")[0].meta.color.index(), 3);
    assert!(ServerCommand::parse("/waypoint @base-nether add 假").is_err());
    assert!(w
        .run((1, MAIN, Some([0.0, 64.0, 0.0])), "@base-nether add 假")
        .is_err());
    assert!(ServerCommand::parse("/waypoint @BAD/DIM enable_name 0 x").is_err());
    w.run((1, MAIN, None), "@base-nether remove 堡垒").unwrap();
    assert!(w.state.entries(1, "base:nether").is_empty());
}

#[test]
fn global_scope_commands_round_trip_cross_dimension() {
    use crate::authority::srv_cmd::ServerCommand;
    let mut w = server();
    w.run((1, "base:nether", Some([4.0, 60.0, 8.0])), "add 堡垒")
        .unwrap();
    let cmd = ServerCommand::parse("/waypoint @base-nether global_name 0 堡垒").unwrap();
    assert_eq!(
        cmd,
        ServerCommand::Waypoint("@base-nether global_name 0 堡垒".into())
    );
    w.run((1, MAIN, None), "@base-nether global_name 0 堡垒")
        .unwrap();
    assert!(!w.state.entries(1, "base:nether")[0].meta.global);
    let book = w.book_of(1, None);
    let back = WaypointsSnapshot::open(Some(&book)).unwrap();
    assert!(!back.entries(1, "base-nether")[0].meta.global);
    w.run((1, MAIN, None), "@base-nether global_name 1 堡垒")
        .unwrap();
    assert!(w.state.entries(1, "base:nether")[0].meta.global);
}

#[test]
fn death_history_preference_and_adopt_remote_round_trip() {
    use crate::authority::srv_cmd::ServerCommand;
    use mw_mod_waypoints::PlayerView;

    let mut w = server();
    // 默认关闭保留历史：4 次死亡保留 3 条，旧死亡点转为普通路标，最新一条为死亡点。
    for i in 0..4 {
        w.record_death(1, MAIN, [i as f32, 64.0, 0.0]);
    }
    let book = w.book_of(1, None);
    let mut view = PlayerView::new(1, "base-overworld", false);
    view.adopt_remote(&book).unwrap();
    let marks = view.marks();
    let summary: Vec<_> = marks.iter().map(|m| (m.name.as_str(), m.death)).collect();
    assert_eq!(
        summary,
        [("死亡点 2", false), ("死亡点 3", false), ("死亡点 4", true)]
    );

    // 校验命令行解析与隔离性（非法参数/跨维度均拒绝，不影响其他玩家）。
    assert_eq!(
        ServerCommand::parse("/waypoint death_history 1").unwrap(),
        ServerCommand::Waypoint("death_history 1".into())
    );
    assert!(w
        .run((1, MAIN, None), "@base-nether death_history 1")
        .is_err());
    assert!(w.run((1, MAIN, None), "death_history 2").is_err());
    let (_, changed) = w.run((1, MAIN, None), "death_history 1").unwrap();
    assert!(!changed);

    // 开启保留历史后：旧死亡点全部转为普通路标并保留；玩家 2 仍保持默认裁剪。
    w.record_death(1, MAIN, [9.0, 64.0, 0.0]);
    let book = w.book_of(1, None);
    view.adopt_remote(&book).unwrap();
    let marks = view.marks();
    let summary: Vec<_> = marks.iter().map(|m| (m.name.as_str(), m.death)).collect();
    assert_eq!(
        summary,
        [
            ("死亡点 2", false),
            ("死亡点 3", false),
            ("死亡点 4", false),
            ("死亡点 5", true),
        ]
    );
    for i in 0..4 {
        w.record_death(2, MAIN, [i as f32, 64.0, 0.0]);
    }
    assert_eq!(w.state.entries(2, MAIN).len(), 3);
}

#[test]
fn group_commands_round_trip_cross_dimension_and_survive_adopt_remote() {
    use crate::authority::srv_cmd::ServerCommand;
    use mw_mod_waypoints::PlayerView;

    let mut w = server();
    w.run((1, "base:nether", Some([4.0, 60.0, 8.0])), "add 堡垒")
        .unwrap();
    let cmd = ServerCommand::parse("/waypoint @base-nether group_name 探索 堡垒").unwrap();
    assert_eq!(
        cmd,
        ServerCommand::Waypoint("@base-nether group_name 探索 堡垒".into())
    );
    w.run((1, MAIN, None), "@base-nether group_name 探索 堡垒")
        .unwrap();
    assert_eq!(w.state.entries(1, "base:nether")[0].meta.group, "探索");

    let book = w.book_of(1, None);
    let mut view = PlayerView::new(1, "base-overworld", false);
    view.adopt_remote(&book).unwrap();
    assert_eq!(view.groups(), ["探索"]);
    assert_eq!(view.all_marks()[0].mark.group, "探索");

    // 清除分组并同步回服务端。
    view.set_group_in("base-nether", "堡垒", "").unwrap();
    let outbox = view.take_outbox();
    assert_eq!(outbox, ["/waypoint @base-nether group_name - 堡垒"]);
    w.run((1, MAIN, None), "@base-nether group_name - 堡垒")
        .unwrap();
    assert!(w.state.entries(1, "base:nether")[0].meta.group.is_empty());

    // 非法分组被拒绝。
    assert!(w
        .run(
            (1, MAIN, None),
            &format!("@base-nether group_name {} 堡垒", "组".repeat(17))
        )
        .is_err());
    assert!(ServerCommand::parse("/waypoint group 1 基地").is_ok());
}
