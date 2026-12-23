//! 坏掉的存档域：容器域损坏时拒绝开服、原件不动；工厂一类的域读不懂时世界照常打开。
use crate::view;
use mw_net_glue::Stepper;
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_world::Registry;
use std::path::Path;

fn write(dir: &Path, domains: &[(&str, &[u8])]) {
    let mut store = DirStore::open(dir, &Registry::new()).unwrap();
    store.begin_batch();
    for (name, bytes) in domains {
        store.write_state(name, bytes).unwrap();
    }
    store.flush().unwrap();
}

#[test]
fn a_corrupt_chest_domain_refuses_open_and_keeps_the_original() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 2026).unwrap();
    let broken: &[u8] = b"\x03corrupt-chests";
    write(&dir, &[("chests", broken)]);
    let refused = Stepper::open(&dir, view())
        .err()
        .expect("不能以空箱覆盖损坏的存档");
    assert!(refused.contains("chests"), "{refused}");
    let mut store = DirStore::open_readonly(&dir, &Registry::new()).unwrap();
    assert_eq!(store.read_state("chests").unwrap().unwrap(), broken);
}

#[test]
fn garbage_factory_payloads_do_not_stop_the_world_from_opening() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 2026).unwrap();
    write(
        &dir,
        &[
            ("machines", b"garbage-machines-payload"),
            ("pipes_items", b"garbage-pipes-payload"),
            ("workshop_thermal", b"garbage-thermal-payload"),
        ],
    );
    Stepper::open(&dir, view())
        .map(|_| ())
        .expect("读不懂的工厂域不应挡住开服");
}
