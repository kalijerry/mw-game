//! 城市底图的读取优先级、重开与备份。

use mw_save::backup::{create_backup, restore_backup};
use mw_save::city::{CityWriter, HEIGHT, PALETTE_KEY, VERSION_KEY};
use mw_save::{create_backup_background, ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use std::path::PathBuf;

const PALETTE: &str = "base:air base:bedrock base:stone base:dirt base:grass";

fn fixture(label: &str) -> (PathBuf, Registry) {
    let folder = std::env::temp_dir().join(format!("mw-city-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("base")).unwrap();
    let mut registry = Registry::new();
    // 编号和模板调色板次序不同，重新打开时仍按材质键映射。
    for name in PALETTE
        .split_whitespace()
        .rev()
        .filter(|&name| name != "base:air")
    {
        registry.register(BlockDef::solid(name, 1)).unwrap();
    }
    let mut ordinary = [0; HEIGHT];
    ordinary[0] = 1;
    ordinary[1..61].fill(2);
    ordinary[61..64].fill(3);
    let mut tower = ordinary;
    tower[201] = 4;
    let mut indices = [0; 256];
    indices[17] = 1;
    let mut recipes = CityWriter::new(&folder.join("base"));
    recipes
        .column([-1, 0], &indices, &[ordinary, tower], 5)
        .unwrap();
    recipes.column([0, 0], &[0; 256], &[ordinary], 5).unwrap();
    recipes.finish().unwrap();
    let meta = WorldMeta {
        records: [
            (VERSION_KEY.into(), "1".into()),
            (PALETTE_KEY.into(), PALETTE.into()),
            ("world.bounds".into(), "-16,0,16,16".into()),
        ]
        .into_iter()
        .collect(),
        ..WorldMeta::default()
    };
    DirStore::create(folder.join("base"), &registry, meta).unwrap();
    (folder, registry)
}

#[test]
fn absent_sections_and_all_air_overrides_survive_background_save_and_restart() {
    let (folder, registry) = fixture("override");
    let dir = folder.join("base");
    let tower = BlockPos::new(-15, 201, 1);
    let stone = BlockPos::new(1, 37, 1);
    let grass_id = registry.lookup("base:grass").unwrap();
    let stone_id = registry.lookup("base:stone").unwrap();
    let mut store = DirStore::open(&dir, &registry).unwrap();
    assert_eq!(
        store
            .get(ChunkPos::new(-1, -1, 0))
            .unwrap()
            .unwrap()
            .uniform(),
        registry.lookup("base:bedrock")
    );
    assert_eq!(
        store.read_saved_cells(&[tower, stone]).unwrap(),
        vec![Some(grass_id), Some(stone_id)]
    );
    assert!(store
        .get(ChunkPos::new(-1, 27, 0))
        .unwrap()
        .unwrap()
        .is_empty());
    assert!(store.get(ChunkPos::new(-2, 4, 0)).unwrap().is_none());
    assert!(!std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .any(|e| e.path().extension().is_some_and(|ext| ext == "mwr")));
    store.enable_background().unwrap();
    assert_eq!(
        store
            .get(tower.chunk())
            .unwrap()
            .unwrap()
            .get(tower.local()),
        grass_id
    );
    store.put(tower.chunk(), &Chunk::default());
    assert_eq!(
        store
            .get(tower.chunk())
            .unwrap()
            .unwrap()
            .get(tower.local()),
        AIR
    );
    store.barrier().unwrap();
    drop(store);
    let reopened = DirStore::open_readonly(&dir, &registry).unwrap();
    assert_eq!(
        reopened.read_saved_cells(&[tower, stone]).unwrap(),
        vec![Some(AIR), Some(stone_id)]
    );
    drop(reopened);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn copies_forks_and_backups_retain_recipes_and_sidecars() {
    let (folder, registry) = fixture("copy");
    let base = folder.join("base");
    let tower = BlockPos::new(-15, 201, 1);
    let grass_id = registry.lookup("base:grass").unwrap();
    std::fs::write(base.join("city.horizon"), b"profile").unwrap();
    mw_save::manage::copy_world(&folder, "base", "copy", None).unwrap();
    let store = DirStore::open(&base, &registry).unwrap();
    let mut fork = store.fork_terrain(folder.join("fork"), &registry).unwrap();
    assert_eq!(
        fork.get(tower.chunk()).unwrap().unwrap().get(tower.local()),
        grass_id
    );
    drop(fork);
    drop(store);
    create_backup(&base, 1, 0).unwrap();
    create_backup_background(&base, 2, 0)
        .join()
        .unwrap()
        .unwrap();
    std::fs::remove_file(base.join("city.-1.0.mwc")).unwrap();
    assert!(DirStore::open_writable(&base, &registry).is_err());
    let mut incomplete = DirStore::open_readonly(&base, &registry).unwrap();
    assert!(incomplete.read_checked(tower.chunk()).is_err());
    assert!(incomplete.get(tower.chunk()).is_err());
    assert_eq!(incomplete.problems().len(), 1);
    drop(incomplete);
    restore_backup(&base, "b.2", 3).unwrap();
    for dir in [
        base.clone(),
        folder.join("fork"),
        folder.join("copy"),
        base.join("backups/b.1"),
        base.join("backups/b.2"),
    ] {
        let store = DirStore::open_readonly(&dir, &registry).unwrap();
        assert_eq!(
            store
                .read_checked(tower.chunk())
                .unwrap()
                .unwrap()
                .get(tower.local()),
            grass_id
        );
        assert_eq!(std::fs::read(dir.join("city.horizon")).unwrap(), b"profile");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn city_file_names_in_ordinary_worlds_remain_independent_sidecars() {
    let (folder, registry) = fixture("sidecar");
    let dir = folder.join("plain");
    let name = "city.0.0.mwc";
    DirStore::create(&dir, &registry, WorldMeta::default()).unwrap();
    std::fs::write(dir.join(name), b"original").unwrap();
    mw_save::manage::copy_world(&folder, "plain", "copy", None).unwrap();
    create_backup_background(&dir, 1, 0)
        .join()
        .unwrap()
        .unwrap();
    std::fs::write(dir.join(name), b"later").unwrap();
    assert_eq!(
        std::fs::read(folder.join("copy").join(name)).unwrap(),
        b"original"
    );
    assert_eq!(
        std::fs::read(dir.join("backups/b.1").join(name)).unwrap(),
        b"original"
    );
    std::fs::remove_dir_all(folder).unwrap();
}
