//! 开关与存档标记怎样决定用哪种单机，以及新建、复制、重开的整条路。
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

/// 旧单机新建一个世界，没有存过盘。
fn classic(dir: &Path) -> VoxelGame {
    super::super::open::open_game_with_progress(
        &Default::default(),
        Some(dir.to_owned()),
        5,
        small(),
        mw_play::WorldProfile::stable(),
        None,
        budget(),
        None,
        &mut |_| {},
    )
    .unwrap()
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
fn the_switch_is_for_new_worlds_and_old_ones_are_only_copied() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    assert_eq!(route(None, true), Route::Classic);
    // 没交给本地宿主的试玩场景走旧单机。
    let trial = Path::new("data").join("trials").join("sky");
    assert_eq!(route(Some(&trial), true), Route::Classic);
    assert_eq!(route(Some(&dir), false), Route::Classic);
    assert_eq!(route(Some(&dir), true), Route::Create(dir.clone()));

    let mut game = classic(&dir);
    game.save().unwrap();
    drop(game);
    assert_eq!(route(Some(&dir), false), Route::Classic);
    assert_eq!(route(Some(&dir), true), Route::Copy(dir.clone()));

    let before = std::fs::read(dir.join("world.txt")).unwrap();
    let (twin, _) = copy(&dir).unwrap();
    assert_eq!(std::fs::read(dir.join("world.txt")).unwrap(), before);
    // 副本归本地宿主，关掉开关也一样。
    assert_eq!(route(Some(&twin), false), Route::Hosted(twin.clone()));
    let (Hosted { session, host }, _) = enter(&twin);
    assert_eq!(host.close(Some(session), None), []);
}

/// 目录里每个文件的内容。
fn contents(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(contents(&path));
        } else {
            out.insert(path.clone(), std::fs::read(path).unwrap());
        }
    }
    out
}

/// 旧布局的世界：出生点上下两个区块加一个状态文件。
fn old_layout(dir: &Path) {
    use mw_save::{ChunkStore, StateStore};
    use mw_world::BlockRegistry;
    let game = classic(&dir.with_file_name("donor"));
    let registry = game.registry_arc();
    let meta = mw_save::WorldMeta {
        seed: 5,
        spawn: Some([1, 80, 1]),
        ..Default::default()
    };
    let mut store = mw_save::DirStore::create_legacy(dir, &*registry, meta).unwrap();
    let stone = registry.lookup("base:stone").unwrap();
    // 脚下一整块石头，上面一整块空气，自然地形不会这样。
    for (y, block) in [(79, stone), (80, mw_world::AIR)] {
        let at = mw_world::BlockPos::new(1, y, 1).chunk();
        store.put(at, &mw_world::Chunk::filled(block));
    }
    store.write_state("notes", b"kept").unwrap();
    store.flush().unwrap();
}

#[test]
fn an_old_layout_world_is_upgraded_in_the_copy_only() {
    use mw_save::StateStore;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    old_layout(&dir);
    let before = contents(&dir);
    assert_eq!(route(Some(&dir), true), Route::Copy(dir.clone()));

    let (twin, _) = copy(&dir).unwrap();
    assert_eq!(contents(&dir), before);
    let blocks = mw_world::Registry::new();
    let mut store = mw_save::DirStore::open(&twin, &blocks).unwrap();
    assert!(store.is_generational());
    assert_eq!(
        store.read_state("notes").unwrap().as_deref(),
        Some(&b"kept"[..])
    );
    drop(store);
    // 站在旧世界的石头上，说明地形也搬过来了。
    let (Hosted { session, host }, feet) = enter(&twin);
    assert_eq!(feet[1], 80.0);
    assert_eq!(host.close(Some(session), None), []);
    assert_eq!(contents(&dir), before);
}

#[test]
fn a_copy_that_cannot_be_upgraded_leaves_nothing_behind() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    old_layout(&dir);
    // 区块文件坏了，升级会漏掉它，不能当成成功。
    let region = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "mwr"))
        .unwrap();
    std::fs::write(&region, b"broken").unwrap();
    let before = contents(tmp.path());
    assert!(copy(&dir).is_err());
    assert_eq!(contents(tmp.path()), before);
}

#[test]
fn a_new_world_opens_in_the_local_host_twice() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    create(&dir, 5, mw_play::WorldProfile::stable(), None, None).unwrap();
    assert_eq!(route(Some(&dir), false), Route::Hosted(dir.clone()));
    for stamp in [1, 2] {
        let (Hosted { session, host }, _) = enter(&dir);
        let backup = Some(Backup { stamp, keep: KEEP });
        assert_eq!(host.close(Some(session), backup), []);
        assert!(dir.join(format!("backups/b.{stamp}/world.txt")).exists());
    }
}

/// 新建页的玩法包选择写进存档的清单，和旧单机新建的一样。
#[test]
fn new_world_choices_match_the_old_flow() {
    let tmp = tempfile::tempdir().unwrap();
    let saved = |dir: &Path| {
        let meta = mw_save::read_world_meta(dir).unwrap();
        ["profile", "packs"].map(|k| meta.records.get(k).cloned())
    };
    let selections = [
        None,
        Some(mw_ui::PackSelection::default()),
        Some(mw_ui::PackSelection::sandbox_only()),
    ];
    for (n, packs) in selections.into_iter().enumerate() {
        let old = tmp.path().join(format!("old-{n}"));
        let new = tmp.path().join(format!("new-{n}"));
        let mut game = super::super::open::open_game_with_progress(
            &Default::default(),
            Some(old.clone()),
            5,
            small(),
            mw_play::WorldProfile::test(),
            packs,
            budget(),
            None,
            &mut |_| {},
        )
        .unwrap();
        game.save().unwrap();
        drop(game);
        create(&new, 5, mw_play::WorldProfile::test(), packs, None).unwrap();
        assert_eq!(saved(&new), saved(&old), "{packs:?}");
        assert_eq!(route(Some(&new), false), Route::Hosted(new.clone()));
    }
}

/// 要用本地宿主新建却没有可写目录时明说，不悄悄退回旧单机。
#[test]
fn a_new_world_without_a_writable_folder_is_an_error() {
    assert!(plan(None, true, true).is_err());
    assert_eq!(plan(None, false, true), Ok(Route::Classic));
    assert_eq!(plan(None, true, false), Ok(Route::Classic));
}

/// 进场指令在本地宿主上都得成功，不然试玩进去缺东西。
#[cfg(feature = "trials")]
fn entry_commands_land(id: &str) -> Vec<String> {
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
    let lines = trial.commands();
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
                    if !ok {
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
    bad
}

#[cfg(feature = "trials")]
#[test]
fn trial_entry_commands_land_in_the_local_host() {
    // 一个景观机位（出生点泡在水里，进场还要传送），一个进场给物品的场景。
    for id in ["lantern_pond", "global_light"] {
        assert_eq!(entry_commands_land(id), Vec::<String>::new(), "{id}");
    }
}
