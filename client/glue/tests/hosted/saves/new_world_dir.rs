//! 新建世界的目录：钉住生成器版本；半成品目录不挡新建，建不成不留下东西。
use mw_network::authority::create_world;
use std::fs;

#[test]
fn a_new_world_pins_the_generator_even_over_a_partial_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    fs::create_dir_all(&dir).unwrap();
    // 只有杂项文件，没有 world.txt。
    fs::write(dir.join("temp.partial"), b"half").unwrap();
    create_world(&dir, 2026).unwrap();
    assert!(dir.join("world.txt").exists());
    let meta = mw_save::read_world_meta(&dir).unwrap();
    let record = |k: &str| meta.records.get(k).map(String::as_str);
    assert_eq!(record("generator.version"), Some("1"));
    assert_eq!(record("generator.preset"), Some("standard"));
}

#[test]
fn a_failed_create_under_a_file_leaves_no_partial_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let blocker = tmp.path().join("not-a-dir");
    fs::write(&blocker, b"file").unwrap();
    let target = blocker.join("child-world");
    assert!(create_world(&target, 2026).is_err());
    assert!(!target.exists());
}
