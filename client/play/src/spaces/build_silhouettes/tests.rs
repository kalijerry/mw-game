//! 缓存上限针对编辑格和区块分别生效，淘汰的网格编号可复用。

use super::*;
use mw_world::{BlockDef, Coord, Registry, AIR, CHUNK_VOLUME};

fn fixture() -> (Registry, BlockId) {
    let mut registry = Registry::new();
    let stone = registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    (registry, stone)
}

#[test]
fn bounds_chunk_count_and_reuses_withdrawn_ids() {
    let (registry, stone) = fixture();
    let local = LocalPos::new(0, 0, 0);
    let mut snapshot = Chunk::default();
    snapshot.set(local, stone);
    let mut cache = BuildSilhouettes::default();
    for x in 0..MAX_CHUNKS as Coord {
        cache.reconcile(
            ChunkPos::new(x, 0, 0),
            &snapshot,
            &registry,
            [(local, stone, AIR)].into_iter(),
        );
    }
    let first = ChunkPos::new(0, 0, 0);
    cache.chunks.get_mut(&first).unwrap().uploaded = true;
    for x in MAX_CHUNKS as Coord..(MAX_CHUNKS * 4) as Coord {
        cache.reconcile(
            ChunkPos::new(x, 0, 0),
            &snapshot,
            &registry,
            [(local, stone, AIR)].into_iter(),
        );
    }
    assert_eq!(cache.chunks.len(), MAX_CHUNKS);
    assert_eq!(cache.cells, MAX_CHUNKS);
    assert!(!cache.chunks.contains_key(&first));
    assert_eq!(cache.withdraw(), [SpaceId(FIRST_ID)]);
    assert!(cache
        .chunks
        .values()
        .all(|c| c.id.0 <= FIRST_ID + MAX_CHUNKS as u32));
}

#[test]
fn caps_edit_cells_and_keeps_recent_replacements() {
    let (registry, stone) = fixture();
    let snapshot = Chunk::filled(stone);
    let mut cache = BuildSilhouettes::default();
    let whole_chunks = MAX_CELLS / CHUNK_VOLUME;
    for x in 0..=whole_chunks as Coord {
        let cells = (0..CHUNK_VOLUME).map(|i| (LocalPos::from_index(i), stone, AIR));
        cache.reconcile(ChunkPos::new(x, 0, 0), &snapshot, &registry, cells);
    }
    let first = ChunkPos::new(0, 0, 0);
    let last = ChunkPos::new(whole_chunks as Coord, 0, 0);
    assert_eq!(cache.cells, MAX_CELLS);
    assert!(!cache.chunks.contains_key(&first));
    assert!(cache.chunks.contains_key(&last));

    cache.reconcile(last, &Chunk::default(), &registry, std::iter::empty());
    assert_eq!(cache.cells, MAX_CELLS - CHUNK_VOLUME);
    assert!(!cache.chunks.contains_key(&last));
}
