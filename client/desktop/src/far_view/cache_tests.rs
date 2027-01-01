//! 核对原始格跨窗口与进程的恢复、损坏回退及身份隔离。

use super::cache::Cache;
use super::cache_disk::Key;
use mw_horizon::{Bed, Cell, Tree};
use mw_world::Coord;
use std::fs;
use std::path::Path;

const POINT: [Coord; 2] = [-514, -2];
const ORIGIN: [Coord; 2] = [-516, -4];

fn cell() -> Cell {
    Cell {
        top: -5.3,
        color: [1, 2, 3],
        water: Some(Bed {
            depth: 8,
            tone: 3,
            color: [4, 5, 6],
        }),
        tree: Some(Tree {
            rise: 63,
            thick: 15,
            pointed: true,
            nudge: [true, false],
            color: [7, 8, 9],
        }),
    }
}

fn open(root: &Path, key: Key, origin: [Coord; 2]) -> Cache {
    let mut cache = Cache::new(root.to_owned(), key);
    assert!(cache.recenter(origin, || false));
    cache
}

#[test]
fn restores_negative_points_in_a_different_window_and_leaves_holes_empty() {
    let root = tempfile::tempdir().unwrap();
    let key = Key::new((42, 1, false), 1);
    let mut cache = open(root.path(), key, ORIGIN);
    let [x, z] = POINT;
    assert_eq!(cache.sample(x, z, cell), cell());
    cache.save();
    drop(cache);

    let cache = open(root.path(), key, [-1024, -512]);
    assert_eq!(cache.sample(x, z, || panic!("old sample missed")), cell());
    let different = Cell { top: 17., ..cell() };
    assert_eq!(cache.sample(x + 4, z, || different), different);
}

#[test]
fn changed_seed_version_preset_and_colors_miss_the_existing_sample() {
    let root = tempfile::tempdir().unwrap();
    let mut cache = open(root.path(), Key::new((42, 1, false), 1), ORIGIN);
    let [x, z] = POINT;
    cache.sample(x, z, cell);
    cache.save();

    let fresh = Cell { top: 29., ..cell() };
    for key in [
        Key::new((43, 1, false), 1),
        Key::new((42, 2, false), 1),
        Key::new((42, 1, true), 1),
        Key::new((42, 1, false), 2),
        Key::new((42, 1, false), 1).with_definition(Some(0)),
    ] {
        let other = open(root.path(), key, ORIGIN);
        assert_eq!(other.sample(x, z, || fresh), fresh);
    }
}

#[test]
fn repairs_truncated_and_corrupted_files() {
    let root = tempfile::tempdir().unwrap();
    let key = Key::new((42, 1, false), 1);
    let mut cache = open(root.path(), key, ORIGIN);
    let [x, z] = POINT;
    cache.sample(x, z, cell);
    cache.save();
    let path = fs::read_dir(root.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "sample"))
        .unwrap();

    for truncated in [true, false] {
        let mut bytes = fs::read(&path).unwrap();
        if truncated {
            bytes.truncate(10);
        } else {
            let middle = bytes.len() / 2;
            bytes[middle] ^= 1;
        }
        fs::write(&path, bytes).unwrap();

        let fresh = Cell { top: 43., ..cell() };
        let mut cache = open(root.path(), key, ORIGIN);
        assert_eq!(cache.sample(x, z, || fresh), fresh);
        cache.save();
        drop(cache);
        let rebuilt = open(root.path(), key, ORIGIN);
        assert_eq!(
            rebuilt.sample(x, z, || panic!("rebuilt sample missed")),
            fresh
        );
    }
}
