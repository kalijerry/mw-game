//! Cross-module wiring tests for `mw-maptile`: building, merging, palette
//! bounds, byte codecs, fog masking, dirty scheduling, and far 64-bit coords.

use mw_coord::{coord, delta, from_i64, Coord, HORIZONTAL_LIMIT};
use mw_map::{Column, MapSource};
use mw_maptile::{
    build_level0, mask_unexplored, merge, quantize, unquantize, DecodeError, DirtyQueue, FogMap,
    Tile, TileKey, CHUNK, MAX_LEVEL, TILE, UNKNOWN,
};

/// Procedural source producing height cliffs, water depth variations, and holes.
struct TerrainSource {
    origin: Coord,
}

impl MapSource for TerrainSource {
    fn column(&self, x: Coord, z: Coord, _near_y: i32) -> Option<Column> {
        let dx = delta(x, self.origin);
        let dz = delta(z, self.origin);
        if dx == 0 && dz == 0 {
            return None;
        }
        let height = if dx == 1 && dz == 0 {
            -20
        } else if dx == 2 && dz == 0 {
            400
        } else {
            60 + dx / 8 + dz / 16
        };
        let water = if dz == 3 {
            if dx < 16 {
                8
            } else {
                20
            }
        } else {
            0
        };
        Some(Column {
            height,
            color: [96, 148, 64],
            water,
        })
    }
}

/// Source with constant height to exercise tie-breaking order across quadrants.
struct FlatColorSource;

impl MapSource for FlatColorSource {
    fn column(&self, x: Coord, z: Coord, _near_y: i32) -> Option<Column> {
        let color = match (x >= coord(TILE as i32), z >= coord(TILE as i32)) {
            (false, false) => [220, 40, 40],
            (true, false) => [40, 220, 40],
            (false, true) => [40, 40, 220],
            (true, true) => [220, 220, 40],
        };
        Some(Column {
            height: 50,
            color,
            water: 0,
        })
    }
}

#[test]
fn palette_bijection_and_invalid_indices() {
    assert_eq!(unquantize(UNKNOWN), None);
    for idx in 1..=252u8 {
        let rgb = unquantize(idx).expect("valid palette index");
        assert_eq!(quantize(rgb), idx);
    }
    for idx in 253..=255u8 {
        assert_eq!(unquantize(idx), None);
    }
}

#[test]
fn build_clamps_heights_shades_water_and_marks_holes() {
    let tile = build_level0(&TerrainSource { origin: 0 }, 0, 0, 64);
    assert_eq!(tile.base, -20);
    assert_eq!(tile.color[0], UNKNOWN);
    assert_eq!(tile.rel[1], 0);
    assert_eq!(tile.rel[2], 255); // 400 - (-20) clamped to 255

    // Water depth above 8 clamps identically to depth 8.
    let shallow_max = tile.color[3 * TILE + 4];
    let over_depth = tile.color[3 * TILE + 24];
    assert_eq!(shallow_max, over_depth);
    assert_ne!(shallow_max, tile.color[4 * TILE + 4]);

    let decoded = Tile::decode(&tile.encode()).expect("valid round trip");
    assert_eq!(decoded, tile);
}

#[test]
fn merge_respects_reading_order_level_check_and_unknown_skip() {
    let nw = build_level0(&FlatColorSource, 0, 0, 50);
    let ne = build_level0(&FlatColorSource, 1, 0, 50);
    let sw = build_level0(&FlatColorSource, 0, 1, 50);
    let se = build_level0(&FlatColorSource, 1, 1, 50);

    // Equal height picks the first child in reading order (NW within each 2x2).
    let merged = merge(0, 0, 0, [Some(&nw), Some(&ne), Some(&sw), Some(&se)]).unwrap();
    assert_eq!(merged.color[0], quantize([220, 40, 40]));
    assert_eq!(merged.color[32], quantize([40, 220, 40]));
    assert_eq!(merged.color[32 * TILE], quantize([40, 40, 220]));
    assert_eq!(merged.color[32 * TILE + 32], quantize([220, 220, 40]));

    // Wrong child level is ignored instead of mixing scales.
    let wrong_level = merge(1, 0, 0, [Some(&nw), None, None, None]).unwrap();
    assert!(wrong_level.is_blank());

    // UNKNOWN child cells are skipped even when rel is non-zero.
    let mut dirty_child = Tile::empty(0, 0, 0);
    dirty_child.base = 999;
    dirty_child.rel.fill(255);
    let with_dirty_unknown = merge(0, 0, 0, [Some(&dirty_child), None, None, None]).unwrap();
    assert!(with_dirty_unknown.is_blank());

    // Beyond MAX_LEVEL returns None.
    assert!(merge(MAX_LEVEL, 0, 0, [None; 4]).is_none());
}

#[test]
fn tile_codec_normalizes_unknown_and_rejects_malformed_input() {
    let mut a = Tile::empty(0, 1, -2);
    let mut b = Tile::empty(0, 1, -2);
    a.rel.fill(0);
    b.rel.fill(77);
    assert_eq!(a.encode(), b.encode());

    let valid = a.encode();
    assert_eq!(Tile::decode(&valid), Ok(a));

    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    assert_eq!(Tile::decode(&bad_magic), Err(DecodeError));

    let mut bad_version = valid.clone();
    bad_version[2] = 2;
    assert_eq!(Tile::decode(&bad_version), Err(DecodeError));

    let mut bad_level = valid.clone();
    bad_level[3] = MAX_LEVEL + 1;
    assert_eq!(Tile::decode(&bad_level), Err(DecodeError));

    let mut bad_palette = valid.clone();
    bad_palette[17] = 253;
    assert_eq!(Tile::decode(&bad_palette), Err(DecodeError));

    let mut nonzero_unknown_rel = valid.clone();
    nonzero_unknown_rel[17] = UNKNOWN;
    nonzero_unknown_rel[18] = 5;
    assert_eq!(Tile::decode(&nonzero_unknown_rel), Err(DecodeError));

    let mut trailing = valid.clone();
    trailing.push(0);
    assert_eq!(Tile::decode(&trailing), Err(DecodeError));

    let mut short_run = valid.clone();
    short_run[16] = short_run[16].saturating_sub(1);
    assert_eq!(Tile::decode(&short_run), Err(DecodeError));

    let mut overflow_run = valid;
    overflow_run.extend_from_slice(&[0, UNKNOWN, 0]);
    assert_eq!(Tile::decode(&overflow_run), Err(DecodeError));
}

#[test]
fn fog_codec_is_order_independent_and_rejects_bad_records() {
    let mut f1 = FogMap::new();
    let mut f2 = FogMap::new();
    let coords: [(Coord, Coord); 4] = [(-17, -16), (-1, 15), (16, -1), (0, 0)];
    for (cx, cz) in coords {
        f1.explore(cx, cz);
    }
    for (cx, cz) in coords.into_iter().rev() {
        f2.explore(cx, cz);
    }
    assert_eq!(f1, f2);
    assert_eq!(f1.encode(), f2.encode());
    assert_eq!(f1.count(), 4);

    assert_eq!(FogMap::decode(b""), Err(DecodeError));
    assert_eq!(FogMap::decode(b"F"), Err(DecodeError));
    assert_eq!(FogMap::decode(b"XX"), Err(DecodeError));
    assert_eq!(FogMap::decode(b"FG123"), Err(DecodeError));

    // Empty all-zero page record is rejected.
    let mut zero_page = b"FG".to_vec();
    zero_page.extend_from_slice(&[0u8; 40]);
    assert_eq!(FogMap::decode(&zero_page), Err(DecodeError));

    // Duplicate page record is rejected.
    let mut one_page = FogMap::new();
    one_page.explore(0, 0);
    let mut dup = one_page.encode();
    let rec = dup[2..42].to_vec();
    dup.extend_from_slice(&rec);
    assert_eq!(FogMap::decode(&dup), Err(DecodeError));
}

#[test]
fn mask_unexplored_handles_coarse_levels_and_empty_fog() {
    let l0 = build_level0(&FlatColorSource, 0, 0, 50);
    let mut l4 = merge(0, 0, 0, [Some(&l0), None, None, None]).unwrap();
    for level in 1..MAX_LEVEL {
        l4 = merge(level, 0, 0, [Some(&l4), None, None, None]).unwrap();
    }
    assert_eq!(l4.level, MAX_LEVEL);

    // At level 4, each cell spans 16 x 16 blocks (exactly one CHUNK).
    let mut fog = FogMap::new();
    fog.explore(1, 0);
    mask_unexplored(&mut l4, &fog);
    assert_eq!(l4.color[0], UNKNOWN);
    assert_eq!(l4.rel[0], 0);
    assert_ne!(l4.color[1], UNKNOWN);
    assert_eq!(Tile::decode(&l4.encode()), Ok(l4.clone()));

    let empty_fog = FogMap::new();
    mask_unexplored(&mut l4, &empty_fog);
    assert!(l4.is_blank());
}

#[test]
fn dirty_queue_orders_finest_first_handles_clock_jitter_and_far_coords() {
    let mut zero_rate = DirtyQueue::new(0);
    zero_rate.mark_block(0, 0);
    assert!(zero_rate.pop_due(10_000).is_empty());
    assert_eq!(zero_rate.len(), 5);

    let mut q = DirtyQueue::new(2);
    q.mark_block(0, 0);
    q.mark_block(10, 10); // Same level-0 tile: deduplicated.
    q.mark_block(-1, -1); // Separate negative quadrant.
    assert_eq!(q.len(), 10);

    let first = q.pop_due(0);
    assert_eq!(first.len(), 2);
    assert!(first.iter().all(|k| k.level == 0));
    assert_eq!(
        first,
        vec![
            TileKey {
                level: 0,
                tx: -1,
                tz: -1
            },
            TileKey {
                level: 0,
                tx: 0,
                tz: 0
            },
        ]
    );
    // Backward timestamp does not panic or release extra tiles.
    assert!(q.pop_due(0).is_empty());
    // Burst cap limits accumulated tokens to one second (2 tiles).
    let burst = q.pop_due(60_000);
    assert_eq!(burst.len(), 2);
    assert!(q.pop_due(50_000).is_empty());
    // Drain remaining tiles cleanly across burst-capped windows.
    let mut rest = Vec::new();
    for t in [61_000, 62_000, 63_000] {
        rest.extend(q.pop_due(t));
    }
    assert_eq!(rest.len(), 6);
    assert!(q.is_empty());
    assert_eq!(rest.last().unwrap().level, MAX_LEVEL);

    // End-to-end far coordinate pipeline near HORIZONTAL_LIMIT.
    let align = (TILE * (1 << MAX_LEVEL)) as i64;
    let far = from_i64(HORIZONTAL_LIMIT / align * align).unwrap();
    let far_chunk = far / coord(CHUNK);
    let mut fq = DirtyQueue::new(10);
    fq.mark_chunk(far_chunk, -far_chunk);
    let keys = fq.pop_due(0);
    assert_eq!(keys.len(), 5);
    assert_eq!(keys[0].level, 0);
    assert_eq!(keys[4].level, MAX_LEVEL);

    let mut tile = build_level0(&TerrainSource { origin: far }, keys[0].tx, keys[0].tz, 64);
    let mut fog = FogMap::new();
    fog.explore(far_chunk, -far_chunk);
    let fog = FogMap::decode(&fog.encode()).unwrap();
    mask_unexplored(&mut tile, &fog);
    assert_eq!(Tile::decode(&tile.encode()), Ok(tile));
}
