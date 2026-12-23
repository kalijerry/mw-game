//! 世界边上的瓦片、迷雾和重画记录与原点一致。

use mw_coord::{coord, delta, from_i64, Coord, HORIZONTAL_LIMIT, WIDE};
use mw_map::{Column, MapSource};
use mw_maptile::{build_level0, mask_unexplored, DirtyQueue, FogMap, Tile, TILE};

/// 以 `0` 为原点的一片斜坡，搬到任意位置形状不变。
struct Slope(Coord);

impl MapSource for Slope {
    fn column(&self, x: Coord, z: Coord, _: i32) -> Option<Column> {
        let (dx, dz) = (delta(x, self.0), delta(z, self.0));
        Some(Column {
            height: 60 + dx / 8 + dz / 16,
            color: [dx.rem_euclid(200) as u8, 90, 40],
            water: 0,
        })
    }
}

/// 离原点最远、又对齐到五级瓦片的位置，正负各一个。
fn edges() -> [Coord; 2] {
    let side = 64 * 32;
    let far = if WIDE {
        HORIZONTAL_LIMIT
    } else {
        2_000_000_000
    };
    let far = from_i64(far / side * side).unwrap();
    [far, -far]
}

fn tile(base: Coord) -> Tile {
    let index = delta(base / TILE as Coord, 0);
    build_level0(&Slope(base), index, index, 60)
}

#[test]
fn tiles_and_fog_match_the_origin() {
    let chunk = coord(16);
    let view = |base: Coord| {
        let mut t = tile(base);
        let mut fog = FogMap::new();
        fog.explore(base / chunk + 1, base / chunk);
        let fog = FogMap::decode(&fog.encode()).unwrap();
        assert!(fog.is_explored(base / chunk + 1, base / chunk));
        assert!(!fog.is_explored(base / chunk, base / chunk));
        mask_unexplored(&mut t, &fog);
        (t.color, t.rel)
    };
    let near = view(0);
    for base in edges() {
        assert_eq!(Tile::decode(&tile(base).encode()), Ok(tile(base)));
        assert!(view(base) == near, "base {base}");
    }
}

#[test]
fn a_changed_chunk_marks_its_own_tiles() {
    for base in edges() {
        let mut q = DirtyQueue::new(100);
        q.mark_chunk(base / 16, base / 16);
        let mut keys = q.pop_due(0);
        keys.sort();
        for (level, key) in keys.iter().enumerate() {
            let side = TILE as Coord * coord(1 << level);
            assert_eq!(usize::from(key.level), level);
            assert_eq!(coord(key.tx) * side, base);
            assert_eq!(coord(key.tz) * side, base);
        }
        assert_eq!(keys.len(), 5);
    }
}
