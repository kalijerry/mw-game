//! Cross-module wiring tests for `mw-map-world`: `WorldColumns`, `mark_event`,
//! `mark_height`, `ColumnStore`, and 64-bit `Coord` chunk boundaries.

use mw_coord::{coord, delta, Coord};
use mw_map::{color_of, MapCache, MapSource, Sweep};
use mw_map_world::{
    mark_event, mark_height, BlockSource, ColumnStore, DecodeError, WorldColumns, CHUNK, DOWN, UP,
};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, LocalPos, Registry, World, AIR,
};
use std::cell::Cell;

const SIDE: Coord = coord(CHUNK);

fn setup() -> (Registry, BlockId, BlockId, BlockId, BlockId) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let grass = reg.register(BlockDef::solid("base:grass", 2)).unwrap();
    let w = BlockDef {
        liquid: true,
        solid: false,
        ..BlockDef::solid("base:water", 3)
    };
    let l = BlockDef {
        solid: false,
        ..BlockDef::solid("base:lamp", 4)
    };
    let (water, lamp) = (reg.register(w).unwrap(), reg.register(l).unwrap());
    (reg, stone, grass, water, lamp)
}

struct WorldView<'a> {
    world: &'a World,
    reg: &'a Registry,
    air_hint: bool,
    custom_color: bool,
    reads: Cell<usize>,
}

impl<'a> WorldView<'a> {
    fn new(world: &'a World, reg: &'a Registry) -> Self {
        Self {
            world,
            reg,
            air_hint: true,
            custom_color: false,
            reads: Cell::new(0),
        }
    }
}

impl BlockSource for WorldView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.reads.set(self.reads.get() + 1);
        self.world.block(pos)
    }
    fn registry(&self) -> &dyn mw_world::BlockRegistry {
        self.reg
    }
    fn color(&self, name: &str) -> [u8; 3] {
        match (self.custom_color, name) {
            (true, "base:grass") => [11, 22, 33],
            (true, "base:stone") => [44, 55, 66],
            (true, "base:water") => [77, 88, 99],
            _ => color_of(name),
        }
    }
    fn is_air(&self, chunk: ChunkPos) -> bool {
        let u = |c: &Chunk| c.uniform() == Some(AIR);
        self.air_hint && self.world.chunk(chunk).is_some_and(u)
    }
}

fn fill_y(world: &mut World, cx: Coord, cz: Coord, lo: Coord, hi: Coord, b: BlockId) {
    for cy in lo..=hi {
        world.insert_chunk(ChunkPos::new(cx, cy, cz), Chunk::filled(b));
    }
}

fn set_at(world: &mut World, x: Coord, y: Coord, z: Coord, b: BlockId) {
    let pos = BlockPos::new(x, y, z);
    if world.chunk(pos.chunk()).is_none() {
        world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
    }
    world.set_block(pos, b);
}

fn drain(sweep: &mut Sweep, cache: &mut MapCache, view: &WorldView<'_>) {
    while sweep.pending() > 0 {
        cache.refresh(sweep, &WorldColumns(view), 128);
    }
}

#[test]
fn search_window_bounds_non_solid_skip_and_unloaded_gap() {
    let (reg, stone, grass, _, lamp) = setup();
    let mut world = World::new();
    let (near_y, hi, lo) = (100, coord(100 + UP), coord(100 - DOWN));
    set_at(&mut world, 0, hi + 1, 0, stone);
    set_at(&mut world, 1, hi, 0, stone);
    set_at(&mut world, 2, hi - 1, 0, lamp);
    set_at(&mut world, 2, hi - 2, 0, stone);
    set_at(&mut world, 3, lo, 0, stone);
    set_at(&mut world, 4, lo - 1, 0, stone);
    set_at(&mut world, 5, coord(5 * CHUNK + 4), 0, grass);

    let view = WorldView::new(&world, &reg);
    let h = |x: Coord| WorldColumns(&view).column(x, 0, near_y).map(|c| c.height);
    assert_eq!(h(0), None);
    assert_eq!(h(1), Some(near_y + UP));
    assert_eq!(h(2), Some(near_y + UP - 2));
    assert_eq!(h(3), Some(near_y - DOWN));
    assert_eq!(h(4), None);
    assert_eq!(h(5), Some(5 * CHUNK + 4));
}

#[test]
fn custom_color_and_air_chunk_skip_preserve_result_with_fewer_reads() {
    let (reg, stone, grass, water, _) = setup();
    let mut world = World::new();
    fill_y(&mut world, 0, 0, 1, 5, AIR);
    set_at(&mut world, 2, coord(10), 2, grass);
    set_at(&mut world, 3, coord(10), 2, stone);
    set_at(&mut world, 3, coord(11), 2, water);
    set_at(&mut world, 3, coord(12), 2, water);

    let mut view = WorldView::new(&world, &reg);
    view.custom_color = true;
    view.air_hint = false;
    let plain = WorldColumns(&view).column(2, 2, 20).unwrap();
    let reads_no_hint = view.reads.get();

    view.reads.set(0);
    view.air_hint = true;
    let hint = WorldColumns(&view).column(2, 2, 20).unwrap();
    assert_eq!(plain, hint);
    assert_eq!(hint.color, [11, 22, 33]);
    assert!(view.reads.get() < reads_no_hint);

    let lake = WorldColumns(&view).column(3, 2, 20).unwrap();
    assert_eq!((lake.height, lake.water, lake.color), (10, 2, [44, 55, 66]));
}

#[test]
fn water_depth_cap_unloaded_bed_and_solid_cover() {
    let (reg, stone, grass, water, _) = setup();
    let mut world = World::new();
    for y in 0..45 {
        set_at(&mut world, 0, coord(y), 0, water);
    }
    set_at(&mut world, 0, coord(-1), 0, stone);
    set_at(&mut world, 32, coord(32), 0, water);
    set_at(&mut world, 32, coord(33), 0, water);
    set_at(&mut world, 16, coord(20), 0, water);
    set_at(&mut world, 16, coord(21), 0, grass);

    let view = WorldView::new(&world, &reg);
    let col = |x: Coord| {
        let c = WorldColumns(&view).column(x, 0, 30).unwrap();
        (c.height, c.water, c.color)
    };
    assert_eq!(col(0), (44, 41, color_of("water")));
    assert_eq!(col(32), (33, 2, color_of("water")));
    assert_eq!(col(16), (21, 0, color_of("grass")));
}

#[test]
fn mark_event_negative_chunk_footprint_and_unload_reveal() {
    let (reg, stone, grass, _, _) = setup();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(-1, 2, -1), Chunk::filled(stone));
    world.insert_chunk(ChunkPos::new(-1, 4, -1), Chunk::filled(grass));
    world.drain_events();

    let mut sweep = Sweep::new(24);
    sweep.aim((-8, -8), 64);
    let mut cache = MapCache::default();
    drain(&mut sweep, &mut cache, &WorldView::new(&world, &reg));
    let top_y = 4 * CHUNK + CHUNK - 1;
    assert_eq!(cache.get(-1, -1).map(|c| c.height), Some(top_y));

    world.remove_chunk(ChunkPos::new(-1, 4, -1));
    let events = world.drain_events();
    assert_eq!(events.len(), 1);
    mark_event(&mut sweep, &events[0]);
    assert_eq!(sweep.pending(), 256);

    drain(&mut sweep, &mut cache, &WorldView::new(&world, &reg));
    let lower_y = 2 * CHUNK + CHUNK - 1;
    assert_eq!(cache.get(-1, -1).map(|c| c.height), Some(lower_y));
    assert_eq!(cache.get(-16, -16).map(|c| c.height), Some(lower_y));
    assert_eq!(cache.get(0, 0), None);
}

#[test]
fn mark_height_guards_boundary_and_layer_filtering() {
    let (reg, stone, grass, _, _) = setup();
    let mut world = World::new();
    let mut cache = MapCache::default();
    let mut sweep = Sweep::new(16);

    mark_height(&mut sweep, &WorldView::new(&world, &reg), 0);
    assert_eq!(sweep.pending(), 0);
    sweep.aim((0, 0), 64);
    drain(&mut sweep, &mut cache, &WorldView::new(&world, &reg));
    mark_height(&mut sweep, &WorldView::new(&world, &reg), 64);
    assert_eq!(sweep.pending(), 0);

    fill_y(&mut world, 0, 0, 10, 25, AIR);
    sweep.aim((0, 0), 64 + UP + DOWN);
    mark_height(&mut sweep, &WorldView::new(&world, &reg), 64);
    assert_eq!(sweep.pending(), 0);

    sweep.aim((0, 0), 64 + UP + DOWN + 1);
    mark_height(&mut sweep, &WorldView::new(&world, &reg), 64);
    assert!(sweep.pending() > 0);
    drain(&mut sweep, &mut cache, &WorldView::new(&world, &reg));

    let mut filled = Chunk::filled(stone);
    filled.set(LocalPos::new(0, 0, 0), grass);
    let cy = coord((64 + UP + 4).div_euclid(CHUNK));
    world.insert_chunk(ChunkPos::new(0, cy, 0), filled);
    sweep.aim((0, 0), 70);
    mark_height(&mut sweep, &WorldView::new(&world, &reg), 64);
    assert_eq!(sweep.pending(), 256);
}

#[test]
fn column_store_order_independence_boundaries_and_decode_errors() {
    let (reg, stone, grass, _, _) = setup();
    let mut world = World::new();
    set_at(&mut world, -16, coord(12), -1, stone);
    set_at(&mut world, -1, coord(14), -1, grass);
    set_at(&mut world, 0, coord(16), 0, stone);
    set_at(&mut world, 15, coord(18), 15, grass);

    let view = WorldView::new(&world, &reg);
    let (a, b) = (ColumnStore::new(), ColumnStore::new());
    assert!(a.publish(&view, -1, -1, 16) && a.publish(&view, 0, 0, 16));
    assert!(b.publish(&view, 0, 0, 16) && b.publish(&view, -1, -1, 16));
    assert_eq!(a.encode(), b.encode());
    assert_eq!(a.explored(), vec![(-1, -1), (0, 0)]);
    let h = |x: Coord, z: Coord| b.column(x, z).map(|c| c.height);
    assert_eq!((h(-16, -1), h(-1, -1)), (Some(12), Some(14)));
    assert_eq!((h(0, 0), h(15, 15)), (Some(16), Some(18)));

    let err = |bytes: &[u8]| ColumnStore::decode(bytes).err();
    assert_eq!(err(b"XX\x00\x00\x00\x00"), Some(DecodeError));
    let mut bad_tag = vec![b'C', b'S', 1, 0, 0, 0];
    mw_coord::put(&mut bad_tag, 0);
    mw_coord::put(&mut bad_tag, 0);
    bad_tag.push(2);
    bad_tag.extend_from_slice(&[0u8; 255]);
    assert_eq!(err(&bad_tag), Some(DecodeError));

    let mut dup = vec![b'C', b'S', 2, 0, 0, 0];
    for _ in 0..2 {
        mw_coord::put(&mut dup, 0);
        mw_coord::put(&mut dup, 0);
        dup.extend_from_slice(&[0u8; 256]);
    }
    assert_eq!(err(&dup), Some(DecodeError));
}

#[test]
fn wiring_at_far_64bit_chunk_boundaries_and_height_clamp() {
    let (reg, stone, grass, _, _) = setup();
    for base in [80_000_000_000_i64, -80_000_000_000_i64] {
        let mut world = World::new();
        let high_y = 40_000;
        set_at(&mut world, base - 1, coord(high_y), base, stone);
        set_at(&mut world, base, coord(high_y), base, grass);
        let events = world.drain_events();

        let mut sweep = Sweep::new(4);
        sweep.aim((base, base), high_y);
        events.iter().for_each(|e| mark_event(&mut sweep, e));
        let mut cache = MapCache::default();
        let view = WorldView::new(&world, &reg);
        drain(&mut sweep, &mut cache, &view);
        assert_eq!(cache.get(base - 1, base).map(|c| c.height), Some(high_y));
        assert_eq!(cache.get(base, base).map(|c| c.height), Some(high_y));

        let store = ColumnStore::new();
        let (cl, cr) = ((base - 1).div_euclid(SIDE), base.div_euclid(SIDE));
        let cz = base.div_euclid(SIDE);
        assert_eq!(delta(cr, cl), 1);
        assert!(store.publish(&view, cl, cz, high_y) && store.publish(&view, cr, cz, high_y));
        let back = ColumnStore::decode(&store.encode()).unwrap();
        assert_eq!(back.explored(), vec![(cl, cz), (cr, cz)]);
        let cap = Some(i32::from(i16::MAX));
        assert_eq!(back.column(base - 1, base).map(|c| c.height), cap);
        assert_eq!(back.column(base, base).map(|c| c.height), cap);
    }
}
