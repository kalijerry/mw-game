//! 1/2/4 线程 `GreedyMesher` 吞吐、加速比与单区块分配计数基准，手动运行：
//! `cargo test --release -p mw-world --test bench_mesh_scaling -- --ignored --nocapture`

use mw_world::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

struct CountingAlloc;

static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOC_CALLS: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

const SIDE: i32 = 8;

fn sample_cell(x: i32, y: i32, z: i32) -> BlockId {
    let h = 20 + (x * 7 + z * 3).rem_euclid(6) + (x / 9 + z / 7).rem_euclid(5);
    let ore =
        (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791))
            .rem_euclid(211);
    match y {
        _ if y > h => AIR,
        _ if y > h - 3 => BlockId(2),
        _ if ore < 6 => BlockId(3 + ore as u32),
        _ => BlockId(1),
    }
}

fn build_scene() -> (Arc<World>, Arc<Registry>, Vec<ChunkPos>) {
    let mut reg = Registry::new();
    for i in 1..9 {
        reg.register(BlockDef::solid(&format!("base:b{i}"), i))
            .unwrap();
    }
    let mut glow = BlockDef::solid("base:glow", 9);
    glow.emission = 14;
    glow.emission_color = [255, 180, 90];
    let glow_id = reg.register(glow).unwrap();

    let mut w = World::new();
    let mut list = Vec::new();
    for y in 0..3 {
        for z in 0..SIDE {
            for x in 0..SIDE {
                let cp = ChunkPos::new(coord(x), y, coord(z));
                let mut c = Chunk::default();
                let o = cp.origin();
                for i in 0..CHUNK_VOLUME {
                    let p = LocalPos::from_index(i);
                    let wx = delta(o.x, 0) + p.x as i32;
                    let wy = delta(o.y, 0) + p.y as i32;
                    let wz = delta(o.z, 0) + p.z as i32;
                    let id = if wx == 16 && wy == 22 && wz == 16 {
                        glow_id
                    } else {
                        sample_cell(wx, wy, wz)
                    };
                    c.set(p, id);
                }
                w.insert_chunk(cp, c);
                list.push(cp);
            }
        }
    }
    FloodLight.update(&mut w, &reg);
    (Arc::new(w), Arc::new(reg), list)
}

fn run_owned(
    world: &Arc<World>,
    reg: &Arc<Registry>,
    list: &[ChunkPos],
    threads: usize,
    rounds: usize,
) -> (f64, usize, usize) {
    let total_chunks = list.len() * rounds;
    // 预热
    for &p in list.iter().take(16) {
        black_box(GreedyMesher.mesh(world.as_ref(), reg.as_ref(), p));
    }
    ALLOC_CALLS.store(0, Ordering::Relaxed);
    ALLOC_BYTES.store(0, Ordering::Relaxed);
    COUNTING.store(true, Ordering::Relaxed);
    let t0 = Instant::now();
    std::thread::scope(|s| {
        for tid in 0..threads {
            let world = Arc::clone(world);
            let reg = Arc::clone(reg);
            s.spawn(move || {
                for r in 0..rounds {
                    for (i, &p) in list.iter().enumerate() {
                        if (i + r) % threads == tid {
                            black_box(GreedyMesher.mesh(world.as_ref(), reg.as_ref(), p));
                        }
                    }
                }
            });
        }
    });
    let elapsed = t0.elapsed().as_secs_f64();
    COUNTING.store(false, Ordering::Relaxed);
    let calls = ALLOC_CALLS.load(Ordering::Relaxed);
    let bytes = ALLOC_BYTES.load(Ordering::Relaxed);
    (
        total_chunks as f64 / elapsed,
        calls / total_chunks,
        bytes / total_chunks,
    )
}

fn run_reuse(
    world: &Arc<World>,
    reg: &Arc<Registry>,
    list: &[ChunkPos],
    threads: usize,
    rounds: usize,
) -> (f64, usize, usize) {
    let total_chunks = list.len() * rounds;
    // 预热输出容器与 scratch 容量，对齐稳态流式工作线程行为。
    let mut warmed: Vec<_> = (0..threads)
        .map(|_| (MeshScratch::new(), ChunkMesh::default()))
        .collect();
    for (tid, (scratch, out)) in warmed.iter_mut().enumerate() {
        for (i, &p) in list.iter().enumerate() {
            if i % threads == tid {
                GreedyMesher.mesh_with_scratch(world.as_ref(), reg.as_ref(), p, scratch, out);
            }
        }
    }
    ALLOC_CALLS.store(0, Ordering::Relaxed);
    ALLOC_BYTES.store(0, Ordering::Relaxed);
    COUNTING.store(true, Ordering::Relaxed);
    let t0 = Instant::now();
    std::thread::scope(|s| {
        for (tid, (scratch, out)) in warmed.iter_mut().enumerate() {
            let world = Arc::clone(world);
            let reg = Arc::clone(reg);
            s.spawn(move || {
                for r in 0..rounds {
                    for (i, &p) in list.iter().enumerate() {
                        if (i + r) % threads == tid {
                            GreedyMesher.mesh_with_scratch(
                                world.as_ref(),
                                reg.as_ref(),
                                p,
                                scratch,
                                out,
                            );
                            black_box(&out.opaque.vertices);
                        }
                    }
                }
            });
        }
    });
    let elapsed = t0.elapsed().as_secs_f64();
    COUNTING.store(false, Ordering::Relaxed);
    let calls = ALLOC_CALLS.load(Ordering::Relaxed);
    let bytes = ALLOC_BYTES.load(Ordering::Relaxed);
    (
        total_chunks as f64 / elapsed,
        calls / total_chunks,
        bytes / total_chunks,
    )
}

#[test]
#[ignore]
fn bench_greedy_scaling() {
    let (world, reg, list) = build_scene();
    let rounds = 8;
    let mut base_owned = 0.0;
    let mut base_reuse = 0.0;
    for threads in [1, 2, 4] {
        let mut samples = Vec::new();
        let (mut allocs, mut bytes) = (0, 0);
        for _ in 0..5 {
            let (tps, a, b) = run_owned(&world, &reg, &list, threads, rounds);
            samples.push(tps);
            allocs = a;
            bytes = b;
        }
        samples.sort_by(f64::total_cmp);
        let tps = samples[2];
        if threads == 1 {
            base_owned = tps;
        }
        eprintln!(
            "BENCH_MESH mode=owned threads={threads} chunks_per_sec={tps:.0} \
speedup={:.2}x allocs_per_chunk={allocs} bytes_per_chunk={bytes}",
            tps / base_owned,
        );
    }
    for threads in [1, 2, 4] {
        let mut samples = Vec::new();
        let (mut allocs, mut bytes) = (0, 0);
        for _ in 0..5 {
            let (tps, a, b) = run_reuse(&world, &reg, &list, threads, rounds);
            samples.push(tps);
            allocs = a;
            bytes = b;
        }
        samples.sort_by(f64::total_cmp);
        let tps = samples[2];
        if threads == 1 {
            base_reuse = tps;
        }
        eprintln!(
            "BENCH_MESH mode=reuse threads={threads} chunks_per_sec={tps:.0} \
speedup={:.2}x allocs_per_chunk={allocs} bytes_per_chunk={bytes}",
            tps / base_reuse,
        );
    }
}
