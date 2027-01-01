//! 本地会话流入城市配方，玩家清空整个区块后重开仍看见空气。

#[allow(dead_code)] // 台架里的其他操作由同目录的本地会话测试覆盖。
mod yard;

use mw_local_host::{create, HostConfig, NewWorldSpec};
use mw_network::save_read::block_registry;
use mw_save::city::{CityWriter, HEIGHT, PALETTE_KEY, VERSION_KEY};
use mw_save::{read_world_meta, DirStore};
use mw_world::{ChunkSource, AIR};
use yard::Yard;

#[test]
fn player_clears_a_city_section_and_sees_the_edit_after_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("city");
    let mut spec = NewWorldSpec::new(17);
    spec.creative = true;
    spec.preset = "flat".into();
    create(&dir, &spec).unwrap();
    let mut floor = [0; HEIGHT];
    floor[63] = 2;
    let mut marker = floor;
    marker[65] = 2;
    let mut index = [0; 256];
    index[1] = 1;
    let mut recipes = CityWriter::new(&dir);
    recipes.column([0, 0], &index, &[floor, marker], 5).unwrap();
    recipes.finish().unwrap();
    let meta = read_world_meta(&dir).unwrap();
    let registry = block_registry(meta.names.names().iter().map(String::as_str)).unwrap();
    let mut store = DirStore::open(&dir, &registry).unwrap();
    store
        .update_meta(|meta| {
            meta.spawn = Some([0, 64, 0]);
            for (key, value) in [
                ("world.bounds", "0,0,16,16"),
                ("district.version", "test-city"),
                (VERSION_KEY, "1"),
                (
                    PALETTE_KEY,
                    "base:air base:bedrock base:stone base:dirt base:grass",
                ),
            ] {
                meta.records.insert(key.into(), value.into());
            }
        })
        .unwrap();
    drop(store);

    let config = || {
        let mut cfg = HostConfig::new(&dir);
        cfg.web_port = None;
        cfg
    };
    let mut yard = Yard::open(config());
    yard.session.chunk_source().try_generate(yard.at.chunk());
    yard.see("base:stone");
    yard.dig();
    yard.see("base:air");
    let pos = yard.at;
    assert!(yard.close().is_empty());
    let disk = DirStore::open_readonly(&dir, &registry).unwrap();
    let chunk = disk.read_checked(pos.chunk()).unwrap().unwrap();
    assert!(chunk.is_empty());
    assert_eq!(chunk.get(pos.local()), AIR);
    drop(disk);

    let mut reopened = Yard::open(config());
    reopened
        .session
        .chunk_source()
        .try_generate(reopened.at.chunk());
    reopened.see("base:air");
    assert!(reopened.close().is_empty());
}
