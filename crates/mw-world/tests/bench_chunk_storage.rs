//! 区块密集读写、首次展开和批量挖掘的同机耗时对照。默认不运行计时。
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry, World, AIR, CHUNK_VOLUME};
use std::hint::black_box;
use std::time::Instant;

fn report(name: &str, mut times: Vec<u128>) {
    times.sort_unstable();
    let percentile = |p: usize| times[(times.len() - 1) * p / 100];
    eprintln!("{name} ns: p50={} p99={}", percentile(50), percentile(99));
}

#[test]
fn chunk_edit_times() {
    if std::env::var_os("MW_CHUNK_BENCH").is_none() {
        return;
    }
    let stone = BlockId(1);
    let points: Vec<_> = (0..CHUNK_VOLUME).map(LocalPos::from_index).collect();
    let mut first = Vec::with_capacity(CHUNK_VOLUME);
    for &p in &points {
        let mut chunk = Chunk::filled(stone);
        let start = Instant::now();
        black_box(chunk.set(p, AIR));
        first.push(start.elapsed().as_nanos());
        black_box(chunk);
    }
    report("first write", first);

    let mut registry = Registry::new();
    registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let at = ChunkPos::new(0, 0, 0);
    let edits: Vec<_> = points.iter().map(|&p| (p, AIR)).collect();
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let mut bulk = Vec::new();
    let cells: Vec<_> = (0..CHUNK_VOLUME)
        .map(|i| BlockId((i % 31) as u32))
        .collect();
    let mut chunk = Chunk::from_cells(&cells);
    for pass in 0..101 {
        let start = Instant::now();
        for &p in &points {
            black_box(chunk.get(p));
        }
        reads.push(start.elapsed().as_nanos());
        let start = Instant::now();
        for (i, &p) in points.iter().enumerate() {
            black_box(chunk.set(p, cells[(i + pass + 1) % CHUNK_VOLUME]));
        }
        writes.push(start.elapsed().as_nanos());
        let mut world = World::new();
        world.insert_chunk(at, Chunk::filled(stone));
        let start = Instant::now();
        let changed = world.edit_chunk(at, &edits, &registry);
        bulk.push(start.elapsed().as_nanos());
        assert_eq!(changed, CHUNK_VOLUME);
        assert!(world.chunk(at).unwrap().is_empty());
    }
    report("4096 mixed reads", reads);
    report("4096 mixed writes", writes);
    report("4096 bulk edits", bulk);
}
