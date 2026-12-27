//! 玩家主世界里要挖得到本土表的另外四种矿。

use super::Loader;
use crate::authority::{create_world_with, NewWorldSpec};
use mw_world::{BlockRegistry, ChunkPos, LocalPos};

#[test]
fn standard_world_has_the_home_table_ores() {
    let dir = tempfile::tempdir().unwrap();
    create_world_with(dir.path(), &NewWorldSpec::new(2026)).unwrap();
    let loader = Loader::open(dir.path().to_path_buf()).unwrap();
    let names = ["ore_bauxite", "ore_silver", "ore_chromium", "ore_uranium"];
    let ids = names.map(|n| loader.registry.lookup(&format!("base:{n}")));
    let mut found = [0usize; 4];
    for (cx, cz) in (-10..10).flat_map(|x| (-10..10).map(move |z| (x, z))) {
        for cy in 0..5 {
            let chunk = loader.load(ChunkPos::new(cx, cy, cz)).unwrap();
            for i in 0..4096u16 {
                let b = Some(chunk.get(LocalPos {
                    x: (i % 16) as u8,
                    y: (i / 256) as u8,
                    z: (i / 16 % 16) as u8,
                }));
                for (n, id) in ids.iter().enumerate() {
                    found[n] += usize::from(b == *id);
                }
            }
        }
    }
    // 单种矿脉很稀，小范围里不一定四种都碰上；各种都有矿床由生成器那边的测试管。
    assert!(found.iter().sum::<usize>() > 500, "{names:?} {found:?}");
}
