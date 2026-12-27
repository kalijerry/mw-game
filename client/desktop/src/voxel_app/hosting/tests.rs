//! 存档标记怎样决定用哪种单机，以及新建、重开的整条路。
use super::*;
use mw_net::{SessionEvent, SessionState};
use mw_stream::StreamConfig;
use std::time::Duration;

fn small() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    }
}

fn budget() -> mw_play::ThreadBudget {
    super::super::pacing::requested_view(&Default::default()).0
}

fn enter(dir: &Path) -> (Hosted, [f64; 3]) {
    let (_game, hosted, _) = open(dir.to_owned(), &Default::default(), small(), budget()).unwrap();
    let start = Instant::now();
    loop {
        for event in hosted.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet, .. } => return (hosted, feet),
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    panic!("进不去：{reason}")
                }
                SessionEvent::HandshakeRejected { mismatch, .. } => panic!("进不去：{mismatch}"),
                SessionEvent::StateChanged(s) => eprintln!("STATE {:?} {s:?}", start.elapsed()),
                _ => {}
            }
        }
        if let Some(p) = hosted.host.take_problems().first() {
            panic!("PROBLEM {p:?}");
        }
        assert!(start.elapsed() < Duration::from_secs(300), "没有出生");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn old_worlds_are_refused_and_new_ones_are_created() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    assert_eq!(route(&dir), Route::Create(dir.clone()));

    // 旧单机的世界：有世界清单，没有归本地宿主的记号。只建清单，不经旧单机，也不记号。
    mw_network::authority::create_world(&dir, 5).unwrap();
    assert_eq!(route(&dir), Route::Old);
    // 列表里照实标明。
    let summary = mw_save::manage::list_worlds(tmp.path()).unwrap().remove(0);
    let health = crate::storage::to_world_entry(tmp.path(), summary).health;
    assert_eq!(health, mw_ui::WorldHealthBadge::OldSinglePlayer);
    // 打不开就是打不开，旁边不多出东西，原来的文件不动。
    let before = std::fs::read(dir.join("world.txt")).unwrap();
    let refused = open_existing(&Route::Old, &Default::default(), &small(), budget());
    assert!(refused.is_err());
    assert_eq!(std::fs::read(dir.join("world.txt")).unwrap(), before);
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
}

#[test]
fn a_new_world_opens_in_the_local_host_twice() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    create(
        &dir,
        5,
        mw_play::WorldProfile::stable(),
        false,
        None,
        mw_play::Edition::Full,
        None,
    )
    .unwrap();
    assert_eq!(route(&dir), Route::Hosted(dir.clone()));
    for stamp in [1, 2] {
        let (Hosted { session, host }, _) = enter(&dir);
        let backup = Some(Backup { stamp, keep: KEEP });
        assert_eq!(host.close(Some(session), backup), []);
        assert!(dir.join(format!("backups/b.{stamp}/world.txt")).exists());
    }
}

fn enter_with_mode(dir: &Path) -> (Hosted, [f64; 3], bool) {
    let (_game, hosted, _) = open(dir.to_owned(), &Default::default(), small(), budget()).unwrap();
    let start = Instant::now();
    let (mut feet, mut mode) = (None, None);
    loop {
        for event in hosted.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet: f, .. } => feet = Some(f),
                SessionEvent::Inventory { creative, .. } => mode = Some(creative),
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    panic!("进不去：{reason}")
                }
                SessionEvent::HandshakeRejected { mismatch, .. } => panic!("进不去：{mismatch}"),
                _ => {}
            }
        }
        if let (Some(f), Some(m)) = (feet, mode) {
            return (hosted, f, m);
        }
        if let Some(p) = hosted.host.take_problems().first() {
            panic!("PROBLEM {p:?}");
        }
        assert!(start.elapsed() < Duration::from_secs(300), "没有出生或背包");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_creative_world_starts_in_creative_with_cheats_and_persists_switches() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("creative");
    create(
        &dir,
        5,
        mw_play::WorldProfile::stable(),
        true,
        None,
        mw_play::Edition::Full,
        None,
    )
    .unwrap();
    assert_eq!(route(&dir), Route::Hosted(dir.clone()));
    let (Hosted { session, host }, feet, creative) = enter_with_mode(&dir);
    assert!(creative, "新建创造世界首次入场应为创造模式");

    let pose = mw_net::PlayerPose {
        feet,
        yaw: 0.0,
        pitch: 0.0,
        aboard: None,
        lift: None,
        crouching: false,
        prone: false,
        swinging: false,
        hand: Default::default(),
    };
    let start = Instant::now();
    'known: loop {
        session.set_pose(Some(pose));
        for event in session.poll_events() {
            if matches!(event, SessionEvent::Presence { .. }) {
                break 'known;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(300), "位置没被确认");
        std::thread::sleep(Duration::from_millis(5));
    }

    session.send_server_command("/gamemode survival".to_owned());
    let (start, mut cmd_ok, mut switched) = (Instant::now(), false, false);
    while !(cmd_ok && switched) {
        session.set_pose(Some(pose));
        for event in session.poll_events() {
            match event {
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    assert!(ok, "/gamemode survival 失败：{message}");
                    cmd_ok = true;
                }
                SessionEvent::ChatErr { error } => panic!("/gamemode survival 出错：{error}"),
                SessionEvent::Inventory { creative, .. } if !creative => switched = true,
                _ => {}
            }
        }
        assert!(
            start.elapsed() < Duration::from_secs(300),
            "等待切换模式超时"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(host.close(Some(session), None), []);

    let (Hosted { session, host }, _, reopened_creative) = enter_with_mode(&dir);
    assert!(!reopened_creative, "重开后应保留玩家已切换的生存模式");
    assert_eq!(host.close(Some(session), None), []);
}

/// 没有可写目录时明说。
#[test]
fn a_world_without_a_writable_folder_is_an_error() {
    assert!(plan(None).is_err());
}

/// 进场指令在本地宿主上都得成功，不然试玩进去缺东西。
#[cfg(feature = "trials")]
fn entry_commands_land(id: &str) -> Vec<String> {
    run_entry_commands(id, &[]).0
}

/// 进场指令之后再发 `extra`；返回失败的回话和每条成功回话的正文。
#[cfg(feature = "trials")]
fn run_entry_commands(id: &str, extra: &[&str]) -> (Vec<String>, Vec<String>) {
    let trial = mw_trials::find(id).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("trials").join(id);
    mw_trials::build(id, &dir).unwrap();
    hand_over_trial(&dir).unwrap();
    let (Hosted { session, host }, feet) = enter(&dir);
    // 和桌面端一样：先交位姿，等服务端认了再发指令。
    let pose = mw_net::PlayerPose {
        feet,
        yaw: 0.0,
        pitch: 0.0,
        aboard: None,
        lift: None,
        crouching: false,
        prone: false,
        swinging: false,
        hand: Default::default(),
    };
    let start = Instant::now();
    'known: loop {
        session.set_pose(Some(pose));
        for event in session.poll_events() {
            if matches!(event, SessionEvent::Presence { .. }) {
                break 'known;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(300), "位置没被确认");
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut lines = trial.commands();
    lines.extend(extra.iter().map(|l| (*l).to_owned()));
    let mut said = Vec::new();
    for line in &lines {
        session.send_server_command(line.clone());
    }
    let (start, mut replies, mut bad) = (Instant::now(), 0, Vec::new());
    while replies < lines.len() {
        // 画面每帧都在交位姿，停下来服务端会当人掉线。
        session.set_pose(Some(pose));
        for event in session.poll_events() {
            match event {
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    if ok {
                        said.push(message);
                    } else {
                        bad.push(format!("{}：{message}", lines[replies]));
                    }
                    replies += 1;
                }
                SessionEvent::ChatErr { error } => {
                    bad.push(format!("{}：{error}", lines[replies]));
                    replies += 1;
                }
                _ => {}
            }
        }
        if start.elapsed() > Duration::from_secs(300) {
            bad.push(format!("只收到 {replies}/{} 条回话", lines.len()));
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    host.close(Some(session), None);
    (bad, said)
}

#[cfg(feature = "trials")]
#[test]
fn trial_entry_commands_land_in_the_local_host() {
    // 一个景观机位（出生点泡在水里，进场还要传送），一个进场给物品的场景。
    for id in ["lantern_pond", "global_light", "wand"] {
        assert_eq!(entry_commands_land(id), Vec::<String>::new(), "{id}");
    }
}

#[cfg(feature = "trials")]
#[test]
fn trials_that_serve_food_start_hungry() {
    for id in ["crops", "kitchen"] {
        let (bad, said) = run_entry_commands(id, &["/diet"]);
        assert_eq!(bad, Vec::<String>::new(), "{id}");
        // `/diet` 的回话以饱食和饱食上限开头。
        let diet = said.last().unwrap().strip_prefix("/diet ").unwrap();
        let mut numbers = diet.split(' ').map(|n| n.parse::<u32>().unwrap());
        let (bar, max) = (numbers.next().unwrap(), numbers.next().unwrap());
        assert!(bar < max, "{id} 饱食 {bar}/{max}");
    }
}
