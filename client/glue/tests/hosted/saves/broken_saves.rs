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

/// 在 `dir` 中找出包含 `(rx, ry, rz)` 区域数据的真实区域文件（代文件布局带代号后缀）。
fn region_file(dir: &Path, rx: i64, ry: i64, rz: i64) -> std::path::PathBuf {
    let prefix = format!("r.{rx}.{ry}.{rz}.");
    std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let p = e.ok()?.path();
            let name = p.file_name()?.to_str()?;
            (name.starts_with(&prefix) && name.ends_with(".mwr")).then_some(p)
        })
        .next()
        .unwrap_or_else(|| panic!("找不到区域文件 {prefix}*.mwr"))
}

/// 原地翻转区域文件尾部的字节（保持文件长度不变，模拟位翻转/局部损坏）。
fn flip_region(file: &Path) -> Vec<u8> {
    let mut bytes = std::fs::read(file).unwrap();
    let idx = bytes.len() - 1;
    bytes[idx] ^= 0xff;
    std::fs::write(file, &bytes).unwrap();
    bytes
}

#[test]
fn a_corrupt_spawn_region_refuses_open_and_keeps_the_original() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spawn = mw_network::authority::create_world(&dir, 2026).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.set([0, -1, 0], "base:glass").unwrap();
    b.close(&dir).unwrap();
    let chunk = mw_world::BlockPos::new(spawn[0] as _, spawn[1] as _, spawn[2] as _).chunk();
    let [rx, ry, rz] = [chunk.x, chunk.y, chunk.z].map(|v| v.div_euclid(8));
    let file = region_file(&dir, rx, ry, rz);
    let broken = flip_region(&file);
    let refused = Stepper::open(&dir, view())
        .err()
        .expect("出生点所在区域文件损坏时应拒绝开服");
    assert!(
        refused.contains("损坏") || refused.contains("Corrupt") || refused.contains("校验"),
        "{refused}"
    );
    assert_eq!(std::fs::read(&file).unwrap(), broken);
}

#[test]
fn a_corrupt_non_spawn_region_notifies_the_player_and_keeps_the_original() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spawn = mw_network::authority::create_world(&dir, 2026).unwrap();
    let chunk = mw_world::BlockPos::new(spawn[0] as _, spawn[1] as _, spawn[2] as _).chunk();
    let [rx, ry, rz] = [chunk.x, chunk.y, chunk.z].map(|v| v.div_euclid(8));
    // 先传送到相邻区域放一个方块并落盘，再原地翻转该真实区域文件的字节。
    let bad_rx = rx + 1;
    let target_x = bad_rx * 8 * 16 + 2;
    let target_y = spawn[1] + 1;
    let target_z = spawn[2];
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.net
        .server_command(format!("/tp {target_x} {target_y} {target_z}"));
    b.until("到达目标区域", |b| {
        (b.game.player().body.pos.x - target_x as f64).abs() < 4.0
    })
    .unwrap();
    let edit_pos = mw_world::BlockPos::new(target_x, target_y, target_z);
    b.net.server_command(format!(
        "/setblock {} {} {} base:glass",
        edit_pos.x, edit_pos.y, edit_pos.z
    ));
    b.until("目标块落盘前已改好", |b| {
        b.game.block(edit_pos) == Some(b.block_id("base:glass"))
    })
    .unwrap();
    b.close(&dir).unwrap();
    let file = region_file(&dir, bad_rx, ry, rz);
    let broken = flip_region(&file);

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.net
        .server_command(format!("/tp {target_x} {target_y} {target_z}"));
    b.beats_until("提示区域文件损坏", 40, |b| {
        b.net
            .told
            .iter()
            .any(|t| t.contains("存档区域") && t.contains("损坏"))
    })
    .unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), broken);
}
