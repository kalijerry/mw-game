//! 本地宿主的世界里，界面层只写自己的文件，重开后地图和目标都在。
use super::Overlay;
use std::path::Path;

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_hosted_world_keeps_the_map_and_goal_and_nothing_else_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let (_, mut game, _) = super::tests::rig();
    let mut overlay = Overlay::hosted(tmp.path().to_owned());
    for _ in 0..600 {
        game.frame(&Default::default(), 1. / 60.);
        overlay.update(&game, 1. / 60., 0., false);
        if !overlay.cache.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let before = overlay.goal;
    overlay.update_goal(|_| true, || false);
    assert_ne!(overlay.goal, before);
    // 作弊开关和路标归宿主，界面层改了也不落盘。
    overlay.set_cheats(true);
    overlay.waypoints.add("base", [1, 2, 3]).unwrap();
    assert!(overlay.flush_waypoints(&mut game).is_none());

    // 没到时间不写，到了才写。
    assert!(overlay.save_in_turn().is_empty());
    assert_eq!(names(tmp.path()), ["first_line.txt"]);
    overlay.update(&game, 1. / 60., 31., false);
    assert!(overlay.save_in_turn().is_empty());
    assert!(overlay.save(true).is_empty());
    let written = names(tmp.path());
    assert!(written.len() > 1, "地图没有写盘");
    for name in &written {
        assert!(
            name == "first_line.txt" || name.starts_with("map."),
            "{name}"
        );
    }

    let again = Overlay::hosted(tmp.path().to_owned());
    assert!(!again.cache.is_empty(), "探索过的地图没了");
    assert_eq!(again.goal, overlay.goal);
    // 连远程服务器时没有目录，照旧不写。
    let mut remote = Overlay::new(None);
    remote.update_goal(|_| true, || false);
    assert!(remote.files.is_none());
}
