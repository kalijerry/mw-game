//! Integration tests for `mw-seed-preview` C ABI wiring and tile pipeline.
#![forbid(unsafe_code)]

use mw_map_world::{BlockSource, WorldColumns};
use mw_maptile::{build_level0, DecodeError, Tile, MAX_LEVEL, TILE, UNKNOWN};
use mw_seed_preview::{mwp_chunks_generated, mwp_out_len, mwp_out_ptr, mwp_tile};
use mw_world::{
    coord, from_i64, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry,
};
use mw_worldgen::{Palette, WorldGen};
use std::cell::RefCell;
use std::collections::HashMap;

const HINT: i32 = 64;
const MAX_TILE_COORD: i32 = 1 << 16;

struct TestCache {
    gen: WorldGen,
    chunks: RefCell<HashMap<ChunkPos, Chunk>>,
    generated: RefCell<u32>,
    registry: Registry,
}

impl TestCache {
    fn new(seed: i64) -> Self {
        let mut registry = Registry::new();
        let palette = Palette::register(&mut registry).expect("default palette registers");
        Self {
            gen: WorldGen::standard(seed, palette),
            chunks: RefCell::new(HashMap::new()),
            generated: RefCell::new(0),
            registry,
        }
    }

    fn generated(&self) -> u32 {
        *self.generated.borrow()
    }
}

impl BlockSource for TestCache {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        let cp = p.chunk();
        let mut map = self.chunks.borrow_mut();
        if let std::collections::hash_map::Entry::Vacant(entry) = map.entry(cp) {
            entry.insert(self.gen.chunk(cp));
            *self.generated.borrow_mut() += 1;
        }
        Some(map[&cp].get(p.local()))
    }

    fn registry(&self) -> &dyn BlockRegistry {
        &self.registry
    }
}

#[test]
fn c_abi_rejects_out_of_range_tile_coords_without_mutating_state() {
    assert_eq!(mwp_tile(7, 0, 0, 0), 0);
    let len_before = mwp_out_len();
    let gen_before = mwp_chunks_generated();
    assert!(!mwp_out_ptr().is_null());
    assert!(len_before >= 18);
    assert!(gen_before > 0);

    for (tx, tz) in [
        (MAX_TILE_COORD + 1, 0),
        (-(MAX_TILE_COORD + 1), 0),
        (0, MAX_TILE_COORD + 1),
        (0, -(MAX_TILE_COORD + 1)),
        (i32::MAX, 0),
        (i32::MIN, 0),
        (0, i32::MAX),
        (0, i32::MIN),
    ] {
        assert_eq!(
            mwp_tile(7, 0, tx, tz),
            1,
            "expected reject for ({tx}, {tz})"
        );
        assert_eq!(mwp_out_len(), len_before);
        assert_eq!(mwp_chunks_generated(), gen_before);
    }
}

#[test]
fn c_abi_caches_same_seed_and_resets_on_seed_hi_or_lo_change() {
    assert_eq!(mwp_tile(42, 0, 0, 0), 0);
    let first_len = mwp_out_len();
    let first_gen = mwp_chunks_generated();
    assert!(!mwp_out_ptr().is_null());
    assert!(first_len >= 18);
    assert!(first_gen > 0);

    // Repeating the same tile with the same seed hits the chunk cache.
    assert_eq!(mwp_tile(42, 0, 0, 0), 0);
    assert_eq!(mwp_out_len(), first_len);
    assert_eq!(mwp_chunks_generated(), first_gen);

    // Requesting a neighboring tile with the same seed generates more chunks.
    assert_eq!(mwp_tile(42, 0, 1, 0), 0);
    let after_neighbor_gen = mwp_chunks_generated();
    assert!(after_neighbor_gen > first_gen);

    // Changing only seed_hi resets the preview cache for the new 64-bit seed.
    assert_eq!(mwp_tile(42, 1, 0, 0), 0);
    let hi_gen = mwp_chunks_generated();
    assert!(hi_gen > 0);
    assert!(hi_gen < after_neighbor_gen);

    // Boundary 64-bit seeds and exact tile coordinate bounds succeed.
    assert_eq!(mwp_tile(0, 0, 0, 0), 0);
    assert!(mwp_out_len() >= 18);
    assert_eq!(mwp_tile(u32::MAX, u32::MAX, MAX_TILE_COORD, 0), 0);
    assert!(mwp_out_len() >= 18);
    assert_eq!(mwp_tile(u32::MAX, u32::MAX, -MAX_TILE_COORD, 0), 0);
    assert!(mwp_out_len() >= 18);
}

#[test]
fn tile_pipeline_is_deterministic_across_seeds_and_negative_quadrant() {
    let cache_a = TestCache::new(7);
    let cache_b = TestCache::new(7);
    let cache_c = TestCache::new(8);

    let tile_a = build_level0(&WorldColumns(&cache_a), 0, 0, HINT);
    let tile_b = build_level0(&WorldColumns(&cache_b), 0, 0, HINT);
    let tile_c = build_level0(&WorldColumns(&cache_c), 0, 0, HINT);

    let bytes_a = tile_a.encode();
    let bytes_b = tile_b.encode();
    let bytes_c = tile_c.encode();

    assert_eq!(bytes_a, bytes_b);
    assert_ne!(bytes_a, bytes_c);
    assert_eq!(cache_a.generated(), cache_b.generated());

    let decoded = Tile::decode(&bytes_a).expect("valid encoded tile");
    assert_eq!(decoded, tile_a);
    assert_eq!(decoded.level, 0);
    assert_eq!((decoded.tx, decoded.tz), (0, 0));
    assert_eq!(decoded.color.len(), TILE * TILE);
    assert_eq!(decoded.rel.len(), TILE * TILE);
    assert!(!decoded.is_blank());

    // Negative tile quadrant also generates and round-trips deterministically.
    let neg_a = build_level0(&WorldColumns(&cache_a), -1, -1, HINT).encode();
    let neg_b = build_level0(&WorldColumns(&cache_b), -1, -1, HINT).encode();
    assert_eq!(neg_a, neg_b);
    let neg_tile = Tile::decode(&neg_a).expect("valid negative tile");
    assert_eq!((neg_tile.tx, neg_tile.tz), (-1, -1));
    assert!(!neg_tile.is_blank());
}

#[test]
fn high_64_bit_coord_blocks_round_trip_deterministically() {
    let far_x: Coord = from_i64(1_000_000_000_000).expect("in horizontal bounds");
    let far_z: Coord = from_i64(-1_000_000_000_000).expect("in horizontal bounds");
    let pos = BlockPos::new(far_x, coord(64), far_z);

    let cache_a = TestCache::new(12345);
    let cache_b = TestCache::new(12345);

    let block_a = cache_a.block(pos).expect("chunk generated for far coord");
    let block_b = cache_b.block(pos).expect("chunk generated for far coord");
    assert_eq!(block_a, block_b);
    assert_eq!(cache_a.generated(), 1);
    assert_eq!(cache_b.generated(), 1);

    // Adjacent coordinate in the same chunk reuses the cached chunk.
    let neighbor_x = from_i64(1_000_000_000_001).expect("in horizontal bounds");
    let neighbor = BlockPos::new(neighbor_x, coord(64), far_z);
    assert_eq!(cache_a.block(neighbor), cache_b.block(neighbor));
    assert_eq!(cache_a.generated(), 1);
}

#[test]
fn tile_decode_rejects_malformed_inputs() {
    assert_eq!(Tile::decode(&[]), Err(DecodeError));
    assert_eq!(Tile::decode(&[0u8; 17]), Err(DecodeError));

    let valid = Tile::empty(0, 0, 0).encode();
    assert!(Tile::decode(&valid).is_ok());

    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    assert_eq!(Tile::decode(&bad_magic), Err(DecodeError));

    let mut bad_version = valid.clone();
    bad_version[2] = 99;
    assert_eq!(Tile::decode(&bad_version), Err(DecodeError));

    let mut bad_level = valid.clone();
    bad_level[3] = MAX_LEVEL + 1;
    assert_eq!(Tile::decode(&bad_level), Err(DecodeError));

    let mut bad_unknown_rel = valid.clone();
    bad_unknown_rel[17] = UNKNOWN;
    bad_unknown_rel[18] = 1;
    assert_eq!(Tile::decode(&bad_unknown_rel), Err(DecodeError));

    let mut bad_color = valid.clone();
    bad_color[17] = 253;
    assert_eq!(Tile::decode(&bad_color), Err(DecodeError));

    let mut truncated = valid;
    truncated.pop();
    assert_eq!(Tile::decode(&truncated), Err(DecodeError));
}
