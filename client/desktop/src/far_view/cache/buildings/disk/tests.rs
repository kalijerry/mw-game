//! 在真实代存档上核对名称重映射、跨区标记、损坏恢复和槽上限。
use super::*;
use mw_save::{encode_chunk, encode_region_v2, region_v2::encode_delta};
use mw_world::{BlockDef, BlockId, Chunk, LocalPos, NameTable, Registry, AIR};
use std::fs::File;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

const TOWER: ChunkPos = ChunkPos::new(-1, 9, -1);
const EDGE_TOWER: ChunkPos = ChunkPos::new(0, 9, 0);
const COLD: ChunkPos = ChunkPos::new(-5, 9, -5);
const EXTRA: &str = "base-outer_island";

fn source() -> Source {
    let mut registry = Registry::new();
    // 存档里的 1 号方块当前排在第二，必须依名称映射。
    registry.register(BlockDef::solid("base:brick", 1)).unwrap();
    registry.register(BlockDef::solid("base:stone", 2)).unwrap();
    Source {
        terrain: Arc::new(mw_play::FarTerrain::new(73, true, 1).unwrap()),
        registry: Arc::new(registry),
        colors: Arc::default(),
    }
}

fn tower(y: u8) -> Vec<u8> {
    let mut chunk = Chunk::filled(AIR);
    for level in 0..=y {
        chunk.set(LocalPos::new(5, level, 2), BlockId(1));
    }
    encode_chunk(&chunk, &|id| id)
}

fn save(root: &std::path::Path) -> GenStore<DirIo> {
    let mut store = GenStore::open(DirIo::new(root).unwrap()).unwrap();
    let meta = WorldMeta {
        seed: 73,
        names: NameTable::from_names(vec!["base:air".into(), "base:stone".into()]),
        ..WorldMeta::default()
    };
    let mut tx = store.begin_commit();
    tx.set_meta(meta.to_text().into_bytes());
    tx.put_region(
        region(TOWER),
        encode_region_v2(&BTreeMap::from([(TOWER, tower(12)), (COLD, tower(6))])),
    );
    tx.put_region(
        region(EDGE_TOWER),
        encode_region_v2(&BTreeMap::from([(EDGE_TOWER, tower(15))])),
    );
    tx.put_region_in(
        EXTRA,
        region(TOWER),
        encode_region_v2(&BTreeMap::from([(TOWER, tower(7))])),
    );
    tx.commit(1).unwrap();
    store
}

fn disk(root: &std::path::Path, dim: &str) -> Disk {
    Disk::new(root.to_owned(), dim.into(), 123).unwrap()
}

#[test]
fn narrow_towers_survive_reopen_and_damaged_index() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    save(root);
    let source = source();
    let cold = disk(root, MAIN_DIM);
    // 先生成冷区域缓存，再只改标记。对角区域也必须失效。
    assert!(cold.restore(&source, [0; 2]).1.is_empty());
    let marks = Marks::from([TOWER]);
    cold.save_marks(&marks);
    let reopened = disk(root, MAIN_DIM);
    let (found, data) = reopened.restore(&source, [0; 2]);
    assert_eq!(found, marks);
    assert_eq!(data.len(), 2);
    assert_eq!(
        data[&TOWER],
        vec![Column {
            at: 37,
            y: 12,
            color: source.colors.of("base:stone")
        }]
    );
    assert_eq!(data[&EDGE_TOWER][0].y, 15);
    assert!(!data.contains_key(&COLD));
    let again = reopened.restore(&source, [0; 2]);
    assert_eq!(again.1, data);

    let folder = reopened.root.join("horizon-buildings");
    let path = reopened.slot(&folder, Kind::Index).unwrap();
    let mut damaged = fs::read(&path).unwrap();
    damaged[17] ^= 1;
    fs::write(&path, damaged).unwrap();
    assert!(reopened.read(Kind::Index).is_none());
    assert_eq!(reopened.restore(&source, [0; 2]), (marks, data));
    assert!(reopened.read(Kind::Index).is_some());
    fs::write(reopened.slot(&folder, Kind::Marks).unwrap(), b"bad").unwrap();
    let (marks, data) = reopened.restore(&source, [0; 2]);
    assert!(marks.is_empty() && data.is_empty());
}

#[test]
fn timestamps_and_delta_chains_refresh_only_matching_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut store = save(root);
    let source = source();
    let main = disk(root, MAIN_DIM);
    let other = disk(root, EXTRA);
    main.save_marks(&Marks::from([TOWER]));
    let main_data = main.restore(&source, [0; 2]);
    assert_eq!(main_data.1[&TOWER][0].y, 12);
    assert!(other.restore(&source, [0; 2]).1.is_empty());
    other.save_marks(&Marks::from([TOWER]));
    assert_eq!(other.restore(&source, [0; 2]).1[&TOWER][0].y, 7);
    let stamps = || codec::index(&main.read(Kind::Index).unwrap()).unwrap();
    let before = stamps();
    let r = region(TOWER);
    let neighbor = region(EDGE_TOWER);
    let file = &store.manifest().unwrap().regions[&r];
    File::options()
        .write(true)
        .open(root.join(&file.name))
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000))
        .unwrap();
    assert_eq!(main.restore(&source, [0; 2]), main_data);
    let after = stamps();
    assert_ne!(before[&r].0, after[&r].0);
    assert_eq!(before[&neighbor].0, after[&neighbor].0);
    let mut tx = store.begin_commit();
    tx.put_region_delta(r, encode_delta(&BTreeMap::from([(TOWER, tower(14))])));
    tx.put_region_delta_in(EXTRA, r, encode_delta(&BTreeMap::from([(TOWER, tower(3))])));
    tx.commit(2).unwrap();
    assert_eq!(main.restore(&source, [0; 2]).1[&TOWER][0].y, 14);
    assert_eq!(other.restore(&source, [0; 2]).1[&TOWER][0].y, 3);
    assert_ne!(stamps()[&r].0, after[&r].0);
}

#[test]
fn rejects_invalid_names_out_of_range_columns_and_overfull_caches() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(Disk::new(root.to_owned(), "../world".into(), 0).is_none());
    let bad = Column {
        at: 3,
        y: 16,
        color: [0; 3],
    };
    let records = Records::from([(TOWER, vec![bad])]);
    let bytes = codec::encode_index(&Index::from([(region(TOWER), (0, records))]));
    assert!(codec::index(&bytes).is_none());
    let marks: Marks = (0..=LIMIT)
        .map(|x| ChunkPos::new(x as Coord, 0, 0))
        .collect();
    let kept = codec::marks(&codec::encode_marks(&marks)).unwrap();
    assert_eq!(kept.len(), LIMIT);
    assert!(!kept.contains(&ChunkPos::new(0, 0, 0)));
    let mut slots = std::collections::BTreeSet::new();
    for n in 0..32 {
        let d = disk(root, &format!("base-outer_{n}"));
        d.write(Kind::Index, &[n]).unwrap();
        assert_eq!(d.read(Kind::Index).unwrap(), [n]);
        slots.insert(
            d.slot(&d.root.join("horizon-buildings"), Kind::Index)
                .unwrap(),
        );
    }
    assert!(slots.len() <= 8);
}
